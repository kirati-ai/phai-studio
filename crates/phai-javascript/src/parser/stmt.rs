//! 14 ECMAScript Language: Statements and Declarations.

use super::scope::{DeclKind, ScopeKind};
use super::{PResult, Parser};
use crate::ast::*;
use crate::error::Span;
use crate::token::T;

/// Where a Statement stands: what Annex B lets a function declaration do there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StmtPos {
    /// A StatementListItem: declarations allowed.
    List,
    /// The body of an `if`/`else` (B.3.3: a plain FunctionDeclaration in sloppy code).
    IfBody,
    /// The body of a loop or `with`: no function at all, not even labelled (14.7.1.1).
    LoopBody,
    /// The item of a LabelledStatement in a statement list (B.3.1: a labelled function in sloppy code).
    LabelledItem,
    /// The item of a LabelledStatement that is itself a loop body or if body.
    LabelledInBody,
}

impl<'a> Parser<'a> {
    /// 14 StatementListItem :: Statement | Declaration
    pub(crate) fn parse_statement_list_item(&mut self) -> PResult<Stmt> {
        self.guard()?;
        let start = self.tok.span.start;
        if self.tok.kind == T::Ident && !self.tok.escaped {
            match self.tok_text() {
                "function" => return self.parse_function_declaration(start, false, StmtPos::List),
                "class" => {
                    self.ctx.pending_labels = 0;
                    let c = self.parse_class(true, false)?;
                    return Ok(Stmt { kind: StmtKind::Class(Box::new(c)), span: self.span_from(start) });
                }
                "const" => return self.parse_lexical_statement(VarKind::Const),
                "let" if self.let_starts_declaration(true)? => return self.parse_lexical_statement(VarKind::Let),
                "async" if self.async_function_follows()? => {
                    return self.parse_function_declaration(start, false, StmtPos::List)
                }
                "using" if self.using_starts_declaration()? => return self.parse_lexical_statement(VarKind::Using),
                "await" if self.await_using_follows()? => return self.parse_lexical_statement(VarKind::AwaitUsing),
                "import" if self.module && self.import_declaration_follows()? => {
                    return Err(self.unexpected_msg("import declarations are allowed only at the top of a module"))
                }
                "export" if self.module => {
                    return Err(self.unexpected_msg("export declarations are allowed only at the top of a module"))
                }
                _ => {}
            }
        }
        self.parse_statement(StmtPos::List)
    }

    /// `let` starts a LexicalDeclaration here: 14.3.1 / 14.5 ExpressionStatement's lookahead
    /// `let [`. In a StatementListItem `let` followed by an identifier, `[` or `{` declares.
    pub(crate) fn let_starts_declaration(&mut self, list: bool) -> PResult<bool> {
        let t = self.peek()?.clone();
        Ok(match t.kind {
            T::LBracket => true,
            T::LBrace | T::Ident if list => {
                if t.kind == T::Ident {
                    let name = t.name(self.src);
                    // `let in x` / `let instanceof x` are expressions (sloppy `let`).
                    !(name == "in" || name == "instanceof") || t.escaped
                } else {
                    true
                }
            }
            _ => false,
        })
    }

    /// `async [no LineTerminator here] function`
    pub(crate) fn async_function_follows(&mut self) -> PResult<bool> {
        let src = self.src;
        let t = self.peek()?;
        Ok(t.kind == T::Ident
            && !t.escaped
            && !t.nl_before
            && &src[t.span.start as usize..t.span.end as usize] == "function")
    }

    /// `using [no LineTerminator here] BindingIdentifier` (a UsingDeclaration).
    pub(crate) fn using_starts_declaration(&mut self) -> PResult<bool> {
        let t = self.peek()?.clone();
        if t.kind != T::Ident || t.nl_before {
            return Ok(false);
        }
        let name = t.name(self.src);
        if !t.escaped && (name == "in" || name == "instanceof") {
            return Ok(false);
        }
        Ok(true)
    }

