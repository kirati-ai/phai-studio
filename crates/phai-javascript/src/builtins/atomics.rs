//! The Atomics object (25.4).
//!
//! One agent runs alone so far (workers come with จ7): every operation is a plain read, modify
//! and write of the buffer's bytes, which is atomic when nothing else runs. `wait` therefore
//! finds the value unchanged or not at once and, if it is unchanged, nobody can wake it: it
//! waits out its timeout ("timed-out"), and one without an end is refused rather than hanging
//! the agent for ever. `notify` wakes nobody (0). An agent that cannot block (a page's main
//! thread: `Agent::can_block` false) gets the TypeError the spec asks for.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). MIT licensed.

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

/// Atomics.notify (25.4.15): nobody waits on a lone agent.
fn notify(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (_, len, _) = waitable(agent, args)?;
    validate_access(agent, len, arg(args, 1))?;
    if !arg(args, 2).is_undefined() {
        agent.to_integer_or_infinity(arg(args, 2))?;
    }
    Ok(Value::Number(0.0))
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
        ("xor", xor, 3),
    ] {
        agent.define_builtin(a, name, f, len);
    }
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let t = agent.string("Atomics");
    agent.heap.own_put(a, tag, Attrs::data(false, false, true), PropValue::Data(t));
    agent.define_value(g, "Atomics", Value::Object(a), Attrs::data(true, false, true));
}
