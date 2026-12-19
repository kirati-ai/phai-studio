//! The interpreter: frames on the agent's own stack, the loop over [`Op`]s, calls of
//! ECMAScript functions (10.2.1 [[Call]], 10.2.2 [[Construct]]) with
//! FunctionDeclarationInstantiation (10.2.11), GlobalDeclarationInstantiation (16.1.7) and
//! ScriptEvaluation (16.1.6), and exceptions through handler tables and finally routes.
//!
//! A JS function called from JS pushes a frame and the same loop goes on: no Rust recursion.
//! A call that comes from Rust (a getter, a built-in calling back) runs a nested loop, bounded
//! by `MAX_NATIVE_DEPTH`; the frames are bounded by [`MAX_FRAMES`].

use std::sync::Arc;

use super::bytecode::*;
use super::env::{Binding, EnvKind, ThisState};
use super::function::{ForInState, JsFunction, ThisMode};
use crate::bigint::{BigInt, BigIntError};
use crate::runtime::agent::{Agent, JsResult};
use crate::runtime::convert::{Hint, Numeric};
use crate::runtime::gc::{EnvRef, Handle, ObjRef, StrRef, SymRef};
use crate::runtime::number;
use crate::runtime::object::{ObjectKind, PrivateElement, PropValue};
use crate::runtime::ops::PropertyDescriptor;
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

/// The most JS frames at once: past it, a RangeError.
pub const MAX_FRAMES: usize = 10_000;

/// How a generator is resumed: the number pushed under the received value.
pub const RESUME_NEXT: u8 = 0;
pub const RESUME_THROW: u8 = 1;
pub const RESUME_RETURN: u8 = 2;

/// [[GeneratorState]] (27.5.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GenState {
    #[default]
    SuspendedStart,
    SuspendedYield,
    /// At an `await` (the spec's executing state, as far as the methods can see).
    Awaiting,
    /// An async generator waits for a return's value (27.6.3.9).
    AwaitingReturn,
    Executing,
    Completed,
}

/// A generator object's [[GeneratorState]] and its suspended frame ([[GeneratorContext]]).
#[derive(Default)]
pub struct Generator {
    pub state: GenState,
    pub frame: Option<Box<Frame>>,
    pub stack: Vec<Value>,
    /// The last value given out is an inner iterator's result (yield*): not wrapped again.
    pub raw: bool,
    /// An async function's body runs here: the promise its call returned.
    pub promise: Option<ObjRef>,
    /// An async generator, and its [[AsyncGeneratorQueue]] (27.6.3.1): each request's kind,
    /// value and promise.
    pub async_gen: bool,
    pub queue: std::collections::VecDeque<(u8, Value, ObjRef)>,
}

impl Generator {
    pub(crate) fn trace(&self, epoch: u64, out: &mut Vec<Handle>) {
        if let Some(f) = &self.frame {
            f.trace(epoch, out);
        }
        for v in &self.stack {
            v.trace(out);
        }
        if let Some(p) = self.promise {
            out.push(p.0);
        }
        for (_, v, p) in &self.queue {
            v.trace(out);
            out.push(p.0);
        }
    }
}

pub struct Frame {
    pub code: Arc<Code>,
    pub pc: usize,
    /// Where this frame's operand stack starts in [`VmState::stack`].
    pub base: usize,
    /// The running LexicalEnvironment and VariableEnvironment.
    pub env: EnvRef,
    pub var_env: EnvRef,
    /// Scopes pushed since the body began (handlers cut back to their depth).
    pub scopes: u32,
    pub function: Option<ObjRef>,
    pub args: Vec<Value>,
    /// A script's or eval's completion value so far.
    pub completion: Value,
    /// [[Construct]] of a base constructor: the object made, the result unless the body
    /// returns an object.
    pub construct_this: Option<ObjRef>,
    /// The generator whose body this frame runs (27.5.3), while it runs.
    pub generator: Option<ObjRef>,
    /// The realm that ran before this frame's function's own (10.2.1.1 PrepareForOrdinaryCall
    /// step 4), switched back to when the frame leaves; `NO_REALM` when they were the same.
    pub prev_realm: u16,
}

pub const NO_REALM: u16 = u16::MAX;

impl Frame {
    pub(crate) fn trace(&self, epoch: u64, out: &mut Vec<Handle>) {
        self.code.trace(epoch, out);
        out.push(self.env.0);
        out.push(self.var_env.0);
        if let Some(o) = self.function {
            out.push(o.0);
        }
        if let Some(o) = self.construct_this {
            out.push(o.0);
        }
        if let Some(o) = self.generator {
            out.push(o.0);
        }
        for v in &self.args {
            v.trace(out);
        }
        self.completion.trace(out);
    }
}

/// The realm's global object and environment (9.3).
#[derive(Clone, Copy)]
pub struct Realm {
    pub global_object: ObjRef,
    pub global_env: EnvRef,
}

pub struct VmState {
    pub stack: Vec<Value>,
    pub frames: Vec<Frame>,
    pub realm: Realm,
    /// Steps left before the script is stopped (loop back edges and calls count), if limited.
    pub step_budget: Option<u64>,
    /// Set by the host from another thread to stop this agent (a worker whose page or test
    /// is over): seen at the next safe point, and by Atomics.wait while it waits.
    pub interrupt: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Set when the script is being stopped (out of steps or memory): no handler catches.
    pub aborting: bool,
    /// Set (with `aborting`) when code met inside the run asks for what the engine cannot do
    /// yet (a direct eval's code, `$262.evalScript`): the host gets `ScriptError::Unsupported`.
    pub unsupported: Option<String>,
    /// The promise jobs waiting to run (9.5), run when the running script is done.
    pub jobs: std::collections::VecDeque<crate::builtins::promise::Job>,
    /// Where the stack was when the host entered the engine, and how much of it calls from
    /// Rust into JS (getters, callbacks: each a nested loop) may use before a RangeError.
    pub stack_base: usize,
    pub max_stack_bytes: usize,
}

impl VmState {
    pub(crate) fn trace(&self, epoch: u64, out: &mut Vec<Handle>) {
        for v in &self.stack {
            v.trace(out);
        }
        for f in &self.frames {
            f.trace(epoch, out);
        }
        for j in &self.jobs {
            j.trace(out);
        }
        out.push(self.realm.global_object.0);
        out.push(self.realm.global_env.0);
    }
}

/// Why a script did not complete normally.
#[derive(Debug)]
pub enum ScriptError {
    /// An early error (16.1.5 ParseScript).
    Syntax(crate::SyntaxError),
    /// What this engine cannot run yet (a later step of the plan).
    Unsupported(String),
    /// An exception nobody caught.
    Thrown(Value),
    /// Stopped: out of steps or out of memory.
    Aborted(&'static str),
}

/// The completion kinds a finally is entered with (as numbers on the stack).
const K_NORMAL: f64 = Completion::Normal as u8 as f64;
const K_RETURN: f64 = Completion::Return as u8 as f64;
const K_THROW: f64 = Completion::Throw as u8 as f64;
const K_JUMP: f64 = Completion::Jump as u8 as f64;

fn bigint_error(agent: &mut Agent, e: BigIntError) -> Value {
    match e {
        BigIntError::DivisionByZero => agent.range_error("Division by zero"),
        BigIntError::NegativeExponent => agent.range_error("Exponent must be non-negative"),
        BigIntError::TooBig => agent.range_error("Maximum BigInt size exceeded"),
    }
}

impl Agent {
    fn push(&mut self, v: Value) {
        self.vm.stack.push(v);
    }

    fn pop(&mut self) -> Value {
        self.vm.stack.pop().expect("operand stack underflow")
    }

    fn peek(&self, depth: usize) -> Value {
        self.vm.stack[self.vm.stack.len() - 1 - depth]
    }

    /// Pushes a frame, running its function's realm while it runs.
    pub(crate) fn push_frame(&mut self, mut fr: Frame) {
        let r = match fr.function {
            Some(f) => self.heap.obj(f).realm,
            None => self.current_realm(),
        };
        let cur = self.current_realm();
        fr.prev_realm = if r != cur { cur } else { NO_REALM };
        if r != cur {
            self.switch_realm(r);
        }
        self.vm.frames.push(fr);
    }

    /// Pops the top frame, going back to the realm that ran before it.
    fn pop_frame(&mut self) -> Frame {
        let fr = self.vm.frames.pop().unwrap();
        if fr.prev_realm != NO_REALM {
            self.switch_realm(fr.prev_realm);
        }
        fr
    }

    fn frame(&self) -> &Frame {
        self.vm.frames.last().unwrap()
    }

    fn frame_mut(&mut self) -> &mut Frame {
        self.vm.frames.last_mut().unwrap()
    }

    fn konst(&self, i: u32) -> Value {
        self.frame().code.consts[i as usize]
    }

    fn kname(&self, i: u32) -> StrRef {
        match self.konst(i) {
            Value::String(s) => s,
            _ => panic!("not a name constant"),
        }
    }

    fn kkey(&mut self, i: u32) -> PropertyKey {
        let s = self.kname(i);
        self.heap.key_from_string(s)
    }

    /// The realm's global object.
    pub fn global_object(&self) -> ObjRef {
        self.vm.realm.global_object
    }

    // ------------------------------------------------------------------ scripts

    /// What is left of the stack the host allows (`VmState::max_stack_bytes`): the most the
    /// parser may use for a script, a module or an eval's code.
    pub(crate) fn stack_left(&self) -> usize {
        let used = if self.vm.stack_base == 0 { 0 } else { super::compile::stack_addr().abs_diff(self.vm.stack_base) };
        self.vm.max_stack_bytes.saturating_sub(used).max(16 * 1024)
    }

    /// ParseScript + ScriptEvaluation (16.1.5, 16.1.6).
    pub fn eval_script(&mut self, source: &str) -> Result<Value, ScriptError> {
        let opts = crate::ParseOptions { annex_b: true, max_stack_bytes: self.stack_left(), ..Default::default() };
        let program = crate::parse_script(source, &opts).map_err(ScriptError::Syntax)?;
        let mut code = super::compile::compile_script(&mut self.heap, &program).map_err(|u| ScriptError::Unsupported(u.0))?;
        super::compile::attach_source(&mut code, &Arc::from(source));
        self.run_script(Arc::new(code))
    }

    pub fn run_script(&mut self, code: Arc<Code>) -> Result<Value, ScriptError> {
        let realm = self.vm.realm;
        if self.vm.frames.is_empty() {
            self.vm.stack_base = super::compile::stack_addr();
        }
        // GlobalDeclarationInstantiation needs the code alive while it allocates: a frame holds it.
        let base = self.vm.frames.len();
        self.push_frame(Frame {
            code: code.clone(),
            pc: 0,
            base: self.vm.stack.len(),
            env: realm.global_env,
            var_env: realm.global_env,
            scopes: 0,
            function: None,
            args: Vec::new(),
            completion: Value::Undefined,
            construct_this: None,
            generator: None,
            prev_realm: NO_REALM,
        });
        if let Err(e) = self.global_declaration_instantiation(&code, realm.global_env) {
            let f = self.pop_frame();
            self.vm.stack.truncate(f.base);
            return Err(ScriptError::Thrown(e));
        }
        let r = self.run(base);
        if base == 0 {
            // The script is done: its promise jobs run (9.5, 16.1.6).
            self.run_jobs();
        }
        if self.vm.frames.len() == base {
            self.vm.aborting = false;
        }
        if r.is_err() {
            if let Some(u) = self.vm.unsupported.take() {
                if base > 0 {
                    // Nested: the outer run stops too.
                    self.vm.unsupported = Some(u.clone());
                    self.vm.aborting = true;
                }
                return Err(ScriptError::Unsupported(u));
            }
        }
        match r {
            Ok(v) => Ok(v),
            Err(e) => {
                if let Some(why) = self.abort_reason(e) {
                    return Err(ScriptError::Aborted(why));
                }
                Err(ScriptError::Thrown(e))
            }
        }
    }

    fn abort_reason(&self, _e: Value) -> Option<&'static str> {
        None
    }

    /// GlobalDeclarationInstantiation (16.1.7).
    fn global_declaration_instantiation(&mut self, code: &Arc<Code>, env: EnvRef) -> JsResult<()> {
        let d = &code.decls;
        let object_record = match &self.heap.env(env).kind {
            EnvKind::Global { object_record, .. } => *object_record,
            _ => unreachable!(),
        };
        let global = self.vm.realm.global_object;
        for &(n, _) in &d.lexicals {
            let text = self.heap.to_rust_string(n);
            // [[VarNames]] is gone from the global record (ES2024): a var that eval made is a
            // configurable property, which a later script's lexical declaration may shadow; only a
            // non-configurable one (HasRestrictedGlobalProperty, below) stops it.
            if self.heap.env(env).bindings.contains_key(&n) {
                return Err(self.syntax_error(&format!("Identifier '{text}' has already been declared")));
            }
            // HasRestrictedGlobalProperty
            if let Some(p) = self.get_own_property(global, PropertyKey::String(n))? {
                if p.configurable == Some(false) {
                    return Err(self.syntax_error(&format!("Identifier '{text}' has already been declared")));
                }
            }
        }
        let var_like: Vec<StrRef> = d.vars.iter().copied().chain(d.functions.iter().map(|f| f.0)).collect();
        for &n in &var_like {
            if self.heap.env(env).bindings.contains_key(&n) {
                let text = self.heap.to_rust_string(n);
                return Err(self.syntax_error(&format!("Identifier '{text}' has already been declared")));
            }
        }
        // CanDeclareGlobalFunction / CanDeclareGlobalVar
        let mut declared_functions: Vec<(StrRef, u32)> = Vec::new();
        for &(n, idx) in d.functions.iter().rev() {
            if declared_functions.iter().any(|f| f.0 == n) {
                continue;
            }
            let key = PropertyKey::String(n);
            let ok = match self.get_own_property(global, key)? {
                None => self.is_extensible(global)?,
                Some(p) => p.configurable == Some(true) || (p.is_data() && p.writable == Some(true) && p.enumerable == Some(true)),
            };
            if !ok {
                let text = self.heap.to_rust_string(n);
                return Err(self.type_error(&format!("Cannot declare global function '{text}'")));
            }
            declared_functions.push((n, idx));
        }
        let mut declared_vars = Vec::new();
        for &n in &d.vars {
            if declared_functions.iter().any(|f| f.0 == n) || declared_vars.contains(&n) {
                continue;
            }
            let key = PropertyKey::String(n);
            let ok = self.get_own_property(global, key)?.is_some() || self.is_extensible(global)?;
            if !ok {
                let text = self.heap.to_rust_string(n);
                return Err(self.type_error(&format!("Cannot declare global variable '{text}'")));
            }
            declared_vars.push(n);
        }
        // B.3.2.2: a block function's name gets a global var binding unless a lexical one of the
        // global has it or the global object refuses it; then its evaluation sets nothing.
        let mut skipped = Vec::new();
        for &n in &d.annex_b_functions {
            if declared_functions.iter().any(|f| f.0 == n) || declared_vars.contains(&n) {
                continue;
            }
            let lexical = self.heap.env(env).bindings.contains_key(&n) || d.lexicals.iter().any(|l| l.0 == n);
            let key = PropertyKey::String(n);
            let definable = !lexical && (self.get_own_property(global, key)?.is_some() || self.is_extensible(global)?);
            if definable {
                if !self.has_own_property(global, key)? {
                    self.define_property_or_throw(global, key, PropertyDescriptor::data(Value::Undefined, true, true, false))?;
                }
                self.add_global_var_name(env, n);
            } else {
                skipped.push(n);
            }
        }
        *code.annex_b_skipped.lock().unwrap_or_else(|e| e.into_inner()) = skipped;
        for &(n, is_const) in &d.lexicals {
            if is_const {
                self.env_create_immutable(env, n, true);
            } else {
                self.env_create_mutable(env, n, false);
            }
        }
        let _ = object_record;
        for &(n, idx) in declared_functions.iter().rev() {
            let f = self.make_function(code.functions[idx as usize].clone(), env);
            // CreateGlobalFunctionBinding (9.1.1.4.18), D = false.
            let key = PropertyKey::String(n);
            let existing = self.get_own_property(global, key)?;
            let desc = match existing {
                None => PropertyDescriptor::data(Value::Object(f), true, true, false),
                Some(p) if p.configurable == Some(true) => PropertyDescriptor::data(Value::Object(f), true, true, false),
                Some(_) => PropertyDescriptor { value: Some(Value::Object(f)), ..Default::default() },
            };
            self.define_property_or_throw(global, key, desc)?;
            self.set_prop(global, key, Value::Object(f), false)?;
            self.add_global_var_name(env, n);
        }
        for n in declared_vars {
            // CreateGlobalVarBinding (9.1.1.4.17), D = false.
            let key = PropertyKey::String(n);
            if !self.has_own_property(global, key)? && self.is_extensible(global)? {
                self.define_property_or_throw(global, key, PropertyDescriptor::data(Value::Undefined, true, true, false))?;
            }
            self.add_global_var_name(env, n);
        }
        Ok(())
    }

