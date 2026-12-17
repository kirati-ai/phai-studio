//! The Atomics object (25.4).
//!
//! One agent runs alone so far (workers come with จ7): every operation is a plain read, modify
//! and write of the buffer's bytes, which is atomic when nothing else runs. `wait` therefore
//! finds the value unchanged or not at once and, if it is unchanged, nobody can wake it: it
//! waits out its timeout ("timed-out"), and one without an end is refused rather than hanging
//! the agent for ever. An agent that cannot block (a page's main thread: `Agent::can_block`
//! false) gets the TypeError the spec asks for.
//!
//! `waitAsync` (DoWait's async mode) keeps a waiter with a promise in `Agent::async_waiters`;
//! `notify` wakes the oldest ones at the same place with "ok", and a waiter whose timeout has
//! passed is woken with "timed-out" when the job queue runs dry ([`wake_timed_out`], from
//! run_jobs: an agent that can block sleeps until the next timeout, at most `MAX_WAIT_MS`
//! ahead; one that cannot leaves the waiting to its host, which calls run_jobs again).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

use super::bigint::to_index;
use super::buffer::{self, Elem};
use super::typed;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// The longest `wait` sleeps (ms): a longer finite timeout is refused like an endless one.
const MAX_WAIT_MS: f64 = 10_000.0;

fn elem_of(agent: &Agent, o: ObjRef) -> (Elem, ObjRef, usize) {
    match &agent.heap.obj(o).kind {
        ObjectKind::TypedArray(t) => (t.elem, t.buffer, t.offset),
        _ => unreachable!("validated"),
    }
}

/// ValidateIntegerTypedArray (25.4.3.1): the typed array, its length now.
fn validate_integer(agent: &mut Agent, v: Value, waitable: bool) -> JsResult<(ObjRef, usize)> {
    let o = match v {
        Value::Object(o) if typed::is_typed_array(agent, o) => o,
        _ => return Err(agent.type_error("Atomics: the argument is not a typed array")),
    };
    let Some(len) = typed::length(agent, o) else {
        return Err(agent.type_error("Atomics: the typed array is detached or out of bounds"));
    };
    let e = elem_of(agent, o).0;
    let ok = if waitable {
        matches!(e, Elem::Int32 | Elem::BigInt64)
    } else {
        matches!(
            e,
            Elem::Int8 | Elem::Uint8 | Elem::Int16 | Elem::Uint16 | Elem::Int32 | Elem::Uint32 | Elem::BigInt64 | Elem::BigUint64
        )
    };
    if !ok {
        return Err(agent.type_error("Atomics: the typed array's element type is not allowed here"));
    }
    Ok((o, len))
}

/// ValidateAtomicAccess (25.4.3.2): the element's index.
fn validate_access(agent: &mut Agent, len: usize, index: Value) -> JsResult<usize> {
    let i = to_index(agent, index)?;
    if i >= len as f64 {
        return Err(agent.range_error("Atomics: the index is out of range"));
    }
    Ok(i as usize)
}

/// The value converted for the element type: ToBigInt, or ToIntegerOrInfinity as a Number.
fn convert(agent: &mut Agent, e: Elem, v: Value) -> JsResult<Value> {
    if e.is_bigint() {
        let b = agent.to_bigint(v)?;
        Ok(Value::BigInt(agent.heap.alloc_bigint(b)))
    } else {
        Ok(Value::Number(agent.to_integer_or_infinity(v)?))
    }
}

/// RevalidateAtomicAccess (25.4.3.x): after conversions that may have run code.
fn revalidate(agent: &mut Agent, o: ObjRef, i: usize) -> JsResult<()> {
    let Some(len) = typed::length(agent, o) else {
        return Err(agent.type_error("Atomics: the typed array is detached or out of bounds"));
    };
    if i >= len {
        return Err(agent.range_error("Atomics: the index is out of range"));
    }
    Ok(())
}

