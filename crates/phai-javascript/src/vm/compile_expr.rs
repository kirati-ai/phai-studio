//! The compiler's expressions (13): each leaves exactly one value on the stack.

use super::bytecode::*;
use super::compile::{unsupported, Builder, CResult};
use crate::ast::*;
use crate::bigint::BigInt;
use crate::runtime::value::Value;

/// IsAnonymousFunctionDefinition (8.4.3), looking through parentheses as NamedEvaluation does.
pub(crate) fn is_anonymous_function(e: &Expr) -> bool {
    anonymous_function(e)
}

fn anonymous_function(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Function(f) => f.id.is_none(),
        ExprKind::Arrow(_) => true,
        ExprKind::Class(c) => c.id.is_none(),
        ExprKind::Paren(inner) => anonymous_function(inner),
        _ => false,
    }
}

fn strip_parens(e: &Expr) -> &Expr {
    let mut e = e;
    while let ExprKind::Paren(inner) = &e.kind {
        e = inner;
    }
    e
}

fn binop(op: BinaryOp) -> BinOp {
    match op {
        BinaryOp::Add => BinOp::Add,
        BinaryOp::Sub => BinOp::Sub,
        BinaryOp::Mul => BinOp::Mul,
        BinaryOp::Div => BinOp::Div,
        BinaryOp::Rem => BinOp::Rem,
        BinaryOp::Exp => BinOp::Exp,
        BinaryOp::Shl => BinOp::Shl,
        BinaryOp::Shr => BinOp::Shr,
        BinaryOp::UShr => BinOp::UShr,
        BinaryOp::Lt => BinOp::Lt,
        BinaryOp::Gt => BinOp::Gt,
        BinaryOp::LtEq => BinOp::LtEq,
        BinaryOp::GtEq => BinOp::GtEq,
        BinaryOp::In => BinOp::In,
        BinaryOp::InstanceOf => BinOp::InstanceOf,
        BinaryOp::Eq => BinOp::Eq,
        BinaryOp::NotEq => BinOp::NotEq,
        BinaryOp::StrictEq => BinOp::StrictEq,
        BinaryOp::StrictNotEq => BinOp::StrictNotEq,
        BinaryOp::BitAnd => BinOp::BitAnd,
        BinaryOp::BitOr => BinOp::BitOr,
        BinaryOp::BitXor => BinOp::BitXor,
    }
}

fn assign_binop(op: AssignOp) -> Option<BinOp> {
    Some(match op {
        AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        AssignOp::Div => BinOp::Div,
        AssignOp::Rem => BinOp::Rem,
        AssignOp::Exp => BinOp::Exp,
        AssignOp::Shl => BinOp::Shl,
        AssignOp::Shr => BinOp::Shr,
        AssignOp::UShr => BinOp::UShr,
        AssignOp::BitAnd => BinOp::BitAnd,
        AssignOp::BitOr => BinOp::BitOr,
        AssignOp::BitXor => BinOp::BitXor,
        _ => return None,
    })
}

/// A target of an assignment or update, once its base parts are on the stack.
enum Target<'a> {
    Name(u32),
    /// A name resolved before the right side (inside a `with`): its marker on the stack, the
    /// `with` object it resolved to or undefined.
    Ref(u32),
    /// obj on the stack
    Named(u32),
    /// obj key on the stack
    Keyed,
    Pattern(&'a Pattern),
    /// this base key on the stack
    Super,
    /// the object on the stack; the private name's constant
    Private(u32),
}