    /// The [[DisposeCapability]] a `using` scope keeps in stack slot `slot` of the frame.
    fn dispose_cap(&mut self, slot: u32) -> JsResult<ObjRef> {
        let i = self.frame().base + slot as usize;
        match self.vm.stack.get(i) {
            Some(&Value::Object(o)) if matches!(self.heap.obj(o).kind, ObjectKind::DisposableStack(_)) => Ok(o),
            _ => Err(self.type_error("internal error: a using declaration lost its scope's capability")),
        }
    }

    /// The Reference an `Op::ResolveRef` marker stands for.
    fn marker_ref(&self, marker: Value, n: StrRef) -> super::env::NameRef {
        match marker {
            Value::Object(o) => match self.heap.obj(o).kind {
                ObjectKind::Reference(e) => super::env::NameRef::Env(e, n),
                _ => super::env::NameRef::Unresolvable(n),
            },
            _ => super::env::NameRef::Unresolvable(n),
        }
    }

    /// Stops the whole run: what the code asks for is not there yet.
    pub fn abort_unsupported(&mut self, why: String) -> Value {
        self.vm.unsupported = Some(why);
        self.vm.aborting = true;
        Value::Undefined
    }

    /// PerformEval (19.2.1.1). `direct`: called by the name `eval` from the running frame,
    /// whose code's strictness is `strict_caller`.
    pub(crate) fn perform_eval(&mut self, x: Value, direct: bool, strict_caller: bool) -> JsResult<Value> {
        let Value::String(s) = x else { return Ok(x) };
        self.check_native_stack()?;
        let units = self.heap.units_of(s).to_vec();
        let lone = crate::lone_surrogate_base(&[&units]);
        let src = crate::source_from_units(&units, lone);
        let realm = self.vm.realm;
        let (outer, var_env, ctx) = if direct {
            let (env, venv) = (self.frame().env, self.frame().var_env);
            let this_env = self.this_environment(env);
            let mut c = crate::EvalContext::default();
            if let EnvKind::Function { function, home_object, .. } = &self.heap.env(this_env).kind {
                c.new_target = true;
                c.super_property = home_object.is_some();
                if let ObjectKind::Function(j) = &self.heap.obj(*function).kind {
                    c.super_call = matches!(j.code.kind, CodeKind::ClassConstructor { derived: true });
                    c.no_arguments = j.code.field_init;
                }
            }
            c.private_names = self.private_names_around(env);
            (env, venv, Some(c))
        } else {
            (realm.global_env, realm.global_env, None)
        };
        // What is left of the stack the host allows: the parser and compiler get no more.
        let left = self.stack_left();
        let opts = crate::ParseOptions {
            strict: direct && strict_caller,
            annex_b: true,
            max_stack_bytes: left,
            eval: ctx,
            lone_surrogates: lone,
        };
        let program = match crate::parse_script(&src, &opts) {
            Ok(p) => p,
            Err(e) => return Err(self.syntax_error(&e.message)),
        };
        let strict = program.strict;
        // Inside a `with`, the eval's assignments keep the references they resolve first.
        let mut with_around = false;
        let mut e = Some(outer);
        while let Some(x) = e {
            if matches!(self.heap.env(x).kind, EnvKind::Object { with: true, .. }) {
                with_around = true;
                break;
            }
            e = self.heap.env(x).outer;
        }
        let _with = with_around.then(super::compile::WithScope::enter);
        let code = match super::compile::compile_eval_within(&mut self.heap, &program, left) {
            Ok(mut c) => {
                // Lone surrogates were stood in for: the native form is shown instead.
                if lone.is_none() {
                    super::compile::attach_source(&mut c, &Arc::from(src.as_str()));
                }
                Arc::new(c)
            }
            Err(u) => return Err(self.abort_unsupported(u.0)),
        };
        let lex_env = self.heap.alloc_env(Some(outer), EnvKind::Declarative);
        let var_env = if strict { lex_env } else { var_env };
        let base = self.vm.frames.len();
        self.push_frame(Frame {
            code: code.clone(),
            pc: 0,
            base: self.vm.stack.len(),
            env: lex_env,
            var_env,
            scopes: 0,
            function: None,
            args: Vec::new(),
            completion: Value::Undefined,
            construct_this: None,
            generator: None,
            prev_realm: NO_REALM,
        });
        if let Err(e) = self.eval_declaration_instantiation(&code, var_env, lex_env, strict) {
            let f = self.pop_frame();
            self.vm.stack.truncate(f.base);
            return Err(e);
        }
        self.run(base)
    }

    /// The private names the classes around `env` declare, without the `#`.
    fn private_names_around(&mut self, env: EnvRef) -> Vec<String> {
        let mut refs = Vec::new();
        let mut e = Some(env);
        while let Some(env) = e {
            let d = self.heap.env(env);
            if matches!(d.kind, EnvKind::Declarative) {
                for (k, b) in &d.bindings {
                    if matches!(b.value, Some(Value::Symbol(_))) {
                        refs.push(*k);
                    }
                }
            }
            e = d.outer;
        }
        let mut out = Vec::new();
        for r in refs {
            let t = self.heap.to_rust_string(r);
            if let Some(n) = t.strip_prefix('#') {
                out.push(n.to_string());
            }
        }
        out
    }

