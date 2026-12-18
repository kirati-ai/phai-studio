//! SuppressedError, DisposableStack and AsyncDisposableStack (Explicit Resource Management,
//! ES2026: 20.5.x, 27.3, 27.4).
//!
//! A stack's resources are disposed in reverse order; when one throws while an earlier error is
//! already pending, the two are wrapped in a SuppressedError (the newer as `error`, the older as
//! `suppressed`). disposeAsync awaits each resource in turn through promise reactions, the state
//! kept in an inner stack object, so a long stack needs no native recursion.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::{Handle, ObjRef};
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

use super::promise::ReactionHandler;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// How a resource is disposed of.
#[derive(Clone, Copy)]
pub enum How {
    /// use(): `method` called with the value as `this`.
    Use,
    /// adopt(): `method(value)`.
    Adopt,
    /// defer(): `method()`.
    Defer,
    /// An async stack's use(null): nothing to call, but one await all the same.
    Nothing,
    /// An async stack's use() of a value with only @@dispose: called, its result ignored.
    SyncInAsync,
    /// `await using` of a value with @@asyncDispose: called, its result awaited.
    UseAwait,
}

#[derive(Clone, Copy)]
pub struct Resource {
    value: Value,
    method: Value,
    how: How,
}

/// [[DisposableState]] and [[DisposeCapability]]; `error` is the completion so far while an
/// async disposal runs.
pub struct DisposeData {
    pub is_async: bool,
    pub disposed: bool,
    pub resources: Vec<Resource>,
    pub error: Option<Value>,
    /// DisposeResources' needsAwait and hasAwaited, while a `using` scope's resources go.
    pub needs_await: bool,
    pub has_awaited: bool,
}

impl DisposeData {
    fn new(is_async: bool) -> Self {
        DisposeData { is_async, disposed: false, resources: Vec::new(), error: None, needs_await: false, has_awaited: false }
    }

    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        for r in &self.resources {
            r.value.trace(out);
            r.method.trace(out);
        }
        if let Some(e) = self.error {
            e.trace(out);
        }
    }
}

// ---------------------------------------------------------------------------- SuppressedError

/// A SuppressedError (20.5.8.x): `error` thrown while `suppressed` was pending.
pub(crate) fn new_suppressed(agent: &mut Agent, error: Value, suppressed: Value) -> Value {
    let p = agent.intrinsics.suppressed_error_prototype;
    let o = agent.new_object_of(Some(p), ObjectKind::Error);
    let ke = agent.heap.key("error");
    let ks = agent.heap.key("suppressed");
    let a = Attrs::data(true, false, true);
    agent.heap.own_put(o, ke, a, PropValue::Data(error));
    agent.heap.own_put(o, ks, a, PropValue::Data(suppressed));
    Value::Object(o)
}

/// SuppressedError (error, suppressed, message).
fn suppressed_error_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let fallback = agent.intrinsics.suppressed_error_prototype;
    let nt = nt.or(agent.intrinsics.suppressed_error);
    let proto = super::array::proto_from_ctor(agent, nt, fallback)?;
    let o = agent.new_object_of(Some(proto), ObjectKind::Error);
    let a = Attrs::data(true, false, true);
    let message = arg(args, 2);
    if !message.is_undefined() {
        let m = agent.to_string(message)?;
        let km = agent.names.message;
        agent.heap.own_put(o, km, a, PropValue::Data(Value::String(m)));
    }
    let ke = agent.heap.key("error");
    let ks = agent.heap.key("suppressed");
    agent.define_property_or_throw(o, ke, crate::runtime::ops::PropertyDescriptor::data(arg(args, 0), true, false, true))?;
    agent.define_property_or_throw(o, ks, crate::runtime::ops::PropertyDescriptor::data(arg(args, 1), true, false, true))?;
    Ok(Value::Object(o))
}

// ---------------------------------------------------------------------------- `using` scopes

/// The [[DisposeCapability]] of a scope with `using` declarations (NewDisposeCapability): an
/// inner stack object the scope's code keeps in a slot of its operand stack.
pub(crate) fn new_capability(agent: &mut Agent) -> ObjRef {
    agent.new_object_of(None, ObjectKind::DisposableStack(Box::new(DisposeData::new(false))))
}

