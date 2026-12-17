//! The Iterator constructor, Iterator.from, the helpers on %Iterator.prototype% (27.1.3) and
//! %IteratorHelperPrototype% / %WrapForValidIteratorPrototype% (27.1.2, 27.1.3.2.1.1).
//!
//! A helper (map, filter, take, drop, flatMap) is the spec's closure run as a state machine:
//! suspended at its start, suspended after a value, running, or done. Every way out of it the
//! spec lists closes the underlying iterator the same way (a callback that throws, a return()
//! while suspended, take reaching its limit); calling next() from inside its own callback is a
//! TypeError, as for a running generator. A helper holds only its underlying record (and
//! flatMap the inner one), so a long chain of them over an endless iterator stays small.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). MIT licensed.

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::{Handle, ObjRef};
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Start,
    Yielded,
    Running,
    Done,
}

#[derive(Clone, Copy)]
enum Step {
    Map(Value),
    Filter(Value),
    Take(f64),
    Drop(f64),
    FlatMap(Value, Option<ObjRef>),
}

/// An Iterator Helper object's state.
pub struct Helper {
    state: State,
    /// The underlying Iterator Record (an IterRecord object).
    record: ObjRef,
    step: Step,
    counter: f64,
}

impl Helper {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        out.push(self.record.0);
        match self.step {
            Step::Map(f) | Step::Filter(f) | Step::FlatMap(f, None) => f.trace(out),
            Step::FlatMap(f, Some(inner)) => {
                f.trace(out);
                out.push(inner.0);
            }
            Step::Take(_) | Step::Drop(_) => {}
        }
    }
}

fn helper_mut(agent: &mut Agent, o: ObjRef) -> &mut Helper {
    match &mut agent.heap.obj_mut(o).kind {
        ObjectKind::IteratorHelper(h) => h,
        _ => unreachable!("checked to be a helper"),
    }
}

/// `this` as an object, else a TypeError.
fn this_object(agent: &mut Agent, this: Value, name: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) => Ok(o),
        _ => Err(agent.type_error(&format!("Iterator.prototype.{name} called on a non-object"))),
    }
}

/// Closes `o` (an iterator not yet wrapped in a record) for a throw completion: its return()
/// is called and anything it does is dropped, then `e` is thrown.
fn close_and_throw(agent: &mut Agent, o: ObjRef, e: Value) -> JsResult<ObjRef> {
    let r = agent.new_iter_record(Value::Object(o), Value::Undefined);
    agent.iterator_close(r, false)?;
    Err(e)
}

/// GetIteratorDirect (27.1.3.2.x): `o` and its `next`.
fn get_iterator_direct(agent: &mut Agent, o: ObjRef) -> JsResult<ObjRef> {
    let kn = agent.heap.key("next");
    let next = agent.get_prop(o, kn)?;
    Ok(agent.new_iter_record(Value::Object(o), next))
}

/// GetIteratorFlattenable (7.4.14): `strings`: string primitives are iterated (Iterator.from),
/// else every primitive is a TypeError (flatMap).
fn get_iterator_flattenable(agent: &mut Agent, v: Value, strings: bool) -> JsResult<ObjRef> {
    if !matches!(v, Value::Object(_)) && !(strings && matches!(v, Value::String(_))) {
        return Err(agent.type_error("value is not an iterator or an iterable"));
    }
    let ki = PropertyKey::Symbol(agent.symbols.iterator);
    let method = agent.get_v(v, ki)?;
    let iterator = if method.is_nullish() {
        v
    } else {
        if !agent.is_callable(method) {
            return Err(agent.type_error("Symbol.iterator is not a function"));
        }
        agent.call(method, v, &[])?
    };
    let Value::Object(io) = iterator else {
        return Err(agent.type_error("the iterator is not an object"));
    };
    get_iterator_direct(agent, io)
}

