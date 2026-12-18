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
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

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
    /// chunks(size): the chunk so far is `more.buf`.
    Chunks(f64),
    /// windows(size, allow partial): the window so far is `more.buf`.
    Windows(f64, bool),
    /// Iterator.concat: `more.buf` holds (method, iterable) pairs; the index of the next pair,
    /// and whether `record` is the current inner iterator.
    Concat(usize, bool),
    /// Iterator.zip / zipKeyed (mode: 0 shortest, 1 longest, 2 strict): `more` has the rest.
    Zip(u8),
}

/// What chunks, windows, concat and zip keep besides one record.
#[derive(Default)]
pub struct More {
    buf: Vec<Value>,
    /// zip: each input's record, None once it is done (longest mode).
    iters: Vec<Option<ObjRef>>,
    /// zip: the records still open ([[UnderlyingIterators]]), in input order.
    open: Vec<ObjRef>,
    padding: Vec<Value>,
    /// zipKeyed: the keys, as values; empty for zip.
    keys: Vec<Value>,
    keyed: bool,
}

/// An Iterator Helper object's state.
pub struct Helper {
    state: State,
    /// The underlying Iterator Record (an IterRecord object).
    record: ObjRef,
    step: Step,
    counter: f64,
    more: Option<Box<More>>,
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
            Step::Take(_) | Step::Drop(_) | Step::Chunks(_) | Step::Windows(..) | Step::Concat(..) | Step::Zip(_) => {}
        }
        if let Some(m) = &self.more {
            for v in m.buf.iter().chain(&m.padding).chain(&m.keys) {
                v.trace(out);
            }
            out.extend(m.iters.iter().flatten().map(|r| r.0));
            out.extend(m.open.iter().map(|r| r.0));
        }
    }
}

fn more_mut(agent: &mut Agent, o: ObjRef) -> &mut More {
    helper_mut(agent, o).more.as_mut().expect("a helper with more")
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
    new_helper_more(agent, record, step, None)
}

fn new_helper_more(agent: &mut Agent, record: ObjRef, step: Step, more: Option<Box<More>>) -> Value {
    let proto = agent.intrinsics.iterator_helper_prototype;
    let h = Helper { state: State::Start, record, step, counter: 0.0, more };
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
        Step::Chunks(size) => loop {
            agent.native_step()?;
            let Some(v) = agent.iterator_step_value(r)? else {
                let buf = std::mem::take(&mut more_mut(agent, o).buf);
                return Ok((!buf.is_empty()).then(|| Value::Object(agent.create_array_from_list(&buf))));
            };
            let m = more_mut(agent, o);
            m.buf.push(v);
            if m.buf.len() as f64 == size {
                let buf = std::mem::take(&mut m.buf);
                return Ok(Some(Value::Object(agent.create_array_from_list(&buf))));
            }
        },
        Step::Windows(size, partial) => loop {
            agent.native_step()?;
            let Some(v) = agent.iterator_step_value(r)? else {
                let m = more_mut(agent, o);
                if partial && !m.buf.is_empty() && (m.buf.len() as f64) < size {
                    let buf = std::mem::take(&mut m.buf);
                    return Ok(Some(Value::Object(agent.create_array_from_list(&buf))));
                }
                m.buf.clear();
                return Ok(None);
            };
            let m = more_mut(agent, o);
            if m.buf.len() as f64 == size {
                m.buf.remove(0);
            }
            m.buf.push(v);
            if m.buf.len() as f64 == size {
                let buf = m.buf.clone();
                return Ok(Some(Value::Object(agent.create_array_from_list(&buf))));
            }
        },
        Step::Concat(mut index, mut inner) => loop {
            agent.native_step()?;
            if inner {
                let rec = helper_mut(agent, o).record;
                if let Some(v) = agent.iterator_step_value(rec)? {
                    return Ok(Some(v));
                }
                helper_mut(agent, o).step = Step::Concat(index, false);
            }
            let pair = {
                let m = more_mut(agent, o);
                m.buf.get(2 * index..2 * index + 2).map(|p| (p[0], p[1]))
            };
            let Some((method, iterable)) = pair else {
                more_mut(agent, o).buf.clear();
                return Ok(None);
            };
            index += 1;
            let it = agent.call(method, iterable, &[])?;
            let Value::Object(io) = it else {
                return Err(agent.type_error("Iterator.concat: an iterator is not an object"));
            };
            let rec = get_iterator_direct(agent, io)?;
            let h = helper_mut(agent, o);
            h.record = rec;
            h.step = Step::Concat(index, true);
            inner = true;
        },
        Step::Zip(mode) => zip_step(agent, o, mode),
    }
}

