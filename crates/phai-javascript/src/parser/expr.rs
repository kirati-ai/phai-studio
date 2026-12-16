//! 13 ECMAScript Language: Expressions.

use super::{strip_parens, value_str, FnCtx, PResult, Parser};
use crate::ast::*;
use crate::error::{Span, SyntaxError};
use crate::token::{Value, T};

pub(crate) fn take(e: &mut Expr) -> ExprKind {
    std::mem::replace(&mut e.kind, ExprKind::Null)
}

/// Binary operators by precedence (13.6-13.13), lowest first.
fn binary_prec(k: T, word: &str, in_allowed: bool) -> Option<u8> {
    Some(match k {
        T::QQ => 1,
        T::PipePipe => 2,
        T::AmpAmp => 3,
        T::Pipe => 4,
        T::Caret => 5,
        T::Amp => 6,
        T::EqEq | T::NotEq | T::EqEqEq | T::NotEqEq => 7,
        T::Lt | T::Gt | T::LtEq | T::GtEq => 8,
        T::Ident if word == "instanceof" => 8,
        T::Ident if word == "in" && in_allowed => 8,
        T::Shl | T::Shr | T::UShr => 9,
        T::Plus | T::Minus => 10,
        T::Star | T::Slash | T::Percent => 11,
        T::StarStar => 12,
        _ => return None,
    })
}

const PREC_RELATIONAL: u8 = 8;
const PREC_SHIFT: u8 = 9;
const PREC_EXP: u8 = 12;

impl<'a> Parser<'a> {
    /// Runs `f` with [In] set to `allowed`.
    pub(crate) fn with_in<X>(&mut self, allowed: bool, f: impl FnOnce(&mut Self) -> PResult<X>) -> PResult<X> {
        let saved = std::mem::replace(&mut self.in_allowed, allowed);
        let r = f(self);
        self.in_allowed = saved;
        r
    }

    /// Expression[+In], no cover left over.
    pub(crate) fn parse_expression_in(&mut self) -> PResult<Expr> {
        self.with_in(true, |p| p.parse_expression())
    }

    /// 13.16 Expression (comma), no cover left over.
    pub(crate) fn parse_expression(&mut self) -> PResult<Expr> {
        let saved = self.cover_err.take();
        let e = self.parse_expression_raw()?;
        if let Some(err) = self.cover_err.take() {
            return Err(err);
        }
        self.cover_err = saved;
        Ok(e)
    }