    /// `await [no LineTerminator here] using [no LineTerminator here] BindingIdentifier`
    pub(crate) fn await_using_follows(&mut self) -> PResult<bool> {
        if !self.ctx.await_kw || self.ctx.in_static_block {
            if !(self.ctx.await_kw) {
                return Ok(false);
            }
        }
        let t = self.peek()?.clone();
        if t.kind != T::Ident || t.escaped || t.nl_before || t.name(self.src) != "using" {
            return Ok(false);
        }
        // Look one more token ahead.
        let mut lx = self.peeked.as_ref().unwrap().1.clone();
        let t2 = match lx.next_token() {
            Ok(t2) => t2,
            Err(_) => return Ok(false),
        };
        if t2.kind != T::Ident || t2.nl_before {
            return Ok(false);
        }
        let n2 = t2.name(self.src);
        Ok(!(n2 == "in" || n2 == "instanceof") || t2.escaped)
    }

    fn import_declaration_follows(&mut self) -> PResult<bool> {
        let k = self.peek_kind();
        Ok(!matches!(k, T::LParen | T::Dot))
    }

    /// 14 Statement
    pub(crate) fn parse_statement(&mut self, pos: StmtPos) -> PResult<Stmt> {
        self.guard()?;
        let start = self.tok.span.start;
        let labels_here = self.ctx.pending_labels;
        // Only a LabelledStatement keeps the label set going.
        let is_label = self.tok.kind == T::Ident && self.peek_kind() == T::Colon && !self.is_word_reserved_keyword();
        if !is_label {
            self.ctx.pending_labels = 0;
        }
        match self.tok.kind {
            T::LBrace => {
                let body = self.parse_block(ScopeKind::Block)?;
                return Ok(Stmt { kind: StmtKind::Block(body), span: self.span_from(start) });
            }
            T::Semi => {
                self.bump()?;
                return Ok(Stmt { kind: StmtKind::Empty, span: self.span_from(start) });
            }
            T::Ident if !self.tok.escaped => {
                let w = self.tok_text();
                match w {
                    "var" => {
                        self.bump()?;
                        let d = self.parse_var_declarations(VarKind::Var, start, false)?;
                        self.semicolon()?;
                        return Ok(Stmt { kind: StmtKind::Var(d), span: self.span_from(start) });
                    }
                    "if" => return self.parse_if(start),
                    "for" => return self.parse_for(start, labels_here),
                    "while" => {
                        self.bump()?;
                        self.mark_loop_labels(labels_here);
                        self.expect(T::LParen)?;
                        let test = self.parse_expression_in()?;
                        self.expect(T::RParen)?;
                        let body = self.parse_loop_body()?;
                        return Ok(Stmt {
                            kind: StmtKind::While { test: Box::new(test), body: Box::new(body) },
                            span: self.span_from(start),
                        });
                    }
                    "do" => {
                        self.bump()?;
                        self.mark_loop_labels(labels_here);
                        let body = self.parse_loop_body()?;
                        self.expect_word("while")?;
                        self.expect(T::LParen)?;
                        let test = self.parse_expression_in()?;
                        self.expect(T::RParen)?;
                        // 12.10.1: a semicolon is inserted after a do-while's `)` even without a line break.
                        self.eat(T::Semi)?;
                        return Ok(Stmt {
                            kind: StmtKind::DoWhile { body: Box::new(body), test: Box::new(test) },
                            span: self.span_from(start),
                        });
                    }
                    "continue" | "break" => return self.parse_break_continue(start, w == "continue"),
                    "return" => {
                        if !self.ctx.allow_return {
                            return Err(self.unexpected_msg("'return' outside of a function"));
                        }
                        self.bump()?;
                        let arg = if self.at(T::Semi) || self.at(T::RBrace) || self.at(T::Eof) || self.tok.nl_before {
                            None
                        } else {
                            Some(Box::new(self.parse_expression_in()?))
                        };
                        self.semicolon()?;
                        return Ok(Stmt { kind: StmtKind::Return(arg), span: self.span_from(start) });
                    }
                    "with" => {
                        if self.strict {
                            return Err(self.unexpected_msg("'with' is not allowed in strict mode code"));
                        }
                        self.bump()?;
                        self.expect(T::LParen)?;
                        let object = self.parse_expression_in()?;
                        self.expect(T::RParen)?;
                        let body = self.parse_statement(StmtPos::LoopBody)?;
                        return Ok(Stmt {
                            kind: StmtKind::With { object: Box::new(object), body: Box::new(body) },
                            span: self.span_from(start),
                        });
                    }
                    "switch" => return self.parse_switch(start),
                    "throw" => {
                        self.bump()?;
                        if self.tok.nl_before {
                            return Err(self.unexpected_msg("no line break is allowed after 'throw'"));
                        }
                        let arg = self.parse_expression_in()?;
                        self.semicolon()?;
                        return Ok(Stmt { kind: StmtKind::Throw(Box::new(arg)), span: self.span_from(start) });
                    }
                    "try" => return self.parse_try(start),
                    "debugger" => {
                        self.bump()?;
                        self.semicolon()?;
                        return Ok(Stmt { kind: StmtKind::Debugger, span: self.span_from(start) });
                    }
                    "function" => {
                        // 14.5: an ExpressionStatement cannot start with `function`; only
                        // Annex B lets a declaration stand here.
                        return self.parse_function_declaration(start, true, pos);
                    }
                    "class" => return Err(self.unexpected_msg("a class declaration is not allowed here")),
                    "const" => return Err(self.unexpected_msg("a lexical declaration is not allowed here")),
                    "let" => {
                        // ExpressionStatement: [lookahead ∉ { `let [` }]
                        if self.peek_kind() == T::LBracket {
                            return Err(self.unexpected_msg("a lexical declaration is not allowed here"));
                        }
                    }
                    "async" => {
                        if self.async_function_follows()? {
                            return Err(self.unexpected_msg("an async function declaration is not allowed here"));
                        }
                    }
                    "import" if self.module && self.import_declaration_follows()? => {
                        return Err(self.unexpected_msg("import declarations are allowed only at the top of a module"))
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        // LabelledStatement :: LabelIdentifier `:` LabelledItem
        if is_label {
            return self.parse_labelled(start, pos);
        }
        // ExpressionStatement
        let expr = self.parse_expression_in()?;
        self.semicolon()?;
        Ok(Stmt { kind: StmtKind::Expr { expr: Box::new(expr), directive: None }, span: self.span_from(start) })
    }

    /// The current identifier is a keyword that cannot be a label (so `default:` is not one).
    fn is_word_reserved_keyword(&self) -> bool {
        self.tok.kind == T::Ident && !self.tok.escaped && Self::is_reserved_word(self.tok_text())
    }

    fn mark_loop_labels(&mut self, n: usize) {
        let len = self.ctx.labels.len();
        for l in &mut self.ctx.labels[len - n..] {
            l.1 = true;
        }
        self.ctx.pending_labels = 0;
    }

    fn parse_loop_body(&mut self) -> PResult<Stmt> {
        self.ctx.in_iteration += 1;
        let r = self.parse_statement(StmtPos::LoopBody);
        self.ctx.in_iteration -= 1;
        r
    }

    /// 14.2 Block :: `{` StatementList_opt `}`, in a new scope of `kind`.
    pub(crate) fn parse_block(&mut self, kind: ScopeKind) -> PResult<Vec<Stmt>> {
        self.expect(T::LBrace)?;
        self.push_scope(kind);
        let mut body = Vec::new();
        while !self.at(T::RBrace) {
            if self.at(T::Eof) {
                return Err(self.unexpected());
            }
            body.push(self.parse_statement_list_item()?);
        }
        self.pop_scope();
        self.bump()?;
        Ok(body)
    }

    fn parse_lexical_statement(&mut self, kind: VarKind) -> PResult<Stmt> {
        let start = self.tok.span.start;
        self.ctx.pending_labels = 0;
        if kind == VarKind::AwaitUsing {
            self.bump()?; // await
        }
        self.bump()?; // let / const / using
        if matches!(kind, VarKind::Using | VarKind::AwaitUsing) {
            self.check_using_place(start)?;
        }
        let d = self.parse_var_declarations(kind, start, false)?;
        self.semicolon()?;
        Ok(Stmt { kind: StmtKind::Var(d), span: self.span_from(start) })
    }

    /// UsingDeclaration early errors: not at the top of a Script, not directly in a case
    /// clause; `await using` only where `await` is a keyword.
    fn check_using_place(&mut self, start: u32) -> PResult<()> {
        let s = self.scopes.last().unwrap();
        if s.kind == ScopeKind::Script {
            return self.error(
                "'using' declarations are not allowed at the top level of a script",
                Span::new(start, start + 5),
            );
        }
        if s.kind == ScopeKind::Switch {
            return self
                .error("'using' declarations are not allowed directly in a case clause", Span::new(start, start + 5));
        }
        Ok(())
    }

    /// 14.3.1 BindingList / 14.3.2 VariableDeclarationList. `in_for`: the head of a `for`
    /// (initialisers may be missing before `in`/`of`; [~In]).
    pub(crate) fn parse_var_declarations(&mut self, kind: VarKind, start: u32, in_for: bool) -> PResult<VarDecl> {
        let mut decls = Vec::new();
        loop {
            let dstart = self.tok.span.start;
            let target = if matches!(kind, VarKind::Using | VarKind::AwaitUsing) {
                // BindingList[~Pattern]: identifiers only.
                if self.at(T::LBracket) || self.at(T::LBrace) {
                    return Err(self.unexpected_msg("'using' declarations bind identifiers only"));
                }
                let id = self.parse_binding_identifier()?;
                let sp = id.span;
                Pattern { kind: PatKind::Ident(id), span: sp }
            } else {
                self.parse_binding_target()?
            };
            // 14.3.1.1: `let` cannot be a lexically bound name.
            let mut names = Vec::new();
            target.bound_names(&mut names);
            let names: Vec<(Box<str>, Span)> = names.iter().map(|i| (i.name.clone(), i.span)).collect();
            if kind != VarKind::Var {
                for (n, sp) in &names {
                    if &**n == "let" {
                        return self.error("'let' cannot be a lexically bound name", *sp);
                    }
                }
            }
            let init = if self.eat(T::Eq)? { Some(Box::new(self.parse_assignment_checked()?)) } else { None };
            if init.is_none() {
                let at_for_in_of = in_for && (self.is_word("in") || self.is_word("of"));
                let needs = !matches!(target.kind, PatKind::Ident(_))
                    || matches!(kind, VarKind::Const | VarKind::Using | VarKind::AwaitUsing);
                if needs && !at_for_in_of {
                    return Err(self.unexpected_msg("missing initializer in declaration"));
                }
            }
            if !in_for {
                self.declare_names(kind, &names, false)?;
            }
            decls.push(Declarator { target, init, span: self.span_from(dstart) });
            if !self.eat(T::Comma)? {
                break;
            }
        }
        Ok(VarDecl { kind, decls, span: self.span_from(start) })
    }

    pub(crate) fn declare_names(&mut self, kind: VarKind, names: &[(Box<str>, Span)], for_of: bool) -> PResult<()> {
        if kind == VarKind::Var {
            for (n, sp) in names {
                self.declare_var(n, *sp, for_of)?;
            }
        } else {
            for (n, sp) in names {
                self.declare_lexical(n, *sp, DeclKind::LetConst)?;
            }
        }
        Ok(())
    }

    /// 14.6 IfStatement
    fn parse_if(&mut self, start: u32) -> PResult<Stmt> {
        self.bump()?;
        self.expect(T::LParen)?;
        let test = self.parse_expression_in()?;
        self.expect(T::RParen)?;
        let cons = self.parse_statement(StmtPos::IfBody)?;
        let alt = if self.eat_word("else")? { Some(Box::new(self.parse_statement(StmtPos::IfBody)?)) } else { None };
        Ok(Stmt { kind: StmtKind::If { test: Box::new(test), cons: Box::new(cons), alt }, span: self.span_from(start) })
    }

    /// 14.8 ContinueStatement, 14.9 BreakStatement
    fn parse_break_continue(&mut self, start: u32, is_continue: bool) -> PResult<Stmt> {
        let kw_span = self.tok.span;
        self.bump()?;
        let label = if self.tok.kind == T::Ident && !self.tok.nl_before && !self.is_word_reserved_keyword() {
            let id = self.parse_identifier_reference_label()?;
            let found = self.ctx.labels.iter().rev().find(|(n, _)| *n == id.name).cloned();
            match found {
                None => return self.error(&format!("undefined label '{}'", id.name), id.span),
                Some((_, is_loop)) => {
                    if is_continue && !is_loop {
                        return self.error(&format!("'{}' does not label a loop", id.name), id.span);
                    }
                }
            }
            Some(id)
        } else {
            None
        };
        if label.is_none() {
            if is_continue && self.ctx.in_iteration == 0 {
                return self.error("'continue' outside of a loop", kw_span);
            }
            if !is_continue && self.ctx.in_iteration == 0 && self.ctx.in_switch == 0 {
                return self.error("'break' outside of a loop or switch", kw_span);
            }
        }
        self.semicolon()?;
        let kind = if is_continue { StmtKind::Continue(label) } else { StmtKind::Break(label) };
        Ok(Stmt { kind, span: self.span_from(start) })
    }

    /// LabelIdentifier (13.1): the same rules as an IdentifierReference.
    fn parse_identifier_reference_label(&mut self) -> PResult<Ident> {
        let name: Box<str> = self.tok_name().into();
        let span = self.tok.span;
        if &*name == "arguments" || &*name == "eval" {
            // A label may be named `arguments` even in class field initialisers.
        } else {
            self.check_identifier(&name, span, false)?;
        }
        self.bump()?;
        Ok(Ident { name, span })
    }

    /// 14.13 LabelledStatement
    fn parse_labelled(&mut self, start: u32, pos: StmtPos) -> PResult<Stmt> {
        let label = self.parse_identifier_reference_label()?;
        if self.ctx.labels.iter().any(|(n, _)| *n == label.name) {
            return self.error(&format!("label '{}' has already been declared", label.name), label.span);
        }
        self.expect(T::Colon)?;
        self.ctx.labels.push((label.name.clone(), false));
        self.ctx.pending_labels += 1;
        // LabelledItem :: Statement | FunctionDeclaration
        let item_pos = match pos {
            StmtPos::List | StmtPos::LabelledItem => StmtPos::LabelledItem,
            _ => StmtPos::LabelledInBody,
        };
        let body = if self.is_word("function") {
            self.ctx.pending_labels = 0;
            self.parse_function_declaration(self.tok.span.start, true, item_pos)
        } else {
            self.parse_statement(item_pos)
        };
        self.ctx.labels.pop();
        self.ctx.pending_labels = 0;
        let body = body?;
        Ok(Stmt { kind: StmtKind::Labeled { label, body: Box::new(body) }, span: self.span_from(start) })
    }

    /// 14.12 SwitchStatement
    fn parse_switch(&mut self, start: u32) -> PResult<Stmt> {
        self.bump()?;
        self.expect(T::LParen)?;
        let disc = self.parse_expression_in()?;
        self.expect(T::RParen)?;
        self.expect(T::LBrace)?;
        self.push_scope(ScopeKind::Switch);
        self.ctx.in_switch += 1;
        let mut cases = Vec::new();
        let mut seen_default = false;
        while !self.at(T::RBrace) {
            let cstart = self.tok.span.start;
            let test = if self.eat_word("case")? {
                Some(Box::new(self.parse_expression_in()?))
            } else if self.is_word("default") {
                if seen_default {
                    return Err(self.unexpected_msg("more than one default clause"));
                }
                seen_default = true;
                self.bump()?;
                None
            } else {
                return Err(self.unexpected_msg("expected 'case' or 'default'"));
            };
            self.expect(T::Colon)?;
            let mut body = Vec::new();
            while !self.at(T::RBrace) && !self.is_word("case") && !self.is_word("default") {
                if self.at(T::Eof) {
                    return Err(self.unexpected());
                }
                body.push(self.parse_statement_list_item()?);
            }
            cases.push(SwitchCase { test, body, span: self.span_from(cstart) });
        }
        self.ctx.in_switch -= 1;
        self.pop_scope();
        self.bump()?;
        Ok(Stmt { kind: StmtKind::Switch { discriminant: Box::new(disc), cases }, span: self.span_from(start) })
    }

    /// 14.15 TryStatement
    fn parse_try(&mut self, start: u32) -> PResult<Stmt> {
        self.bump()?;
        let block = self.parse_block(ScopeKind::Block)?;
        let mut handler = None;
        let mut finalizer = None;
        if self.is_word("catch") {
            let cstart = self.tok.span.start;
            self.bump()?;
            let mut param = None;
            self.push_scope(ScopeKind::Catch);
            if self.eat(T::LParen)? {
                let p = self.parse_binding_target()?;
                let mut names = Vec::new();
                p.bound_names(&mut names);
                // 14.15.1: BoundNames of CatchParameter has no duplicates.
                let names: Vec<(Box<str>, Span)> = names.iter().map(|i| (i.name.clone(), i.span)).collect();
                {
                    let s = self.scopes.last_mut().unwrap();
                    s.simple_catch = matches!(p.kind, PatKind::Ident(_));
                    for (n, sp) in &names {
                        if !s.params.insert(n.clone()) {
                            return self.error(&format!("'{}' has already been declared", n), *sp);
                        }
                    }
                }
                self.expect(T::RParen)?;
                param = Some(p);
            }
            // The Block shares the Catch scope (its lexical names meet the parameter's).
            self.expect_lbrace_no_scope()?;
            let mut body = Vec::new();
            while !self.at(T::RBrace) {
                if self.at(T::Eof) {
                    return Err(self.unexpected());
                }
                body.push(self.parse_statement_list_item()?);
            }
            self.bump()?;
            self.pop_scope();
            handler = Some(CatchClause { param, body, span: self.span_from(cstart) });
        }
        if self.eat_word("finally")? {
            finalizer = Some(self.parse_block(ScopeKind::Block)?);
        }
        if handler.is_none() && finalizer.is_none() {
            return Err(self.unexpected_msg("expected 'catch' or 'finally'"));
        }
        Ok(Stmt { kind: StmtKind::Try { block, handler, finalizer }, span: self.span_from(start) })
    }

    fn expect_lbrace_no_scope(&mut self) -> PResult<()> {
        self.expect(T::LBrace)?;
        Ok(())
    }

    /// 14.7.4 ForStatement, 14.7.5 ForIn/OfStatement (and for-await-of).
    fn parse_for(&mut self, start: u32, labels_here: usize) -> PResult<Stmt> {
        self.bump()?;
        self.mark_loop_labels(labels_here);
        let mut is_await = false;
        if self.is_word("await") {
            if !self.ctx.await_kw || self.ctx.in_static_block {
                return Err(self.unexpected_msg("'for await' is only valid in async functions and modules"));
            }
            if self.ctx.in_params {
                return Err(self.unexpected_msg("'await' is not allowed in parameters"));
            }
            self.last_await = Some(self.tok.span.start);
            self.bump()?;
            is_await = true;
        }
        self.expect(T::LParen)?;
        self.push_scope(ScopeKind::For);
        let r = self.parse_for_rest(start, is_await);
        self.pop_scope();
        r
    }

    fn parse_for_rest(&mut self, start: u32, is_await: bool) -> PResult<Stmt> {
        let head_start = self.tok.span.start;
        // for ( ; ...
        if self.at(T::Semi) {
            if is_await {
                return Err(self.unexpected_msg("'for await' needs 'of'"));
            }
            return self.parse_for_classic(start, None);
        }
        // Declarations in the head.
        let decl_kind = if self.tok.kind == T::Ident && !self.tok.escaped {
            match self.tok_text() {
                "var" => Some(VarKind::Var),
                "const" => Some(VarKind::Const),
                "let" if self.let_starts_for_declaration()? => Some(VarKind::Let),
                "using" if self.using_starts_for_declaration()? => Some(VarKind::Using),
                "await" if self.await_using_follows()? => Some(VarKind::AwaitUsing),
                _ => None,
            }
        } else {
            None
        };
        if let Some(kind) = decl_kind {
            if kind == VarKind::AwaitUsing {
                self.bump()?;
            }
            self.bump()?;
            let saved_in = std::mem::replace(&mut self.in_allowed, false);
            let decl = self.parse_var_declarations(kind, head_start, true);
            self.in_allowed = saved_in;
            let decl = decl?;
            let mut names = Vec::new();
            for d in &decl.decls {
                d.target.bound_names(&mut names);
            }
            let names: Vec<(Box<str>, Span)> = names.iter().map(|i| (i.name.clone(), i.span)).collect();
            if self.is_word("of") || self.is_word("in") {
                let is_of = self.is_word("of");
                if is_await && !is_of {
                    return Err(self.unexpected_msg("'for await' needs 'of'"));
                }
                if decl.decls.len() != 1 {
                    return Err(self.unexpected_msg("only one binding is allowed in a for-in/of head"));
                }
                if !is_of && matches!(kind, VarKind::Using | VarKind::AwaitUsing) {
                    return Err(self.unexpected_msg("'using' is not allowed in a for-in head"));
                }
                if let Some(init) = &decl.decls[0].init {
                    // B.3.5: `for (var x = 1 in o)` in sloppy code with a plain identifier.
                    let ok = !is_of
                        && kind == VarKind::Var
                        && !self.strict
                        && self.annex_b
                        && matches!(decl.decls[0].target.kind, PatKind::Ident(_));
                    if !ok {
                        return self.error("a for-in/of head cannot have an initializer", init.span);
                    }
                }
                // 14.7.5.1: no bound name `let`, no duplicates.
                if kind != VarKind::Var {
                    let mut seen = std::collections::HashSet::new();
                    for (n, sp) in &names {
                        if !seen.insert(n.clone()) {
                            return self.error(&format!("'{}' has already been declared", n), *sp);
                        }
                    }
                }
                self.declare_names(kind, &names, is_of)?;
                self.bump()?;
                let right = if is_of { self.parse_assignment_checked_in()? } else { self.parse_expression_in()? };
                self.expect(T::RParen)?;
                let body = self.parse_for_body(kind != VarKind::Var, &names)?;
                let left = ForHead::Var(decl);
                let kind = if is_of {
                    StmtKind::ForOf { left, right: Box::new(right), body: Box::new(body), is_await }
                } else {
                    StmtKind::ForIn { left, right: Box::new(right), body: Box::new(body) }
                };
                return Ok(Stmt { kind, span: self.span_from(start) });
            }
            if is_await {
                return Err(self.unexpected_msg("'for await' needs 'of'"));
            }
            // A classic for: declarations need their initialisers.
            for d in &decl.decls {
                if d.init.is_none()
                    && (!matches!(d.target.kind, PatKind::Ident(_))
                        || matches!(kind, VarKind::Const | VarKind::Using | VarKind::AwaitUsing))
                {
                    return self.error("missing initializer in declaration", d.span);
                }
            }
            self.declare_names(kind, &names, false)?;
            return self.parse_for_classic(start, Some(ForInit::Var(decl)));
        }
        // An expression or a LeftHandSideExpression.
        let starts_with_let = self.is_word("let");
        let starts_with_async = self.is_word("async") && !self.tok.escaped;
        let saved_in = std::mem::replace(&mut self.in_allowed, false);
        let saved_cover = self.cover_err.take();
        let expr = self.parse_expression_raw();
        self.in_allowed = saved_in;
        let expr = expr?;
        if self.is_word("of") || self.is_word("in") {
            let is_of = self.is_word("of");
            if is_await && !is_of {
                return Err(self.unexpected_msg("'for await' needs 'of'"));
            }
            // [lookahead ∉ { let, async of }] for for-of; [lookahead ≠ let [] for for-in.
            if is_of && starts_with_let {
                return self.error("'let' cannot start a for-of head", expr.span);
            }
            if is_of && !is_await && starts_with_async {
                if let ExprKind::Ident(i) = &expr.kind {
                    if &*i.name == "async" {
                        return self.error("'async of' is not allowed in a for-of head", expr.span);
                    }
                }
            }
            let target = self.expr_to_assignment_target(expr, false)?;
            self.cover_err = saved_cover;
            self.bump()?;
            let right = if is_of { self.parse_assignment_checked_in()? } else { self.parse_expression_in()? };
            self.expect(T::RParen)?;
            let body = self.parse_for_body(false, &[])?;
            let left = ForHead::Pattern(target);
            let kind = if is_of {
                StmtKind::ForOf { left, right: Box::new(right), body: Box::new(body), is_await }
            } else {
                StmtKind::ForIn { left, right: Box::new(right), body: Box::new(body) }
            };
            return Ok(Stmt { kind, span: self.span_from(start) });
        }
        if let Some(e) = self.cover_err.take() {
            return Err(e);
        }
        self.cover_err = saved_cover;
        if is_await {
            return Err(self.unexpected_msg("'for await' needs 'of'"));
        }
        self.parse_for_classic(start, Some(ForInit::Expr(Box::new(expr))))
    }

    /// `let` in a for head: `let` followed by an identifier, `[` or `{` declares.
    fn let_starts_for_declaration(&mut self) -> PResult<bool> {
        let t = self.peek()?.clone();
        Ok(match t.kind {
            T::LBracket | T::LBrace => true,
            T::Ident => {
                let n = t.name(self.src);
                // `for (let in o)` (sloppy): `let` is the target.
                !(n == "in" && !t.escaped) && !(n == "instanceof" && !t.escaped) || self.strict
            }
            _ => false,
        })
    }

    /// `using` in a for head: ForDeclaration's `[lookahead ≠ using of]`.
    fn using_starts_for_declaration(&mut self) -> PResult<bool> {
        let t = self.peek()?.clone();
        if t.kind != T::Ident || t.nl_before {
            return Ok(false);
        }
        let n = t.name(self.src);
        if !t.escaped && (n == "in" || n == "of" || n == "instanceof") {
            if n == "of" {
                // `for (using of = ...;;)` / `for (using of;;)`: a declaration of `of`.
                let mut lx = self.peeked.as_ref().unwrap().1.clone();
                if let Ok(t2) = lx.next_token() {
                    return Ok(matches!(t2.kind, T::Eq | T::Semi));
                }
            }
            return Ok(false);
        }
        Ok(true)
    }

    fn parse_for_classic(&mut self, start: u32, init: Option<ForInit>) -> PResult<Stmt> {
        self.expect(T::Semi)?;
        let test = if self.at(T::Semi) { None } else { Some(Box::new(self.parse_expression_in()?)) };
        self.expect(T::Semi)?;
        let update = if self.at(T::RParen) { None } else { Some(Box::new(self.parse_expression_in()?)) };
        self.expect(T::RParen)?;
        let lexical: Vec<(Box<str>, Span)> = match &init {
            Some(ForInit::Var(d)) if d.kind != VarKind::Var => {
                let mut names = Vec::new();
                for dd in &d.decls {
                    dd.target.bound_names(&mut names);
                }
                names.iter().map(|i| (i.name.clone(), i.span)).collect()
            }
            _ => Vec::new(),
        };
        let body = self.parse_for_body(!lexical.is_empty(), &lexical)?;
        Ok(Stmt { kind: StmtKind::For { init, test, update, body: Box::new(body) }, span: self.span_from(start) })
    }

    /// The body of a for statement. Its var names must not meet the head's lexical names
    /// (14.7.4.1, 14.7.5.1): the head's scope is still open, so `declare_var` sees them.
    fn parse_for_body(&mut self, _lexical: bool, _names: &[(Box<str>, Span)]) -> PResult<Stmt> {
        self.parse_loop_body()
    }

    /// 15.2 FunctionDeclaration (and its generator and async siblings) as a statement.
    /// `stmt_only`: reached as a Statement, where only Annex B allows a plain function.
    pub(crate) fn parse_function_declaration(&mut self, start: u32, stmt_only: bool, pos: StmtPos) -> PResult<Stmt> {
        self.ctx.pending_labels = 0;
        let is_async = self.is_word("async");
        if stmt_only || pos != StmtPos::List {
            let plain_allowed =
                !self.strict && self.annex_b && matches!(pos, StmtPos::IfBody | StmtPos::LabelledItem) && !is_async;
            if !plain_allowed {
                return Err(self.unexpected_msg("a function declaration is not allowed here"));
            }
        }
        // B.3.3: a function as the body of an `if` is as if in a Block of its own.
        let own_block = pos == StmtPos::IfBody;
        if own_block {
            self.push_scope(ScopeKind::Block);
        }
        let f = self.parse_function(super::func::FnPlace::Decl, start);
        if own_block {
            self.pop_scope();
        }
        let f = f?;
        if (f.is_generator || f.is_async) && pos != StmtPos::List {
            return self.error("a generator or async function declaration is not allowed here", f.span);
        }
        Ok(Stmt { kind: StmtKind::Function(Box::new(f)), span: self.span_from(start) })
    }
}