impl<'h> Builder<'h> {
    pub(crate) fn expr(&mut self, e: &Expr) -> CResult<()> {
        self.guard()?;
        match &e.kind {
            ExprKind::Ident(id) => {
                let c = self.name_const(&id.name);
                self.emit(Op::GetName(c));
            }
            ExprKind::This => {
                self.emit(Op::This);
            }
            ExprKind::Null => {
                self.emit(Op::Null);
            }
            ExprKind::Bool(b) => {
                self.emit(if *b { Op::True } else { Op::False });
            }
            ExprKind::Num(n) => {
                self.emit(Op::Num(*n));
            }
            ExprKind::BigInt(digits, radix) => {
                let Some(b) = BigInt::from_digits(digits, *radix) else { return unsupported("a BigInt literal too big") };
                let r = self.heap.alloc_bigint(b);
                let c = self.value_const(Value::BigInt(r));
                self.emit(Op::Const(c));
            }
            ExprKind::Str(s) => {
                let c = self.str_const(s);
                self.emit(Op::Const(c));
            }
            ExprKind::RegExp { pattern, flags } => {
                // A new RegExp object each evaluation (13.2.7.3); the text was checked when parsed.
                let f: Vec<u16> = flags.encode_utf16().collect();
                let (a, b) = (self.str_const(pattern), self.str_const(&f));
                self.emit(Op::RegExp(a, b));
            }
            ExprKind::Template(t) => self.template(t)?,
            ExprKind::TaggedTemplate { tag, quasi } => {
                // 13.3.11: the tag is called as a call's callee is (its `this` kept), with the
                // site's template object and the substitutions.
                self.callee(tag)?;
                let parts: Vec<(Option<u32>, u32)> = quasi
                    .quasis
                    .iter()
                    .map(|q| {
                        let cooked = q.cooked.as_deref().map(|c| self.str_const(c));
                        (cooked, self.str_const(&q.raw))
                    })
                    .collect();
                self.templates.push(parts);
                self.emit(Op::TemplateObject(self.templates.len() as u32 - 1));
                for x in &quasi.exprs {
                    self.expr(x)?;
                }
                self.emit(Op::Call(1 + quasi.exprs.len() as u32));
            }
            ExprKind::Array(elems) => {
                self.emit(Op::NewArray);
                for el in elems {
                    match el {
                        None => {
                            self.emit(Op::ArrayHole);
                        }
                        Some(ArrayElement::Expr(x)) => {
                            self.expr(x)?;
                            self.emit(Op::ArrayPush);
                        }
                        Some(ArrayElement::Spread(x)) => {
                            self.expr(x)?;
                            self.emit(Op::ArraySpread);
                        }
                    }
                }
            }
            ExprKind::Object(props) => self.object_literal(props)?,
            ExprKind::Function(f) => self.function_expr(f, None)?,
            ExprKind::Arrow(a) => self.arrow_expr(a, None)?,
            ExprKind::Class(c) => self.class_def(c, None)?,
            ExprKind::Unary { op, arg } => self.unary(*op, arg)?,
            ExprKind::Update { op, prefix, arg } => self.update(*op, *prefix, arg)?,
            ExprKind::Binary { op, left, right } => {
                self.expr(left)?;
                self.expr(right)?;
                self.emit(Op::Binary(binop(*op)));
            }
            ExprKind::PrivateIn { name, right } => {
                self.expr(right)?;
                let c = self.private_const(&name.name);
                self.emit(Op::PrivateIn(c));
            }
            ExprKind::Logical { op, left, right } => {
                self.expr(left)?;
                let j = self.emit_jump(match op {
                    LogicalOp::And => Op::JumpIfFalseKeep(0),
                    LogicalOp::Or => Op::JumpIfTrueKeep(0),
                    LogicalOp::Coalesce => Op::JumpIfNotNullishKeep(0),
                });
                self.expr(right)?;
                self.patch(j);
            }
            ExprKind::Assign { op, target, value } => self.assign(*op, target, value)?,
            ExprKind::Cond { test, cons, alt } => {
                self.expr(test)?;
                let else_j = self.emit_jump(Op::JumpIfFalse(0));
                self.expr(cons)?;
                let end = self.emit_jump(Op::Jump(0));
                self.patch(else_j);
                self.expr(alt)?;
                self.patch(end);
            }
            ExprKind::Seq(list) => {
                for (i, x) in list.iter().enumerate() {
                    self.expr(x)?;
                    if i + 1 < list.len() {
                        self.emit(Op::Pop);
                    }
                }
            }
            ExprKind::Member { object, prop, optional } => {
                self.expr(object)?;
                if *optional {
                    self.optional_check(0);
                }
                self.member_get(prop)?;
            }
            ExprKind::SuperMember(prop) => {
                self.super_ref(prop)?;
                self.emit(Op::SuperGet);
            }
            ExprKind::SuperCall(args) => match self.arguments(args)? {
                Some(n) => {
                    self.emit(Op::SuperCall(n));
                }
                None => {
                    self.emit(Op::SuperCallSpread);
                }
            },
            ExprKind::Call { callee, args, optional } => self.call(callee, args, *optional)?,
            ExprKind::New { callee, args } => {
                self.expr(callee)?;
                match self.arguments(args)? {
                    Some(n) => self.emit(Op::New(n)),
                    None => self.emit(Op::NewSpread),
                };
            }
            ExprKind::OptionalChain(inner) => {
                self.optional_shorts.push(Vec::new());
                self.expr(inner)?;
                let shorts = self.optional_shorts.pop().unwrap();
                let end = self.emit_jump(Op::Jump(0));
                for p in shorts {
                    self.patch(p);
                }
                self.emit(Op::Undefined);
                self.patch(end);
            }
            ExprKind::Import { phase, source, options } => {
                if *phase != ImportPhase::Evaluation {
                    return unsupported("source and deferred phase imports (proposals)");
                }
                self.expr(source)?;
                match options {
                    Some(o) => self.expr(o)?,
                    None => {
                        self.emit(Op::Undefined);
                    }
                }
                self.emit(Op::ImportCall);
            }
            ExprKind::Meta(MetaProp::NewTarget) => {
                self.emit(Op::NewTarget);
            }
            ExprKind::Meta(MetaProp::ImportMeta) => {
                self.emit(Op::ImportMeta);
            }
            ExprKind::Yield { arg, delegate: false } => {
                match arg {
                    Some(a) => self.expr(a)?,
                    None => {
                        self.emit(Op::Undefined);
                    }
                }
                if self.async_generator {
                    self.emit_await();
                }
                self.emit(Op::Yield);
                let resume = self.emit_jump(Op::Resume(0));
                self.resume_return_path(resume)?;
            }
            ExprKind::Yield { arg: Some(a), delegate: true } if self.async_generator => {
                // yield* in an async generator (15.5.5 with async): each inner result awaited.
                self.expr(a)?;
                self.emit(Op::GetAsyncIterator);
                self.emit(Op::Undefined);
                self.emit(Op::Num(0.0));
                let top = self.pc();
                self.emit(Op::AsyncYieldStarCall);
                let no_return = self.emit_jump(Op::Jump(0));
                let no_throw = self.emit_jump(Op::Jump(0));
                self.emit_await();
                self.emit(Op::AsyncYieldStarResult);
                let done_ret = self.emit_jump(Op::Jump(0));
                let done = self.emit_jump(Op::Jump(0));
                self.emit(Op::Yield);
                let unwrap = self.emit_jump(Op::AsyncUnwrapReturn(0));
                self.patch_to(unwrap, top);
                self.emit(Op::Await);
                self.emit(Op::AwaitReturnKind);
                self.emit(Op::Jump(top));
                // No throw method: the inner iterator is closed (awaited), then a TypeError.
                self.patch(no_throw);
                let skip = self.emit_jump(Op::AsyncCloseCall(0));
                self.emit_await();
                self.emit(Op::AsyncCloseCheck);
                self.patch(skip);
                self.emit(Op::ThrowNoThrowMethod);
                // No return method: the value received is awaited and returned.
                self.patch(no_return);
                self.emit_await();
                self.return_value();
                self.patch(done_ret);
                self.return_value();
                // Done: the expression's value.
                self.patch(done);
                self.emit(Op::Swap);
                self.emit(Op::Pop);
            }
            ExprKind::Yield { arg: Some(a), delegate: true } => {
                self.expr(a)?;
                self.emit(Op::GetIterator);
                self.emit(Op::Undefined);
                self.emit(Op::Num(0.0));
                let step = self.emit_jump(Op::YieldStar(0));
                self.resume_return_path(step)?;
            }
            ExprKind::Yield { arg: None, delegate: true } => return unsupported("yield* without an operand"),
            ExprKind::Await(a) => {
                self.expr(a)?;
                self.emit(Op::Await);
                let resume = self.emit_jump(Op::Resume(0));
                self.patch(resume);
            }
            ExprKind::Paren(inner) => self.expr(inner)?,
        }
        Ok(())
    }