/// Runs `f`; if it throws, closes `r` for that throw (dropping what closing does) and throws.
fn or_close<T>(agent: &mut Agent, r: ObjRef, f: impl FnOnce(&mut Agent) -> JsResult<T>) -> JsResult<T> {
    match f(agent) {
        Ok(v) => Ok(v),
        Err(e) => {
            if !agent.vm.aborting {
                agent.iterator_close(r, false)?;
            }
            Err(e)
        }
    }
}

fn new_helper(agent: &mut Agent, record: ObjRef, step: Step) -> Value {
    let proto = agent.intrinsics.iterator_helper_prototype;
    let h = Helper { state: State::Start, record, step, counter: 0.0 };
    Value::Object(agent.new_object_of(Some(proto), ObjectKind::IteratorHelper(Box::new(h))))
}

/// The helper's closure from where it stopped to its next value (`None`: it has finished).
fn run_step(agent: &mut Agent, o: ObjRef) -> JsResult<Option<Value>> {
    let (r, step, counter) = {
        let h = helper_mut(agent, o);
        (h.record, h.step, h.counter)
    };
    match step {
        Step::Map(f) => {
            let Some(v) = agent.iterator_step_value(r)? else { return Ok(None) };
            let m = or_close(agent, r, |a| a.call(f, Value::Undefined, &[v, Value::Number(counter)]))?;
            helper_mut(agent, o).counter += 1.0;
            Ok(Some(m))
        }
        Step::Filter(f) => loop {
            agent.native_step()?;
            let Some(v) = agent.iterator_step_value(r)? else { return Ok(None) };
            let c = helper_mut(agent, o).counter;
            let keep = or_close(agent, r, |a| a.call(f, Value::Undefined, &[v, Value::Number(c)]))?;
            helper_mut(agent, o).counter += 1.0;
            if agent.to_boolean(keep) {
                return Ok(Some(v));
            }
        },
        Step::Take(remaining) => {
            if remaining == 0.0 {
                agent.iterator_close(r, true)?;
                return Ok(None);
            }
            if remaining.is_finite() {
                helper_mut(agent, o).step = Step::Take(remaining - 1.0);
            }
            agent.iterator_step_value(r)
        }
        Step::Drop(mut remaining) => {
            while remaining > 0.0 {
                agent.native_step()?;
                if remaining.is_finite() {
                    remaining -= 1.0;
                    helper_mut(agent, o).step = Step::Drop(remaining);
                }
                if !agent.iterator_step(r)? {
                    return Ok(None);
                }
            }
            agent.iterator_step_value(r)
        }
        Step::FlatMap(f, mut inner) => loop {
            agent.native_step()?;
            if let Some(i) = inner {
                match or_close(agent, r, |a| a.iterator_step_value(i))? {
                    Some(v) => return Ok(Some(v)),
                    None => {
                        inner = None;
                        helper_mut(agent, o).step = Step::FlatMap(f, None);
                        continue;
                    }
                }
            }
            let Some(v) = agent.iterator_step_value(r)? else { return Ok(None) };
            let c = helper_mut(agent, o).counter;
            let mapped = or_close(agent, r, |a| a.call(f, Value::Undefined, &[v, Value::Number(c)]))?;
            let i = or_close(agent, r, |a| get_iterator_flattenable(a, mapped, false))?;
            let h = helper_mut(agent, o);
            h.counter += 1.0;
            h.step = Step::FlatMap(f, Some(i));
            inner = Some(i);
        },
    }
}

fn this_helper(agent: &mut Agent, this: Value) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if matches!(agent.heap.obj(o).kind, ObjectKind::IteratorHelper(_)) => Ok(o),
        _ => Err(agent.type_error("not an Iterator Helper")),
    }
}

/// %IteratorHelperPrototype%.next (27.1.2.1.1): GeneratorResume.
fn helper_next(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_helper(agent, this)?;
    match helper_mut(agent, o).state {
        State::Running => return Err(agent.type_error("Iterator Helper is already running")),
        State::Done => return Ok(agent.iter_result(Value::Undefined, true)),
        _ => {}
    }
    helper_mut(agent, o).state = State::Running;
    let r = run_step(agent, o);
    helper_mut(agent, o).state = if matches!(r, Ok(Some(_))) { State::Yielded } else { State::Done };
    match r? {
        Some(v) => Ok(agent.iter_result(v, false)),
        None => Ok(agent.iter_result(Value::Undefined, true)),
    }
}

