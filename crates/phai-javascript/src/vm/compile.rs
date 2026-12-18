//! The compiler: an AST (from จ0's parser) to [`Code`] for the interpreter.
//!
//! One [`Builder`] per function. It keeps a stack of control contexts (loops, labels, switch,
//! finally) so that break, continue and return leave the right scopes and stack values and pass
//! through every finally once (docs/j2.md). Statements are in this file, expressions in
//! `compile_expr.rs`.

use std::collections::HashMap;
use std::sync::Arc;

use super::bytecode::*;
use super::compile_expr::BindMode;
use super::names::{lexical_decls, var_names, LexDecl};
use crate::ast::*;
use crate::runtime::gc::{Heap, StrRef};
use crate::runtime::value::Value;

/// What the compiler cannot do yet (a feature of a later step): the code is refused, never run wrong.
#[derive(Clone, Debug)]
pub struct Unsupported(pub String);

pub type CResult<T> = Result<T, Unsupported>;

pub fn unsupported<T>(what: &str) -> CResult<T> {
    Err(Unsupported(what.to_string()))
}

/// A place to fill in once its target is known.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Patch {
    /// The jump operand of `ops[i]`.
    Op(usize),
    /// `routes[table]` jump number `route`'s pc.
    Route(usize, usize),
}

pub(crate) enum CtlKind {
    /// A loop: continue goes to its continue target.
    Loop { continue_patches: Vec<Patch> },
    /// A labelled statement or a switch: break only.
    Break,
    /// A try with a finally: abrupt exits route through it.
    Finally { table: usize, entry_patches: Vec<Patch> },
}

pub(crate) struct Ctl {
    pub kind: CtlKind,
    pub labels: Vec<Box<str>>,
    /// Whether an unlabelled break stops here (loops and switch).
    pub breakable: bool,
    pub break_patches: Vec<Patch>,
    /// The scope depth and the statement stack height at this context's start.
    pub scopes: u32,
    pub stack: u32,
}

pub struct Builder<'h> {
    pub heap: &'h mut Heap,
    pub(crate) ops: Vec<Op>,
    pub(crate) consts: Vec<Value>,
    const_index: HashMap<Vec<u16>, u32>,
    pub(crate) functions: Vec<Arc<Code>>,
    pub(crate) handlers: Vec<Handler>,
    pub(crate) routes: Vec<FinallyRoutes>,
    pub(crate) positions: Vec<(u32, u32)>,
    pub strict: bool,
    pub kind: CodeKind,
    pub(crate) ctl: Vec<Ctl>,
    /// Lexical scopes pushed since the frame began.
    pub(crate) scopes: u32,
    /// Values statements keep on the stack (for-in iterators, a switch's value, finally's pair).
    pub(crate) stack: u32,
    /// Labels waiting for the statement they label.
    pending_labels: Vec<Box<str>>,
    /// Whether a completion value is kept (scripts and eval).
    pub(crate) completion: bool,
    /// Short-circuit jumps of the optional chains being compiled, innermost last.
    pub(crate) optional_shorts: Vec<Vec<Patch>>,
    /// Where the stack was when compiling began (nested functions inherit it): the compiler
    /// recurses over the tree, so it stops before [`MAX_COMPILE_STACK`] bytes are used.
    pub(crate) stack_base: usize,
    /// The body of an async generator: `yield` and `return` await their operands (15.5.5, 14.10.1).
    pub(crate) async_generator: bool,
    pub(crate) templates: Vec<Vec<(Option<u32>, u32)>>,
}

/// The most stack the compiler uses before it refuses the code as nested too deeply.
pub const MAX_COMPILE_STACK: usize = 512 * 1024;

pub(crate) fn stack_addr() -> usize {
    let x = 0u8;
    std::hint::black_box(&x) as *const u8 as usize
}

impl<'h> Builder<'h> {
    pub fn new(heap: &'h mut Heap, kind: CodeKind, strict: bool) -> Self {
        Builder {
            heap,
            ops: Vec::new(),
            consts: Vec::new(),
            const_index: HashMap::new(),
            functions: Vec::new(),
            handlers: Vec::new(),
            routes: Vec::new(),
            positions: Vec::new(),
            strict,
            kind,
            ctl: Vec::new(),
            scopes: 0,
            stack: 0,
            pending_labels: Vec::new(),
            completion: matches!(kind, CodeKind::Script | CodeKind::Eval),
            optional_shorts: Vec::new(),
            stack_base: stack_addr(),
            async_generator: false,
            templates: Vec::new(),
        }
    }

    /// `Await` and the resumption after it: the awaited value, or the reason thrown here.
    pub(crate) fn emit_await(&mut self) {
        self.emit(Op::Await);
        let r = self.emit_jump(Op::Resume(0));
        self.patch(r);
    }

    pub(crate) fn emit(&mut self, op: Op) -> usize {
        self.ops.push(op);
        self.ops.len() - 1
    }

    pub(crate) fn pc(&self) -> u32 {
        self.ops.len() as u32
    }

    /// Emits a jump whose target is filled in by [`Builder::patch`].
    pub(crate) fn emit_jump(&mut self, op: Op) -> Patch {
        Patch::Op(self.emit(op))
    }

    pub(crate) fn patch_to(&mut self, p: Patch, target: u32) {
        match p {
            Patch::Op(i) => {
                self.ops[i] = match self.ops[i] {
                    Op::Jump(_) => Op::Jump(target),
                    Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
                    Op::JumpIfTrue(_) => Op::JumpIfTrue(target),
                    Op::JumpIfFalseKeep(_) => Op::JumpIfFalseKeep(target),
                    Op::JumpIfTrueKeep(_) => Op::JumpIfTrueKeep(target),
                    Op::JumpIfNotNullishKeep(_) => Op::JumpIfNotNullishKeep(target),
                    Op::JumpIfNullishKeep(_) => Op::JumpIfNullishKeep(target),
                    Op::JumpIfNotUndefinedKeep(_) => Op::JumpIfNotUndefinedKeep(target),
                    Op::ForInNext(_) => Op::ForInNext(target),
                    Op::ForOfNext(_) => Op::ForOfNext(target),
                    Op::Resume(_) => Op::Resume(target),
                    Op::YieldStar(_) => Op::YieldStar(target),
                    Op::AsyncIterResult(_) => Op::AsyncIterResult(target),
                    Op::AsyncCloseCall(_) => Op::AsyncCloseCall(target),
                    Op::AsyncUnwrapReturn(_) => Op::AsyncUnwrapReturn(target),
                    other => panic!("not a jump: {:?}", other),
                }
            }
            Patch::Route(t, r) => match &mut self.routes[t].jumps[r] {
                Route::Pc { pc, .. } => *pc = target,
                Route::Outer { finally_pc, .. } => *finally_pc = target,
            },
        }
    }

