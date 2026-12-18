//! ArrayBuffer (25.1) and DataView (25.3), and the element types they share with TypedArray
//! (table 71): how a Number or BigInt becomes bytes and back (NumericToRawBytes 25.1.3.17,
//! RawBytesToNumeric 25.1.3.15), Float16 included.
//!
//! What a hostile page can give: lengths up to 2^53 - 1 (an allocation that cannot be made is
//! a RangeError, never an abort: the bytes are reserved with try_reserve, and a buffer may not
//! be bigger than the heap's limit), buffers detached or resized while a method runs (every
//! length is read again after each step that can run code, as the spec says), views past the
//! end of a shrunk buffer (out of bounds: a TypeError, never a read past the bytes).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use crate::bigint::BigInt;
use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::number;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

use super::bigint::to_index;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// The biggest buffer made when the heap has no limit (browsers allow about this much).
const MAX_BUFFER: usize = 1 << 32;

/// A Shared Data Block (6.2.9): the bytes of a SharedArrayBuffer, the same for every agent
/// that holds it (each in its own thread, its own object over the one block). Every read and
/// write, plain or atomic, takes the block's lock: each is then sequentially consistent, which
/// the memory model allows (stronger than unordered), and Atomics' read-modify-writes are whole.
/// It grows only, under the lock.
pub struct SharedBlock {
    data: std::sync::Mutex<Vec<u8>>,
}

impl SharedBlock {
    pub fn new(bytes: Vec<u8>) -> SharedBlock {
        SharedBlock { data: std::sync::Mutex::new(bytes) }
    }

