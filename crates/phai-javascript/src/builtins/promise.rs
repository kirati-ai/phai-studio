//! Promise (27.2): its objects, reactions and jobs, and the steps `await` stands on.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::{Handle, ObjRef};
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PromiseState {
    Pending,
    Fulfilled,
    Rejected,
}

/// What a reaction runs: nothing (pass the value on), a function, or the resumption of an
/// async function's body (`await`, 27.7.5.3).
#[derive(Clone, Copy)]
pub enum ReactionHandler {
    Empty,
    Js(Value),
    Await(ObjRef),
    /// An async generator's awaited return value (27.6.3.9).
    AsyncGenReturn(ObjRef),
}

/// A PromiseReaction Record (27.2.1.2): the capability is (promise, resolve, reject).
#[derive(Clone, Copy)]
pub struct Reaction {
    pub capability: Option<(Value, Value, Value)>,
    pub handler: ReactionHandler,
}

impl Reaction {
    fn trace(&self, out: &mut Vec<Handle>) {
        if let Some((p, a, b)) = self.capability {
            p.trace(out);
            a.trace(out);
            b.trace(out);
        }
        match self.handler {
            ReactionHandler::Js(v) => v.trace(out),
            ReactionHandler::Await(g) | ReactionHandler::AsyncGenReturn(g) => out.push(g.0),
            ReactionHandler::Empty => {}
        }
    }
}

/// [[PromiseState]], [[PromiseResult]], the reactions while pending, [[PromiseIsHandled]].
pub struct PromiseData {
    pub state: PromiseState,
    pub result: Value,
    pub fulfill: Vec<Reaction>,
    pub reject: Vec<Reaction>,
    pub handled: bool,
}

impl PromiseData {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        self.result.trace(out);
        for r in self.fulfill.iter().chain(self.reject.iter()) {
            r.trace(out);
        }
    }
}

/// A job waiting in the queue (9.5 HostEnqueuePromiseJob).
pub enum Job {
    Reaction { reaction: Reaction, argument: Value, rejected: bool },
    ResolveThenable { promise: ObjRef, thenable: Value, then: Value },
    /// A FinalizationRegistry's cleanup (HostEnqueueFinalizationRegistryCleanupJob, 9.13).
    Cleanup(ObjRef),
}

impl Job {
    /// The values the job holds, pushed as values (to root them on the stack while it runs).
    pub(crate) fn trace_values(&self, out: &mut Vec<Value>) {
        let handler = |h: &ReactionHandler| match *h {
            ReactionHandler::Empty => Value::Undefined,
            ReactionHandler::Js(v) => v,
            ReactionHandler::Await(g) | ReactionHandler::AsyncGenReturn(g) => Value::Object(g),
        };
        match self {
            Job::Reaction { reaction, argument, .. } => {
                if let Some((p, a, b)) = reaction.capability {
                    out.extend([p, a, b]);
                }
                out.push(handler(&reaction.handler));
                out.push(*argument);
            }
            Job::ResolveThenable { promise, thenable, then } => {
                out.extend([Value::Object(*promise), *thenable, *then]);
            }
            Job::Cleanup(r) => out.push(Value::Object(*r)),
        }
    }

    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        match self {
            Job::Reaction { reaction, argument, .. } => {
                reaction.trace(out);
                argument.trace(out);
            }
            Job::ResolveThenable { promise, thenable, then } => {
                out.push(promise.0);
                thenable.trace(out);
                then.trace(out);
            }
            Job::Cleanup(r) => out.push(r.0),
        }
    }
}

/// A built-in function holding values (a resolving function's promise...): its steps get
/// the function object itself and read them from [`ObjectKind::Closure`].
pub type ClosureFn = fn(&mut Agent, ObjRef, Value, &[Value]) -> JsResult<Value>;

pub struct Closure {
    pub call: ClosureFn,
    pub slots: Vec<Value>,
}

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

fn slots(agent: &Agent, f: ObjRef) -> Vec<Value> {
    match &agent.heap.obj(f).kind {
        ObjectKind::Closure(c) => c.slots.clone(),
        _ => Vec::new(),
    }
}

impl Agent {
    pub(crate) fn new_closure(&mut self, call: ClosureFn, slots: Vec<Value>, length: u32) -> ObjRef {
        let fp = self.intrinsics.function_prototype;
        let f = self.new_object_of(Some(fp), ObjectKind::Closure(Closure { call, slots }));
        let attrs = Attrs::data(false, false, true);
        let (kl, kn) = (self.names.length, self.names.name);
        self.heap.own_put(f, kl, attrs, PropValue::Data(Value::Number(length as f64)));
        let empty = self.names.empty;
        self.heap.own_put(f, kn, attrs, PropValue::Data(Value::String(empty)));
        f
    }

    fn promise_data(&mut self, p: ObjRef) -> &mut PromiseData {
        match &mut self.heap.obj_mut(p).kind {
            ObjectKind::Promise(d) => d,
            _ => unreachable!("not a promise"),
        }
    }

    pub(crate) fn is_promise(&self, v: Value) -> bool {
        matches!(v, Value::Object(o) if matches!(self.heap.obj(o).kind, ObjectKind::Promise(_)))
    }

    pub(crate) fn new_promise(&mut self, proto: Option<ObjRef>) -> ObjRef {
        let proto = proto.unwrap_or(self.intrinsics.promise_prototype);
        self.new_object_of(
            Some(proto),
            ObjectKind::Promise(PromiseData { state: PromiseState::Pending, result: Value::Undefined, fulfill: Vec::new(), reject: Vec::new(), handled: false }),
        )
    }