    /// NamedEvaluation (8.4.5): an anonymous function gets `name`; anything else is evaluated.
    pub(crate) fn named_expr(&mut self, e: &Expr, name: &str) -> CResult<()> {
        if !anonymous_function(e) {
            return self.expr(e);
        }
        match &strip_parens(e).kind {
            ExprKind::Function(f) => self.function_expr(f, Some(name)),
            ExprKind::Arrow(a) => self.arrow_expr(a, Some(name)),
            ExprKind::Class(c) => self.class_def(c, Some(name)),
            _ => self.expr(e),
        }
    }

    fn function_expr(&mut self, f: &Function, name: Option<&str>) -> CResult<()> {
        let idx = self.compile_function_named(f, CodeKind::Normal, name)?;
        match &f.id {
            // A named function expression sees its own name in a scope of its own (15.2.5).
            Some(id) => {
                let c = self.name_const(&id.name);
                self.emit(Op::PushScope);
                self.emit(Op::DeclareFuncName(c));
                self.emit(Op::Closure(idx));
                self.emit(Op::Dup);
                self.emit(Op::InitName(c));
                self.emit(Op::PopScope);
            }
            None => {
                self.emit(Op::Closure(idx));
            }
        }
        Ok(())
    }

    fn arrow_expr(&mut self, a: &Arrow, name: Option<&str>) -> CResult<()> {
        let base = self.stack_base;
        let code = super::compile::compile_arrow(self.heap, a, name, base)?;
        self.functions.push(std::sync::Arc::new(code));
        let idx = self.functions.len() as u32 - 1;
        self.emit(Op::Closure(idx));
        Ok(())
    }

    fn template(&mut self, t: &Template) -> CResult<()> {
        let first = t.quasis[0].cooked.as_deref().unwrap_or(&[]);
        let c = self.str_const(first);
        self.emit(Op::Const(c));
        for (i, x) in t.exprs.iter().enumerate() {
            self.expr(x)?;
            self.emit(Op::ToStringOp);
            self.emit(Op::Binary(BinOp::Add));
            let q = t.quasis[i + 1].cooked.as_deref().unwrap_or(&[]);
            if !q.is_empty() {
                let c = self.str_const(q);
                self.emit(Op::Const(c));
                self.emit(Op::Binary(BinOp::Add));
            }
        }
        Ok(())
    }

    /// Pushes a property key: a constant for static names, else the evaluated, converted key.
    fn prop_key(&mut self, key: &PropKey) -> CResult<Option<String>> {
        match key {
            PropKey::Computed(e) => {
                self.expr(e)?;
                self.emit(Op::ToPropertyKey);
                Ok(None)
            }
            PropKey::Private(id) => {
                let name = format!("#{}", id.name);
                let c = self.name_const(&name);
                self.emit(Op::PrivateName(c));
                Ok(Some(name))
            }
            PropKey::Str(s, _) => {
                let c = self.str_const(s);
                self.emit(Op::Const(c));
                Ok(Some(crate::ast::js_str_lossy(s)))
            }
            other => {
                let name = other.static_name().unwrap();
                let c = self.name_const(&name);
                self.emit(Op::Const(c));
                Ok(Some(name))
            }
        }
    }

    fn object_literal(&mut self, props: &[ObjProp]) -> CResult<()> {
        self.emit(Op::NewObject);
        for p in props {
            match p {
                ObjProp::KeyValue { key, value, shorthand, .. } => {
                    // B.3.1 __proto__: value (not shorthand, not computed).
                    let is_proto = !shorthand
                        && match key {
                            PropKey::Ident(i) => &*i.name == "__proto__",
                            PropKey::Str(s, _) => crate::ast::js_str_lossy(s) == "__proto__",
                            _ => false,
                        };
                    if is_proto {
                        self.expr(value)?;
                        self.emit(Op::SetProtoLiteral);
                        continue;
                    }
                    let name = self.prop_key(key)?;
                    match name {
                        Some(n) => self.named_expr(value, &n)?,
                        None => {
                            self.expr(value)?;
                            if anonymous_function(value) {
                                self.emit(Op::SetFunctionName(0));
                            }
                        }
                    }
                    self.emit(Op::DefineField);
                }
                ObjProp::Method { key, kind, func, .. } => {
                    let name = self.prop_key(key)?;
                    let given = name.map(|n| match kind {
                        MethodKind::Get => format!("get {n}"),
                        MethodKind::Set => format!("set {n}"),
                        _ => n,
                    });
                    let idx = self.compile_function_named(func, CodeKind::Method, given.as_deref())?;
                    self.emit(Op::Closure(idx));
                    self.emit(Op::SetHomeObject);
                    if given.is_none() {
                        self.emit(Op::SetFunctionName(match kind {
                            MethodKind::Get => 1,
                            MethodKind::Set => 2,
                            _ => 0,
                        }));
                    }
                    self.emit(match kind {
                        MethodKind::Get => Op::DefineGetter,
                        MethodKind::Set => Op::DefineSetter,
                        _ => Op::DefineField,
                    });
                }
                ObjProp::Spread(x) => {
                    self.expr(x)?;
                    self.emit(Op::CopyDataProperties);
                }
            }
        }
        Ok(())
    }