    /// The bytes under the lock (a panic in another agent while it held the lock leaves them
    /// as they were: bytes have no invariant to break).
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Vec<u8>> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// An ArrayBuffer's bytes: its own, or a SharedArrayBuffer's block.
pub enum Bytes {
    Own(Vec<u8>),
    Shared(std::sync::Arc<SharedBlock>),
}

impl Bytes {
    pub fn len(&self) -> usize {
        match self {
            Bytes::Own(v) => v.len(),
            Bytes::Shared(b) => b.lock().len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Runs `f` on the bytes (a shared block's under its lock).
    pub fn with<R>(&self, f: impl FnOnce(&[u8]) -> R) -> R {
        match self {
            Bytes::Own(v) => f(v),
            Bytes::Shared(b) => f(&b.lock()),
        }
    }

    /// Runs `f` on the bytes to change them (a shared block's under its lock).
    pub fn with_mut<R>(&mut self, f: impl FnOnce(&mut Vec<u8>) -> R) -> R {
        match self {
            Bytes::Own(v) => f(v),
            Bytes::Shared(b) => f(&mut b.lock()),
        }
    }
}

/// An ArrayBuffer's [[ArrayBufferData]] (None once detached), [[ArrayBufferMaxByteLength]]
/// (Some: resizable).
pub struct BufferData {
    pub bytes: Option<Bytes>,
    pub max: Option<usize>,
    /// A SharedArrayBuffer (25.2): never detached, grows only; its bytes are a block other
    /// agents may hold too.
    pub shared: bool,
    /// An immutable ArrayBuffer (immutable-arraybuffer): its bytes never change; it cannot be
    /// resized, transferred or detached.
    pub immutable: bool,
}

/// IsImmutableBuffer: whether `o` is an immutable ArrayBuffer.
pub fn is_immutable(agent: &Agent, o: ObjRef) -> bool {
    buffer(agent, o).is_some_and(|d| d.immutable)
}

/// A DataView's [[ViewedArrayBuffer]], [[ByteOffset]] and [[ByteLength]] (None: auto, it
/// follows a resizable buffer's length).
pub struct ViewData {
    pub buffer: ObjRef,
    pub offset: usize,
    pub length: Option<usize>,
}

// ---------------------------------------------------------------------------- element types

/// The element types of table 71.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Elem {
    Int8,
    Uint8,
    Uint8Clamped,
    Int16,
    Uint16,
    Int32,
    Uint32,
    BigInt64,
    BigUint64,
    Float16,
    Float32,
    Float64,
}

impl Elem {
    pub fn size(self) -> usize {
        match self {
            Elem::Int8 | Elem::Uint8 | Elem::Uint8Clamped => 1,
            Elem::Int16 | Elem::Uint16 | Elem::Float16 => 2,
            Elem::Int32 | Elem::Uint32 | Elem::Float32 => 4,
            Elem::BigInt64 | Elem::BigUint64 | Elem::Float64 => 8,
        }
    }

    pub fn is_bigint(self) -> bool {
        matches!(self, Elem::BigInt64 | Elem::BigUint64)
    }
}

/// A Number rounded to binary16, ties to even (IEEE 754 roundTiesToEven).
pub fn f64_to_f16(x: f64) -> u16 {
    if x.is_nan() {
        return 0x7E00;
    }
    let sign: u16 = if x.is_sign_negative() { 0x8000 } else { 0 };
    let a = x.abs();
    if a.is_infinite() {
        return sign | 0x7C00;
    }
    if a < 6.103515625e-5 {
        // Subnormal (or zero): units of 2^-24; rounding up to 1024 gives the smallest normal.
        let r = (a * 16777216.0).round_ties_even() as u16;
        return sign | r;
    }
    let mut e = a.log2().floor() as i32;
    // log2 can be off by one at the edges: make 2^e <= a < 2^(e+1) exact.
    if 2f64.powi(e) > a {
        e -= 1;
    } else if 2f64.powi(e + 1) <= a {
        e += 1;
    }
    let mut m = (a / 2f64.powi(e - 10)).round_ties_even();
    if m >= 2048.0 {
        m /= 2.0;
        e += 1;
    }
    if e > 15 {
        return sign | 0x7C00;
    }
    sign | (((e + 15) as u16) << 10) | (m as u16 - 1024)
}

pub fn f16_to_f64(h: u16) -> f64 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = ((h >> 10) & 0x1F) as i32;
    let m = (h & 0x3FF) as f64;
    sign * match e {
        0 => m * 2f64.powi(-24),
        31 if m == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1024.0 + m) * 2f64.powi(e - 25),
    }
}

/// The value to store, converted as the element type asks (ToNumber or ToBigInt first).
pub fn to_numeric_for(agent: &mut Agent, e: Elem, v: Value) -> JsResult<Value> {
    if e.is_bigint() {
        let b = agent.to_bigint(v)?;
        Ok(Value::BigInt(agent.heap.alloc_bigint(b)))
    } else {
        Ok(Value::Number(agent.to_number(v)?))
    }
}

/// NumericToRawBytes (25.1.3.17) of a value already converted for `e`, little-endian.
pub fn to_raw(agent: &Agent, e: Elem, v: Value) -> [u8; 8] {
    let mut out = [0u8; 8];
    match v {
        Value::BigInt(b) => {
            let b = agent.heap.bigint(b);
            let x = if e == Elem::BigInt64 { b.to_i64_wrapping() as u64 } else { b.to_u64_wrapping() };
            out.copy_from_slice(&x.to_le_bytes());
        }
        Value::Number(n) => match e {
            Elem::Int8 => out[0] = number::to_int8(n) as u8,
            Elem::Uint8 => out[0] = number::to_uint8(n),
            Elem::Uint8Clamped => out[0] = number::to_uint8_clamp(n),
            Elem::Int16 => out[..2].copy_from_slice(&number::to_int16(n).to_le_bytes()),
            Elem::Uint16 => out[..2].copy_from_slice(&number::to_uint16(n).to_le_bytes()),
            Elem::Int32 => out[..4].copy_from_slice(&number::to_int32(n).to_le_bytes()),
            Elem::Uint32 => out[..4].copy_from_slice(&number::to_uint32(n).to_le_bytes()),
            Elem::Float16 => out[..2].copy_from_slice(&f64_to_f16(n).to_le_bytes()),
            Elem::Float32 => out[..4].copy_from_slice(&(n as f32).to_le_bytes()),
            Elem::Float64 => out.copy_from_slice(&n.to_le_bytes()),
            Elem::BigInt64 | Elem::BigUint64 => unreachable!("converted with ToBigInt"),
        },
        _ => unreachable!("converted with ToNumber or ToBigInt"),
    }
    out
}

/// RawBytesToNumeric (25.1.3.15) from little-endian bytes.
pub fn from_raw(agent: &mut Agent, e: Elem, b: &[u8]) -> Value {
    let n = match e {
        Elem::Int8 => b[0] as i8 as f64,
        Elem::Uint8 | Elem::Uint8Clamped => b[0] as f64,
        Elem::Int16 => i16::from_le_bytes([b[0], b[1]]) as f64,
        Elem::Uint16 => u16::from_le_bytes([b[0], b[1]]) as f64,
        Elem::Int32 => i32::from_le_bytes(b[..4].try_into().unwrap()) as f64,
        Elem::Uint32 => u32::from_le_bytes(b[..4].try_into().unwrap()) as f64,
        Elem::Float16 => f16_to_f64(u16::from_le_bytes([b[0], b[1]])),
        Elem::Float32 => f32::from_le_bytes(b[..4].try_into().unwrap()) as f64,
        Elem::Float64 => f64::from_le_bytes(b[..8].try_into().unwrap()),
        Elem::BigInt64 => {
            let x = i64::from_le_bytes(b[..8].try_into().unwrap());
            return Value::BigInt(agent.heap.alloc_bigint(BigInt::from_i64(x)));
        }
        Elem::BigUint64 => {
            let x = u64::from_le_bytes(b[..8].try_into().unwrap());
            return Value::BigInt(agent.heap.alloc_bigint(BigInt::from_u64(x)));
        }
    };
    Value::Number(n)
}

// ---------------------------------------------------------------------------- buffers

/// The buffer's data, if `o` is an ArrayBuffer.
pub fn buffer(agent: &Agent, o: ObjRef) -> Option<&BufferData> {
    match &agent.heap.obj(o).kind {
        ObjectKind::ArrayBuffer(d) => Some(d),
        _ => None,
    }
}

pub fn buffer_mut(agent: &mut Agent, o: ObjRef) -> &mut BufferData {
    match &mut agent.heap.obj_mut(o).kind {
        ObjectKind::ArrayBuffer(d) => d,
        _ => unreachable!("an ArrayBuffer"),
    }
}

pub fn is_detached(agent: &Agent, o: ObjRef) -> bool {
    buffer(agent, o).is_some_and(|d| d.bytes.is_none())
}

/// DetachArrayBuffer (25.1.3.5), for the host (structuredClone's transfer, test262's $262).
pub fn detach(agent: &mut Agent, v: Value) -> JsResult<()> {
    match v {
        Value::Object(o) if buffer(agent, o).is_some_and(|b| !b.shared && !b.immutable) => {
            buffer_mut(agent, o).bytes = None;
            Ok(())
        }
        Value::Object(o) if is_immutable(agent, o) => Err(agent.type_error("an immutable ArrayBuffer cannot be detached")),
        _ => Err(agent.type_error("not an ArrayBuffer")),
    }
}

/// ArrayBufferByteLength (25.1.3.x): 0 once detached.
pub fn byte_length(agent: &Agent, o: ObjRef) -> usize {
    buffer(agent, o).and_then(|d| d.bytes.as_ref()).map_or(0, |b| b.len())
}

/// The bytes of buffer `b` (not detached) at `at`, into `out`.
pub fn read_into(agent: &Agent, b: ObjRef, at: usize, out: &mut [u8]) {
    let n = out.len();
    buffer(agent, b).unwrap().bytes.as_ref().unwrap().with(|x| out.copy_from_slice(&x[at..at + n]));
}

/// A copy of the bytes of buffer `b` (not detached) in `r`.
pub fn read_vec(agent: &Agent, b: ObjRef, r: std::ops::Range<usize>) -> Vec<u8> {
    buffer(agent, b).unwrap().bytes.as_ref().unwrap().with(|x| x[r].to_vec())
}

/// Writes `src` into buffer `b` (not detached) at `at`.
pub fn write_at(agent: &mut Agent, b: ObjRef, at: usize, src: &[u8]) {
    buffer_mut(agent, b).bytes.as_mut().unwrap().with_mut(|x| x[at..at + src.len()].copy_from_slice(src));
}

/// Runs `f` on all the bytes of buffer `b` (not detached) to change them; a shared block's
/// under its lock, so `f` is one step for the other agents.
pub fn with_bytes_mut<R>(agent: &mut Agent, b: ObjRef, f: impl FnOnce(&mut Vec<u8>) -> R) -> R {
    buffer_mut(agent, b).bytes.as_mut().unwrap().with_mut(f)
}

/// The block of a SharedArrayBuffer, for another agent to hold (`$262.agent.broadcast`, a
/// worker's postMessage).
pub fn shared_block(agent: &Agent, o: ObjRef) -> Option<std::sync::Arc<SharedBlock>> {
    match buffer(agent, o)?.bytes.as_ref()? {
        Bytes::Shared(b) => Some(b.clone()),
        Bytes::Own(_) => None,
    }
}

/// A SharedArrayBuffer of this agent over a block another agent made, `max` its
/// maxByteLength (None: fixed length).
pub fn shared_from_block(agent: &mut Agent, block: std::sync::Arc<SharedBlock>, max: Option<usize>) -> ObjRef {
    let proto = agent.intrinsics.shared_array_buffer_prototype;
    agent.new_object_of(
        Some(proto),
        ObjectKind::ArrayBuffer(BufferData { bytes: Some(Bytes::Shared(block)), max, shared: true, immutable: false }),
    )
}

/// CreateByteDataBlock (6.2.9.1): `n` zero bytes, or a RangeError if they cannot be had.
fn new_block(agent: &mut Agent, n: usize) -> JsResult<Vec<u8>> {
    let cap = agent.heap.limit_bytes.unwrap_or(MAX_BUFFER).min(MAX_BUFFER);
    let mut v = Vec::new();
    if n > cap || v.try_reserve_exact(n).is_err() {
        return Err(agent.range_error("Array buffer allocation failed"));
    }
    v.resize(n, 0);
    Ok(v)
}

fn this_buffer(agent: &mut Agent, this: Value, name: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if buffer(agent, o).is_some_and(|b| !b.shared) => Ok(o),
        _ => Err(agent.type_error(&format!("ArrayBuffer.prototype.{name} called on a non-ArrayBuffer"))),
    }
}