    /// CreateResolvingFunctions (27.2.1.3): two functions sharing [[AlreadyResolved]].
    pub(crate) fn create_resolving_functions(&mut self, p: ObjRef) -> (ObjRef, ObjRef) {
        let flag = self.new_object_of(None, ObjectKind::Primitive(Value::Bool(false)));
        let res = self.new_closure(promise_resolve_function, vec![Value::Object(p), Value::Object(flag)], 1);
        let rej = self.new_closure(promise_reject_function, vec![Value::Object(p), Value::Object(flag)], 1);
        (res, rej)
    }

    fn settle(&mut self, p: ObjRef, v: Value, state: PromiseState) {
        let d = self.promise_data(p);
        let reactions = if state == PromiseState::Fulfilled { std::mem::take(&mut d.fulfill) } else { std::mem::take(&mut d.reject) };
        d.fulfill.clear();
        d.reject.clear();
        d.state = state;
        d.result = v;
        for r in reactions {
            self.vm.jobs.push_back(Job::Reaction { reaction: r, argument: v, rejected: state == PromiseState::Rejected });
        }
    }

    /// The steps of a promise's resolve function after [[AlreadyResolved]] (27.2.1.3.2 7-16).
    pub(crate) fn resolve_promise(&mut self, p: ObjRef, resolution: Value) {
        if matches!(resolution, Value::Object(o) if o == p) {
            let e = self.type_error("Chaining cycle detected for promise");
            self.settle(p, e, PromiseState::Rejected);
            return;
        }
        let Value::Object(r) = resolution else {
            self.settle(p, resolution, PromiseState::Fulfilled);
            return;
        };
        let kt = self.heap.key("then");
        match self.get_prop(r, kt) {
            Err(e) => self.settle(p, e, PromiseState::Rejected),
            Ok(then) if !self.is_callable(then) => self.settle(p, resolution, PromiseState::Fulfilled),
            Ok(then) => self.vm.jobs.push_back(Job::ResolveThenable { promise: p, thenable: resolution, then }),
        }
    }

    pub(crate) fn reject_promise(&mut self, p: ObjRef, reason: Value) {
        self.settle(p, reason, PromiseState::Rejected);
    }

    /// PerformPromiseThen (27.2.5.4.1).
    pub(crate) fn perform_promise_then(&mut self, p: ObjRef, on_fulfilled: ReactionHandler, on_rejected: ReactionHandler, capability: Option<(Value, Value, Value)>) {
        let f = Reaction { capability, handler: on_fulfilled };
        let r = Reaction { capability, handler: on_rejected };
        let d = self.promise_data(p);
        d.handled = true;
        match d.state {
            PromiseState::Pending => {
                d.fulfill.push(f);
                d.reject.push(r);
            }
            PromiseState::Fulfilled => {
                let v = d.result;
                self.vm.jobs.push_back(Job::Reaction { reaction: f, argument: v, rejected: false });
            }
            PromiseState::Rejected => {
                let v = d.result;
                self.vm.jobs.push_back(Job::Reaction { reaction: r, argument: v, rejected: true });
            }
        }
    }

    /// NewPromiseCapability (27.2.1.5).
    pub(crate) fn new_promise_capability(&mut self, c: Value) -> JsResult<(Value, Value, Value)> {
        if matches!(c, Value::Object(o) if o == self.intrinsics.promise) {
            let p = self.new_promise(None);
            let (res, rej) = self.create_resolving_functions(p);
            return Ok((Value::Object(p), Value::Object(res), Value::Object(rej)));
        }
        if !self.is_constructor(c) {
            return Err(self.type_error("Promise capability needs a constructor"));
        }
        let holder = self.new_object_of(None, ObjectKind::Ordinary);
        let executor = self.new_closure(capability_executor, vec![Value::Object(holder)], 2);
        let p = self.construct(c, &[Value::Object(executor)], None)?;
        let s = slots(self, executor);
        let (res, rej) = (s.get(1).copied().unwrap_or(Value::Undefined), s.get(2).copied().unwrap_or(Value::Undefined));
        if !self.is_callable(res) || !self.is_callable(rej) {
            return Err(self.type_error("Promise resolve or reject function is not callable"));
        }
        Ok((p, res, rej))
    }

    /// PromiseResolve (27.2.4.7.1) with %Promise%.
    pub(crate) fn promise_resolve_intrinsic(&mut self, x: Value) -> JsResult<ObjRef> {
        if let Value::Object(o) = x {
            if matches!(self.heap.obj(o).kind, ObjectKind::Promise(_)) {
                let kc = self.names.constructor;
                let c = self.get_prop(o, kc)?;
                if matches!(c, Value::Object(c) if c == self.intrinsics.promise) {
                    return Ok(o);
                }
            }
        }
        let p = self.new_promise(None);
        self.resolve_promise(p, x);
        Ok(p)
    }