    /// obj -> value
    fn member_get(&mut self, prop: &MemberProp) -> CResult<()> {
        match prop {
            MemberProp::Ident(i) => {
                let c = self.name_const(&i.name);
                self.emit(Op::GetPropNamed(c));
            }
            MemberProp::Computed(k) => {
                self.expr(k)?;
                self.emit(Op::GetProp);
            }
            MemberProp::Private(id) => {
                let c = self.private_const(&id.name);
                self.emit(Op::GetPrivate(c));
            }
        }
        Ok(())
    }

    fn private_const(&mut self, name: &str) -> u32 {
        self.name_const(&format!("#{name}"))
    }

    /// At a `?.` link: the value on the stack top is checked; null or undefined ends the chain
    /// with undefined after popping it and the `extra` values under it.
    fn optional_check(&mut self, extra: u32) {
        let cont = self.emit_jump(Op::JumpIfNotNullishKeep(0));
        for _ in 0..extra {
            self.emit(Op::Pop);
        }
        let short = self.emit_jump(Op::Jump(0));
        if let Some(list) = self.optional_shorts.last_mut() {
            list.push(short);
        }
        self.patch(cont);
    }

    /// Pushes the arguments: their count, or `None` when a spread put them in one array.
    fn arguments(&mut self, args: &[Arg]) -> CResult<Option<u32>> {
        if args.iter().any(|a| matches!(a, Arg::Spread(_))) {
            self.emit(Op::NewArray);
            for a in args {
                match a {
                    Arg::Expr(x) => {
                        self.expr(x)?;
                        self.emit(Op::ArrayPush);
                    }
                    Arg::Spread(x) => {
                        self.expr(x)?;
                        self.emit(Op::ArraySpread);
                    }
                }
            }
            return Ok(None);
        }
        for a in args {
            if let Arg::Expr(x) = a {
                self.expr(x)?;
            }
        }
        Ok(Some(args.len() as u32))
    }

    fn call(&mut self, callee: &Expr, args: &[Arg], optional: bool) -> CResult<()> {
        // `(a.b)()` keeps `a` as this; other parentheses do not change the call.
        if let ExprKind::Paren(inner) = &callee.kind {
            if matches!(strip_parens(inner).kind, ExprKind::Member { optional: false, .. }) {
                return self.call(strip_parens(inner), args, optional);
            }
        }
        self.callee(callee)?;
        if optional {
            // function this: check the function.
            self.emit(Op::Swap);
            self.optional_check(1);
            self.emit(Op::Swap);
        }
        // A direct eval (13.3.6.1 step 6): the callee is the name `eval` (parentheses kept).
        let direct_eval = !optional && matches!(&strip_parens(callee).kind, ExprKind::Ident(id) if &*id.name == "eval");
        self.saw_eval |= direct_eval;
        match self.arguments(args)? {
            Some(n) if direct_eval => self.emit(Op::CallEval(n)),
            Some(n) => self.emit(Op::Call(n)),
            None if direct_eval => self.emit(Op::CallEvalSpread),
            None => self.emit(Op::CallSpread),
        };
        Ok(())
    }

    /// A call's callee: -> function this (EvaluateCall's thisValue, 13.3.6.2).
    fn callee(&mut self, callee: &Expr) -> CResult<()> {
        match &callee.kind {
            ExprKind::Member { object, prop, optional: link } => {
                self.expr(object)?;
                if *link {
                    self.optional_check(0);
                }
                match prop {
                    MemberProp::Ident(i) => {
                        let c = self.name_const(&i.name);
                        self.emit(Op::GetMethodNamed(c));
                    }
                    MemberProp::Computed(k) => {
                        self.expr(k)?;
                        self.emit(Op::GetMethod);
                    }
                    MemberProp::Private(id) => {
                        let c = self.private_const(&id.name);
                        self.emit(Op::Dup);
                        self.emit(Op::GetPrivate(c));
                        self.emit(Op::Swap);
                    }
                }
            }
            ExprKind::Ident(id) => {
                let c = self.name_const(&id.name);
                self.emit(Op::GetNameForCall(c));
            }
            ExprKind::SuperMember(prop) => {
                self.super_ref(prop)?;
                self.emit(Op::SuperGetMethod);
            }
            ExprKind::Paren(inner) if matches!(strip_parens(inner).kind, ExprKind::Member { optional: false, .. }) => {
                return self.callee(strip_parens(inner));
            }
            // `(a?.b)()`: the parentheses keep the reference, so `this` is a (13.3.9.1); a
            // short-circuit leaves undefined as the function and its this.
            ExprKind::Paren(inner)
                if matches!(&strip_parens(inner).kind, ExprKind::OptionalChain(m) if matches!(m.kind, ExprKind::Member { .. })) =>
            {
                let ExprKind::OptionalChain(m) = &strip_parens(inner).kind else { unreachable!() };
                self.optional_shorts.push(Vec::new());
                self.callee(m)?;
                let shorts = self.optional_shorts.pop().unwrap();
                let end = self.emit_jump(Op::Jump(0));
                for p in shorts {
                    self.patch(p);
                }
                self.emit(Op::Undefined);
                self.emit(Op::Undefined);
                self.patch(end);
            }
            _ => {
                self.expr(callee)?;
                self.emit(Op::Undefined);
            }
        }
        Ok(())
    }

