//! 15 ECMAScript Language: Functions and Classes.

use super::scope::{ClassScope, DeclKind, PrivKind, ScopeKind};
use super::{FnCtx, PResult, Parser};
use crate::ast::*;
use crate::error::Span;
use crate::token::T;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FnPlace {
    /// A HoistableDeclaration: a name is needed.
    Decl,
    /// `export default function (...)`: the name may be left out.
    DefaultDecl,
    /// A FunctionExpression (and its kin).
    Expr,
}

/// What kind of method a function is, for its context.
#[derive(Clone, Copy)]
struct MethodInfo {
    kind: MethodKind,
    /// `super()` allowed: the constructor of a class with `extends`.
    super_call: bool,
}

impl<'a> Parser<'a> {
    /// 15.2 FunctionDeclaration / FunctionExpression, 15.5 generators, 15.8 async functions,
    /// 15.6 async generators. The current token is `async` or `function`.
    pub(crate) fn parse_function(&mut self, place: FnPlace, start: u32) -> PResult<Function> {
        let is_async = self.eat_word("async")?;
        self.expect_word("function")?;
        let is_gen = self.eat(T::Star)?;
        let mut id = None;
        if self.tok.kind == T::Ident {
            let ident = if place == FnPlace::Expr {
                // The name of an expression is read with the function's own [Yield, Await]
                // (15.2: `function BindingIdentifier[~Yield, ~Await]`; 15.5, 15.6, 15.8 the same
                // with their own parameters).
                let saved = self.ctx.clone();
                self.ctx.yield_kw = is_gen;
                self.ctx.await_kw = is_async;
                self.ctx.await_reserved = false;
                self.ctx.no_arguments = false;
                let r = self.parse_binding_identifier();
                self.ctx = saved;
                r?
            } else {
                self.parse_binding_identifier()?
            };
            id = Some(ident);
        } else if place == FnPlace::Decl {
            return Err(self.unexpected_msg("expected a function name"));
        }
        if place != FnPlace::Expr {
            if let Some(i) = &id {
                let (n, sp) = (i.name.clone(), i.span);
                self.declare_function(&n, sp, !is_async && !is_gen)?;
            }
        }
        self.parse_function_rest(start, id, is_async, is_gen, None)
    }