    /// Runs the queued jobs until none is left (after a script, 9.5 / 16.1.6). A job's throw
    /// goes to the host, which drops it.
    pub fn run_jobs(&mut self) {
        loop {
            // ClearKeptObjects (9.10): the script or job before has ended.
            self.kept_objects.clear();
            for r in std::mem::take(&mut self.heap.finalize) {
                self.vm.jobs.push_back(Job::Cleanup(r));
            }
            // Async waiters notified or past their time resolve between jobs too, as a host's
            // timeout job would come among the others (a page that polls with promise jobs
            // never lets the queue run dry).
            if !self.async_waiters.is_empty() && !self.vm.jobs.is_empty() {
                crate::builtins::atomics::resolve_due(self);
            }
            if self.vm.jobs.is_empty() && !crate::builtins::atomics::wake_timed_out(self) {
                break;
            }
            let Some(job) = self.vm.jobs.pop_front() else { continue };
            if self.vm.aborting {
                self.vm.jobs.clear();
                return;
            }
            // The job's values are rooted on the stack while it runs: it calls into JS on an
            // empty stack, where a collection may come (the run is not nested).
            let mark = self.vm.stack.len();
            job.trace_values(&mut self.vm.stack);
            let _ = self.run_job(job);
            self.vm.stack.truncate(mark);
        }
    }

    fn run_job(&mut self, job: Job) -> JsResult<()> {
        match job {
            Job::Cleanup(r) => crate::builtins::weak::cleanup(self, r),
            Job::ResolveThenable { promise, thenable, then } => {
                let (res, rej) = self.create_resolving_functions(promise);
                if let Err(e) = self.call(then, thenable, &[Value::Object(res), Value::Object(rej)]) {
                    self.call(Value::Object(rej), Value::Undefined, &[e])?;
                }
                Ok(())
            }
            Job::Reaction { reaction, argument, rejected } => {
                let result = match reaction.handler {
                    ReactionHandler::AsyncGenReturn(g) => {
                        self.async_gen_return_settled(g, argument, rejected);
                        return Ok(());
                    }
                    ReactionHandler::Await(g) => {
                        let kind = if rejected { crate::vm::interp::RESUME_THROW } else { crate::vm::interp::RESUME_NEXT };
                        self.async_resume(g, argument, kind);
                        return Ok(());
                    }
                    ReactionHandler::Empty if rejected => Err(argument),
                    ReactionHandler::Empty => Ok(argument),
                    ReactionHandler::Js(h) => self.call(h, Value::Undefined, &[argument]),
                };
                let Some((_, res, rej)) = reaction.capability else { return Ok(()) };
                match result {
                    Ok(v) => self.call(res, Value::Undefined, &[v])?,
                    Err(e) => self.call(rej, Value::Undefined, &[e])?,
                };
                Ok(())
            }
        }
    }
}

fn already_resolved(agent: &mut Agent, f: ObjRef) -> Option<ObjRef> {
    let s = slots(agent, f);
    let (Value::Object(p), Value::Object(flag)) = (s[0], s[1]) else { unreachable!() };
    if let ObjectKind::Primitive(Value::Bool(true)) = agent.heap.obj(flag).kind {
        return None;
    }
    agent.heap.obj_mut(flag).kind = ObjectKind::Primitive(Value::Bool(true));
    Some(p)
}

fn promise_resolve_function(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    if let Some(p) = already_resolved(agent, f) {
        agent.resolve_promise(p, arg(args, 0));
    }
    Ok(Value::Undefined)
}

fn promise_reject_function(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    if let Some(p) = already_resolved(agent, f) {
        agent.reject_promise(p, arg(args, 0));
    }
    Ok(Value::Undefined)
}

/// GetCapabilitiesExecutor's steps (27.2.1.5.1): slots [holder, resolve, reject].
fn capability_executor(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let s = slots(agent, f);
    if s.len() > 1 && (!s[1].is_undefined() || !s[2].is_undefined()) {
        return Err(agent.type_error("Promise executor has already been invoked"));
    }
    if let ObjectKind::Closure(c) = &mut agent.heap.obj_mut(f).kind {
        c.slots.truncate(1);
        c.slots.push(arg(args, 0));
        c.slots.push(arg(args, 1));
    }
    Ok(Value::Undefined)
}

// ------------------------------------------------------------------- the constructor and methods

fn promise_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Promise constructor cannot be invoked without 'new'")) };
    let executor = arg(args, 0);
    if !agent.is_callable(executor) {
        return Err(agent.type_error("Promise resolver is not a function"));
    }
    let pp = agent.intrinsics.promise_prototype;
    let proto = super::array::proto_from_ctor(agent, Some(nt), pp)?;
    let p = agent.new_promise(Some(proto));
    let (res, rej) = agent.create_resolving_functions(p);
    if let Err(e) = agent.call(executor, Value::Undefined, &[Value::Object(res), Value::Object(rej)]) {
        agent.call(Value::Object(rej), Value::Undefined, &[e])?;
    }
    Ok(Value::Object(p))
}

/// SpeciesConstructor (7.3.22) with %Promise% as the default.
fn species_constructor(agent: &mut Agent, o: ObjRef) -> JsResult<Value> {
    let default = Value::Object(agent.intrinsics.promise);
    let kc = agent.names.constructor;
    let c = agent.get_prop(o, kc)?;
    let Value::Object(co) = c else {
        if c.is_undefined() {
            return Ok(default);
        }
        return Err(agent.type_error("object.constructor is not an object"));
    };
    let ks = PropertyKey::Symbol(agent.symbols.species);
    let s = agent.get_prop(co, ks)?;
    if s.is_undefined() || matches!(s, Value::Null) {
        return Ok(default);
    }
    if agent.is_constructor(s) {
        return Ok(s);
    }
    Err(agent.type_error("object.constructor[Symbol.species] is not a constructor"))
}