/// IteratorCloseAll (7.4.x): every record, last first; the first error carried on wins.
fn close_all(agent: &mut Agent, open: &[ObjRef], completion: JsResult<()>) -> JsResult<()> {
    let mut c = completion;
    for &r in open.iter().rev() {
        match c {
            Ok(()) => c = agent.iterator_close(r, true),
            Err(_) => {
                agent.iterator_close(r, false)?;
            }
        }
        if agent.vm.aborting {
            return c;
        }
    }
    c
}

fn remove_open(agent: &mut Agent, o: ObjRef, r: ObjRef) {
    more_mut(agent, o).open.retain(|&x| x != r);
}

/// One turn of IteratorZip's closure (27.1.x): one result, or None when it ends.
fn zip_step(agent: &mut Agent, o: ObjRef, mode: u8) -> JsResult<Option<Value>> {
    let count = more_mut(agent, o).iters.len();
    if count == 0 {
        return Ok(None);
    }
    let mut results = Vec::with_capacity(count);
    for i in 0..count {
        agent.native_step()?;
        let (iter, pad) = {
            let m = more_mut(agent, o);
            (m.iters[i], m.padding.get(i).copied().unwrap_or(Value::Undefined))
        };
        let Some(iter) = iter else {
            results.push(pad);
            continue;
        };
        let v = match agent.iterator_step_value(iter) {
            Ok(v) => v,
            Err(e) => {
                remove_open(agent, o, iter);
                let open = more_mut(agent, o).open.clone();
                close_all(agent, &open, Err(e))?;
                unreachable!("closing for a throw throws");
            }
        };
        match v {
            Some(v) => results.push(v),
            None => {
                remove_open(agent, o, iter);
                match mode {
                    0 => {
                        let open = std::mem::take(&mut more_mut(agent, o).open);
                        close_all(agent, &open, Ok(()))?;
                        return Ok(None);
                    }
                    2 => {
                        if i != 0 {
                            let e = agent.type_error("Iterator.zip: the iterators are not all the same length");
                            let open = std::mem::take(&mut more_mut(agent, o).open);
                            close_all(agent, &open, Err(e))?;
                            unreachable!();
                        }
                        for k in 1..count {
                            let Some(rk) = more_mut(agent, o).iters[k] else { continue };
                            match agent.iterator_step(rk) {
                                Err(e) => {
                                    remove_open(agent, o, rk);
                                    let open = std::mem::take(&mut more_mut(agent, o).open);
                                    close_all(agent, &open, Err(e))?;
                                    unreachable!();
                                }
                                Ok(false) => remove_open(agent, o, rk),
                                Ok(true) => {
                                    let e = agent.type_error("Iterator.zip: the iterators are not all the same length");
                                    let open = std::mem::take(&mut more_mut(agent, o).open);
                                    close_all(agent, &open, Err(e))?;
                                    unreachable!();
                                }
                            }
                        }
                        return Ok(None);
                    }
                    _ => {
                        if more_mut(agent, o).open.is_empty() {
                            return Ok(None);
                        }
                        more_mut(agent, o).iters[i] = None;
                        results.push(pad);
                    }
                }
            }
        }
    }
    // finishResults: an array, or a null-prototype object of the keys.
    if !more_mut(agent, o).keyed {
        return Ok(Some(Value::Object(agent.create_array_from_list(&results))));
    }
    let obj = agent.new_object(None);
    for (i, v) in results.into_iter().enumerate() {
        let k = more_mut(agent, o).keys[i];
        let key = agent.to_property_key(k)?;
        agent.create_data_property_or_throw(obj, key, v)?;
    }
    Ok(Some(Value::Object(obj)))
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
        if let Step::Zip(_) = step {
            // IteratorCloseAll(O.[[UnderlyingIterators]], return).
            let open = std::mem::take(&mut more_mut(agent, o).open);
            return close_all(agent, &open, Ok(()));
        }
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

// ---------------------------------------------------------------------------- newer helpers

/// A record that is already done: what concat and zip start from (nothing to close yet).
fn done_record(agent: &mut Agent) -> ObjRef {
    use crate::vm::function::IterRecord;
    agent.new_object_of(None, ObjectKind::IterRecord(IterRecord { iterator: Value::Undefined, next: Value::Undefined, done: true }))
}

/// Closes `o` for a throw of `e` (the argument checks of includes, chunks, windows).
fn reject_arg(agent: &mut Agent, o: ObjRef, e: Value) -> JsResult<Value> {
    close_and_throw(agent, o, e)?;
    unreachable!()
}

/// Iterator.prototype.includes (searchElement [, skippedElements]).
fn includes(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_object(agent, this, "includes")?;
    let skip = match arg(args, 1) {
        Value::Undefined => 0.0,
        Value::Number(n) if n.is_infinite() || (n.is_finite() && n.trunc() == n) => n,
        _ => {
            let e = agent.type_error("Iterator.prototype.includes: skippedElements must be an integer");
            return reject_arg(agent, o, e);
        }
    };
    if skip < 0.0 || (skip.is_finite() && skip > 9007199254740991.0) {
        let e = agent.range_error("Iterator.prototype.includes: skippedElements is out of range");
        return reject_arg(agent, o, e);
    }
    let r = get_iterator_direct(agent, o)?;
    let search = arg(args, 0);
    let mut skipped = 0.0;
    loop {
        agent.native_step()?;
        let Some(v) = agent.iterator_step_value(r)? else { return Ok(Value::Bool(false)) };
        if skipped < skip {
            skipped += 1.0;
        } else if agent.same_value_zero(v, search) {
            agent.iterator_close(r, true)?;
            return Ok(Value::Bool(true));
        }
    }
}

/// Iterator.prototype.join (separator).
fn join(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_object(agent, this, "join")?;
    let sep: Vec<u16> = match arg(args, 0) {
        Value::Undefined => vec![b',' as u16],
        s => match agent.to_string(s) {
            Ok(s) => agent.heap.units_of(s).to_vec(),
            Err(e) => return reject_arg(agent, o, e),
        },
    };
    let r = get_iterator_direct(agent, o)?;
    let mut out: Vec<u16> = Vec::new();
    let mut first = true;
    loop {
        agent.native_step()?;
        let Some(v) = agent.iterator_step_value(r)? else { break };
        if !first {
            out.extend_from_slice(&sep);
        }
        first = false;
        if !v.is_nullish() {
            let t = or_close(agent, r, |a| a.to_string(v))?;
            let u = agent.heap.units_of(t).to_vec();
            out.extend_from_slice(&u);
        }
        if out.len() > crate::runtime::string::MAX_STRING_LENGTH {
            let e = agent.range_error("Invalid string length");
            agent.iterator_close(r, false)?;
            return Err(e);
        }
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

/// chunks / windows' size: a Number, integral, from 1 to 2^32 - 1 (closing `o` if not).
fn size_arg(agent: &mut Agent, o: ObjRef, v: Value, name: &str) -> JsResult<f64> {
    let Value::Number(n) = v else {
        let e = agent.type_error(&format!("Iterator.prototype.{name}: the size must be a number"));
        return reject_arg(agent, o, e).map(|_| 0.0);
    };
    // ±Infinity is not an integral Number either.
    if !n.is_finite() || n.trunc() != n {
        let e = agent.type_error(&format!("Iterator.prototype.{name}: the size must be an integer"));
        return reject_arg(agent, o, e).map(|_| 0.0);
    }
    if !(1.0..=4294967295.0).contains(&n) {
        let e = agent.range_error(&format!("Iterator.prototype.{name}: the size is out of range"));
        return reject_arg(agent, o, e).map(|_| 0.0);
    }
    Ok(n)
}

fn chunks(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_object(agent, this, "chunks")?;
    let size = size_arg(agent, o, arg(args, 0), "chunks")?;
    let r = get_iterator_direct(agent, o)?;
    Ok(new_helper_more(agent, r, Step::Chunks(size), Some(Box::default())))
}

fn windows(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_object(agent, this, "windows")?;
    let size = size_arg(agent, o, arg(args, 0), "windows")?;
    let partial = match arg(args, 1) {
        Value::Undefined => false,
        Value::String(s) if agent.heap.to_rust_string(s) == "only-full" => false,
        Value::String(s) if agent.heap.to_rust_string(s) == "allow-partial" => true,
        _ => {
            let e = agent.type_error("Iterator.prototype.windows: undersized must be \"only-full\" or \"allow-partial\"");
            return reject_arg(agent, o, e);
        }
    };
    let r = get_iterator_direct(agent, o)?;
    Ok(new_helper_more(agent, r, Step::Windows(size, partial), Some(Box::default())))
}

/// Iterator.concat (...items).
fn concat(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let mut buf = Vec::with_capacity(args.len() * 2);
    for &item in args {
        agent.native_step()?;
        let Value::Object(io) = item else {
            return Err(agent.type_error("Iterator.concat: an argument is not an object"));
        };
        let ki = PropertyKey::Symbol(agent.symbols.iterator);
        let Some(method) = agent.get_method(io, ki, item)? else {
            return Err(agent.type_error("Iterator.concat: an argument is not iterable"));
        };
        buf.push(method);
        buf.push(item);
    }
    let r = done_record(agent);
    Ok(new_helper_more(agent, r, Step::Concat(0, false), Some(Box::new(More { buf, ..More::default() }))))
}

/// The options of zip and zipKeyed: (mode, padding option).
fn zip_options(agent: &mut Agent, v: Value) -> JsResult<(u8, Value)> {
    let opts = match v {
        Value::Undefined => None,
        Value::Object(o) => Some(o),
        _ => return Err(agent.type_error("Iterator.zip: options must be an object")),
    };
    let Some(opts) = opts else { return Ok((0, Value::Undefined)) };
    let km = agent.heap.key("mode");
    let mode = match agent.get_prop(opts, km)? {
        Value::Undefined => 0,
        Value::String(s) => match agent.heap.to_rust_string(s).as_str() {
            "shortest" => 0,
            "longest" => 1,
            "strict" => 2,
            _ => return Err(agent.type_error("Iterator.zip: mode must be \"shortest\", \"longest\" or \"strict\"")),
        },
        _ => return Err(agent.type_error("Iterator.zip: mode must be \"shortest\", \"longest\" or \"strict\"")),
    };
    let mut padding = Value::Undefined;
    if mode == 1 {
        let kp = agent.heap.key("padding");
        padding = agent.get_prop(opts, kp)?;
        if !padding.is_undefined() && !matches!(padding, Value::Object(_)) {
            return Err(agent.type_error("Iterator.zip: padding must be an object"));
        }
    }
    Ok((mode, padding))
}

/// Runs `f`; if it throws, closes `iters` for that throw (IfAbruptCloseIterators).
fn or_close_all<T>(agent: &mut Agent, iters: &[ObjRef], f: impl FnOnce(&mut Agent) -> JsResult<T>) -> JsResult<T> {
    match f(agent) {
        Ok(v) => Ok(v),
        Err(e) => {
            if agent.vm.aborting {
                return Err(e);
            }
            close_all(agent, iters, Err(e))?;
            unreachable!()
        }
    }
}

fn zip_helper(agent: &mut Agent, iters: Vec<ObjRef>, mode: u8, padding: Vec<Value>, keys: Vec<Value>, keyed: bool) -> Value {
    let more = More { iters: iters.iter().map(|&r| Some(r)).collect(), open: iters, padding, keys, keyed, buf: Vec::new() };
    let r = done_record(agent);
    new_helper_more(agent, r, Step::Zip(mode), Some(Box::new(more)))
}

/// Iterator.zip (iterables [, options]).
fn zip(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let iterables = arg(args, 0);
    if !matches!(iterables, Value::Object(_)) {
        return Err(agent.type_error("Iterator.zip: iterables must be an object"));
    }
    let (mode, pad_opt) = zip_options(agent, arg(args, 1))?;
    let input = agent.get_iterator(iterables)?;
    let mut iters: Vec<ObjRef> = Vec::new();
    loop {
        agent.native_step()?;
        let next = or_close_all(agent, &iters, |a| a.iterator_step_value(input))?;
        let Some(v) = next else { break };
        let it = match get_iterator_flattenable(agent, v, false) {
            Ok(it) => it,
            Err(e) => {
                if agent.vm.aborting {
                    return Err(e);
                }
                let mut all = vec![input];
                all.extend(&iters);
                close_all(agent, &all, Err(e))?;
                unreachable!();
            }
        };
        iters.push(it);
    }
    let count = iters.len();
    let mut padding = Vec::with_capacity(count);
    if mode == 1 {
        if pad_opt.is_undefined() {
            padding.resize(count, Value::Undefined);
        } else {
            let pi = or_close_all(agent, &iters, |a| a.get_iterator(pad_opt))?;
            let mut using = true;
            for _ in 0..count {
                agent.native_step()?;
                if using {
                    match or_close_all(agent, &iters, |a| a.iterator_step_value(pi))? {
                        Some(v) => padding.push(v),
                        None => using = false,
                    }
                }
                if !using {
                    padding.push(Value::Undefined);
                }
            }
            if using {
                or_close_all(agent, &iters, |a| a.iterator_close(pi, true))?;
            }
        }
    }
    Ok(zip_helper(agent, iters, mode, padding, Vec::new(), false))
}

/// Iterator.zipKeyed (iterables [, options]).
fn zip_keyed(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(src) = arg(args, 0) else {
        return Err(agent.type_error("Iterator.zipKeyed: iterables must be an object"));
    };
    let (mode, pad_opt) = zip_options(agent, arg(args, 1))?;
    let all_keys = agent.own_property_keys(src)?;
    let mut iters: Vec<ObjRef> = Vec::new();
    let mut keys: Vec<Value> = Vec::new();
    for k in all_keys {
        agent.native_step()?;
        let desc = or_close_all(agent, &iters, |a| a.get_own_property(src, k))?;
        if !desc.is_some_and(|d| d.enumerable == Some(true)) {
            continue;
        }
        let v = or_close_all(agent, &iters, |a| a.get_prop(src, k))?;
        if v.is_undefined() {
            continue;
        }
        let it = or_close_all(agent, &iters, |a| get_iterator_flattenable(a, v, false))?;
        keys.push(agent.heap.key_to_value(k));
        iters.push(it);
    }
    let count = iters.len();
    let mut padding = Vec::with_capacity(count);
    if mode == 1 {
        match pad_opt {
            Value::Object(po) => {
                for &kv in &keys {
                    agent.native_step()?;
                    let k = agent.to_property_key(kv)?;
                    padding.push(or_close_all(agent, &iters, |a| a.get_prop(po, k))?);
                }
            }
            _ => padding.resize(count, Value::Undefined),
        }
    }
    Ok(zip_helper(agent, iters, mode, padding, keys, true))
}

/// %Iterator.prototype%[@@dispose] (27.1.4.x): this.return(), if there is one.
fn iterator_dispose(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let kr = agent.heap.key("return");
    let ret = agent.get_v(this, kr)?;
    if !ret.is_nullish() {
        if !agent.is_callable(ret) {
            return Err(agent.type_error("Iterator return is not a function"));
        }
        agent.call(ret, this, &[])?;
    }
    Ok(Value::Undefined)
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
    agent.define_builtin(ctor, "concat", concat, 0);
    agent.define_builtin(ctor, "zip", zip, 1);
    agent.define_builtin(ctor, "zipKeyed", zip_keyed, 1);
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
        ("includes", includes, 1),
        ("join", join, 1),
        ("chunks", chunks, 1),
        ("windows", windows, 1),
    ] {
        agent.define_builtin(ip, name, f, len);
    }
    let d = agent.new_native_function(iterator_dispose, "[Symbol.dispose]", 0, false);
    let kd = PropertyKey::Symbol(agent.symbols.dispose);
    agent.heap.own_put(ip, kd, Attrs::data(true, false, true), PropValue::Data(Value::Object(d)));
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