    fn unary(&mut self, op: UnaryOp, arg: &Expr) -> CResult<()> {
        match op {
            UnaryOp::Delete => {
                let inner = strip_parens(arg);
                match &inner.kind {
                    ExprKind::Ident(id) => {
                        let c = self.name_const(&id.name);
                        self.emit(Op::DeleteName(c));
                    }
                    ExprKind::Member { object, prop, optional: false } => {
                        self.expr(object)?;
                        match prop {
                            MemberProp::Ident(i) => {
                                let c = self.name_const(&i.name);
                                self.emit(Op::Const(c));
                            }
                            MemberProp::Computed(k) => self.expr(k)?,
                            MemberProp::Private(_) => return unsupported("private names"),
                        }
                        self.emit(Op::DeleteProp);
                    }
                    ExprKind::OptionalChain(chain) => {
                        // `delete a?.b`: undefined-safe, true when short-circuited.
                        self.optional_shorts.push(Vec::new());
                        match &chain.kind {
                            ExprKind::Member { object, prop, optional } => {
                                self.expr(object)?;
                                if *optional {
                                    self.optional_check(0);
                                }
                                match prop {
                                    MemberProp::Ident(i) => {
                                        let c = self.name_const(&i.name);
                                        self.emit(Op::Const(c));
                                    }
                                    MemberProp::Computed(k) => self.expr(k)?,
                                    MemberProp::Private(_) => return unsupported("private names"),
                                }
                                self.emit(Op::DeleteProp);
                            }
                            _ => {
                                self.expr(chain)?;
                                self.emit(Op::Pop);
                                self.emit(Op::True);
                            }
                        }
                        let shorts = self.optional_shorts.pop().unwrap();
                        let end = self.emit_jump(Op::Jump(0));
                        for p in shorts {
                            self.patch(p);
                        }
                        self.emit(Op::True);
                        self.patch(end);
                    }
                    ExprKind::SuperMember(prop) => {
                        // 13.5.1.2: the SuperProperty is evaluated (`this` must be bound, the
                        // key expression runs, no ToPropertyKey), then a ReferenceError.
                        self.emit(Op::SuperThis);
                        self.emit(Op::Pop);
                        if let MemberProp::Computed(k) = prop {
                            self.expr(k)?;
                            self.emit(Op::Pop);
                        }
                        let c = self.name_const("Unsupported reference to 'super'");
                        self.emit(Op::ThrowReferenceError(c));
                        self.emit(Op::True);
                    }
                    _ => {
                        self.expr(arg)?;
                        self.emit(Op::Pop);
                        self.emit(Op::True);
                    }
                }
            }
            UnaryOp::Void => {
                self.expr(arg)?;
                self.emit(Op::Pop);
                self.emit(Op::Undefined);
            }
            UnaryOp::Typeof => {
                if let ExprKind::Ident(id) = &strip_parens(arg).kind {
                    let c = self.name_const(&id.name);
                    self.emit(Op::GetNameOrUndefined(c));
                } else {
                    self.expr(arg)?;
                }
                self.emit(Op::Unary(UnOp::Typeof));
            }
            UnaryOp::Plus => {
                self.expr(arg)?;
                self.emit(Op::Unary(UnOp::Plus));
            }
            UnaryOp::Minus => {
                self.expr(arg)?;
                self.emit(Op::Unary(UnOp::Neg));
            }
            UnaryOp::BitNot => {
                self.expr(arg)?;
                self.emit(Op::Unary(UnOp::BitNot));
            }
            UnaryOp::Not => {
                self.expr(arg)?;
                self.emit(Op::Unary(UnOp::Not));
            }
        }
        Ok(())
    }