fn promise_then(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(p) = this else { return Err(agent.type_error("Promise.prototype.then called on a non-promise")) };
    if !matches!(agent.heap.obj(p).kind, ObjectKind::Promise(_)) {
        return Err(agent.type_error("Promise.prototype.then called on a non-promise"));
    }
    let c = species_constructor(agent, p)?;
    let cap = agent.new_promise_capability(c)?;
    let h = |agent: &Agent, v: Value| if agent.is_callable(v) { ReactionHandler::Js(v) } else { ReactionHandler::Empty };
    let (f, r) = (h(agent, arg(args, 0)), h(agent, arg(args, 1)));
    agent.perform_promise_then(p, f, r, Some(cap));
    Ok(cap.0)
}

fn promise_catch(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let kt = agent.heap.key("then");
    let o = agent.to_object(this)?;
    let then = agent.get(o, kt, this)?;
    agent.call(then, this, &[Value::Undefined, arg(args, 0)])
}

fn promise_static_resolve(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(c) = this else { return Err(agent.type_error("Promise.resolve called on a non-object")) };
    let x = arg(args, 0);
    if agent.is_promise(x) {
        let Value::Object(xo) = x else { unreachable!() };
        let kc = agent.names.constructor;
        if matches!(agent.get_prop(xo, kc)?, Value::Object(xc) if xc == c) {
            return Ok(x);
        }
    }
    let (p, res, _) = agent.new_promise_capability(this)?;
    agent.call(res, Value::Undefined, &[x])?;
    Ok(p)
}

fn promise_static_reject(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (p, _, rej) = agent.new_promise_capability(this)?;
    agent.call(rej, Value::Undefined, &[arg(args, 0)])?;
    Ok(p)
}

fn promise_species(_: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(this)
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let op = agent.intrinsics.object_prototype;
    let pp = agent.new_object_of(Some(op), ObjectKind::Ordinary);
    agent.intrinsics.promise_prototype = pp;
    let promise = agent.new_native_function(promise_ctor, "Promise", 1, true);
    agent.intrinsics.promise = promise;
    agent.link_constructor(promise, pp);
    agent.define_value(g, "Promise", Value::Object(promise), Attrs::data(true, false, true));
    for (name, f, len) in [("then", promise_then as NativeFn, 2), ("catch", promise_catch, 1)] {
        agent.define_builtin(pp, name, f, len);
    }
    for (name, f, len) in [("resolve", promise_static_resolve as NativeFn, 1), ("reject", promise_static_reject, 1)] {
        agent.define_builtin(promise, name, f, len);
    }
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let s = agent.string("Promise");
    agent.heap.own_put(pp, tag, Attrs::data(false, false, true), PropValue::Data(s));
    // get Promise [ %Symbol.species% ] (27.2.4.8)
    let getter = agent.new_native_function(promise_species, "get [Symbol.species]", 0, false);
    let ks = PropertyKey::Symbol(agent.symbols.species);
    agent.heap.own_put(promise, ks, Attrs::accessor(false, true), PropValue::Accessor { get: Some(getter), set: None });
}

// ------------------------------------------------------------------- combinators (27.2.4)

const ALL: u8 = 0;
const ALL_SETTLED: u8 = 1;
const ANY: u8 = 2;
const RACE: u8 = 3;

fn new_counter(agent: &mut Agent, n: f64) -> Value {
    Value::Object(agent.new_object_of(None, ObjectKind::Primitive(Value::Number(n))))
}

/// Adds `d` to a counter object and gives the new count.
fn bump(agent: &mut Agent, c: Value, d: f64) -> f64 {
    let Value::Object(o) = c else { unreachable!() };
    let n = match agent.heap.obj(o).kind {
        ObjectKind::Primitive(Value::Number(n)) => n + d,
        _ => unreachable!(),
    };
    agent.heap.obj_mut(o).kind = ObjectKind::Primitive(Value::Number(n));
    n
}

/// A list kept in an internal array without a prototype (nothing a script can reach).
fn list_set(agent: &mut Agent, list: Value, i: u32, v: Value) -> JsResult<()> {
    let Value::Object(a) = list else { unreachable!() };
    agent.create_data_property_or_throw(a, PropertyKey::Index(i), v)
}

fn list_to_array(agent: &mut Agent, list: Value) -> JsResult<Value> {
    let Value::Object(a) = list else { unreachable!() };
    let n = agent.array_length(a);
    let mut items = Vec::with_capacity(n as usize);
    for i in 0..n {
        items.push(agent.get_prop(a, PropertyKey::Index(i))?);
    }
    Ok(Value::Object(agent.create_array_from_list(&items)))
}

/// Invoke(v, "then", args).
fn invoke_then(agent: &mut Agent, v: Value, args: &[Value]) -> JsResult<Value> {
    let o = agent.to_object(v)?;
    let kt = agent.heap.key("then");
    let then = agent.get(o, kt, v)?;
    agent.call(then, v, args)
}

/// An element function's [[AlreadyCalled]] (slot 4): true the second time.
fn called_before(agent: &mut Agent, flag: Value) -> bool {
    let Value::Object(f) = flag else { unreachable!() };
    if let ObjectKind::Primitive(Value::Bool(true)) = agent.heap.obj(f).kind {
        return true;
    }
    agent.heap.obj_mut(f).kind = ObjectKind::Primitive(Value::Bool(true));
    false
}

/// AggregateError(errors) for Promise.any (27.2.4.3.1 step 3.b).
fn aggregate_error(agent: &mut Agent, errors: Value) -> Value {
    let p = agent.intrinsics.aggregate_error_prototype;
    let e = agent.new_object_of(Some(p), ObjectKind::Error);
    let ke = agent.heap.key("errors");
    agent.heap.own_put(e, ke, Attrs::data(true, false, true), PropValue::Data(errors));
    Value::Object(e)
}