    pub(crate) fn patch(&mut self, p: Patch) {
        let here = self.pc();
        self.patch_to(p, here);
    }

    /// The constant index of a string (interned: names and string literals alike).
    pub(crate) fn str_const(&mut self, units: &[u16]) -> u32 {
        if let Some(&i) = self.const_index.get(units) {
            return i;
        }
        let s = self.heap.intern_units(units);
        self.consts.push(Value::String(s));
        let i = self.consts.len() as u32 - 1;
        self.const_index.insert(units.to_vec(), i);
        i
    }

    pub(crate) fn name_const(&mut self, name: &str) -> u32 {
        let units: Vec<u16> = name.encode_utf16().collect();
        self.str_const(&units)
    }

    pub(crate) fn name_ref(&mut self, name: &str) -> StrRef {
        self.heap.intern_str(name)
    }

    pub(crate) fn value_const(&mut self, v: Value) -> u32 {
        self.consts.push(v);
        self.consts.len() as u32 - 1
    }

    pub(crate) fn mark_position(&mut self, span: crate::error::Span) {
        let pc = self.pc();
        match self.positions.last_mut() {
            Some(last) if last.0 == pc => last.1 = span.start as u32,
            _ => self.positions.push((pc, span.start as u32)),
        }
    }

    /// Finishes the code.
    pub(crate) fn finish(self, decls: Decls, name: Option<StrRef>, length: u32, span: crate::error::Span, is_async: bool, is_generator: bool) -> Code {
        Code {
            kind: self.kind,
            strict: self.strict,
            is_async,
            is_generator,
            ops: self.ops,
            consts: self.consts,
            functions: self.functions,
            handlers: self.handlers,
            routes: self.routes,
            decls,
            name,
            length,
            span,
            source: None,
            positions: self.positions,
            field_init: false,
            templates: self.templates,
            template_objects: std::sync::Mutex::new(Vec::new()),
            traced_in: std::sync::atomic::AtomicU64::new(0),
        }
    }

    // ------------------------------------------------------------------ scopes

    /// Pushes a block scope and declares its lexical names (and instantiates its functions:
    /// 14.2.3 BlockDeclarationInstantiation). Returns whether a scope was pushed.
    pub(crate) fn enter_block(&mut self, body: &[Stmt]) -> CResult<bool> {
        let mut decls = Vec::new();
        lexical_decls(body, false, &mut decls);
        if decls.is_empty() {
            return Ok(false);
        }
        self.emit(Op::PushScope);
        self.scopes += 1;
        let mut functions = Vec::new();
        for d in &decls {
            match d {
                LexDecl::Var { names, is_const } => {
                    for n in names {
                        let c = self.name_const(&n.name);
                        self.emit(if *is_const { Op::DeclareConst(c) } else { Op::DeclareLet(c) });
                    }
                }
                LexDecl::Class(id) => {
                    let c = self.name_const(&id.name);
                    self.emit(Op::DeclareLet(c));
                }
                LexDecl::Function(f) => {
                    if let Some(id) = &f.id {
                        let c = self.name_const(&id.name);
                        self.emit(Op::DeclareLet(c));
                        functions.push(*f);
                    }
                }
            }
        }
        // Functions are initialized at the block's start (hoisted within it); the last of a name wins.
        for f in functions {
            let idx = self.compile_function_code(f, CodeKind::Normal)?;
            self.emit(Op::Closure(idx));
            let c = self.name_const(&f.id.as_ref().unwrap().name);
            self.emit(Op::InitName(c));
        }
        Ok(true)
    }

    pub(crate) fn leave_block(&mut self, pushed: bool) {
        if pushed {
            self.emit(Op::PopScope);
            self.scopes -= 1;
        }
    }

    // ------------------------------------------------------------------ statements

    pub(crate) fn statements(&mut self, list: &[Stmt]) -> CResult<()> {
        for s in list {
            self.statement(s)?;
        }
        Ok(())
    }

    /// Refuses code nested so deeply that compiling it would run out of stack.
    pub(crate) fn guard(&self) -> CResult<()> {
        if stack_addr().abs_diff(self.stack_base) > MAX_COMPILE_STACK {
            return unsupported("the code is nested too deeply to compile");
        }
        Ok(())
    }