fn this_shared(agent: &mut Agent, this: Value, name: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if buffer(agent, o).is_some_and(|b| b.shared) => Ok(o),
        _ => Err(agent.type_error(&format!("SharedArrayBuffer.prototype.{name} called on a non-SharedArrayBuffer"))),
    }
}

fn shared_byte_length(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_shared(agent, this, "byteLength")?;
    Ok(Value::Number(byte_length(agent, o) as f64))
}

fn shared_growable(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_shared(agent, this, "growable")?;
    Ok(Value::Bool(buffer(agent, o).unwrap().max.is_some()))
}

fn shared_max_byte_length(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_shared(agent, this, "maxByteLength")?;
    let d = buffer(agent, o).unwrap();
    Ok(Value::Number(d.max.unwrap_or_else(|| d.bytes.as_ref().map_or(0, |b| b.len())) as f64))
}

/// SharedArrayBuffer.prototype.grow (25.2.5.3): never smaller.
fn shared_grow(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_shared(agent, this, "grow")?;
    let Some(max) = buffer(agent, o).unwrap().max else {
        return Err(agent.type_error("SharedArrayBuffer.prototype.grow called on a fixed-length SharedArrayBuffer"));
    };
    let n = to_index(agent, arg(args, 0))?;
    let cur = byte_length(agent, o);
    if n > max as f64 || (n as usize) < cur {
        return Err(agent.range_error("SharedArrayBuffer.prototype.grow: invalid length"));
    }
    // Under the block's lock: the length is read again there, as another agent may have
    // grown it since (it never shrinks).
    if let Some(b) = buffer_mut(agent, o).bytes.as_mut() {
        b.with_mut(|v| {
            if v.len() < n as usize {
                v.resize(n as usize, 0);
            }
        });
    }
    Ok(Value::Undefined)
}