fn read_raw(agent: &Agent, o: ObjRef, i: usize) -> u64 {
    let (e, b, off) = elem_of(agent, o);
    let at = off + i * e.size();
    let mut raw = [0u8; 8];
    raw[..e.size()].copy_from_slice(&buffer::buffer(agent, b).unwrap().bytes.as_ref().unwrap()[at..at + e.size()]);
    u64::from_le_bytes(raw)
}

fn write_raw(agent: &mut Agent, o: ObjRef, i: usize, x: u64) {
    let (e, b, off) = elem_of(agent, o);
    let at = off + i * e.size();
    buffer::buffer_mut(agent, b).bytes.as_mut().unwrap()[at..at + e.size()].copy_from_slice(&x.to_le_bytes()[..e.size()]);
}

fn value_of_raw(agent: &mut Agent, e: Elem, x: u64) -> Value {
    buffer::from_raw(agent, e, &x.to_le_bytes())
}

/// AtomicReadModifyWrite (25.4.3.x): the old value.
fn read_modify_write(agent: &mut Agent, args: &[Value], op: fn(u64, u64) -> u64) -> JsResult<Value> {
    let (o, len) = validate_integer(agent, arg(args, 0), false)?;
    if typed::is_immutable(agent, o) {
        return Err(agent.type_error("Atomics: the typed array's buffer is immutable"));
    }
    let i = validate_access(agent, len, arg(args, 1))?;
    let e = elem_of(agent, o).0;
    let v = convert(agent, e, arg(args, 2))?;
    revalidate(agent, o, i)?;
    let new = u64::from_le_bytes(buffer::to_raw(agent, e, v));
    let old = read_raw(agent, o, i);
    write_raw(agent, o, i, op(old, new));
    Ok(value_of_raw(agent, e, old))
}

macro_rules! rmw {
    ($($name:ident, $op:expr;)*) => {$(
        fn $name(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            read_modify_write(agent, args, $op)
        }
    )*};
}

rmw! {
    add, |a, b| a.wrapping_add(b);
    sub, |a, b| a.wrapping_sub(b);
    and, |a, b| a & b;
    or, |a, b| a | b;
    xor, |a, b| a ^ b;
    exchange, |_, b| b;
}

fn load(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate_integer(agent, arg(args, 0), false)?;
    let i = validate_access(agent, len, arg(args, 1))?;
    revalidate(agent, o, i)?;
    let e = elem_of(agent, o).0;
    let x = read_raw(agent, o, i);
    Ok(value_of_raw(agent, e, x))
}

fn store(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate_integer(agent, arg(args, 0), false)?;
    if typed::is_immutable(agent, o) {
        return Err(agent.type_error("Atomics: the typed array's buffer is immutable"));
    }
    let i = validate_access(agent, len, arg(args, 1))?;
    let e = elem_of(agent, o).0;
    let v = convert(agent, e, arg(args, 2))?;
    revalidate(agent, o, i)?;
    let x = u64::from_le_bytes(buffer::to_raw(agent, e, v));
    write_raw(agent, o, i, x);
    // The value stored as given (a Number's -0 is already +0 from ToIntegerOrInfinity).
    Ok(v)
}

fn compare_exchange(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate_integer(agent, arg(args, 0), false)?;
    if typed::is_immutable(agent, o) {
        return Err(agent.type_error("Atomics: the typed array's buffer is immutable"));
    }
    let i = validate_access(agent, len, arg(args, 1))?;
    let e = elem_of(agent, o).0;
    let expected = convert(agent, e, arg(args, 2))?;
    let replacement = convert(agent, e, arg(args, 3))?;
    revalidate(agent, o, i)?;
    let mask = if e.size() == 8 { u64::MAX } else { (1u64 << (8 * e.size())) - 1 };
    let exp = u64::from_le_bytes(buffer::to_raw(agent, e, expected)) & mask;
    let rep = u64::from_le_bytes(buffer::to_raw(agent, e, replacement));
    let old = read_raw(agent, o, i);
    if old & mask == exp {
        write_raw(agent, o, i, rep);
    }
    Ok(value_of_raw(agent, e, old))
}