    pub(crate) fn statement(&mut self, s: &Stmt) -> CResult<()> {
        self.guard()?;
        self.mark_position(s.span);
        let labels = std::mem::take(&mut self.pending_labels);
        match &s.kind {
            StmtKind::Empty | StmtKind::Debugger => {}
            StmtKind::Expr { expr, .. } => {
                self.expr(expr)?;
                if self.completion {
                    self.emit(Op::SetCompletion);
                } else {
                    self.emit(Op::Pop);
                }
            }
            StmtKind::Block(body) => {
                self.labelled_block(labels, |b| {
                    let pushed = b.enter_block(body)?;
                    b.statements(body)?;
                    b.leave_block(pushed);
                    Ok(())
                })?;
            }
            StmtKind::Var(d) => self.var_decl(d)?,
            StmtKind::Function(f) => {
                // Hoisted: made at the scope's start. B.3.2.1 (a block function's var binding in
                // sloppy code) is step 5 of docs/j2.md.
                let _ = f;
            }
            StmtKind::Class(c) => {
                self.class_def(c, None)?;
                let k = self.name_const(&c.id.as_ref().expect("a class declaration has a name").name);
                self.emit(Op::InitName(k));
            }
            StmtKind::If { test, cons, alt } => {
                if self.completion {
                    self.emit(Op::Undefined);
                    self.emit(Op::SetCompletion);
                }
                self.labelled_block(labels, |b| {
                    b.expr(test)?;
                    let else_jump = b.emit_jump(Op::JumpIfFalse(0));
                    b.statement(cons)?;
                    if let Some(alt) = alt {
                        let end = b.emit_jump(Op::Jump(0));
                        b.patch(else_jump);
                        b.statement(alt)?;
                        b.patch(end);
                    } else {
                        b.patch(else_jump);
                    }
                    Ok(())
                })?;
            }
            StmtKind::While { test, body } => {
                self.loop_completion_start();
                let top = self.pc();
                self.push_loop(labels);
                self.expr(test)?;
                let exit = self.emit_jump(Op::JumpIfFalse(0));
                self.statement(body)?;
                self.patch_continues(top);
                self.emit(Op::LoopHint);
                self.emit(Op::Jump(top));
                self.patch(exit);
                self.pop_ctl();
            }
            StmtKind::DoWhile { body, test } => {
                self.loop_completion_start();
                let top = self.pc();
                self.push_loop(labels);
                self.statement(body)?;
                let cont = self.pc();
                self.patch_continues(cont);
                self.expr(test)?;
                self.emit(Op::LoopHint);
                self.emit(Op::JumpIfTrue(top));
                self.pop_ctl();
            }
            StmtKind::For { init, test, update, body } => self.for_statement(labels, init, test, update, body)?,
            StmtKind::ForIn { left, right, body } => self.for_in(labels, left, right, body, false, false)?,
            StmtKind::ForOf { left, right, body, is_await } => self.for_in(labels, left, right, body, true, *is_await)?,
            StmtKind::Continue(label) => self.jump_out(label.as_ref().map(|l| &*l.name), true)?,
            StmtKind::Break(label) => self.jump_out(label.as_ref().map(|l| &*l.name), false)?,
            StmtKind::Return(arg) => {
                match arg {
                    Some(e) => {
                        self.expr(e)?;
                        if self.async_generator {
                            self.emit_await();
                        }
                    }
                    None => {
                        self.emit(Op::Undefined);
                    }
                }
                self.return_value();
            }
            StmtKind::Throw(e) => {
                self.expr(e)?;
                self.emit(Op::Throw);
            }
            StmtKind::Labeled { label, body } => {
                let mut labels = labels;
                labels.push(label.name.clone());
                match &body.kind {
                    // A labelled loop takes its labels as its own (continue L works).
                    StmtKind::While { .. }
                    | StmtKind::DoWhile { .. }
                    | StmtKind::For { .. }
                    | StmtKind::ForIn { .. }
                    | StmtKind::ForOf { .. }
                    | StmtKind::Labeled { .. } => {
                        self.pending_labels = labels;
                        self.statement(body)?;
                    }
                    _ => {
                        self.ctl.push(Ctl {
                            kind: CtlKind::Break,
                            labels,
                            breakable: false,
                            break_patches: Vec::new(),
                            scopes: self.scopes,
                            stack: self.stack,
                        });
                        self.statement(body)?;
                        self.pop_ctl();
                    }
                }
            }
            StmtKind::Switch { discriminant, cases } => self.switch(labels, discriminant, cases)?,
            StmtKind::Try { block, handler, finalizer } => self.try_statement(labels, block, handler, finalizer)?,
            StmtKind::With { object, body } => {
                self.expr(object)?;
                self.emit(Op::PushWith);
                self.scopes += 1;
                if self.completion {
                    self.emit(Op::Undefined);
                    self.emit(Op::SetCompletion);
                }
                self.labelled_block(labels, |b| b.statement(body))?;
                self.emit(Op::PopScope);
                self.scopes -= 1;
            }
            // A module's imports are bindings InitializeEnvironment makes (vm/module.rs).
            StmtKind::Import(_) => {}
            StmtKind::Export(e) => match &**e {
                ExportDecl::Named { .. } | ExportDecl::All { .. } => {}
                ExportDecl::Decl(d) => self.statement(d)?,
                ExportDecl::Default(d) => match &d.kind {
                    // Hoisted: InitializeEnvironment makes it (bound to "*default*" when anonymous).
                    StmtKind::Function(_) => {}
                    StmtKind::Class(c) if c.id.is_none() => {
                        self.class_def(c, Some("default"))?;
                        let k = self.name_const("*default*");
                        self.emit(Op::InitName(k));
                    }
                    StmtKind::Expr { expr, .. } => {
                        // 16.2.3.7: `export default AssignmentExpression;`
                        self.named_expr(expr, "default")?;
                        let k = self.name_const("*default*");
                        self.emit(Op::InitName(k));
                    }
                    _ => self.statement(d)?,
                },
            },
        }
        Ok(())
    }

    /// A block or if that labels may break out of.
    fn labelled_block(&mut self, labels: Vec<Box<str>>, f: impl FnOnce(&mut Self) -> CResult<()>) -> CResult<()> {
        if labels.is_empty() {
            return f(self);
        }
        self.ctl.push(Ctl {
            kind: CtlKind::Break,
            labels,
            breakable: false,
            break_patches: Vec::new(),
            scopes: self.scopes,
            stack: self.stack,
        });
        f(self)?;
        self.pop_ctl();
        Ok(())
    }

    /// 14.7.1.1 LoopEvaluation's V = undefined: a loop's completion starts as undefined.
    fn loop_completion_start(&mut self) {
        if self.completion {
            self.emit(Op::Undefined);
            self.emit(Op::SetCompletion);
        }
    }

    fn push_loop(&mut self, labels: Vec<Box<str>>) {
        self.ctl.push(Ctl {
            kind: CtlKind::Loop { continue_patches: Vec::new() },
            labels,
            breakable: true,
            break_patches: Vec::new(),
            scopes: self.scopes,
            stack: self.stack,
        });
    }

    fn patch_continues(&mut self, target: u32) {
        let patches = match &mut self.ctl.last_mut().unwrap().kind {
            CtlKind::Loop { continue_patches } => std::mem::take(continue_patches),
            _ => unreachable!(),
        };
        for p in patches {
            self.patch_to(p, target);
        }
    }

    /// Ends the innermost context: its breaks go here.
    fn pop_ctl(&mut self) {
        let c = self.ctl.pop().unwrap();
        for p in c.break_patches {
            self.patch(p);
        }
    }

