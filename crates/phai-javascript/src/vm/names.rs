//! Static semantics the compiler needs about declarations (8.2): VarDeclaredNames,
//! VarScopedDeclarations, LexicallyScopedDeclarations, and whether code mentions `arguments` or a
//! direct `eval`. Walks are over statements only (a function's body is its own scope), with an
//! explicit stack where nesting is unbounded.

use crate::ast::*;

/// A lexically scoped declaration of a block, switch, function body or script (8.2.4).
pub enum LexDecl<'a> {
    /// `let`, `const`, `using`, `await using` (const-like when not `let`).
    Var { names: Vec<&'a Ident>, is_const: bool },
    Class(&'a Ident),
    /// A function declared in a block (or at the top of a module or a function body as lexical:
    /// only blocks here, see `top_level`).
    Function(&'a Function),
}

/// LexicallyScopedDeclarations of a statement list (8.2.4), for a block or a switch's cases.
/// Function declarations directly in the list are lexical here (blocks); for a function body or
/// a script they are var-scoped: pass `top_level = true` to leave them out.
pub fn lexical_decls<'a>(list: &'a [Stmt], top_level: bool, out: &mut Vec<LexDecl<'a>>) {
    for s in list {
        let mut s = s;
        // A labelled function declaration (B.3.1) counts as the function.
        while let StmtKind::Labeled { body, .. } = &s.kind {
            s = body;
        }
        match &s.kind {
            StmtKind::Var(d) if d.kind != VarKind::Var => {
                let mut names = Vec::new();
                for dec in &d.decls {
                    dec.target.bound_names(&mut names);
                }
                out.push(LexDecl::Var { names, is_const: d.kind != VarKind::Let });
            }
            StmtKind::Class(c) => {
                if let Some(id) = &c.id {
                    out.push(LexDecl::Class(id));
                }
            }
            StmtKind::Function(f) if !top_level => out.push(LexDecl::Function(f)),
            StmtKind::Export(e) => match &**e {
                ExportDecl::Decl(d) | ExportDecl::Default(d) => lexical_decls(std::slice::from_ref(d), top_level, out),
                _ => {}
            },
            _ => {}
        }
    }
}

/// VarScopedDeclarations' names (8.2.6 VarDeclaredNames) of a function body or script, in order,
/// and the top-level function declarations (they are var-scoped there).
pub fn var_names<'a>(list: &'a [Stmt], names: &mut Vec<&'a Ident>, functions: &mut Vec<&'a Function>) {
    // Top level: function declarations are var-scoped.
    for s in list {
        let mut s = s;
        while let StmtKind::Labeled { body, .. } = &s.kind {
            s = body;
        }
        if let StmtKind::Function(f) = &s.kind {
            functions.push(f);
        }
        if let StmtKind::Export(e) = &s.kind {
            if let ExportDecl::Decl(d) | ExportDecl::Default(d) = &**e {
                if let StmtKind::Function(f) = &d.kind {
                    functions.push(f);
                }
            }
        }
    }
    let mut work: Vec<&'a Stmt> = list.iter().rev().collect();
    while let Some(s) = work.pop() {
        match &s.kind {
            StmtKind::Var(d) if d.kind == VarKind::Var => {
                for dec in &d.decls {
                    dec.target.bound_names(names);
                }
            }
            StmtKind::Block(b) => work.extend(b.iter().rev()),
            StmtKind::If { cons, alt, .. } => {
                if let Some(a) = alt {
                    work.push(a);
                }
                work.push(cons);
            }
            StmtKind::For { init, body, .. } => {
                work.push(body);
                if let Some(ForInit::Var(d)) = init {
                    if d.kind == VarKind::Var {
                        for dec in &d.decls {
                            dec.target.bound_names(names);
                        }
                    }
                }
            }
            StmtKind::ForIn { left, body, .. } | StmtKind::ForOf { left, body, .. } => {
                if let ForHead::Var(d) = left {
                    if d.kind == VarKind::Var {
                        for dec in &d.decls {
                            dec.target.bound_names(names);
                        }
                    }
                }
                work.push(body);
            }
            StmtKind::While { body, .. } | StmtKind::DoWhile { body, .. } | StmtKind::With { body, .. } => work.push(body),
            StmtKind::Labeled { body, .. } => work.push(body),
            StmtKind::Switch { cases, .. } => {
                for c in cases.iter().rev() {
                    work.extend(c.body.iter().rev());
                }
            }
            StmtKind::Try { block, handler, finalizer } => {
                if let Some(f) = finalizer {
                    work.extend(f.iter().rev());
                }
                if let Some(h) = handler {
                    work.extend(h.body.iter().rev());
                }
                work.extend(block.iter().rev());
            }
            StmtKind::Export(e) => {
                if let ExportDecl::Decl(d) = &**e {
                    work.push(d);
                }
            }
            _ => {}
        }
    }
}