/// The resolve and reject element functions: slots [index, list, settle, remaining, called,
/// which (0 all, 1 allSettled fulfilled, 2 allSettled rejected, 3 any rejected)], and for
/// allKeyed / allSettledKeyed a seventh, the list of keys.
fn element_function(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let s = slots(agent, f);
    if called_before(agent, s[4]) {
        return Ok(Value::Undefined);
    }
    let Value::Number(index) = s[0] else { unreachable!() };
    let Value::Number(which) = s[5] else { unreachable!() };
    let x = arg(args, 0);
    let value = match which as u8 {
        1 | 2 => {
            let op = agent.intrinsics.object_prototype;
            let o = agent.new_object_of(Some(op), ObjectKind::Ordinary);
            let status = agent.string(if which == 1.0 { "fulfilled" } else { "rejected" });
            let ks = agent.heap.key("status");
            agent.create_data_property_or_throw(o, ks, status)?;
            let kv = agent.heap.key(if which == 1.0 { "value" } else { "reason" });
            agent.create_data_property_or_throw(o, kv, x)?;
            Value::Object(o)
        }
        _ => x,
    };
    list_set(agent, s[1], index as u32, value)?;
    if bump(agent, s[3], -1.0) == 0.0 {
        let v = match s.get(6) {
            Some(&keys) => keyed_result(agent, keys, s[1])?,
            None => {
                let arr = list_to_array(agent, s[1])?;
                if which == 3.0 { aggregate_error(agent, arr) } else { arr }
            }
        };
        agent.call(s[2], Value::Undefined, &[v])?;
    }
    Ok(Value::Undefined)
}

/// CreateKeyedPromiseCombinatorResultObject: a null-prototype object of keys and values.
fn keyed_result(agent: &mut Agent, keys: Value, values: Value) -> JsResult<Value> {
    let (Value::Object(ka), Value::Object(va)) = (keys, values) else { unreachable!() };
    let n = agent.array_length(ka);
    let obj = agent.new_object_of(None, ObjectKind::Ordinary);
    for i in 0..n {
        let k = agent.get_prop(ka, PropertyKey::Index(i))?;
        let v = agent.get_prop(va, PropertyKey::Index(i))?;
        let key = agent.to_property_key(k)?;
        agent.create_data_property_or_throw(obj, key, v)?;
    }
    Ok(Value::Object(obj))
}

/// PerformPromiseAllKeyed (await-dictionary): every own enumerable property of `promises`.
fn perform_keyed(agent: &mut Agent, promises: ObjRef, c: Value, cap: (Value, Value, Value), promise_resolve: Value, settled: bool) -> JsResult<Value> {
    let all_keys = agent.own_property_keys(promises)?;
    let keys = Value::Object(agent.array_create(0.0, None)?);
    let values = Value::Object(agent.array_create(0.0, None)?);
    let remaining = new_counter(agent, 1.0);
    let mut index = 0u32;
    for key in all_keys {
        agent.native_step()?;
        let Some(desc) = agent.get_own_property(promises, key)? else { continue };
        if desc.enumerable != Some(true) {
            continue;
        }
        let value = agent.get_prop(promises, key)?;
        let kv = agent.heap.key_to_value(key);
        list_set(agent, keys, index, kv)?;
        list_set(agent, values, index, Value::Undefined)?;
        let next_promise = agent.call(promise_resolve, c, &[value])?;
        let flag = Value::Object(agent.new_object_of(None, ObjectKind::Primitive(Value::Bool(false))));
        let element = |agent: &mut Agent, which: f64| {
            let slots = vec![Value::Number(index as f64), values, cap.1, remaining, flag, Value::Number(which), keys];
            Value::Object(agent.new_closure(element_function, slots, 1))
        };
        let (on_f, on_r) = if settled { (element(agent, 1.0), element(agent, 2.0)) } else { (element(agent, 0.0), cap.2) };
        bump(agent, remaining, 1.0);
        invoke_then(agent, next_promise, &[on_f, on_r])?;
        index += 1;
    }
    if bump(agent, remaining, -1.0) == 0.0 {
        let r = keyed_result(agent, keys, values)?;
        agent.call(cap.1, Value::Undefined, &[r])?;
    }
    Ok(cap.0)
}

/// Promise.allKeyed / allSettledKeyed (promises).
fn keyed_combinator(agent: &mut Agent, this: Value, args: &[Value], settled: bool) -> JsResult<Value> {
    let cap = agent.new_promise_capability(this)?;
    let Value::Object(c) = this else { unreachable!() };
    let kr = agent.heap.key("resolve");
    let pr = match agent.get_prop(c, kr) {
        Ok(v) if agent.is_callable(v) => v,
        Ok(_) => {
            let e = agent.type_error("Promise resolve is not a function");
            agent.call(cap.2, Value::Undefined, &[e])?;
            return Ok(cap.0);
        }
        Err(e) => {
            agent.call(cap.2, Value::Undefined, &[e])?;
            return Ok(cap.0);
        }
    };
    let Value::Object(promises) = arg(args, 0) else {
        let e = agent.type_error("Promise.allKeyed: the argument must be an object");
        agent.call(cap.2, Value::Undefined, &[e])?;
        return Ok(cap.0);
    };
    match perform_keyed(agent, promises, this, cap, pr, settled) {
        Ok(v) => Ok(v),
        Err(e) => {
            if agent.vm.aborting {
                return Err(e);
            }
            agent.call(cap.2, Value::Undefined, &[e])?;
            Ok(cap.0)
        }
    }
}