    /// break or continue (with an optional label): through every finally on the way.
    fn jump_out(&mut self, label: Option<&str>, is_continue: bool) -> CResult<()> {
        // Find the target context.
        let mut target = None;
        for i in (0..self.ctl.len()).rev() {
            let c = &self.ctl[i];
            let matches = match label {
                Some(l) => c.labels.iter().any(|x| &**x == l),
                None => c.breakable,
            };
            let ok = matches && (!is_continue || matches!(c.kind, CtlKind::Loop { .. }));
            if ok {
                target = Some(i);
                break;
            }
        }
        let Some(t) = target else { return unsupported("break or continue without a target") };
        let (t_scopes, t_stack) = (self.ctl[t].scopes, self.ctl[t].stack);
        // The finally contexts between, innermost first.
        let finallys: Vec<usize> =
            (t + 1..self.ctl.len()).rev().filter(|&i| matches!(self.ctl[i].kind, CtlKind::Finally { .. })).collect();
        if finallys.is_empty() {
            self.leave_to(t_scopes, t_stack);
            let p = self.emit_jump(Op::Jump(0));
            self.add_exit_patch(t, p, is_continue);
            return Ok(());
        }
        // Leave to the innermost finally's level, enter it with a jump route.
        let first = finallys[0];
        let (f_scopes, f_stack) = (self.ctl[first].scopes, self.ctl[first].stack);
        self.leave_to(f_scopes, f_stack);
        let mut route_in_first = 0u32;
        for (n, &fi) in finallys.iter().enumerate() {
            let table = match &self.ctl[fi].kind {
                CtlKind::Finally { table, .. } => *table,
                _ => unreachable!(),
            };
            let (scopes, stack) = (self.ctl[fi].scopes, self.ctl[fi].stack);
            let route_no = self.routes[table].jumps.len();
            if n == 0 {
                route_in_first = route_no as u32;
            }
            if let Some(&outer) = finallys.get(n + 1) {
                let (os, ost) = (self.ctl[outer].scopes, self.ctl[outer].stack);
                let outer_table = match &self.ctl[outer].kind {
                    CtlKind::Finally { table, .. } => *table,
                    _ => unreachable!(),
                };
                let outer_route = self.routes[outer_table].jumps.len() as u32;
                self.routes[table].jumps.push(Route::Outer {
                    finally_pc: 0,
                    route: outer_route,
                    scopes: scopes - os,
                    pops: stack - ost,
                });
                if let CtlKind::Finally { entry_patches, .. } = &mut self.ctl[outer].kind {
                    entry_patches.push(Patch::Route(table, route_no));
                }
            } else {
                self.routes[table].jumps.push(Route::Pc { pc: 0, scopes: scopes - t_scopes, pops: stack - t_stack });
                self.add_exit_patch(t, Patch::Route(table, route_no), is_continue);
            }
        }
        self.emit(Op::PushJump(route_in_first));
        let p = self.emit_jump(Op::Jump(0));
        if let CtlKind::Finally { entry_patches, .. } = &mut self.ctl[first].kind {
            entry_patches.push(p);
        }
        Ok(())
    }

    fn add_exit_patch(&mut self, t: usize, p: Patch, is_continue: bool) {
        if is_continue {
            if let CtlKind::Loop { continue_patches } = &mut self.ctl[t].kind {
                continue_patches.push(p);
            }
        } else {
            self.ctl[t].break_patches.push(p);
        }
    }

    /// Pops scopes and statement stack values down to a level.
    fn leave_to(&mut self, scopes: u32, stack: u32) {
        for _ in scopes..self.scopes {
            self.emit(Op::PopScope);
        }
        for _ in stack..self.stack {
            self.emit(Op::PopClose);
        }
    }

    /// `return` with the value on the stack: through the finallys, or straight out.
    pub(crate) fn return_value(&mut self) {
        let finallys: Vec<usize> =
            (0..self.ctl.len()).rev().filter(|&i| matches!(self.ctl[i].kind, CtlKind::Finally { .. })).collect();
        if finallys.is_empty() {
            self.emit(Op::Return);
            return;
        }
        let first = finallys[0];
        let (f_scopes, f_stack) = (self.ctl[first].scopes, self.ctl[first].stack);
        // Drop the statement values under the return value.
        for _ in f_stack..self.stack {
            self.emit(Op::Swap);
            self.emit(Op::PopClose);
        }
        for _ in f_scopes..self.scopes {
            self.emit(Op::PopScope);
        }
        for (n, &fi) in finallys.iter().enumerate() {
            let table = match &self.ctl[fi].kind {
                CtlKind::Finally { table, .. } => *table,
                _ => unreachable!(),
            };
            if self.routes[table].ret.is_some() {
                continue;
            }
            if let Some(&outer) = finallys.get(n + 1) {
                let (scopes, stack) = (self.ctl[fi].scopes, self.ctl[fi].stack);
                let (os, ost) = (self.ctl[outer].scopes, self.ctl[outer].stack);
                self.routes[table].ret = Some(Route::Outer { finally_pc: 0, route: 0, scopes: scopes - os, pops: stack - ost });
                // Its finally_pc is filled when the outer finally's entry is known.
                if let CtlKind::Finally { entry_patches, .. } = &mut self.ctl[outer].kind {
                    entry_patches.push(Patch::Route(usize::MAX - table, 0));
                }
            }
        }
        self.emit(Op::PushReturn);
        let p = self.emit_jump(Op::Jump(0));
        if let CtlKind::Finally { entry_patches, .. } = &mut self.ctl[first].kind {
            entry_patches.push(p);
        }
    }

    fn var_decl(&mut self, d: &VarDecl) -> CResult<()> {
        for dec in &d.decls {
            match d.kind {
                VarKind::Var => {
                    let Some(init) = &dec.init else { continue };
                    self.initialize_target(&dec.target, init, false)?;
                }
                VarKind::Let | VarKind::Const => {
                    match &dec.init {
                        Some(init) => self.initialize_target(&dec.target, init, true)?,
                        None => {
                            // `let x;` initializes x to undefined.
                            self.emit(Op::Undefined);
                            self.bind_pattern(&dec.target, true)?;
                        }
                    }
                }
                VarKind::Using | VarKind::AwaitUsing => return unsupported("using declarations (จ6)"),
            }
        }
        Ok(())
    }

    /// `target = init` of a declaration: evaluates init (naming an anonymous function after a
    /// plain name: NamedEvaluation) and binds it.
    fn initialize_target(&mut self, target: &Pattern, init: &Expr, lexical: bool) -> CResult<()> {
        if let PatKind::Ident(id) = &target.kind {
            self.named_expr(init, &id.name)?;
        } else {
            self.expr(init)?;
        }
        self.bind_pattern(target, lexical)
    }

    /// Binds the value on the stack (and pops it) to a pattern: InitializeBinding for lexical
    /// declarations, PutValue for var.
    pub(crate) fn bind_pattern(&mut self, target: &Pattern, lexical: bool) -> CResult<()> {
        self.destructure(target, if lexical { BindMode::Init } else { BindMode::Put })
    }

