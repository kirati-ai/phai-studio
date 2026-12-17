//! Array.fromAsync (ES2026, 23.1.2.2): an async abstract closure, run here as a state machine
//! over promise reactions. Each Await is PromiseResolve(%Promise%, v) and a then with two
//! closures carrying the state in their slots, so a long input never nests native calls.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use crate::runtime::agent::{Agent, JsResult};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::ObjectKind;
use crate::runtime::value::{PropertyKey, Value};
use crate::vm::function::IterRecord;

use super::promise::ReactionHandler;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// The closure slots: what every step needs.
#[derive(Clone, Copy)]
struct State {
    /// The array being filled.
    a: Value,
    /// The async iterator (iterator mode) or the array-like (array-like mode).
    source: Value,
    /// The iterator's next method; undefined in array-like mode.
    next: Value,
    mapfn: Value,
    this_arg: Value,
    k: f64,
    /// The array-like's length; NaN in iterator mode.
    len: f64,
    resolve: Value,
    reject: Value,
}

impl State {
    fn slots(&self) -> Vec<Value> {
        vec![
            self.a,
            self.source,
            self.next,
            self.mapfn,
            self.this_arg,
            Value::Number(self.k),
            Value::Number(self.len),
            self.resolve,
            self.reject,
        ]
    }

    fn of(agent: &Agent, f: ObjRef) -> State {
        let ObjectKind::Closure(c) = &agent.heap.obj(f).kind else { unreachable!("a closure") };
        let s = &c.slots;
        let num = |v: Value| if let Value::Number(n) = v { n } else { f64::NAN };
        State {
            a: s[0],
            source: s[1],
            next: s[2],
            mapfn: s[3],
            this_arg: s[4],
            k: num(s[5]),
            len: num(s[6]),
            resolve: s[7],
            reject: s[8],
        }
    }

    fn iterating(&self) -> bool {
        self.len.is_nan()
    }

    fn mapping(&self) -> bool {
        !self.mapfn.is_undefined()
    }
}

type Step = fn(&mut Agent, ObjRef, Value, &[Value]) -> JsResult<Value>;

/// Rejects the promise with `e`, unless the run is aborting (then the abort goes on up).
fn reject(agent: &mut Agent, st: &State, e: Value) -> JsResult<()> {
    if agent.vm.aborting {
        return Err(e);
    }
    agent.call(st.reject, Value::Undefined, &[e])?;
    Ok(())
}

/// Await(v): `on_ok` gets the value, `on_err` the reason; both see the same state.
fn await_value(agent: &mut Agent, st: &State, v: Value, on_ok: Step, on_err: Step) -> JsResult<Result<(), Value>> {
    let p = match agent.promise_resolve_intrinsic(v) {
        Ok(p) => p,
        Err(e) => return Ok(Err(e)),
    };
    let slots = st.slots();
    let ok = agent.new_closure(on_ok, slots.clone(), 1);
    let err = agent.new_closure(on_err, slots, 1);
    agent.perform_promise_then(p, ReactionHandler::Js(Value::Object(ok)), ReactionHandler::Js(Value::Object(err)), None);
    Ok(Ok(()))
}

/// AsyncIteratorClose(record, throw e) (7.4.12): return() is called and awaited, then the
/// promise is rejected with e whatever came of it.
fn close_then_reject(agent: &mut Agent, st: &State, e: Value) -> JsResult<()> {
    if agent.vm.aborting {
        return Err(e);
    }
    let Value::Object(it) = st.source else { return reject(agent, st, e) };
    let kr = agent.heap.key("return");
    let ret = match agent.get_method(it, kr, st.source) {
        Ok(Some(r)) => r,
        Ok(None) => return reject(agent, st, e),
        Err(_) if !agent.vm.aborting => return reject(agent, st, e),
        Err(x) => return Err(x),
    };
    let inner = match agent.call(ret, st.source, &[]) {
        Ok(v) => v,
        Err(_) if !agent.vm.aborting => return reject(agent, st, e),
        Err(x) => return Err(x),
    };
    // Await the result, then reject with e: the error travels as the state's `this_arg`
    // slot of a copy whose reject is the only thing used.
    let mut carry = *st;
    carry.this_arg = e;
    match await_value(agent, &carry, inner, closed, closed)? {
        Ok(()) => Ok(()),
        Err(_) => reject(agent, st, e),
    }
}