/// AddDisposableResource (`using` with the sync-dispose hint, `await using` with async-dispose):
/// GetDisposeMethod and CreateDisposableResource, then onto the scope's stack.
pub(crate) fn add_resource(agent: &mut Agent, cap: ObjRef, v: Value, is_async: bool) -> JsResult<()> {
    let r = match v {
        // `await using x = null` still awaits once at the scope's end (needsAwait).
        Value::Undefined | Value::Null if is_async => Resource { value: Value::Undefined, method: Value::Undefined, how: How::Nothing },
        Value::Undefined | Value::Null => return Ok(()),
        Value::Object(vo) => {
            let mut how = if is_async { How::UseAwait } else { How::Use };
            let mut method = None;
            if is_async {
                let k = PropertyKey::Symbol(agent.symbols.async_dispose);
                method = agent.get_method(vo, k, v)?;
            }
            if method.is_none() {
                let k = PropertyKey::Symbol(agent.symbols.dispose);
                method = agent.get_method(vo, k, v)?;
                if is_async {
                    how = How::SyncInAsync;
                }
            }
            let Some(method) = method else {
                return Err(agent.type_error("the resource has no Symbol.dispose method"));
            };
            Resource { value: v, method, how }
        }
        _ => return Err(agent.type_error("a disposable resource must be an object")),
    };
    data_of(agent, cap).resources.push(r);
    Ok(())
}

/// What DisposeResources asks of the code after a step.
pub(crate) enum DisposeStep {
    /// Await this value, then go on (a rejection is the resource's error).
    Await(Value),
    Done,
}

/// DisposeResources (`using` scopes), up to the next Await: resources go in reverse order;
/// an error thrown while another is pending becomes a SuppressedError over it. `pending` is
/// the scope's completion as an error (None when it is not a throw).
pub(crate) fn dispose_step(agent: &mut Agent, cap: ObjRef, pending: &mut Option<Value>) -> JsResult<DisposeStep> {
    loop {
        agent.native_step()?;
        let d = data_of(agent, cap);
        let Some(r) = d.resources.pop() else {
            if d.needs_await && !d.has_awaited {
                d.needs_await = false;
                d.has_awaited = true;
                return Ok(DisposeStep::Await(Value::Undefined));
            }
            return Ok(DisposeStep::Done);
        };
        match r.how {
            How::Nothing => d.needs_await = true,
            How::UseAwait | How::SyncInAsync => {
                d.has_awaited = true;
                match call_resource(agent, r) {
                    Ok(v) => return Ok(DisposeStep::Await(if matches!(r.how, How::UseAwait) { v } else { Value::Undefined })),
                    Err(e) if agent.vm.aborting => return Err(e),
                    // The closure of GetDisposeMethod gives a rejected promise, awaited too.
                    Err(e) if matches!(r.how, How::SyncInAsync) => {
                        let p = agent.new_promise(None);
                        agent.reject_promise(p, e);
                        return Ok(DisposeStep::Await(Value::Object(p)));
                    }
                    Err(e) => *pending = Some(merge(agent, pending.take(), e)),
                }
            }
            _ => {
                if d.needs_await && !d.has_awaited {
                    // A sync resource after an awaited null one: one Await first.
                    d.needs_await = false;
                    d.resources.push(r);
                    return Ok(DisposeStep::Await(Value::Undefined));
                }
                if let Err(e) = call_resource(agent, r) {
                    if agent.vm.aborting {
                        return Err(e);
                    }
                    *pending = Some(merge(agent, pending.take(), e));
                }
            }
        }
    }
}

/// An awaited resource rejected: its reason joins the completion.
pub(crate) fn merge_pending(agent: &mut Agent, pending: Option<Value>, e: Value) -> Value {
    merge(agent, pending, e)
}

// ---------------------------------------------------------------------------- stacks

fn data_of(agent: &mut Agent, o: ObjRef) -> &mut DisposeData {
    match &mut agent.heap.obj_mut(o).kind {
        ObjectKind::DisposableStack(d) => d,
        _ => unreachable!("a disposable stack"),
    }
}

fn this_stack(agent: &mut Agent, this: Value, is_async: bool, method: &str) -> JsResult<ObjRef> {
    let name = if is_async { "AsyncDisposableStack" } else { "DisposableStack" };
    match this {
        Value::Object(o) if matches!(&agent.heap.obj(o).kind, ObjectKind::DisposableStack(d) if d.is_async == is_async) => Ok(o),
        _ => Err(agent.type_error(&format!("{name}.prototype.{method} called on an incompatible receiver"))),
    }
}