    fn for_statement(
        &mut self,
        labels: Vec<Box<str>>,
        init: &Option<ForInit>,
        test: &Option<Box<Expr>>,
        update: &Option<Box<Expr>>,
        body: &Stmt,
    ) -> CResult<()> {
        // `for (let ...)`: a scope of its own, copied each iteration (14.7.4.2).
        let mut per_iteration = false;
        let mut pushed = false;
        if let Some(ForInit::Var(d)) = init {
            if d.kind != VarKind::Var {
                self.emit(Op::PushScope);
                self.scopes += 1;
                pushed = true;
                let mut names = Vec::new();
                for dec in &d.decls {
                    dec.target.bound_names(&mut names);
                }
                for n in &names {
                    let c = self.name_const(&n.name);
                    self.emit(if d.kind == VarKind::Const { Op::DeclareConst(c) } else { Op::DeclareLet(c) });
                }
                per_iteration = d.kind == VarKind::Let;
            }
        }
        match init {
            Some(ForInit::Var(d)) => self.var_decl(d)?,
            Some(ForInit::Expr(e)) => {
                self.expr(e)?;
                self.emit(Op::Pop);
            }
            None => {}
        }
        self.loop_completion_start();
        if per_iteration {
            self.emit(Op::CopyScope);
        }
        let top = self.pc();
        self.push_loop(labels);
        let exit = match test {
            Some(t) => {
                self.expr(t)?;
                Some(self.emit_jump(Op::JumpIfFalse(0)))
            }
            None => None,
        };
        self.statement(body)?;
        let cont = self.pc();
        self.patch_continues(cont);
        if per_iteration {
            self.emit(Op::CopyScope);
        }
        if let Some(u) = update {
            self.expr(u)?;
            self.emit(Op::Pop);
        }
        self.emit(Op::LoopHint);
        self.emit(Op::Jump(top));
        if let Some(e) = exit {
            self.patch(e);
        }
        self.pop_ctl();
        if pushed {
            self.emit(Op::PopScope);
            self.scopes -= 1;
        }
        Ok(())
    }

    /// for-in and for-of (14.7.5): the head, then a loop over the keys or the iterator.
    fn for_in(&mut self, labels: Vec<Box<str>>, left: &ForHead, right: &Expr, body: &Stmt, of: bool, is_await: bool) -> CResult<()> {
        // ForIn/OfHeadEvaluation (14.7.5.6): the right side sees the left's names in their TDZ.
        let lexical_names: Vec<(Box<str>, bool)> = match left {
            ForHead::Var(d) if d.kind != VarKind::Var => {
                let mut names = Vec::new();
                for dec in &d.decls {
                    dec.target.bound_names(&mut names);
                }
                names.iter().map(|n| (n.name.clone(), d.kind != VarKind::Let)).collect()
            }
            _ => Vec::new(),
        };
        // B.3.5: `for (var x = init in o)` evaluates init first.
        if let ForHead::Var(d) = left {
            if d.kind == VarKind::Var {
                if let Some(init) = &d.decls[0].init {
                    self.initialize_target(&d.decls[0].target, init, false)?;
                }
            }
        }
        if !lexical_names.is_empty() {
            self.emit(Op::PushScope);
            for (n, _) in &lexical_names {
                let c = self.name_const(n);
                self.emit(Op::DeclareLet(c));
            }
            self.expr(right)?;
            self.emit(Op::PopScope);
        } else {
            self.expr(right)?;
        }
        self.loop_completion_start();
        self.emit(if is_await {
            Op::GetAsyncIterator
        } else if of {
            Op::GetIterator
        } else {
            Op::ForInStart
        });
        self.stack += 1;
        let top = self.pc();
        self.push_loop(labels);
        let exit = if is_await {
            // ForIn/OfBodyEvaluation (14.7.5.7) with async: next(), awaited, then its result.
            self.emit(Op::AsyncIterNext);
            self.emit_await();
            self.emit_jump(Op::AsyncIterResult(0))
        } else {
            self.emit_jump(if of { Op::ForOfNext(0) } else { Op::ForInNext(0) })
        };
        // iterator key: bind the key in a fresh scope for let/const.
        if !lexical_names.is_empty() {
            self.emit(Op::PushScope);
            self.scopes += 1;
            for (n, is_const) in &lexical_names {
                let c = self.name_const(n);
                self.emit(if *is_const { Op::DeclareConst(c) } else { Op::DeclareLet(c) });
            }
        }
        match left {
            ForHead::Var(d) => self.bind_pattern(&d.decls[0].target, d.kind != VarKind::Var)?,
            ForHead::Pattern(p) => self.assign_to_pattern(p)?,
        }
        self.statement(body)?;
        if !lexical_names.is_empty() {
            self.emit(Op::PopScope);
            self.scopes -= 1;
        }
        self.patch_continues(top);
        self.emit(Op::LoopHint);
        self.emit(Op::Jump(top));
        // ForInNext jumps here with the iterator popped; breaks come with it still there.
        let done = self.pc();
        self.patch_to(exit, done);
        let after = self.emit_jump(Op::Jump(0));
        let c = self.ctl.pop().unwrap();
        for p in c.break_patches {
            self.patch(p);
        }
        // A break leaves the iterator on the stack (its context's stack level is above it):
        // for-of closes it (14.7.5.7 step k).
        if is_await {
            // AsyncIteratorClose (7.4.13): return() called and its result awaited.
            let skip = self.emit_jump(Op::AsyncCloseCall(0));
            self.emit_await();
            self.emit(Op::AsyncCloseCheck);
            self.patch(skip);
        } else {
            self.emit(if of { Op::IterClose } else { Op::Pop });
        }
        self.patch(after);
        self.stack -= 1;
        Ok(())
    }