fn closed(agent: &mut Agent, f: ObjRef, _: Value, _: &[Value]) -> JsResult<Value> {
    let st = State::of(agent, f);
    reject(agent, &st, st.this_arg)?;
    Ok(Value::Undefined)
}

/// One step: ask for the next value (iterator mode) or read the next element (array-like).
fn step(agent: &mut Agent, st: State) -> JsResult<()> {
    agent.native_step()?;
    if st.iterating() {
        if st.k >= 9007199254740991.0 {
            let e = agent.type_error("Array.fromAsync: too many elements");
            return close_then_reject(agent, &st, e);
        }
        let r = match agent.call(st.next, st.source, &[]) {
            Ok(r) => r,
            Err(e) => return reject(agent, &st, e),
        };
        match await_value(agent, &st, r, got_result, rejected)? {
            Ok(()) => Ok(()),
            Err(e) => reject(agent, &st, e),
        }
    } else {
        if st.k >= st.len {
            let kl = agent.names.length;
            let Value::Object(a) = st.a else { unreachable!() };
            if let Err(e) = agent.set_prop(a, kl, Value::Number(st.len), true) {
                return reject(agent, &st, e);
            }
            agent.call(st.resolve, Value::Undefined, &[st.a])?;
            return Ok(());
        }
        let Value::Object(src) = st.source else { unreachable!() };
        let key = super::array::pk(agent, st.k);
        let v = match agent.get_prop(src, key) {
            Ok(v) => v,
            Err(e) => return reject(agent, &st, e),
        };
        match await_value(agent, &st, v, got_value, rejected)? {
            Ok(()) => Ok(()),
            Err(e) => reject(agent, &st, e),
        }
    }
}

fn rejected(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let st = State::of(agent, f);
    reject(agent, &st, arg(args, 0))?;
    Ok(Value::Undefined)
}

/// The awaited result of next(): done ends it, else its value goes on.
fn got_result(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let st = State::of(agent, f);
    let r = arg(args, 0);
    let Value::Object(ro) = r else {
        let e = agent.type_error("Array.fromAsync: an iterator result is not an object");
        reject(agent, &st, e)?;
        return Ok(Value::Undefined);
    };
    let kd = agent.heap.key("done");
    let done = match agent.get_prop(ro, kd) {
        Ok(d) => agent.to_boolean(d),
        Err(e) => {
            reject(agent, &st, e)?;
            return Ok(Value::Undefined);
        }
    };
    if done {
        let kl = agent.names.length;
        let Value::Object(a) = st.a else { unreachable!() };
        match agent.set_prop(a, kl, Value::Number(st.k), true) {
            Ok(_) => {
                agent.call(st.resolve, Value::Undefined, &[st.a])?;
            }
            Err(e) => reject(agent, &st, e)?,
        }
        return Ok(Value::Undefined);
    }
    let kv = agent.heap.key("value");
    let v = match agent.get_prop(ro, kv) {
        Ok(v) => v,
        Err(e) => {
            reject(agent, &st, e)?;
            return Ok(Value::Undefined);
        }
    };
    got_value_in(agent, st, v)?;
    Ok(Value::Undefined)
}

/// An element (awaited, in array-like mode).
fn got_value(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let st = State::of(agent, f);
    got_value_in(agent, st, arg(args, 0))?;
    Ok(Value::Undefined)
}

/// Maps the value (and awaits that), or stores it as it is.
fn got_value_in(agent: &mut Agent, st: State, v: Value) -> JsResult<()> {
    if !st.mapping() {
        return store(agent, st, v);
    }
    let mapped = match agent.call(st.mapfn, st.this_arg, &[v, Value::Number(st.k)]) {
        Ok(m) => m,
        Err(e) => return fail(agent, &st, e),
    };
    match await_value(agent, &st, mapped, mapped_ok, mapped_err)? {
        Ok(()) => Ok(()),
        Err(e) => fail(agent, &st, e),
    }
}

