//! The instructions of the stack machine and the compiled form of one function, script or eval
//! (docs/j2.md).
//!
//! Stack effects are written `before -> after`, top on the right.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use crate::error::Span;
use crate::runtime::gc::{Handle, StrRef};
use crate::runtime::value::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp {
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
    Lt,
    Gt,
    LtEq,
    GtEq,
    Eq,
    NotEq,
    StrictEq,
    StrictNotEq,
    In,
    InstanceOf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnOp {
    /// unary `-`
    Neg,
    /// unary `+` (ToNumber)
    Plus,
    BitNot,
    Not,
    Typeof,
}

/// What a finally block was entered for (the completion record's kind, 6.2.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Completion {
    Normal = 0,
    Return = 1,
    Throw = 2,
    /// A break or continue: the value is the route's number in the finally's route table.
    Jump = 3,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    // ---- the stack
    Pop,
    /// a -> a a
    Dup,
    /// a b -> a b a b
    Dup2,
    /// a b -> b a
    Swap,
    /// a b c -> c a b
    Rot3,
    /// a b c d -> d a b c
    Rot4,

    // ---- values
    Undefined,
    Null,
    True,
    False,
    Num(f64),
    /// A string or BigInt constant: `consts[i]`.
    Const(u32),
    /// A function object made from `functions[i]` closing over the current environment.
    Closure(u32),
    /// -> this (ResolveThisBinding)
    This,
    /// -> new.target
    NewTarget,
    /// -> a RegExp object (pattern `consts[a]`, flags `consts[b]`): จ5; a SyntaxError-free stub until then.
    RegExp(u32, u32),

    // ---- names (`consts[i]` is the interned name)
    /// -> value (ReferenceError when unresolvable)
    GetName(u32),
    /// -> value, undefined when unresolvable (`typeof x`)
    GetNameOrUndefined(u32),
    /// -> function thisValue (the `with` object or undefined), for a call `f()`
    GetNameForCall(u32),
    /// value -> value (PutValue)
    SetName(u32),
    /// value -> (InitializeBinding in the current lexical environment)
    InitName(u32),
    /// -> marker: the record the name resolves to (an internal object), or null (unresolvable)
    ResolveRef(u32),
    /// obj key -> obj key; a TypeError when obj is undefined or null (GetValue's ToObject)
    CheckBase,
    /// marker -> marker value (GetValue of the reference)
    GetRef(u32),
    /// marker value -> value (PutValue of the reference)
    PutRef(u32),
    /// value -> (B.3.2: a block function's value set to the var binding of its name, unless
    /// the instantiation left that name out: `Code::annex_b_skipped`)
    AnnexBCopy(u32),
    /// -> bool
    DeleteName(u32),
    /// Creates a mutable binding in the current lexical environment (let, class).
    DeclareLet(u32),
    /// Creates an immutable binding (const).
    DeclareConst(u32),
    /// The immutable, non-strict binding of a named function expression's own name (15.2.5).
    DeclareFuncName(u32),

    // ---- scopes
    /// A new declarative environment inside the current one.
    PushScope,
    /// PushScope for a catch clause whose parameter is a plain name (B.3.4).
    PushCatchScope,
    PopScope,
    /// object -> (a with environment around the current one)
    PushWith,
    /// Replaces the current scope by a copy of it (CreatePerIterationEnvironment, 14.7.4.4).
    CopyScope,
    /// value -> (the script's or eval's completion value so far)
    SetCompletion,
    /// -> the completion value so far
    GetCompletion,
    /// -> whether the name resolves now (strict code, before an assignment's right side)
    CheckResolvable(u32),
    /// resolved value -> value: SetName, or a ReferenceError when the name did not resolve
    /// before the right side
    SetNameChecked(u32),
    /// -> cap: a scope's [[DisposeCapability]] (a scope with `using` declarations)
    NewDisposeCap,
    /// value -> (AddDisposableResource to the capability in the frame's stack slot `slot`;
    /// `is_async` for `await using`)
    AddDisposable { slot: u32, is_async: bool },
    /// kind value -> kind' value' [awaited true | false] (DisposeResources of the capability
    /// in `slot`, up to the next Await, folding errors into the completion pair; a sync scope
    /// pushes nothing)
    DisposeStep { slot: u32, is_async: bool },
    /// kind value error -> kind' value' (an awaited disposal rejected)
    DisposeMerge,
    /// -> (returns the completion value: the end of a script or eval)
    ReturnCompletion,
    /// The rest of FunctionDeclarationInstantiation after the parameters (10.2.11 steps 27-36:
    /// the var environment, functions, the lexical environment).
    BodyStart,

    // ---- properties
    /// obj key -> value
    GetProp,
    /// obj -> value
    GetPropNamed(u32),
    /// obj -> function obj (a method call's callee and this)
    GetMethodNamed(u32),
    /// obj key -> function obj
    GetMethod,
    /// obj key value -> value (PutValue; throws in strict code)
    SetProp,
    /// obj value -> value
    SetPropNamed(u32),
    /// obj key -> bool
    DeleteProp,
    /// key -> property key (ToPropertyKey, before the right side is evaluated)
    ToPropertyKey,
    /// -> object (OrdinaryObjectCreate(%Object.prototype%))
    NewObject,
    /// obj key value -> obj (CreateDataPropertyOrThrow; for literals)
    DefineField,
    /// obj value -> obj
    DefineFieldNamed(u32),
    /// obj key function -> obj (a getter in a literal; enumerable)
    DefineGetter,
    /// obj key function -> obj
    DefineSetter,
    /// obj source -> obj (CopyDataProperties for `{...x}`)
    CopyDataProperties,
    /// obj key function -> obj key function (SetFunctionName from the key; prefix 0 none, 1 get, 2 set)
    SetFunctionName(u8),
    /// obj key function -> obj key function (the method's [[HomeObject]] is obj)
    SetHomeObject,
    /// obj proto -> obj (`__proto__: v` in a literal, B.3.1)
    SetProtoLiteral,

    // ---- arrays
    /// -> array
    NewArray,
    /// array value -> array
    ArrayPush,
    /// array -> array (a hole: length + 1)
    ArrayHole,
    /// array iterable -> array (`...x`)
    ArraySpread,

    // ---- operators
    Binary(BinOp),
    Unary(UnOp),
    /// value -> numeric (ToNumeric)
    ToNumeric,
    /// numeric -> numeric + 1
    Inc,
    Dec,
    /// value -> string (ToString, for template literals)
    ToStringOp,
    /// `#x in obj`: obj -> bool (`consts[i]` the private name): with classes.
    PrivateIn(u32),

    // ---- control
    Jump(u32),
    /// value -> (jumps when ToBoolean is false)
    JumpIfFalse(u32),
    JumpIfTrue(u32),
    /// value -> value (jumps keeping it when false; pops it otherwise)
    JumpIfFalseKeep(u32),
    JumpIfTrueKeep(u32),
    /// value -> value (jumps keeping it when not null or undefined; pops it otherwise)
    JumpIfNotNullishKeep(u32),
    /// value -> value (jumps keeping it when null or undefined)
    JumpIfNullishKeep(u32),
    /// value -> value (jumps keeping it when not undefined; pops it otherwise): defaults.
    JumpIfNotUndefinedKeep(u32),
    /// value -> (returns from the frame)
    Return,
    /// value -> (throws)
    Throw,
    /// Throws a ReferenceError with the message `consts[i]`.
    ThrowReferenceError(u32),
    /// A safe point at a loop's back edge (collects if needed; checks the step budget).
    LoopHint,

    // ---- calls
    /// function this arg1..argN -> result
    Call(u32),
    /// func this args -> result: a call that is a direct eval when func is %eval%.
    CallEval(u32),
    /// function this array -> result
    CallSpread,
    /// Call(n) in tail position: the caller's frame is left first when the callee is an
    /// ECMAScript function (PrepareForTailCall, 15.10.3); the result is returned by the next op.
    TailCall(u32),
    /// CallEval(n) in tail position: a direct eval stays a call.
    TailCallEval(u32),
    /// CallSpread for a call whose callee is the name `eval` (a direct eval when it is %eval%).
    CallEvalSpread,
    /// constructor arg1..argN -> result
    New(u32),
    /// constructor array -> result
    NewSpread,

    // ---- try and finally
    /// -> kind value: enters a finally normally (kind Normal, value undefined).
    PushNormal,
    /// value -> kind value (a return through a finally)
    PushReturn,
    /// -> kind value (a break or continue through a finally: route number)
    PushJump(u32),
    /// kind value -> : the end of a finally; `routes[i]` says where jumps go.
    EndFinally(u32),

    // ---- iterators and destructuring
    /// value -> record (GetIterator, 7.4.3; sync)
    GetIterator,
    /// The record is `n` values below the top: -> value (IteratorStepValue; undefined once done)
    IterStep(u32),
    /// The record is `n` below: -> array of the rest
    IterRest(u32),
    /// record -> (IteratorClose with a normal completion, unless done)
    IterClose,
    /// record -> record value, or jumps to the exit popping the record when done (for-of)
    ForOfNext(u32),
    /// value -> (pops; an iterator record not done is closed as for a break or return)
    PopClose,
    /// value -> value (a TypeError for undefined and null: an object pattern's RequireObjectCoercible)
    RequireCoercible,
    /// Object patterns: [src (list) key parts..] -> [.. value]: GetV(src, key); `list` (when
    /// there is a rest) gets the key appended.
    PatGet { parts: u32, list: bool },
    /// [src list parts..] -> [.. object]: the rest object, without the listed keys.
    PatRest(u32),

    // ---- classes (15.7)
    /// [superclass?] -> [F proto]: the prototype and the constructor from `functions[ctor]`.
    ClassStart { ctor: u32, derived: bool },
    /// [F proto key closure] -> [F proto]: a method (0), getter (1) or setter (2).
    ClassMethod { kind: u8, is_static: bool, private: bool },
    /// [F proto key init-or-undefined] -> [F proto]
    ClassField { is_static: bool, private: bool },
    /// -> a new Private Name whose description is the constant (`#x`)
    NewPrivateName(u32),
    /// -> the Private Name the constant (`#x`) resolves to in the scopes
    PrivateName(u32),
    /// [obj] -> value (PrivateGet)
    GetPrivate(u32),
    /// [obj value] -> value (PrivateSet)
    SetPrivate(u32),
    /// [this base key] -> [this base key' value]: a super property read for a compound assignment.
    SuperGetKeep,
    /// [F proto closure] -> [F proto]
    ClassStaticBlock,
    /// [F proto] -> [F]: runs the static fields and blocks.
    /// The class's own name (its inner binding, initialized before the static elements run,
    /// 15.7.14 step 27), or u32::MAX for none.
    ClassEnd(u32),
    /// args -> this (super(...): Construct the parent, bind this, the fields)
    SuperCall(u32),
    /// array -> this
    SuperCallSpread,
    /// -> this (a default derived constructor: the frame's own arguments)
    SuperCallForward,
    /// -> this value for a super property (ResolveThisBinding)
    SuperThis,
    /// [this key] -> [this base key] (GetSuperBase)
    SuperRef,
    /// [this base key] -> value
    SuperGet,
    /// [this base key value] -> value
    SuperSet,
    /// [this base key] -> [function this]
    SuperGetMethod,

    // ---- generators (27.5)
    /// After the prologue: suspends the frame in a new generator object, which the call returns.
    GeneratorStart,
    /// value -> (suspended) -> received kind
    Yield,
    /// After the prologue of an async function: its promise, and the frame runs on as the
    /// body of an async function (27.7.5.1).
    AsyncStart,
    /// specifier options -> promise (13.3.10.1 EvaluateImportCall)
    ImportCall,
    /// -> the running module's import.meta object (13.3.12.1)
    ImportMeta,
    /// value -> (suspended until it settles) -> received kind (27.7.5.3 Await)
    Await,
    /// -> the template object of site n (GetTemplateObject).
    TemplateObject(u32),
    /// value -> record: GetIterator(value, async).
    GetAsyncIterator,
    /// record -> record promise: next() called (the record is done until a value comes).
    AsyncIterNext,
    /// record result -> record value, or (done) jump with the record popped.
    AsyncIterResult(u32),
    /// record -> (no return method: jump) | return()'s result: AsyncIteratorClose's call.
    AsyncCloseCall(u32),
    /// awaited result -> (): a TypeError unless it is an object.
    AsyncCloseCheck,
    /// yield* in an async generator: record value kind -> record kind promise. Followed by
    /// `Jump(no return method)` (taken with record value) and `Jump(no throw method)` (record).
    AsyncYieldStarCall,
    /// record kind result -> record value; followed by `Jump(done by return)`, `Jump(done)`.
    AsyncYieldStarResult,
    /// record value kind: not a return -> jump; a return -> record value (its value awaited next).
    AsyncUnwrapReturn(u32),
    /// value kind (after Await) -> value kind: fulfilled is a return, rejected a throw.
    AwaitReturnKind,
    /// The inner iterator of yield* has no throw method (14.4.14 step 7.b.iii.6).
    ThrowNoThrowMethod,
    /// received kind -> received: a throw throws it here, a return jumps to the return path.
    Resume(u32),
    /// record received kind -> value (or suspended, giving out the inner result; or the
    /// return path at the target)
    YieldStar(u32),

    // ---- for-in
    /// object -> iterator (an internal object of the enumerable keys, 14.7.5.9)
    ForInStart,
    /// iterator -> iterator key, or jumps to the exit popping the iterator when done
    ForInNext(u32),

    // ---- function prologue (FunctionDeclarationInstantiation's parts that are code)
    /// -> argument i or undefined
    Arg(u32),
    /// -> array of the arguments from i on
    RestArgs(u32),
    /// -> the arguments object (10.4.4)
    ArgumentsObject,
    Debugger,
}