    /// Evaluates the base parts of a simple target (13.15.2 step 1: before the right side).
    fn target_base<'a>(&mut self, e: &'a Expr) -> CResult<Target<'a>> {
        let e = strip_parens(e);
        Ok(match &e.kind {
            ExprKind::Ident(id) => Target::Name(self.name_const(&id.name)),
            ExprKind::Member { object, prop, optional: false } => {
                self.expr(object)?;
                match prop {
                    MemberProp::Ident(i) => Target::Named(self.name_const(&i.name)),
                    MemberProp::Computed(k) => {
                        self.expr(k)?;
                        Target::Keyed
                    }
                    MemberProp::Private(id) => Target::Private(self.private_const(&id.name)),
                }
            }
            ExprKind::SuperMember(prop) => {
                self.super_ref(prop)?;
                Target::Super
            }
            // A call as a target (web compatibility): evaluated, then a ReferenceError.
            ExprKind::Call { .. } => {
                self.expr(e)?;
                self.emit(Op::Pop);
                let c = self.name_const("Invalid assignment target");
                self.emit(Op::ThrowReferenceError(c));
                Target::Name(c)
            }
            _ => return unsupported("this assignment target"),
        })
    }

    fn pattern_target<'a>(&mut self, p: &'a Pattern) -> CResult<Target<'a>> {
        match &p.kind {
            PatKind::Ident(id) => Ok(Target::Name(self.name_const(&id.name))),
            PatKind::Expr(e) => self.target_base(e),
            _ => Ok(Target::Pattern(p)),
        }
    }

    /// The target's parts on the stack, value on top -> value.
    fn store(&mut self, t: &Target) -> CResult<()> {
        match t {
            Target::Name(c) => {
                self.emit(Op::SetName(*c));
            }
            Target::Ref(c) => {
                self.emit(Op::PutRef(*c));
            }
            Target::Named(c) => {
                self.emit(Op::SetPropNamed(*c));
            }
            Target::Keyed => {
                self.emit(Op::SetProp);
            }
            Target::Super => {
                self.emit(Op::SuperSet);
            }
            Target::Private(c) => {
                self.emit(Op::SetPrivate(*c));
            }
            Target::Pattern(p) => {
                self.emit(Op::Dup);
                self.assign_to_pattern(p)?;
            }
        }
        Ok(())
    }

    /// The target's parts on the stack -> parts value (the current value, for compound forms).
    fn load_keep(&mut self, t: &Target) -> CResult<()> {
        match t {
            Target::Name(c) => {
                self.emit(Op::GetName(*c));
            }
            Target::Ref(c) => {
                self.emit(Op::GetRef(*c));
            }
            Target::Named(c) => {
                self.emit(Op::Dup);
                self.emit(Op::GetPropNamed(*c));
            }
            Target::Keyed => {
                // GetValue: ToObject of the base before ToPropertyKey of the key (6.2.5.5).
                self.emit(Op::CheckBase);
                self.emit(Op::ToPropertyKey);
                self.emit(Op::Dup2);
                self.emit(Op::GetProp);
            }
            Target::Super => {
                self.emit(Op::SuperGetKeep);
            }
            Target::Private(c) => {
                self.emit(Op::Dup);
                self.emit(Op::GetPrivate(*c));
            }
            Target::Pattern(_) => return unsupported("a pattern in a compound assignment"),
        }
        Ok(())
    }

    fn parts(t: &Target) -> u32 {
        match t {
            Target::Name(_) | Target::Pattern(_) => 0,
            Target::Named(_) | Target::Private(_) | Target::Ref(_) => 1,
            Target::Keyed => 2,
            Target::Super => 3,
        }
    }

    /// An expression in tail position (15.10.3 HasCallInTailPosition): a call there, in the
    /// branches of `?:`, the right side of `&&`, `||` and `??`, the last of a comma list or a
    /// tagged template, leaves the caller's frame before it runs (PrepareForTailCall).
    pub(crate) fn tail_expr(&mut self, e: &Expr) -> CResult<()> {
        self.guard()?;
        match &e.kind {
            ExprKind::Paren(inner) => self.tail_expr(inner),
            ExprKind::Cond { test, cons, alt } => {
                self.expr(test)?;
                let else_j = self.emit_jump(Op::JumpIfFalse(0));
                self.tail_expr(cons)?;
                let end = self.emit_jump(Op::Jump(0));
                self.patch(else_j);
                self.tail_expr(alt)?;
                self.patch(end);
                Ok(())
            }
            ExprKind::Logical { op, left, right } => {
                self.expr(left)?;
                let j = self.emit_jump(match op {
                    LogicalOp::And => Op::JumpIfFalseKeep(0),
                    LogicalOp::Or => Op::JumpIfTrueKeep(0),
                    LogicalOp::Coalesce => Op::JumpIfNotNullishKeep(0),
                });
                self.tail_expr(right)?;
                self.patch(j);
                Ok(())
            }
            ExprKind::Seq(list) if !list.is_empty() => {
                for x in &list[..list.len() - 1] {
                    self.expr(x)?;
                    self.emit(Op::Pop);
                }
                self.tail_expr(&list[list.len() - 1])
            }
            ExprKind::Call { optional: false, .. } | ExprKind::TaggedTemplate { .. } => {
                self.expr(e)?;
                if let Some(last) = self.ops.last_mut() {
                    *last = match *last {
                        Op::Call(n) => Op::TailCall(n),
                        Op::CallEval(n) => Op::TailCallEval(n),
                        other => other,
                    };
                }
                Ok(())
            }
            _ => self.expr(e),
        }
    }

    /// A name inside a `with` is resolved once, before the right side (13.15.2 step 1.a).
    fn resolve_first<'a>(&mut self, t: Target<'a>) -> Target<'a> {
        match t {
            Target::Name(c) if super::compile::in_with() => {
                self.emit(Op::ResolveRef(c));
                Target::Ref(c)
            }
            t => t,
        }
    }

    fn assign(&mut self, op: AssignOp, target: &Pattern, value: &Expr) -> CResult<()> {
        let t = self.pattern_target(target)?;
        let t = self.resolve_first(t);
        // NamedEvaluation only for an IdentifierRef: `(fn) = function () {}` names nothing
        // (a parenthesized target's span is wider than its name's).
        let name_of = |p: &Pattern| match &p.kind {
            PatKind::Ident(id) if p.span == id.span => Some(id.name.to_string()),
            _ => None,
        };
        match op {
            AssignOp::Assign => {
                // In strict code a name that does not resolve before the right side is a
                // ReferenceError even when the right side makes it (6.2.5.6 step 3.a): the only
                // binding that may appear meanwhile there is a global object's property.
                let check = match (&t, &target.kind) {
                    (Target::Name(c), PatKind::Ident(id)) if self.strict => {
                        let s = self.heap.intern_str(&id.name);
                        (!self.is_known(s)).then_some(*c)
                    }
                    _ => None,
                };
                if let Some(c) = check {
                    self.emit(Op::CheckResolvable(c));
                }
                match name_of(target) {
                    Some(n) => self.named_expr(value, &n)?,
                    None => self.expr(value)?,
                }
                match check {
                    Some(c) => {
                        self.emit(Op::SetNameChecked(c));
                    }
                    None => self.store(&t)?,
                }
            }
            AssignOp::And | AssignOp::Or | AssignOp::Coalesce => {
                self.load_keep(&t)?;
                let j = self.emit_jump(match op {
                    AssignOp::And => Op::JumpIfFalseKeep(0),
                    AssignOp::Or => Op::JumpIfTrueKeep(0),
                    _ => Op::JumpIfNotNullishKeep(0),
                });
                match name_of(target) {
                    Some(n) => self.named_expr(value, &n)?,
                    None => self.expr(value)?,
                }
                self.store(&t)?;
                let end = self.emit_jump(Op::Jump(0));
                self.patch(j);
                // parts old -> old
                for _ in 0..Self::parts(&t) {
                    self.emit(Op::Swap);
                    self.emit(Op::Pop);
                }
                self.patch(end);
            }
            _ => {
                self.load_keep(&t)?;
                self.expr(value)?;
                self.emit(Op::Binary(assign_binop(op).unwrap()));
                self.store(&t)?;
            }
        }
        Ok(())
    }

    fn update(&mut self, op: UpdateOp, prefix: bool, arg: &Expr) -> CResult<()> {
        let t = self.target_base(arg)?;
        let t = self.resolve_first(t);
        self.load_keep(&t)?;
        self.emit(Op::ToNumeric);
        let step = if op == UpdateOp::Inc { Op::Inc } else { Op::Dec };
        if prefix {
            self.emit(step);
            self.store(&t)?;
        } else {
            // parts old -> old parts old
            self.emit(Op::Dup);
            match Self::parts(&t) {
                0 => {}
                1 => {
                    self.emit(Op::Rot3);
                }
                _ => {
                    self.emit(Op::Rot4);
                }
            }
            self.emit(step);
            self.store(&t)?;
            self.emit(Op::Pop);
        }
        Ok(())
    }

    /// Assigns the value on the stack (and pops it) to an assignment target or pattern.
    pub(crate) fn assign_to_pattern(&mut self, p: &Pattern) -> CResult<()> {
        match &p.kind {
            PatKind::Ident(id) => {
                let c = self.name_const(&id.name);
                self.emit(Op::SetName(c));
                self.emit(Op::Pop);
                Ok(())
            }
            PatKind::Expr(e) => {
                // value -> parts value: evaluate the target's base after the value (for-in heads).
                let t = self.target_base(e)?;
                match Self::parts(&t) {
                    0 => {}
                    1 => {
                        self.emit(Op::Swap);
                    }
                    3 => return unsupported("a super property as a for-in/of target"),
                    _ => {
                        // v o k -> o k v
                        self.emit(Op::Rot3);
                        self.emit(Op::Rot3);
                    }
                }
                self.store(&t)?;
                self.emit(Op::Pop);
                Ok(())
            }
            _ => self.destructure(p, BindMode::Put),
        }
    }

    /// After a Resume or YieldStar: on, past the return path its jump goes to (a `return`
    /// of the value received, through the finally blocks around it).
    fn resume_return_path(&mut self, jump: super::compile::Patch) -> CResult<()> {
        let over = self.emit_jump(Op::Jump(0));
        self.patch(jump);
        if self.async_generator {
            // AsyncGeneratorUnwrapYieldResumption (27.6.3.7): a return awaits its value.
            self.emit_await();
        }
        self.return_value();
        self.patch(over);
        Ok(())
    }

    /// `super.x` / `super[e]`: -> [this base key].
    fn super_ref(&mut self, prop: &MemberProp) -> CResult<()> {
        self.emit(Op::SuperThis);
        match prop {
            MemberProp::Ident(i) => {
                let c = self.name_const(&i.name);
                self.emit(Op::Const(c));
            }
            MemberProp::Computed(k) => self.expr(k)?,
            MemberProp::Private(_) => return unsupported("private names (จ2 step 4)"),
        }
        self.emit(Op::SuperRef);
        Ok(())
    }

    /// ClassDefinitionEvaluation (15.7.14): leaves the constructor F on the stack. `given` is
    /// the name NamedEvaluation gives an anonymous class.
    pub(crate) fn class_def(&mut self, c: &Class, given: Option<&str>) -> CResult<()> {
        let saved_strict = self.strict;
        self.strict = true;
        let r = self.class_body(c, given);
        self.strict = saved_strict;
        r
    }

    fn class_body(&mut self, c: &Class, given: Option<&str>) -> CResult<()> {
        let class_name: String = c.id.as_ref().map(|i| i.name.to_string()).or(given.map(|g| g.to_string())).unwrap_or_default();
        self.emit(Op::PushScope);
        self.scopes += 1;
        if let Some(id) = &c.id {
            let k = self.name_const(&id.name);
            self.emit(Op::DeclareConst(k));
        }
        let derived = c.super_class.is_some();
        if let Some(sc) = &c.super_class {
            self.expr(sc)?;
        }
        // The class's PrivateEnvironment (15.7.14 steps 6-7), after the heritage, which sees
        // the outer one: a scope of `#x` bindings, each a new Private Name.
        let mut privates: Vec<String> = Vec::new();
        for el in &c.body {
            let key = match el {
                ClassElement::Method { key, .. } | ClassElement::Field { key, .. } => key,
                _ => continue,
            };
            if let PropKey::Private(id) = key {
                let n = format!("#{}", id.name);
                if !privates.contains(&n) {
                    privates.push(n);
                }
            }
        }
        let private_scope = !privates.is_empty();
        if private_scope {
            self.emit(Op::PushScope);
            self.scopes += 1;
            for n in &privates {
                let k = self.name_const(n);
                self.emit(Op::DeclareConst(k));
                self.emit(Op::NewPrivateName(k));
                self.emit(Op::InitName(k));
            }
        }
        let ctor = c.body.iter().find_map(|e| match e {
            ClassElement::Method { kind: MethodKind::Constructor, is_static: false, func, .. } => Some(func),
            _ => None,
        });
        let kind = CodeKind::ClassConstructor { derived };
        let ctor_idx = match ctor {
            Some(f) => {
                let idx = self.compile_function_named(f, kind, Some(&class_name))?;
                // A class constructor's [[SourceText]] is the whole class (15.7.14 step 13).
                if let Some(code) = std::sync::Arc::get_mut(&mut self.functions[idx as usize]) {
                    code.span = c.span;
                }
                idx
            }
            None => {
                let code = super::compile::default_constructor(self.heap, derived, &class_name, c.span);
                self.functions.push(std::sync::Arc::new(code));
                self.functions.len() as u32 - 1
            }
        };
        self.emit(Op::ClassStart { ctor: ctor_idx, derived });
        for el in &c.body {
            match el {
                ClassElement::Method { kind: MethodKind::Constructor, is_static: false, .. } => {}
                ClassElement::Method { key, kind, is_static, func, .. } => {
                    self.prop_key(key)?;
                    let idx = self.compile_function_code(func, CodeKind::Method)?;
                    self.emit(Op::Closure(idx));
                    let k = match kind {
                        MethodKind::Get => 1,
                        MethodKind::Set => 2,
                        _ => 0,
                    };
                    let private = matches!(key, PropKey::Private(_));
                    self.emit(Op::ClassMethod { kind: k, is_static: *is_static, private });
                }
                ClassElement::Field { key, value, is_static, span } => {
                    let name = self.prop_key(key)?;
                    match value {
                        Some(v) => {
                            let base = self.stack_base;
                            let code = super::compile::compile_field_init(self.heap, v, name.as_deref(), *span, base)?;
                            self.functions.push(std::sync::Arc::new(code));
                            let idx = self.functions.len() as u32 - 1;
                            self.emit(Op::Closure(idx));
                        }
                        None => {
                            self.emit(Op::Undefined);
                        }
                    }
                    let private = matches!(key, PropKey::Private(_));
                    self.emit(Op::ClassField { is_static: *is_static, private });
                }
                ClassElement::StaticBlock { body, span } => {
                    let f = Function {
                        id: None,
                        params: Params::default(),
                        body: body.clone(),
                        is_async: false,
                        is_generator: false,
                        strict: true,
                        span: *span,
                    };
                    let idx = self.compile_function_code(&f, CodeKind::Method)?;
                    self.emit(Op::Closure(idx));
                    self.emit(Op::ClassStaticBlock);
                }
            }
        }
        // The inner binding is initialized by ClassEnd, before the static elements run.
        let inner = match &c.id {
            Some(id) => self.name_const(&id.name),
            None => u32::MAX,
        };
        self.emit(Op::ClassEnd(inner));
        if private_scope {
            self.emit(Op::PopScope);
            self.scopes -= 1;
        }
        self.emit(Op::PopScope);
        self.scopes -= 1;
        Ok(())
    }

    /// Binds the value on the stack (and pops it) to a pattern (13.15.5, 14.3.3, 8.6.2-3):
    /// `Init` initializes declared bindings, `Put` assigns (var declarations, assignment patterns).
    pub(crate) fn destructure(&mut self, p: &Pattern, mode: BindMode) -> CResult<()> {
        self.guard()?;
        match &p.kind {
            PatKind::Ident(id) => {
                let c = self.name_const(&id.name);
                if mode == BindMode::Init {
                    self.emit(Op::InitName(c));
                } else {
                    self.emit(Op::SetName(c));
                    self.emit(Op::Pop);
                }
                Ok(())
            }
            PatKind::Expr(_) => self.assign_to_pattern(p),
            PatKind::Assign { .. } => unsupported("a default outside a pattern"),
            PatKind::Array { elems, rest } => {
                self.emit(Op::GetIterator);
                for el in elems {
                    match el {
                        None => {
                            self.emit(Op::IterStep(0));
                            self.emit(Op::Pop);
                        }
                        Some(el) => self.pattern_element(el, mode, |b, parts| {
                            b.emit(Op::IterStep(parts));
                        })?,
                    }
                }
                if let Some(r) = rest {
                    self.pattern_element(r, mode, |b, parts| {
                        b.emit(Op::IterRest(parts));
                    })?;
                }
                self.emit(Op::IterClose);
                Ok(())
            }
            PatKind::Object { props, rest } => {
                self.emit(Op::RequireCoercible);
                let list = rest.is_some();
                if list {
                    self.emit(Op::NewArray);
                }
                for prop in props {
                    self.prop_key(&prop.key)?;
                    self.pattern_element(&prop.value, mode, |b, parts| {
                        b.emit(Op::PatGet { parts, list });
                    })?;
                    self.emit(Op::Pop);
                }
                if let Some(r) = rest {
                    self.pattern_element(r, mode, |b, parts| {
                        b.emit(Op::PatRest(parts));
                    })?;
                    self.emit(Op::Pop);
                }
                self.emit(Op::Pop);
                Ok(())
            }
        }
    }

    /// One element of a pattern: the target's base first (assignment patterns), then the value
    /// (`fetch` with the number of base values above the iterator or source), the default, the
    /// binding. Leaves the stack as it found it.
    fn pattern_element(&mut self, el: &Pattern, mode: BindMode, fetch: impl FnOnce(&mut Self, u32)) -> CResult<()> {
        let (target, default) = match &el.kind {
            PatKind::Assign { target, default } => (&**target, Some(&**default)),
            _ => (el, None),
        };
        // The target is evaluated (and inside a `with`, a name resolved) before the value is
        // fetched (13.15.5.6, 8.6.3).
        let simple = match &target.kind {
            PatKind::Expr(e) if mode == BindMode::Put => {
                let t = self.target_base(e)?;
                Some(self.resolve_first(t))
            }
            PatKind::Ident(id) if mode == BindMode::Put && super::compile::in_with() => {
                let c = self.name_const(&id.name);
                self.emit(Op::ResolveRef(c));
                Some(Target::Ref(c))
            }
            _ => None,
        };
        let parts = simple.as_ref().map(Self::parts).unwrap_or(0);
        fetch(self, parts);
        if let Some(d) = default {
            let have = self.emit_jump(Op::JumpIfNotUndefinedKeep(0));
            match &target.kind {
                PatKind::Ident(id) => self.named_expr(d, &id.name)?,
                _ => self.expr(d)?,
            }
            self.patch(have);
        }
        match simple {
            Some(t) => {
                self.store(&t)?;
                self.emit(Op::Pop);
                Ok(())
            }
            None => self.destructure(target, mode),
        }
    }
}

/// How a pattern binds: InitializeBinding or PutValue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BindMode {
    Init,
    Put,
}