/// %IteratorHelperPrototype%.return (27.1.2.1.2).
fn helper_return(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_helper(agent, this)?;
    let (state, r, step) = {
        let h = helper_mut(agent, o);
        (h.state, h.record, h.step)
    };
    match state {
        State::Running => return Err(agent.type_error("Iterator Helper is already running")),
        State::Done => return Ok(agent.iter_result(Value::Undefined, true)),
        _ => {}
    }
    helper_mut(agent, o).state = if state == State::Start { State::Done } else { State::Running };
    let closed = (|| {
        if let (State::Yielded, Step::FlatMap(_, Some(inner))) = (state, step) {
            or_close(agent, r, |a| a.iterator_close(inner, true))?;
        }
        agent.iterator_close(r, true)
    })();
    helper_mut(agent, o).state = State::Done;
    closed?;
    Ok(agent.iter_result(Value::Undefined, true))
}

/// The start of map / filter / flatMap: `this`, and the callback checked (closing `this` if not).
fn callback_helper(agent: &mut Agent, this: Value, args: &[Value], name: &str) -> JsResult<(ObjRef, Value)> {
    let o = this_object(agent, this, name)?;
    let f = arg(args, 0);
    if !agent.is_callable(f) {
        let e = agent.type_error(&format!("Iterator.prototype.{name}: the callback is not a function"));
        close_and_throw(agent, o, e)?;
    }
    Ok((get_iterator_direct(agent, o)?, f))
}

fn map(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (r, f) = callback_helper(agent, this, args, "map")?;
    Ok(new_helper(agent, r, Step::Map(f)))
}
fn filter(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (r, f) = callback_helper(agent, this, args, "filter")?;
    Ok(new_helper(agent, r, Step::Filter(f)))
}
fn flat_map(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (r, f) = callback_helper(agent, this, args, "flatMap")?;
    Ok(new_helper(agent, r, Step::FlatMap(f, None)))
}

/// take / drop's limit (27.1.3.2.3, .11): a number, not NaN, not negative, +Infinity or at
/// most 2^53 - 1.
fn limit_helper(agent: &mut Agent, this: Value, args: &[Value], take: bool) -> JsResult<Value> {
    let name = if take { "take" } else { "drop" };
    let o = this_object(agent, this, name)?;
    let n = match agent.to_number(arg(args, 0)) {
        Ok(n) => n,
        Err(e) => {
            close_and_throw(agent, o, e)?;
            unreachable!()
        }
    };
    let i = crate::runtime::number::to_integer_or_infinity(n);
    if n.is_nan() || i < 0.0 || (i.is_finite() && i > 9007199254740991.0) {
        let e = agent.range_error(&format!("Iterator.prototype.{name}: the limit must be a number, not negative"));
        close_and_throw(agent, o, e)?;
    }
    let limit = crate::runtime::number::to_integer_or_infinity(n);
    let r = get_iterator_direct(agent, o)?;
    Ok(new_helper(agent, r, if take { Step::Take(limit) } else { Step::Drop(limit) }))
}

fn take(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    limit_helper(agent, this, args, true)
}
fn drop(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    limit_helper(agent, this, args, false)
}

/// Iterator.prototype.reduce (27.1.3.2.7).
fn reduce(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (r, f) = callback_helper(agent, this, args, "reduce")?;
    let (mut acc, mut counter) = if args.len() < 2 {
        match agent.iterator_step_value(r)? {
            Some(v) => (v, 1.0),
            None => return Err(agent.type_error("Reduce of an empty iterator with no initial value")),
        }
    } else {
        (args[1], 0.0)
    };
    loop {
        agent.native_step()?;
        let Some(v) = agent.iterator_step_value(r)? else { return Ok(acc) };
        acc = or_close(agent, r, |a| a.call(f, Value::Undefined, &[acc, v, Value::Number(counter)]))?;
        counter += 1.0;
    }
}

