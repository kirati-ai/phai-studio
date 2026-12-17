//! The parser: ECMA-262 chapters 13 (expressions), 14 (statements), 15 (functions and
//! classes) and 16 (scripts and modules), with their Static Semantics: Early Errors and the
//! web-browser additions of Annex B.3 when `annex_b` is on.
//!
//! A recursive-descent parser over the token stream of `lexer`. The grammar's parameters
//! ([Yield], [Await], [In], [Return]) live in `FnCtx` and `in_allowed`; strict mode in `strict`.
//! Cover grammars (13.2.5 CoverInitializedName, 13.2.1 CoverParenthesizedExpressionAndArrow-
//! ParameterList, 13.3 CoverCallExpressionAndAsyncArrowHead) are read as expressions and
//! turned into patterns when an `=` or `=>` says they were patterns (`pattern.rs`).
//!
//! Early errors that need to know names (duplicate declarations, labels, private names,
//! exports) are checked as the parser goes, with the scope records of `scope.rs`.
//! Deep nesting ends in a SyntaxError, never a stack overflow: the parser measures the stack
//! it has used (`ParseOptions::max_stack_bytes`).

mod expr;
mod func;
mod module;
mod pattern;
mod scope;
mod stmt;

use crate::ast::*;
use crate::error::{Span, SyntaxError};
use crate::lexer::Lexer;
use crate::token::{Token, Value, T};
use scope::{ClassScope, Scope};

pub(crate) type PResult<T> = Result<T, SyntaxError>;

/// How to parse.
#[derive(Clone, Debug)]
pub struct ParseOptions {
    /// Start in strict mode code (as the code of a strict direct eval is).
    pub strict: bool,
    /// The additions of Annex B for web browsers (B.1 HTML-like comments and legacy regular
    /// expression grammar, B.3 labelled and if-statement functions, block function
    /// duplicates, `for (var x = 1 in o)`, `var` redeclaring a catch parameter).
    pub annex_b: bool,
    /// The most stack the parser may use, in bytes, before it stops with a SyntaxError
    /// ("nested too deeply"). The default is safe on a 1 MiB thread stack.
    pub max_stack_bytes: usize,
    /// The code of a direct eval (19.2.1.1 PerformEval steps 4-5): what the code around it
    /// allows. `None` for a script, a module, or an indirect eval.
    pub eval: Option<EvalContext>,
    /// The source came from UTF-16 with lone surrogates, put at this base by
    /// `crate::source_from_units`; literals give them back.
    pub lone_surrogates: Option<u32>,
}

/// Where a direct eval's code is read: the early errors depend on the function around it.
#[derive(Clone, Debug, Default)]
pub struct EvalContext {
    /// Inside a function (not an arrow's own): `new.target` may be used.
    pub new_target: bool,
    /// Inside a method (a function with a [[HomeObject]]): `super.x` may be used.
    pub super_property: bool,
    /// Inside a derived class's constructor: `super()` may be used.
    pub super_call: bool,
    /// Inside a class field's initializer: `arguments` is an error.
    pub no_arguments: bool,
    /// The private names the classes around it declare (without the `#`).
    pub private_names: Vec<String>,
}

impl Default for ParseOptions {
    fn default() -> Self {
        ParseOptions { strict: false, annex_b: true, max_stack_bytes: 384 * 1024, eval: None, lone_surrogates: None }
    }
}

/// The grammar parameters and flags of the function (or class field, static block, script,
/// module) whose code is being read. Arrow functions take most of them from outside.
#[derive(Clone, Default)]
pub(crate) struct FnCtx {
    /// [Yield]: `yield` is a YieldExpression (generator bodies and parameters).
    pub yield_kw: bool,
    /// [Await]: `await` is an AwaitExpression (async bodies, module top level, static blocks).
    pub await_kw: bool,
    /// `await` may not be an identifier here (class static block, 15.7.1).
    pub await_reserved: bool,
    /// [Return]
    pub allow_return: bool,
    pub allow_super_call: bool,
    pub allow_super_prop: bool,
    pub allow_new_target: bool,
    /// Class field initializers and static blocks: `arguments` is an error (15.7.1 ContainsArguments).
    pub no_arguments: bool,
    /// Reading formal parameters: yield / await expressions are errors there.
    pub in_params: bool,
    /// A class static block: `await` expressions are errors too.
    pub in_static_block: bool,
    /// Labels around the current statement: (name, is a loop label).
    pub labels: Vec<(Box<str>, bool)>,
    /// How many labels directly before the statement being read (a label set, 14.13).
    pub pending_labels: usize,
    pub in_iteration: u32,
    pub in_switch: u32,
}

