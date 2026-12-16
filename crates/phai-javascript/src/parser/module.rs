//! 16.2 Modules: ImportDeclaration, ExportDeclaration, and their early errors (16.2.1.1:
//! no duplicate ExportedNames, every local export declared, imports are lexical bindings).

use super::scope::DeclKind;
use super::stmt::StmtPos;
use super::{value_str, PResult, Parser};
use crate::ast::*;
use crate::error::{Span, SyntaxError};
use crate::token::T;

impl<'a> Parser<'a> {
    /// 16.2 ModuleItemList
    pub(crate) fn parse_module_items(&mut self) -> PResult<Vec<Stmt>> {
        let mut body = Vec::new();
        while !self.at(T::Eof) {
            let start = self.tok.span.start;
            if self.is_word("import") && !matches!(self.peek_kind(), T::LParen | T::Dot) {
                let d = self.parse_import_declaration()?;
                body.push(Stmt { kind: StmtKind::Import(Box::new(d)), span: self.span_from(start) });
            } else if self.is_word("export") {
                let d = self.parse_export_declaration()?;
                body.push(Stmt { kind: StmtKind::Export(Box::new(d)), span: self.span_from(start) });
            } else {
                body.push(self.parse_statement_list_item()?);
            }
        }
        Ok(body)
    }

    /// FromClause :: `from` ModuleSpecifier
    fn parse_module_specifier(&mut self) -> PResult<(JsStr, Span)> {
        if !self.at(T::Str) {
            return Err(self.unexpected_msg("expected a module specifier string"));
        }
        let t = self.bump()?;
        Ok((value_str(&t), t.span))
    }

    /// WithClause :: `with` `{` WithEntries `,`_opt `}` (16.2.2.1: no duplicate keys).
    fn parse_with_clause(&mut self) -> PResult<Vec<ImportAttribute>> {
        let mut out = Vec::new();
        if !(self.is_word("with") && !self.tok.nl_before) && !self.is_word("with") {
            return Ok(out);
        }
        self.bump()?;
        self.expect(T::LBrace)?;
        let mut seen = std::collections::HashSet::new();
        while !self.at(T::RBrace) {
            let key_span = self.tok.span;
            // AttributeKey :: IdentifierName | StringLiteral
            let key = match self.tok.kind {
                T::Ident => ModuleExportName::Ident(self.parse_identifier_name()?),
                T::Str => {
                    let t = self.bump()?;
                    ModuleExportName::Str(value_str(&t), t.span)
                }
                _ => return Err(self.unexpected_msg("expected an attribute key")),
            };
            let key_text: Vec<u16> = match &key {
                ModuleExportName::Ident(i) => i.name.encode_utf16().collect(),
                ModuleExportName::Str(s, _) => s.to_vec(),
            };
            if !seen.insert(key_text) {
                return self.error("duplicate import attribute", key_span);
            }
            self.expect(T::Colon)?;
            if !self.at(T::Str) {
                return Err(self.unexpected_msg("an import attribute value must be a string"));
            }
            let t = self.bump()?;
            out.push(ImportAttribute { key, value: (value_str(&t), t.span) });
            if !self.at(T::RBrace) {
                self.expect(T::Comma)?;
            }
        }
        self.expect(T::RBrace)?;
        Ok(out)
    }

    /// ModuleExportName :: IdentifierName | StringLiteral (16.2.2.1: the string is well-formed).
    fn parse_module_export_name(&mut self) -> PResult<ModuleExportName> {
        match self.tok.kind {
            T::Ident => Ok(ModuleExportName::Ident(self.parse_identifier_name()?)),
            T::Str => {
                let t = self.bump()?;
                let s = value_str(&t);
                if String::from_utf16(&s).is_err() {
                    return self.error("a module export name must be well-formed Unicode", t.span);
                }
                Ok(ModuleExportName::Str(s, t.span))
            }
            _ => Err(self.unexpected_msg("expected a name")),
        }
    }

    fn import_binding(&mut self) -> PResult<Ident> {
        let id = self.parse_binding_identifier()?;
        let (n, sp) = (id.name.clone(), id.span);
        self.declare_lexical(&n, sp, DeclKind::Import)?;
        Ok(id)
    }

