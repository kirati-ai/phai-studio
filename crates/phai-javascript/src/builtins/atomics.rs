//! The Atomics object (25.4).
//!
//! A SharedArrayBuffer's bytes are one block for every agent that holds it (buffer.rs's
//! SharedBlock, behind a lock): each operation here reads, changes and writes under that lock,
//! so it is one indivisible step for the other agents. `wait` and `notify` share one waiter list
//! for all agents (the spec allows a single critical section, 25.4.1): a waiter is the block and
//! byte it waits on and a signal another agent's `notify` sets. `wait` checks the value and
//! joins the list in one step, then sleeps on its signal until notified or timed out (and wakes
//! when its host interrupts it). An agent alone with its block (nobody else holds it) can never
//! be notified: a timeout past `MAX_WAIT_MS` is refused rather than hanging it for ever. An
//! agent that cannot block (a page's main thread: `Agent::can_block` false) gets the TypeError
//! the spec asks for.
//!
//! `waitAsync` (DoWait's async mode) joins the same list and keeps its promise in
//! `Agent::async_waiters`; when the job queue runs dry ([`wake_timed_out`], from run_jobs) the
//! agent resolves those notified with "ok" and those past their time with "timed-out". An agent
//! that can block waits there for the next one (at most `MAX_WAIT_MS`); one that cannot leaves
//! the waiting to its host, which calls run_jobs again.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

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
    let mut raw = [0u8; 8];
    buffer::read_into(agent, b, off + i * e.size(), &mut raw[..e.size()]);
    u64::from_le_bytes(raw)
}