    /// Expression, leaving a pending cover error (for a `for` head, which may turn out to be
    /// a pattern).
    pub(crate) fn parse_expression_raw(&mut self) -> PResult<Expr> {
        let start = self.tok.span.start;
        let first = self.parse_assignment()?;
        if !self.at(T::Comma) {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.eat(T::Comma)? {
            items.push(self.parse_assignment()?);
        }
        if let Some(err) = self.cover_err.take() {
            return Err(err);
        }
        Ok(Expr { kind: ExprKind::Seq(items), span: self.span_from(start) })
    }

    pub(crate) fn parse_assignment_checked(&mut self) -> PResult<Expr> {
        let saved = self.cover_err.take();
        let e = self.parse_assignment()?;
        if let Some(err) = self.cover_err.take() {
            return Err(err);
        }
        self.cover_err = saved;
        Ok(e)
    }

    pub(crate) fn parse_assignment_checked_in(&mut self) -> PResult<Expr> {
        self.with_in(true, |p| p.parse_assignment_checked())
    }

    /// 13.15 AssignmentExpression. May leave `cover_err` set when the result is an object or
    /// array literal that an enclosing `=` or `=>` can still turn into a pattern.
    pub(crate) fn parse_assignment(&mut self) -> PResult<Expr> {
        self.guard()?;
        let start = self.tok.span.start;
        // YieldExpression (15.5)
        if self.ctx.yield_kw && self.is_word("yield") {
            return self.parse_yield();
        }
        // ArrowFunction / AsyncArrowFunction (15.3, 15.9)
        if self.tok.kind == T::Ident {
            let src = self.src;
            let pk = self.peek()?;
            let (pk_kind, pk_nl) = (pk.kind, pk.nl_before);
            let pk_function = pk.kind == T::Ident && !pk.escaped && pk.name(src) == "function";
            if pk_kind == T::Arrow && !pk_nl {
                return self.parse_arrow_single(start, false);
            }
            if self.is_word("async") && !pk_nl {
                if pk_kind == T::Ident && !pk_function && self.third_is_arrow() {
                    // async [no LineTerminator here] AsyncArrowBindingIdentifier
                    self.bump()?;
                    return self.parse_arrow_single(start, true);
                }
                if pk_kind == T::LParen {
                    let pre = self.parse_async_call_or_arrow(start)?;
                    match pre {
                        Ok(arrow) => return Ok(arrow),
                        Err(call) => return self.parse_assignment_rest(start, Some(call)),
                    }
                }
            }
        }
        if self.at(T::LParen) {
            match self.parse_paren_or_arrow(start)? {
                Ok(arrow) => return Ok(arrow),
                Err(paren) => return self.parse_assignment_rest(start, Some(paren)),
            }
        }
        self.parse_assignment_rest(start, None)
    }

    /// The rest of an AssignmentExpression after its first primary (if already read).
    fn parse_assignment_rest(&mut self, start: u32, pre: Option<Expr>) -> PResult<Expr> {
        let outer_cover = self.cover_err.take();
        let lhs = self.parse_conditional(pre)?;
        if self.tok.kind.is_assign() {
            let op_tok = self.bump()?;
            let op = assign_op(op_tok.kind);
            let target = if op == AssignOp::Assign && matches!(lhs.kind, ExprKind::Object(_) | ExprKind::Array(_)) {
                // 13.15.1: an ObjectLiteral or ArrayLiteral before `=` is an AssignmentPattern.
                let t = self.expr_to_target(lhs, false)?;
                self.cover_err = None;
                t
            } else {
                if let Some(e) = self.cover_err.take() {
                    return Err(e);
                }
                // 13.15.1: logical assignments take no call as target, not even in sloppy code.
                if matches!(op, AssignOp::And | AssignOp::Or | AssignOp::Coalesce)
                    && matches!(super::strip_parens(&lhs).kind, ExprKind::Call { .. })
                {
                    return self.error("invalid assignment target", lhs.span);
                }
                self.simple_target(lhs)?
            };
            let value = self.parse_assignment_checked()?;
            self.cover_err = outer_cover;
            return Ok(Expr {
                kind: ExprKind::Assign { op, target: Box::new(target), value: Box::new(value) },
                span: self.span_from(start),
            });
        }
        if self.cover_err.is_some() && !matches!(lhs.kind, ExprKind::Object(_) | ExprKind::Array(_)) {
            return Err(self.cover_err.take().unwrap());
        }
        self.cover_err = self.cover_err.take().or(outer_cover);
        Ok(lhs)
    }

    /// 15.5 YieldExpression
    fn parse_yield(&mut self) -> PResult<Expr> {
        let start = self.tok.span.start;
        if self.ctx.in_params {
            return Err(self.unexpected_msg("'yield' is not allowed in parameters"));
        }
        self.last_yield = Some(start);
        self.bump()?;
        // yield [no LineTerminator here] * AssignmentExpression / yield [no LT] AssignmentExpression
        if self.tok.nl_before {
            return Ok(Expr { kind: ExprKind::Yield { arg: None, delegate: false }, span: self.span_from(start) });
        }
        let delegate = self.eat(T::Star)?;
        let ends = matches!(
            self.tok.kind,
            T::RParen | T::RBracket | T::RBrace | T::Comma | T::Semi | T::Colon | T::Eof | T::Question | T::Arrow
        ) || (self.tok.kind == T::Ident && !self.tok.escaped && self.tok_text() == "in");
        let arg = if delegate || !ends { Some(Box::new(self.parse_assignment_checked()?)) } else { None };
        Ok(Expr { kind: ExprKind::Yield { arg, delegate }, span: self.span_from(start) })
    }

    /// 13.14 ConditionalExpression
    fn parse_conditional(&mut self, pre: Option<Expr>) -> PResult<Expr> {
        let start = pre.as_ref().map(|e| e.span.start).unwrap_or(self.tok.span.start);
        let test = self.parse_binary(0, pre)?;
        if !self.at(T::Question) {
            return Ok(test);
        }
        if let Some(e) = self.cover_err.take() {
            return Err(e);
        }
        self.bump()?;
        let cons = self.parse_assignment_checked_in()?;
        self.expect(T::Colon)?;
        let alt = self.parse_assignment_checked()?;
        Ok(Expr {
            kind: ExprKind::Cond { test: Box::new(test), cons: Box::new(cons), alt: Box::new(alt) },
            span: self.span_from(start),
        })
    }

    /// 13.6-13.13 by precedence climbing.
    fn parse_binary(&mut self, min_prec: u8, pre: Option<Expr>) -> PResult<Expr> {
        self.guard()?;
        let start = pre.as_ref().map(|e| e.span.start).unwrap_or(self.tok.span.start);
        let mut left = if pre.is_none() && self.at(T::PrivateName) {
            // 13.10 RelationalExpression : PrivateIdentifier `in` ShiftExpression
            if min_prec > PREC_RELATIONAL || !self.in_allowed || !self.peek_is_word("in") {
                return Err(self.unexpected_msg("a private name may only be used with 'in' or after '.'"));
            }
            let name = self.private_ident()?;
            self.use_private(&name.name, name.span)?;
            self.bump()?; // in
            let right = self.parse_binary(PREC_SHIFT, None)?;
            Expr { kind: ExprKind::PrivateIn { name, right: Box::new(right) }, span: self.span_from(start) }
        } else {
            self.parse_unary(pre)?
        };
        loop {
            let word = if self.tok.kind == T::Ident && !self.tok.escaped { self.tok_text() } else { "" };
            let Some(prec) = binary_prec(self.tok.kind, word, self.in_allowed) else { break };
            if prec < min_prec {
                break;
            }
            if self.tok.kind == T::Ident && self.tok.escaped {
                break;
            }
            if let Some(e) = self.cover_err.take() {
                return Err(e);
            }
            let op_tok = self.bump()?;
            if op_tok.kind == T::StarStar {
                // 13.6 ExponentiationExpression : UpdateExpression ** ExponentiationExpression
                if matches!(left.kind, ExprKind::Unary { .. } | ExprKind::Await(_)) {
                    return self.error("a unary expression cannot be the base of '**'; use parentheses", left.span);
                }
            }
            let right = if prec == PREC_EXP {
                // Right-associative: read the whole `a ** b ** c` chain in a loop and fold it
                // from the right, so long chains do not recurse.
                self.parse_exponent_chain()?
            } else {
                self.parse_binary(prec + 1, None)?
            };
            if let Some(e) = self.cover_err.take() {
                return Err(e);
            }
            let span = Span::new(start, self.prev_end);
            left = match op_tok.kind {
                T::QQ | T::PipePipe | T::AmpAmp => {
                    let op = match op_tok.kind {
                        T::QQ => LogicalOp::Coalesce,
                        T::PipePipe => LogicalOp::Or,
                        _ => LogicalOp::And,
                    };
                    // 13.13: `??` does not mix with `&&` / `||` without parentheses.
                    let is_and_or =
                        |e: &Expr| matches!(e.kind, ExprKind::Logical { op: LogicalOp::And | LogicalOp::Or, .. });
                    let is_coalesce = |e: &Expr| matches!(e.kind, ExprKind::Logical { op: LogicalOp::Coalesce, .. });
                    if (op == LogicalOp::Coalesce && (is_and_or(&left) || is_and_or(&right)))
                        || (op != LogicalOp::Coalesce && (is_coalesce(&left) || is_coalesce(&right)))
                    {
                        return self.error("'??' cannot be mixed with '&&' or '||' without parentheses", span);
                    }
                    Expr { kind: ExprKind::Logical { op, left: Box::new(left), right: Box::new(right) }, span }
                }
                k => {
                    let op = match k {
                        T::Pipe => BinaryOp::BitOr,
                        T::Caret => BinaryOp::BitXor,
                        T::Amp => BinaryOp::BitAnd,
                        T::EqEq => BinaryOp::Eq,
                        T::NotEq => BinaryOp::NotEq,
                        T::EqEqEq => BinaryOp::StrictEq,
                        T::NotEqEq => BinaryOp::StrictNotEq,
                        T::Lt => BinaryOp::Lt,
                        T::Gt => BinaryOp::Gt,
                        T::LtEq => BinaryOp::LtEq,
                        T::GtEq => BinaryOp::GtEq,
                        T::Shl => BinaryOp::Shl,
                        T::Shr => BinaryOp::Shr,
                        T::UShr => BinaryOp::UShr,
                        T::Plus => BinaryOp::Add,
                        T::Minus => BinaryOp::Sub,
                        T::Star => BinaryOp::Mul,
                        T::Slash => BinaryOp::Div,
                        T::Percent => BinaryOp::Rem,
                        T::StarStar => BinaryOp::Exp,
                        T::Ident => {
                            if &self.src[op_tok.span.start as usize..op_tok.span.end as usize] == "in" {
                                BinaryOp::In
                            } else {
                                BinaryOp::InstanceOf
                            }
                        }
                        _ => unreachable!(),
                    };
                    Expr { kind: ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) }, span }
                }
            };
        }
        Ok(left)
    }

    /// The ExponentiationExpression after a `**`: operands joined by `**`, folded from the right.
    fn parse_exponent_chain(&mut self) -> PResult<Expr> {
        let mut operands = vec![self.parse_unary(None)?];
        while self.at(T::StarStar) {
            self.no_cover()?;
            let last = operands.last().unwrap();
            if matches!(last.kind, ExprKind::Unary { .. } | ExprKind::Await(_)) {
                return self.error("a unary expression cannot be the base of '**'; use parentheses", last.span);
            }
            self.bump()?;
            operands.push(self.parse_unary(None)?);
        }
        self.no_cover()?;
        let mut right = operands.pop().unwrap();
        while let Some(left) = operands.pop() {
            let span = Span::new(left.span.start, right.span.end);
            right = Expr {
                kind: ExprKind::Binary { op: BinaryOp::Exp, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(right)
    }

    /// 13.5 UnaryExpression (and AwaitExpression, 15.8)
    fn parse_unary(&mut self, pre: Option<Expr>) -> PResult<Expr> {
        self.guard()?;
        if pre.is_some() {
            return self.parse_update(pre);
        }
        let start = self.tok.span.start;
        let op = match self.tok.kind {
            T::Bang => Some(UnaryOp::Not),
            T::Tilde => Some(UnaryOp::BitNot),
            T::Plus => Some(UnaryOp::Plus),
            T::Minus => Some(UnaryOp::Minus),
            T::Ident if !self.tok.escaped => match self.tok_text() {
                "delete" => Some(UnaryOp::Delete),
                "void" => Some(UnaryOp::Void),
                "typeof" => Some(UnaryOp::Typeof),
                "await" if self.ctx.await_kw => {
                    if self.ctx.in_params {
                        return Err(self.unexpected_msg("'await' is not allowed in parameters"));
                    }
                    self.last_await = Some(start);
                    self.bump()?;
                    let arg = self.parse_unary(None)?;
                    self.no_cover()?;
                    return Ok(Expr { kind: ExprKind::Await(Box::new(arg)), span: self.span_from(start) });
                }
                _ => None,
            },
            _ => None,
        };
        let Some(op) = op else { return self.parse_update(None) };
        self.bump()?;
        let arg = self.parse_unary(None)?;
        self.no_cover()?;
        if op == UnaryOp::Delete {
            let inner = strip_parens(&arg);
            // 13.5.1.1: `delete identifier` in strict mode code; `delete x.#p`.
            if self.strict && matches!(inner.kind, ExprKind::Ident(_)) {
                return self.error("'delete' of an unqualified identifier in strict mode code", arg.span);
            }
            if is_private_reference(inner) {
                return self.error("private fields cannot be deleted", arg.span);
            }
        }
        Ok(Expr { kind: ExprKind::Unary { op, arg: Box::new(arg) }, span: self.span_from(start) })
    }

    fn no_cover(&mut self) -> PResult<()> {
        match self.cover_err.take() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// 13.4 UpdateExpression
    fn parse_update(&mut self, pre: Option<Expr>) -> PResult<Expr> {
        let start = pre.as_ref().map(|e| e.span.start).unwrap_or(self.tok.span.start);
        if pre.is_none() && (self.at(T::PlusPlus) || self.at(T::MinusMinus)) {
            let op = if self.at(T::PlusPlus) { UpdateOp::Inc } else { UpdateOp::Dec };
            self.bump()?;
            let arg = self.parse_unary(None)?;
            self.no_cover()?;
            let arg = self.check_simple_update_target(arg)?;
            return Ok(Expr {
                kind: ExprKind::Update { op, prefix: true, arg: Box::new(arg) },
                span: self.span_from(start),
            });
        }
        let e = self.parse_lhs(pre)?;
        if (self.at(T::PlusPlus) || self.at(T::MinusMinus)) && !self.tok.nl_before {
            self.no_cover()?;
            let op = if self.at(T::PlusPlus) { UpdateOp::Inc } else { UpdateOp::Dec };
            self.bump()?;
            let e = self.check_simple_update_target(e)?;
            return Ok(Expr {
                kind: ExprKind::Update { op, prefix: false, arg: Box::new(e) },
                span: self.span_from(start),
            });
        }
        Ok(e)
    }

    fn check_simple_update_target(&mut self, e: Expr) -> PResult<Expr> {
        self.check_simple_target_expr(&e)?;
        Ok(e)
    }

    /// AssignmentTargetType is simple (13.15.1, 13.4.1).
    pub(crate) fn check_simple_target_expr(&self, e: &Expr) -> PResult<()> {
        let inner = strip_parens(e);
        match &inner.kind {
            ExprKind::Ident(i) => {
                if self.strict && (&*i.name == "eval" || &*i.name == "arguments") {
                    return self.error(&format!("cannot assign to '{}' in strict mode code", i.name), i.span);
                }
                Ok(())
            }
            ExprKind::Member { optional: false, .. } | ExprKind::SuperMember(_) => Ok(()),
            // B.3.? web compatibility: a call as the target of an assignment or update in
            // sloppy code is a runtime ReferenceError, not an early error.
            ExprKind::Call { optional: false, .. } if !self.strict && self.annex_b => Ok(()),
            _ => self.error("invalid assignment target", e.span),
        }
    }

    /// The target of a compound assignment (`+=` ...): a simple target, as a Pattern.
    pub(crate) fn simple_target(&mut self, e: Expr) -> PResult<Pattern> {
        self.check_simple_target_expr(&e)?;
        let span = e.span;
        let mut e = e;
        // Look through parentheses for an identifier.
        loop {
            match &e.kind {
                ExprKind::Paren(_) => {
                    if let ExprKind::Paren(inner) = take(&mut e) {
                        e = *inner;
                    }
                }
                _ => break,
            }
        }
        if let ExprKind::Ident(_) = &e.kind {
            if let ExprKind::Ident(i) = take(&mut e) {
                return Ok(Pattern { kind: PatKind::Ident(i), span });
            }
        }
        Ok(Pattern { kind: PatKind::Expr(Box::new(e)), span })
    }

    /// 13.3 LeftHandSideExpression: NewExpression, CallExpression, OptionalExpression.
    pub(crate) fn parse_lhs(&mut self, pre: Option<Expr>) -> PResult<Expr> {
        self.guard()?;
        let start = pre.as_ref().map(|e| e.span.start).unwrap_or(self.tok.span.start);
        let mut e = match pre {
            Some(p) => p,
            None => {
                if self.is_word("new") {
                    self.parse_new()?
                } else if self.is_word("super") {
                    self.parse_super()?
                } else if self.is_word("import") {
                    self.parse_import_expr()?
                } else {
                    self.parse_primary()?
                }
            }
        };
        loop {
            match self.tok.kind {
                T::Dot | T::LBracket | T::Template => {
                    self.no_cover()?;
                    e = self.parse_member_link(e, start, false)?;
                }
                T::LParen => {
                    self.no_cover()?;
                    let args = self.parse_arguments()?;
                    e = Expr {
                        kind: ExprKind::Call { callee: Box::new(e), args, optional: false },
                        span: self.span_from(start),
                    };
                }
                T::QuestionDot => {
                    self.no_cover()?;
                    e = self.parse_optional_chain(e, start)?;
                }
                _ => break,
            }
        }
        Ok(e)
    }

    /// `.name`, `.#name`, `[expr]` or a tagged template after `e`.
    fn parse_member_link(&mut self, e: Expr, start: u32, in_chain: bool) -> PResult<Expr> {
        match self.tok.kind {
            T::Dot => {
                self.bump()?;
                let prop = if self.at(T::PrivateName) {
                    let id = self.private_ident()?;
                    self.use_private(&id.name, id.span)?;
                    MemberProp::Private(id)
                } else {
                    MemberProp::Ident(self.parse_identifier_name()?)
                };
                Ok(Expr {
                    kind: ExprKind::Member { object: Box::new(e), prop, optional: false },
                    span: self.span_from(start),
                })
            }
            T::LBracket => {
                self.bump()?;
                let p = self.parse_expression_in()?;
                self.expect(T::RBracket)?;
                Ok(Expr {
                    kind: ExprKind::Member {
                        object: Box::new(e),
                        prop: MemberProp::Computed(Box::new(p)),
                        optional: false,
                    },
                    span: self.span_from(start),
                })
            }
            T::Template => {
                if in_chain {
                    return Err(self.unexpected_msg("a tagged template cannot be part of an optional chain"));
                }
                let quasi = self.parse_template(true)?;
                Ok(Expr { kind: ExprKind::TaggedTemplate { tag: Box::new(e), quasi }, span: self.span_from(start) })
            }
            _ => unreachable!(),
        }
    }

    /// The current PrivateName token as an identifier (without `#`); consumes it.
    pub(crate) fn private_ident(&mut self) -> PResult<Ident> {
        let name: Box<str> = match &self.tok.value {
            Value::Name(n) => n.clone(),
            _ => self.tok_text()[1..].into(),
        };
        let span = self.tok.span;
        self.bump()?;
        Ok(Ident { name, span })
    }

    /// 13.3.9 OptionalExpression: from `?.` to the end of the chain.
    fn parse_optional_chain(&mut self, mut e: Expr, start: u32) -> PResult<Expr> {
        loop {
            match self.tok.kind {
                T::QuestionDot => {
                    self.bump()?;
                    match self.tok.kind {
                        T::LParen => {
                            let args = self.parse_arguments()?;
                            e = Expr {
                                kind: ExprKind::Call { callee: Box::new(e), args, optional: true },
                                span: self.span_from(start),
                            };
                        }
                        T::LBracket => {
                            self.bump()?;
                            let p = self.parse_expression_in()?;
                            self.expect(T::RBracket)?;
                            e = Expr {
                                kind: ExprKind::Member {
                                    object: Box::new(e),
                                    prop: MemberProp::Computed(Box::new(p)),
                                    optional: true,
                                },
                                span: self.span_from(start),
                            };
                        }
                        T::Template => {
                            return Err(self.unexpected_msg("a tagged template cannot be part of an optional chain"))
                        }
                        T::PrivateName => {
                            let id = self.private_ident()?;
                            self.use_private(&id.name, id.span)?;
                            e = Expr {
                                kind: ExprKind::Member {
                                    object: Box::new(e),
                                    prop: MemberProp::Private(id),
                                    optional: true,
                                },
                                span: self.span_from(start),
                            };
                        }
                        _ => {
                            let id = self.parse_identifier_name()?;
                            e = Expr {
                                kind: ExprKind::Member {
                                    object: Box::new(e),
                                    prop: MemberProp::Ident(id),
                                    optional: true,
                                },
                                span: self.span_from(start),
                            };
                        }
                    }
                }
                T::Dot | T::LBracket | T::Template => e = self.parse_member_link(e, start, true)?,
                T::LParen => {
                    let args = self.parse_arguments()?;
                    e = Expr {
                        kind: ExprKind::Call { callee: Box::new(e), args, optional: false },
                        span: self.span_from(start),
                    };
                }
                _ => break,
            }
        }
        Ok(Expr { kind: ExprKind::OptionalChain(Box::new(e)), span: self.span_from(start) })
    }

    /// 13.3.5 NewExpression / `new MemberExpression Arguments`, 13.3.12 `new.target`.
    fn parse_new(&mut self) -> PResult<Expr> {
        self.guard()?;
        let start = self.tok.span.start;
        self.bump()?; // new
        if self.at(T::Dot) {
            self.bump()?;
            if !(self.tok.kind == T::Ident && self.tok_name() == "target") {
                return Err(self.unexpected_msg("expected 'target' after 'new.'"));
            }
            if self.tok.escaped {
                return Err(self.unexpected_msg("'new.target' cannot contain escapes"));
            }
            self.bump()?;
            if !self.ctx.allow_new_target {
                return self.error("'new.target' is only allowed in functions", self.span_from(start));
            }
            return Ok(Expr { kind: ExprKind::Meta(MetaProp::NewTarget), span: self.span_from(start) });
        }
        let cstart = self.tok.span.start;
        let mut callee = if self.is_word("new") {
            self.parse_new()?
        } else if self.is_word("super") {
            let s = self.parse_super()?;
            if matches!(s.kind, ExprKind::SuperCall(_)) {
                return self.error("'new super()' is not allowed", s.span);
            }
            s
        } else if self.is_word("import") {
            if self.peek_kind() != T::Dot {
                return Err(self.unexpected_msg("'new import(...)' is not allowed"));
            }
            let e = self.parse_import_expr()?;
            if !matches!(e.kind, ExprKind::Meta(MetaProp::ImportMeta)) {
                return self.error("an import call cannot follow 'new'", e.span);
            }
            e
        } else {
            self.parse_primary()?
        };
        self.no_cover()?;
        loop {
            match self.tok.kind {
                T::Dot | T::LBracket | T::Template => callee = self.parse_member_link(callee, cstart, false)?,
                T::QuestionDot => return Err(self.unexpected_msg("an optional chain cannot follow 'new'")),
                _ => break,
            }
        }
        let args = if self.at(T::LParen) { self.parse_arguments()? } else { Vec::new() };
        Ok(Expr { kind: ExprKind::New { callee: Box::new(callee), args }, span: self.span_from(start) })
    }

    /// 13.3.7 SuperProperty, SuperCall
    fn parse_super(&mut self) -> PResult<Expr> {
        let start = self.tok.span.start;
        self.bump()?;
        match self.tok.kind {
            T::LParen => {
                if !self.ctx.allow_super_call {
                    return self
                        .error("'super()' is only allowed in a derived class constructor", self.span_from(start));
                }
                let args = self.parse_arguments()?;
                Ok(Expr { kind: ExprKind::SuperCall(args), span: self.span_from(start) })
            }
            T::Dot | T::LBracket => {
                if !self.ctx.allow_super_prop {
                    return self.error("'super' property access is only allowed in methods", self.span_from(start));
                }
                let prop = if self.eat(T::Dot)? {
                    if self.at(T::PrivateName) {
                        return Err(self.unexpected_msg("private names cannot be read from 'super'"));
                    }
                    MemberProp::Ident(self.parse_identifier_name()?)
                } else {
                    self.bump()?;
                    let p = self.parse_expression_in()?;
                    self.expect(T::RBracket)?;
                    MemberProp::Computed(Box::new(p))
                };
                Ok(Expr { kind: ExprKind::SuperMember(prop), span: self.span_from(start) })
            }
            _ => Err(self.unexpected_msg("'super' must be followed by '(', '.' or '['")),
        }
    }

    /// 13.3.10 ImportCall, 13.3.12 `import.meta` (and the source/defer phase calls).
    fn parse_import_expr(&mut self) -> PResult<Expr> {
        let start = self.tok.span.start;
        self.bump()?;
        let mut phase = ImportPhase::Evaluation;
        if self.eat(T::Dot)? {
            if self.tok.kind != T::Ident || self.tok.escaped {
                return Err(self.unexpected_msg("expected 'meta' after 'import.'"));
            }
            match self.tok_text() {
                "meta" => {
                    self.bump()?;
                    if !self.module {
                        return self.error("'import.meta' is only allowed in modules", self.span_from(start));
                    }
                    return Ok(Expr { kind: ExprKind::Meta(MetaProp::ImportMeta), span: self.span_from(start) });
                }
                "source" => phase = ImportPhase::Source,
                "defer" => phase = ImportPhase::Defer,
                _ => return Err(self.unexpected_msg("expected 'meta' after 'import.'")),
            }
            self.bump()?;
            if !self.at(T::LParen) {
                return Err(self.unexpected_msg("expected '('"));
            }
        }
        if !self.at(T::LParen) {
            return Err(self.unexpected_msg("expected '(' after 'import'"));
        }
        self.bump()?;
        let (source, options) = self.with_in(true, |p| {
            let source = p.parse_assignment_checked()?;
            let mut options = None;
            if p.eat(T::Comma)? && !p.at(T::RParen) {
                if phase != ImportPhase::Evaluation {
                    return Err(p.unexpected_msg("this import call takes one argument"));
                }
                options = Some(Box::new(p.parse_assignment_checked()?));
                p.eat(T::Comma)?;
            }
            Ok((source, options))
        })?;
        self.expect(T::RParen)?;
        Ok(Expr { kind: ExprKind::Import { phase, source: Box::new(source), options }, span: self.span_from(start) })
    }

    /// 13.3 Arguments: `(` ArgumentList `,`_opt `)`.
    pub(crate) fn parse_arguments(&mut self) -> PResult<Vec<Arg>> {
        self.expect(T::LParen)?;
        let args = self.with_in(true, |p| {
            let mut args = Vec::new();
            while !p.at(T::RParen) {
                if p.eat(T::Ellipsis)? {
                    args.push(Arg::Spread(p.parse_assignment_checked()?));
                } else {
                    args.push(Arg::Expr(p.parse_assignment_checked()?));
                }
                if !p.eat(T::Comma)? {
                    break;
                }
            }
            Ok(args)
        })?;
        self.expect(T::RParen)?;
        Ok(args)
    }

    /// 13.2 PrimaryExpression
    pub(crate) fn parse_primary(&mut self) -> PResult<Expr> {
        self.guard()?;
        let start = self.tok.span.start;
        let span = self.tok.span;
        let lit = |kind| Ok(Expr { kind, span });
        match self.tok.kind {
            T::Ident => {
                if !self.tok.escaped {
                    match self.tok_text() {
                        "this" => {
                            self.bump()?;
                            return lit(ExprKind::This);
                        }
                        "null" => {
                            self.bump()?;
                            return lit(ExprKind::Null);
                        }
                        "true" => {
                            self.bump()?;
                            return lit(ExprKind::Bool(true));
                        }
                        "false" => {
                            self.bump()?;
                            return lit(ExprKind::Bool(false));
                        }
                        "function" => {
                            let f = self.parse_function(super::func::FnPlace::Expr, start)?;
                            return Ok(Expr { kind: ExprKind::Function(Box::new(f)), span: self.span_from(start) });
                        }
                        "class" => {
                            let c = self.parse_class(false, false)?;
                            return Ok(Expr { kind: ExprKind::Class(Box::new(c)), span: self.span_from(start) });
                        }
                        "async" if self.async_function_follows()? => {
                            let f = self.parse_function(super::func::FnPlace::Expr, start)?;
                            return Ok(Expr { kind: ExprKind::Function(Box::new(f)), span: self.span_from(start) });
                        }
                        "new" => return self.parse_new(),
                        _ => {}
                    }
                }
                let id = self.parse_identifier_reference()?;
                Ok(Expr { kind: ExprKind::Ident(id), span })
            }
            T::Num => {
                if self.strict && self.tok.legacy_octal {
                    return Err(self.unexpected_msg("legacy octal literals are not allowed in strict mode code"));
                }
                let v = match self.tok.value {
                    Value::Number(n) => n,
                    _ => 0.0,
                };
                self.bump()?;
                lit(ExprKind::Num(v))
            }
            T::BigInt => {
                let t = self.bump()?;
                match t.value {
                    Value::BigInt(d, r) => lit(ExprKind::BigInt(d, r)),
                    _ => unreachable!(),
                }
            }
            T::Str => {
                if self.strict && self.tok.legacy_octal {
                    return Err(self.unexpected_msg("octal escapes are not allowed in strict mode code"));
                }
                let t = self.bump()?;
                lit(ExprKind::Str(value_str(&t)))
            }
            T::Template => {
                let t = self.parse_template(false)?;
                Ok(Expr { kind: ExprKind::Template(t), span: self.span_from(start) })
            }
            T::Slash | T::SlashEq => {
                self.rescan_regexp()?;
                let t = self.bump()?;
                let (body, flags) = match t.value {
                    Value::RegExp { body, flags } => (body, flags),
                    _ => unreachable!(),
                };
                // 13.2.7.2 IsValidRegularExpressionLiteral
                if let Err(msg) = crate::regexp::validate_regexp_literal(&body, &flags, self.annex_b) {
                    return Err(SyntaxError::new(format!("invalid regular expression: {}", msg), t.span));
                }
                Ok(Expr { kind: ExprKind::RegExp { pattern: body, flags }, span: t.span })
            }
            T::LBracket => self.parse_array_literal(),
            T::LBrace => self.parse_object_literal(),
            T::LParen => {
                // A parenthesized expression where an arrow cannot start (`a + (b)`).
                self.bump()?;
                let e = self.parse_expression_in()?;
                self.expect(T::RParen)?;
                Ok(Expr { kind: ExprKind::Paren(Box::new(e)), span: self.span_from(start) })
            }
            _ => Err(self.unexpected()),
        }
    }

    /// 13.2.8 TemplateLiteral. `tagged`: NotEscapeSequences are allowed (their TV is undefined).
    pub(crate) fn parse_template(&mut self, tagged: bool) -> PResult<Template> {
        let mut quasis = Vec::new();
        let mut exprs = Vec::new();
        loop {
            if self.tok.kind != T::Template {
                return Err(self.unexpected_msg("expected a template continuation"));
            }
            if !tagged {
                if let Some((sp, msg)) = self.tok.template_error {
                    return Err(SyntaxError::new(msg, sp));
                }
            }
            let tail = self.tok.template_tail;
            let t = self.bump()?;
            let (cooked, raw) = match t.value {
                Value::Template { cooked, raw } => (cooked, raw),
                _ => unreachable!(),
            };
            quasis.push(TemplatePart { cooked, raw, span: t.span });
            if tail {
                break;
            }
            let e = self.parse_expression_in()?;
            exprs.push(e);
            if !self.at(T::RBrace) {
                return Err(self.unexpected_msg("expected '}' to end a template substitution"));
            }
            self.rescan_template()?;
        }
        Ok(Template { quasis, exprs })
    }

    /// 13.2.4 ArrayLiteral (elements may later become an ArrayAssignmentPattern).
    fn parse_array_literal(&mut self) -> PResult<Expr> {
        let start = self.tok.span.start;
        self.bump()?;
        let saved_in = std::mem::replace(&mut self.in_allowed, true);
        let mut elems = Vec::new();
        let r: PResult<()> = (|| {
            loop {
                if self.at(T::RBracket) {
                    break;
                }
                if self.at(T::Comma) {
                    self.bump()?;
                    elems.push(None);
                    continue;
                }
                if self.eat(T::Ellipsis)? {
                    let e = self.parse_assignment()?;
                    let s = e.span.start;
                    elems.push(Some(ArrayElement::Spread(e)));
                    if self.at(T::Comma) {
                        self.spread_comma.insert(s);
                    }
                } else {
                    elems.push(Some(ArrayElement::Expr(self.parse_assignment()?)));
                }
                if !self.at(T::RBracket) {
                    self.expect(T::Comma)?;
                }
            }
            Ok(())
        })();
        self.in_allowed = saved_in;
        r?;
        self.expect(T::RBracket)?;
        Ok(Expr { kind: ExprKind::Array(elems), span: self.span_from(start) })
    }

    /// 13.2.5 ObjectLiteral (properties may later become an ObjectAssignmentPattern).
    fn parse_object_literal(&mut self) -> PResult<Expr> {
        let start = self.tok.span.start;
        self.bump()?;
        let saved_in = std::mem::replace(&mut self.in_allowed, true);
        let mut props = Vec::new();
        let mut proto_seen = false;
        let r: PResult<()> = (|| {
            while !self.at(T::RBrace) {
                let pstart = self.tok.span.start;
                if self.eat(T::Ellipsis)? {
                    let e = self.parse_assignment()?;
                    let s = e.span.start;
                    props.push(ObjProp::Spread(e));
                    if self.at(T::Comma) {
                        self.spread_comma.insert(s);
                    }
                } else {
                    let p = self.parse_property_definition(pstart, &mut proto_seen)?;
                    props.push(p);
                }
                if !self.at(T::RBrace) {
                    self.expect(T::Comma)?;
                }
            }
            Ok(())
        })();
        self.in_allowed = saved_in;
        r?;
        self.expect(T::RBrace)?;
        Ok(Expr { kind: ExprKind::Object(props), span: self.span_from(start) })
    }

    /// 13.2.5 PropertyDefinition
    fn parse_property_definition(&mut self, start: u32, proto_seen: &mut bool) -> PResult<ObjProp> {
        let (is_async, is_gen, accessor) = self.parse_method_modifiers(false)?;
        let key_tok = self.tok.clone();
        let key = self.parse_property_name()?;
        if self.at(T::LParen) || is_async || is_gen || accessor.is_some() {
            let kind = accessor.unwrap_or(MethodKind::Method);
            let func = self.parse_method(kind, is_async, is_gen, false, false, start)?;
            return Ok(ObjProp::Method { key, kind, func: Box::new(func), span: self.span_from(start) });
        }
        if self.eat(T::Colon)? {
            let value = self.parse_assignment()?;
            // 13.2.5.1: two `__proto__: value` properties.
            if let PropKey::Ident(_) | PropKey::Str(..) = &key {
                if key.static_name().as_deref() == Some("__proto__") {
                    if *proto_seen && self.cover_err.is_none() {
                        self.cover_err = Some(SyntaxError::new("duplicate '__proto__' property", key_tok.span));
                    }
                    *proto_seen = true;
                }
            }
            return Ok(ObjProp::KeyValue {
                key,
                value: Box::new(value),
                shorthand: false,
                span: self.span_from(start),
            });
        }
        // Shorthand: IdentifierReference, or CoverInitializedName `name = value`.
        let id = match key {
            PropKey::Ident(id) if key_tok.kind == T::Ident => id,
            _ => return Err(self.unexpected()),
        };
        self.check_identifier(&id.name, id.span, false)?;
        let mut value = Expr { kind: ExprKind::Ident(id.clone()), span: id.span };
        if self.at(T::Eq) {
            let eq_span = self.tok.span;
            self.bump()?;
            let default = self.parse_assignment_checked_in()?;
            if self.cover_err.is_none() {
                self.cover_err = Some(SyntaxError::new("'=' in an object literal that is not a pattern", eq_span));
            }
            let span = self.span_from(start);
            value = Expr {
                kind: ExprKind::Assign {
                    op: AssignOp::Assign,
                    target: Box::new(Pattern { kind: PatKind::Ident(id.clone()), span: id.span }),
                    value: Box::new(default),
                },
                span,
            };
        }
        Ok(ObjProp::KeyValue {
            key: PropKey::Ident(id),
            value: Box::new(value),
            shorthand: true,
            span: self.span_from(start),
        })
    }

    /// `async`, `*`, `get`, `set` before a method name (15.4, 15.5, 15.6, 15.8). In a class
    /// (`class_body`) the same rules apply.
    pub(crate) fn parse_method_modifiers(&mut self, _class_body: bool) -> PResult<(bool, bool, Option<MethodKind>)> {
        let mut is_async = false;
        let mut accessor = None;
        // A modifier word is a name when what follows ends the property.
        let ends = |k: T| matches!(k, T::LParen | T::Colon | T::Comma | T::RBrace | T::Eq | T::Semi);
        if self.is_word("async") {
            let pk = self.peek()?.clone();
            if !ends(pk.kind) && !pk.nl_before {
                self.bump()?;
                is_async = true;
            }
        }
        let is_gen = self.eat(T::Star)?;
        if !is_async && !is_gen && (self.is_word("get") || self.is_word("set")) {
            let pk = self.peek_kind();
            // `get` / `set` before `*`: a field named get, then a generator (ASI).
            if !ends(pk) && pk != T::Star {
                accessor = Some(if self.is_word("get") { MethodKind::Get } else { MethodKind::Set });
                self.bump()?;
            }
        }
        Ok((is_async, is_gen, accessor))
    }

    /// 13.2.5 PropertyName: LiteralPropertyName | ComputedPropertyName.
    pub(crate) fn parse_property_name(&mut self) -> PResult<PropKey> {
        let span = self.tok.span;
        match self.tok.kind {
            T::Ident => Ok(PropKey::Ident(self.parse_identifier_name()?)),
            T::Str => {
                if self.strict && self.tok.legacy_octal {
                    return Err(self.unexpected_msg("octal escapes are not allowed in strict mode code"));
                }
                let t = self.bump()?;
                Ok(PropKey::Str(value_str(&t), span))
            }
            T::Num => {
                if self.strict && self.tok.legacy_octal {
                    return Err(self.unexpected_msg("legacy octal literals are not allowed in strict mode code"));
                }
                let t = self.bump()?;
                let v = match t.value {
                    Value::Number(n) => n,
                    _ => 0.0,
                };
                Ok(PropKey::Num(v, span))
            }
            T::BigInt => {
                let t = self.bump()?;
                match t.value {
                    Value::BigInt(d, r) => {
                        let text = bigint_decimal(&d, r);
                        Ok(PropKey::BigInt(text.into(), span))
                    }
                    _ => unreachable!(),
                }
            }
            T::LBracket => {
                self.bump()?;
                let e = self.parse_assignment_checked_in()?;
                self.expect(T::RBracket)?;
                Ok(PropKey::Computed(Box::new(e)))
            }
            T::PrivateName => Err(self.unexpected_msg("private names are only allowed in classes")),
            _ => Err(self.unexpected_msg("expected a property name")),
        }
    }

    // ---------------------------------------------------------------------------------------
    // Arrow functions (15.3, 15.9) and their covers
    // ---------------------------------------------------------------------------------------

    /// `x => ...` or `async x => ...` (the `async` already read).
    fn parse_arrow_single(&mut self, start: u32, is_async: bool) -> PResult<Expr> {
        let name: Box<str> = self.tok_name().into();
        let span = self.tok.span;
        if is_async {
            // AsyncArrowBindingIdentifier[?Yield] :: BindingIdentifier[?Yield, +Await]
            let saved = self.ctx.await_kw;
            self.ctx.await_kw = true;
            let r = self.check_identifier(&name, span, true);
            self.ctx.await_kw = saved;
            r?;
        } else {
            self.check_identifier(&name, span, true)?;
        }
        self.bump()?;
        if !self.at(T::Arrow) || self.tok.nl_before {
            return Err(self.unexpected_msg("expected '=>'"));
        }
        self.bump()?;
        let params =
            Params { items: vec![Pattern { kind: PatKind::Ident(Ident { name, span }), span }], rest: None, span };
        self.parse_arrow_body(start, params, is_async)
    }

    /// `(` ... `)` at the start of an AssignmentExpression: arrow parameters (Ok) or a
    /// parenthesized expression (Err, to go on with).
    fn parse_paren_or_arrow(&mut self, start: u32) -> PResult<Result<Expr, Expr>> {
        self.bump()?; // (
        let saved_cover = self.cover_err.take();
        let saved_in = std::mem::replace(&mut self.in_allowed, true);
        let r = self.parse_paren_items();
        self.in_allowed = saved_in;
        let (items, rest, trailing_comma) = r?;
        let close_end = self.tok.span.end;
        self.expect(T::RParen)?;
        if self.at(T::Arrow) && !self.tok.nl_before {
            self.cover_err = None;
            // 15.3.1: ArrowParameters contain no YieldExpression or AwaitExpression.
            if self.last_yield.is_some_and(|p| p >= start) {
                return self.error("'yield' is not allowed in arrow parameters", Span::new(start, close_end));
            }
            if self.last_await.is_some_and(|p| p >= start) {
                return self.error("'await' is not allowed in arrow parameters", Span::new(start, close_end));
            }
            let params = self.exprs_to_params(items, rest, Span::new(start, close_end))?;
            self.bump()?; // =>
            self.cover_err = saved_cover;
            return Ok(Ok(self.parse_arrow_body(start, params, false)?));
        }
        if rest.is_some() || trailing_comma || items.is_empty() {
            return Err(self.unexpected_msg("expected '=>' after arrow parameters"));
        }
        if let Some(e) = self.cover_err.take() {
            return Err(e);
        }
        self.cover_err = saved_cover;
        let span = Span::new(start, close_end);
        let inner = if items.len() == 1 {
            items.into_iter().next().unwrap()
        } else {
            let s = Span::new(items[0].span.start, items.last().unwrap().span.end);
            Expr { kind: ExprKind::Seq(items), span: s }
        };
        Ok(Err(Expr { kind: ExprKind::Paren(Box::new(inner)), span }))
    }

    fn parse_paren_items(&mut self) -> PResult<(Vec<Expr>, Option<Pattern>, bool)> {
        let mut items = Vec::new();
        let mut rest = None;
        let mut trailing = false;
        while !self.at(T::RParen) {
            if self.eat(T::Ellipsis)? {
                // BindingRestElement: only before `)`.
                let p = self.parse_binding_target()?;
                if !self.at(T::RParen) {
                    return Err(self.unexpected_msg("a rest parameter must be last"));
                }
                rest = Some(p);
                break;
            }
            items.push(self.parse_assignment()?);
            if self.at(T::RParen) {
                break;
            }
            self.expect(T::Comma)?;
            if self.at(T::RParen) {
                trailing = true;
            }
        }
        Ok((items, rest, trailing))
    }

    /// `async (` ...: an async arrow (Ok) or a call of `async` (Err).
    fn parse_async_call_or_arrow(&mut self, start: u32) -> PResult<Result<Expr, Expr>> {
        let async_id = Ident { name: "async".into(), span: self.tok.span };
        self.check_identifier("async", self.tok.span, false)?;
        self.bump()?; // async
        let saved_cover = self.cover_err.take();
        self.bump()?; // (
        let saved_in = std::mem::replace(&mut self.in_allowed, true);
        let r: PResult<Vec<Arg>> = (|| {
            let mut args = Vec::new();
            while !self.at(T::RParen) {
                if self.eat(T::Ellipsis)? {
                    let e = self.parse_assignment()?;
                    let s = e.span.start;
                    args.push(Arg::Spread(e));
                    if self.at(T::Comma) {
                        self.spread_comma.insert(s);
                    }
                } else {
                    args.push(Arg::Expr(self.parse_assignment()?));
                }
                if !self.eat(T::Comma)? {
                    break;
                }
            }
            Ok(args)
        })();
        self.in_allowed = saved_in;
        let args = r?;
        let close_end = self.tok.span.end;
        self.expect(T::RParen)?;
        if self.at(T::Arrow) && !self.tok.nl_before {
            self.cover_err = None;
            // 15.9.1: the head contains no YieldExpression / AwaitExpression, and `await`
            // is not a name in it.
            if self.last_yield.is_some_and(|p| p >= start) {
                return self.error("'yield' is not allowed in arrow parameters", Span::new(start, close_end));
            }
            if self.last_await.is_some_and(|p| p >= start) || self.last_await_ident.is_some_and(|p| p >= start) {
                return self.error("'await' is not allowed in async arrow parameters", Span::new(start, close_end));
            }
            let mut items = Vec::new();
            let mut rest = None;
            let n = args.len();
            for (i, a) in args.into_iter().enumerate() {
                match a {
                    Arg::Expr(e) => items.push(e),
                    Arg::Spread(e) => {
                        if i + 1 != n || self.spread_comma.contains(&e.span.start) {
                            return self.error("a rest parameter must be last", e.span);
                        }
                        rest = Some(self.expr_to_target(e, true)?);
                    }
                }
            }
            let params = self.exprs_to_params(items, rest, Span::new(start, close_end))?;
            self.bump()?; // =>
            self.cover_err = saved_cover;
            return Ok(Ok(self.parse_arrow_body(start, params, true)?));
        }
        if let Some(e) = self.cover_err.take() {
            return Err(e);
        }
        self.cover_err = saved_cover;
        let callee = Expr { span: async_id.span, kind: ExprKind::Ident(async_id) };
        Ok(Err(Expr {
            kind: ExprKind::Call { callee: Box::new(callee), args, optional: false },
            span: self.span_from(start),
        }))
    }

    /// 15.3 ArrowFunction: after `=>`. ConciseBody[?In] :: ExpressionBody | `{` FunctionBody `}`.
    pub(crate) fn parse_arrow_body(&mut self, start: u32, params: Params, is_async: bool) -> PResult<Expr> {
        // Arrow parameters: unique names (15.3.1, 15.9.1).
        let mut names = Vec::new();
        for p in &params.items {
            p.bound_names(&mut names);
        }
        if let Some(r) = &params.rest {
            r.bound_names(&mut names);
        }
        let names: Vec<(Box<str>, Span)> = names.iter().map(|i| (i.name.clone(), i.span)).collect();
        let mut seen = std::collections::HashSet::new();
        for (n, sp) in &names {
            if !seen.insert(n.clone()) {
                return self.error(&format!("duplicate parameter '{}'", n), *sp);
            }
        }
        let outer = self.ctx.clone();
        let new_ctx = FnCtx {
            yield_kw: false,
            await_kw: is_async,
            // ConciseBody is [~Await] (15.3): `await` is a name there unless in a module; an
            // arrow is also a function boundary for the static block's rule (15.7.1).
            await_reserved: false,
            allow_return: true,
            allow_super_call: outer.allow_super_call,
            allow_super_prop: outer.allow_super_prop,
            allow_new_target: outer.allow_new_target,
            no_arguments: outer.no_arguments,
            in_params: false,
            in_static_block: false,
            labels: Vec::new(),
            pending_labels: 0,
            in_iteration: 0,
            in_switch: 0,
        };
        let saved_ctx = std::mem::replace(&mut self.ctx, new_ctx);
        let saved_strict = self.strict;
        let saved_marks = (self.last_yield, self.last_await, self.last_await_ident);
        let saved_cover = self.cover_err.take();
        self.push_scope(super::scope::ScopeKind::Function);
        {
            let s = self.scopes.last_mut().unwrap();
            for (n, _) in &names {
                s.params.insert(n.clone());
            }
        }
        let r: PResult<ArrowBody> = (|| {
            if self.at(T::LBrace) {
                self.bump()?;
                let saved_in = std::mem::replace(&mut self.in_allowed, true);
                let r = self.parse_body_with_directives(T::RBrace, |_, _| Ok(()));
                self.in_allowed = saved_in;
                let (body, use_strict) = r?;
                self.expect(T::RBrace)?;
                if use_strict && !params.is_simple() {
                    return self.error("'use strict' is not allowed with non-simple parameters", params.span);
                }
                if self.strict && !saved_strict {
                    self.check_strict_params(&names)?;
                }
                Ok(ArrowBody::Block(body))
            } else {
                Ok(ArrowBody::Expr(Box::new(self.parse_assignment_checked()?)))
            }
        })();
        self.pop_scope();
        let strict = self.strict;
        self.strict = saved_strict;
        self.ctx = saved_ctx;
        self.cover_err = saved_cover;
        (self.last_yield, self.last_await, self.last_await_ident) = saved_marks;
        let body = r?;
        Ok(Expr {
            kind: ExprKind::Arrow(Box::new(Arrow { params, body, is_async, strict, span: self.span_from(start) })),
            span: self.span_from(start),
        })
    }

    /// Parameter names read in sloppy code, now in strict mode code (a Use Strict Directive
    /// in the body): 15.2.1 / 13.1.1 again under strict rules.
    pub(crate) fn check_strict_params(&mut self, names: &[(Box<str>, Span)]) -> PResult<()> {
        let mut seen = std::collections::HashSet::new();
        for (n, sp) in names {
            if &**n == "eval" || &**n == "arguments" {
                return self.error(&format!("'{}' cannot be bound in strict mode code", n), *sp);
            }
            if Self::is_strict_reserved(n) {
                return self.error(&format!("'{}' is reserved in strict mode code", n), *sp);
            }
            if !seen.insert(n.clone()) {
                return self.error(&format!("duplicate parameter '{}'", n), *sp);
            }
        }
        Ok(())
    }
}

pub(crate) fn assign_op(k: T) -> AssignOp {
    match k {
        T::Eq => AssignOp::Assign,
        T::PlusEq => AssignOp::Add,
        T::MinusEq => AssignOp::Sub,
        T::StarEq => AssignOp::Mul,
        T::SlashEq => AssignOp::Div,
        T::PercentEq => AssignOp::Rem,
        T::StarStarEq => AssignOp::Exp,
        T::ShlEq => AssignOp::Shl,
        T::ShrEq => AssignOp::Shr,
        T::UShrEq => AssignOp::UShr,
        T::AmpEq => AssignOp::BitAnd,
        T::PipeEq => AssignOp::BitOr,
        T::CaretEq => AssignOp::BitXor,
        T::AmpAmpEq => AssignOp::And,
        T::PipePipeEq => AssignOp::Or,
        T::QQEq => AssignOp::Coalesce,
        _ => unreachable!(),
    }
}

/// `x.#p` or `x?.#p` (at the end of a chain).
fn is_private_reference(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Member { prop: MemberProp::Private(_), .. } => true,
        ExprKind::OptionalChain(inner) => is_private_reference(inner),
        _ => false,
    }
}

/// A BigInt literal's value in decimal (for a property key, 13.2.5.3 PropName via ToString).
fn bigint_decimal(digits: &str, radix: u32) -> String {
    // Schoolbook conversion: base 10^9 limbs. Linear per digit times limbs (keys are short).
    let mut limbs: Vec<u32> = vec![0];
    for c in digits.chars() {
        let d = c.to_digit(radix).unwrap_or(0) as u64;
        let mut carry = d;
        for l in limbs.iter_mut() {
            let v = *l as u64 * radix as u64 + carry;
            *l = (v % 1_000_000_000) as u32;
            carry = v / 1_000_000_000;
        }
        while carry > 0 {
            limbs.push((carry % 1_000_000_000) as u32);
            carry /= 1_000_000_000;
        }
    }
    let mut s = format!("{}", limbs.last().unwrap());
    for l in limbs.iter().rev().skip(1) {
        s.push_str(&format!("{:09}", l));
    }
    s
}