/// Where a jump that passes through a finally goes when the finally ends.
#[derive(Clone, Copy, Debug)]
pub enum Route {
    /// To `pc`, leaving `scopes` scopes and `pops` stack values first.
    Pc { pc: u32, scopes: u32, pops: u32 },
    /// To the next finally out, with this route number there.
    Outer { finally_pc: u32, route: u32, scopes: u32, pops: u32 },
}

/// One finally block's routes: where a return goes when the finally ends (to the next finally
/// out, or out of the function when `None`), and where each break or continue goes.
#[derive(Clone, Default, Debug)]
pub struct FinallyRoutes {
    pub ret: Option<Route>,
    pub jumps: Vec<Route>,
}

/// An exception handler: a throw at a pc in `start..end` goes to `handler` with the stack cut
/// to `stack` values and the scopes to `scopes`; `finally` handlers get the completion record
/// (Throw, value), catch handlers the value.
#[derive(Clone, Copy, Debug)]
pub struct Handler {
    pub start: u32,
    pub end: u32,
    pub handler: u32,
    pub stack: u32,
    pub scopes: u32,
    pub finally: bool,
}

/// What kind of code: how `this`, `new` and `return` behave.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CodeKind {
    Script,
    Eval,
    Module,
    /// A function declaration or expression (constructible unless a generator or async).
    Normal,
    Arrow,
    /// A method, getter or setter (not constructible).
    Method,
    /// A class constructor; `derived` when the class `extends`.
    ClassConstructor { derived: bool },
}