/// The stack, and a ReferenceError if it is disposed already.
fn live_stack(agent: &mut Agent, this: Value, is_async: bool, method: &str) -> JsResult<ObjRef> {
    let o = this_stack(agent, this, is_async, method)?;
    if data_of(agent, o).disposed {
        let p = agent.intrinsics.reference_error_prototype;
        let name = if is_async { "AsyncDisposableStack" } else { "DisposableStack" };
        return Err(agent.new_error(p, &format!("{name}.prototype.{method}: the stack is already disposed")));
    }
    Ok(o)
}

fn stack_ctor(agent: &mut Agent, nt: Option<ObjRef>, is_async: bool) -> JsResult<Value> {
    let name = if is_async { "AsyncDisposableStack" } else { "DisposableStack" };
    let Some(nt) = nt else { return Err(agent.type_error(&format!("Constructor {name} requires 'new'"))) };
    let fallback =
        if is_async { agent.intrinsics.async_disposable_stack_prototype } else { agent.intrinsics.disposable_stack_prototype };
    let proto = super::array::proto_from_ctor(agent, Some(nt), fallback)?;
    Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::DisposableStack(Box::new(DisposeData::new(is_async))))))
}

fn sync_ctor(agent: &mut Agent, _: Value, _: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    stack_ctor(agent, nt, false)
}
fn async_ctor(agent: &mut Agent, _: Value, _: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    stack_ctor(agent, nt, true)
}

/// use (27.3.3.x, 27.4.3.x): GetDisposeMethod then AddDisposableResource.
fn use_(agent: &mut Agent, this: Value, args: &[Value], is_async: bool) -> JsResult<Value> {
    let o = live_stack(agent, this, is_async, "use")?;
    let v = arg(args, 0);
    let r = match v {
        Value::Undefined | Value::Null if is_async => Resource { value: Value::Undefined, method: Value::Undefined, how: How::Nothing },
        Value::Undefined | Value::Null => return Ok(v),
        Value::Object(vo) => {
            let mut how = How::Use;
            let mut method = None;
            if is_async {
                let k = PropertyKey::Symbol(agent.symbols.async_dispose);
                method = agent.get_method(vo, k, v)?;
            }
            if method.is_none() {
                let k = PropertyKey::Symbol(agent.symbols.dispose);
                method = agent.get_method(vo, k, v)?;
                if is_async {
                    how = How::SyncInAsync;
                }
            }
            let Some(method) = method else {
                return Err(agent.type_error("the resource has no Symbol.dispose method"));
            };
            Resource { value: v, method, how }
        }
        _ => return Err(agent.type_error("a disposable resource must be an object")),
    };
    data_of(agent, o).resources.push(r);
    Ok(v)
}

fn adopt(agent: &mut Agent, this: Value, args: &[Value], is_async: bool) -> JsResult<Value> {
    let o = live_stack(agent, this, is_async, "adopt")?;
    let f = arg(args, 1);
    if !agent.is_callable(f) {
        return Err(agent.type_error("adopt: onDispose is not a function"));
    }
    data_of(agent, o).resources.push(Resource { value: arg(args, 0), method: f, how: How::Adopt });
    Ok(arg(args, 0))
}

fn defer(agent: &mut Agent, this: Value, args: &[Value], is_async: bool) -> JsResult<Value> {
    let o = live_stack(agent, this, is_async, "defer")?;
    let f = arg(args, 0);
    if !agent.is_callable(f) {
        return Err(agent.type_error("defer: onDispose is not a function"));
    }
    data_of(agent, o).resources.push(Resource { value: Value::Undefined, method: f, how: How::Defer });
    Ok(Value::Undefined)
}

/// move (27.3.3.x): a new stack of the intrinsic's prototype takes the resources.
fn move_(agent: &mut Agent, this: Value, is_async: bool) -> JsResult<Value> {
    let o = live_stack(agent, this, is_async, "move")?;
    let d = data_of(agent, o);
    let resources = std::mem::take(&mut d.resources);
    d.disposed = true;
    let proto =
        if is_async { agent.intrinsics.async_disposable_stack_prototype } else { agent.intrinsics.disposable_stack_prototype };
    let mut nd = DisposeData::new(is_async);
    nd.resources = resources;
    Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::DisposableStack(Box::new(nd)))))
}