    /// From `(` to the end of the body. `method`: a method of a class or object literal.
    fn parse_function_rest(
        &mut self,
        start: u32,
        id: Option<Ident>,
        is_async: bool,
        is_gen: bool,
        method: Option<MethodInfo>,
    ) -> PResult<Function> {
        let new_ctx = FnCtx {
            yield_kw: is_gen,
            await_kw: is_async,
            await_reserved: false,
            allow_return: true,
            allow_super_call: method.map(|m| m.super_call).unwrap_or(false),
            allow_super_prop: method.is_some(),
            allow_new_target: true,
            no_arguments: false,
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
        let saved_in = std::mem::replace(&mut self.in_allowed, true);
        self.push_scope(ScopeKind::Function);
        let r = self.parse_function_inner(start, id, is_async, is_gen, method, saved_strict);
        self.pop_scope();
        self.strict = saved_strict;
        self.ctx = saved_ctx;
        self.cover_err = saved_cover;
        self.in_allowed = saved_in;
        (self.last_yield, self.last_await, self.last_await_ident) = saved_marks;
        r
    }

    fn parse_function_inner(
        &mut self,
        start: u32,
        id: Option<Ident>,
        is_async: bool,
        is_gen: bool,
        method: Option<MethodInfo>,
        outer_strict: bool,
    ) -> PResult<Function> {
        let params_start = self.tok.span.start;
        self.expect(T::LParen)?;
        self.ctx.in_params = true;
        let params = self.parse_formal_params(params_start);
        self.ctx.in_params = false;
        let params = params?;
        if let Some(m) = method {
            match m.kind {
                // 15.4.1: a getter has no parameters, a setter exactly one and no rest.
                MethodKind::Get if !params.items.is_empty() || params.rest.is_some() => {
                    return self.error("a getter takes no parameters", params.span);
                }
                MethodKind::Set if params.items.len() != 1 || params.rest.is_some() => {
                    return self.error("a setter takes exactly one parameter", params.span);
                }
                _ => {}
            }
        }
        let mut names = Vec::new();
        for p in &params.items {
            p.bound_names(&mut names);
        }
        if let Some(r) = &params.rest {
            r.bound_names(&mut names);
        }
        let names: Vec<(Box<str>, Span)> = names.iter().map(|i| (i.name.clone(), i.span)).collect();
        // 15.2.1: duplicates are errors in strict code, with non-simple parameters, and in
        // UniqueFormalParameters (methods).
        if self.strict || !params.is_simple() || method.is_some() {
            let mut seen = std::collections::HashSet::new();
            for (n, sp) in &names {
                if !seen.insert(n.clone()) {
                    return self.error(&format!("duplicate parameter '{}'", n), *sp);
                }
            }
        }
        {
            let s = self.scopes.last_mut().unwrap();
            for (n, _) in &names {
                s.params.insert(n.clone());
            }
        }
        self.expect(T::LBrace)?;
        let (body, use_strict) = self.parse_body_with_directives(T::RBrace, |_, _| Ok(()))?;
        self.expect(T::RBrace)?;
        if use_strict && !params.is_simple() {
            return self.error("'use strict' is not allowed in a function with non-simple parameters", params.span);
        }
        if self.strict && !outer_strict {
            self.check_strict_params(&names)?;
            if let Some(i) = &id {
                if &*i.name == "eval" || &*i.name == "arguments" {
                    return self.error(&format!("'{}' cannot be bound in strict mode code", i.name), i.span);
                }
                if Self::is_strict_reserved(&i.name) {
                    return self.error(&format!("'{}' is reserved in strict mode code", i.name), i.span);
                }
            }
        }
        Ok(Function {
            id,
            params,
            body,
            is_async,
            is_generator: is_gen,
            strict: self.strict,
            span: self.span_from(start),
        })
    }

    /// 15.1 FormalParameters, after `(`; reads the `)`.
    fn parse_formal_params(&mut self, start: u32) -> PResult<Params> {
        let mut items = Vec::new();
        let mut rest = None;
        while !self.at(T::RParen) {
            if self.eat(T::Ellipsis)? {
                rest = Some(Box::new(self.parse_binding_target()?));
                if !self.at(T::RParen) {
                    return Err(self.unexpected_msg("a rest parameter must be last"));
                }
                break;
            }
            items.push(self.parse_binding_element()?);
            if !self.at(T::RParen) {
                self.expect(T::Comma)?;
            }
        }
        self.expect(T::RParen)?;
        Ok(Params { items, rest, span: self.span_from(start) })
    }

    /// 15.4 MethodDefinition (and generator, async methods): from `(`.
    pub(crate) fn parse_method(
        &mut self,
        kind: MethodKind,
        is_async: bool,
        is_gen: bool,
        _is_ctor: bool,
        super_call: bool,
        start: u32,
    ) -> PResult<Function> {
        self.parse_function_rest(start, None, is_async, is_gen, Some(MethodInfo { kind, super_call }))
    }

    /// 15.7 ClassDeclaration / ClassExpression. `default_export`: `export default class`,
    /// where the name may be left out.
    pub(crate) fn parse_class(&mut self, is_decl: bool, default_export: bool) -> PResult<Class> {
        let start = self.tok.span.start;
        self.expect_word("class")?;
        // 11.2.2: all parts of a class are strict mode code.
        let saved_strict = self.strict;
        self.strict = true;
        let r = self.parse_class_inner(start, is_decl, default_export);
        self.strict = saved_strict;
        r
    }

    fn parse_class_inner(&mut self, start: u32, is_decl: bool, default_export: bool) -> PResult<Class> {
        let mut id = None;
        if self.tok.kind == T::Ident && !self.is_word("extends") {
            let i = self.parse_binding_identifier()?;
            if is_decl {
                let (n, sp) = (i.name.clone(), i.span);
                self.declare_lexical(&n, sp, DeclKind::Class)?;
            }
            id = Some(i);
        } else if is_decl && !default_export {
            return Err(self.unexpected_msg("expected a class name"));
        }
        let mut super_class = None;
        if self.eat_word("extends")? {
            let e = self.parse_lhs(None)?;
            if let Some(err) = self.cover_err.take() {
                return Err(err);
            }
            super_class = Some(Box::new(e));
        }
        let derived = super_class.is_some();
        self.expect(T::LBrace)?;
        self.classes.push(ClassScope::default());
        let mut body = Vec::new();
        let mut has_ctor = false;
        while !self.at(T::RBrace) {
            if self.eat(T::Semi)? {
                continue;
            }
            if self.at(T::Eof) {
                return Err(self.unexpected());
            }
            let el = self.parse_class_element(derived, &mut has_ctor)?;
            body.push(el);
        }
        self.close_class()?;
        self.bump()?;
        Ok(Class { id, super_class, body, span: self.span_from(start) })
    }

    /// 15.7 ClassElement
    fn parse_class_element(&mut self, derived: bool, has_ctor: &mut bool) -> PResult<ClassElement> {
        self.guard()?;
        let start = self.tok.span.start;
        let mut is_static = false;
        if self.is_word("static") {
            let pk = self.peek_kind();
            if pk == T::LBrace {
                self.bump()?;
                return self.parse_static_block(start);
            }
            if !matches!(pk, T::LParen | T::Eq | T::Semi | T::RBrace) {
                self.bump()?;
                is_static = true;
            }
        }
        // The MethodDefinition (its [[SourceText]]) starts after `static`.
        let method_start = self.tok.span.start;
        let (is_async, is_gen, accessor) = self.parse_method_modifiers(true)?;
        let key_span = self.tok.span;
        let key =
            if self.at(T::PrivateName) { PropKey::Private(self.private_ident()?) } else { self.parse_property_name()? };
        let name = match &key {
            PropKey::Ident(_) | PropKey::Str(..) => key.static_name(),
            _ => None,
        };
        if self.at(T::LParen) {
            let is_ctor = !is_static && name.as_deref() == Some("constructor");
            if is_ctor {
                if is_async || is_gen || accessor.is_some() {
                    return self.error("a class constructor cannot be a getter, setter, generator or async", key_span);
                }
                if *has_ctor {
                    return self.error("a class has only one constructor", key_span);
                }
                *has_ctor = true;
            }
            if is_static && name.as_deref() == Some("prototype") {
                return self.error("a static method cannot be named 'prototype'", key_span);
            }
            let kind = if is_ctor { MethodKind::Constructor } else { accessor.unwrap_or(MethodKind::Method) };
            if let PropKey::Private(p) = &key {
                let pk = match kind {
                    MethodKind::Get => PrivKind::Getter,
                    MethodKind::Set => PrivKind::Setter,
                    _ => PrivKind::Method,
                };
                let (n, sp) = (p.name.clone(), p.span);
                self.declare_private(&n, sp, pk, is_static)?;
            }
            let func = self.parse_method(kind, is_async, is_gen, is_ctor, is_ctor && derived, method_start)?;
            return Ok(ClassElement::Method {
                key,
                kind,
                is_static,
                func: Box::new(func),
                span: self.span_from(start),
            });
        }
        if is_async || is_gen || accessor.is_some() {
            return Err(self.unexpected_msg("expected '('"));
        }
        // FieldDefinition (15.7.1): not named `constructor`; static not `prototype`.
        if name.as_deref() == Some("constructor") {
            return self.error("a class field cannot be named 'constructor'", key_span);
        }
        if is_static && name.as_deref() == Some("prototype") {
            return self.error("a static class field cannot be named 'prototype'", key_span);
        }
        if let PropKey::Private(p) = &key {
            let (n, sp) = (p.name.clone(), p.span);
            self.declare_private(&n, sp, PrivKind::Field, is_static)?;
        }
        let value = if self.eat(T::Eq)? { Some(Box::new(self.parse_field_initializer()?)) } else { None };
        self.semicolon()?;
        Ok(ClassElement::Field { key, value, is_static, span: self.span_from(start) })
    }

    /// A field's Initializer: its own function-like context (no `arguments`, no `super()`).
    fn parse_field_initializer(&mut self) -> PResult<Expr> {
        let new_ctx = FnCtx {
            allow_super_prop: true,
            allow_new_target: true,
            no_arguments: true,
            // Initializer[~Await] (15.7): `await` is a name there unless in a module.
            await_reserved: false,
            ..FnCtx::default()
        };
        let saved_ctx = std::mem::replace(&mut self.ctx, new_ctx);
        let saved_marks = (self.last_yield, self.last_await, self.last_await_ident);
        let r = self.parse_assignment_checked_in();
        self.ctx = saved_ctx;
        (self.last_yield, self.last_await, self.last_await_ident) = saved_marks;
        r
    }

    /// 15.7 ClassStaticBlock: `static {` ... `}`.
    fn parse_static_block(&mut self, start: u32) -> PResult<ClassElement> {
        self.expect(T::LBrace)?;
        let new_ctx = FnCtx {
            allow_super_prop: true,
            allow_new_target: true,
            no_arguments: true,
            await_reserved: true,
            in_static_block: true,
            ..FnCtx::default()
        };
        let saved_ctx = std::mem::replace(&mut self.ctx, new_ctx);
        let saved_marks = (self.last_yield, self.last_await, self.last_await_ident);
        let saved_in = std::mem::replace(&mut self.in_allowed, true);
        self.push_scope(ScopeKind::Function);
        let r: PResult<Vec<Stmt>> = (|| {
            let mut body = Vec::new();
            while !self.at(T::RBrace) {
                if self.at(T::Eof) {
                    return Err(self.unexpected());
                }
                body.push(self.parse_statement_list_item()?);
            }
            Ok(body)
        })();
        self.pop_scope();
        self.ctx = saved_ctx;
        self.in_allowed = saved_in;
        (self.last_yield, self.last_await, self.last_await_ident) = saved_marks;
        let body = r?;
        self.expect(T::RBrace)?;
        Ok(ClassElement::StaticBlock { body, span: self.span_from(start) })
    }
}