/// Iterator.prototype.toArray (27.1.3.2.12).
fn to_array(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_object(agent, this, "toArray")?;
    let r = get_iterator_direct(agent, o)?;
    let mut items = Vec::new();
    while let Some(v) = agent.iterator_step_value(r)? {
        agent.native_step()?;
        items.push(v);
    }
    Ok(Value::Object(agent.create_array_from_list(&items)))
}

/// forEach / some / every / find (27.1.3.2.5, .10, .4, .6).
fn consume(agent: &mut Agent, this: Value, args: &[Value], name: &str) -> JsResult<Value> {
    let (r, f) = callback_helper(agent, this, args, name)?;
    let mut counter = 0.0;
    loop {
        agent.native_step()?;
        let Some(v) = agent.iterator_step_value(r)? else {
            return Ok(match name {
                "some" => Value::Bool(false),
                "every" => Value::Bool(true),
                _ => Value::Undefined,
            });
        };
        let res = or_close(agent, r, |a| a.call(f, Value::Undefined, &[v, Value::Number(counter)]))?;
        let hit = agent.to_boolean(res);
        let out = match name {
            "some" if hit => Some(Value::Bool(true)),
            "every" if !hit => Some(Value::Bool(false)),
            "find" if hit => Some(v),
            _ => None,
        };
        if let Some(out) = out {
            agent.iterator_close(r, true)?;
            return Ok(out);
        }
        counter += 1.0;
    }
}

fn for_each(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    consume(agent, this, args, "forEach")
}
fn some(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    consume(agent, this, args, "some")
}
fn every(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    consume(agent, this, args, "every")
}
fn find(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    consume(agent, this, args, "find")
}

// ---------------------------------------------------------------------------- Iterator, from

/// Iterator (27.1.3.1): abstract, only for subclasses.
fn iterator_ctor(agent: &mut Agent, _: Value, _: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor Iterator requires 'new'")) };
    if Some(nt) == agent.intrinsics.iterator_ctor {
        return Err(agent.type_error("Iterator is abstract: it cannot be constructed directly"));
    }
    let ip = agent.intrinsics.iterator_prototype;
    let proto = super::array::proto_from_ctor(agent, Some(nt), ip)?;
    Ok(Value::Object(agent.new_object(Some(proto))))
}

/// Iterator.from (27.1.3.2.1).
fn iterator_from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = get_iterator_flattenable(agent, arg(args, 0), true)?;
    let it = match &agent.heap.obj(r).kind {
        ObjectKind::IterRecord(x) => x.iterator,
        _ => unreachable!(),
    };
    // OrdinaryHasInstance(%Iterator%, it).
    let ip = agent.intrinsics.iterator_prototype;
    if let Value::Object(mut o) = it {
        while let Some(p) = agent.get_prototype_of(o)? {
            agent.native_step()?;
            if p == ip {
                return Ok(it);
            }
            o = p;
        }
    }
    let wp = agent.intrinsics.wrap_for_valid_iterator_prototype;
    Ok(Value::Object(agent.new_object_of(Some(wp), ObjectKind::IterWrap(r))))
}

fn this_wrap(agent: &mut Agent, this: Value) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) => match agent.heap.obj(o).kind {
            ObjectKind::IterWrap(r) => Ok(r),
            _ => Err(agent.type_error("not a wrapped iterator")),
        },
        _ => Err(agent.type_error("not a wrapped iterator")),
    }
}

/// %WrapForValidIteratorPrototype%.next (27.1.3.2.1.1.1).
fn wrap_next(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = this_wrap(agent, this)?;
    let (it, next) = match &agent.heap.obj(r).kind {
        ObjectKind::IterRecord(x) => (x.iterator, x.next),
        _ => unreachable!(),
    };
    agent.call(next, it, &[])
}