/// SharedArrayBuffer.prototype.slice (25.2.5.6).
fn shared_slice(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_shared(agent, this, "slice")?;
    let len = byte_length(agent, o) as f64;
    let rel = |r: f64| if r < 0.0 { (len + r).max(0.0) } else { r.min(len) };
    let first = rel(agent.to_integer_or_infinity(arg(args, 0))?);
    let fin = match arg(args, 1) {
        Value::Undefined => len,
        v => rel(agent.to_integer_or_infinity(v)?),
    };
    let new_len = (fin - first).max(0.0);
    let default = Value::Object(agent.intrinsics.shared_array_buffer);
    let ctor = species_constructor(agent, o, default)?;
    let new = agent.construct(ctor, &[Value::Number(new_len)], None)?;
    let n = match new {
        Value::Object(n) if buffer(agent, n).is_some_and(|b| b.shared) => n,
        _ => return Err(agent.type_error("SharedArrayBuffer species did not make a SharedArrayBuffer")),
    };
    if n == o {
        return Err(agent.type_error("SharedArrayBuffer species gave back the same SharedArrayBuffer"));
    }
    if (byte_length(agent, n) as f64) < new_len {
        return Err(agent.type_error("SharedArrayBuffer species made a too small SharedArrayBuffer"));
    }
    let count = new_len as usize;
    if count > 0 {
        let from = read_vec(agent, o, first as usize..first as usize + count);
        write_at(agent, n, 0, &from);
    }
    Ok(new)
}

/// AllocateArrayBuffer (25.1.3.1).
pub fn allocate_buffer(agent: &mut Agent, nt: Option<ObjRef>, len: usize, max: Option<usize>) -> JsResult<ObjRef> {
    allocate(agent, nt, len, max, false)
}

/// AllocateArrayBuffer and AllocateSharedArrayBuffer (25.2.2.1).
fn allocate(agent: &mut Agent, nt: Option<ObjRef>, len: usize, max: Option<usize>, shared: bool) -> JsResult<ObjRef> {
    if let Some(m) = max {
        if len > m {
            return Err(agent.range_error("ArrayBuffer length is larger than its maxByteLength"));
        }
    }
    let default = if shared { agent.intrinsics.shared_array_buffer_prototype } else { agent.intrinsics.array_buffer_prototype };
    let proto = super::array::proto_from_ctor(agent, nt, default)?;
    let bytes = new_block(agent, len)?;
    if let Some(m) = max {
        let cap = agent.heap.limit_bytes.unwrap_or(MAX_BUFFER).min(MAX_BUFFER);
        if m > cap {
            return Err(agent.range_error("ArrayBuffer maxByteLength is too large"));
        }
    }
    let bytes = if shared { Bytes::Shared(std::sync::Arc::new(SharedBlock::new(bytes))) } else { Bytes::Own(bytes) };
    Ok(agent.new_object_of(Some(proto), ObjectKind::ArrayBuffer(BufferData { bytes: Some(bytes), max, shared, immutable: false })))
}

/// ArrayBuffer (25.1.4.1).
fn buffer_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    new_buffer(agent, args, nt, false)
}

/// SharedArrayBuffer (25.2.3.1).
fn shared_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    new_buffer(agent, args, nt, true)
}

