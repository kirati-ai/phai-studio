//! Declarations and the early errors about names:
//! - 14.2.1 Block, 15.2.1 function bodies, 16.1.1 Script, 16.2.1.1 Module: LexicallyDeclaredNames
//!   without duplicates, none also in VarDeclaredNames;
//! - 14.15.1 catch parameters; B.3.4 (VariableStatements in Catch Blocks);
//! - B.3.2.4 (duplicate function declarations in blocks of sloppy code);
//! - 15.7.1 private names: declared once (a getter and setter pair excepted), every use
//!   declared in an enclosing class (AllPrivateIdentifiersValid).

use super::{PResult, Parser};
use crate::error::{Span, SyntaxError};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScopeKind {
    Script,
    Module,
    /// A function's (or arrow's, or static block's) top: its body's var scope.
    Function,
    Block,
    /// The Block of a Catch: the parameter names are kept here.
    Catch,
    /// The head of a `for` with a lexical declaration.
    For,
    /// The CaseBlock of a switch.
    Switch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeclKind {
    LetConst,
    Class,
    /// A plain FunctionDeclaration in a block (B.3.2.4 lets these repeat in sloppy code).
    PlainFunction,
    OtherFunction,
    Import,
}

pub(crate) struct Scope {
    pub kind: ScopeKind,
    pub lexical: HashMap<Box<str>, DeclKind>,
    /// var names declared here or in a block inside, up to the function.
    pub vars: HashSet<Box<str>>,
    /// Function parameters (Function scope) or the catch parameter (Catch scope).
    pub params: HashSet<Box<str>>,
    /// The catch parameter is a plain identifier (B.3.4 lets `var` redeclare it).
    pub simple_catch: bool,
    /// var names that came from a for-of head (B.3.4 does not cover those).
    pub for_of_vars: HashSet<Box<str>>,
}

impl Scope {
    pub fn new(kind: ScopeKind) -> Scope {
        Scope {
            kind,
            lexical: HashMap::new(),
            vars: HashSet::new(),
            params: HashSet::new(),
            simple_catch: false,
            for_of_vars: HashSet::new(),
        }
    }

    fn is_var_scope(&self) -> bool {
        matches!(self.kind, ScopeKind::Script | ScopeKind::Module | ScopeKind::Function)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrivKind {
    Field,
    Method,
    Getter,
    Setter,
    /// A getter and a setter with the same name and placement.
    Accessor,
}

#[derive(Default)]
pub(crate) struct ClassScope {
    /// name -> (kind, is static)
    pub declared: HashMap<Box<str>, (PrivKind, bool)>,
    /// Private names used and not (yet) seen declared: checked when the class closes.
    pub used: Vec<(Box<str>, Span)>,
}

impl<'a> Parser<'a> {
    pub(crate) fn push_scope(&mut self, kind: ScopeKind) {
        self.scopes.push(Scope::new(kind));
    }

    pub(crate) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    /// A `var` (VarDeclaredNames): it must not be lexically declared in any scope up to and
    /// including its var scope.
    pub(crate) fn declare_var(&mut self, name: &str, span: Span, from_for_of: bool) -> PResult<()> {
        let annex_b = self.annex_b;
        for i in (0..self.scopes.len()).rev() {
            let s = &mut self.scopes[i];
            if let Some(k) = s.lexical.get(name) {
                // At the top of a function or script, function declarations are var-scoped.
                let top_fn = s.is_var_scope()
                    && s.kind != ScopeKind::Module
                    && matches!(k, DeclKind::PlainFunction | DeclKind::OtherFunction);
                if !top_fn {
                    return Err(SyntaxError::new(format!("'{}' has already been declared", name), span));
                }
            }
            if s.kind == ScopeKind::Catch && s.params.contains(name) {
                // B.3.4: `var e` may redeclare a catch parameter `e`, unless the parameter is
                // a pattern (or Annex B is off).
                if !(annex_b && s.simple_catch) {
                    return Err(SyntaxError::new(format!("'{}' has already been declared", name), span));
                }
            }
            s.vars.insert(name.into());
            if from_for_of {
                s.for_of_vars.insert(name.into());
            }
            if s.is_var_scope() {
                break;
            }
        }
        Ok(())
    }

    /// A lexical declaration (let, const, class, using, import, or a function in a block or
    /// at the top of a module).
    pub(crate) fn declare_lexical(&mut self, name: &str, span: Span, kind: DeclKind) -> PResult<()> {
        let strict = self.strict;
        let annex_b = self.annex_b;
        let s = self.scopes.last_mut().unwrap();
        let dup = || Err(SyntaxError::new(format!("'{}' has already been declared", name), span));
        if let Some(&old) = s.lexical.get(name) {
            let both_plain = old == DeclKind::PlainFunction && kind == DeclKind::PlainFunction;
            // B.3.2.4: duplicate plain function declarations in a block of sloppy code.
            let block_like = matches!(s.kind, ScopeKind::Block | ScopeKind::Catch | ScopeKind::Switch);
            // At a function's or script's top, functions are var-scoped and may repeat.
            let top_fns = s.is_var_scope()
                && s.kind != ScopeKind::Module
                && matches!(old, DeclKind::PlainFunction | DeclKind::OtherFunction)
                && matches!(kind, DeclKind::PlainFunction | DeclKind::OtherFunction);
            if !(top_fns || (both_plain && block_like && !strict && annex_b)) {
                return dup();
            }
        }
        let is_fn = matches!(kind, DeclKind::PlainFunction | DeclKind::OtherFunction);
        if s.vars.contains(name) {
            // At the top of a function or script, a function may share its name with a var.
            let top_fn = is_fn && s.is_var_scope() && s.kind != ScopeKind::Module;
            if !top_fn {
                return dup();
            }
        }
        if s.params.contains(name) {
            // Parameters against the body's lexical names (15.2.1); the catch parameter
            // against its Block's (14.15.1). Function declarations at a function's top are
            // var-scoped and may share a parameter's name.
            let top_fn = is_fn && s.kind == ScopeKind::Function;
            if !top_fn {
                return dup();
            }
        }
        // A lexical declaration at a function's or script's top level also clashes with the
        // var-scoped functions there.
        s.lexical.insert(name.into(), kind);
        Ok(())
    }

    /// A function declaration: var-scoped at the top of a function or script, lexical in a
    /// block and at the top of a module (14.2, 15.2.1, 16.1.1, 16.2.1.1).
    pub(crate) fn declare_function(&mut self, name: &str, span: Span, plain: bool) -> PResult<()> {
        let kind = if plain { DeclKind::PlainFunction } else { DeclKind::OtherFunction };
        self.declare_lexical(name, span, kind)
    }

    // ---------------------------------------------------------------------------------------
    // Private names (15.7.1)
    // ---------------------------------------------------------------------------------------

    pub(crate) fn declare_private(&mut self, name: &str, span: Span, kind: PrivKind, is_static: bool) -> PResult<()> {
        let cls = self.classes.last_mut().unwrap();
        if name == "constructor" {
            return Err(SyntaxError::new("'#constructor' is not a valid private name", span));
        }
        match cls.declared.get(name).copied() {
            None => {
                cls.declared.insert(name.into(), (kind, is_static));
            }
            Some((old, old_static)) => {
                let pair = (old == PrivKind::Getter && kind == PrivKind::Setter)
                    || (old == PrivKind::Setter && kind == PrivKind::Getter);
                if pair && old_static == is_static {
                    cls.declared.insert(name.into(), (PrivKind::Accessor, is_static));
                } else {
                    return Err(SyntaxError::new(format!("'#{}' has already been declared", name), span));
                }
            }
        }
        Ok(())
    }

    /// A use of `#name` (member access, `#name in`): it must be declared by this class or an
    /// enclosing one, possibly later in the class body.
    pub(crate) fn use_private(&mut self, name: &str, span: Span) -> PResult<()> {
        match self.classes.last_mut() {
            Some(c) => {
                c.used.push((name.into(), span));
                Ok(())
            }
            None => Err(SyntaxError::new(format!("'#{}' is not declared in an enclosing class", name), span)),
        }
    }

    /// The class body is done: its uses not declared here go to the enclosing class.
    pub(crate) fn close_class(&mut self) -> PResult<()> {
        let cls = self.classes.pop().unwrap();
        for (name, span) in cls.used {
            if cls.declared.contains_key(&name) {
                continue;
            }
            match self.classes.last_mut() {
                Some(outer) => outer.used.push((name, span)),
                None => {
                    return Err(SyntaxError::new(format!("'#{}' is not declared in an enclosing class", name), span))
                }
            }
        }
        Ok(())
    }
}