/// An error that closes the iterator first in iterator mode (IfAbruptCloseAsyncIterator).
fn fail(agent: &mut Agent, st: &State, e: Value) -> JsResult<()> {
    if st.iterating() {
        close_then_reject(agent, st, e)
    } else {
        reject(agent, st, e)
    }
}

fn mapped_ok(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let st = State::of(agent, f);
    store(agent, st, arg(args, 0))?;
    Ok(Value::Undefined)
}

fn mapped_err(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let st = State::of(agent, f);
    fail(agent, &st, arg(args, 0))?;
    Ok(Value::Undefined)
}

/// CreateDataPropertyOrThrow(A, k, v), then the next step.
fn store(agent: &mut Agent, mut st: State, v: Value) -> JsResult<()> {
    let Value::Object(a) = st.a else { unreachable!() };
    let key = super::array::pk(agent, st.k);
    if let Err(e) = agent.create_data_property_or_throw(a, key, v) {
        return fail(agent, &st, e);
    }
    st.k += 1.0;
    step(agent, st)
}

/// Array.fromAsync (asyncItems [, mapfn [, thisArg]]).
pub(crate) fn from_async(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let pc = Value::Object(agent.intrinsics.promise);
    let (p, res, rej) = agent.new_promise_capability(pc)?;
    let mut st = State {
        a: Value::Undefined,
        source: Value::Undefined,
        next: Value::Undefined,
        mapfn: arg(args, 1),
        this_arg: arg(args, 2),
        k: 0.0,
        len: f64::NAN,
        resolve: res,
        reject: rej,
    };
    if let Err(e) = start(agent, this, arg(args, 0), &mut st) {
        reject(agent, &st, e)?;
    }
    Ok(p)
}

/// GetMethod(V, P) (7.3.11) on any value.
fn get_method_v(agent: &mut Agent, v: Value, key: PropertyKey) -> JsResult<Option<Value>> {
    let f = agent.get_v(v, key)?;
    if f.is_nullish() {
        return Ok(None);
    }
    if !agent.is_callable(f) {
        return Err(agent.type_error("Array.fromAsync: an iterator method is not a function"));
    }
    Ok(Some(f))
}

/// The closure's synchronous part, up to its first Await.
fn start(agent: &mut Agent, c: Value, items: Value, st: &mut State) -> JsResult<()> {
    if st.mapping() && !agent.is_callable(st.mapfn) {
        return Err(agent.type_error("Array.fromAsync: mapper is not a function"));
    }
    let ka = PropertyKey::Symbol(agent.symbols.async_iterator);
    let ki = PropertyKey::Symbol(agent.symbols.iterator);
    let using_async = get_method_v(agent, items, ka)?;
    let using_sync = if using_async.is_none() { get_method_v(agent, items, ki)? } else { None };
    let record = match (using_async, using_sync) {
        (Some(m), _) => Some(agent.get_iterator_from_method(items, m)?),
        (None, Some(m)) => {
            // CreateAsyncFromSyncIterator (27.1.6.1).
            let sync = agent.get_iterator_from_method(items, m)?;
            let proto = agent.intrinsics.async_from_sync_iterator_prototype;
            let o = agent.new_object_of(Some(proto), ObjectKind::AsyncFromSync(sync));
            let kn = agent.heap.key("next");
            let next = agent.get_prop(proto, kn)?;
            Some(agent.new_object_of(None, ObjectKind::IterRecord(IterRecord { iterator: Value::Object(o), next, done: false })))
        }
        (None, None) => None,
    };
    if let Some(r) = record {
        let ObjectKind::IterRecord(rec) = &agent.heap.obj(r).kind else { unreachable!() };
        (st.source, st.next) = (rec.iterator, rec.next);
        st.a = if agent.is_constructor(c) {
            agent.construct(c, &[], None)?
        } else {
            Value::Object(agent.array_create(0.0, None)?)
        };
        return step(agent, *st);
    }
    let o = agent.to_object(items)?;
    let len = agent.length_of_array_like(o)?;
    st.a = if agent.is_constructor(c) {
        agent.construct(c, &[Value::Number(len)], None)?
    } else {
        Value::Object(agent.array_create(len, None)?)
    };
    (st.source, st.len) = (Value::Object(o), len);
    step(agent, *st)
}