fn new_buffer(agent: &mut Agent, args: &[Value], nt: Option<ObjRef>, shared: bool) -> JsResult<Value> {
    let name = if shared { "SharedArrayBuffer" } else { "ArrayBuffer" };
    let Some(nt) = nt else { return Err(agent.type_error(&format!("Constructor {name} requires 'new'"))) };
    let len = to_index(agent, arg(args, 0))?;
    // GetArrayBufferMaxByteLengthOption (25.1.3.7).
    let max = match arg(args, 1) {
        Value::Object(o) => {
            let km = agent.heap.key("maxByteLength");
            match agent.get_prop(o, km)? {
                Value::Undefined => None,
                v => Some(to_index(agent, v)?),
            }
        }
        _ => None,
    };
    let to_usize = |n: f64| if n > usize::MAX as f64 { usize::MAX } else { n as usize };
    Ok(Value::Object(allocate(agent, Some(nt), to_usize(len), max.map(to_usize), shared)?))
}

fn is_view(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(matches!(
        arg(args, 0),
        Value::Object(o) if matches!(agent.heap.obj(o).kind, ObjectKind::DataView(_) | ObjectKind::TypedArray(_))
    )))
}

fn species(_: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(this)
}

fn get_byte_length(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_buffer(agent, this, "byteLength")?;
    Ok(Value::Number(byte_length(agent, o) as f64))
}

fn get_max_byte_length(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_buffer(agent, this, "maxByteLength")?;
    let d = buffer(agent, o).unwrap();
    Ok(Value::Number(match (&d.bytes, d.max) {
        (None, _) => 0.0,
        (Some(_), Some(m)) => m as f64,
        (Some(b), None) => b.len() as f64,
    }))
}

fn get_resizable(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_buffer(agent, this, "resizable")?;
    Ok(Value::Bool(buffer(agent, o).unwrap().max.is_some()))
}

fn get_detached(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_buffer(agent, this, "detached")?;
    Ok(Value::Bool(is_detached(agent, o)))
}

/// ArrayBuffer.prototype.resize (25.1.6.6).
fn resize(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_buffer(agent, this, "resize")?;
    let Some(max) = buffer(agent, o).unwrap().max else {
        return Err(agent.type_error("ArrayBuffer.prototype.resize called on a fixed-length ArrayBuffer"));
    };
    if is_immutable(agent, o) {
        return Err(agent.type_error("ArrayBuffer.prototype.resize called on an immutable ArrayBuffer"));
    }
    let n = to_index(agent, arg(args, 0))?;
    if is_detached(agent, o) {
        return Err(agent.type_error("ArrayBuffer.prototype.resize called on a detached ArrayBuffer"));
    }
    if n > max as f64 {
        return Err(agent.range_error("ArrayBuffer.prototype.resize: the length is past maxByteLength"));
    }
    if let Some(b) = buffer_mut(agent, o).bytes.as_mut() {
        b.with_mut(|v| v.resize(n as usize, 0));
    }
    Ok(Value::Undefined)
}

/// SpeciesConstructor (7.3.22).
pub fn species_constructor(agent: &mut Agent, o: ObjRef, default: Value) -> JsResult<Value> {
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
    if s.is_nullish() {
        return Ok(default);
    }
    if agent.is_constructor(s) {
        return Ok(s);
    }
    Err(agent.type_error("object.constructor[Symbol.species] is not a constructor"))
}

/// ArrayBuffer.prototype.slice (25.1.6.7).
fn slice(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_buffer(agent, this, "slice")?;
    if is_detached(agent, o) {
        return Err(agent.type_error("ArrayBuffer.prototype.slice called on a detached ArrayBuffer"));
    }
    let len = byte_length(agent, o) as f64;
    let rel = |r: f64| if r < 0.0 { (len + r).max(0.0) } else { r.min(len) };
    let first = rel(agent.to_integer_or_infinity(arg(args, 0))?);
    let fin = match arg(args, 1) {
        Value::Undefined => len,
        v => rel(agent.to_integer_or_infinity(v)?),
    };
    let new_len = (fin - first).max(0.0);
    let default = Value::Object(agent.intrinsics.array_buffer);
    let ctor = species_constructor(agent, o, default)?;
    let new = agent.construct(ctor, &[Value::Number(new_len)], None)?;
    let n = match new {
        Value::Object(n) if buffer(agent, n).is_some() => n,
        _ => return Err(agent.type_error("ArrayBuffer species did not make an ArrayBuffer")),
    };
    if is_detached(agent, n) {
        return Err(agent.type_error("ArrayBuffer species made a detached ArrayBuffer"));
    }
    if is_immutable(agent, n) {
        return Err(agent.type_error("ArrayBuffer species made an immutable ArrayBuffer"));
    }
    if n == o {
        return Err(agent.type_error("ArrayBuffer species gave back the same ArrayBuffer"));
    }
    if (byte_length(agent, n) as f64) < new_len {
        return Err(agent.type_error("ArrayBuffer species made a too small ArrayBuffer"));
    }
    if is_detached(agent, o) {
        return Err(agent.type_error("ArrayBuffer.prototype.slice: the ArrayBuffer was detached"));
    }
    let current = byte_length(agent, o) as f64;
    if first < current {
        let count = new_len.min(current - first) as usize;
        let from = read_vec(agent, o, first as usize..first as usize + count);
        write_at(agent, n, 0, &from);
    }
    Ok(new)
}

