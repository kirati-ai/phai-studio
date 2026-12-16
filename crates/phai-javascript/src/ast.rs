//! The abstract syntax tree: what the parser makes of a Script or Module (ECMA-262 chapters
//! 13-16). Every node carries its `Span` (byte offsets into the source text).
//!
//! Strings are UTF-16 (`Vec<u16>`, `JsStr`) because ECMAScript strings are (6.1.4) and a
//! literal may hold lone surrogates; identifiers are Rust strings (an IdentifierName can never
//! hold a lone surrogate, 12.7.1).

use crate::error::Span;

pub type JsStr = Box<[u16]>;

/// Turns a JS string into a Rust string, lone surrogates as U+FFFD (for display).
pub fn js_str_lossy(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub kind: ProgramKind,
    pub body: Vec<Stmt>,
    /// Strict mode code (11.2.2): a module, or a script with a Use Strict Directive (or one
    /// parsed as strict from the start, as an inner eval of strict code is).
    pub strict: bool,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramKind {
    Script,
    Module,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ident {
    pub name: Box<str>,
    pub span: Span,
}

// ------------------------------------------------------------------------------------------
// Statements and declarations (14, 15, 16.2)
// ------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    /// 14.2 Block
    Block(Vec<Stmt>),
    /// 14.4 EmptyStatement
    Empty,
    /// 14.5 ExpressionStatement; a directive of a prologue (11.2.1) too, with `directive`
    /// set to its raw text without the quotes.
    Expr { expr: Box<Expr>, directive: Option<Box<str>> },
    /// 14.6 IfStatement
    If { test: Box<Expr>, cons: Box<Stmt>, alt: Option<Box<Stmt>> },
    /// 14.7.4 ForStatement
    For { init: Option<ForInit>, test: Option<Box<Expr>>, update: Option<Box<Expr>>, body: Box<Stmt> },
    /// 14.7.5 for-in
    ForIn { left: ForHead, right: Box<Expr>, body: Box<Stmt> },
    /// 14.7.5 for-of and for-await-of
    ForOf { left: ForHead, right: Box<Expr>, body: Box<Stmt>, is_await: bool },
    /// 14.7.3 WhileStatement
    While { test: Box<Expr>, body: Box<Stmt> },
    /// 14.7.2 DoWhileStatement
    DoWhile { body: Box<Stmt>, test: Box<Expr> },
    /// 14.8 ContinueStatement
    Continue(Option<Ident>),
    /// 14.9 BreakStatement
    Break(Option<Ident>),
    /// 14.10 ReturnStatement
    Return(Option<Box<Expr>>),
    /// 14.11 WithStatement
    With { object: Box<Expr>, body: Box<Stmt> },
    /// 14.12 SwitchStatement
    Switch { discriminant: Box<Expr>, cases: Vec<SwitchCase> },
    /// 14.13 LabelledStatement
    Labeled { label: Ident, body: Box<Stmt> },
    /// 14.14 ThrowStatement
    Throw(Box<Expr>),
    /// 14.15 TryStatement
    Try { block: Vec<Stmt>, handler: Option<CatchClause>, finalizer: Option<Vec<Stmt>> },
    /// 14.16 DebuggerStatement
    Debugger,
    /// 14.3.1 LexicalDeclaration, 14.3.2 VariableStatement, and `using` / `await using`.
    Var(VarDecl),
    /// 15.2 FunctionDeclaration (and generator, async, async generator declarations).
    Function(Box<Function>),
    /// 15.7 ClassDeclaration
    Class(Box<Class>),
    /// 16.2.2 ImportDeclaration
    Import(Box<ImportDecl>),
    /// 16.2.3 ExportDeclaration
    Export(Box<ExportDecl>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarKind {
    Var,
    Let,
    Const,
    Using,
    AwaitUsing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VarDecl {
    pub kind: VarKind,
    pub decls: Vec<Declarator>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Declarator {
    pub target: Pattern,
    pub init: Option<Box<Expr>>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ForInit {
    Var(VarDecl),
    Expr(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ForHead {
    Var(VarDecl),
    /// A LeftHandSideExpression read as an assignment target.
    Pattern(Pattern),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SwitchCase {
    pub test: Option<Box<Expr>>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CatchClause {
    pub param: Option<Pattern>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

// ------------------------------------------------------------------------------------------
// Functions and classes (15)
// ------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub id: Option<Ident>,
    pub params: Params,
    pub body: Vec<Stmt>,
    pub is_async: bool,
    pub is_generator: bool,
    /// Its code is strict mode code (inherited, or a Use Strict Directive in its body).
    pub strict: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Params {
    pub items: Vec<Pattern>,
    pub rest: Option<Box<Pattern>>,
    pub span: Span,
}

impl Params {
    /// 15.1.3 IsSimpleParameterList: only plain identifiers, no defaults, no rest.
    pub fn is_simple(&self) -> bool {
        self.rest.is_none() && self.items.iter().all(|p| matches!(p.kind, PatKind::Ident(_)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    pub params: Params,
    pub body: ArrowBody,
    pub is_async: bool,
    pub strict: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ArrowBody {
    Expr(Box<Expr>),
    Block(Vec<Stmt>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    pub id: Option<Ident>,
    pub super_class: Option<Box<Expr>>,
    pub body: Vec<ClassElement>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodKind {
    Method,
    Get,
    Set,
    Constructor,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClassElement {
    Method { key: PropKey, kind: MethodKind, is_static: bool, func: Box<Function>, span: Span },
    Field { key: PropKey, value: Option<Box<Expr>>, is_static: bool, span: Span },
    StaticBlock { body: Vec<Stmt>, span: Span },
}

#[derive(Clone, Debug, PartialEq)]
pub enum PropKey {
    /// IdentifierName (any word, reserved ones too).
    Ident(Ident),
    Str(JsStr, Span),
    Num(f64, Span),
    BigInt(Box<str>, Span),
    Computed(Box<Expr>),
    /// PrivateIdentifier, without the `#`.
    Private(Ident),
}

impl PropKey {
    /// 13.2.5.3 PropName when it is known without evaluation (UTF-16 for strings).
    pub fn static_name(&self) -> Option<String> {
        match self {
            PropKey::Ident(i) => Some(i.name.to_string()),
            PropKey::Str(s, _) => Some(js_str_lossy(s)),
            PropKey::Num(n, _) => Some(crate::number_to_string(*n)),
            PropKey::BigInt(d, _) => Some(d.to_string()),
            _ => None,
        }
    }
}

// ------------------------------------------------------------------------------------------
// Modules (16.2)
// ------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum ModuleExportName {
    Ident(Ident),
    Str(JsStr, Span),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportPhase {
    Evaluation,
    /// `import source x from "..."` (source phase imports).
    Source,
    /// `import defer * as x from "..."` (deferred import evaluation).
    Defer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportDecl {
    pub phase: ImportPhase,
    pub default: Option<Ident>,
    pub namespace: Option<Ident>,
    pub named: Vec<ImportSpecifier>,
    pub source: (JsStr, Span),
    pub attributes: Vec<ImportAttribute>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportSpecifier {
    pub imported: ModuleExportName,
    pub local: Ident,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportAttribute {
    pub key: ModuleExportName,
    pub value: (JsStr, Span),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExportDecl {
    /// `export { a as b, ... } from "m"?`
    Named { specifiers: Vec<ExportSpecifier>, source: Option<(JsStr, Span)>, attributes: Vec<ImportAttribute> },
    /// `export * from "m"` / `export * as ns from "m"`
    All { exported: Option<ModuleExportName>, source: (JsStr, Span), attributes: Vec<ImportAttribute> },
    /// `export default ...` (an expression, or a function or class declaration).
    Default(Box<Stmt>),
    /// `export var|let|const|function|class ...`
    Decl(Box<Stmt>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportSpecifier {
    pub local: ModuleExportName,
    pub exported: ModuleExportName,
}

// ------------------------------------------------------------------------------------------
// Expressions (13)
// ------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Delete,
    Void,
    Typeof,
    Plus,
    Minus,
    BitNot,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateOp {
    Inc,
    Dec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Exp,
    Shl,
    Shr,
    UShr,
    Lt,
    Gt,
    LtEq,
    GtEq,
    In,
    InstanceOf,
    Eq,
    NotEq,
    StrictEq,
    StrictNotEq,
    BitAnd,
    BitOr,
    BitXor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicalOp {
    And,
    Or,
    Coalesce,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Exp,
    Shl,
    Shr,
    UShr,
    BitAnd,
    BitOr,
    BitXor,
    And,
    Or,
    Coalesce,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MemberProp {
    Ident(Ident),
    Private(Ident),
    Computed(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ArrayElement {
    Expr(Expr),
    Spread(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Expr(Expr),
    Spread(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ObjProp {
    /// `key: value`, or `name` shorthand (`shorthand`).
    KeyValue {
        key: PropKey,
        value: Box<Expr>,
        shorthand: bool,
        span: Span,
    },
    /// A method, getter or setter.
    Method {
        key: PropKey,
        kind: MethodKind,
        func: Box<Function>,
        span: Span,
    },
    Spread(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TemplatePart {
    /// TV; `None` when the part has a NotEscapeSequence (allowed only in tagged templates).
    pub cooked: Option<JsStr>,
    /// TRV
    pub raw: Box<str>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub quasis: Vec<TemplatePart>,
    pub exprs: Vec<Expr>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetaProp {
    NewTarget,
    ImportMeta,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Ident(Ident),
    This,
    Null,
    Bool(bool),
    Num(f64),
    /// Digits with separators removed, and the radix.
    BigInt(Box<str>, u32),
    Str(JsStr),
    RegExp {
        pattern: Box<str>,
        flags: Box<str>,
    },
    Template(Template),
    TaggedTemplate {
        tag: Box<Expr>,
        quasi: Template,
    },
    Array(Vec<Option<ArrayElement>>),
    Object(Vec<ObjProp>),
    Function(Box<Function>),
    Arrow(Box<Arrow>),
    Class(Box<Class>),
    Unary {
        op: UnaryOp,
        arg: Box<Expr>,
    },
    Update {
        op: UpdateOp,
        prefix: bool,
        arg: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `#x in obj` (13.10 RelationalExpression : PrivateIdentifier in ShiftExpression)
    PrivateIn {
        name: Ident,
        right: Box<Expr>,
    },
    Logical {
        op: LogicalOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Assign {
        op: AssignOp,
        target: Box<Pattern>,
        value: Box<Expr>,
    },
    Cond {
        test: Box<Expr>,
        cons: Box<Expr>,
        alt: Box<Expr>,
    },
    Seq(Vec<Expr>),
    /// A member access; `optional` for `?.` at this link of an optional chain.
    Member {
        object: Box<Expr>,
        prop: MemberProp,
        optional: bool,
    },
    SuperMember(MemberProp),
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
        optional: bool,
    },
    SuperCall(Vec<Arg>),
    New {
        callee: Box<Expr>,
        args: Vec<Arg>,
    },
    /// The whole of an OptionalExpression (13.3.9): where a short-circuit ends.
    OptionalChain(Box<Expr>),
    /// `import(specifier, options?)`, `import.source(...)`, `import.defer(...)`
    Import {
        phase: ImportPhase,
        source: Box<Expr>,
        options: Option<Box<Expr>>,
    },
    Meta(MetaProp),
    Yield {
        arg: Option<Box<Expr>>,
        delegate: bool,
    },
    Await(Box<Expr>),
    /// A ParenthesizedExpression (kept: some early errors look through it, some do not).
    Paren(Box<Expr>),
}

// ------------------------------------------------------------------------------------------
// Patterns (13.15.5 destructuring assignment, 14.3.3 destructuring binding)
// ------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub kind: PatKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PatKind {
    Ident(Ident),
    Object {
        props: Vec<ObjPatProp>,
        rest: Option<Box<Pattern>>,
    },
    Array {
        elems: Vec<Option<Pattern>>,
        rest: Option<Box<Pattern>>,
    },
    /// `target = default`
    Assign {
        target: Box<Pattern>,
        default: Box<Expr>,
    },
    /// A member expression as an assignment target (only in assignment patterns).
    Expr(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjPatProp {
    pub key: PropKey,
    pub value: Pattern,
    pub shorthand: bool,
    pub span: Span,
}

impl Pattern {
    /// 8.2.1 BoundNames, in order.
    pub fn bound_names<'a>(&'a self, out: &mut Vec<&'a Ident>) {
        match &self.kind {
            PatKind::Ident(i) => out.push(i),
            PatKind::Object { props, rest } => {
                for p in props {
                    p.value.bound_names(out);
                }
                if let Some(r) = rest {
                    r.bound_names(out);
                }
            }
            PatKind::Array { elems, rest } => {
                for e in elems.iter().flatten() {
                    e.bound_names(out);
                }
                if let Some(r) = rest {
                    r.bound_names(out);
                }
            }
            PatKind::Assign { target, .. } => target.bound_names(out),
            PatKind::Expr(_) => {}
        }
    }
}

// ------------------------------------------------------------------------------------------
// Dropping: chains built by loops (`a + b + c ...`, `a.b.c ...`, `f()()()`, `a, b, c`) can be
// far deeper than the parser's nesting limit; the default recursive drop would overflow the
// stack. Expressions are dropped with an explicit stack instead.
// ------------------------------------------------------------------------------------------

fn null_expr() -> Expr {
    Expr { kind: ExprKind::Null, span: Span::default() }
}

fn take_box(b: &mut Box<Expr>, out: &mut Vec<Expr>) {
    out.push(std::mem::replace(&mut **b, null_expr()));
}

fn take_args(args: &mut Vec<Arg>, out: &mut Vec<Expr>) {
    for a in std::mem::take(args) {
        match a {
            Arg::Expr(e) | Arg::Spread(e) => out.push(e),
        }
    }
}

/// Moves the sub-expressions of `k` that chains can nest through onto `out`.
fn take_children(k: &mut ExprKind, out: &mut Vec<Expr>) {
    match k {
        ExprKind::Binary { left, right, .. } | ExprKind::Logical { left, right, .. } => {
            take_box(left, out);
            take_box(right, out);
        }
        ExprKind::Member { object, prop, .. } => {
            take_box(object, out);
            if let MemberProp::Computed(p) = prop {
                take_box(p, out);
            }
        }
        ExprKind::Call { callee, args, .. } | ExprKind::New { callee, args } => {
            take_box(callee, out);
            take_args(args, out);
        }
        ExprKind::SuperCall(args) => take_args(args, out),
        ExprKind::TaggedTemplate { tag, quasi } => {
            take_box(tag, out);
            out.append(&mut quasi.exprs);
        }
        ExprKind::Template(t) => out.append(&mut t.exprs),
        ExprKind::OptionalChain(e) | ExprKind::Paren(e) | ExprKind::Await(e) => take_box(e, out),
        ExprKind::Unary { arg, .. } | ExprKind::Update { arg, .. } => take_box(arg, out),
        ExprKind::Yield { arg: Some(e), .. } => take_box(e, out),
        ExprKind::PrivateIn { right, .. } => take_box(right, out),
        ExprKind::Seq(v) => out.append(v),
        ExprKind::Cond { test, cons, alt } => {
            take_box(test, out);
            take_box(cons, out);
            take_box(alt, out);
        }
        ExprKind::Assign { value, .. } => take_box(value, out),
        ExprKind::Array(elems) => {
            for e in std::mem::take(elems).into_iter().flatten() {
                match e {
                    ArrayElement::Expr(e) | ArrayElement::Spread(e) => out.push(e),
                }
            }
        }
        ExprKind::Import { source, options, .. } => {
            take_box(source, out);
            if let Some(o) = options {
                take_box(o, out);
            }
        }
        _ => {}
    }
}

fn is_leaf(k: &ExprKind) -> bool {
    matches!(
        k,
        ExprKind::Ident(_)
            | ExprKind::This
            | ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Num(_)
            | ExprKind::BigInt(..)
            | ExprKind::Str(_)
            | ExprKind::RegExp { .. }
            | ExprKind::Meta(_)
            | ExprKind::Yield { arg: None, .. }
    )
}

impl Drop for Expr {
    fn drop(&mut self) {
        if is_leaf(&self.kind) {
            return;
        }
        let mut stack = Vec::new();
        take_children(&mut self.kind, &mut stack);
        while let Some(mut e) = stack.pop() {
            if is_leaf(&e.kind) {
                continue;
            }
            take_children(&mut e.kind, &mut stack);
            // What is left of `e` (functions, classes, objects...) drops the usual way; its
            // nesting was bounded by the parser.
            e.kind = ExprKind::Null;
        }
    }
}
