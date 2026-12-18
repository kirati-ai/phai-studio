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

/// B.3.2 (and B.3.3, a FunctionDeclaration as an if-clause): the plain FunctionDeclarations
/// directly in a block, a switch's cases or an if-clause of `body` (not inside nested
/// functions) that also get a var binding in sloppy code, because replacing each with
/// `var F` would make no early error: no lexical `F` in a scope around it up to `top` (the
/// body's own lexical names), none other in its own block, and `F` is not a parameter. A simple
/// catch parameter does not stop it (B.3.4); a destructured one does.
pub fn annex_b_functions<'a>(body: &'a [Stmt], top: &[&str], params: &[&str]) -> Vec<&'a Function> {
    let mut scopes: Vec<Vec<String>> = vec![top.iter().map(|s| s.to_string()).collect()];
    let mut out = Vec::new();
    for s in body {
        annex_b_stmt(s, &mut scopes, params, &mut out);
    }
    out
}

fn lexical_names(list: &[&Stmt]) -> Vec<String> {
    let mut lex = Vec::new();
    for s in list {
        lexical_decls(std::slice::from_ref(*s), false, &mut lex);
    }
    let mut names = Vec::new();
    for l in lex {
        match l {
            LexDecl::Var { names: n, .. } => names.extend(n.iter().map(|i| i.name.to_string())),
            LexDecl::Class(id) => names.push(id.name.to_string()),
            LexDecl::Function(f) => {
                if let Some(id) = &f.id {
                    names.push(id.name.to_string());
                }
            }
        }
    }
    names
}

/// A block's statements (or a switch's cases, as one block).
fn annex_b_block<'a>(list: Vec<&'a Stmt>, scopes: &mut Vec<Vec<String>>, params: &[&str], out: &mut Vec<&'a Function>) {
    let names = lexical_names(&list);
    for s in &list {
        if let StmtKind::Function(f) = &s.kind {
            let Some(id) = &f.id else { continue };
            let n: &str = &id.name;
            if f.is_async || f.is_generator || params.contains(&n) {
                continue;
            }
            let outer = scopes.iter().any(|sc| sc.iter().any(|x| x == n));
            let own = names.iter().filter(|x| x.as_str() == n).count() > 1;
            if !outer && !own {
                out.push(f);
            }
        }
    }
    scopes.push(names);
    for s in list {
        annex_b_stmt(s, scopes, params, out);
    }
    scopes.pop();
}

fn annex_b_stmt<'a>(s: &'a Stmt, scopes: &mut Vec<Vec<String>>, params: &[&str], out: &mut Vec<&'a Function>) {
    let lex_names = |d: &VarDecl| {
        let mut ids = Vec::new();
        if d.kind != VarKind::Var {
            for dec in &d.decls {
                dec.target.bound_names(&mut ids);
            }
        }
        ids.iter().map(|i| i.name.to_string()).collect::<Vec<String>>()
    };
    match &s.kind {
        StmtKind::Block(b) => annex_b_block(b.iter().collect(), scopes, params, out),
        StmtKind::If { cons, alt, .. } => {
            for c in std::iter::once(cons).chain(alt.iter()) {
                if matches!(c.kind, StmtKind::Function(_)) {
                    annex_b_block(vec![&**c], scopes, params, out);
                } else {
                    annex_b_stmt(c, scopes, params, out);
                }
            }
        }
        StmtKind::For { init, body, .. } => {
            let names = match init {
                Some(ForInit::Var(d)) => lex_names(d),
                _ => Vec::new(),
            };
            scopes.push(names);
            annex_b_stmt(body, scopes, params, out);
            scopes.pop();
        }
        StmtKind::ForIn { left, body, .. } | StmtKind::ForOf { left, body, .. } => {
            let names = match left {
                ForHead::Var(d) => lex_names(d),
                _ => Vec::new(),
            };
            scopes.push(names);
            annex_b_stmt(body, scopes, params, out);
            scopes.pop();
        }
        StmtKind::While { body, .. } | StmtKind::DoWhile { body, .. } | StmtKind::With { body, .. } | StmtKind::Labeled { body, .. } => {
            annex_b_stmt(body, scopes, params, out)
        }
        StmtKind::Switch { cases, .. } => {
            annex_b_block(cases.iter().flat_map(|c| c.body.iter()).collect(), scopes, params, out);
        }
        StmtKind::Try { block, handler, finalizer } => {
            annex_b_block(block.iter().collect(), scopes, params, out);
            if let Some(h) = handler {
                let mut names = Vec::new();
                if let Some(p) = &h.param {
                    if !matches!(p.kind, PatKind::Ident(_)) {
                        let mut ids = Vec::new();
                        p.bound_names(&mut ids);
                        names = ids.iter().map(|i| i.name.to_string()).collect();
                    }
                }
                scopes.push(names);
                annex_b_block(h.body.iter().collect(), scopes, params, out);
                scopes.pop();
            }
            if let Some(f) = finalizer {
                annex_b_block(f.iter().collect(), scopes, params, out);
            }
        }
        _ => {}
    }
}