    /// 16.2.2 ImportDeclaration
    fn parse_import_declaration(&mut self) -> PResult<ImportDecl> {
        self.bump()?; // import
        let mut d = ImportDecl {
            phase: ImportPhase::Evaluation,
            default: None,
            namespace: None,
            named: Vec::new(),
            source: (Box::new([]), Span::default()),
            attributes: Vec::new(),
        };
        // import ModuleSpecifier WithClause_opt ;
        if self.at(T::Str) {
            d.source = self.parse_module_specifier()?;
            d.attributes = self.parse_with_clause()?;
            self.semicolon()?;
            return Ok(d);
        }
        // Phases: `import source x from`, `import defer * as ns from`.
        if self.is_word("source") {
            let pk = self.peek()?.clone();
            if pk.kind == T::Ident && !(pk.name(self.src) == "from" && !pk.escaped) {
                self.bump()?;
                d.phase = ImportPhase::Source;
                d.default = Some(self.import_binding()?);
                self.expect_word("from")?;
                d.source = self.parse_module_specifier()?;
                d.attributes = self.parse_with_clause()?;
                self.semicolon()?;
                return Ok(d);
            }
        }
        if self.is_word("defer") && self.peek_kind() == T::Star {
            self.bump()?;
            d.phase = ImportPhase::Defer;
        }
        // ImportClause
        if d.phase == ImportPhase::Evaluation && self.tok.kind == T::Ident {
            d.default = Some(self.import_binding()?);
            if !self.eat(T::Comma)? {
                self.expect_word("from")?;
                d.source = self.parse_module_specifier()?;
                d.attributes = self.parse_with_clause()?;
                self.semicolon()?;
                return Ok(d);
            }
        }
        if self.eat(T::Star)? {
            self.expect_word("as")?;
            d.namespace = Some(self.import_binding()?);
        } else if d.phase == ImportPhase::Evaluation && self.eat(T::LBrace)? {
            while !self.at(T::RBrace) {
                let name_tok = self.tok.clone();
                let imported = self.parse_module_export_name()?;
                let local = if self.eat_word("as")? {
                    self.import_binding()?
                } else {
                    // ImportSpecifier :: ImportedBinding: the name must be a binding identifier.
                    match &imported {
                        ModuleExportName::Ident(i) => {
                            let i = i.clone();
                            self.check_identifier(&i.name, i.span, true)?;
                            self.declare_lexical(&i.name, i.span, DeclKind::Import)?;
                            i
                        }
                        ModuleExportName::Str(..) => {
                            return self.error("a string import name needs 'as'", name_tok.span);
                        }
                    }
                };
                d.named.push(ImportSpecifier { imported, local });
                if !self.at(T::RBrace) {
                    self.expect(T::Comma)?;
                }
            }
            self.bump()?;
        } else {
            return Err(self.unexpected_msg("expected an import clause"));
        }
        self.expect_word("from")?;
        d.source = self.parse_module_specifier()?;
        d.attributes = self.parse_with_clause()?;
        self.semicolon()?;
        Ok(d)
    }

    fn add_export_name(&mut self, name: &ModuleExportName) -> PResult<()> {
        let (text, span) = match name {
            ModuleExportName::Ident(i) => (i.name.to_string(), i.span),
            ModuleExportName::Str(s, sp) => (String::from_utf16_lossy(s), *sp),
        };
        self.add_export_text(text, span)
    }

    fn add_export_text(&mut self, text: String, span: Span) -> PResult<()> {
        if !self.exported.insert(text.clone()) {
            return Err(SyntaxError::new(format!("duplicate export '{}'", text), span));
        }
        Ok(())
    }