/// Reads the element and writes `f(old)` if it gives one, in one step (under the block's lock
/// for a shared buffer); the old value.
fn modify_raw(agent: &mut Agent, o: ObjRef, i: usize, f: impl FnOnce(u64) -> Option<u64>) -> u64 {
    let (e, b, off) = elem_of(agent, o);
    let (at, n) = (off + i * e.size(), e.size());
    buffer::with_bytes_mut(agent, b, |bytes| {
        let mut raw = [0u8; 8];
        raw[..n].copy_from_slice(&bytes[at..at + n]);
        let old = u64::from_le_bytes(raw);
        if let Some(x) = f(old) {
            bytes[at..at + n].copy_from_slice(&x.to_le_bytes()[..n]);
        }
        old
    })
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
    let old = modify_raw(agent, o, i, |old| Some(op(old, new)));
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
    modify_raw(agent, o, i, |_| Some(x));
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
    let old = modify_raw(agent, o, i, |old| (old & mask == exp).then_some(rep));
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

/// What wakes a waiter: set by `notify` (true) after it takes the waiter out of the list.
#[derive(Default)]
pub(crate) struct Signal {
    woken: Mutex<bool>,
    cv: Condvar,
}

impl Signal {
    fn is_set(&self) -> bool {
        *self.woken.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A waiter of the WaiterList (25.4.1): the block and byte index it waits on (the block held,
/// so no other block takes its address while the waiter is listed), and its signal.
struct Waiter {
    block: Arc<buffer::SharedBlock>,
    byte: usize,
    signal: Arc<Signal>,
}

/// Every agent's waiters, oldest first: the one critical section of 25.4.1.
fn waiters() -> MutexGuard<'static, Vec<Waiter>> {
    static W: Mutex<Vec<Waiter>> = Mutex::new(Vec::new());
    W.lock().unwrap_or_else(|e| e.into_inner())
}

/// Takes `signal`'s waiter out of the list; false if a notify took it first (it was woken).
fn leave(signal: &Arc<Signal>) -> bool {
    let mut list = waiters();
    match list.iter().position(|w| Arc::ptr_eq(&w.signal, signal)) {
        Some(k) => {
            list.remove(k);
            true
        }
        None => false,
    }
}

/// The block of a waitable typed array's (shared) buffer and the byte index of element `i`.
fn place(agent: &Agent, o: ObjRef, i: usize) -> (Arc<buffer::SharedBlock>, usize) {
    let (e, buf, off) = elem_of(agent, o);
    (buffer::shared_block(agent, buf).expect("a shared buffer"), off + i * e.size())
}

/// Takes an ending agent's async waiters out of the list (Agent's drop): nobody can resolve
/// their promises any more, and a notify must not count them.
pub(crate) fn forget_waiters(agent: &mut Agent) {
    for w in std::mem::take(&mut agent.async_waiters) {
        leave(&w.signal);
    }
}

fn interrupted(agent: &Agent) -> bool {
    agent.vm.interrupt.as_ref().is_some_and(|i| i.load(std::sync::atomic::Ordering::Relaxed))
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
    let (block, byte) = place(agent, o, i);
    let signal = Arc::new(Signal::default());
    {
        // The value is compared and the waiter added in one step of the critical section.
        let mut list = waiters();
        if read_raw(agent, o, i) & mask != want {
            return Ok(agent.string("not-equal"));
        }
        // Alone with its block, nothing can ever notify it: refused rather than hanging.
        let listed = list.iter().filter(|w| Arc::ptr_eq(&w.block, &block)).count();
        if Arc::strong_count(&block) <= 2 + listed && t > MAX_WAIT_MS {
            drop(list);
            return Err(agent.range_error("Atomics.wait would block this agent for ever (no other agent can notify it)"));
        }
        list.push(Waiter { block: block.clone(), byte, signal: signal.clone() });
    }
    let deadline = if t.is_finite() { Instant::now().checked_add(Duration::from_micros((t.min(1e15) * 1000.0) as u64)) } else { None };
    let mut woken = signal.woken.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if *woken || interrupted(agent) {
            break;
        }
        let now = Instant::now();
        let slice = match deadline {
            Some(d) if d <= now => break,
            Some(d) => (d - now).min(Duration::from_millis(50)),
            None => Duration::from_millis(50),
        };
        woken = signal.cv.wait_timeout(woken, slice).unwrap_or_else(|e| e.into_inner()).0;
    }
    drop(woken);
    drop(block);
    if !leave(&signal) {
        return Ok(agent.string("ok"));
    }
    agent.check_interrupt()?;
    Ok(agent.string("timed-out"))
}

/// A waiter of Atomics.waitAsync (25.4.1): the buffer it waits on (kept alive), its promise,
/// when it times out (None: never), and its signal in the waiter list.
pub(crate) struct AsyncWaiter {
    pub buffer: ObjRef,
    pub promise: ObjRef,
    pub deadline: Option<Instant>,
    signal: Arc<Signal>,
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
    let (block, byte) = place(agent, o, i);
    let signal = Arc::new(Signal::default());
    let joined = {
        let mut list = waiters();
        if read_raw(agent, o, i) & mask != want {
            Some("not-equal")
        } else if t == 0.0 {
            Some("timed-out")
        } else {
            list.push(Waiter { block, byte, signal: signal.clone() });
            None
        }
    };
    let (is_async, value) = match joined {
        Some(r) => (false, agent.string(r)),
        None => {
            let promise = agent.new_promise(None);
            let buf = elem_of(agent, o).1;
            let deadline = if t.is_finite() { Instant::now().checked_add(Duration::from_micros((t.min(1e15) * 1000.0) as u64)) } else { None };
            agent.async_waiters.push(AsyncWaiter { buffer: buf, promise, deadline, signal });
            (true, Value::Object(promise))
        }
    };
    let k = agent.heap.key("async");
    agent.create_data_property_or_throw(result, k, Value::Bool(is_async))?;
    let k = agent.heap.key("value");
    agent.create_data_property_or_throw(result, k, value)?;
    Ok(Value::Object(result))
}

/// Atomics.notify (25.4.15): wakes up to `count` of the waiters at the place, oldest first,
/// whichever agent each is in; how many.
fn notify(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len, shared) = waitable(agent, args)?;
    let i = validate_access(agent, len, arg(args, 1))?;
    let c = if arg(args, 2).is_undefined() { f64::INFINITY } else { agent.to_integer_or_infinity(arg(args, 2))?.max(0.0) };
    if !shared {
        return Ok(Value::Number(0.0));
    }
    let (block, byte) = place(agent, o, i);
    let mut n = 0usize;
    {
        let mut list = waiters();
        let mut k = 0;
        while k < list.len() && (n as f64) < c {
            if Arc::ptr_eq(&list[k].block, &block) && list[k].byte == byte {
                let w = list.remove(k);
                *w.signal.woken.lock().unwrap_or_else(|e| e.into_inner()) = true;
                w.signal.cv.notify_all();
                n += 1;
            } else {
                k += 1;
            }
        }
    }
    // This agent's own async waiters among them resolve now, before its next job.
    resolve_async(agent, Instant::now());
    Ok(Value::Number(n as f64))
}

/// Resolves the async waiters notified ("ok") or past their time at `now` ("timed-out"); a
/// timed-out one leaves the waiter list first, unless a notify took it out just before.
fn resolve_async(agent: &mut Agent, now: Instant) -> bool {
    let mut ok = Vec::new();
    let mut late = Vec::new();
    agent.async_waiters.retain(|w| {
        if w.signal.is_set() {
            ok.push(w.promise);
            false
        } else if w.deadline.is_some_and(|d| d <= now) {
            if leave(&w.signal) {
                late.push(w.promise);
            } else {
                ok.push(w.promise);
            }
            false
        } else {
            true
        }
    });
    let any = !ok.is_empty() || !late.is_empty();
    if !ok.is_empty() {
        let v = agent.string("ok");
        for p in ok {
            agent.resolve_promise(p, v);
        }
    }
    if !late.is_empty() {
        let v = agent.string("timed-out");
        for p in late {
            agent.resolve_promise(p, v);
        }
    }
    any
}

/// Resolves the async waiters notified or past their time now, without waiting.
pub(crate) fn resolve_due(agent: &mut Agent) -> bool {
    resolve_async(agent, Instant::now())
}

/// Wakes the async waiters notified or past their time; if none is and the agent can block,
/// waits (in short slices, watching for another agent's notify and its host's interrupt)
/// until one is, at most `MAX_WAIT_MS` from now. Whether a promise was resolved (so jobs may
/// follow).
pub(crate) fn wake_timed_out(agent: &mut Agent) -> bool {
    if agent.async_waiters.is_empty() {
        return false;
    }
    let limit = Instant::now() + Duration::from_millis(MAX_WAIT_MS as u64);
    loop {
        let now = Instant::now();
        if resolve_async(agent, now) {
            return true;
        }
        if !agent.can_block || agent.vm.aborting || interrupted(agent) || now >= limit {
            return false;
        }
        // No waiter's time comes before the limit and nobody else holds its block: nothing
        // can wake one in time.
        let next = agent.async_waiters.iter().filter_map(|w| w.deadline).min();
        if next.is_none_or(|d| d > limit) && !agent.async_waiters.iter().any(|w| held_elsewhere(agent, w.buffer)) {
            return false;
        }
        let until = next.map_or(limit, |d| d.min(limit));
        std::thread::sleep(until.saturating_duration_since(now).min(Duration::from_millis(2)));
    }
}

/// Whether another agent holds the block of shared buffer `b` too.
fn held_elsewhere(agent: &Agent, b: ObjRef) -> bool {
    buffer::shared_block(agent, b).is_some_and(|k| others_hold(&k))
}

/// Whether `block` has more holders than one buffer of this agent, the caller's copy and the
/// waiters listed on it (each holds it): then another agent's buffer holds it.
fn others_hold(block: &Arc<buffer::SharedBlock>) -> bool {
    let listed = waiters().iter().filter(|w| Arc::ptr_eq(&w.block, block)).count();
    Arc::strong_count(block) > 2 + listed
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