fn disposed(agent: &mut Agent, this: Value, is_async: bool) -> JsResult<Value> {
    let o = this_stack(agent, this, is_async, "disposed")?;
    Ok(Value::Bool(data_of(agent, o).disposed))
}

/// Calls one resource's method (Dispose, 27.x): its result (to await, for an async stack).
fn call_resource(agent: &mut Agent, r: Resource) -> JsResult<Value> {
    match r.how {
        How::Use | How::UseAwait => agent.call(r.method, r.value, &[]),
        How::Adopt => agent.call(r.method, Value::Undefined, &[r.value]),
        How::Defer => agent.call(r.method, Value::Undefined, &[]),
        How::Nothing => Ok(Value::Undefined),
        How::SyncInAsync => {
            agent.call(r.method, r.value, &[])?;
            Ok(Value::Undefined)
        }
    }
}

/// Folds a new error into the completion so far.
fn merge(agent: &mut Agent, so_far: Option<Value>, e: Value) -> Value {
    match so_far {
        Some(older) => new_suppressed(agent, e, older),
        None => e,
    }
}

/// DisposableStack.prototype.dispose (27.3.3.x): DisposeResources, sync.
fn dispose(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_stack(agent, this, false, "dispose")?;
    let d = data_of(agent, o);
    if d.disposed {
        return Ok(Value::Undefined);
    }
    d.disposed = true;
    let mut error: Option<Value> = None;
    while let Some(r) = data_of(agent, o).resources.pop() {
        agent.native_step()?;
        if let Err(e) = call_resource(agent, r) {
            if agent.vm.aborting {
                return Err(e);
            }
            error = Some(merge(agent, error, e));
        }
    }
    match error {
        Some(e) => Err(e),
        None => Ok(Value::Undefined),
    }
}

fn closure_slots(agent: &Agent, f: ObjRef) -> Vec<Value> {
    match &agent.heap.obj(f).kind {
        ObjectKind::Closure(c) => c.slots.clone(),
        _ => Vec::new(),
    }
}

/// One step of an async disposal: dispose resources until one must be awaited, or finish.
/// `state` is the inner stack; `res` / `rej` settle disposeAsync's promise.
fn async_step(agent: &mut Agent, state: ObjRef, res: Value, rej: Value) -> JsResult<()> {
    loop {
        agent.native_step()?;
        let Some(r) = data_of(agent, state).resources.pop() else {
            return match data_of(agent, state).error.take() {
                Some(e) => agent.call(rej, Value::Undefined, &[e]).map(|_| ()),
                None => agent.call(res, Value::Undefined, &[Value::Undefined]).map(|_| ()),
            };
        };
        let awaited = call_resource(agent, r).and_then(|v| agent.promise_resolve_intrinsic(v));
        match awaited {
            Ok(p) => {
                let slots = vec![Value::Object(state), res, rej];
                let on_ok = agent.new_closure(async_fulfilled, slots.clone(), 1);
                let on_err = agent.new_closure(async_rejected, slots, 1);
                agent.perform_promise_then(p, ReactionHandler::Js(Value::Object(on_ok)), ReactionHandler::Js(Value::Object(on_err)), None);
                return Ok(());
            }
            Err(e) => {
                if agent.vm.aborting {
                    return Err(e);
                }
                let so_far = data_of(agent, state).error.take();
                let m = merge(agent, so_far, e);
                data_of(agent, state).error = Some(m);
            }
        }
    }
}

fn async_fulfilled(agent: &mut Agent, f: ObjRef, _: Value, _: &[Value]) -> JsResult<Value> {
    let s = closure_slots(agent, f);
    let Value::Object(state) = s[0] else { unreachable!() };
    async_step(agent, state, s[1], s[2])?;
    Ok(Value::Undefined)
}

fn async_rejected(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let s = closure_slots(agent, f);
    let Value::Object(state) = s[0] else { unreachable!() };
    let so_far = data_of(agent, state).error.take();
    let m = merge(agent, so_far, arg(args, 0));
    data_of(agent, state).error = Some(m);
    async_step(agent, state, s[1], s[2])?;
    Ok(Value::Undefined)
}