    /// 16.2.3 ExportDeclaration
    fn parse_export_declaration(&mut self) -> PResult<ExportDecl> {
        let start = self.tok.span.start;
        self.bump()?; // export
                      // export * from / export * as ns from
        if self.eat(T::Star)? {
            let mut exported = None;
            if self.eat_word("as")? {
                let n = self.parse_module_export_name()?;
                self.add_export_name(&n)?;
                exported = Some(n);
            }
            self.expect_word("from")?;
            let source = self.parse_module_specifier()?;
            let attributes = self.parse_with_clause()?;
            self.semicolon()?;
            return Ok(ExportDecl::All { exported, source, attributes });
        }
        // export NamedExports FromClause_opt
        if self.eat(T::LBrace)? {
            let mut specs = Vec::new();
            let mut locals: Vec<(Box<str>, Span, bool)> = Vec::new();
            while !self.at(T::RBrace) {
                let local_tok = self.tok.clone();
                let local = self.parse_module_export_name()?;
                let exported = if self.eat_word("as")? { self.parse_module_export_name()? } else { local.clone() };
                match &local {
                    ModuleExportName::Ident(i) => locals.push((i.name.clone(), i.span, local_tok.escaped)),
                    ModuleExportName::Str(_, sp) => locals.push(("".into(), *sp, true)),
                }
                specs.push(ExportSpecifier { local, exported });
                if !self.at(T::RBrace) {
                    self.expect(T::Comma)?;
                }
            }
            self.bump()?;
            let mut source = None;
            let mut attributes = Vec::new();
            if self.eat_word("from")? {
                source = Some(self.parse_module_specifier()?);
                attributes = self.parse_with_clause()?;
            } else {
                // 16.2.3.1: without `from`, each local is an IdentifierReference that is
                // not a reserved word (nor a string).
                for (i, (name, sp, _)) in locals.iter().enumerate() {
                    if matches!(specs[i].local, ModuleExportName::Str(..)) {
                        return self.error("a string cannot name a local binding", *sp);
                    }
                    if Self::is_reserved_word(name) || Self::is_strict_reserved(name) || &**name == "await" {
                        return self.error(&format!("'{}' is a reserved word", name), *sp);
                    }
                    self.export_locals.push((name.clone(), *sp));
                }
            }
            for s in &specs {
                self.add_export_name(&s.exported)?;
            }
            self.semicolon()?;
            return Ok(ExportDecl::Named { specifiers: specs, source, attributes });
        }
        // export default
        if self.is_word("default") {
            let dspan = self.tok.span;
            self.bump()?;
            self.add_export_text("default".into(), dspan)?;
            let s = self.tok.span.start;
            let stmt = if self.is_word("function") || (self.is_word("async") && self.async_function_follows()?) {
                let f = self.parse_function(super::func::FnPlace::DefaultDecl, s)?;
                Stmt { kind: StmtKind::Function(Box::new(f)), span: self.span_from(s) }
            } else if self.is_word("class") {
                let c = self.parse_class(true, true)?;
                Stmt { kind: StmtKind::Class(Box::new(c)), span: self.span_from(s) }
            } else {
                let e = self.parse_assignment_checked_in()?;
                self.semicolon()?;
                Stmt { kind: StmtKind::Expr { expr: Box::new(e), directive: None }, span: self.span_from(s) }
            };
            return Ok(ExportDecl::Default(Box::new(stmt)));
        }
        // export VariableStatement / Declaration
        let s = self.tok.span.start;
        let stmt = if self.is_word("var") {
            self.parse_statement(StmtPos::List)?
        } else if self.is_word("let") || self.is_word("const") {
            if self.is_word("let") && !self.let_starts_declaration(true)? {
                return Err(self.unexpected());
            }
            self.parse_statement_list_item()?
        } else if self.is_word("function")
            || self.is_word("class")
            || (self.is_word("async") && self.async_function_follows()?)
        {
            self.parse_statement_list_item()?
        } else {
            return Err(self.unexpected_msg("expected a declaration after 'export'"));
        };
        // Exported names: the declaration's bound names.
        let mut names: Vec<(String, Span)> = Vec::new();
        match &stmt.kind {
            StmtKind::Var(d) => {
                if matches!(d.kind, VarKind::Using | VarKind::AwaitUsing) {
                    return self.error("'using' declarations cannot be exported", stmt.span);
                }
                let mut ids = Vec::new();
                for dd in &d.decls {
                    dd.target.bound_names(&mut ids);
                }
                names.extend(ids.iter().map(|i| (i.name.to_string(), i.span)));
            }
            StmtKind::Function(f) => {
                if let Some(i) = &f.id {
                    names.push((i.name.to_string(), i.span));
                }
            }
            StmtKind::Class(c) => {
                if let Some(i) = &c.id {
                    names.push((i.name.to_string(), i.span));
                }
            }
            _ => return self.error("expected a declaration after 'export'", Span::new(start, s)),
        }
        for (n, sp) in names {
            self.add_export_text(n, sp)?;
        }
        Ok(ExportDecl::Decl(Box::new(stmt)))
    }

    /// 16.2.1.1: every local name exported without `from` is declared in the module.
    pub(crate) fn check_module_exports(&mut self) -> PResult<()> {
        let top = &self.scopes[0];
        for (n, sp) in &self.export_locals {
            if !top.lexical.contains_key(n) && !top.vars.contains(n) {
                return Err(SyntaxError::new(format!("'{}' is exported but not declared", n), *sp));
            }
        }
        Ok(())
    }
}