/// %WrapForValidIteratorPrototype%.return (27.1.3.2.1.1.2).
fn wrap_return(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = this_wrap(agent, this)?;
    let it = match &agent.heap.obj(r).kind {
        ObjectKind::IterRecord(x) => x.iterator,
        _ => unreachable!(),
    };
    let Value::Object(io) = it else { unreachable!() };
    let kr = agent.heap.key("return");
    match agent.get_method(io, kr, it)? {
        None => Ok(agent.iter_result(Value::Undefined, true)),
        Some(f) => agent.call(f, it, &[]),
    }
}

/// SetterThatIgnoresPrototypeProperties (27.1.3.2.x.1): `home` itself refuses, as a
/// non-writable property would; any other object gets (or keeps) its own data property.
pub(crate) fn setter_ignoring_proto(agent: &mut Agent, this: Value, home: ObjRef, key: PropertyKey, v: Value) -> JsResult<Value> {
    let Value::Object(o) = this else { return Err(agent.type_error("setter called on a non-object")) };
    if o == home {
        return Err(agent.type_error("Cannot set this property of the prototype itself"));
    }
    if agent.get_own_property(o, key)?.is_none() {
        agent.create_data_property_or_throw(o, key, v)?;
    } else {
        agent.set_prop(o, key, v, true)?;
    }
    Ok(Value::Undefined)
}

fn tag_get(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(agent.string("Iterator"))
}
fn tag_set(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let k = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let home = agent.intrinsics.iterator_prototype;
    setter_ignoring_proto(agent, this, home, k, arg(args, 0))
}
fn ctor_get(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(agent.intrinsics.iterator_ctor.map_or(Value::Undefined, Value::Object))
}
fn ctor_set(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let k = agent.names.constructor;
    let home = agent.intrinsics.iterator_prototype;
    setter_ignoring_proto(agent, this, home, k, arg(args, 0))
}

fn accessor(agent: &mut Agent, o: ObjRef, key: PropertyKey, get: NativeFn, set: NativeFn, name: &str) {
    let g = agent.new_native_function(get, &format!("get {name}"), 0, false);
    let s = agent.new_native_function(set, &format!("set {name}"), 1, false);
    agent.heap.own_put(o, key, Attrs::accessor(false, true), PropValue::Accessor { get: Some(g), set: Some(s) });
}

/// After %IteratorPrototype% exists.
pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let ip = agent.intrinsics.iterator_prototype;
    let ctor = agent.new_native_function(iterator_ctor, "Iterator", 0, true);
    agent.intrinsics.iterator_ctor = Some(ctor);
    let kp = agent.names.prototype;
    agent.heap.own_put(ctor, kp, Attrs::data(false, false, false), PropValue::Data(Value::Object(ip)));
    agent.define_builtin(ctor, "from", iterator_from, 1);
    for (name, f, len) in [
        ("drop", drop as NativeFn, 1),
        ("every", every, 1),
        ("filter", filter, 1),
        ("find", find, 1),
        ("flatMap", flat_map, 1),
        ("forEach", for_each, 1),
        ("map", map, 1),
        ("reduce", reduce, 1),
        ("some", some, 1),
        ("take", take, 1),
        ("toArray", to_array, 0),
    ] {
        agent.define_builtin(ip, name, f, len);
    }
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    accessor(agent, ip, tag, tag_get, tag_set, "[Symbol.toStringTag]");
    let kc = agent.names.constructor;
    accessor(agent, ip, kc, ctor_get, ctor_set, "constructor");
    agent.define_value(g, "Iterator", Value::Object(ctor), Attrs::data(true, false, true));

    let hp = agent.new_object(Some(ip));
    agent.intrinsics.iterator_helper_prototype = hp;
    agent.define_builtin(hp, "next", helper_next, 0);
    agent.define_builtin(hp, "return", helper_return, 0);
    let t = agent.string("Iterator Helper");
    agent.heap.own_put(hp, tag, Attrs::data(false, false, true), PropValue::Data(t));

    let wp = agent.new_object(Some(ip));
    agent.intrinsics.wrap_for_valid_iterator_prototype = wp;
    agent.define_builtin(wp, "next", wrap_next, 0);
    agent.define_builtin(wp, "return", wrap_return, 0);
}