pub struct Parser<'a> {
    pub(crate) src: &'a str,
    pub(crate) lx: Lexer<'a>,
    pub(crate) tok: Token,
    pub(crate) prev_end: u32,
    peeked: Option<(Token, Lexer<'a>)>,
    pub(crate) strict: bool,
    pub(crate) module: bool,
    pub(crate) annex_b: bool,
    pub(crate) ctx: FnCtx,
    /// [In]: the `in` operator may be used (not in the head of a `for`).
    pub(crate) in_allowed: bool,
    pub(crate) scopes: Vec<Scope>,
    pub(crate) classes: Vec<ClassScope>,
    /// A CoverInitializedName or duplicate `__proto__` read in an object literal that has
    /// not (yet) turned into a pattern: an error unless it does (13.2.5.1).
    pub(crate) cover_err: Option<SyntaxError>,
    /// Positions of the newest YieldExpression, AwaitExpression and `await` / `yield`
    /// identifier: arrow parameters must not hold them (15.3.1, 15.9.1).
    pub(crate) last_yield: Option<u32>,
    pub(crate) last_await: Option<u32>,
    pub(crate) last_await_ident: Option<u32>,
    /// Spread elements followed by a comma (`[...a,]`, `f(...a,)`): fine in an expression, an
    /// error in a pattern or async arrow parameters.
    pub(crate) spread_comma: std::collections::HashSet<u32>,
    /// 16.2.1.1: exported names so far, and local names exported without `from`.
    pub(crate) exported: std::collections::HashSet<String>,
    pub(crate) export_locals: Vec<(Box<str>, Span)>,
    /// Parenthesized expressions that were a single identifier or member (valid
    /// assignment targets in parentheses) are kept as `Paren` nodes; nothing to record.
    stack_base: usize,
    eval: Option<EvalContext>,
    max_stack: usize,
}

fn stack_addr() -> usize {
    let x = 0u8;
    std::hint::black_box(&x) as *const u8 as usize
}

