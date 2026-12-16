//! Patterns: 14.3.3 Destructuring Binding Patterns, and 13.15.5 Destructuring Assignment as
//! the refinement of an ObjectLiteral / ArrayLiteral (13.15.1: "the LeftHandSideExpression is
//! reparsed as an AssignmentPattern"), and arrow parameters as the refinement of
//! CoverParenthesizedExpressionAndArrowParameterList (15.3.1).

use super::expr::take;
use super::{PResult, Parser};
use crate::ast::*;
use crate::error::Span;
use crate::token::T;

impl<'a> Parser<'a> {
    /// BindingIdentifier | BindingPattern (14.3.3), without an initializer.
    pub(crate) fn parse_binding_target(&mut self) -> PResult<Pattern> {
        self.guard()?;
        let start = self.tok.span.start;
        match self.tok.kind {
            T::LBracket => {
                self.bump()?;
                let mut elems = Vec::new();
                let mut rest = None;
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
                        // BindingRestElement :: `...` BindingIdentifier | `...` BindingPattern
                        rest = Some(Box::new(self.parse_binding_target()?));
                        if !self.at(T::RBracket) {
                            return Err(self.unexpected_msg("a rest element must be last"));
                        }
                        break;
                    }
                    elems.push(Some(self.parse_binding_element()?));
                    if !self.at(T::RBracket) {
                        self.expect(T::Comma)?;
                    }
                }
                self.expect(T::RBracket)?;
                Ok(Pattern { kind: PatKind::Array { elems, rest }, span: self.span_from(start) })
            }
            T::LBrace => {
                self.bump()?;
                let mut props = Vec::new();
                let mut rest = None;
                while !self.at(T::RBrace) {
                    let pstart = self.tok.span.start;
                    if self.eat(T::Ellipsis)? {
                        // BindingRestProperty :: `...` BindingIdentifier
                        let id = self.parse_binding_identifier()?;
                        let sp = id.span;
                        rest = Some(Box::new(Pattern { kind: PatKind::Ident(id), span: sp }));
                        if !self.at(T::RBrace) {
                            return Err(self.unexpected_msg("a rest element must be last"));
                        }
                        break;
                    }
                    let key_tok_kind = self.tok.kind;
                    let key = self.parse_property_name()?;
                    if self.eat(T::Colon)? {
                        let value = self.parse_binding_element()?;
                        props.push(ObjPatProp { key, value, shorthand: false, span: self.span_from(pstart) });
                    } else {
                        // SingleNameBinding :: BindingIdentifier Initializer_opt
                        let id = match key {
                            PropKey::Ident(id) if key_tok_kind == T::Ident => id,
                            _ => return Err(self.unexpected_msg("expected ':'")),
                        };
                        self.check_identifier(&id.name, id.span, true)?;
                        let target = Pattern { kind: PatKind::Ident(id.clone()), span: id.span };
                        let value = if self.eat(T::Eq)? {
                            let d = self.parse_assignment_checked_in()?;
                            Pattern {
                                kind: PatKind::Assign { target: Box::new(target), default: Box::new(d) },
                                span: self.span_from(pstart),
                            }
                        } else {
                            target
                        };
                        props.push(ObjPatProp {
                            key: PropKey::Ident(id),
                            value,
                            shorthand: true,
                            span: self.span_from(pstart),
                        });
                    }
                    if !self.at(T::RBrace) {
                        self.expect(T::Comma)?;
                    }
                }
                self.expect(T::RBrace)?;
                Ok(Pattern { kind: PatKind::Object { props, rest }, span: self.span_from(start) })
            }
            _ => {
                let id = self.parse_binding_identifier()?;
                let sp = id.span;
                Ok(Pattern { kind: PatKind::Ident(id), span: sp })
            }
        }
    }

    /// BindingElement :: SingleNameBinding | BindingPattern Initializer_opt
    pub(crate) fn parse_binding_element(&mut self) -> PResult<Pattern> {
        let start = self.tok.span.start;
        let target = self.parse_binding_target()?;
        if self.eat(T::Eq)? {
            let d = self.parse_assignment_checked_in()?;
            return Ok(Pattern {
                kind: PatKind::Assign { target: Box::new(target), default: Box::new(d) },
                span: self.span_from(start),
            });
        }
        Ok(target)
    }

    /// Turns an expression into an assignment target (`binding == false`: 13.15.5
    /// AssignmentPattern or a simple target) or a binding pattern (`binding == true`: arrow
    /// parameters, 14.3.3).
    pub(crate) fn expr_to_target(&mut self, mut e: Expr, binding: bool) -> PResult<Pattern> {
        self.guard()?;
        let span = e.span;
        let bad = |p: &Self, span| p.error("invalid destructuring target", span);
        match take(&mut e) {
            ExprKind::Ident(id) => {
                self.check_target_ident(&id, binding)?;
                Ok(Pattern { kind: PatKind::Ident(id), span })
            }
            k @ (ExprKind::Member { optional: false, .. } | ExprKind::SuperMember(_)) if !binding => {
                Ok(Pattern { kind: PatKind::Expr(Box::new(Expr { kind: k, span })), span })
            }
            ExprKind::Paren(inner) if !binding => {
                // A parenthesized identifier or member is a simple target; a parenthesized
                // literal is not a pattern.
                let mut inner = *inner;
                while let ExprKind::Paren(_) = inner.kind {
                    if let ExprKind::Paren(i) = take(&mut inner) {
                        inner = *i;
                    }
                }
                match &inner.kind {
                    ExprKind::Ident(_) | ExprKind::Member { optional: false, .. } | ExprKind::SuperMember(_) => {
                        let p = self.expr_to_target(inner, false)?;
                        Ok(Pattern { kind: p.kind, span })
                    }
                    _ => bad(self, span),
                }
            }
            ExprKind::Array(elems) => {
                let n = elems.len();
                let mut out = Vec::with_capacity(n);
                let mut rest = None;
                for (i, el) in elems.into_iter().enumerate() {
                    match el {
                        None => out.push(None),
                        Some(ArrayElement::Expr(x)) => out.push(Some(self.expr_to_target_default(x, binding)?)),
                        Some(ArrayElement::Spread(x)) => {
                            if i + 1 != n || self.spread_comma.contains(&x.span.start) {
                                return self.error("a rest element must be last", x.span);
                            }
                            if matches!(x.kind, ExprKind::Assign { .. }) {
                                return self.error("a rest element cannot have a default", x.span);
                            }
                            rest = Some(Box::new(self.expr_to_target(x, binding)?));
                        }
                    }
                }
                Ok(Pattern { kind: PatKind::Array { elems: out, rest }, span })
            }
            ExprKind::Object(props) => {
                let n = props.len();
                let mut out = Vec::with_capacity(n);
                let mut rest = None;
                for (i, p) in props.into_iter().enumerate() {
                    match p {
                        ObjProp::KeyValue { key, value, shorthand, span: psp } => {
                            let value = self.expr_to_target_default(*value, binding)?;
                            out.push(ObjPatProp { key, value, shorthand, span: psp });
                        }
                        ObjProp::Method { span, .. } => return bad(self, span),
                        ObjProp::Spread(x) => {
                            if i + 1 != n || self.spread_comma.contains(&x.span.start) {
                                return self.error("a rest element must be last", x.span);
                            }
                            // Rest properties take a simple target (an identifier when binding).
                            let ok = match &x.kind {
                                ExprKind::Ident(_) => true,
                                ExprKind::Member { optional: false, .. } | ExprKind::SuperMember(_) => !binding,
                                ExprKind::Paren(_) => {
                                    !binding && {
                                        let inner = super::strip_parens(&x);
                                        matches!(
                                            inner.kind,
                                            ExprKind::Ident(_)
                                                | ExprKind::Member { optional: false, .. }
                                                | ExprKind::SuperMember(_)
                                        )
                                    }
                                }
                                _ => false,
                            };
                            if !ok {
                                return self.error("invalid rest element", x.span);
                            }
                            rest = Some(Box::new(self.expr_to_target(x, binding)?));
                        }
                    }
                }
                Ok(Pattern { kind: PatKind::Object { props: out, rest }, span })
            }
            _ => bad(self, span),
        }
    }

    /// An element that may carry a default: `target = value`.
    fn expr_to_target_default(&mut self, mut e: Expr, binding: bool) -> PResult<Pattern> {
        if let ExprKind::Assign { op: AssignOp::Assign, .. } = &e.kind {
            let span = e.span;
            if let ExprKind::Assign { target, value, .. } = take(&mut e) {
                let target = if binding {
                    self.pattern_to_binding(*target)?
                } else {
                    if let PatKind::Ident(id) = &target.kind {
                        let id = id.clone();
                        self.check_target_ident(&id, false)?;
                    }
                    *target
                };
                return Ok(Pattern { kind: PatKind::Assign { target: Box::new(target), default: value }, span });
            }
        }
        self.expr_to_target(e, binding)
    }

    /// An assignment pattern already made (the left of an inner `=`) checked as a binding pattern.
    fn pattern_to_binding(&mut self, p: Pattern) -> PResult<Pattern> {
        self.guard()?;
        match &p.kind {
            PatKind::Ident(id) => {
                let id = id.clone();
                self.check_target_ident(&id, true)?;
                Ok(p)
            }
            PatKind::Expr(_) => self.error("invalid binding target", p.span),
            PatKind::Assign { .. } => {
                let span = p.span;
                if let PatKind::Assign { target, default } = p.kind {
                    let t = self.pattern_to_binding(*target)?;
                    return Ok(Pattern { kind: PatKind::Assign { target: Box::new(t), default }, span });
                }
                unreachable!()
            }
            PatKind::Object { .. } | PatKind::Array { .. } => {
                let span = p.span;
                match p.kind {
                    PatKind::Object { props, rest } => {
                        let mut out = Vec::new();
                        for pp in props {
                            let v = self.pattern_to_binding(pp.value)?;
                            out.push(ObjPatProp { key: pp.key, value: v, shorthand: pp.shorthand, span: pp.span });
                        }
                        let rest = match rest {
                            Some(r) => {
                                if !matches!(r.kind, PatKind::Ident(_)) {
                                    return self.error("invalid rest element", r.span);
                                }
                                Some(Box::new(self.pattern_to_binding(*r)?))
                            }
                            None => None,
                        };
                        Ok(Pattern { kind: PatKind::Object { props: out, rest }, span })
                    }
                    PatKind::Array { elems, rest } => {
                        let mut out = Vec::new();
                        for e in elems {
                            out.push(match e {
                                Some(e) => Some(self.pattern_to_binding(e)?),
                                None => None,
                            });
                        }
                        let rest = match rest {
                            Some(r) => Some(Box::new(self.pattern_to_binding(*r)?)),
                            None => None,
                        };
                        Ok(Pattern { kind: PatKind::Array { elems: out, rest }, span })
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    /// An identifier as a target: 13.15.1 (`eval` / `arguments` in strict mode code) and,
    /// for bindings, 13.1.1 again.
    fn check_target_ident(&mut self, id: &Ident, binding: bool) -> PResult<()> {
        if self.strict && (&*id.name == "eval" || &*id.name == "arguments") {
            return self.error(&format!("cannot assign to '{}' in strict mode code", id.name), id.span);
        }
        if binding {
            self.check_identifier(&id.name, id.span, true)?;
        }
        Ok(())
    }

    /// The left of a for-in/of: an AssignmentPattern if it is a literal, else a simple target.
    pub(crate) fn expr_to_assignment_target(&mut self, e: Expr, _binding: bool) -> PResult<Pattern> {
        if matches!(e.kind, ExprKind::Object(_) | ExprKind::Array(_)) {
            self.expr_to_target(e, false)
        } else {
            self.simple_target(e)
        }
    }

    /// The items of a parenthesized cover, now known to be arrow parameters.
    pub(crate) fn exprs_to_params(&mut self, items: Vec<Expr>, rest: Option<Pattern>, span: Span) -> PResult<Params> {
        let mut out = Vec::with_capacity(items.len());
        for e in items {
            out.push(self.expr_to_target_default(e, true)?);
        }
        Ok(Params { items: out, rest: rest.map(Box::new), span })
    }
}