/// How ArrayBufferCopyAndDetach makes the new buffer.
#[derive(Clone, Copy, PartialEq)]
enum Keep {
    Resizability,
    FixedLength,
    Immutable,
}

/// ArrayBufferCopyAndDetach (25.1.3.3): transfer / transferToFixedLength / transferToImmutable.
fn copy_and_detach(agent: &mut Agent, this: Value, args: &[Value], keep: Keep) -> JsResult<Value> {
    let o = this_buffer(agent, this, "transfer")?;
    let new_len = match arg(args, 0) {
        Value::Undefined => byte_length(agent, o) as f64,
        v => to_index(agent, v)?,
    };
    if is_detached(agent, o) {
        return Err(agent.type_error("ArrayBuffer.prototype.transfer called on a detached ArrayBuffer"));
    }
    if is_immutable(agent, o) {
        return Err(agent.type_error("ArrayBuffer.prototype.transfer called on an immutable ArrayBuffer"));
    }
    let max = if keep == Keep::Resizability { buffer(agent, o).unwrap().max } else { None };
    let ab = agent.intrinsics.array_buffer;
    let new_len = if new_len > usize::MAX as f64 { usize::MAX } else { new_len as usize };
    let n = allocate_buffer(agent, Some(ab), new_len, max)?;
    let old = match buffer_mut(agent, o).bytes.take() {
        Some(Bytes::Own(v)) => v,
        _ => Vec::new(),
    };
    let count = old.len().min(new_len);
    write_at(agent, n, 0, &old[..count]);
    buffer_mut(agent, n).immutable = keep == Keep::Immutable;
    Ok(Value::Object(n))
}

fn transfer(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    copy_and_detach(agent, this, args, Keep::Resizability)
}
fn transfer_to_fixed_length(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    copy_and_detach(agent, this, args, Keep::FixedLength)
}
fn transfer_to_immutable(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    copy_and_detach(agent, this, args, Keep::Immutable)
}

/// get ArrayBuffer.prototype.immutable.
fn get_immutable(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_buffer(agent, this, "immutable")?;
    Ok(Value::Bool(is_immutable(agent, o)))
}

/// ArrayBuffer.prototype.sliceToImmutable (start, end): a new immutable buffer of a copy.
fn slice_to_immutable(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_buffer(agent, this, "sliceToImmutable")?;
    if is_detached(agent, o) {
        return Err(agent.type_error("ArrayBuffer.prototype.sliceToImmutable called on a detached ArrayBuffer"));
    }
    let len = byte_length(agent, o) as f64;
    // ResolveBounds.
    let rel = |r: f64| if r < 0.0 { (len + r).max(0.0) } else { r.min(len) };
    let first = rel(agent.to_integer_or_infinity(arg(args, 0))?);
    let fin = match arg(args, 1) {
        Value::Undefined => len,
        v => rel(agent.to_integer_or_infinity(v)?),
    };
    let new_len = (fin - first).max(0.0);
    if is_detached(agent, o) {
        return Err(agent.type_error("ArrayBuffer.prototype.sliceToImmutable: the ArrayBuffer was detached"));
    }
    if (byte_length(agent, o) as f64) < fin {
        return Err(agent.range_error("ArrayBuffer.prototype.sliceToImmutable: the ArrayBuffer shrank"));
    }
    let ab = agent.intrinsics.array_buffer;
    let n = allocate_buffer(agent, Some(ab), new_len as usize, None)?;
    let (a, b) = (first as usize, first as usize + new_len as usize);
    let from = read_vec(agent, o, a..b);
    write_at(agent, n, 0, &from);
    buffer_mut(agent, n).immutable = true;
    Ok(Value::Object(n))
}

// ---------------------------------------------------------------------------- DataView

fn view(agent: &Agent, o: ObjRef) -> Option<&ViewData> {
    match &agent.heap.obj(o).kind {
        ObjectKind::DataView(d) => Some(d),
        _ => None,
    }
}

/// The view's length now, or None if it is out of bounds (IsViewOutOfBounds 25.3.1.3).
fn view_length(agent: &Agent, o: ObjRef) -> Option<usize> {
    let v = view(agent, o)?;
    if is_detached(agent, v.buffer) {
        return None;
    }
    let blen = byte_length(agent, v.buffer);
    let end = match v.length {
        Some(l) => v.offset.checked_add(l)?,
        None => blen,
    };
    if v.offset > blen || end > blen {
        return None;
    }
    Some(end - v.offset)
}