    fn switch(&mut self, labels: Vec<Box<str>>, disc: &Expr, cases: &[SwitchCase]) -> CResult<()> {
        self.expr(disc)?;
        self.stack += 1;
        if self.completion {
            self.emit(Op::Undefined);
            self.emit(Op::SetCompletion);
        }
        // The case block is one scope.
        let all: Vec<Stmt> = cases.iter().flat_map(|c| c.body.iter().cloned()).collect();
        let pushed = self.enter_block(&all)?;
        self.ctl.push(Ctl {
            kind: CtlKind::Break,
            labels,
            breakable: true,
            break_patches: Vec::new(),
            scopes: self.scopes - pushed as u32,
            stack: self.stack,
        });
        // Tests in order; each match jumps to its body.
        let mut body_jumps = Vec::new();
        for c in cases {
            if let Some(t) = &c.test {
                self.emit(Op::Dup);
                self.expr(t)?;
                self.emit(Op::Binary(BinOp::StrictEq));
                body_jumps.push(Some(self.emit_jump(Op::JumpIfTrue(0))));
            } else {
                body_jumps.push(None);
            }
        }
        let default_jump = self.emit_jump(Op::Jump(0));
        let mut default_pc = None;
        for (c, j) in cases.iter().zip(body_jumps) {
            match j {
                Some(j) => self.patch(j),
                None => default_pc = Some(self.pc()),
            }
            self.statements(&c.body)?;
        }
        let end = self.pc();
        self.patch_to(default_jump, default_pc.unwrap_or(end));
        // Breaks leave to the switch's level: its scope popped... the context's scopes count
        // excludes the case block's scope, so leave_to has popped it; pop it here on fallthrough.
        let fall_end = self.emit_jump(Op::Jump(0));
        let c = self.ctl.pop().unwrap();
        for p in c.break_patches {
            self.patch(p);
        }
        // From a break: the scope is already gone; make both paths alike.
        let from_break_done = self.emit_jump(Op::Jump(0));
        self.patch(fall_end);
        if pushed {
            self.emit(Op::PopScope);
        }
        self.patch(from_break_done);
        if pushed {
            self.scopes -= 1;
        }
        self.emit(Op::Pop);
        self.stack -= 1;
        Ok(())
    }