fn promise_all_keyed(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    keyed_combinator(agent, this, args, false)
}

fn promise_all_settled_keyed(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    keyed_combinator(agent, this, args, true)
}

/// PerformPromiseAll / AllSettled / Any / Race (27.2.4.1.2, 2.1, 3.1, 5.1).
fn perform_combinator(agent: &mut Agent, rec: ObjRef, c: Value, cap: (Value, Value, Value), promise_resolve: Value, kind: u8) -> JsResult<Value> {
    let empty = agent.array_create(0.0, None)?;
    let list = Value::Object(empty);
    let remaining = new_counter(agent, 1.0);
    let mut index = 0u32;
    loop {
        let Some(next) = agent.iterator_step_value(rec)? else {
            if kind != RACE && bump(agent, remaining, -1.0) == 0.0 {
                let arr = list_to_array(agent, list)?;
                if kind == ANY {
                    let e = aggregate_error(agent, arr);
                    agent.call(cap.2, Value::Undefined, &[e])?;
                } else {
                    agent.call(cap.1, Value::Undefined, &[arr])?;
                }
            }
            return Ok(cap.0);
        };
        let next_promise = agent.call(promise_resolve, c, &[next])?;
        if kind == RACE {
            invoke_then(agent, next_promise, &[cap.1, cap.2])?;
            continue;
        }
        list_set(agent, list, index, Value::Undefined)?;
        let element = |agent: &mut Agent, settle: Value, which: f64, flag: Value| {
            let f = agent.new_closure(element_function, vec![Value::Number(index as f64), list, settle, remaining, flag, Value::Number(which)], 1);
            Value::Object(f)
        };
        let flag = Value::Object(agent.new_object_of(None, ObjectKind::Primitive(Value::Bool(false))));
        let (on_f, on_r) = match kind {
            ALL => (element(agent, cap.1, 0.0, flag), cap.2),
            ALL_SETTLED => (element(agent, cap.1, 1.0, flag), element(agent, cap.1, 2.0, flag)),
            _ => (cap.1, element(agent, cap.2, 3.0, flag)),
        };
        bump(agent, remaining, 1.0);
        invoke_then(agent, next_promise, &[on_f, on_r])?;
        index += 1;
    }
}

fn combinator(agent: &mut Agent, this: Value, args: &[Value], kind: u8) -> JsResult<Value> {
    let cap = agent.new_promise_capability(this)?;
    let Value::Object(c) = this else { unreachable!() };
    let kr = agent.heap.key("resolve");
    // GetPromiseResolve, then GetIterator: each IfAbruptRejectPromise.
    let pr = match agent.get_prop(c, kr) {
        Ok(v) if agent.is_callable(v) => v,
        Ok(_) => {
            let e = agent.type_error("Promise resolve is not a function");
            agent.call(cap.2, Value::Undefined, &[e])?;
            return Ok(cap.0);
        }
        Err(e) => {
            agent.call(cap.2, Value::Undefined, &[e])?;
            return Ok(cap.0);
        }
    };
    let rec = match agent.get_iterator(arg(args, 0)) {
        Ok(r) => r,
        Err(e) => {
            agent.call(cap.2, Value::Undefined, &[e])?;
            return Ok(cap.0);
        }
    };
    match perform_combinator(agent, rec, this, cap, pr, kind) {
        Ok(v) => Ok(v),
        Err(e) => {
            let _ = agent.iterator_close(rec, false);
            agent.call(cap.2, Value::Undefined, &[e])?;
            Ok(cap.0)
        }
    }
}

fn promise_all(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    combinator(agent, this, args, ALL)
}

fn promise_all_settled(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    combinator(agent, this, args, ALL_SETTLED)
}

fn promise_any(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    combinator(agent, this, args, ANY)
}

fn promise_race(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    combinator(agent, this, args, RACE)
}

/// Promise.withResolvers (27.2.4.9).
/// Promise.try (27.2.4.8, as of 2026): calls the callback now. What it returns goes through
/// PromiseResolve(C, value), so a promise of C comes back as it is; a throw rejects a new one.
fn promise_try(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !matches!(this, Value::Object(_)) {
        return Err(agent.type_error("Promise.try called on a non-object"));
    }
    let f = arg(args, 0);
    let rest = args.get(1..).unwrap_or(&[]);
    match agent.call(f, Value::Undefined, rest) {
        Ok(v) => promise_static_resolve(agent, this, &[v], None),
        Err(e) => {
            if agent.vm.aborting {
                return Err(e);
            }
            let (p, _, rej) = agent.new_promise_capability(this)?;
            agent.call(rej, Value::Undefined, &[e])?;
            Ok(p)
        }
    }
}

fn promise_with_resolvers(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (p, res, rej) = agent.new_promise_capability(this)?;
    let op = agent.intrinsics.object_prototype;
    let o = agent.new_object_of(Some(op), ObjectKind::Ordinary);
    for (k, v) in [("promise", p), ("resolve", res), ("reject", rej)] {
        let key = agent.heap.key(k);
        agent.create_data_property_or_throw(o, key, v)?;
    }
    Ok(Value::Object(o))
}