fn is_lock_free(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let n = agent.to_integer_or_infinity(arg(args, 0))?;
    Ok(Value::Bool(n == 1.0 || n == 2.0 || n == 4.0 || n == 8.0))
}

/// The typed array of wait / notify, its element index, and whether its buffer is shared.
fn waitable(agent: &mut Agent, args: &[Value]) -> JsResult<(ObjRef, usize, bool)> {
    let (o, len) = validate_integer(agent, arg(args, 0), true)?;
    let shared = buffer::buffer(agent, elem_of(agent, o).1).is_some_and(|b| b.shared);
    Ok((o, len, shared))
}

/// Atomics.wait (25.4.13): DoWait in its sync mode.
fn wait(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len, shared) = waitable(agent, args)?;
    if !shared {
        return Err(agent.type_error("Atomics.wait: the typed array's buffer is not shared"));
    }
    let i = validate_access(agent, len, arg(args, 1))?;
    let e = elem_of(agent, o).0;
    let v = if e.is_bigint() {
        let b = agent.to_bigint(arg(args, 2))?;
        Value::BigInt(agent.heap.alloc_bigint(b))
    } else {
        Value::Number(agent.to_int32(arg(args, 2))? as f64)
    };
    let q = agent.to_number(arg(args, 3))?;
    let t = if q.is_nan() { f64::INFINITY } else { q.max(0.0) };
    if !agent.can_block {
        return Err(agent.type_error("Atomics.wait cannot be called in this context"));
    }
    revalidate(agent, o, i)?;
    let mask = if e.size() == 8 { u64::MAX } else { (1u64 << (8 * e.size())) - 1 };
    let want = u64::from_le_bytes(buffer::to_raw(agent, e, v)) & mask;
    if read_raw(agent, o, i) & mask != want {
        return Ok(agent.string("not-equal"));
    }
    if t > MAX_WAIT_MS {
        // Alone, nothing can ever wake it: refuse rather than hang the agent.
        return Err(agent.range_error("Atomics.wait would block this agent for ever (no other agent can notify it)"));
    }
    std::thread::sleep(std::time::Duration::from_micros((t * 1000.0) as u64));
    Ok(agent.string("timed-out"))
}

/// A waiter of Atomics.waitAsync (25.4.1): the buffer and byte index it waits on, its promise,
/// and when it times out (None: never).
pub(crate) struct AsyncWaiter {
    pub buffer: ObjRef,
    pub byte: usize,
    pub promise: ObjRef,
    pub deadline: Option<std::time::Instant>,
}

/// Atomics.waitAsync (25.4.14): DoWait in its async mode.
fn wait_async(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len, shared) = waitable(agent, args)?;
    if !shared {
        return Err(agent.type_error("Atomics.waitAsync: the typed array's buffer is not shared"));
    }
    let i = validate_access(agent, len, arg(args, 1))?;
    let e = elem_of(agent, o).0;
    let v = if e.is_bigint() {
        let b = agent.to_bigint(arg(args, 2))?;
        Value::BigInt(agent.heap.alloc_bigint(b))
    } else {
        Value::Number(agent.to_int32(arg(args, 2))? as f64)
    };
    let q = agent.to_number(arg(args, 3))?;
    let t = if q.is_nan() { f64::INFINITY } else { q.max(0.0) };
    revalidate(agent, o, i)?;
    let mask = if e.size() == 8 { u64::MAX } else { (1u64 << (8 * e.size())) - 1 };
    let want = u64::from_le_bytes(buffer::to_raw(agent, e, v)) & mask;
    let result = agent.new_plain_object();
    let (is_async, value) = if read_raw(agent, o, i) & mask != want {
        (false, agent.string("not-equal"))
    } else if t == 0.0 {
        (false, agent.string("timed-out"))
    } else {
        let promise = agent.new_promise(None);
        let (_, buf, off) = elem_of(agent, o);
        let deadline = if t.is_finite() {
            std::time::Instant::now().checked_add(std::time::Duration::from_micros((t.min(1e15) * 1000.0) as u64))
        } else {
            None
        };
        agent.async_waiters.push(AsyncWaiter { buffer: buf, byte: off + i * e.size(), promise, deadline });
        (true, Value::Object(promise))
    };
    let k = agent.heap.key("async");
    agent.create_data_property_or_throw(result, k, Value::Bool(is_async))?;
    let k = agent.heap.key("value");
    agent.create_data_property_or_throw(result, k, value)?;
    Ok(Value::Object(result))
}