    /// EvalDeclarationInstantiation (19.2.1.3).
    fn eval_declaration_instantiation(&mut self, code: &Arc<Code>, var_env: EnvRef, lex_env: EnvRef, strict: bool) -> JsResult<()> {
        let d = &code.decls;
        let var_like: Vec<StrRef> = d.vars.iter().copied().chain(d.functions.iter().map(|f| f.0)).collect();
        let global = match &self.heap.env(var_env).kind {
            EnvKind::Global { .. } => Some(self.vm.realm.global_object),
            _ => None,
        };
        if !strict {
            if global.is_some() {
                for &n in &var_like {
                    if self.heap.env(var_env).bindings.contains_key(&n) {
                        let text = self.heap.to_rust_string(n);
                        return Err(self.syntax_error(&format!("Identifier '{text}' has already been declared")));
                    }
                }
            }
            // A var may not hoist past a lexical binding of the same name (step 3.d).
            let mut this_env = self.heap.env(lex_env).outer;
            while let Some(e) = this_env {
                if e == var_env {
                    break;
                }
                let data = self.heap.env(e);
                // B.3.4: a catch clause's plain parameter does not stop the eval's vars.
                if !matches!(data.kind, EnvKind::Object { .. }) && !data.catch {
                    for &n in &var_like {
                        if data.bindings.contains_key(&n) {
                            let text = self.heap.to_rust_string(n);
                            return Err(self.syntax_error(&format!("Identifier '{text}' has already been declared")));
                        }
                    }
                }
                this_env = data.outer;
            }
        }
        let mut declared_functions: Vec<(StrRef, u32)> = Vec::new();
        for &(n, idx) in d.functions.iter().rev() {
            if declared_functions.iter().any(|f| f.0 == n) {
                continue;
            }
            if let Some(g) = global {
                let key = PropertyKey::String(n);
                let ok = match self.get_own_property(g, key)? {
                    None => self.is_extensible(g)?,
                    Some(p) => p.configurable == Some(true) || (p.is_data() && p.writable == Some(true) && p.enumerable == Some(true)),
                };
                if !ok {
                    let text = self.heap.to_rust_string(n);
                    return Err(self.type_error(&format!("Cannot declare global function '{text}'")));
                }
            }
            declared_functions.push((n, idx));
        }
        let mut declared_vars = Vec::new();
        for &n in &d.vars {
            if declared_functions.iter().any(|f| f.0 == n) || declared_vars.contains(&n) {
                continue;
            }
            if let Some(g) = global {
                let key = PropertyKey::String(n);
                let ok = self.get_own_property(g, key)?.is_some() || self.is_extensible(g)?;
                if !ok {
                    let text = self.heap.to_rust_string(n);
                    return Err(self.type_error(&format!("Cannot declare global variable '{text}'")));
                }
            }
            declared_vars.push(n);
        }
        // B.3.2.3: a block function's name gets a var binding unless a lexical binding between the
        // eval and its var environment has it (or, at the global, a lexical one of the global or
        // the global object refuses it); then its evaluation sets nothing.
        let mut skipped = Vec::new();
        if !strict {
            for &n in &d.annex_b_functions {
                let mut exists = false;
                let mut this_env = self.heap.env(lex_env).outer;
                while let Some(e) = this_env {
                    if e == var_env {
                        break;
                    }
                    let data = self.heap.env(e);
                    if !matches!(data.kind, EnvKind::Object { .. }) && data.bindings.contains_key(&n) {
                        exists = true;
                        break;
                    }
                    this_env = data.outer;
                }
                let definable = !exists
                    && match global {
                        Some(g) => {
                            let key = PropertyKey::String(n);
                            !self.heap.env(var_env).bindings.contains_key(&n)
                                && (self.get_own_property(g, key)?.is_some() || self.is_extensible(g)?)
                        }
                        None => true,
                    };
                if !definable {
                    skipped.push(n);
                    continue;
                }
                if declared_functions.iter().any(|f| f.0 == n) || declared_vars.contains(&n) {
                    continue;
                }
                match global {
                    Some(g) => {
                        // CreateGlobalVarBinding (9.1.1.4.17), D = true.
                        let key = PropertyKey::String(n);
                        if !self.has_own_property(g, key)? && self.is_extensible(g)? {
                            self.define_property_or_throw(g, key, PropertyDescriptor::data(Value::Undefined, true, true, true))?;
                        }
                        self.add_global_var_name(var_env, n);
                    }
                    None => {
                        if !self.heap.env(var_env).bindings.contains_key(&n) {
                            self.env_create_mutable(var_env, n, true);
                            self.env_initialize(var_env, n, Value::Undefined)?;
                        }
                    }
                }
            }
        }
        *code.annex_b_skipped.lock().unwrap_or_else(|e| e.into_inner()) = skipped;
        for &(n, is_const) in &d.lexicals {
            if is_const {
                self.env_create_immutable(lex_env, n, true);
            } else {
                self.env_create_mutable(lex_env, n, false);
            }
        }
        for &(n, idx) in declared_functions.iter().rev() {
            let f = self.make_function(code.functions[idx as usize].clone(), lex_env);
            match global {
                Some(g) => {
                    // CreateGlobalFunctionBinding (9.1.1.4.18), D = true.
                    let key = PropertyKey::String(n);
                    let desc = match self.get_own_property(g, key)? {
                        Some(p) if p.configurable != Some(true) => PropertyDescriptor { value: Some(Value::Object(f)), ..Default::default() },
                        _ => PropertyDescriptor::data(Value::Object(f), true, true, true),
                    };
                    self.define_property_or_throw(g, key, desc)?;
                    self.set_prop(g, key, Value::Object(f), false)?;
                    self.add_global_var_name(var_env, n);
                }
                None => {
                    if self.heap.env(var_env).bindings.contains_key(&n) {
                        self.env_set_mutable(var_env, n, Value::Object(f), false)?;
                    } else {
                        self.env_create_mutable(var_env, n, true);
                        self.env_initialize(var_env, n, Value::Object(f))?;
                    }
                }
            }
        }
        for n in declared_vars {
            match global {
                Some(g) => {
                    // CreateGlobalVarBinding (9.1.1.4.17), D = true.
                    let key = PropertyKey::String(n);
                    if !self.has_own_property(g, key)? && self.is_extensible(g)? {
                        self.define_property_or_throw(g, key, PropertyDescriptor::data(Value::Undefined, true, true, true))?;
                    }
                    self.add_global_var_name(var_env, n);
                }
                None => {
                    if !self.heap.env(var_env).bindings.contains_key(&n) {
                        self.env_create_mutable(var_env, n, true);
                        self.env_initialize(var_env, n, Value::Undefined)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn add_global_var_name(&mut self, env: EnvRef, n: StrRef) {
        if let EnvKind::Global { var_names, .. } = &mut self.heap.env_mut(env).kind {
            if !var_names.contains(&n) {
                var_names.push(n);
            }
        }
    }

    pub fn syntax_error(&mut self, message: &str) -> Value {
        self.new_error(self.intrinsics.syntax_error_prototype, message)
    }

    // ------------------------------------------------------------------ functions

    /// OrdinaryFunctionCreate + SetFunctionName + MakeConstructor (10.2.3, 10.2.9, 10.2.5) for
    /// compiled code closing over `env`.
    pub(crate) fn make_function(&mut self, code: Arc<Code>, env: EnvRef) -> ObjRef {
        let this_mode = match code.kind {
            CodeKind::Arrow => ThisMode::Lexical,
            _ if code.strict => ThisMode::Strict,
            _ => ThisMode::Global,
        };
        let constructible = matches!(code.kind, CodeKind::Normal | CodeKind::ClassConstructor { .. })
            && !code.is_async
            && !code.is_generator;
        let length = code.length;
        let name = code.name.unwrap_or(self.names.empty);
        let (strict_code, kind) = (code.strict, code.kind);
        let generator = code.is_generator && !code.is_async;
        let async_generator = code.is_generator && code.is_async;
        let fproto = if generator {
            self.intrinsics.generator_function_prototype
        } else if async_generator {
            self.intrinsics.async_generator_function_prototype
        } else if code.is_async && !code.is_generator {
            self.intrinsics.async_function_prototype
        } else {
            self.intrinsics.function_prototype
        };
        let f = self.new_object_of(
            Some(fproto),
            ObjectKind::Function(JsFunction {
                code,
                env,
                this_mode,
                home_object: None,
                constructible,
                fields: Vec::new(),
                private_methods: Vec::new(),
                statics: Vec::new(),
            }),
        );
        let attrs = Attrs::data(false, false, true);
        let (kl, kn) = (self.names.length, self.names.name);
        self.heap.own_put(f, kl, attrs, PropValue::Data(Value::Number(length as f64)));
        self.heap.own_put(f, kn, attrs, PropValue::Data(Value::String(name)));
        if generator || async_generator {
            // 15.5.3, 15.6.3: a generator function's "prototype", inheriting %GeneratorPrototype%
            // (%AsyncGeneratorPrototype% for an async one).
            let gp = if generator { self.intrinsics.generator_prototype } else { self.intrinsics.async_generator_prototype };
            let proto = self.new_object(Some(gp));
            let kp = self.names.prototype;
            self.heap.own_put(f, kp, Attrs::data(true, false, false), PropValue::Data(Value::Object(proto)));
        }
        if constructible && !strict_code && matches!(kind, CodeKind::Normal) {
            // A sloppy function's own "caller" and "arguments" (allowed by 17.1, as engines
            // have them): undefined, fixed, so they shadow %Function.prototype%'s throwers.
            let fixed = Attrs::data(false, false, false);
            let (kc, ka) = (self.names.caller, self.names.arguments);
            self.heap.own_put(f, kc, fixed, PropValue::Data(Value::Undefined));
            self.heap.own_put(f, ka, fixed, PropValue::Data(Value::Undefined));
        }
        if constructible {
            let proto = self.new_plain_object();
            let kc = self.names.constructor;
            self.heap.own_put(proto, kc, Attrs::data(true, false, true), PropValue::Data(Value::Object(f)));
            let kp = self.names.prototype;
            self.heap.own_put(f, kp, Attrs::data(true, false, false), PropValue::Data(Value::Object(proto)));
        }
        f
    }

    /// Pushes a frame for an ECMAScript function: PrepareForOrdinaryCall, OrdinaryCallBindThis,
    /// and the parameter part of FunctionDeclarationInstantiation.
    fn enter_function(
        &mut self,
        f: ObjRef,
        this: Value,
        args: Vec<Value>,
        new_target: Value,
        construct_this: Option<ObjRef>,
    ) -> JsResult<()> {
        // The callee's realm runs from here (10.2.1.1 PrepareForOrdinaryCall): its errors, its
        // arguments object, and the global object a sloppy `this` becomes are of it.
        let back = self.enter_realm_of(f);
        match self.enter_function_in_realm(f, this, args, new_target, construct_this) {
            Ok(()) => {
                self.frame_mut().prev_realm = if back != self.current_realm() { back } else { NO_REALM };
                Ok(())
            }
            Err(e) => {
                self.switch_realm(back);
                Err(e)
            }
        }
    }

    fn enter_function_in_realm(
        &mut self,
        f: ObjRef,
        this: Value,
        args: Vec<Value>,
        new_target: Value,
        construct_this: Option<ObjRef>,
    ) -> JsResult<()> {
        if self.vm.frames.len() >= MAX_FRAMES {
            return Err(self.range_error("Maximum call stack size exceeded"));
        }
        let (code, closure_env, this_mode, home) = match &self.heap.obj(f).kind {
            ObjectKind::Function(j) => (j.code.clone(), j.env, j.this_mode, j.home_object),
            _ => unreachable!(),
        };
        if matches!(code.kind, CodeKind::ClassConstructor { .. }) && construct_this.is_none() && new_target.is_undefined() {
            return Err(self.type_error("Class constructor cannot be invoked without 'new'"));
        }
        let derived = matches!(code.kind, CodeKind::ClassConstructor { derived: true });
        let this_state = match this_mode {
            ThisMode::Lexical => ThisState::Lexical,
            _ if derived => ThisState::Uninitialized,
            _ if construct_this.is_some() => ThisState::Initialized(Value::Object(construct_this.unwrap())),
            ThisMode::Strict => ThisState::Initialized(this),
            ThisMode::Global => match this {
                // OrdinaryCallBindThis (10.2.1.2) step 6.a: the global environment's [[GlobalThisValue]],
                // which a host may have set apart from the global object.
                Value::Undefined | Value::Null => ThisState::Initialized(self.resolve_this(self.vm.realm.global_env)?),
                Value::Object(_) => ThisState::Initialized(this),
                other => ThisState::Initialized(Value::Object(self.to_object(other)?)),
            },
        };
        let callee_env = self.heap.alloc_env(
            Some(closure_env),
            EnvKind::Function { this: this_state, function: f, new_target, home_object: home },
        );
        let d = &code.decls;
        // 10.2.11 step 20: with expressions in sloppy parameters, the parameters get a scope of
        // their own, so a direct eval in them declares its vars outside it (and may not
        // redeclare a parameter or `arguments`, 19.2.1.3 step 3.d).
        let env = if d.has_parameter_expressions && !code.strict {
            self.heap.alloc_env(Some(callee_env), EnvKind::Declarative)
        } else {
            callee_env
        };
        // Parameters (10.2.11 steps 20-26).
        for &p in &d.params {
            if !self.heap.env(env).bindings.contains_key(&p) {
                self.env_create_mutable(env, p, false);
                if d.simple_params {
                    self.env_initialize(env, p, Value::Undefined)?;
                }
            }
        }
        if d.needs_arguments {
            // Strict code and non-simple parameter lists get the unmapped object (10.2.11 step 22);
            // a sloppy function with simple parameters the mapped one (10.4.4.7).
            let ao = if code.strict || !d.simple_params {
                self.create_unmapped_arguments(f, &args, true)
            } else {
                let o = self.create_unmapped_arguments(f, &args, false);
                // Each index below both counts maps to its parameter; of two parameters with one
                // name, the later one (10.4.4.7 step 17, from the last index down).
                let n = d.params.len().min(args.len());
                let mut names: Vec<Option<crate::runtime::gc::StrRef>> = vec![None; n];
                for i in (0..n).rev() {
                    let p = d.params[i];
                    if !names.contains(&Some(p)) {
                        names[i] = Some(p);
                    }
                }
                if names.iter().any(|x| x.is_some()) {
                    let map = crate::runtime::object::ParameterMap { env, names };
                    self.heap.obj_mut(o).kind = ObjectKind::Arguments(Some(Box::new(map)));
                }
                o
            };
            let n = self.heap.intern_str("arguments");
            if code.strict {
                self.env_create_immutable(env, n, false);
            } else {
                self.env_create_mutable(env, n, false);
            }
            self.env_initialize(env, n, Value::Object(ao))?;
        }
        if d.simple_params {
            for (i, &p) in d.params.iter().enumerate() {
                let v = args.get(i).copied().unwrap_or(Value::Undefined);
                self.heap.env_mut(env).bindings.get_mut(&p).unwrap().value = Some(v);
            }
        }
        let base = self.vm.stack.len();
        self.push_frame(Frame {
            code,
            pc: 0,
            base,
            env,
            var_env: callee_env,
            scopes: 0,
            function: Some(f),
            args,
            completion: Value::Undefined,
            construct_this,
            generator: None,
            prev_realm: NO_REALM,
        });
        Ok(())
    }

    /// CreateUnmappedArgumentsObject (10.4.4.6). (The mapped object of sloppy functions with
    /// simple parameters is step 5 of docs/j2.md.)
    fn create_unmapped_arguments(&mut self, f: ObjRef, args: &[Value], strict: bool) -> ObjRef {
        let o = self.new_object_of(Some(self.intrinsics.object_prototype), ObjectKind::Arguments(None));
        let kl = self.names.length;
        self.heap.own_put(o, kl, Attrs::data(true, false, true), PropValue::Data(Value::Number(args.len() as f64)));
        for (i, v) in args.iter().enumerate() {
            self.heap.own_put(o, PropertyKey::Index(i as u32), Attrs::DEFAULT, PropValue::Data(*v));
        }
        let it = PropertyKey::Symbol(self.symbols.iterator);
        let values = self.intrinsics.array_values;
        self.heap.own_put(o, it, Attrs::data(true, false, true), PropValue::Data(Value::Object(values)));
        let callee = self.heap.key("callee");
        if strict {
            let thrower = self.vm_throw_type_error();
            self.heap.own_put(
                o,
                callee,
                Attrs::accessor(false, false),
                PropValue::Accessor { get: Some(thrower), set: Some(thrower) },
            );
        } else {
            self.heap.own_put(o, callee, Attrs::data(true, false, true), PropValue::Data(Value::Object(f)));
        }
        o
    }

    /// %ThrowTypeError% (10.2.4.1).
    fn vm_throw_type_error(&mut self) -> ObjRef {
        self.intrinsics.throw_type_error
    }

    /// The rest of FunctionDeclarationInstantiation (10.2.11 steps 27-36), at `BodyStart`.
    fn body_start(&mut self) -> JsResult<()> {
        let code = self.frame().code.clone();
        let env = self.frame().env;
        let d = &code.decls;
        let args_name = self.heap.intern_str("arguments");
        let var_env = if !d.has_parameter_expressions {
            for &n in d.vars.iter().chain(d.functions.iter().map(|f| &f.0)) {
                if !self.heap.env(env).bindings.contains_key(&n) {
                    self.env_create_mutable(env, n, false);
                    self.env_initialize(env, n, Value::Undefined)?;
                }
            }
            env
        } else {
            let var_env = self.heap.alloc_env(Some(env), EnvKind::Declarative);
            for &n in d.vars.iter().chain(d.functions.iter().map(|f| &f.0)) {
                if self.heap.env(var_env).bindings.contains_key(&n) {
                    continue;
                }
                self.env_create_mutable(var_env, n, false);
                let initial = if d.params.contains(&n) || (n == args_name && d.needs_arguments) {
                    self.env_get_value(env, n, false)?
                } else {
                    Value::Undefined
                };
                self.env_initialize(var_env, n, initial)?;
            }
            var_env
        };
        // B.3.2.1: a block function's name gets a var binding (undefined until it is evaluated)
        // unless a var, a parameter or "arguments" has it.
        for &n in &d.annex_b_functions {
            if n != args_name && !self.heap.env(var_env).bindings.contains_key(&n) {
                self.env_create_mutable(var_env, n, false);
                self.env_initialize(var_env, n, Value::Undefined)?;
            }
        }
        let lex_env = if code.strict { var_env } else { self.heap.alloc_env(Some(var_env), EnvKind::Declarative) };
        for &(n, is_const) in &d.lexicals {
            if is_const {
                self.env_create_immutable(lex_env, n, true);
            } else {
                self.env_create_mutable(lex_env, n, false);
            }
        }
        for &(n, idx) in &d.functions {
            let fo = self.make_function(code.functions[idx as usize].clone(), lex_env);
            self.env_set_mutable(var_env, n, Value::Object(fo), false)?;
        }
        let fr = self.frame_mut();
        fr.env = lex_env;
        fr.var_env = var_env;
        fr.scopes = 0;
        Ok(())
    }

    /// A RangeError when nested runs have used the stack the host allows (`max_stack_bytes`).
    pub(crate) fn check_native_stack(&mut self) -> JsResult<()> {
        if self.vm.stack_base != 0
            && super::compile::stack_addr().abs_diff(self.vm.stack_base) > self.vm.max_stack_bytes
        {
            return Err(self.range_error("Maximum call stack size exceeded"));
        }
        Ok(())
    }

    /// [[Call]] of an ECMAScript function from Rust: a nested run of the loop.
    pub(crate) fn call_function(&mut self, f: ObjRef, this: Value, args: &[Value]) -> JsResult<Value> {
        self.check_native_stack()?;
        let base = self.vm.frames.len();
        self.enter_function(f, this, args.to_vec(), Value::Undefined, None)?;
        self.run(base)
    }

    /// [[Construct]] of an ECMAScript function from Rust.
    pub(crate) fn construct_function(&mut self, f: ObjRef, args: &[Value], new_target: ObjRef) -> JsResult<Value> {
        self.check_native_stack()?;
        let base = self.vm.frames.len();
        let this = self.construct_this_for(f, new_target)?;
        self.enter_function(f, Value::Undefined, args.to_vec(), Value::Object(new_target), this)?;
        self.run(base)
    }

    /// The `this` [[Construct]] makes before the body (10.2.2 steps 3-6): none for a derived
    /// constructor; for a base one, the object, with the class's fields defined on it.
    fn construct_this_for(&mut self, f: ObjRef, new_target: ObjRef) -> JsResult<Option<ObjRef>> {
        if let ObjectKind::Function(j) = &self.heap.obj(f).kind {
            if matches!(j.code.kind, CodeKind::ClassConstructor { derived: true }) {
                return Ok(None);
            }
        }
        let this = self.ordinary_create_from_constructor(new_target)?;
        self.initialize_instance_elements(this, f)?;
        Ok(Some(this))
    }

    /// InitializeInstanceElements (7.3.34): the private methods, then the fields in order.
    fn initialize_instance_elements(&mut self, o: ObjRef, f: ObjRef) -> JsResult<()> {
        let (n, methods) = match &self.heap.obj(f).kind {
            ObjectKind::Function(j) => (j.fields.len(), j.private_methods.clone()),
            _ => (0, Vec::new()),
        };
        for (s, e) in methods {
            self.private_add(o, s, e)?;
        }
        for i in 0..n {
            let (k, init, private) = match &self.heap.obj(f).kind {
                ObjectKind::Function(j) => j.fields[i],
                _ => unreachable!(),
            };
            let v = match init {
                Some(init) => {
                    let kv = self.heap.key_to_value(k);
                    self.call(Value::Object(init), Value::Object(o), &[kv])?
                }
                None => Value::Undefined,
            };
            match (private, k) {
                (true, PropertyKey::Symbol(s)) => self.private_add(o, s, PrivateElement::Field(v))?,
                _ => self.create_data_property_or_throw(o, k, v)?,
            }
        }
        Ok(())
    }

    fn private_find(&self, o: ObjRef, s: SymRef) -> Option<PrivateElement> {
        self.heap.obj(o).private.as_ref()?.iter().find(|(n, _)| *n == s).map(|(_, e)| *e)
    }

    /// PrivateFieldAdd / PrivateMethodOrAccessorAdd (7.3.31-32): a TypeError when O has it already.
    fn private_add(&mut self, o: ObjRef, s: SymRef, e: PrivateElement) -> JsResult<()> {
        if self.private_find(o, s).is_some() {
            let name = self.private_desc(s);
            return Err(self.type_error(&format!("Cannot initialize {name} twice on the same object")));
        }
        self.heap.obj_mut(o).private.get_or_insert_with(Default::default).push((s, e));
        Ok(())
    }

    fn private_desc(&mut self, s: SymRef) -> String {
        match self.heap.symbol(s).description {
            Some(d) => self.heap.to_rust_string(d),
            None => String::new(),
        }
    }

    /// PrivateGet (7.3.33).
    fn private_get(&mut self, o: Value, s: SymRef) -> JsResult<Value> {
        let found = match o {
            Value::Object(ob) => self.private_find(ob, s),
            _ => None,
        };
        match found {
            None => {
                let name = self.private_desc(s);
                Err(self.type_error(&format!("Cannot read private member {name} from an object whose class did not declare it")))
            }
            Some(PrivateElement::Field(v)) => Ok(v),
            Some(PrivateElement::Method(m)) => Ok(Value::Object(m)),
            Some(PrivateElement::Accessor { get: Some(g), .. }) => self.call(Value::Object(g), o, &[]),
            Some(PrivateElement::Accessor { get: None, .. }) => {
                let name = self.private_desc(s);
                Err(self.type_error(&format!("'{name}' was defined without a getter")))
            }
        }
    }

    /// PrivateSet (7.3.34).
    fn private_set(&mut self, o: Value, s: SymRef, v: Value) -> JsResult<()> {
        let ob = match o {
            Value::Object(ob) => Some(ob),
            _ => None,
        };
        let found = ob.and_then(|ob| self.private_find(ob, s));
        let name = self.private_desc(s);
        match found {
            None => Err(self.type_error(&format!("Cannot write private member {name} to an object whose class did not declare it"))),
            Some(PrivateElement::Field(_)) => {
                let ob = ob.unwrap();
                if let Some(list) = self.heap.obj_mut(ob).private.as_mut() {
                    if let Some(e) = list.iter_mut().find(|(n, _)| *n == s) {
                        e.1 = PrivateElement::Field(v);
                    }
                }
                Ok(())
            }
            Some(PrivateElement::Method(_)) => Err(self.type_error(&format!("Private method {name} is not writable"))),
            Some(PrivateElement::Accessor { set: Some(st), .. }) => {
                self.call(Value::Object(st), o, &[v])?;
                Ok(())
            }
            Some(PrivateElement::Accessor { set: None, .. }) => Err(self.type_error(&format!("'{name}' was defined without a setter"))),
        }
    }

    /// The Private Name `#x` names here: the nearest declarative scope that has it (object
    /// scopes, `with` and the global object, never hold one).
    fn resolve_private(&mut self, i: u32) -> JsResult<SymRef> {
        let n = self.kname(i);
        let mut e = Some(self.frame().env);
        while let Some(env) = e {
            let d = self.heap.env(env);
            if !matches!(d.kind, EnvKind::Object { .. }) {
                if let Some(Binding { value: Some(Value::Symbol(s)), .. }) = d.bindings.get(&n) {
                    return Ok(*s);
                }
            }
            e = d.outer;
        }
        Err(self.syntax_error("a private name is not declared in an enclosing class"))
    }

    /// Adds a private method or accessor to a list, a getter and a setter of one name together.
    fn merge_private(list: &mut Vec<(SymRef, PrivateElement)>, s: SymRef, e: PrivateElement) {
        if let PrivateElement::Accessor { get, set } = e {
            if let Some((_, PrivateElement::Accessor { get: g, set: st })) = list.iter_mut().find(|(n, _)| *n == s) {
                if get.is_some() {
                    *g = get;
                }
                if set.is_some() {
                    *st = set;
                }
                return;
            }
        }
        list.push((s, e));
    }

    /// OrdinaryCreateFromConstructor (10.1.13) with %Object.prototype% as the fallback.
    fn ordinary_create_from_constructor(&mut self, new_target: ObjRef) -> JsResult<ObjRef> {
        let op = self.intrinsics.object_prototype;
        let proto = crate::builtins::array::proto_from_ctor(self, Some(new_target), op)?;
        Ok(self.new_object(Some(proto)))
    }

    // ------------------------------------------------------------------ the loop

    /// Runs until the frame at depth `base` returns (its value) or throws past it. With frames
    /// below (`base > 0`) Rust code called from a script waits on this run, holding values
    /// in its locals: nothing made before it may be freed until it ends (`Heap::enter_nested`).
    /// So is a run that a built-in called from Rust starts (`native_depth` counts each call
    /// that came through `Agent::call`: two or more is a built-in below). A run the host or
    /// the job queue starts on an empty stack is not nested: they root what they keep.
    pub(crate) fn run(&mut self, base: usize) -> JsResult<Value> {
        if base == 0 && self.native_depth < 2 {
            return self.run_loop(base);
        }
        self.heap.enter_nested();
        let r = self.run_loop(base);
        self.heap.leave_nested();
        r
    }

    fn run_loop(&mut self, base: usize) -> JsResult<Value> {
        loop {
            match self.exec(base) {
                Ok(v) => return Ok(v),
                Err(e) => {
                    if let Some(v) = self.unwind(e, base)? {
                        return Ok(v);
                    }
                }
            }
        }
    }

    /// Finds the handler for a throw: in the top frame, or by popping frames down to `base`.
    fn unwind(&mut self, e: Value, base: usize) -> JsResult<Option<Value>> {
        while self.vm.frames.len() > base {
            let fr = self.vm.frames.last().unwrap();
            let pc = fr.pc.saturating_sub(1) as u32;
            let handler = if self.vm.aborting {
                None
            } else {
                fr.code.handlers.iter().find(|h| h.start <= pc && pc < h.end).copied()
            };
            if let Some(h) = handler {
                let base_sp = fr.base;
                for _ in h.scopes..fr.scopes {
                    let env = self.frame().env;
                    let outer = self.heap.env(env).outer.unwrap();
                    self.frame_mut().env = outer;
                }
                let fr = self.frame_mut();
                fr.scopes = h.scopes;
                fr.pc = h.handler as usize;
                let _ = self.close_records_above(base_sp + h.stack as usize, false);
                self.vm.stack.truncate(base_sp + h.stack as usize);
                if h.finally {
                    self.push(Value::Number(K_THROW));
                }
                self.push(e);
                return Ok(None);
            }
            let fb = self.frame().base;
            let _ = self.close_records_above(fb, false);
            let fr = self.pop_frame();
            self.vm.stack.truncate(fr.base);
            if let Some(g) = self.async_gen_of(&fr) {
                if !self.vm.aborting {
                    self.async_gen_set_state(g, GenState::Completed);
                    self.async_gen_complete_step(g, Err(e), true);
                    self.async_gen_drain_queue(g);
                    if self.vm.frames.len() == base {
                        return Ok(Some(Value::Undefined));
                    }
                    self.push(Value::Undefined);
                    return Ok(None);
                }
            }
            // An async function's body throws: its promise is rejected and is what the call
            // gives (27.7.5.2 step 4.f), unless the run is being stopped.
            if let Some(p) = self.async_promise_of(&fr) {
                if !self.vm.aborting {
                    self.async_done(fr.generator.unwrap());
                    self.reject_promise(p, e);
                    if self.vm.frames.len() == base {
                        return Ok(Some(Value::Object(p)));
                    }
                    self.push(Value::Object(p));
                    return Ok(None);
                }
            }
        }
        Err(e)
    }

    /// Returns from the top frame with `v`; `Some(result)` when that was the frame at `base`.
    fn do_return(&mut self, v: Value, base: usize) -> JsResult<Option<Value>> {
        let fb = self.frame().base;
        self.close_records_above(fb, true)?;
        let derived_env = match self.frame().code.kind {
            CodeKind::ClassConstructor { derived: true } => Some(self.this_environment(self.frame().env)),
            _ => None,
        };
        let fr = self.pop_frame();
        self.vm.stack.truncate(fr.base);
        if let Some(g) = self.async_gen_of(&fr) {
            // The body of an async generator returns (27.6.3.2 AsyncGeneratorStart step 4).
            self.async_gen_set_state(g, GenState::Completed);
            self.async_gen_complete_step(g, Ok(v), true);
            self.async_gen_drain_queue(g);
            if self.vm.frames.len() == base {
                return Ok(Some(Value::Undefined));
            }
            self.push(Value::Undefined);
            return Ok(None);
        }
        if let Some(p) = self.async_promise_of(&fr) {
            // The body of an async function returns: its promise is resolved (27.7.5.2 4.e).
            self.async_done(fr.generator.unwrap());
            self.resolve_promise(p, v);
            if self.vm.frames.len() == base {
                return Ok(Some(Value::Object(p)));
            }
            self.push(Value::Object(p));
            return Ok(None);
        }
        let result = match (fr.construct_this, derived_env) {
            (Some(t), _) if !matches!(v, Value::Object(_)) => Value::Object(t),
            // [[Construct]] of a derived constructor (10.2.2 steps 9-12): out of the frame.
            (_, Some(env)) if !matches!(v, Value::Object(_)) => {
                if !v.is_undefined() {
                    return Err(self.type_error("Derived constructors may only return object or undefined"));
                }
                self.resolve_this(env)?
            }
            _ => v,
        };
        if self.vm.frames.len() == base {
            return Ok(Some(result));
        }
        self.push(result);
        Ok(None)
    }

    /// Saves the top frame (and its operand stack) into generator `g` and returns `v` to the
    /// frame below, as a return would: `Some` when that leaves the run at `base`. `raw`: `v`
    /// is an inner iterator's result, given out as it is (yield*).
    fn suspend(&mut self, g: ObjRef, state: GenState, v: Value, raw: bool, base: usize) -> Option<Value> {
        let mut fr = self.pop_frame();
        let saved = self.vm.stack.split_off(fr.base);
        fr.generator = None;
        if let ObjectKind::Generator(gen) = &mut self.heap.obj_mut(g).kind {
            gen.state = state;
            gen.raw = raw;
            gen.frame = Some(Box::new(fr));
            gen.stack = saved;
        }
        if self.vm.frames.len() == base {
            return Some(v);
        }
        self.push(v);
        None
    }

    /// The promise of the async function whose body `fr` ran.
    fn async_promise_of(&self, fr: &Frame) -> Option<ObjRef> {
        let g = fr.generator?;
        match &self.heap.obj(g).kind {
            ObjectKind::Generator(gen) => gen.promise,
            _ => None,
        }
    }

    fn async_done(&mut self, g: ObjRef) {
        if let ObjectKind::Generator(gen) = &mut self.heap.obj_mut(g).kind {
            gen.state = GenState::Completed;
            gen.frame = None;
            gen.stack = Vec::new();
        }
    }

    /// The await's promise settled (a job): the async function's body runs on from there, with
    /// the value, or the reason thrown at the await.
    pub(crate) fn async_resume(&mut self, g: ObjRef, v: Value, kind: u8) {
        let taken = match &mut self.heap.obj_mut(g).kind {
            ObjectKind::Generator(gen) if gen.state == GenState::Awaiting => {
                gen.state = GenState::Executing;
                gen.frame.take().map(|f| (f, std::mem::take(&mut gen.stack)))
            }
            _ => None,
        };
        let Some((mut fr, saved)) = taken else { return };
        let base = self.vm.frames.len();
        fr.base = self.vm.stack.len();
        fr.generator = Some(g);
        self.vm.stack.extend(saved);
        self.push_frame(*fr);
        self.push(v);
        self.push(Value::Number(kind as f64));
        // The promise holds the outcome; an abort leaves it pending.
        let _ = self.run(base);
    }

    /// GetTemplateObject (13.2.8.4): the site's frozen array of cooked strings with its frozen
    /// `raw`, made once per site of the running code.
    fn template_object(&mut self, site: u32) -> JsResult<ObjRef> {
        let code = self.frame().code.clone();
        if let Some(&(_, o)) = code.template_objects.lock().unwrap().iter().find(|e| e.0 == site) {
            return Ok(o);
        }
        let parts = &code.templates[site as usize];
        let n = parts.len() as f64;
        let t = self.array_create(n, None)?;
        let raw = self.array_create(n, None)?;
        for (i, &(cooked, r)) in parts.iter().enumerate() {
            let c = cooked.map_or(Value::Undefined, |c| code.consts[c as usize]);
            self.create_data_property_or_throw(t, PropertyKey::Index(i as u32), c)?;
            self.create_data_property_or_throw(raw, PropertyKey::Index(i as u32), code.consts[r as usize])?;
        }
        self.set_integrity_level(raw, true)?;
        let kr = self.heap.key("raw");
        self.heap.own_put(t, kr, Attrs::data(false, false, false), PropValue::Data(Value::Object(raw)));
        self.set_integrity_level(t, true)?;
        code.template_objects.lock().unwrap().push((site, t));
        Ok(t)
    }

    /// A record's iterator and next method, marked done: an abrupt completion from here on
    /// does not close it, until a value comes (or for good, in yield*).
    fn record_take(&mut self, rec: ObjRef) -> (Value, Value) {
        match &mut self.heap.obj_mut(rec).kind {
            ObjectKind::IterRecord(r) => {
                r.done = true;
                (r.iterator, r.next)
            }
            _ => unreachable!("not an iterator record"),
        }
    }

    pub(crate) fn is_async_gen(&self, g: ObjRef) -> bool {
        matches!(&self.heap.obj(g).kind, ObjectKind::Generator(gen) if gen.async_gen)
    }

    fn async_gen_of(&self, fr: &Frame) -> Option<ObjRef> {
        fr.generator.filter(|g| self.is_async_gen(*g))
    }

    fn async_gen_state(&self, g: ObjRef) -> GenState {
        match &self.heap.obj(g).kind {
            ObjectKind::Generator(gen) => gen.state,
            _ => GenState::Completed,
        }
    }

    fn async_gen_set_state(&mut self, g: ObjRef, s: GenState) {
        if let ObjectKind::Generator(gen) = &mut self.heap.obj_mut(g).kind {
            gen.state = s;
            if s == GenState::Completed {
                gen.frame = None;
                gen.stack = Vec::new();
            }
        }
    }

    /// AsyncGeneratorCompleteStep (27.6.3.4): the request at the head is settled.
    pub(crate) fn async_gen_complete_step(&mut self, g: ObjRef, r: Result<Value, Value>, done: bool) {
        let head = match &mut self.heap.obj_mut(g).kind {
            ObjectKind::Generator(gen) => gen.queue.pop_front(),
            _ => None,
        };
        let Some((_, _, p)) = head else { return };
        match r {
            Err(e) => self.reject_promise(p, e),
            Ok(v) => {
                let it = self.iter_result(v, done);
                self.resolve_promise(p, it);
            }
        }
    }

    /// AsyncGeneratorDrainQueue (27.6.3.10), on a completed generator.
    pub(crate) fn async_gen_drain_queue(&mut self, g: ObjRef) {
        loop {
            let head = match &self.heap.obj(g).kind {
                ObjectKind::Generator(gen) => gen.queue.front().map(|r| (r.0, r.1)),
                _ => None,
            };
            match head {
                None => return,
                Some((RESUME_RETURN, _)) => {
                    self.async_gen_set_state(g, GenState::AwaitingReturn);
                    self.async_gen_await_return(g);
                    return;
                }
                Some((RESUME_THROW, e)) => self.async_gen_complete_step(g, Err(e), true),
                Some(_) => self.async_gen_complete_step(g, Ok(Value::Undefined), true),
            }
        }
    }

    /// AsyncGeneratorAwaitReturn (27.6.3.9): the return request's value is awaited.
    fn async_gen_await_return(&mut self, g: ObjRef) {
        let value = match &self.heap.obj(g).kind {
            ObjectKind::Generator(gen) => gen.queue.front().map_or(Value::Undefined, |r| r.1),
            _ => Value::Undefined,
        };
        match self.promise_resolve_intrinsic(value) {
            Err(e) => {
                self.async_gen_set_state(g, GenState::Completed);
                self.async_gen_complete_step(g, Err(e), true);
                self.async_gen_drain_queue(g);
            }
            Ok(p) => {
                use crate::builtins::promise::ReactionHandler;
                self.perform_promise_then(p, ReactionHandler::AsyncGenReturn(g), ReactionHandler::AsyncGenReturn(g), None);
            }
        }
    }

    /// The awaited return value settled (a job).
    pub(crate) fn async_gen_return_settled(&mut self, g: ObjRef, v: Value, rejected: bool) {
        self.async_gen_set_state(g, GenState::Completed);
        self.async_gen_complete_step(g, if rejected { Err(v) } else { Ok(v) }, true);
        self.async_gen_drain_queue(g);
    }

    /// AsyncGeneratorResume (27.6.3.6): the body runs on with the request at the head.
    fn async_gen_resume(&mut self, g: ObjRef, v: Value, kind: u8) {
        let state = self.async_gen_state(g);
        let taken = match &mut self.heap.obj_mut(g).kind {
            ObjectKind::Generator(gen) => {
                gen.state = GenState::Executing;
                gen.frame.take().map(|f| (f, std::mem::take(&mut gen.stack)))
            }
            _ => None,
        };
        let Some((mut fr, saved)) = taken else { return };
        if self.check_native_stack().is_err() || self.vm.frames.len() >= MAX_FRAMES {
            let e = self.range_error("Maximum call stack size exceeded");
            self.async_gen_set_state(g, GenState::Completed);
            self.async_gen_complete_step(g, Err(e), true);
            self.async_gen_drain_queue(g);
            return;
        }
        let base = self.vm.frames.len();
        fr.base = self.vm.stack.len();
        fr.generator = Some(g);
        self.vm.stack.extend(saved);
        self.push_frame(*fr);
        if state == GenState::SuspendedYield {
            self.push(v);
            self.push(Value::Number(kind as f64));
        }
        let _ = self.run(base);
    }

    /// %AsyncGeneratorPrototype%.next / return / throw (27.6.1.2-4): each gives a promise.
    pub(crate) fn async_generator_request(&mut self, this: Value, v: Value, kind: u8) -> Value {
        let p = self.new_promise(None);
        let g = match this {
            Value::Object(g) if self.is_async_gen(g) => g,
            _ => {
                let e = self.type_error("AsyncGenerator method called on an object that is not an async generator");
                self.reject_promise(p, e);
                return Value::Object(p);
            }
        };
        let mut state = self.async_gen_state(g);
        if kind == RESUME_THROW && state == GenState::SuspendedStart {
            self.async_gen_set_state(g, GenState::Completed);
            state = GenState::Completed;
        }
        if state == GenState::Completed && kind != RESUME_RETURN {
            if kind == RESUME_THROW {
                self.reject_promise(p, v);
            } else {
                let it = self.iter_result(Value::Undefined, true);
                self.resolve_promise(p, it);
            }
            return Value::Object(p);
        }
        if let ObjectKind::Generator(gen) = &mut self.heap.obj_mut(g).kind {
            gen.queue.push_back((kind, v, p));
        }
        match state {
            GenState::SuspendedStart | GenState::Completed if kind == RESUME_RETURN => {
                self.async_gen_set_state(g, GenState::AwaitingReturn);
                self.async_gen_await_return(g);
            }
            GenState::SuspendedStart | GenState::SuspendedYield => self.async_gen_resume(g, v, kind),
            _ => {}
        }
        Value::Object(p)
    }

    /// GeneratorResume and GeneratorResumeAbrupt (27.5.3.3-4): `kind` is next, throw or return.
    pub(crate) fn generator_resume(&mut self, this: Value, v: Value, kind: u8) -> JsResult<Value> {
        let g = match this {
            Value::Object(g) if matches!(&self.heap.obj(g).kind, ObjectKind::Generator(gen) if !gen.async_gen && gen.promise.is_none()) => g,
            _ => return Err(self.type_error("Generator method called on an object that is not a generator")),
        };
        let state = match &self.heap.obj(g).kind {
            ObjectKind::Generator(gen) => gen.state,
            _ => unreachable!(),
        };
        let set_state = |agent: &mut Agent, s: GenState| {
            if let ObjectKind::Generator(gen) = &mut agent.heap.obj_mut(g).kind {
                gen.state = s;
                if s == GenState::Completed {
                    gen.frame = None;
                    gen.stack = Vec::new();
                }
            }
        };
        match state {
            GenState::Executing => return Err(self.type_error("Generator is already running")),
            GenState::SuspendedStart if kind != RESUME_NEXT => set_state(self, GenState::Completed),
            _ => {}
        }
        let state = match &self.heap.obj(g).kind {
            ObjectKind::Generator(gen) => gen.state,
            _ => unreachable!(),
        };
        if state == GenState::Completed {
            return match kind {
                RESUME_NEXT => Ok(self.iter_result(Value::Undefined, true)),
                RESUME_THROW => Err(v),
                _ => Ok(self.iter_result(v, true)),
            };
        }
        self.check_native_stack()?;
        let (mut fr, saved) = match &mut self.heap.obj_mut(g).kind {
            ObjectKind::Generator(gen) => (gen.frame.take().expect("a suspended generator has its frame"), std::mem::take(&mut gen.stack)),
            _ => unreachable!(),
        };
        set_state(self, GenState::Executing);
        if self.vm.frames.len() >= MAX_FRAMES {
            set_state(self, GenState::Completed);
            return Err(self.range_error("Maximum call stack size exceeded"));
        }
        let base = self.vm.frames.len();
        fr.base = self.vm.stack.len();
        fr.generator = Some(g);
        self.vm.stack.extend(saved);
        self.push_frame(*fr);
        if state == GenState::SuspendedYield {
            self.push(v);
            self.push(Value::Number(kind as f64));
        }
        let r = self.run(base);
        let (now, raw) = match &self.heap.obj(g).kind {
            ObjectKind::Generator(gen) => (gen.state, gen.raw),
            _ => unreachable!(),
        };
        match r {
            Ok(v) if now == GenState::SuspendedYield => {
                if raw {
                    Ok(v)
                } else {
                    Ok(self.iter_result(v, false))
                }
            }
            Ok(v) => {
                set_state(self, GenState::Completed);
                Ok(self.iter_result(v, true))
            }
            Err(e) => {
                set_state(self, GenState::Completed);
                Err(e)
            }
        }
    }

    /// One step of `yield*` (14.4.14): the stack holds the inner iterator's record, the value
    /// received and how; an inner result not done is given out as it is, and this op runs
    /// again on the next resume.
    fn yield_star(&mut self, target: u32, base: usize) -> JsResult<Option<Value>> {
        let Value::Number(kind) = self.pop() else { unreachable!() };
        let received = self.pop();
        let Value::Object(rec) = self.peek(0) else { unreachable!() };
        let (iterator, next) = match &mut self.heap.obj_mut(rec).kind {
            ObjectKind::IterRecord(r) => {
                // The inner iterator is never closed by an unwinding throw (only as written here).
                r.done = true;
                (r.iterator, r.next)
            }
            _ => unreachable!(),
        };
        let kind = kind as u8;
        let inner = match kind {
            RESUME_NEXT => self.call(next, iterator, &[received])?,
            RESUME_THROW => {
                let Value::Object(it) = iterator else { unreachable!() };
                let kt = self.heap.key("throw");
                match self.get_method(it, kt, iterator)? {
                    Some(t) => self.call(t, iterator, &[received])?,
                    None => {
                        // No throw: close the inner iterator, then a TypeError (step 7.b.iii).
                        if let ObjectKind::IterRecord(r) = &mut self.heap.obj_mut(rec).kind {
                            r.done = false;
                        }
                        self.iterator_close(rec, true)?;
                        return Err(self.type_error("The iterator does not provide a 'throw' method"));
                    }
                }
            }
            _ => {
                let Value::Object(it) = iterator else { unreachable!() };
                let kr = self.heap.key("return");
                match self.get_method(it, kr, iterator)? {
                    None => {
                        self.pop();
                        self.push(received);
                        self.frame_mut().pc = target as usize;
                        return Ok(None);
                    }
                    Some(r) => self.call(r, iterator, &[received])?,
                }
            }
        };
        let Value::Object(io) = inner else {
            return Err(self.type_error("Iterator result is not an object"));
        };
        let kd = self.heap.key("done");
        let done = self.get_prop(io, kd)?;
        if self.to_boolean(done) {
            let kv = self.heap.key("value");
            let value = self.get_prop(io, kv)?;
            self.pop();
            self.push(value);
            if kind == RESUME_RETURN {
                self.frame_mut().pc = target as usize;
            }
            return Ok(None);
        }
        // Run this op again when resumed: the pc goes back to it.
        self.frame_mut().pc -= 1;
        let g = self.frame().generator.expect("yield* runs in a generator");
        Ok(self.suspend(g, GenState::SuspendedYield, inner, true, base))
    }

    /// Whether the host has asked this agent to stop (VmState::interrupt): then it stops as when
    /// out of steps, no handler catching it.
    pub(crate) fn check_interrupt(&mut self) -> JsResult<()> {
        if self.vm.interrupt.as_ref().is_some_and(|i| i.load(std::sync::atomic::Ordering::Relaxed)) {
            self.vm.aborting = true;
            return Err(self.range_error("the host stopped the script"));
        }
        Ok(())
    }

    /// A step of a long loop inside a built-in: counted against the step budget, and stopped
    /// if what it made has taken the heap far past its limit (no collection runs inside it).
    pub(crate) fn native_step(&mut self) -> JsResult<()> {
        self.check_interrupt()?;
        if let Some(b) = self.vm.step_budget.as_mut() {
            if *b == 0 {
                self.vm.aborting = true;
                return Err(self.range_error("the script ran out of steps"));
            }
            *b -= 1;
        }
        if self.heap.far_past_limit() {
            self.vm.aborting = true;
            return Err(self.range_error("out of memory"));
        }
        Ok(())
    }

    /// A step for the budget, and a safe point for the collector.
    fn safe_point(&mut self) -> JsResult<()> {
        self.check_interrupt()?;
        if let Some(b) = self.vm.step_budget.as_mut() {
            if *b == 0 {
                self.vm.aborting = true;
                return Err(self.range_error("the script ran out of steps"));
            }
            *b -= 1;
        }
        if self.maybe_collect(&[]).is_err() {
            self.vm.aborting = true;
            return Err(self.range_error("out of memory"));
        }
        Ok(())
    }

    fn exec(&mut self, base: usize) -> JsResult<Value> {
        loop {
            let fr = self.vm.frames.last_mut().unwrap();
            let op = fr.code.ops[fr.pc];
            fr.pc += 1;
            match op {
                Op::Pop => {
                    self.pop();
                }
                Op::Dup => {
                    let v = self.peek(0);
                    self.push(v);
                }
                Op::Dup2 => {
                    let (a, b) = (self.peek(1), self.peek(0));
                    self.push(a);
                    self.push(b);
                }
                Op::Swap => {
                    let n = self.vm.stack.len();
                    self.vm.stack.swap(n - 1, n - 2);
                }
                Op::Rot3 => {
                    let c = self.pop();
                    let n = self.vm.stack.len();
                    self.vm.stack.insert(n - 2, c);
                }
                Op::Rot4 => {
                    let d = self.pop();
                    let n = self.vm.stack.len();
                    self.vm.stack.insert(n - 3, d);
                }
                Op::Undefined => self.push(Value::Undefined),
                Op::Null => self.push(Value::Null),
                Op::True => self.push(Value::Bool(true)),
                Op::False => self.push(Value::Bool(false)),
                Op::Num(n) => self.push(Value::Number(n)),
                Op::Const(i) => {
                    let v = self.konst(i);
                    self.push(v);
                }
                Op::Closure(i) => {
                    let code = self.frame().code.functions[i as usize].clone();
                    let env = self.frame().env;
                    let f = self.make_function(code, env);
                    self.push(Value::Object(f));
                }
                Op::This => {
                    let env = self.frame().env;
                    let v = self.resolve_this(env)?;
                    self.push(v);
                }
                Op::NewTarget => {
                    let env = self.this_environment(self.frame().env);
                    let v = match &self.heap.env(env).kind {
                        EnvKind::Function { new_target, .. } => *new_target,
                        _ => Value::Undefined,
                    };
                    self.push(v);
                }
                Op::RegExp(a, b) => {
                    let (Value::String(p), Value::String(f)) = (self.konst(a), self.konst(b)) else {
                        return Err(self.type_error("a regular expression literal without its text"));
                    };
                    let r = crate::builtins::regexp::literal(self, p, f)?;
                    self.push(r);
                }

                // ---- names
                Op::GetName(i) => {
                    let n = self.kname(i);
                    let env = self.frame().env;
                    let strict = self.frame().code.strict;
                    let r = self.resolve_binding(env, n)?;
                    let v = self.get_name_value(r, strict)?;
                    self.push(v);
                }
                Op::GetNameOrUndefined(i) => {
                    let n = self.kname(i);
                    let env = self.frame().env;
                    let strict = self.frame().code.strict;
                    let r = self.resolve_binding(env, n)?;
                    let v = match r {
                        super::env::NameRef::Unresolvable(_) => Value::Undefined,
                        r => self.get_name_value(r, strict)?,
                    };
                    self.push(v);
                }
                Op::GetNameForCall(i) => {
                    let n = self.kname(i);
                    let env = self.frame().env;
                    let strict = self.frame().code.strict;
                    let r = self.resolve_binding(env, n)?;
                    let v = self.get_name_value(r, strict)?;
                    let this = match r {
                        super::env::NameRef::Env(e, _) => self.env_with_base(e),
                        _ => Value::Undefined,
                    };
                    self.push(v);
                    self.push(this);
                }
                Op::SetName(i) => {
                    let n = self.kname(i);
                    let v = self.peek(0);
                    let env = self.frame().env;
                    let strict = self.frame().code.strict;
                    let r = self.resolve_binding(env, n)?;
                    let g = self.vm.realm.global_object;
                    self.put_name_value(r, v, strict, g)?;
                }
                Op::InitName(i) => {
                    let n = self.kname(i);
                    let v = self.pop();
                    let env = self.frame().env;
                    self.env_initialize(env, n, v)?;
                }
                Op::CheckBase => {
                    let (obj, key) = (self.peek(1), self.peek(0));
                    self.require_object_coercible(obj, key)?;
                }
                Op::ResolveRef(i) => {
                    // The record the name resolves to now, kept for the write (null: unresolvable).
                    let n = self.kname(i);
                    let env = self.frame().env;
                    let marker = match self.resolve_binding(env, n)? {
                        super::env::NameRef::Env(e, _) => Value::Object(self.new_object_of(None, ObjectKind::Reference(e))),
                        _ => Value::Null,
                    };
                    self.push(marker);
                }
                Op::GetRef(i) => {
                    let n = self.kname(i);
                    let strict = self.frame().code.strict;
                    let r = self.marker_ref(self.peek(0), n);
                    let v = self.get_name_value(r, strict)?;
                    self.push(v);
                }
                Op::PutRef(i) => {
                    let n = self.kname(i);
                    let v = self.pop();
                    let marker = self.pop();
                    let strict = self.frame().code.strict;
                    let r = self.marker_ref(marker, n);
                    let g = self.vm.realm.global_object;
                    self.put_name_value(r, v, strict, g)?;
                    self.push(v);
                }
                Op::AnnexBCopy(i) => {
                    let n = self.kname(i);
                    let v = self.pop();
                    let skipped = self.frame().code.annex_b_skipped.lock().unwrap_or_else(|e| e.into_inner()).contains(&n);
                    if !skipped {
                        let var_env = self.frame().var_env;
                        self.env_set_mutable(var_env, n, v, false)?;
                    }
                }
                Op::DeleteName(i) => {
                    let n = self.kname(i);
                    let env = self.frame().env;
                    let r = self.resolve_binding(env, n)?;
                    let ok = match r {
                        super::env::NameRef::Unresolvable(_) => true,
                        super::env::NameRef::Env(e, n) => self.env_delete(e, n)?,
                    };
                    self.push(Value::Bool(ok));
                }
                Op::DeclareLet(i) => {
                    let n = self.kname(i);
                    let env = self.frame().env;
                    self.env_create_mutable(env, n, false);
                }
                Op::DeclareConst(i) => {
                    let n = self.kname(i);
                    let env = self.frame().env;
                    self.env_create_immutable(env, n, true);
                }
                Op::DeclareFuncName(i) => {
                    let n = self.kname(i);
                    let env = self.frame().env;
                    self.env_create_immutable(env, n, false);
                }

                // ---- scopes
                Op::PushScope | Op::PushCatchScope => {
                    let env = self.frame().env;
                    let e = self.heap.alloc_env(Some(env), EnvKind::Declarative);
                    self.heap.env_mut(e).catch = matches!(op, Op::PushCatchScope);
                    let fr = self.frame_mut();
                    fr.env = e;
                    fr.scopes += 1;
                }
                Op::PopScope => {
                    let env = self.frame().env;
                    let outer = self.heap.env(env).outer.unwrap();
                    let fr = self.frame_mut();
                    fr.env = outer;
                    fr.scopes = fr.scopes.saturating_sub(1);
                }
                Op::PushWith => {
                    let v = self.pop();
                    let object = self.to_object(v)?;
                    let env = self.frame().env;
                    let e = self.heap.alloc_env(Some(env), EnvKind::Object { object, with: true });
                    let fr = self.frame_mut();
                    fr.env = e;
                    fr.scopes += 1;
                }
                Op::CopyScope => {
                    let env = self.frame().env;
                    let outer = self.heap.env(env).outer;
                    let bindings = self.heap.env(env).bindings.clone();
                    let e = self.heap.alloc_env(outer, EnvKind::Declarative);
                    self.heap.env_mut(e).bindings = bindings;
                    self.frame_mut().env = e;
                }
                Op::NewDisposeCap => {
                    let cap = crate::builtins::disposable::new_capability(self);
                    self.push(Value::Object(cap));
                }
                Op::AddDisposable { slot, is_async } => {
                    let v = self.pop();
                    let cap = self.dispose_cap(slot)?;
                    crate::builtins::disposable::add_resource(self, cap, v, is_async)?;
                }
                Op::DisposeStep { slot, is_async } => {
                    let cap = self.dispose_cap(slot)?;
                    let n = self.vm.stack.len();
                    let Value::Number(kind) = self.vm.stack[n - 2] else { unreachable!() };
                    let mut pending = (kind == K_THROW).then(|| self.vm.stack[n - 1]);
                    let step = crate::builtins::disposable::dispose_step(self, cap, &mut pending);
                    // The completion the scope ends with (DisposeResources' result).
                    if let Some(e) = pending {
                        let n = self.vm.stack.len();
                        self.vm.stack[n - 2] = Value::Number(K_THROW);
                        self.vm.stack[n - 1] = e;
                    }
                    match step? {
                        crate::builtins::disposable::DisposeStep::Await(v) if is_async => {
                            self.push(v);
                            self.push(Value::Bool(true));
                        }
                        crate::builtins::disposable::DisposeStep::Done if is_async => self.push(Value::Bool(false)),
                        _ => {}
                    }
                }
                Op::DisposeMerge => {
                    let e = self.pop();
                    let n = self.vm.stack.len();
                    let Value::Number(kind) = self.vm.stack[n - 2] else { unreachable!() };
                    let pending = (kind == K_THROW).then(|| self.vm.stack[n - 1]);
                    let m = crate::builtins::disposable::merge_pending(self, pending, e);
                    let n = self.vm.stack.len();
                    self.vm.stack[n - 2] = Value::Number(K_THROW);
                    self.vm.stack[n - 1] = m;
                }
                Op::CheckResolvable(i) => {
                    let n = self.kname(i);
                    let env = self.frame().env;
                    let r = self.resolve_binding(env, n)?;
                    self.push(Value::Bool(matches!(r, super::env::NameRef::Env(..))));
                }
                Op::SetNameChecked(i) => {
                    let n = self.kname(i);
                    let v = self.pop();
                    let resolved = self.pop();
                    if matches!(resolved, Value::Bool(false)) {
                        let name = self.heap.to_rust_string(n);
                        return Err(self.reference_error(&format!("{name} is not defined")));
                    }
                    let env = self.frame().env;
                    let strict = self.frame().code.strict;
                    let r = self.resolve_binding(env, n)?;
                    let g = self.vm.realm.global_object;
                    self.put_name_value(r, v, strict, g)?;
                    self.push(v);
                }
                Op::GetCompletion => {
                    let v = self.frame().completion;
                    self.push(v);
                }
                Op::SetCompletion => {
                    let v = self.pop();
                    self.frame_mut().completion = v;
                }
                Op::ReturnCompletion => {
                    let v = self.frame().completion;
                    if let Some(r) = self.do_return(v, base)? {
                        return Ok(r);
                    }
                }
                Op::BodyStart => self.body_start()?,

                // ---- properties
                Op::GetProp => {
                    let key = self.pop();
                    let obj = self.pop();
                    self.require_object_coercible(obj, key)?;
                    let k = self.to_property_key(key)?;
                    let v = self.get_v(obj, k)?;
                    self.push(v);
                }
                Op::GetPropNamed(i) => {
                    let obj = self.pop();
                    let k = self.kkey(i);
                    self.require_object_coercible_key(obj, k)?;
                    let v = self.get_v(obj, k)?;
                    self.push(v);
                }
                Op::GetMethodNamed(i) => {
                    let obj = self.pop();
                    let k = self.kkey(i);
                    self.require_object_coercible_key(obj, k)?;
                    let v = self.get_v(obj, k)?;
                    self.push(v);
                    self.push(obj);
                }
                Op::GetMethod => {
                    let key = self.pop();
                    let obj = self.pop();
                    self.require_object_coercible(obj, key)?;
                    let k = self.to_property_key(key)?;
                    let v = self.get_v(obj, k)?;
                    self.push(v);
                    self.push(obj);
                }
                Op::SetProp => {
                    let v = self.pop();
                    let key = self.pop();
                    let obj = self.pop();
                    self.require_object_coercible(obj, key)?;
                    let k = self.to_property_key(key)?;
                    self.put_v(obj, k, v)?;
                    self.push(v);
                }
                Op::SetPropNamed(i) => {
                    let v = self.pop();
                    let obj = self.pop();
                    let k = self.kkey(i);
                    self.require_object_coercible_key(obj, k)?;
                    self.put_v(obj, k, v)?;
                    self.push(v);
                }
                Op::DeleteProp => {
                    let key = self.pop();
                    let obj = self.pop();
                    self.require_object_coercible(obj, key)?;
                    let k = self.to_property_key(key)?;
                    let ok = match obj {
                        Value::Object(o) => self.delete(o, k)?,
                        Value::String(s) => !self.string_own_key(s, k),
                        _ => true,
                    };
                    if !ok && self.frame().code.strict {
                        let name = self.heap.key_text(k);
                        return Err(self.type_error(&format!("Cannot delete property '{name}'")));
                    }
                    self.push(Value::Bool(ok));
                }
                Op::ToPropertyKey => {
                    let v = self.pop();
                    let k = self.to_property_key(v)?;
                    let kv = self.heap.key_to_value(k);
                    self.push(kv);
                }
                Op::NewObject => {
                    let o = self.new_plain_object();
                    self.push(Value::Object(o));
                }
                Op::DefineField => {
                    let v = self.pop();
                    let key = self.pop();
                    let Value::Object(o) = self.peek(0) else { unreachable!() };
                    let k = self.to_property_key(key)?;
                    self.create_data_property_or_throw(o, k, v)?;
                }
                Op::DefineFieldNamed(i) => {
                    let v = self.pop();
                    let Value::Object(o) = self.peek(0) else { unreachable!() };
                    let k = self.kkey(i);
                    self.create_data_property_or_throw(o, k, v)?;
                }
                Op::DefineGetter | Op::DefineSetter => {
                    let f = self.pop();
                    let key = self.pop();
                    let Value::Object(o) = self.peek(0) else { unreachable!() };
                    let k = self.to_property_key(key)?;
                    let mut d = PropertyDescriptor { enumerable: Some(true), configurable: Some(true), ..Default::default() };
                    if op == Op::DefineGetter {
                        d.get = Some(f);
                    } else {
                        d.set = Some(f);
                    }
                    self.define_property_or_throw(o, k, d)?;
                }
                Op::CopyDataProperties => {
                    let src = self.pop();
                    let Value::Object(target) = self.peek(0) else { unreachable!() };
                    self.copy_data_properties(target, src, &[])?;
                }
                Op::SetFunctionName(prefix) => {
                    let Value::Object(f) = self.peek(0) else { unreachable!() };
                    let key = self.peek(1);
                    self.set_function_name(f, key, prefix)?;
                }
                Op::SetHomeObject => {
                    let Value::Object(f) = self.peek(0) else { unreachable!() };
                    let Value::Object(home) = self.peek(2) else { unreachable!() };
                    if let ObjectKind::Function(j) = &mut self.heap.obj_mut(f).kind {
                        j.home_object = Some(home);
                    }
                }
                Op::SetProtoLiteral => {
                    let v = self.pop();
                    let Value::Object(o) = self.peek(0) else { unreachable!() };
                    match v {
                        Value::Object(p) => {
                            self.set_prototype_of(o, Some(p))?;
                        }
                        Value::Null => {
                            self.set_prototype_of(o, None)?;
                        }
                        _ => {}
                    }
                }

                // ---- arrays
                Op::NewArray => {
                    let a = self.array_create(0.0, None)?;
                    self.push(Value::Object(a));
                }
                Op::ArrayPush => {
                    let v = self.pop();
                    let Value::Object(a) = self.peek(0) else { unreachable!() };
                    let len = self.array_length(a);
                    self.create_data_property_or_throw(a, PropertyKey::Index(len), v)?;
                }
                Op::ArrayHole => {
                    let Value::Object(a) = self.peek(0) else { unreachable!() };
                    let len = self.array_length(a);
                    let kl = self.names.length;
                    self.set_prop(a, kl, Value::Number(len as f64 + 1.0), true)?;
                }
                Op::ArraySpread => {
                    let v = self.pop();
                    let Value::Object(a) = self.peek(0) else { unreachable!() };
                    let r = self.get_iterator(v)?;
                    self.push(Value::Object(r));
                    while let Some(x) = self.iterator_step_value(r)? {
                        let len = self.array_length(a);
                        if len == u32::MAX {
                            return Err(self.range_error("Invalid array length"));
                        }
                        self.create_data_property_or_throw(a, PropertyKey::Index(len), x)?;
                    }
                    self.pop();
                }
                Op::GetIterator => {
                    let v = self.pop();
                    let r = self.get_iterator(v)?;
                    self.push(Value::Object(r));
                }
                Op::IterStep(n) => {
                    let Value::Object(r) = self.peek(n as usize) else { unreachable!() };
                    let v = self.iterator_step_value(r)?.unwrap_or(Value::Undefined);
                    self.push(v);
                }
                Op::IterRest(n) => {
                    let Value::Object(r) = self.peek(n as usize) else { unreachable!() };
                    let a = self.iterator_to_array(r)?;
                    self.push(Value::Object(a));
                }
                Op::IterClose => {
                    let Value::Object(r) = self.pop() else { unreachable!() };
                    self.iterator_close(r, true)?;
                }
                Op::ForOfNext(exit) => {
                    let Value::Object(r) = self.peek(0) else { unreachable!() };
                    match self.iterator_step_value(r)? {
                        Some(v) => self.push(v),
                        None => {
                            self.pop();
                            self.frame_mut().pc = exit as usize;
                        }
                    }
                }
                Op::PopClose => {
                    let v = self.pop();
                    if let Some(r) = self.is_open_record(v) {
                        self.iterator_close(r, true)?;
                    }
                }
                Op::RequireCoercible => {
                    if self.peek(0).is_nullish() {
                        return Err(self.type_error("Cannot destructure undefined or null"));
                    }
                }
                Op::PatGet { parts, list } => {
                    let key = self.peek(parts as usize);
                    let src = self.peek(parts as usize + 1 + list as usize);
                    let k = self.to_property_key(key)?;
                    if list {
                        let Value::Object(l) = self.peek(parts as usize + 1) else { unreachable!() };
                        let len = self.array_length(l);
                        let kv = self.heap.key_to_value(k);
                        self.create_data_property_or_throw(l, PropertyKey::Index(len), kv)?;
                    }
                    let v = self.get_v(src, k)?;
                    self.push(v);
                }
                Op::PatRest(parts) => {
                    let Value::Object(l) = self.peek(parts as usize) else { unreachable!() };
                    let src = self.peek(parts as usize + 1);
                    let n = self.array_length(l);
                    let mut excluded = Vec::with_capacity(n as usize);
                    for i in 0..n {
                        let kv = self.get_prop(l, PropertyKey::Index(i))?;
                        excluded.push(self.to_property_key(kv)?);
                    }
                    let o = self.new_plain_object();
                    self.copy_data_properties(o, src, &excluded)?;
                    self.push(Value::Object(o));
                }

                // ---- operators
                Op::Binary(b) => {
                    let r = self.pop();
                    let l = self.pop();
                    let v = self.binary(b, l, r)?;
                    self.push(v);
                }
                Op::Unary(u) => {
                    let a = self.pop();
                    let v = self.unary(u, a)?;
                    self.push(v);
                }
                Op::ToNumeric => {
                    let a = self.pop();
                    let v = match self.to_numeric(a)? {
                        Numeric::Number(n) => Value::Number(n),
                        Numeric::BigInt(b) => Value::BigInt(self.heap.alloc_bigint(b)),
                    };
                    self.push(v);
                }
                Op::Inc | Op::Dec => {
                    let a = self.pop();
                    let v = match a {
                        Value::Number(n) => Value::Number(if op == Op::Inc { n + 1.0 } else { n - 1.0 }),
                        Value::BigInt(b) => {
                            let one = BigInt::from_i64(1);
                            let x = self.heap.bigint(b).clone();
                            let r = if op == Op::Inc { x.add(&one) } else { x.sub(&one) };
                            let r = r.map_err(|e| bigint_error(self, e))?;
                            Value::BigInt(self.heap.alloc_bigint(r))
                        }
                        _ => unreachable!(),
                    };
                    self.push(v);
                }
                Op::ToStringOp => {
                    let a = self.pop();
                    let s = self.to_string(a)?;
                    self.push(Value::String(s));
                }
                Op::PrivateIn(i) => {
                    let o = self.pop();
                    let Value::Object(o) = o else {
                        return Err(self.type_error("Cannot use 'in' operator to search for a private field in a non-object"));
                    };
                    let s = self.resolve_private(i)?;
                    let has = self.private_find(o, s).is_some();
                    self.push(Value::Bool(has));
                }
                Op::NewPrivateName(i) => {
                    let d = self.kname(i);
                    let s = self.heap.alloc_symbol(Some(d));
                    self.push(Value::Symbol(s));
                }
                Op::PrivateName(i) => {
                    let s = self.resolve_private(i)?;
                    self.push(Value::Symbol(s));
                }
                Op::GetPrivate(i) => {
                    let o = self.pop();
                    let s = self.resolve_private(i)?;
                    let v = self.private_get(o, s)?;
                    self.push(v);
                }
                Op::SetPrivate(i) => {
                    let v = self.pop();
                    let o = self.pop();
                    let s = self.resolve_private(i)?;
                    self.private_set(o, s, v)?;
                    self.push(v);
                }
                Op::SuperGetKeep => {
                    let key = self.pop();
                    let base = self.peek(0);
                    let this = self.peek(1);
                    self.require_object_coercible(base, key)?;
                    let k = self.to_property_key(key)?;
                    let kv = self.heap.key_to_value(k);
                    self.push(kv);
                    let Value::Object(b) = base else { unreachable!() };
                    let v = self.get(b, k, this)?;
                    self.push(v);
                }

                // ---- control
                Op::Jump(t) => self.frame_mut().pc = t as usize,
                Op::JumpIfFalse(t) => {
                    let v = self.pop();
                    if !self.to_boolean(v) {
                        self.frame_mut().pc = t as usize;
                    }
                }
                Op::JumpIfTrue(t) => {
                    let v = self.pop();
                    if self.to_boolean(v) {
                        self.frame_mut().pc = t as usize;
                    }
                }
                Op::JumpIfFalseKeep(t) => {
                    let v = self.peek(0);
                    if !self.to_boolean(v) {
                        self.frame_mut().pc = t as usize;
                    } else {
                        self.pop();
                    }
                }
                Op::JumpIfTrueKeep(t) => {
                    let v = self.peek(0);
                    if self.to_boolean(v) {
                        self.frame_mut().pc = t as usize;
                    } else {
                        self.pop();
                    }
                }
                Op::JumpIfNotNullishKeep(t) => {
                    if !self.peek(0).is_nullish() {
                        self.frame_mut().pc = t as usize;
                    } else {
                        self.pop();
                    }
                }
                Op::JumpIfNullishKeep(t) => {
                    if self.peek(0).is_nullish() {
                        self.frame_mut().pc = t as usize;
                    } else {
                        self.pop();
                    }
                }
                Op::JumpIfNotUndefinedKeep(t) => {
                    if !self.peek(0).is_undefined() {
                        self.frame_mut().pc = t as usize;
                    } else {
                        self.pop();
                    }
                }
                Op::Return => {
                    let v = self.pop();
                    if let Some(r) = self.do_return(v, base)? {
                        return Ok(r);
                    }
                }
                Op::GeneratorStart => {
                    // 27.5.3.1 GeneratorStart, after FunctionDeclarationInstantiation: the
                    // generator object, holding this frame, is what the call returns.
                    let f = self.frame().function.expect("a generator body runs in a function");
                    let kp = self.names.prototype;
                    let async_gen = self.frame().code.is_async;
                    let proto = match self.get_prop(f, kp)? {
                        Value::Object(p) => p,
                        _ if async_gen => self.intrinsics.async_generator_prototype,
                        _ => self.intrinsics.generator_prototype,
                    };
                    let g = self.new_object_of(Some(proto), ObjectKind::Generator(Generator { async_gen, ..Generator::default() }));
                    if let Some(r) = self.suspend(g, GenState::SuspendedStart, Value::Object(g), false, base) {
                        return Ok(r);
                    }
                }
                Op::AsyncStart => {
                    // The async function's promise, and an internal generator object to hold
                    // the frame across awaits; the body runs on now.
                    let p = self.new_promise(None);
                    let g = self.new_object_of(None, ObjectKind::Generator(Generator { promise: Some(p), state: GenState::Executing, ..Generator::default() }));
                    self.frame_mut().generator = Some(g);
                }
                Op::ImportCall => {
                    let options = self.pop();
                    let specifier = self.pop();
                    let env = self.frame().env;
                    let p = self.import_call(env, specifier, options);
                    self.push(p);
                }
                Op::ImportMeta => {
                    let env = self.frame().env;
                    let v = self.import_meta(env);
                    self.push(v);
                }
                Op::Await => {
                    // Await (27.7.5.3): PromiseResolve, then the frame waits for it to settle.
                    let v = self.pop();
                    let g = self.frame().generator.expect("await runs in an async function");
                    let promise = match self.promise_resolve_intrinsic(v) {
                        Ok(p) => p,
                        Err(e) => return Err(e),
                    };
                    use crate::builtins::promise::ReactionHandler;
                    self.perform_promise_then(promise, ReactionHandler::Await(g), ReactionHandler::Await(g), None);
                    let p = match &self.heap.obj(g).kind {
                        ObjectKind::Generator(gen) => gen.promise.map_or(Value::Undefined, Value::Object),
                        _ => unreachable!(),
                    };
                    if let Some(r) = self.suspend(g, GenState::Awaiting, p, false, base) {
                        return Ok(r);
                    }
                }
                Op::Yield => {
                    let v = self.pop();
                    let g = self.frame().generator.expect("yield runs in a generator");
                    if self.is_async_gen(g) {
                        // AsyncGeneratorYield (27.6.3.8): the request at the head gets the value;
                        // with another one waiting, the body goes on without suspending.
                        self.async_gen_complete_step(g, Ok(v), false);
                        let next = match &self.heap.obj(g).kind {
                            ObjectKind::Generator(gen) => gen.queue.front().map(|r| (r.0, r.1)),
                            _ => None,
                        };
                        if let Some((kind, value)) = next {
                            self.push(value);
                            self.push(Value::Number(kind as f64));
                        } else if let Some(r) = self.suspend(g, GenState::SuspendedYield, Value::Undefined, false, base) {
                            return Ok(r);
                        }
                    } else if let Some(r) = self.suspend(g, GenState::SuspendedYield, v, false, base) {
                        return Ok(r);
                    }
                }
                Op::Resume(target) => {
                    let Value::Number(kind) = self.pop() else { unreachable!() };
                    match kind as u8 {
                        RESUME_NEXT => {}
                        RESUME_THROW => {
                            let e = self.pop();
                            return Err(e);
                        }
                        _ => self.frame_mut().pc = target as usize,
                    }
                }
                Op::TemplateObject(site) => {
                    let o = self.template_object(site)?;
                    self.push(Value::Object(o));
                }
                Op::GetAsyncIterator => {
                    let v = self.pop();
                    let r = self.get_async_iterator(v)?;
                    self.push(Value::Object(r));
                }
                Op::AsyncIterNext => {
                    let Value::Object(rec) = self.peek(0) else { unreachable!() };
                    let (it, next) = self.record_take(rec);
                    let r = self.call(next, it, &[])?;
                    self.push(r);
                }
                Op::AsyncIterResult(exit) => {
                    let Value::Object(res) = self.pop() else {
                        return Err(self.type_error("Iterator result is not an object"));
                    };
                    let kd = self.heap.key("done");
                    let d = self.get_prop(res, kd)?;
                    if self.to_boolean(d) {
                        self.pop();
                        self.frame_mut().pc = exit as usize;
                    } else {
                        let kv = self.heap.key("value");
                        let v = self.get_prop(res, kv)?;
                        let Value::Object(rec) = self.peek(0) else { unreachable!() };
                        if let ObjectKind::IterRecord(r) = &mut self.heap.obj_mut(rec).kind {
                            r.done = false;
                        }
                        self.push(v);
                    }
                }
                Op::AsyncCloseCall(skip) => {
                    let Value::Object(rec) = self.pop() else { unreachable!() };
                    let (it, _) = self.record_take(rec);
                    let Value::Object(ito) = it else { unreachable!() };
                    let kr = self.heap.key("return");
                    match self.get_method(ito, kr, it)? {
                        None => self.frame_mut().pc = skip as usize,
                        Some(m) => {
                            let r = self.call(m, it, &[])?;
                            self.push(r);
                        }
                    }
                }
                Op::AsyncCloseCheck => {
                    if !matches!(self.pop(), Value::Object(_)) {
                        return Err(self.type_error("Iterator result is not an object"));
                    }
                }
                Op::AsyncYieldStarCall => {
                    let Value::Number(kind) = self.pop() else { unreachable!() };
                    let v = self.pop();
                    let Value::Object(rec) = self.peek(0) else { unreachable!() };
                    let (it, next) = self.record_take(rec);
                    let kind = kind as u8;
                    let method = if kind == RESUME_NEXT {
                        Some(next)
                    } else {
                        let Value::Object(ito) = it else { unreachable!() };
                        let k = self.heap.key(if kind == RESUME_THROW { "throw" } else { "return" });
                        self.get_method(ito, k, it)?
                    };
                    match method {
                        Some(m) => {
                            let r = self.call(m, it, &[v])?;
                            self.push(Value::Number(kind as f64));
                            self.push(r);
                            self.frame_mut().pc += 2;
                        }
                        None if kind == RESUME_THROW => self.frame_mut().pc += 1,
                        None => self.push(v),
                    }
                }
                Op::AsyncYieldStarResult => {
                    let res = self.pop();
                    let Value::Number(kind) = self.pop() else { unreachable!() };
                    let Value::Object(ro) = res else {
                        return Err(self.type_error("Iterator result is not an object"));
                    };
                    let kd = self.heap.key("done");
                    let d = self.get_prop(ro, kd)?;
                    let done = self.to_boolean(d);
                    let kv = self.heap.key("value");
                    let v = self.get_prop(ro, kv)?;
                    self.push(v);
                    if !done {
                        self.frame_mut().pc += 2;
                    } else if kind as u8 != RESUME_RETURN {
                        self.frame_mut().pc += 1;
                    }
                }
                Op::AsyncUnwrapReturn(target) => {
                    let Value::Number(kind) = self.peek(0) else { unreachable!() };
                    if kind as u8 == RESUME_RETURN {
                        self.pop();
                    } else {
                        self.frame_mut().pc = target as usize;
                    }
                }
                Op::AwaitReturnKind => {
                    let Value::Number(kind) = self.pop() else { unreachable!() };
                    let k = if kind as u8 == RESUME_NEXT { RESUME_RETURN } else { RESUME_THROW };
                    self.push(Value::Number(k as f64));
                }
                Op::ThrowNoThrowMethod => {
                    return Err(self.type_error("The iterator does not provide a 'throw' method"));
                }
                Op::YieldStar(target) => {
                    if let Some(r) = self.yield_star(target, base)? {
                        return Ok(r);
                    }
                }
                Op::Throw => {
                    let v = self.pop();
                    return Err(v);
                }
                Op::ThrowReferenceError(i) => {
                    let m = self.kname(i);
                    let text = self.heap.to_rust_string(m);
                    return Err(self.reference_error(&text));
                }
                Op::LoopHint => self.safe_point()?,

                // ---- calls
                Op::Call(n) => {
                    // A safe point before the callee and the arguments leave the stack (rooted).
                    self.safe_point()?;
                    let at = self.vm.stack.len() - n as usize;
                    let args = self.vm.stack.split_off(at);
                    let this = self.pop();
                    let f = self.pop();
                    match f {
                        Value::Object(o) if matches!(self.heap.obj(o).kind, ObjectKind::Function(_)) => {
                            self.enter_function(o, this, args, Value::Undefined, None)?;
                        }
                        _ => {
                            if !self.is_callable(f) {
                                return Err(self.type_error("not a function"));
                            }
                            let v = self.call(f, this, &args)?;
                            self.push(v);
                        }
                    }
                }
                Op::TailCall(n) | Op::TailCallEval(n) => {
                    self.safe_point()?;
                    let at = self.vm.stack.len() - n as usize;
                    let args = self.vm.stack.split_off(at);
                    let this = self.pop();
                    let f = self.pop();
                    let direct_eval = op == Op::TailCallEval(n) && matches!(f, Value::Object(o) if o == self.intrinsics.eval);
                    let ecma = !direct_eval && matches!(f, Value::Object(o) if matches!(self.heap.obj(o).kind, ObjectKind::Function(_)));
                    let leaves = {
                        let fr = self.frame();
                        fr.generator.is_none() && fr.construct_this.is_none() && fr.function.is_some()
                    };
                    if direct_eval {
                        let x = args.first().copied().unwrap_or(Value::Undefined);
                        let strict = self.frame().code.strict;
                        let v = self.perform_eval(x, true, strict)?;
                        self.push(v);
                    } else if ecma && leaves {
                        // PrepareForTailCall (15.10.3): this frame goes before the callee's comes,
                        // so a chain of tail calls runs in constant space; the callee's result is
                        // returned to this frame's caller.
                        let Value::Object(o) = f else { unreachable!() };
                        let fb = self.frame().base;
                        self.close_records_above(fb, true)?;
                        let fr = self.pop_frame();
                        self.vm.stack.truncate(fr.base);
                        self.enter_function(o, this, args, Value::Undefined, None)?;
                    } else if ecma {
                        let Value::Object(o) = f else { unreachable!() };
                        self.enter_function(o, this, args, Value::Undefined, None)?;
                    } else {
                        if !self.is_callable(f) {
                            return Err(self.type_error("not a function"));
                        }
                        let v = self.call(f, this, &args)?;
                        self.push(v);
                    }
                }
                Op::CallEval(n) => {
                    // A safe point before the callee and the arguments leave the stack (rooted).
                    self.safe_point()?;
                    let at = self.vm.stack.len() - n as usize;
                    let args = self.vm.stack.split_off(at);
                    let this = self.pop();
                    let f = self.pop();
                    if matches!(f, Value::Object(o) if o == self.intrinsics.eval) {
                        let x = args.first().copied().unwrap_or(Value::Undefined);
                        let strict = self.frame().code.strict;
                        let v = self.perform_eval(x, true, strict)?;
                        self.push(v);
                    } else {
                        match f {
                            Value::Object(o) if matches!(self.heap.obj(o).kind, ObjectKind::Function(_)) => {
                                self.enter_function(o, this, args, Value::Undefined, None)?;
                            }
                            _ => {
                                if !self.is_callable(f) {
                                    return Err(self.type_error("not a function"));
                                }
                                let v = self.call(f, this, &args)?;
                                self.push(v);
                            }
                        }
                    }
                }
                Op::New(n) => {
                    // A safe point before the callee and the arguments leave the stack (rooted).
                    self.safe_point()?;
                    let at = self.vm.stack.len() - n as usize;
                    let args = self.vm.stack.split_off(at);
                    let f = self.pop();
                    if !self.is_constructor(f) {
                        return Err(self.type_error("not a constructor"));
                    }
                    let Value::Object(o) = f else { unreachable!() };
                    if matches!(self.heap.obj(o).kind, ObjectKind::Function(_)) {
                        let this = self.construct_this_for(o, o)?;
                        self.enter_function(o, Value::Undefined, args, f, this)?;
                    } else {
                        let v = self.construct(f, &args, None)?;
                        self.push(v);
                    }
                }
                Op::CallSpread | Op::NewSpread | Op::CallEvalSpread => {
                    self.safe_point()?;
                    let Value::Object(arr) = self.pop() else { unreachable!() };
                    let n = self.array_length(arr);
                    let mut args = Vec::with_capacity(n as usize);
                    for i in 0..n {
                        args.push(self.get_prop(arr, PropertyKey::Index(i))?);
                    }
                    let this = if op == Op::NewSpread { Value::Undefined } else { self.pop() };
                    let f = self.pop();
                    if op == Op::CallEvalSpread && matches!(f, Value::Object(o) if o == self.intrinsics.eval) {
                        // 13.3.6.1 step 6: a direct eval of the first argument after spreading.
                        let x = args.first().copied().unwrap_or(Value::Undefined);
                        let strict = self.frame().code.strict;
                        let v = self.perform_eval(x, true, strict)?;
                        self.push(v);
                    } else if op != Op::NewSpread {
                        match f {
                            Value::Object(o) if matches!(self.heap.obj(o).kind, ObjectKind::Function(_)) => {
                                self.enter_function(o, this, args, Value::Undefined, None)?;
                            }
                            _ => {
                                if !self.is_callable(f) {
                                    return Err(self.type_error("not a function"));
                                }
                                let v = self.call(f, this, &args)?;
                                self.push(v);
                            }
                        }
                    } else {
                        if !self.is_constructor(f) {
                            return Err(self.type_error("not a constructor"));
                        }
                        let Value::Object(o) = f else { unreachable!() };
                        if matches!(self.heap.obj(o).kind, ObjectKind::Function(_)) {
                            let this = self.construct_this_for(o, o)?;
                            self.enter_function(o, Value::Undefined, args, f, this)?;
                        } else {
                            let v = self.construct(f, &args, None)?;
                            self.push(v);
                        }
                    }
                }

                // ---- classes
                Op::ClassStart { ctor, derived } => {
                    let (proto_parent, ctor_parent) = if derived {
                        let sc = self.pop();
                        match sc {
                            Value::Null => (None, self.intrinsics.function_prototype),
                            _ if !self.is_constructor(sc) => {
                                return Err(self.type_error("Class extends value is not a constructor or null"))
                            }
                            Value::Object(sco) => {
                                let kp = self.names.prototype;
                                match self.get_prop(sco, kp)? {
                                    Value::Object(p) => (Some(p), sco),
                                    Value::Null => (None, sco),
                                    _ => return Err(self.type_error("Class extends value does not have valid prototype property")),
                                }
                            }
                            _ => unreachable!(),
                        }
                    } else {
                        (Some(self.intrinsics.object_prototype), self.intrinsics.function_prototype)
                    };
                    let proto = self.new_object(proto_parent);
                    let code = self.frame().code.functions[ctor as usize].clone();
                    let env = self.frame().env;
                    let f = self.make_function(code, env);
                    // MakeClassConstructor, MakeConstructor(F, false, proto), [[HomeObject]] (15.7.14).
                    self.heap.obj_mut(f).proto = Some(ctor_parent);
                    if let ObjectKind::Function(j) = &mut self.heap.obj_mut(f).kind {
                        j.home_object = Some(proto);
                    }
                    let kp = self.names.prototype;
                    self.define_property_or_throw(f, kp, PropertyDescriptor::data(Value::Object(proto), false, false, false))?;
                    let kc = self.names.constructor;
                    self.define_property_or_throw(proto, kc, PropertyDescriptor::data(Value::Object(f), true, false, true))?;
                    self.push(Value::Object(f));
                    self.push(Value::Object(proto));
                }
                Op::ClassMethod { kind, is_static, private } => {
                    let Value::Object(m) = self.pop() else { unreachable!() };
                    let key = self.pop();
                    let target = if is_static { self.peek(1) } else { self.peek(0) };
                    let Value::Object(target) = target else { unreachable!() };
                    if let ObjectKind::Function(j) = &mut self.heap.obj_mut(m).kind {
                        j.home_object = Some(target);
                    }
                    if private {
                        let Value::Symbol(s) = key else { unreachable!() };
                        let desc = self.heap.symbol(s).description.expect("a private name has its #name");
                        self.set_function_name(m, Value::String(desc), kind)?;
                        let e = match kind {
                            0 => PrivateElement::Method(m),
                            1 => PrivateElement::Accessor { get: Some(m), set: None },
                            _ => PrivateElement::Accessor { get: None, set: Some(m) },
                        };
                        let Value::Object(f) = self.peek(1) else { unreachable!() };
                        if is_static {
                            let list = self.heap.obj_mut(f).private.get_or_insert_with(Default::default);
                            Self::merge_private(list, s, e);
                        } else if let ObjectKind::Function(j) = &mut self.heap.obj_mut(f).kind {
                            Self::merge_private(&mut j.private_methods, s, e);
                        }
                        continue;
                    }
                    self.set_function_name(m, key, kind)?;
                    let k = self.to_property_key(key)?;
                    let d = match kind {
                        0 => PropertyDescriptor::data(Value::Object(m), true, false, true),
                        1 => PropertyDescriptor { get: Some(Value::Object(m)), enumerable: Some(false), configurable: Some(true), ..Default::default() },
                        _ => PropertyDescriptor { set: Some(Value::Object(m)), enumerable: Some(false), configurable: Some(true), ..Default::default() },
                    };
                    self.define_property_or_throw(target, k, d)?;
                }
                Op::ClassField { is_static, private } => {
                    let init = self.pop();
                    let key = self.pop();
                    let Value::Object(f) = self.peek(1) else { unreachable!() };
                    let home = if is_static { self.peek(1) } else { self.peek(0) };
                    let k = match (private, key) {
                        (true, Value::Symbol(s)) => PropertyKey::Symbol(s),
                        _ => self.to_property_key(key)?,
                    };
                    let init = match init {
                        Value::Object(i) => {
                            if let (ObjectKind::Function(j), Value::Object(h)) = (&mut self.heap.obj_mut(i).kind, home) {
                                j.home_object = Some(h);
                            }
                            Some(i)
                        }
                        _ => None,
                    };
                    if let ObjectKind::Function(j) = &mut self.heap.obj_mut(f).kind {
                        if is_static {
                            j.statics.push(super::function::StaticElement::Field(k, init, private));
                        } else {
                            j.fields.push((k, init, private));
                        }
                    }
                }
                Op::ClassStaticBlock => {
                    let Value::Object(b) = self.pop() else { unreachable!() };
                    let Value::Object(f) = self.peek(1) else { unreachable!() };
                    if let ObjectKind::Function(j) = &mut self.heap.obj_mut(b).kind {
                        j.home_object = Some(f);
                    }
                    if let ObjectKind::Function(j) = &mut self.heap.obj_mut(f).kind {
                        j.statics.push(super::function::StaticElement::Block(b));
                    }
                }
                Op::ClassEnd(inner) => {
                    self.pop();
                    let Value::Object(f) = self.peek(0) else { unreachable!() };
                    if inner != u32::MAX {
                        // The class scope's binding (the private names' scope may be inside it).
                        let n = self.kname(inner);
                        let mut at = Some(self.frame().env);
                        while let Some(e) = at {
                            if self.heap.env(e).bindings.contains_key(&n) {
                                self.env_initialize(e, n, Value::Object(f))?;
                                break;
                            }
                            at = self.heap.env(e).outer;
                        }
                    }
                    let statics = match &mut self.heap.obj_mut(f).kind {
                        ObjectKind::Function(j) => std::mem::take(&mut j.statics),
                        _ => Vec::new(),
                    };
                    // Keep them reachable while they run: back on F until done.
                    let n = statics.len();
                    if let ObjectKind::Function(j) = &mut self.heap.obj_mut(f).kind {
                        j.statics = statics;
                    }
                    for i in 0..n {
                        let el = match &self.heap.obj(f).kind {
                            ObjectKind::Function(j) => match &j.statics[i] {
                                super::function::StaticElement::Field(k, init, p) => (Some((*k, *p)), *init),
                                super::function::StaticElement::Block(b) => (None, Some(*b)),
                            },
                            _ => unreachable!(),
                        };
                        match el {
                            (Some((k, private)), init) => {
                                let v = match init {
                                    Some(i) => {
                                        let kv = self.heap.key_to_value(k);
                                        self.call(Value::Object(i), Value::Object(f), &[kv])?
                                    }
                                    None => Value::Undefined,
                                };
                                match (private, k) {
                                    (true, PropertyKey::Symbol(s)) => self.private_add(f, s, PrivateElement::Field(v))?,
                                    _ => self.create_data_property_or_throw(f, k, v)?,
                                }
                            }
                            (None, Some(b)) => {
                                self.call(Value::Object(b), Value::Object(f), &[])?;
                            }
                            _ => {}
                        }
                    }
                    if let ObjectKind::Function(j) = &mut self.heap.obj_mut(f).kind {
                        j.statics = Vec::new();
                    }
                }
                Op::SuperCall(_) | Op::SuperCallSpread | Op::SuperCallForward => {
                    let args = match op {
                        Op::SuperCall(n) => {
                            let at = self.vm.stack.len() - n as usize;
                            self.vm.stack.split_off(at)
                        }
                        Op::SuperCallSpread => {
                            let Value::Object(arr) = self.pop() else { unreachable!() };
                            let n = self.array_length(arr);
                            let mut a = Vec::with_capacity(n as usize);
                            for i in 0..n {
                                a.push(self.get_prop(arr, PropertyKey::Index(i))?);
                            }
                            a
                        }
                        _ => self.frame().args.clone(),
                    };
                    let env = self.this_environment(self.frame().env);
                    let (func, new_target) = match &self.heap.env(env).kind {
                        EnvKind::Function { function, new_target, .. } => (*function, *new_target),
                        _ => return Err(self.syntax_error("'super' keyword unexpected here")),
                    };
                    let parent = self.get_prototype_of(func)?;
                    let parent = parent.map(Value::Object).unwrap_or(Value::Null);
                    if !self.is_constructor(parent) {
                        return Err(self.type_error("Super constructor is not a constructor"));
                    }
                    let Value::Object(nt) = new_target else {
                        return Err(self.syntax_error("'super' keyword unexpected here"));
                    };
                    let result = self.construct(parent, &args, Some(nt))?;
                    let Value::Object(r) = result else { unreachable!() };
                    // BindThisValue (9.1.1.3.1)
                    if let EnvKind::Function { this, .. } = &mut self.heap.env_mut(env).kind {
                        if matches!(this, ThisState::Initialized(_)) {
                            return Err(self.reference_error("Super constructor may only be called once"));
                        }
                        *this = ThisState::Initialized(result);
                    }
                    self.initialize_instance_elements(r, func)?;
                    self.push(result);
                }
                Op::SuperThis => {
                    let env = self.frame().env;
                    let v = self.resolve_this(env)?;
                    self.push(v);
                }
                Op::SuperRef => {
                    let key = self.pop();
                    let env = self.this_environment(self.frame().env);
                    let home = match &self.heap.env(env).kind {
                        EnvKind::Function { home_object, .. } => *home_object,
                        _ => None,
                    };
                    let base = match home {
                        Some(h) => self.get_prototype_of(h)?.map(Value::Object).unwrap_or(Value::Null),
                        None => Value::Undefined,
                    };
                    self.push(base);
                    self.push(key);
                }
                Op::SuperGet | Op::SuperGetMethod => {
                    let key = self.pop();
                    let base = self.pop();
                    let this = self.pop();
                    self.require_object_coercible(base, key)?;
                    let k = self.to_property_key(key)?;
                    let Value::Object(b) = base else { unreachable!() };
                    let v = self.get(b, k, this)?;
                    self.push(v);
                    if op == Op::SuperGetMethod {
                        self.push(this);
                    }
                }
                Op::SuperSet => {
                    let v = self.pop();
                    let key = self.pop();
                    let base = self.pop();
                    let this = self.pop();
                    self.require_object_coercible(base, key)?;
                    let k = self.to_property_key(key)?;
                    let Value::Object(b) = base else { unreachable!() };
                    if !self.set(b, k, v, this)? && self.frame().code.strict {
                        let name = self.heap.key_text(k);
                        return Err(self.type_error(&format!("Cannot assign to read only property '{name}'")));
                    }
                    self.push(v);
                }

                // ---- finally
                Op::PushNormal => {
                    self.push(Value::Number(K_NORMAL));
                    self.push(Value::Undefined);
                }
                Op::PushReturn => {
                    let v = self.pop();
                    self.push(Value::Number(K_RETURN));
                    self.push(v);
                }
                Op::PushJump(r) => {
                    self.push(Value::Number(K_JUMP));
                    self.push(Value::Number(r as f64));
                }
                Op::EndFinally(t) => {
                    let v = self.pop();
                    let Value::Number(kind) = self.pop() else { unreachable!() };
                    if kind == K_NORMAL {
                        continue;
                    }
                    if kind == K_THROW {
                        return Err(v);
                    }
                    let routes = &self.frame().code.routes[t as usize];
                    let route = if kind == K_RETURN {
                        routes.ret
                    } else {
                        let Value::Number(r) = v else { unreachable!() };
                        Some(routes.jumps[r as usize])
                    };
                    match route {
                        None => {
                            if let Some(r) = self.do_return(v, base)? {
                                return Ok(r);
                            }
                        }
                        Some(Route::Pc { pc, scopes, pops }) => {
                            self.leave(scopes, pops)?;
                            self.frame_mut().pc = pc as usize;
                        }
                        Some(Route::Outer { finally_pc, route, scopes, pops }) => {
                            self.leave(scopes, pops)?;
                            if kind == K_RETURN {
                                self.push(Value::Number(K_RETURN));
                                self.push(v);
                            } else {
                                self.push(Value::Number(K_JUMP));
                                self.push(Value::Number(route as f64));
                            }
                            self.frame_mut().pc = finally_pc as usize;
                        }
                    }
                }

                // ---- for-in
                Op::ForInStart => {
                    let v = self.pop();
                    let it = self.for_in_start(v)?;
                    self.push(Value::Object(it));
                }
                Op::ForInNext(exit) => {
                    let Value::Object(it) = self.peek(0) else { unreachable!() };
                    match self.for_in_next(it)? {
                        Some(k) => self.push(k),
                        None => {
                            self.pop();
                            self.frame_mut().pc = exit as usize;
                        }
                    }
                }

                // ---- prologue
                Op::Arg(i) => {
                    let v = self.frame().args.get(i as usize).copied().unwrap_or(Value::Undefined);
                    self.push(v);
                }
                Op::RestArgs(i) => {
                    let rest: Vec<Value> = self.frame().args.iter().skip(i as usize).copied().collect();
                    let a = self.create_array_from_list(&rest);
                    self.push(Value::Object(a));
                }
                Op::ArgumentsObject | Op::Debugger => {}
            }
        }
    }

    fn leave(&mut self, scopes: u32, pops: u32) -> JsResult<()> {
        for _ in 0..scopes {
            let env = self.frame().env;
            let outer = self.heap.env(env).outer.unwrap();
            let fr = self.frame_mut();
            fr.env = outer;
            fr.scopes = fr.scopes.saturating_sub(1);
        }
        let to = self.vm.stack.len() - pops as usize;
        self.close_records_above(to, true)?;
        self.vm.stack.truncate(to);
        Ok(())
    }

    pub(crate) fn array_length(&self, a: ObjRef) -> u32 {
        match self.heap.obj(a).kind {
            ObjectKind::Array { length, .. } => length,
            _ => 0,
        }
    }

    // ------------------------------------------------------------------ helpers of the ops

    fn require_object_coercible(&mut self, base: Value, key: Value) -> JsResult<()> {
        if base.is_nullish() {
            let what = if base.is_undefined() { "undefined" } else { "null" };
            let k = match key {
                Value::String(s) => self.heap.to_rust_string(s),
                Value::Number(n) => number::to_string(n),
                _ => "a property".to_string(),
            };
            return Err(self.type_error(&format!("Cannot read or write '{k}' of {what}")));
        }
        Ok(())
    }

    fn require_object_coercible_key(&mut self, base: Value, key: PropertyKey) -> JsResult<()> {
        if base.is_nullish() {
            let what = if base.is_undefined() { "undefined" } else { "null" };
            let k = self.heap.key_text(key);
            return Err(self.type_error(&format!("Cannot read or write '{k}' of {what}")));
        }
        Ok(())
    }

    /// The prototype a primitive's properties are looked up on.
    pub(crate) fn primitive_proto(&self, v: Value) -> ObjRef {
        let i = &self.intrinsics;
        match v {
            Value::String(_) => i.string_prototype,
            Value::Number(_) => i.number_prototype,
            Value::Bool(_) => i.boolean_prototype,
            Value::Symbol(_) => i.symbol_prototype,
            Value::BigInt(_) => i.bigint_prototype,
            _ => i.object_prototype,
        }
    }

    /// Whether a string has `key` as an own property (its indices and "length").
    fn string_own_key(&mut self, s: StrRef, key: PropertyKey) -> bool {
        match key {
            PropertyKey::Index(i) => (i as usize) < self.heap.str_len(s),
            k => k == self.names.length,
        }
    }

    /// GetValue of a property reference (6.2.5.5): primitives look up their prototype with
    /// themselves as the receiver.
    pub fn get_v(&mut self, base: Value, key: PropertyKey) -> JsResult<Value> {
        match base {
            Value::Object(o) => self.get(o, key, base),
            Value::String(s) => {
                match key {
                    PropertyKey::Index(i) if (i as usize) < self.heap.str_len(s) => {
                        let unit = self.heap.units_of(s).at(i as usize);
                        let c = self.heap.alloc_units(&[unit]);
                        return Ok(Value::String(c));
                    }
                    k if k == self.names.length => return Ok(Value::Number(self.heap.str_len(s) as f64)),
                    _ => {}
                }
                let p = self.primitive_proto(base);
                self.get(p, key, base)
            }
            _ => {
                let p = self.primitive_proto(base);
                self.get(p, key, base)
            }
        }
    }

    /// PutValue of a property reference (6.2.5.6).
    fn put_v(&mut self, base: Value, key: PropertyKey, v: Value) -> JsResult<()> {
        let strict = self.frame().code.strict;
        let ok = match base {
            Value::Object(o) => self.set(o, key, v, base)?,
            Value::String(s) if self.string_own_key(s, key) => false,
            _ => {
                let p = self.primitive_proto(base);
                self.set(p, key, v, base)?
            }
        };
        if !ok && strict {
            let name = self.heap.key_text(key);
            return Err(self.type_error(&format!("Cannot assign to read only property '{name}'")));
        }
        Ok(())
    }

    /// CopyDataProperties (7.3.25).
    pub fn copy_data_properties(&mut self, target: ObjRef, source: Value, excluded: &[PropertyKey]) -> JsResult<()> {
        let from = match source {
            Value::Undefined | Value::Null => return Ok(()),
            Value::Object(o) => o,
            Value::String(s) => {
                let n = self.heap.str_len(s);
                for i in 0..n as u32 {
                    let k = PropertyKey::Index(i);
                    if excluded.contains(&k) {
                        continue;
                    }
                    let v = self.get_v(source, k)?;
                    self.create_data_property_or_throw(target, k, v)?;
                }
                return Ok(());
            }
            _ => return Ok(()),
        };
        let keys = self.own_property_keys(from)?;
        for k in keys {
            if excluded.contains(&k) {
                continue;
            }
            if let Some(d) = self.get_own_property(from, k)? {
                if d.enumerable == Some(true) {
                    let v = self.get_prop(from, k)?;
                    self.create_data_property_or_throw(target, k, v)?;
                }
            }
        }
        Ok(())
    }

    /// SetFunctionName (10.2.9) from a key value; prefix 1 "get", 2 "set".
    fn set_function_name(&mut self, f: ObjRef, key: Value, prefix: u8) -> JsResult<()> {
        let mut name = match key {
            Value::Symbol(s) => match self.heap.symbol(s).description {
                Some(d) => format!("[{}]", self.heap.to_rust_string(d)),
                None => String::new(),
            },
            other => {
                let s = self.to_string(other)?;
                self.heap.to_rust_string(s)
            }
        };
        if prefix == 1 {
            name = format!("get {name}");
        } else if prefix == 2 {
            name = format!("set {name}");
        }
        let v = self.string(&name);
        let kn = self.names.name;
        self.define_property_or_throw(f, kn, PropertyDescriptor::data(v, false, false, true))
    }

    fn unary(&mut self, op: UnOp, a: Value) -> JsResult<Value> {
        Ok(match op {
            UnOp::Not => Value::Bool(!self.to_boolean(a)),
            UnOp::Typeof => {
                let t = self.type_of(a);
                Value::String(self.heap.intern_str(t))
            }
            UnOp::Plus => Value::Number(self.to_number(a)?),
            UnOp::Neg => match self.to_numeric(a)? {
                Numeric::Number(n) => Value::Number(-n),
                Numeric::BigInt(b) => Value::BigInt(self.heap.alloc_bigint(b.neg())),
            },
            UnOp::BitNot => match self.to_numeric(a)? {
                Numeric::Number(n) => Value::Number(number::bitwise_not(n)),
                Numeric::BigInt(b) => Value::BigInt(self.heap.alloc_bigint(b.not())),
            },
        })
    }

    /// The binary operators (13.15.3 ApplyStringOrNumericBinaryOperator, 13.10, 13.11).
    pub fn binary(&mut self, op: BinOp, l: Value, r: Value) -> JsResult<Value> {
        let numeric = match op {
            BinOp::Add => {
                let lp = self.to_primitive(l, Hint::Default)?;
                let rp = self.to_primitive(r, Hint::Default)?;
                if matches!(lp, Value::String(_)) || matches!(rp, Value::String(_)) {
                    let ls = self.to_string(lp)?;
                    let rs = self.to_string(rp)?;
                    return match self.heap.concat(ls, rs) {
                        Ok(s) => Ok(Value::String(s)),
                        Err(_) => Err(self.range_error("Invalid string length")),
                    };
                }
                Some((lp, rp))
            }
            BinOp::Sub
            | BinOp::Mul
            | BinOp::Div
            | BinOp::Rem
            | BinOp::Exp
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::UShr
            | BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor => Some((l, r)),
            _ => None,
        };
        if let Some((l, r)) = numeric {
            let ln = self.to_numeric(l)?;
            let rn = self.to_numeric(r)?;
            return match (ln, rn) {
                (Numeric::Number(x), Numeric::Number(y)) => Ok(Value::Number(match op {
                    BinOp::Add => x + y,
                    BinOp::Sub => x - y,
                    BinOp::Mul => x * y,
                    BinOp::Div => x / y,
                    BinOp::Rem => number::remainder(x, y),
                    BinOp::Exp => number::exponentiate(x, y),
                    BinOp::Shl => number::left_shift(x, y),
                    BinOp::Shr => number::signed_right_shift(x, y),
                    BinOp::UShr => number::unsigned_right_shift(x, y),
                    BinOp::BitAnd => number::bitwise_and(x, y),
                    BinOp::BitOr => number::bitwise_or(x, y),
                    BinOp::BitXor => number::bitwise_xor(x, y),
                    _ => unreachable!(),
                })),
                (Numeric::BigInt(x), Numeric::BigInt(y)) => {
                    let r = match op {
                        BinOp::Add => x.add(&y),
                        BinOp::Sub => x.sub(&y),
                        BinOp::Mul => x.mul(&y),
                        BinOp::Div => x.div(&y),
                        BinOp::Rem => x.rem(&y),
                        BinOp::Exp => x.pow(&y),
                        BinOp::Shl => x.shl(&y),
                        BinOp::Shr => x.shr(&y),
                        BinOp::UShr => return Err(self.type_error("BigInts have no unsigned right shift, use >> instead")),
                        BinOp::BitAnd => Ok(x.bitand(&y)),
                        BinOp::BitOr => Ok(x.bitor(&y)),
                        BinOp::BitXor => Ok(x.bitxor(&y)),
                        _ => unreachable!(),
                    };
                    let r = r.map_err(|e| bigint_error(self, e))?;
                    Ok(Value::BigInt(self.heap.alloc_bigint(r)))
                }
                _ => Err(self.type_error("Cannot mix BigInt and other types, use explicit conversions")),
            };
        }
        Ok(Value::Bool(match op {
            BinOp::Lt => self.is_less_than(l, r, true)? == Some(true),
            BinOp::Gt => self.is_less_than(r, l, false)? == Some(true),
            BinOp::LtEq => self.is_less_than(r, l, false)? == Some(false),
            BinOp::GtEq => self.is_less_than(l, r, true)? == Some(false),
            BinOp::Eq => self.is_loosely_equal(l, r)?,
            BinOp::NotEq => !self.is_loosely_equal(l, r)?,
            BinOp::StrictEq => self.is_strictly_equal(l, r),
            BinOp::StrictNotEq => !self.is_strictly_equal(l, r),
            BinOp::In => {
                let Value::Object(o) = r else {
                    return Err(self.type_error("Cannot use 'in' operator to search for a key in a primitive"));
                };
                let k = self.to_property_key(l)?;
                self.has_property(o, k)?
            }
            BinOp::InstanceOf => self.instance_of(l, r)?,
            _ => unreachable!(),
        }))
    }

    /// InstanceofOperator (13.10.2).
    pub fn instance_of(&mut self, v: Value, target: Value) -> JsResult<bool> {
        let Value::Object(t) = target else {
            return Err(self.type_error("Right-hand side of 'instanceof' is not an object"));
        };
        let hi = PropertyKey::Symbol(self.symbols.has_instance);
        if let Some(h) = self.get_method(t, hi, target)? {
            let r = self.call(h, target, &[v])?;
            return Ok(self.to_boolean(r));
        }
        if !self.is_callable(target) {
            return Err(self.type_error("Right-hand side of 'instanceof' is not callable"));
        }
        self.ordinary_has_instance(target, v)
    }

    /// OrdinaryHasInstance (7.3.21).
    pub fn ordinary_has_instance(&mut self, c: Value, o: Value) -> JsResult<bool> {
        if !self.is_callable(c) {
            return Ok(false);
        }
        if let Value::Object(co) = c {
            if let ObjectKind::BoundFunction(b) = &self.heap.obj(co).kind {
                let t = Value::Object(b.target);
                return self.instance_of(o, t);
            }
        }
        let Value::Object(c) = c else { return Ok(false) };
        let Value::Object(mut o) = o else { return Ok(false) };
        let kp = self.names.prototype;
        let Value::Object(p) = self.get_prop(c, kp)? else {
            return Err(self.type_error("Function has non-object prototype in instanceof check"));
        };
        loop {
            match self.get_prototype_of(o)? {
                None => return Ok(false),
                Some(x) if x == p => return Ok(true),
                Some(x) => o = x,
            }
        }
    }

    // ------------------------------------------------------------------ for-in

    fn for_in_start(&mut self, v: Value) -> JsResult<ObjRef> {
        let mut state = ForInState::default();
        match v {
            Value::Undefined | Value::Null => {}
            Value::Object(o) => state.object = Some(o),
            Value::String(s) => {
                // The wrapper's own indices first, then its prototype's chain.
                let n = self.heap.str_len(s) as u32;
                state.keys = (0..n).map(PropertyKey::Index).collect();
                state.visited.extend(state.keys.iter().copied());
                state.visited.insert(self.names.length);
                state.object = Some(self.primitive_proto(v));
                state.pending_own = true;
            }
            other => state.object = Some(self.primitive_proto(other)),
        }
        Ok(self.new_object_of(None, ObjectKind::ForInIterator(state)))
    }

    fn for_in_next(&mut self, it: ObjRef) -> JsResult<Option<Value>> {
        let mut state = match &mut self.heap.obj_mut(it).kind {
            ObjectKind::ForInIterator(s) => std::mem::take(s),
            _ => unreachable!(),
        };
        let r = self.for_in_step(&mut state);
        if let ObjectKind::ForInIterator(s) = &mut self.heap.obj_mut(it).kind {
            *s = state;
        }
        r
    }

    fn for_in_step(&mut self, s: &mut ForInState) -> JsResult<Option<Value>> {
        // A string's own indices, given first.
        if s.pending_own {
            if s.next < s.keys.len() {
                let k = s.keys[s.next];
                s.next += 1;
                return Ok(Some(self.heap.key_to_value(k)));
            }
            s.pending_own = false;
            s.keys.clear();
            s.next = 0;
        }
        loop {
            let Some(o) = s.object else { return Ok(None) };
            if !s.started {
                let keys = self.own_property_keys(o)?;
                s.keys = keys.into_iter().filter(|k| !matches!(k, PropertyKey::Symbol(_))).collect();
                s.next = 0;
                s.started = true;
            }
            while s.next < s.keys.len() {
                let k = s.keys[s.next];
                s.next += 1;
                if s.visited.contains(&k) {
                    continue;
                }
                if let Some(d) = self.get_own_property(o, k)? {
                    s.visited.insert(k);
                    if d.enumerable == Some(true) {
                        return Ok(Some(self.heap.key_to_value(k)));
                    }
                }
            }
            s.object = self.get_prototype_of(o)?;
            s.started = false;
            s.keys = Vec::new();
        }
    }
}