/// PromiseResolve(C, x) (27.2.4.7.1).
fn promise_resolve_with(agent: &mut Agent, c: Value, x: Value) -> JsResult<Value> {
    if let Value::Object(xo) = x {
        if agent.is_promise(x) {
            let kc = agent.names.constructor;
            let xc = agent.get_prop(xo, kc)?;
            if matches!((xc, c), (Value::Object(a), Value::Object(b)) if a == b) {
                return Ok(x);
            }
        }
    }
    let (p, res, _) = agent.new_promise_capability(c)?;
    agent.call(res, Value::Undefined, &[x])?;
    Ok(p)
}

/// Then Finally / Catch Finally (27.2.5.3.1-2): slots [onFinally, C, is catch].
fn finally_function(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let s = slots(agent, f);
    let result = agent.call(s[0], Value::Undefined, &[])?;
    let p = promise_resolve_with(agent, s[1], result)?;
    let thunk = agent.new_closure(finally_thunk, vec![arg(args, 0), s[2]], 0);
    invoke_then(agent, p, &[Value::Object(thunk)])
}

/// Returns the value, or throws the reason (slots [value, is catch]).
fn finally_thunk(agent: &mut Agent, f: ObjRef, _: Value, _: &[Value]) -> JsResult<Value> {
    let s = slots(agent, f);
    if matches!(s[1], Value::Bool(true)) {
        return Err(s[0]);
    }
    Ok(s[0])
}

fn promise_finally(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(p) = this else { return Err(agent.type_error("Promise.prototype.finally called on a non-object")) };
    let c = species_constructor(agent, p)?;
    let on_finally = arg(args, 0);
    let (then_f, catch_f) = if !agent.is_callable(on_finally) {
        (on_finally, on_finally)
    } else {
        let t = agent.new_closure(finally_function, vec![on_finally, c, Value::Bool(false)], 1);
        let k = agent.new_closure(finally_function, vec![on_finally, c, Value::Bool(true)], 1);
        (Value::Object(t), Value::Object(k))
    };
    invoke_then(agent, this, &[then_f, catch_f])
}

/// AggregateError (20.5.7.1).
fn aggregate_error_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let fallback = agent.intrinsics.aggregate_error_prototype;
    let proto = match nt {
        Some(nt) => {
            let kp = agent.names.prototype;
            match agent.get_prop(nt, kp)? {
                Value::Object(p) => p,
                _ => fallback,
            }
        }
        None => fallback,
    };
    let o = agent.new_object_of(Some(proto), ObjectKind::Error);
    let message = arg(args, 1);
    if !message.is_undefined() {
        let m = agent.to_string(message)?;
        let km = agent.names.message;
        agent.heap.own_put(o, km, Attrs::data(true, false, true), PropValue::Data(Value::String(m)));
    }
    if let Value::Object(options) = arg(args, 2) {
        let kc = agent.heap.key("cause");
        if agent.has_property(options, kc)? {
            let cause = agent.get_prop(options, kc)?;
            agent.heap.own_put(o, kc, Attrs::data(true, false, true), PropValue::Data(cause));
        }
    }
    let rec = agent.get_iterator(arg(args, 0))?;
    let list = agent.iterator_to_array(rec)?;
    let ke = agent.heap.key("errors");
    agent.heap.own_put(o, ke, Attrs::data(true, false, true), PropValue::Data(Value::Object(list)));
    Ok(Value::Object(o))
}

pub(crate) fn install_more(agent: &mut Agent, g: ObjRef) {
    let promise = agent.intrinsics.promise;
    let pp = agent.intrinsics.promise_prototype;
    for (name, f, len) in [
        ("all", promise_all as NativeFn, 1),
        ("allSettled", promise_all_settled, 1),
        ("any", promise_any, 1),
        ("race", promise_race, 1),
        ("withResolvers", promise_with_resolvers, 0),
        ("try", promise_try, 1),
        ("allKeyed", promise_all_keyed, 1),
        ("allSettledKeyed", promise_all_settled_keyed, 1),
    ] {
        agent.define_builtin(promise, name, f, len);
    }
    agent.define_builtin(pp, "finally", promise_finally, 1);
    // %AsyncFunction.prototype% (27.7.3): async functions inherit it.
    let fp = agent.intrinsics.function_prototype;
    let afp = agent.new_object_of(Some(fp), ObjectKind::Ordinary);
    agent.intrinsics.async_function_prototype = afp;
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let s = agent.string("AsyncFunction");
    agent.heap.own_put(afp, tag, Attrs::data(false, false, true), PropValue::Data(s));
    // AggregateError and its prototype (20.5.7).
    let ep = agent.intrinsics.error_prototype;
    let ap = agent.new_object_of(Some(ep), ObjectKind::Ordinary);
    agent.intrinsics.aggregate_error_prototype = ap;
    let wc = Attrs::data(true, false, true);
    let name = agent.string("AggregateError");
    let kn = agent.names.name;
    agent.heap.own_put(ap, kn, wc, PropValue::Data(name));
    let km = agent.names.message;
    let empty = agent.names.empty;
    agent.heap.own_put(ap, km, wc, PropValue::Data(Value::String(empty)));
    let ctor = agent.new_native_function(aggregate_error_ctor, "AggregateError", 2, true);
    let kerr = agent.heap.key("Error");
    if let Ok(Value::Object(error)) = agent.get_prop(g, kerr) {
        agent.heap.obj_mut(ctor).proto = Some(error);
    }
    agent.link_constructor(ctor, ap);
    agent.define_value(g, "AggregateError", Value::Object(ctor), wc);
}

// ------------------------------------------------------------------- %AsyncFromSyncIteratorPrototype% (27.1.6)