impl<'a> Parser<'a> {
    pub fn new(src: &'a str, module: bool, opts: &ParseOptions) -> Parser<'a> {
        let mut lx = Lexer::new(src);
        lx.html_comments = !module && opts.annex_b;
        lx.lone_base = opts.lone_surrogates;
        Parser {
            src,
            lx,
            tok: Token::eof(0),
            prev_end: 0,
            peeked: None,
            strict: module || opts.strict,
            module,
            annex_b: opts.annex_b,
            ctx: FnCtx::default(),
            in_allowed: true,
            scopes: Vec::new(),
            classes: Vec::new(),
            cover_err: None,
            last_yield: None,
            last_await: None,
            last_await_ident: None,
            spread_comma: Default::default(),
            exported: Default::default(),
            export_locals: Vec::new(),
            stack_base: stack_addr(),
            max_stack: opts.max_stack_bytes,
            eval: opts.eval.clone(),
        }
    }

    // ---------------------------------------------------------------------------------------
    // Tokens
    // ---------------------------------------------------------------------------------------

    pub(crate) fn bump(&mut self) -> PResult<Token> {
        let next = match self.peeked.take() {
            Some((t, lx)) => {
                self.lx = lx;
                t
            }
            None => self.lx.next_token()?,
        };
        self.prev_end = self.tok.span.end;
        Ok(std::mem::replace(&mut self.tok, next))
    }

    /// The token after the current one (read in the InputElementDiv goal).
    pub(crate) fn peek(&mut self) -> PResult<&Token> {
        if self.peeked.is_none() {
            let mut lx = self.lx.clone();
            let t = lx.next_token()?;
            self.peeked = Some((t, lx));
        }
        Ok(&self.peeked.as_ref().unwrap().0)
    }

    /// The token after the current one, without failing (a lexical error there reads as EOF).
    pub(crate) fn peek_kind(&mut self) -> T {
        match self.peek() {
            Ok(t) => t.kind,
            Err(_) => T::Eof,
        }
    }

    pub(crate) fn rescan_regexp(&mut self) -> PResult<()> {
        self.peeked = None;
        let t = self.lx.rescan_regexp(&self.tok)?;
        self.tok = t;
        Ok(())
    }

    pub(crate) fn rescan_template(&mut self) -> PResult<()> {
        self.peeked = None;
        let t = self.lx.rescan_template(&self.tok)?;
        self.tok = t;
        Ok(())
    }

    pub(crate) fn at(&self, k: T) -> bool {
        self.tok.kind == k
    }

    pub(crate) fn eat(&mut self, k: T) -> PResult<bool> {
        if self.tok.kind == k {
            self.bump()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn expect(&mut self, k: T) -> PResult<Token> {
        if self.tok.kind == k {
            self.bump()
        } else {
            Err(self.unexpected_msg(&format!("expected '{}'", k.text())))
        }
    }

    /// The current token is the (unescaped) word `w`: a keyword or contextual keyword.
    pub(crate) fn is_word(&self, w: &str) -> bool {
        self.tok.kind == T::Ident && !self.tok.escaped && self.tok_text() == w
    }

    pub(crate) fn eat_word(&mut self, w: &str) -> PResult<bool> {
        if self.is_word(w) {
            self.bump()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn expect_word(&mut self, w: &str) -> PResult<()> {
        if self.is_word(w) {
            self.bump()?;
            Ok(())
        } else {
            Err(self.unexpected_msg(&format!("expected '{}'", w)))
        }
    }

    pub(crate) fn tok_text(&self) -> &'a str {
        &self.src[self.tok.span.start as usize..self.tok.span.end as usize]
    }

    /// The StringValue of the current identifier token.
    pub(crate) fn tok_name(&self) -> &str {
        self.tok.name(self.src)
    }

    /// The token after the next one is `=>` on the same line (`async x =>`).
    pub(crate) fn third_is_arrow(&mut self) -> bool {
        if self.peek().is_err() {
            return false;
        }
        let mut lx = self.peeked.as_ref().unwrap().1.clone();
        matches!(lx.next_token(), Ok(t) if t.kind == T::Arrow && !t.nl_before)
    }

    pub(crate) fn peek_is_word(&mut self, w: &str) -> bool {
        let src = self.src;
        match self.peek() {
            Ok(t) => t.kind == T::Ident && !t.escaped && &src[t.span.start as usize..t.span.end as usize] == w,
            Err(_) => false,
        }
    }

    pub(crate) fn unexpected(&self) -> SyntaxError {
        self.unexpected_msg("unexpected token")
    }

    pub(crate) fn unexpected_msg(&self, msg: &str) -> SyntaxError {
        let what = match self.tok.kind {
            T::Eof => "end of input".to_string(),
            T::Ident | T::Num | T::BigInt | T::Str | T::PrivateName => format!("'{}'", self.tok_text()),
            T::Template => "template".to_string(),
            T::RegExp => "regular expression".to_string(),
            k => format!("'{}'", k.text()),
        };
        SyntaxError::new(format!("{} (found {})", msg, what), self.tok.span)
    }

    pub(crate) fn error<X>(&self, msg: &str, span: Span) -> PResult<X> {
        Err(SyntaxError::new(msg, span))
    }

    pub(crate) fn span_from(&self, start: u32) -> Span {
        Span::new(start, self.prev_end.max(start))
    }

    /// 12.10 Automatic Semicolon Insertion: a `;`, or one inserted before `}`, at the end of
    /// input, or after a line terminator.
    pub(crate) fn semicolon(&mut self) -> PResult<()> {
        if self.eat(T::Semi)? {
            return Ok(());
        }
        if self.at(T::RBrace) || self.at(T::Eof) || self.tok.nl_before {
            return Ok(());
        }
        Err(self.unexpected_msg("expected ';'"))
    }

    // ---------------------------------------------------------------------------------------
    // Depth
    // ---------------------------------------------------------------------------------------

    /// Stops with a SyntaxError before the stack runs out.
    pub(crate) fn guard(&self) -> PResult<()> {
        let here = stack_addr();
        let used = self.stack_base.abs_diff(here);
        if used > self.max_stack {
            return Err(SyntaxError::new("the code is nested too deeply", self.tok.span));
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------
    // Identifiers: 13.1.1 Static Semantics: Early Errors
    // ---------------------------------------------------------------------------------------

    /// Words that are never an Identifier (12.7.2 ReservedWord, without `await` and `yield`
    /// which depend on the context).
    pub(crate) fn is_reserved_word(name: &str) -> bool {
        matches!(
            name,
            "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "continue"
                | "debugger"
                | "default"
                | "delete"
                | "do"
                | "else"
                | "enum"
                | "export"
                | "extends"
                | "false"
                | "finally"
                | "for"
                | "function"
                | "if"
                | "import"
                | "in"
                | "instanceof"
                | "new"
                | "null"
                | "return"
                | "super"
                | "switch"
                | "this"
                | "throw"
                | "true"
                | "try"
                | "typeof"
                | "var"
                | "void"
                | "while"
                | "with"
        )
    }

    /// Reserved only in strict mode code (12.7.2, 13.1.1).
    pub(crate) fn is_strict_reserved(name: &str) -> bool {
        matches!(
            name,
            "implements" | "interface" | "let" | "package" | "private" | "protected" | "public" | "static" | "yield"
        )
    }

    /// Checks an IdentifierReference, BindingIdentifier or LabelIdentifier named `name`
    /// (13.1.1). `binding`: a BindingIdentifier (where `eval` and `arguments` are errors in
    /// strict mode code).
    pub(crate) fn check_identifier(&mut self, name: &str, span: Span, binding: bool) -> PResult<()> {
        if Self::is_reserved_word(name) {
            return self.error(&format!("'{}' is a reserved word", name), span);
        }
        if self.strict && Self::is_strict_reserved(name) {
            return self.error(&format!("'{}' is reserved in strict mode code", name), span);
        }
        match name {
            "yield" => {
                if self.ctx.yield_kw {
                    return self.error("'yield' cannot be an identifier in a generator", span);
                }
            }
            "await" => {
                if self.ctx.await_kw || self.module || self.ctx.await_reserved {
                    return self.error("'await' cannot be an identifier here", span);
                }
                self.last_await_ident = Some(span.start);
            }
            "eval" | "arguments" if binding && self.strict => {
                return self.error(&format!("'{}' cannot be bound in strict mode code", name), span);
            }
            "arguments" if !binding && self.ctx.no_arguments => {
                return self.error("'arguments' is not allowed in class field initializers or static blocks", span);
            }
            _ => {}
        }
        Ok(())
    }

    /// Reads an IdentifierReference (13.1).
    pub(crate) fn parse_identifier_reference(&mut self) -> PResult<Ident> {
        if self.tok.kind != T::Ident {
            return Err(self.unexpected_msg("expected an identifier"));
        }
        let name: Box<str> = self.tok_name().into();
        let span = self.tok.span;
        self.check_identifier(&name, span, false)?;
        self.bump()?;
        Ok(Ident { name, span })
    }

    /// Reads a BindingIdentifier (13.1).
    pub(crate) fn parse_binding_identifier(&mut self) -> PResult<Ident> {
        if self.tok.kind != T::Ident {
            return Err(self.unexpected_msg("expected an identifier"));
        }
        let name: Box<str> = self.tok_name().into();
        let span = self.tok.span;
        self.check_identifier(&name, span, true)?;
        self.bump()?;
        Ok(Ident { name, span })
    }

    /// Reads any IdentifierName (property names after `.`, keys): reserved words allowed.
    pub(crate) fn parse_identifier_name(&mut self) -> PResult<Ident> {
        if self.tok.kind != T::Ident {
            return Err(self.unexpected_msg("expected a name"));
        }
        let name: Box<str> = self.tok_name().into();
        let span = self.tok.span;
        self.bump()?;
        Ok(Ident { name, span })
    }

    // ---------------------------------------------------------------------------------------
    // Programs: 16.1 Scripts, 16.2 Modules
    // ---------------------------------------------------------------------------------------

    pub fn parse_program(mut self) -> PResult<Program> {
        self.tok = self.lx.next_token()?;
        let kind = if self.module { ProgramKind::Module } else { ProgramKind::Script };
        self.ctx = FnCtx { await_kw: self.module, ..FnCtx::default() };
        let eval = self.eval.take();
        if let Some(e) = &eval {
            self.ctx.allow_new_target = e.new_target;
            self.ctx.allow_super_prop = e.super_property;
            self.ctx.allow_super_call = e.super_call;
            self.ctx.no_arguments = e.no_arguments;
            // The enclosing classes' names, as one class around the eval code.
            let mut cls = scope::ClassScope::default();
            for n in &e.private_names {
                cls.declared.insert(n.as_str().into(), (scope::PrivKind::Field, false));
            }
            self.classes.push(cls);
        }
        self.scopes.push(Scope::new(if self.module { scope::ScopeKind::Module } else { scope::ScopeKind::Script }));
        let body = if self.module {
            self.parse_module_items()?
        } else {
            let (body, _) = self.parse_body_with_directives(T::Eof, |_, _| Ok(()))?;
            body
        };
        if !self.at(T::Eof) {
            return Err(self.unexpected());
        }
        if self.module {
            self.check_module_exports()?;
        }
        // 15.7.1 AllPrivateIdentifiersValid: no class is left to declare a private name used.
        // (Each class checks its own on closing; a direct eval's code, against the names around it.)
        if eval.is_some() {
            self.close_class()?;
        }
        Ok(Program { kind, body, strict: self.strict, span: Span::new(0, self.src.len() as u32) })
    }

    /// Reads a StatementList that may start with a Directive Prologue (11.2.1) up to `end`.
    /// `on_strict` runs when a Use Strict Directive turns strict mode on here (the caller's
    /// retroactive checks). Returns the statements and whether a Use Strict Directive was found.
    pub(crate) fn parse_body_with_directives(
        &mut self,
        end: T,
        mut on_strict: impl FnMut(&mut Self, Span) -> PResult<()>,
    ) -> PResult<(Vec<Stmt>, bool)> {
        let mut body = Vec::new();
        let mut has_use_strict = false;
        let mut octal_before: Option<Span> = None;
        // 11.2.1 Directive Prologues
        while self.at(T::Str) {
            let tok_span = self.tok.span;
            let legacy = self.tok.legacy_octal;
            let stmt = self.parse_statement_list_item()?;
            let is_directive = matches!(&stmt.kind, StmtKind::Expr { expr, .. }
                if matches!(expr.kind, ExprKind::Str(_)) && expr.span == tok_span);
            if !is_directive {
                body.push(stmt);
                break;
            }
            let raw: Box<str> = self.src[tok_span.start as usize + 1..tok_span.end as usize - 1].into();
            let mut stmt = stmt;
            if let StmtKind::Expr { directive, .. } = &mut stmt.kind {
                *directive = Some(raw.clone());
            }
            body.push(stmt);
            if legacy && octal_before.is_none() {
                octal_before = Some(tok_span);
            }
            if &*raw == "use strict" {
                has_use_strict = true;
                if !self.strict {
                    self.strict = true;
                    on_strict(self, tok_span)?;
                }
                if let Some(sp) = octal_before {
                    return self.error("octal escapes are not allowed in strict mode code", sp);
                }
            }
        }
        while !self.at(end) {
            if self.at(T::Eof) {
                return Err(self.unexpected());
            }
            let s = self.parse_statement_list_item()?;
            body.push(s);
        }
        Ok((body, has_use_strict))
    }
}

/// Is `e` (looking through parentheses) an identifier with this name?
pub(crate) fn strip_parens(e: &Expr) -> &Expr {
    let mut e = e;
    while let ExprKind::Paren(inner) = &e.kind {
        e = inner;
    }
    e
}

pub(crate) fn value_str(t: &Token) -> Box<[u16]> {
    match &t.value {
        Value::Str(s) => s.clone(),
        _ => Box::new([]),
    }
}
