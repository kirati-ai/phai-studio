//! Promise (27.2): its objects, reactions and jobs, and the steps `await` stands on.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). MIT licensed.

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
            ReactionHandler::Await(g) => out.push(g.0),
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
}

impl Job {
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
        while let Some(job) = self.vm.jobs.pop_front() {
            if self.vm.aborting {
                self.vm.jobs.clear();
                return;
            }
            let _ = self.run_job(job);
        }
    }

    fn run_job(&mut self, job: Job) -> JsResult<()> {
        match job {
            Job::ResolveThenable { promise, thenable, then } => {
                let (res, rej) = self.create_resolving_functions(promise);
                if let Err(e) = self.call(then, thenable, &[Value::Object(res), Value::Object(rej)]) {
                    self.call(Value::Object(rej), Value::Undefined, &[e])?;
                }
                Ok(())
            }
            Job::Reaction { reaction, argument, rejected } => {
                let result = match reaction.handler {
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
    let kp = agent.names.prototype;
    let proto = match agent.get_prop(nt, kp)? {
        Value::Object(p) => p,
        _ => agent.intrinsics.promise_prototype,
    };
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