/// DataView (25.3.2.1).
fn view_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor DataView requires 'new'")) };
    let b = match arg(args, 0) {
        Value::Object(b) if buffer(agent, b).is_some() => b,
        _ => return Err(agent.type_error("DataView: the first argument is not an ArrayBuffer")),
    };
    let offset = to_index(agent, arg(args, 1))?;
    if is_detached(agent, b) {
        return Err(agent.type_error("DataView: the ArrayBuffer is detached"));
    }
    let blen = byte_length(agent, b) as f64;
    if offset > blen {
        return Err(agent.range_error("DataView: the offset is past the end of the buffer"));
    }
    let fixed = buffer(agent, b).unwrap().max.is_none();
    let length = match arg(args, 2) {
        Value::Undefined => {
            if fixed {
                Some(blen - offset)
            } else {
                None
            }
        }
        v => {
            let l = to_index(agent, v)?;
            if offset + l > blen {
                return Err(agent.range_error("DataView: the length runs past the end of the buffer"));
            }
            Some(l)
        }
    };
    let dp = agent.intrinsics.data_view_prototype;
    let proto = super::array::proto_from_ctor(agent, Some(nt), dp)?;
    if is_detached(agent, b) {
        return Err(agent.type_error("DataView: the ArrayBuffer is detached"));
    }
    let blen = byte_length(agent, b) as f64;
    if offset > blen {
        return Err(agent.range_error("DataView: the offset is past the end of the buffer"));
    }
    if !args.get(2).is_none_or(|v| v.is_undefined()) && offset + length.unwrap_or(0.0) > blen {
        return Err(agent.range_error("DataView: the length runs past the end of the buffer"));
    }
    let data = ViewData { buffer: b, offset: offset as usize, length: length.map(|l| l as usize) };
    Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::DataView(data))))
}

fn this_view(agent: &mut Agent, this: Value, name: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if view(agent, o).is_some() => Ok(o),
        _ => Err(agent.type_error(&format!("DataView.prototype.{name} called on a non-DataView"))),
    }
}

fn view_buffer(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_view(agent, this, "buffer")?;
    Ok(Value::Object(view(agent, o).unwrap().buffer))
}

fn view_byte_length(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_view(agent, this, "byteLength")?;
    // Out of bounds (detached too): 0, as the spec says since 2026.
    Ok(Value::Number(view_length(agent, o).unwrap_or(0) as f64))
}

fn view_byte_offset(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = this_view(agent, this, "byteOffset")?;
    Ok(Value::Number(match view_length(agent, o) {
        Some(_) => view(agent, o).unwrap().offset as f64,
        None => 0.0,
    }))
}

/// GetViewValue (25.3.1.5) and SetViewValue (25.3.1.6).
fn view_access(agent: &mut Agent, this: Value, args: &[Value], e: Elem, set: bool) -> JsResult<Value> {
    let o = this_view(agent, this, if set { "setValue" } else { "getValue" })?;
    if set {
        let b = view(agent, o).unwrap().buffer;
        if is_immutable(agent, b) {
            return Err(agent.type_error("DataView: the buffer is immutable"));
        }
    }
    let index = to_index(agent, arg(args, 0))?;
    let value = if set { Some(to_numeric_for(agent, e, arg(args, 1))?) } else { None };
    let little = agent.to_boolean(arg(args, if set { 2 } else { 1 }));
    let Some(size) = view_length(agent, o) else {
        return Err(agent.type_error("DataView: the view is out of bounds"));
    };
    if index + e.size() as f64 > size as f64 {
        return Err(agent.range_error("DataView: offset is outside the bounds of the view"));
    }
    let (b, at) = {
        let v = view(agent, o).unwrap();
        (v.buffer, v.offset + index as usize)
    };
    if let Some(v) = value {
        let mut raw = to_raw(agent, e, v);
        if !little {
            raw[..e.size()].reverse();
        }
        write_at(agent, b, at, &raw[..e.size()]);
        return Ok(Value::Undefined);
    }
    let mut raw = [0u8; 8];
    read_into(agent, b, at, &mut raw[..e.size()]);
    if !little {
        raw[..e.size()].reverse();
    }
    Ok(from_raw(agent, e, &raw))
}

macro_rules! view_methods {
    ($($get:ident, $set:ident, $e:expr;)*) => {$(
        fn $get(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            view_access(agent, this, args, $e, false)
        }
        fn $set(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            view_access(agent, this, args, $e, true)
        }
    )*};
}

view_methods! {
    get_int8, set_int8, Elem::Int8;
    get_uint8, set_uint8, Elem::Uint8;
    get_int16, set_int16, Elem::Int16;
    get_uint16, set_uint16, Elem::Uint16;
    get_int32, set_int32, Elem::Int32;
    get_uint32, set_uint32, Elem::Uint32;
    get_float16, set_float16, Elem::Float16;
    get_float32, set_float32, Elem::Float32;
    get_float64, set_float64, Elem::Float64;
    get_bigint64, set_bigint64, Elem::BigInt64;
    get_biguint64, set_biguint64, Elem::BigUint64;
}