    fn try_statement(
        &mut self,
        labels: Vec<Box<str>>,
        block: &[Stmt],
        handler: &Option<CatchClause>,
        finalizer: &Option<Vec<Stmt>>,
    ) -> CResult<()> {
        if self.completion {
            self.emit(Op::Undefined);
            self.emit(Op::SetCompletion);
        }
        if !labels.is_empty() {
            self.ctl.push(Ctl {
                kind: CtlKind::Break,
                labels,
                breakable: false,
                break_patches: Vec::new(),
                scopes: self.scopes,
                stack: self.stack,
            });
        }
        let start_scopes = self.scopes;
        let start_stack = self.stack;
        let table = if finalizer.is_some() {
            self.routes.push(FinallyRoutes::default());
            let t = self.routes.len() - 1;
            self.ctl.push(Ctl {
                kind: CtlKind::Finally { table: t, entry_patches: Vec::new() },
                labels: Vec::new(),
                breakable: false,
                break_patches: Vec::new(),
                scopes: start_scopes,
                stack: start_stack,
            });
            Some(t)
        } else {
            None
        };
        let try_start = self.pc();
        let pushed = self.enter_block(block)?;
        self.statements(block)?;
        self.leave_block(pushed);
        let try_end = self.pc();
        let mut to_finally = Vec::new();
        if let Some(h) = handler {
            let skip = self.emit_jump(Op::Jump(0));
            let catch_pc = self.pc();
            self.handlers.push(Handler {
                start: try_start,
                end: try_end,
                handler: catch_pc,
                stack: start_stack,
                scopes: start_scopes,
                finally: false,
            });
            // The exception is on the stack: bind it in the catch's scope.
            self.emit(Op::PushScope);
            self.scopes += 1;
            match &h.param {
                Some(p) => {
                    let mut names = Vec::new();
                    p.bound_names(&mut names);
                    for n in &names {
                        let c = self.name_const(&n.name);
                        self.emit(Op::DeclareLet(c));
                    }
                    self.bind_pattern(p, true)?;
                }
                None => {
                    self.emit(Op::Pop);
                }
            }
            let pushed = self.enter_block(&h.body)?;
            self.statements(&h.body)?;
            self.leave_block(pushed);
            self.emit(Op::PopScope);
            self.scopes -= 1;
            if finalizer.is_none() {
                self.patch(skip);
            } else {
                to_finally.push(skip);
            }
        }
        if let (Some(f), Some(table)) = (finalizer, table) {
            let protected_end = self.pc();
            // Normal way in.
            for p in to_finally {
                self.patch(p);
            }
            self.emit(Op::PushNormal);
            let entry = self.pc();
            self.handlers.push(Handler {
                start: try_start,
                end: protected_end,
                handler: entry,
                stack: start_stack,
                scopes: start_scopes,
                finally: true,
            });
            let ctl = self.ctl.pop().unwrap();
            if let CtlKind::Finally { entry_patches, .. } = ctl.kind {
                for p in entry_patches {
                    match p {
                        // A return route of an inner finally: table encoded as usize::MAX - t.
                        Patch::Route(t, 0) if t > usize::MAX / 2 => {
                            let inner = usize::MAX - t;
                            if let Some(Route::Outer { finally_pc, .. }) = &mut self.routes[inner].ret {
                                *finally_pc = entry;
                            }
                        }
                        p => self.patch_to(p, entry),
                    }
                }
            }
            // In the finally: the completion pair is on the stack; the completion value of
            // the try is kept (UpdateEmpty: a normal finally does not change it).
            self.stack += 2;
            let saved_completion = self.completion;
            if self.completion {
                // A finally's own expression statements do not become the try's value.
                self.completion = false;
                let pushed = self.enter_block(f)?;
                self.statements(f)?;
                self.leave_block(pushed);
                self.completion = saved_completion;
            } else {
                let pushed = self.enter_block(f)?;
                self.statements(f)?;
                self.leave_block(pushed);
            }
            self.stack -= 2;
            self.emit(Op::EndFinally(table as u32));
        } else if handler.is_none() {
            return unsupported("try without catch or finally");
        }
        if let Some(c) = self.ctl.last() {
            if matches!(c.kind, CtlKind::Break) && !c.labels.is_empty() && c.stack == start_stack && c.scopes == start_scopes {
                // the label context pushed above
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------- entry points

impl<'h> Builder<'h> {
    /// Compiles a function's code and adds it to `functions`; returns its index.
    pub(crate) fn compile_function_code(&mut self, f: &Function, kind: CodeKind) -> CResult<u32> {
        self.compile_function_named(f, kind, None)
    }

    /// The same, with the name NamedEvaluation or a property key gives it (when it has none).
    pub(crate) fn compile_function_named(&mut self, f: &Function, kind: CodeKind, name: Option<&str>) -> CResult<u32> {
        let base = self.stack_base;
        let code = compile_function_at(self.heap, f, kind, name, base)?;
        self.functions.push(Arc::new(code));
        Ok(self.functions.len() as u32 - 1)
    }
}

/// The declarations of a function body (for FunctionDeclarationInstantiation).
fn function_decls(heap: &mut Heap, params: &Params, body: &[Stmt], arrow: bool) -> Decls {
    let mut d = Decls::default();
    let mut pnames = Vec::new();
    for p in &params.items {
        p.bound_names(&mut pnames);
    }
    if let Some(r) = &params.rest {
        r.bound_names(&mut pnames);
    }
    d.params = pnames.iter().map(|n| heap.intern_str(&n.name)).collect();
    d.simple_params = params.is_simple();
    d.has_parameter_expressions = !d.simple_params;
    let mut vnames = Vec::new();
    let mut functions = Vec::new();
    var_names(body, &mut vnames, &mut functions);
    for v in vnames {
        let s = heap.intern_str(&v.name);
        if !d.vars.contains(&s) && !d.params.contains(&s) {
            d.vars.push(s);
        }
    }
    let mut lex = Vec::new();
    lexical_decls(body, true, &mut lex);
    for l in lex {
        match l {
            LexDecl::Var { names, is_const } => {
                for n in names {
                    d.lexicals.push((heap.intern_str(&n.name), is_const));
                }
            }
            LexDecl::Class(id) => d.lexicals.push((heap.intern_str(&id.name), false)),
            LexDecl::Function(_) => {}
        }
    }
    let _ = functions;
    // `arguments` is needed unless an arrow, or a parameter or lexical name or function is "arguments".
    let args = heap.intern_str("arguments");
    d.needs_arguments = !arrow && !d.params.contains(&args) && !d.lexicals.iter().any(|l| l.0 == args);
    d
}

/// Compiles one function (declaration, expression or method) to its Code.
pub fn compile_function(heap: &mut Heap, f: &Function, kind: CodeKind, given_name: Option<&str>) -> CResult<Code> {
    compile_function_at(heap, f, kind, given_name, stack_addr())
}

fn compile_function_at(heap: &mut Heap, f: &Function, kind: CodeKind, given_name: Option<&str>, base: usize) -> CResult<Code> {
    let mut decls = function_decls(heap, &f.params, &f.body, false);
    let mut b = Builder::new(heap, kind, f.strict);
    b.stack_base = base;
    b.async_generator = f.is_async && f.is_generator;
    b.guard()?;
    if f.is_async && !f.is_generator {
        // EvaluateAsyncFunctionBody (15.8.4): the promise comes first, so an error in the
        // parameters rejects it.
        b.emit(Op::AsyncStart);
    }
    b.parameters(&f.params)?;
    b.emit(Op::BodyStart);
    if f.is_generator {
        b.emit(Op::GeneratorStart);
    }
    // Top-level functions of the body are made by BodyStart (FDI step 36).
    let mut vn = Vec::new();
    let mut fns = Vec::new();
    var_names(&f.body, &mut vn, &mut fns);
    for func in fns {
        let idx = b.compile_function_code(func, CodeKind::Normal)?;
        let n = b.name_ref(&func.id.as_ref().unwrap().name);
        decls.functions.retain(|x| x.0 != n);
        decls.functions.push((n, idx));
    }
    b.statements(&f.body)?;
    b.emit(Op::Undefined);
    b.emit(Op::Return);
    let name = f.id.as_ref().map(|i| i.name.to_string()).or(given_name.map(|n| n.to_string()));
    let name = name.map(|n| b.name_ref(&n));
    let length = expected_argument_count(&f.params);
    Ok(b.finish(decls, name, length, f.span, f.is_async, f.is_generator))
}

/// Compiles an arrow function.
pub fn compile_arrow(heap: &mut Heap, a: &Arrow, given_name: Option<&str>, base: usize) -> CResult<Code> {

    let body_stmts: &[Stmt] = match &a.body {
        ArrowBody::Block(b) => b,
        ArrowBody::Expr(_) => &[],
    };
    let decls = function_decls(heap, &a.params, body_stmts, true);
    let mut b = Builder::new(heap, CodeKind::Arrow, a.strict);
    b.stack_base = base;
    b.guard()?;
    if a.is_async {
        b.emit(Op::AsyncStart);
    }
    b.parameters(&a.params)?;
    b.emit(Op::BodyStart);
    let mut decls = decls;
    let mut vn = Vec::new();
    let mut fns = Vec::new();
    var_names(body_stmts, &mut vn, &mut fns);
    for func in fns {
        let idx = b.compile_function_code(func, CodeKind::Normal)?;
        let n = b.name_ref(&func.id.as_ref().unwrap().name);
        decls.functions.retain(|x| x.0 != n);
        decls.functions.push((n, idx));
    }
    match &a.body {
        ArrowBody::Expr(e) => {
            b.expr(e)?;
            b.emit(Op::Return);
        }
        ArrowBody::Block(stmts) => {
            b.statements(stmts)?;
            b.emit(Op::Undefined);
            b.emit(Op::Return);
        }
    }
    let length = expected_argument_count(&a.params);
    let name = given_name.map(|n| b.name_ref(n));
    Ok(b.finish(decls, name, length, a.span, a.is_async, false))
}

/// ExpectedArgumentCount (15.1.5): the parameters before the first default or rest.
fn expected_argument_count(p: &Params) -> u32 {
    p.items.iter().take_while(|x| !matches!(x.kind, PatKind::Assign { .. })).count() as u32
}

impl<'h> Builder<'h> {
    /// The parameters' part of FunctionDeclarationInstantiation that is code (steps 24-26):
    /// simple lists are bound by the call itself; others evaluate defaults and patterns in order.
    fn parameters(&mut self, p: &Params) -> CResult<()> {
        if p.is_simple() {
            return Ok(());
        }
        for (i, item) in p.items.iter().enumerate() {
            self.emit(Op::Arg(i as u32));
            self.bind_parameter(item)?;
        }
        if let Some(r) = &p.rest {
            self.emit(Op::RestArgs(p.items.len() as u32));
            self.bind_pattern(r, true)?;
        }
        Ok(())
    }

    fn bind_parameter(&mut self, item: &Pattern) -> CResult<()> {
        match &item.kind {
            PatKind::Assign { target, default } => {
                let have = self.emit_jump(Op::JumpIfNotUndefinedKeep(0));
                if let PatKind::Ident(id) = &target.kind {
                    self.named_expr(default, &id.name)?;
                } else {
                    self.expr(default)?;
                }
                self.patch(have);
                self.bind_pattern(target, true)
            }
            _ => self.bind_pattern(item, true),
        }
    }
}

/// The top-level declarations of a script (for GlobalDeclarationInstantiation, 16.1.7).
/// Gives a code and every code compiled within it the text their spans are in (for
/// Function.prototype.toString). Codes already shared are left as they are.
pub fn attach_source(code: &mut Code, source: &std::sync::Arc<str>) {
    code.source = Some(source.clone());
    for f in code.functions.iter_mut() {
        if let Some(f) = std::sync::Arc::get_mut(f) {
            attach_source(f, source);
        }
    }
}

pub fn compile_script(heap: &mut Heap, program: &Program) -> CResult<Code> {
    compile_top(heap, program, CodeKind::Script, MAX_COMPILE_STACK)
}

/// The code of a module's body (16.2.1.6.5 ExecuteModule): its declarations are made by
/// InitializeEnvironment (vm/module.rs). A body with `await` at its top level ([[HasTLA]]) is
/// compiled again as the body of an async function, whose promise its evaluation waits on.
pub fn compile_module(heap: &mut Heap, program: &Program) -> CResult<Code> {
    let code = compile_top_with(heap, program, CodeKind::Module, MAX_COMPILE_STACK, false)?;
    if code.ops.iter().any(|o| matches!(o, Op::Await)) {
        return compile_top_with(heap, program, CodeKind::Module, MAX_COMPILE_STACK, true);
    }
    Ok(code)
}

/// The code of an eval (19.2.1.1 PerformEval's body; EvalDeclarationInstantiation is native).
pub fn compile_eval(heap: &mut Heap, program: &Program) -> CResult<Code> {
    compile_top(heap, program, CodeKind::Eval, MAX_COMPILE_STACK)
}

/// An eval's code, compiled with at most `left` bytes of stack (what the host has left).
pub(crate) fn compile_eval_within(heap: &mut Heap, program: &Program, left: usize) -> CResult<Code> {
    compile_top(heap, program, CodeKind::Eval, left)
}

fn compile_top(heap: &mut Heap, program: &Program, kind: CodeKind, left: usize) -> CResult<Code> {
    compile_top_with(heap, program, kind, left, false)
}

fn compile_top_with(heap: &mut Heap, program: &Program, kind: CodeKind, left: usize, tla: bool) -> CResult<Code> {
    let mut decls = Decls::default();
    let mut vnames = Vec::new();
    let mut fns = Vec::new();
    var_names(&program.body, &mut vnames, &mut fns);
    for v in vnames {
        let s = heap.intern_str(&v.name);
        if !decls.vars.contains(&s) {
            decls.vars.push(s);
        }
    }
    let mut lex = Vec::new();
    lexical_decls(&program.body, true, &mut lex);
    for l in lex {
        match l {
            LexDecl::Var { names, is_const } => {
                for n in names {
                    decls.lexicals.push((heap.intern_str(&n.name), is_const));
                }
            }
            LexDecl::Class(id) => decls.lexicals.push((heap.intern_str(&id.name), false)),
            LexDecl::Function(_) => {}
        }
    }
    // A module's `export default` of an expression or an anonymous class: "*default*".
    for s in &program.body {
        if let StmtKind::Export(e) = &s.kind {
            if let ExportDecl::Default(d) = &**e {
                if matches!(&d.kind, StmtKind::Expr { .. }) || matches!(&d.kind, StmtKind::Class(c) if c.id.is_none()) {
                    decls.lexicals.push((heap.intern_str("*default*"), false));
                }
            }
        }
    }
    let mut b = Builder::new(heap, kind, program.strict);
    // The stack grows down: a base above here leaves `left` bytes before the guard stops.
    b.stack_base = stack_addr() + MAX_COMPILE_STACK.saturating_sub(left);
    if tla {
        b.emit(Op::AsyncStart);
    }
    for func in fns {
        // `export default function () {}`: named "default", bound to "*default*".
        let (idx, n) = match &func.id {
            Some(id) => (b.compile_function_code(func, CodeKind::Normal)?, b.name_ref(&id.name)),
            None => (b.compile_function_named(func, CodeKind::Normal, Some("default"))?, b.name_ref("*default*")),
        };
        decls.functions.retain(|x| x.0 != n);
        decls.functions.push((n, idx));
    }
    b.statements(&program.body)?;
    b.emit(Op::ReturnCompletion);
    Ok(b.finish(decls, None, 0, program.span, tla, false))
}

/// A class's default constructor (15.7.14 step 14): `constructor() {}`, or for a derived class
/// one that passes its own arguments to the parent's (not through an iterator).
pub(crate) fn default_constructor(heap: &mut Heap, derived: bool, name: &str, span: crate::error::Span) -> Code {
    let mut b = Builder::new(heap, CodeKind::ClassConstructor { derived }, true);
    b.emit(Op::BodyStart);
    if derived {
        b.emit(Op::SuperCallForward);
        b.emit(Op::Pop);
    }
    b.emit(Op::Undefined);
    b.emit(Op::Return);
    let name = b.name_ref(name);
    let decls = Decls { simple_params: true, ..Decls::default() };
    b.finish(decls, Some(name), 0, span, false, false)
}

/// A field's initializer (15.7.10 ClassFieldDefinitionEvaluation) as a method: its value, with
/// NamedEvaluation by the field's name; for a computed key, the name comes as argument 0.
pub(crate) fn compile_field_init(heap: &mut Heap, value: &Expr, name: Option<&str>, span: crate::error::Span, base: usize) -> CResult<Code> {
    let mut b = Builder::new(heap, CodeKind::Method, true);
    b.stack_base = base;
    b.guard()?;
    b.emit(Op::BodyStart);
    match name {
        Some(n) => b.named_expr(value, n)?,
        None => {
            b.expr(value)?;
            if super::compile_expr::is_anonymous_function(value) {
                // [f] -> [undefined key f] -> SetFunctionName -> [f]
                b.emit(Op::Undefined);
                b.emit(Op::Arg(0));
                b.emit(Op::Rot3);
                b.emit(Op::Rot3);
                b.emit(Op::SetFunctionName(0));
                b.emit(Op::Rot3);
                b.emit(Op::Pop);
                b.emit(Op::Pop);
            }
        }
    }
    b.emit(Op::Return);
    let decls = Decls { simple_params: true, ..Decls::default() };
    let mut code = b.finish(decls, None, 0, span, false, false);
    code.field_init = true;
    Ok(code)
}