/// The declarations FunctionDeclarationInstantiation (10.2.11), GlobalDeclarationInstantiation
/// (16.1.7) and EvalDeclarationInstantiation (19.2.1.3) create before the body runs.
#[derive(Default, Debug)]
pub struct Decls {
    /// Parameter names in order (duplicates possible in sloppy simple lists).
    pub params: Vec<StrRef>,
    /// VarDeclaredNames that are not parameters or functions, in order.
    pub vars: Vec<StrRef>,
    /// Functions to instantiate: (name, index into `functions`), last one of a name wins.
    pub functions: Vec<(StrRef, u32)>,
    /// Top-level lexical declarations: (name, is const).
    pub lexicals: Vec<(StrRef, bool)>,
    /// B.3.2.1 / B.3.2.2: block functions that also get a var binding.
    pub annex_b_functions: Vec<StrRef>,
    /// The body uses `arguments` (or a direct eval may): make the arguments object.
    pub needs_arguments: bool,
    /// Parameters have default values, destructuring or rest, or there are expressions in them.
    pub has_parameter_expressions: bool,
    pub simple_params: bool,
}

pub struct Code {
    pub kind: CodeKind,
    pub strict: bool,
    pub is_async: bool,
    pub is_generator: bool,
    pub ops: Vec<Op>,
    /// Names, strings and BigInts, held as heap values (traced through whoever holds the code).
    pub consts: Vec<Value>,
    pub functions: Vec<Arc<Code>>,
    pub handlers: Vec<Handler>,
    pub routes: Vec<FinallyRoutes>,
    pub decls: Decls,
    /// The function's name for its "name" property (SetFunctionName may give another).
    pub name: Option<StrRef>,
    /// ExpectedArgumentCount (15.1.5): the "length".
    pub length: u32,
    /// The source text of the function (for Function.prototype.toString), as a span.
    pub span: Span,
    /// The whole text the span is in ([[SourceText]] is `source[span]`), shared by every code
    /// compiled from it; None until attached (`compile::attach_source`).
    pub source: Option<std::sync::Arc<str>>,
    /// B.3.2.2 / B.3.2.3: the block functions of a script or eval whose var binding its
    /// instantiation did not make (a lexical one or the global object stood in the way): their
    /// evaluation sets nothing. Written once, by the instantiation of the one run of this code.
    pub annex_b_skipped: std::sync::Mutex<Vec<StrRef>>,
    /// Positions: (pc, source offset) at statement starts, for error messages.
    pub positions: Vec<(u32, u32)>,
    /// A class field's initializer ([[ClassFieldInitializerName]] is set): a direct eval in
    /// it may not use `arguments`.
    pub field_init: bool,
    /// Template sites: each part's cooked string (undefined for a NotEscapeSequence) and raw
    /// string, as indices into `consts`.
    pub templates: Vec<Vec<(Option<u32>, u32)>>,
    /// GetTemplateObject's [[TemplateMap]] (13.2.8.4), for this code's sites: one frozen
    /// object per site, kept as long as the code is.
    pub(crate) template_objects: std::sync::Mutex<Vec<(u32, crate::runtime::gc::ObjRef)>>,
    /// The collection when this code's constants were last traced (so many closures of one
    /// code trace it once).
    pub(crate) traced_in: AtomicU64,
}

impl Code {
    /// Pushes the handles of this code's constants and of the code inside it, once per collection.
    pub(crate) fn trace(self: &Arc<Code>, epoch: u64, out: &mut Vec<Handle>) {
        let mut work: Vec<&Code> = vec![self];
        while let Some(c) = work.pop() {
            if c.traced_in.swap(epoch, Ordering::Relaxed) == epoch {
                continue;
            }
            for v in &c.consts {
                v.trace(out);
            }
            if let Ok(t) = c.template_objects.lock() {
                out.extend(t.iter().map(|(_, o)| o.0));
            }
            if let Some(n) = c.name {
                out.push(n.0);
            }
            let d = &c.decls;
            out.extend(d.params.iter().chain(&d.vars).chain(&d.annex_b_functions).map(|s| s.0));
            out.extend(d.functions.iter().map(|f| f.0 .0));
            out.extend(d.lexicals.iter().map(|f| f.0 .0));
            work.extend(c.functions.iter().map(|f| &**f));
        }
    }
}