fn getter(agent: &mut Agent, o: ObjRef, name: &str, f: NativeFn) {
    let g = agent.new_native_function(f, &format!("get {name}"), 0, false);
    let k = agent.heap.key(name);
    agent.heap.own_put(o, k, Attrs::accessor(false, true), PropValue::Accessor { get: Some(g), set: None });
}

fn tag(agent: &mut Agent, o: ObjRef, text: &str) {
    let k = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let t = agent.string(text);
    agent.heap.own_put(o, k, Attrs::data(false, false, true), PropValue::Data(t));
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let wc = Attrs::data(true, false, true);
    let op = agent.intrinsics.object_prototype;
    // ArrayBuffer
    let abp = agent.new_object(Some(op));
    agent.intrinsics.array_buffer_prototype = abp;
    let ab = agent.new_native_function(buffer_ctor, "ArrayBuffer", 1, true);
    agent.intrinsics.array_buffer = ab;
    agent.link_constructor(ab, abp);
    agent.define_builtin(ab, "isView", is_view, 1);
    let ks = PropertyKey::Symbol(agent.symbols.species);
    let sg = agent.new_native_function(species, "get [Symbol.species]", 0, false);
    agent.heap.own_put(ab, ks, Attrs::accessor(false, true), PropValue::Accessor { get: Some(sg), set: None });
    for (name, f) in [
        ("byteLength", get_byte_length as NativeFn),
        ("detached", get_detached),
        ("immutable", get_immutable),
        ("maxByteLength", get_max_byte_length),
        ("resizable", get_resizable),
    ] {
        getter(agent, abp, name, f);
    }
    for (name, f, len) in [
        ("resize", resize as NativeFn, 1),
        ("slice", slice, 2),
        ("transfer", transfer, 0),
        ("transferToFixedLength", transfer_to_fixed_length, 0),
        ("transferToImmutable", transfer_to_immutable, 0),
        ("sliceToImmutable", slice_to_immutable, 2),
    ] {
        agent.define_builtin(abp, name, f, len);
    }
    tag(agent, abp, "ArrayBuffer");
    agent.define_value(g, "ArrayBuffer", Value::Object(ab), wc);
    // SharedArrayBuffer
    let sbp = agent.new_object(Some(op));
    agent.intrinsics.shared_array_buffer_prototype = sbp;
    let sb = agent.new_native_function(shared_ctor, "SharedArrayBuffer", 1, true);
    agent.intrinsics.shared_array_buffer = sb;
    agent.link_constructor(sb, sbp);
    let sg = agent.new_native_function(species, "get [Symbol.species]", 0, false);
    agent.heap.own_put(sb, ks, Attrs::accessor(false, true), PropValue::Accessor { get: Some(sg), set: None });
    for (name, f) in [
        ("byteLength", shared_byte_length as NativeFn),
        ("growable", shared_growable),
        ("maxByteLength", shared_max_byte_length),
    ] {
        getter(agent, sbp, name, f);
    }
    agent.define_builtin(sbp, "grow", shared_grow, 1);
    agent.define_builtin(sbp, "slice", shared_slice, 2);
    tag(agent, sbp, "SharedArrayBuffer");
    agent.define_value(g, "SharedArrayBuffer", Value::Object(sb), wc);
    // DataView
    let dvp = agent.new_object(Some(op));
    agent.intrinsics.data_view_prototype = dvp;
    let dv = agent.new_native_function(view_ctor, "DataView", 1, true);
    agent.link_constructor(dv, dvp);
    for (name, f) in [("buffer", view_buffer as NativeFn), ("byteLength", view_byte_length), ("byteOffset", view_byte_offset)] {
        getter(agent, dvp, name, f);
    }
    for (name, f, len) in [
        ("getBigInt64", get_bigint64 as NativeFn, 1),
        ("getBigUint64", get_biguint64, 1),
        ("getFloat16", get_float16, 1),
        ("getFloat32", get_float32, 1),
        ("getFloat64", get_float64, 1),
        ("getInt8", get_int8, 1),
        ("getInt16", get_int16, 1),
        ("getInt32", get_int32, 1),
        ("getUint8", get_uint8, 1),
        ("getUint16", get_uint16, 1),
        ("getUint32", get_uint32, 1),
        ("setBigInt64", set_bigint64, 2),
        ("setBigUint64", set_biguint64, 2),
        ("setFloat16", set_float16, 2),
        ("setFloat32", set_float32, 2),
        ("setFloat64", set_float64, 2),
        ("setInt8", set_int8, 2),
        ("setInt16", set_int16, 2),
        ("setInt32", set_int32, 2),
        ("setUint8", set_uint8, 2),
        ("setUint16", set_uint16, 2),
        ("setUint32", set_uint32, 2),
    ] {
        agent.define_builtin(dvp, name, f, len);
    }
    tag(agent, dvp, "DataView");
    agent.define_value(g, "DataView", Value::Object(dv), wc);
}