/// The sync record of an Async-from-Sync Iterator, and its iterator.
fn afs_record(agent: &Agent, this: Value) -> Option<(ObjRef, Value)> {
    let Value::Object(o) = this else { return None };
    let ObjectKind::AsyncFromSync(rec) = agent.heap.obj(o).kind else { return None };
    match &agent.heap.obj(rec).kind {
        ObjectKind::IterRecord(r) => Some((rec, r.iterator)),
        _ => None,
    }
}

fn rejected(agent: &mut Agent, p: ObjRef, e: Value) -> JsResult<Value> {
    agent.reject_promise(p, e);
    Ok(Value::Object(p))
}

/// AsyncFromSyncIteratorContinuation (27.1.6.4).
fn afs_continuation(agent: &mut Agent, result: Value, p: ObjRef, rec: ObjRef, close_on_rejection: bool) -> JsResult<Value> {
    let Value::Object(ro) = result else {
        let e = agent.type_error("Iterator result is not an object");
        return rejected(agent, p, e);
    };
    let kd = agent.heap.key("done");
    let done = match agent.get_prop(ro, kd) {
        Ok(d) => agent.to_boolean(d),
        Err(e) => return rejected(agent, p, e),
    };
    let kv = agent.heap.key("value");
    let value = match agent.get_prop(ro, kv) {
        Ok(v) => v,
        Err(e) => return rejected(agent, p, e),
    };
    let wrapper = match agent.promise_resolve_intrinsic(value) {
        Ok(w) => w,
        Err(e) => {
            if !done && close_on_rejection {
                let _ = agent.iterator_close(rec, false);
            }
            return rejected(agent, p, e);
        }
    };
    let unwrap = agent.new_closure(afs_unwrap, vec![Value::Bool(done)], 1);
    let on_rejected = if done || !close_on_rejection {
        ReactionHandler::Empty
    } else {
        ReactionHandler::Js(Value::Object(agent.new_closure(afs_close, vec![Value::Object(rec)], 1)))
    };
    let (res, rej) = agent.create_resolving_functions(p);
    agent.perform_promise_then(wrapper, ReactionHandler::Js(Value::Object(unwrap)), on_rejected, Some((Value::Object(p), Value::Object(res), Value::Object(rej))));
    Ok(Value::Object(p))
}

fn afs_unwrap(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let done = matches!(slots(agent, f)[0], Value::Bool(true));
    Ok(agent.iter_result(arg(args, 0), done))
}

fn afs_close(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    if let Value::Object(rec) = slots(agent, f)[0] {
        let _ = agent.iterator_close(rec, false);
    }
    Err(arg(args, 0))
}

fn afs_next(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let p = agent.new_promise(None);
    let Some((rec, it)) = afs_record(agent, this) else {
        let e = agent.type_error("not an Async-from-Sync Iterator");
        return rejected(agent, p, e);
    };
    let next = match &agent.heap.obj(rec).kind {
        ObjectKind::IterRecord(r) => r.next,
        _ => unreachable!(),
    };
    let r = if args.is_empty() { agent.call(next, it, &[]) } else { agent.call(next, it, &args[..1]) };
    match r {
        Ok(v) => afs_continuation(agent, v, p, rec, true),
        Err(e) => rejected(agent, p, e),
    }
}

fn afs_return(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let p = agent.new_promise(None);
    let Some((rec, it)) = afs_record(agent, this) else {
        let e = agent.type_error("not an Async-from-Sync Iterator");
        return rejected(agent, p, e);
    };
    let Value::Object(ito) = it else { unreachable!() };
    let kr = agent.heap.key("return");
    let m = match agent.get_method(ito, kr, it) {
        Ok(m) => m,
        Err(e) => return rejected(agent, p, e),
    };
    let Some(m) = m else {
        let r = agent.iter_result(arg(args, 0), true);
        agent.resolve_promise(p, r);
        return Ok(Value::Object(p));
    };
    let r = if args.is_empty() { agent.call(m, it, &[]) } else { agent.call(m, it, &args[..1]) };
    match r {
        Ok(v) => afs_continuation(agent, v, p, rec, false),
        Err(e) => rejected(agent, p, e),
    }
}

fn afs_throw(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let p = agent.new_promise(None);
    let Some((rec, it)) = afs_record(agent, this) else {
        let e = agent.type_error("not an Async-from-Sync Iterator");
        return rejected(agent, p, e);
    };
    let Value::Object(ito) = it else { unreachable!() };
    let kt = agent.heap.key("throw");
    let m = match agent.get_method(ito, kt, it) {
        Ok(m) => m,
        Err(e) => return rejected(agent, p, e),
    };
    let Some(m) = m else {
        // No throw: the sync iterator is closed, then a TypeError (step 7).
        let e = match agent.iterator_close(rec, true) {
            Err(e) => e,
            Ok(()) => agent.type_error("The iterator does not provide a 'throw' method"),
        };
        return rejected(agent, p, e);
    };
    match agent.call(m, it, &[arg(args, 0)]) {
        Ok(v) => afs_continuation(agent, v, p, rec, true),
        Err(e) => rejected(agent, p, e),
    }
}

pub(crate) fn install_async_from_sync(agent: &mut Agent, async_iterator_prototype: ObjRef) {
    let p = agent.new_object_of(Some(async_iterator_prototype), ObjectKind::Ordinary);
    agent.intrinsics.async_from_sync_iterator_prototype = p;
    for (name, f) in [("next", afs_next as NativeFn), ("return", afs_return), ("throw", afs_throw)] {
        agent.define_builtin(p, name, f, 1);
    }
}