/// AsyncDisposableStack.prototype.disposeAsync (27.4.3.x).
fn dispose_async(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let pc = Value::Object(agent.intrinsics.promise);
    let (p, res, rej) = agent.new_promise_capability(pc)?;
    let o = match this_stack(agent, this, true, "disposeAsync") {
        Ok(o) => o,
        Err(e) => {
            agent.call(rej, Value::Undefined, &[e])?;
            return Ok(p);
        }
    };
    let d = data_of(agent, o);
    if d.disposed {
        agent.call(res, Value::Undefined, &[Value::Undefined])?;
        return Ok(p);
    }
    d.disposed = true;
    let resources = std::mem::take(&mut d.resources);
    let mut inner = DisposeData::new(true);
    inner.resources = resources;
    let state = agent.new_object_of(None, ObjectKind::DisposableStack(Box::new(inner)));
    async_step(agent, state, res, rej)?;
    Ok(p)
}

macro_rules! both {
    ($($s:ident, $a:ident, $body:expr;)*) => {$(
        fn $s(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            let f: fn(&mut Agent, Value, &[Value], bool) -> JsResult<Value> = $body;
            f(agent, this, args, false)
        }
        fn $a(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            let f: fn(&mut Agent, Value, &[Value], bool) -> JsResult<Value> = $body;
            f(agent, this, args, true)
        }
    )*};
}

both! {
    sync_use, async_use, use_;
    sync_adopt, async_adopt, adopt;
    sync_defer, async_defer, defer;
    sync_move, async_move, |a, t, _, b| move_(a, t, b);
    sync_disposed, async_disposed, |a, t, _, b| disposed(a, t, b);
}

fn tag(agent: &mut Agent, o: ObjRef, text: &str) {
    let k = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let t = agent.string(text);
    agent.heap.own_put(o, k, Attrs::data(false, false, true), PropValue::Data(t));
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef, error: ObjRef) {
    let wc = Attrs::data(true, false, true);
    // SuppressedError: its constructor's [[Prototype]] is %Error%, its prototype's is %Error.prototype%.
    let ep = agent.intrinsics.error_prototype;
    let sp = agent.new_object(Some(ep));
    agent.intrinsics.suppressed_error_prototype = sp;
    let sc = agent.new_native_function(suppressed_error_ctor, "SuppressedError", 3, true);
    agent.heap.obj_mut(sc).proto = Some(error);
    agent.link_constructor(sc, sp);
    agent.intrinsics.suppressed_error = Some(sc);
    let (kn, km) = (agent.names.name, agent.names.message);
    let name = agent.string("SuppressedError");
    agent.heap.own_put(sp, kn, wc, PropValue::Data(name));
    let empty = agent.names.empty;
    agent.heap.own_put(sp, km, wc, PropValue::Data(Value::String(empty)));
    agent.define_value(g, "SuppressedError", Value::Object(sc), wc);

    let op = agent.intrinsics.object_prototype;
    for is_async in [false, true] {
        let name = if is_async { "AsyncDisposableStack" } else { "DisposableStack" };
        let p = agent.new_object(Some(op));
        let c = agent.new_native_function(if is_async { async_ctor } else { sync_ctor }, name, 0, true);
        agent.link_constructor(c, p);
        let methods: [(&str, NativeFn, u32); 4] = if is_async {
            [("adopt", async_adopt, 2), ("defer", async_defer, 1), ("move", async_move, 0), ("use", async_use, 1)]
        } else {
            [("adopt", sync_adopt, 2), ("defer", sync_defer, 1), ("move", sync_move, 0), ("use", sync_use, 1)]
        };
        for (n, f, l) in methods {
            agent.define_builtin(p, n, f, l);
        }
        let dg = agent.new_native_function(if is_async { async_disposed } else { sync_disposed }, "get disposed", 0, false);
        let kd = agent.heap.key("disposed");
        agent.heap.own_put(p, kd, Attrs::accessor(false, true), PropValue::Accessor { get: Some(dg), set: None });
        let (dname, df, sym): (&str, NativeFn, _) = if is_async {
            ("disposeAsync", dispose_async as NativeFn, agent.symbols.async_dispose)
        } else {
            ("dispose", dispose as NativeFn, agent.symbols.dispose)
        };
        let f = agent.define_builtin(p, dname, df, 0);
        agent.heap.own_put(p, PropertyKey::Symbol(sym), wc, PropValue::Data(Value::Object(f)));
        tag(agent, p, name);
        if is_async {
            agent.intrinsics.async_disposable_stack_prototype = p;
        } else {
            agent.intrinsics.disposable_stack_prototype = p;
        }
        agent.define_value(g, name, Value::Object(c), wc);
    }
}