/// Atomics.notify (25.4.15): wakes up to `count` of the async waiters at the place, oldest
/// first (a lone agent has no sync waiter besides itself).
fn notify(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len, shared) = waitable(agent, args)?;
    let i = validate_access(agent, len, arg(args, 1))?;
    let (e, buf, off) = elem_of(agent, o);
    let byte = off + i * e.size();
    let c = if arg(args, 2).is_undefined() { f64::INFINITY } else { agent.to_integer_or_infinity(arg(args, 2))?.max(0.0) };
    if !shared {
        return Ok(Value::Number(0.0));
    }
    let mut woken = Vec::new();
    let mut k = 0;
    while k < agent.async_waiters.len() && (woken.len() as f64) < c {
        let w = &agent.async_waiters[k];
        if w.buffer == buf && w.byte == byte {
            woken.push(agent.async_waiters.remove(k).promise);
        } else {
            k += 1;
        }
    }
    let ok = agent.string("ok");
    for p in &woken {
        agent.resolve_promise(*p, ok);
    }
    Ok(Value::Number(woken.len() as f64))
}

/// Wakes the async waiters whose timeout has passed with "timed-out"; if none has and the
/// agent can block, sleeps until the next one (when it is at most `MAX_WAIT_MS` away). Whether
/// a promise was resolved (so jobs may follow).
pub(crate) fn wake_timed_out(agent: &mut Agent) -> bool {
    let timed: Vec<std::time::Instant> = agent.async_waiters.iter().filter_map(|w| w.deadline).collect();
    let Some(&next) = timed.iter().min() else { return false };
    let mut now = std::time::Instant::now();
    if next > now {
        let wait = next - now;
        if !agent.can_block || agent.vm.aborting || wait.as_secs_f64() * 1000.0 > MAX_WAIT_MS {
            return false;
        }
        std::thread::sleep(wait);
        now = std::time::Instant::now();
    }
    let mut out = Vec::new();
    agent.async_waiters.retain(|w| {
        if w.deadline.is_some_and(|d| d <= now) {
            out.push(w.promise);
            false
        } else {
            true
        }
    });
    let t = agent.string("timed-out");
    for p in &out {
        agent.resolve_promise(*p, t);
    }
    !out.is_empty()
}

/// Atomics.pause (25.4.x): a hint, its argument an integral Number if given.
fn pause(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    match arg(args, 0) {
        Value::Undefined => {}
        Value::Number(n) if n.is_finite() && n.fract() == 0.0 => {}
        _ => return Err(agent.type_error("Atomics.pause: the argument must be an integral Number")),
    }
    std::hint::spin_loop();
    Ok(Value::Undefined)
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let op = agent.intrinsics.object_prototype;
    let a = agent.new_object(Some(op));
    for (name, f, len) in [
        ("add", add as NativeFn, 3),
        ("and", and, 3),
        ("compareExchange", compare_exchange, 4),
        ("exchange", exchange, 3),
        ("isLockFree", is_lock_free, 1),
        ("load", load, 2),
        ("notify", notify, 3),
        ("or", or, 3),
        ("pause", pause, 0),
        ("store", store, 3),
        ("sub", sub, 3),
        ("wait", wait, 4),
        ("waitAsync", wait_async, 4),
        ("xor", xor, 3),
    ] {
        agent.define_builtin(a, name, f, len);
    }
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let t = agent.string("Atomics");
    agent.heap.own_put(a, tag, Attrs::data(false, false, true), PropValue::Data(t));
    agent.define_value(g, "Atomics", Value::Object(a), Attrs::data(true, false, true));
}
