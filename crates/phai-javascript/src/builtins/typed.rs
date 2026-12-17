//! TypedArray objects (23.2) and their exotic object behaviour (10.4.5).
//!
//! A typed array is a view of an ArrayBuffer: its numeric keys (every canonical numeric
//! string, "1.5" and "-0" included) are never ordinary properties; they read and write the
//! buffer's bytes, and a key out of range is simply absent (no walk up the prototype chain).
//!
//! What a page can do while a method runs: a callback, a valueOf or a species constructor can
//! detach the buffer or shrink a resizable one. Every method reads the length again where the
//! spec does, and every read or write of an element checks the index against the buffer as it
//! is at that moment, so nothing is ever read or written past the bytes.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::cmp::Ordering;

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::number;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::ops::PropertyDescriptor;
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

use super::bigint::to_index;
use super::buffer::{self, Elem};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

const KINDS: [(Elem, &str); 12] = [
    (Elem::Int8, "Int8Array"),
    (Elem::Uint8, "Uint8Array"),
    (Elem::Uint8Clamped, "Uint8ClampedArray"),
    (Elem::Int16, "Int16Array"),
    (Elem::Uint16, "Uint16Array"),
    (Elem::Int32, "Int32Array"),
    (Elem::Uint32, "Uint32Array"),
    (Elem::BigInt64, "BigInt64Array"),
    (Elem::BigUint64, "BigUint64Array"),
    (Elem::Float16, "Float16Array"),
    (Elem::Float32, "Float32Array"),
    (Elem::Float64, "Float64Array"),
];

fn kind_index(e: Elem) -> usize {
    KINDS.iter().position(|(k, _)| *k == e).unwrap()
}

/// A typed array's [[ViewedArrayBuffer]], [[TypedArrayName]] (its element type), [[ByteOffset]]
/// and [[ArrayLength]] (None: auto, it follows a resizable buffer).
pub struct TypedData {
    pub buffer: ObjRef,
    pub elem: Elem,
    pub offset: usize,
    pub length: Option<usize>,
}

fn data(agent: &Agent, o: ObjRef) -> Option<&TypedData> {
    match &agent.heap.obj(o).kind {
        ObjectKind::TypedArray(t) => Some(t),
        _ => None,
    }
}

pub fn is_typed_array(agent: &Agent, o: ObjRef) -> bool {
    data(agent, o).is_some()
}

/// The length now, or None when out of bounds or detached (IsTypedArrayOutOfBounds 10.4.5.12,
/// TypedArrayLength 10.4.5.11).
pub fn length(agent: &Agent, o: ObjRef) -> Option<usize> {
    let t = data(agent, o)?;
    if buffer::is_detached(agent, t.buffer) {
        return None;
    }
    let blen = buffer::byte_length(agent, t.buffer);
    let size = t.elem.size();
    match t.length {
        Some(l) => {
            let end = l.checked_mul(size)?.checked_add(t.offset)?;
            (t.offset <= blen && end <= blen).then_some(l)
        }
        None => (t.offset <= blen).then(|| (blen - t.offset) / size),
    }
}

/// CanonicalNumericIndexString (7.1.21) of a key, asked only of typed arrays.
pub(crate) fn numeric_key(agent: &mut Agent, o: ObjRef, key: PropertyKey) -> Option<f64> {
    if !matches!(agent.heap.obj(o).kind, ObjectKind::TypedArray(_)) {
        return None;
    }
    match key {
        PropertyKey::Index(i) => Some(i as f64),
        PropertyKey::Symbol(_) => None,
        PropertyKey::String(s) => {
            let units = agent.heap.units_of(s);
            // Only these can begin a Number's string: anything else is a plain name, at no cost.
            let first = if units.len() == 0 { return None } else { units.at(0) };
            if !(first == b'-' as u16 || first == b'I' as u16 || first == b'N' as u16 || (b'0' as u16..=b'9' as u16).contains(&first)) {
                return None;
            }
            let text = agent.heap.to_rust_string(s);
            if text == "-0" {
                return Some(-0.0);
            }
            let n = agent.string_to_number(s);
            (number::to_string(n) == text).then_some(n)
        }
    }
}

/// IsValidIntegerIndex (10.4.5.14): the element's place.
pub(crate) fn valid_index(agent: &Agent, o: ObjRef, idx: f64) -> Option<usize> {
    if idx.fract() != 0.0 || idx.is_infinite() || idx.is_nan() || (idx == 0.0 && idx.is_sign_negative()) || idx < 0.0 {
        return None;
    }
    let len = length(agent, o)?;
    ((idx as usize) < len && idx < 9007199254740992.0).then_some(idx as usize)
}

/// TypedArrayGetElement (10.4.5.15).
pub(crate) fn get_element(agent: &mut Agent, o: ObjRef, idx: f64) -> Value {
    let Some(i) = valid_index(agent, o, idx) else { return Value::Undefined };
    read(agent, o, i)
}

/// The element at a place already checked to be valid.
fn read(agent: &mut Agent, o: ObjRef, i: usize) -> Value {
    let (b, e, at) = {
        let t = data(agent, o).unwrap();
        (t.buffer, t.elem, t.offset + i * t.elem.size())
    };
    let mut raw = [0u8; 8];
    raw[..e.size()].copy_from_slice(&buffer::buffer(agent, b).unwrap().bytes.as_ref().unwrap()[at..at + e.size()]);
    buffer::from_raw(agent, e, &raw)
}

/// Writes a value already converted for the element type at a valid place.
fn write(agent: &mut Agent, o: ObjRef, i: usize, v: Value) {
    let (b, e, at) = {
        let t = data(agent, o).unwrap();
        (t.buffer, t.elem, t.offset + i * t.elem.size())
    };
    let raw = buffer::to_raw(agent, e, v);
    buffer::buffer_mut(agent, b).bytes.as_mut().unwrap()[at..at + e.size()].copy_from_slice(&raw[..e.size()]);
}

/// TypedArraySetElement (10.4.5.16): the value is converted first (that may run code), then
/// written if the place is still valid.
pub(crate) fn set_element(agent: &mut Agent, o: ObjRef, idx: f64, v: Value) -> JsResult<()> {
    let e = data(agent, o).unwrap().elem;
    let n = buffer::to_numeric_for(agent, e, v)?;
    if let Some(i) = valid_index(agent, o, idx) {
        write(agent, o, i, n);
    }
    Ok(())
}

/// [[GetOwnProperty]] of a numeric key (10.4.5.1).
pub(crate) fn element_desc(agent: &mut Agent, o: ObjRef, idx: f64) -> Option<PropertyDescriptor> {
    let i = valid_index(agent, o, idx)?;
    let v = read(agent, o, i);
    // An immutable buffer's elements are neither writable nor configurable.
    let mutable = !is_immutable(agent, o);
    Some(PropertyDescriptor::data(v, mutable, true, mutable))
}

/// Whether the typed array views an immutable buffer.
pub(crate) fn is_immutable(agent: &Agent, o: ObjRef) -> bool {
    data(agent, o).is_some_and(|t| buffer::is_immutable(agent, t.buffer))
}

/// ValidateTypedArray's ~write~ check: a TypeError for an immutable buffer.
fn must_write(agent: &mut Agent, o: ObjRef) -> JsResult<()> {
    if is_immutable(agent, o) {
        return Err(agent.type_error("the typed array's buffer is immutable"));
    }
    Ok(())
}

/// [[DefineOwnProperty]] of a numeric key (10.4.5.3).
pub(crate) fn define_element(agent: &mut Agent, o: ObjRef, idx: f64, d: PropertyDescriptor) -> JsResult<bool> {
    if is_immutable(agent, o) {
        // ValidateAndApplyPropertyDescriptor against the fixed element: only what changes
        // nothing succeeds (a value is compared as it is, never converted).
        let Some(cur) = element_desc(agent, o, idx) else { return Ok(false) };
        let same_value = match d.value {
            Some(v) => agent.same_value(v, cur.value.unwrap_or(Value::Undefined)),
            None => true,
        };
        return Ok(!d.is_accessor()
            && d.configurable != Some(true)
            && d.enumerable != Some(false)
            && d.writable != Some(true)
            && same_value);
    }
    if valid_index(agent, o, idx).is_none()
        || d.configurable == Some(false)
        || d.enumerable == Some(false)
        || d.is_accessor()
        || d.writable == Some(false)
    {
        return Ok(false);
    }
    if let Some(v) = d.value {
        set_element(agent, o, idx, v)?;
    }
    Ok(true)
}

/// Whether the typed array's length is fixed (IsTypedArrayFixedLength 10.4.5.x): for
/// [[PreventExtensions]].
pub(crate) fn is_fixed_length(agent: &Agent, o: ObjRef) -> bool {
    let t = data(agent, o).unwrap();
    t.length.is_some() && buffer::buffer(agent, t.buffer).is_some_and(|b| b.max.is_none())
}

// ---------------------------------------------------------------------------- creating

/// ValidateTypedArray (23.2.4.4): the object and its length now.
fn validate(agent: &mut Agent, v: Value) -> JsResult<(ObjRef, usize)> {
    let Value::Object(o) = v else { return Err(agent.type_error("this is not a typed array")) };
    if !is_typed_array(agent, o) {
        return Err(agent.type_error("this is not a typed array"));
    }
    match length(agent, o) {
        Some(l) => Ok((o, l)),
        None => Err(agent.type_error("the typed array is detached or out of bounds")),
    }
}

fn require(agent: &mut Agent, v: Value) -> JsResult<ObjRef> {
    match v {
        Value::Object(o) if is_typed_array(agent, o) => Ok(o),
        _ => Err(agent.type_error("this is not a typed array")),
    }
}

/// AllocateTypedArray with a length (23.2.5.1.1, 23.2.5.1.6): a new buffer of `len` elements.
fn allocate(agent: &mut Agent, e: Elem, proto: ObjRef, len: f64) -> JsResult<ObjRef> {
    let bytes = len * e.size() as f64;
    if bytes > usize::MAX as f64 {
        return Err(agent.range_error("Invalid typed array length"));
    }
    let ab = agent.intrinsics.array_buffer;
    let b = buffer::allocate_buffer(agent, Some(ab), bytes as usize, None)?;
    let t = TypedData { buffer: b, elem: e, offset: 0, length: Some(len as usize) };
    Ok(agent.new_object_of(Some(proto), ObjectKind::TypedArray(t)))
}

/// TypedArrayCreateFromConstructor (23.2.4.2).
/// `write`: the new array is written to (from, of, filter, map, slice), so its buffer may not
/// be immutable; subarray's only views.
fn create_from_ctor(agent: &mut Agent, c: Value, args: &[Value], write: bool) -> JsResult<ObjRef> {
    let new = agent.construct(c, args, None)?;
    let (o, len) = validate(agent, new)?;
    if write {
        must_write(agent, o)?;
    }
    if let [Value::Number(n)] = args {
        if (len as f64) < *n {
            return Err(agent.type_error("the species constructor made a too short typed array"));
        }
    }
    Ok(o)
}

/// TypedArraySpeciesCreate (23.2.4.1).
fn species_create(agent: &mut Agent, exemplar: ObjRef, args: &[Value], write: bool) -> JsResult<ObjRef> {
    let e = data(agent, exemplar).unwrap().elem;
    let default = Value::Object(agent.intrinsics.typed_ctors[kind_index(e)]);
    let c = buffer::species_constructor(agent, exemplar, default)?;
    let r = create_from_ctor(agent, c, args, write)?;
    if data(agent, r).unwrap().elem.is_bigint() != e.is_bigint() {
        return Err(agent.type_error("the species constructor made a typed array of the other content type"));
    }
    Ok(r)
}

/// TypedArrayCreateSameType (23.2.4.3).
fn create_same_type(agent: &mut Agent, exemplar: ObjRef, len: usize) -> JsResult<ObjRef> {
    let e = data(agent, exemplar).unwrap().elem;
    let c = Value::Object(agent.intrinsics.typed_ctors[kind_index(e)]);
    create_from_ctor(agent, c, &[Value::Number(len as f64)], false)
}

/// IteratorToList (7.4.x) of GetIteratorFromMethod.
fn iterate_to_list(agent: &mut Agent, v: Value, method: Value) -> JsResult<Vec<Value>> {
    let r = agent.get_iterator_from_method(v, method)?;
    let mut out = Vec::new();
    while let Some(x) = agent.iterator_step_value(r)? {
        agent.native_step()?;
        out.push(x);
    }
    Ok(out)
}

/// A typed array constructor (23.2.5.1).
fn typed_ctor(agent: &mut Agent, e: Elem, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let name = KINDS[kind_index(e)].1;
    let Some(nt) = nt else { return Err(agent.type_error(&format!("Constructor {name} requires 'new'"))) };
    let default = agent.intrinsics.typed_protos[kind_index(e)];
    let first = arg(args, 0);
    let Value::Object(src) = first else {
        // A length (or nothing): ToIndex, then AllocateTypedArray finds the prototype
        // (23.2.5.1 step 6.c), so a Symbol is a TypeError before new.target is read.
        let len = if args.is_empty() { 0.0 } else { to_index(agent, first)? };
        let proto = super::array::proto_from_ctor(agent, Some(nt), default)?;
        return Ok(Value::Object(allocate(agent, e, proto, len)?));
    };
    let proto = super::array::proto_from_ctor(agent, Some(nt), default)?;
    if is_typed_array(agent, src) {
        // InitializeTypedArrayFromTypedArray (23.2.5.1.2).
        let Some(len) = length(agent, src) else {
            return Err(agent.type_error("the source typed array is detached or out of bounds"));
        };
        let se = data(agent, src).unwrap().elem;
        if se.is_bigint() != e.is_bigint() {
            return Err(agent.type_error("Cannot mix BigInt and other types"));
        }
        let o = allocate(agent, e, proto, len as f64)?;
        if se == e {
            let (sb, so) = {
                let t = data(agent, src).unwrap();
                (t.buffer, t.offset)
            };
            let bytes = buffer::buffer(agent, sb).unwrap().bytes.as_ref().unwrap()[so..so + len * e.size()].to_vec();
            let b = data(agent, o).unwrap().buffer;
            buffer::buffer_mut(agent, b).bytes.as_mut().unwrap().copy_from_slice(&bytes);
        } else {
            for i in 0..len {
                agent.native_step()?;
                let v = read(agent, src, i);
                write(agent, o, i, v);
            }
        }
        return Ok(Value::Object(o));
    }
    if buffer::buffer(agent, src).is_some() {
        // InitializeTypedArrayFromArrayBuffer (23.2.5.1.3).
        let offset = to_index(agent, arg(args, 1))?;
        let size = e.size() as f64;
        if offset % size != 0.0 {
            return Err(agent.range_error(&format!("start offset of {name} should be a multiple of {size}")));
        }
        let fixed = buffer::buffer(agent, src).unwrap().max.is_none();
        let new_len = match arg(args, 2) {
            Value::Undefined => None,
            v => Some(to_index(agent, v)?),
        };
        if buffer::is_detached(agent, src) {
            return Err(agent.type_error("Cannot construct a typed array on a detached ArrayBuffer"));
        }
        let blen = buffer::byte_length(agent, src) as f64;
        let length = match new_len {
            None if !fixed => {
                if offset > blen {
                    return Err(agent.range_error(&format!("Start offset {offset} is outside the bounds of the buffer")));
                }
                None
            }
            None => {
                if blen % size != 0.0 {
                    return Err(agent.range_error(&format!("byte length of {name} should be a multiple of {size}")));
                }
                if blen - offset < 0.0 {
                    return Err(agent.range_error(&format!("Start offset {offset} is outside the bounds of the buffer")));
                }
                Some(((blen - offset) / size) as usize)
            }
            Some(l) => {
                if offset + l * size > blen {
                    return Err(agent.range_error(&format!("Invalid typed array length: {l}")));
                }
                Some(l as usize)
            }
        };
        let t = TypedData { buffer: src, elem: e, offset: offset as usize, length };
        return Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::TypedArray(t))));
    }
    let ki = PropertyKey::Symbol(agent.symbols.iterator);
    let using = agent.get_method(src, ki, first)?;
    if let Some(m) = using {
        // InitializeTypedArrayFromList (23.2.5.1.4).
        let values = iterate_to_list(agent, first, m)?;
        let o = allocate(agent, e, proto, values.len() as f64)?;
        for (k, v) in values.into_iter().enumerate() {
            agent.native_step()?;
            set_element(agent, o, k as f64, v)?;
        }
        return Ok(Value::Object(o));
    }
    // InitializeTypedArrayFromArrayLike (23.2.5.1.5).
    let len = agent.length_of_array_like(src)?;
    let o = allocate(agent, e, proto, len)?;
    let mut k = 0.0;
    while k < len {
        agent.native_step()?;
        let key = key_of(agent, k);
        let v = agent.get_prop(src, key)?;
        set_element(agent, o, k, v)?;
        k += 1.0;
    }
    Ok(Value::Object(o))
}

fn key_of(agent: &mut Agent, k: f64) -> PropertyKey {
    if k < u32::MAX as f64 {
        PropertyKey::Index(k as u32)
    } else {
        let s = number::to_string(k);
        agent.heap.key(&s)
    }
}

macro_rules! ctors {
    ($($f:ident, $e:expr;)*) => {$(
        fn $f(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
            typed_ctor(agent, $e, args, nt)
        }
    )*};
}

ctors! {
    int8_ctor, Elem::Int8;
    uint8_ctor, Elem::Uint8;
    uint8c_ctor, Elem::Uint8Clamped;
    int16_ctor, Elem::Int16;
    uint16_ctor, Elem::Uint16;
    int32_ctor, Elem::Int32;
    uint32_ctor, Elem::Uint32;
    bigint64_ctor, Elem::BigInt64;
    biguint64_ctor, Elem::BigUint64;
    float16_ctor, Elem::Float16;
    float32_ctor, Elem::Float32;
    float64_ctor, Elem::Float64;
}

/// %TypedArray% (23.2.1.1): abstract.
fn abstract_ctor(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Err(agent.type_error("Abstract class TypedArray not directly constructable"))
}

/// %TypedArray%.from (23.2.2.1).
fn from(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !agent.is_constructor(this) {
        return Err(agent.type_error("TypedArray.from: this is not a constructor"));
    }
    let (source, mapfn, this_arg) = (arg(args, 0), arg(args, 1), arg(args, 2));
    let mapping = !mapfn.is_undefined();
    if mapping && !agent.is_callable(mapfn) {
        return Err(agent.type_error("TypedArray.from: the map function is not callable"));
    }
    let ki = PropertyKey::Symbol(agent.symbols.iterator);
    let using = agent.get_v(source, ki)?;
    if !using.is_nullish() {
        if !agent.is_callable(using) {
            return Err(agent.type_error("TypedArray.from: Symbol.iterator is not a function"));
        }
        let m = using;
        let values = iterate_to_list(agent, source, m)?;
        let o = create_from_ctor(agent, this, &[Value::Number(values.len() as f64)], true)?;
        for (k, v) in values.into_iter().enumerate() {
            agent.native_step()?;
            let v = if mapping { agent.call(mapfn, this_arg, &[v, Value::Number(k as f64)])? } else { v };
            let key = key_of(agent, k as f64);
            agent.set_prop(o, key, v, true)?;
        }
        return Ok(Value::Object(o));
    }
    let src = agent.to_object(source)?;
    let len = agent.length_of_array_like(src)?;
    let o = create_from_ctor(agent, this, &[Value::Number(len)], true)?;
    let mut k = 0.0;
    while k < len {
        agent.native_step()?;
        let key = key_of(agent, k);
        let v = agent.get_prop(src, key)?;
        let v = if mapping { agent.call(mapfn, this_arg, &[v, Value::Number(k)])? } else { v };
        agent.set_prop(o, key, v, true)?;
        k += 1.0;
    }
    Ok(Value::Object(o))
}

/// %TypedArray%.of (23.2.2.2).
fn of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !agent.is_constructor(this) {
        return Err(agent.type_error("TypedArray.of: this is not a constructor"));
    }
    let o = create_from_ctor(agent, this, &[Value::Number(args.len() as f64)], true)?;
    for (k, v) in args.iter().enumerate() {
        let key = key_of(agent, k as f64);
        agent.set_prop(o, key, *v, true)?;
    }
    Ok(Value::Object(o))
}

fn species(_: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(this)
}

// ---------------------------------------------------------------------------- getters

fn get_buffer(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = require(agent, this)?;
    Ok(Value::Object(data(agent, o).unwrap().buffer))
}

fn get_byte_length(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = require(agent, this)?;
    let size = data(agent, o).unwrap().elem.size();
    Ok(Value::Number(length(agent, o).map_or(0, |l| l * size) as f64))
}

fn get_byte_offset(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = require(agent, this)?;
    Ok(Value::Number(match length(agent, o) {
        Some(_) => data(agent, o).unwrap().offset as f64,
        None => 0.0,
    }))
}

fn get_length(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = require(agent, this)?;
    Ok(Value::Number(length(agent, o).unwrap_or(0) as f64))
}

fn get_tag(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    match this {
        Value::Object(o) => match data(agent, o).map(|t| t.elem) {
            Some(e) => Ok(agent.string(KINDS[kind_index(e)].1)),
            None => Ok(Value::Undefined),
        },
        _ => Ok(Value::Undefined),
    }
}

// ---------------------------------------------------------------------------- methods

fn relative(agent: &mut Agent, v: Value, len: f64, default: f64) -> JsResult<f64> {
    if v.is_undefined() {
        return Ok(default);
    }
    let r = agent.to_integer_or_infinity(v)?;
    Ok(if r < 0.0 { (len + r).max(0.0) } else { r.min(len) })
}

fn callback(agent: &mut Agent, f: Value, name: &str) -> JsResult<()> {
    if agent.is_callable(f) {
        Ok(())
    } else {
        Err(agent.type_error(&format!("TypedArray.prototype.{name}: the callback is not a function")))
    }
}

fn at(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let r = agent.to_integer_or_infinity(arg(args, 0))?;
    let k = if r >= 0.0 { r } else { len as f64 + r };
    if k < 0.0 || k >= len as f64 {
        return Ok(Value::Undefined);
    }
    Ok(get_element(agent, o, k))
}

/// %TypedArray%.prototype.copyWithin (23.2.3.6).
fn copy_within(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    must_write(agent, o)?;
    let lenf = len as f64;
    let to = relative(agent, arg(args, 0), lenf, 0.0)?;
    let from = relative(agent, arg(args, 1), lenf, 0.0)?;
    let fin = relative(agent, arg(args, 2), lenf, lenf)?;
    let count = (fin - from).min(lenf - to);
    if count > 0.0 {
        let Some(len) = length(agent, o) else {
            return Err(agent.type_error("the typed array is detached or out of bounds"));
        };
        let (b, size, off) = {
            let t = data(agent, o).unwrap();
            (t.buffer, t.elem.size(), t.offset)
        };
        // The buffer may have shrunk while the arguments were converted: the count is clamped
        // to what still fits at both ends, then copied as if through a temporary.
        let lenf = len as f64;
        let count = count.min(lenf - from).min(lenf - to);
        if count > 0.0 {
            let n = count as usize * size;
            let (from_b, to_b) = (from as usize * size + off, to as usize * size + off);
            buffer::buffer_mut(agent, b).bytes.as_mut().unwrap().copy_within(from_b..from_b + n, to_b);
        }
    }
    Ok(Value::Object(o))
}

fn iterator(agent: &mut Agent, this: Value, kind: u8) -> JsResult<Value> {
    let (o, _) = validate(agent, this)?;
    Ok(Value::Object(agent.new_array_iterator(Value::Object(o), kind)))
}
fn values(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    iterator(agent, this, 0)
}
fn keys(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    iterator(agent, this, 1)
}
fn entries(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    iterator(agent, this, 2)
}

#[derive(Clone, Copy, PartialEq)]
enum Each {
    Every,
    Some,
    ForEach,
}

fn each(agent: &mut Agent, this: Value, args: &[Value], kind: Each, name: &str) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let (f, t) = (arg(args, 0), arg(args, 1));
    callback(agent, f, name)?;
    for k in 0..len {
        agent.native_step()?;
        let v = get_element(agent, o, k as f64);
        let r = agent.call(f, t, &[v, Value::Number(k as f64), Value::Object(o)])?;
        let hit = agent.to_boolean(r);
        match kind {
            Each::Every if !hit => return Ok(Value::Bool(false)),
            Each::Some if hit => return Ok(Value::Bool(true)),
            _ => {}
        }
    }
    Ok(match kind {
        Each::Every => Value::Bool(true),
        Each::Some => Value::Bool(false),
        Each::ForEach => Value::Undefined,
    })
}
fn every(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    each(agent, this, args, Each::Every, "every")
}
fn some(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    each(agent, this, args, Each::Some, "some")
}
fn for_each(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    each(agent, this, args, Each::ForEach, "forEach")
}

fn find_via(agent: &mut Agent, this: Value, args: &[Value], last: bool, index: bool, name: &str) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let (f, t) = (arg(args, 0), arg(args, 1));
    callback(agent, f, name)?;
    for n in 0..len {
        agent.native_step()?;
        let k = if last { len - 1 - n } else { n } as f64;
        let v = get_element(agent, o, k);
        let r = agent.call(f, t, &[v, Value::Number(k), Value::Object(o)])?;
        if agent.to_boolean(r) {
            return Ok(if index { Value::Number(k) } else { v });
        }
    }
    Ok(if index { Value::Number(-1.0) } else { Value::Undefined })
}
fn find(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    find_via(agent, this, args, false, false, "find")
}
fn find_index(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    find_via(agent, this, args, false, true, "findIndex")
}
fn find_last(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    find_via(agent, this, args, true, false, "findLast")
}
fn find_last_index(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    find_via(agent, this, args, true, true, "findLastIndex")
}

/// %TypedArray%.prototype.fill (23.2.3.9).
fn fill(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    must_write(agent, o)?;
    let e = data(agent, o).unwrap().elem;
    let v = buffer::to_numeric_for(agent, e, arg(args, 0))?;
    let lenf = len as f64;
    let k = relative(agent, arg(args, 1), lenf, 0.0)?;
    let fin = relative(agent, arg(args, 2), lenf, lenf)?;
    let Some(len) = length(agent, o) else {
        return Err(agent.type_error("the typed array is detached or out of bounds"));
    };
    let fin = fin.min(len as f64);
    let mut i = k;
    while i < fin {
        agent.native_step()?;
        write(agent, o, i as usize, v);
        i += 1.0;
    }
    Ok(Value::Object(o))
}

fn filter(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let (f, t) = (arg(args, 0), arg(args, 1));
    callback(agent, f, "filter")?;
    let mut kept = Vec::new();
    for k in 0..len {
        agent.native_step()?;
        let v = get_element(agent, o, k as f64);
        let r = agent.call(f, t, &[v, Value::Number(k as f64), Value::Object(o)])?;
        if agent.to_boolean(r) {
            kept.push(v);
        }
    }
    let a = species_create(agent, o, &[Value::Number(kept.len() as f64)], true)?;
    for (n, v) in kept.into_iter().enumerate() {
        let key = key_of(agent, n as f64);
        agent.set_prop(a, key, v, true)?;
    }
    Ok(Value::Object(a))
}

fn map(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let (f, t) = (arg(args, 0), arg(args, 1));
    callback(agent, f, "map")?;
    let a = species_create(agent, o, &[Value::Number(len as f64)], true)?;
    for k in 0..len {
        agent.native_step()?;
        let v = get_element(agent, o, k as f64);
        let m = agent.call(f, t, &[v, Value::Number(k as f64), Value::Object(o)])?;
        let key = key_of(agent, k as f64);
        agent.set_prop(a, key, m, true)?;
    }
    Ok(Value::Object(a))
}

/// includes / indexOf (23.2.3.16, .17).
fn search(agent: &mut Agent, this: Value, args: &[Value], includes: bool) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let miss = if includes { Value::Bool(false) } else { Value::Number(-1.0) };
    if len == 0 {
        return Ok(miss);
    }
    let lenf = len as f64;
    let n = agent.to_integer_or_infinity(arg(args, 1))?;
    if n == f64::INFINITY {
        return Ok(miss);
    }
    let mut k = if n >= 0.0 { n } else { (lenf + n).max(0.0) };
    let target = arg(args, 0);
    while k < lenf {
        agent.native_step()?;
        if includes {
            let v = get_element(agent, o, k);
            if agent.same_value_zero(v, target) {
                return Ok(Value::Bool(true));
            }
        } else if valid_index(agent, o, k).is_some() {
            let v = get_element(agent, o, k);
            if agent.is_strictly_equal(v, target) {
                return Ok(Value::Number(k));
            }
        }
        k += 1.0;
    }
    Ok(miss)
}
fn includes(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    search(agent, this, args, true)
}
fn index_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    search(agent, this, args, false)
}

fn last_index_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    if len == 0 {
        return Ok(Value::Number(-1.0));
    }
    let lenf = len as f64;
    let n = if args.len() > 1 { agent.to_integer_or_infinity(args[1])? } else { lenf - 1.0 };
    if n == f64::NEG_INFINITY {
        return Ok(Value::Number(-1.0));
    }
    let mut k = if n >= 0.0 { n.min(lenf - 1.0) } else { lenf + n };
    let target = arg(args, 0);
    while k >= 0.0 {
        agent.native_step()?;
        if valid_index(agent, o, k).is_some() {
            let v = get_element(agent, o, k);
            if agent.is_strictly_equal(v, target) {
                return Ok(Value::Number(k));
            }
        }
        k -= 1.0;
    }
    Ok(Value::Number(-1.0))
}

fn join(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let sep: Vec<u16> = match arg(args, 0) {
        Value::Undefined => vec![b',' as u16],
        v => {
            let s = agent.to_string(v)?;
            agent.heap.units_of(s).to_vec()
        }
    };
    let mut out: Vec<u16> = Vec::new();
    for k in 0..len {
        agent.native_step()?;
        if k > 0 {
            out.extend_from_slice(&sep);
        }
        let v = get_element(agent, o, k as f64);
        if !v.is_undefined() {
            let s = agent.to_string(v)?;
            out.extend(agent.heap.units_of(s).iter());
        }
        if out.len() > crate::runtime::string::MAX_STRING_LENGTH {
            return Err(agent.range_error("Invalid string length"));
        }
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

fn reduce_via(agent: &mut Agent, this: Value, args: &[Value], right: bool) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let f = arg(args, 0);
    callback(agent, f, if right { "reduceRight" } else { "reduce" })?;
    let order = |n: usize| if right { len - 1 - n } else { n };
    let mut n = 0;
    let mut acc = if args.len() >= 2 {
        args[1]
    } else {
        if len == 0 {
            return Err(agent.type_error("Reduce of empty array with no initial value"));
        }
        n = 1;
        get_element(agent, o, order(0) as f64)
    };
    while n < len {
        agent.native_step()?;
        let k = order(n) as f64;
        let v = get_element(agent, o, k);
        acc = agent.call(f, Value::Undefined, &[acc, v, Value::Number(k), Value::Object(o)])?;
        n += 1;
    }
    Ok(acc)
}
fn reduce(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    reduce_via(agent, this, args, false)
}
fn reduce_right(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    reduce_via(agent, this, args, true)
}

fn reverse(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    must_write(agent, o)?;
    let (b, size, off) = {
        let t = data(agent, o).unwrap();
        (t.buffer, t.elem.size(), t.offset)
    };
    let bytes = &mut buffer::buffer_mut(agent, b).bytes.as_mut().unwrap()[off..off + len * size];
    // Reverse the bytes, then each element's bytes back into their order.
    bytes.reverse();
    for chunk in bytes.chunks_exact_mut(size) {
        chunk.reverse();
    }
    Ok(Value::Object(o))
}

/// %TypedArray%.prototype.set (23.2.3.26).
fn set(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let target = require(agent, this)?;
    must_write(agent, target)?;
    let off = agent.to_integer_or_infinity(arg(args, 1))?;
    if off < 0.0 {
        return Err(agent.range_error("offset is out of bounds"));
    }
    let Some(tlen) = length(agent, target) else {
        return Err(agent.type_error("the typed array is detached or out of bounds"));
    };
    let source = arg(args, 0);
    if let Value::Object(src) = source {
        if is_typed_array(agent, src) {
            // SetTypedArrayFromTypedArray (23.2.3.26.1).
            let Some(slen) = length(agent, src) else {
                return Err(agent.type_error("the source typed array is detached or out of bounds"));
            };
            let (te, se) = (data(agent, target).unwrap().elem, data(agent, src).unwrap().elem);
            if te.is_bigint() != se.is_bigint() {
                return Err(agent.type_error("Cannot mix BigInt and other types"));
            }
            if off == f64::INFINITY || slen as f64 + off > tlen as f64 {
                return Err(agent.range_error("offset is out of bounds"));
            }
            let off = off as usize;
            let (sb, so) = {
                let t = data(agent, src).unwrap();
                (t.buffer, t.offset)
            };
            let src_bytes = buffer::buffer(agent, sb).unwrap().bytes.as_ref().unwrap()[so..so + slen * se.size()].to_vec();
            if te == se {
                let (tb, to) = {
                    let t = data(agent, target).unwrap();
                    (t.buffer, t.offset)
                };
                let at = to + off * te.size();
                buffer::buffer_mut(agent, tb).bytes.as_mut().unwrap()[at..at + src_bytes.len()].copy_from_slice(&src_bytes);
            } else {
                // The source's bytes were taken first, so a shared buffer reads as it was.
                for k in 0..slen {
                    let mut raw = [0u8; 8];
                    raw[..se.size()].copy_from_slice(&src_bytes[k * se.size()..(k + 1) * se.size()]);
                    let v = buffer::from_raw(agent, se, &raw);
                    write(agent, target, off + k, v);
                }
            }
            return Ok(Value::Undefined);
        }
    }
    // SetTypedArrayFromArrayLike (23.2.3.26.2).
    let src = agent.to_object(source)?;
    let slen = agent.length_of_array_like(src)?;
    if off == f64::INFINITY || slen + off > tlen as f64 {
        return Err(agent.range_error("offset is out of bounds"));
    }
    let mut k = 0.0;
    while k < slen {
        agent.native_step()?;
        let key = key_of(agent, k);
        let v = agent.get_prop(src, key)?;
        set_element(agent, target, off + k, v)?;
        k += 1.0;
    }
    Ok(Value::Undefined)
}

/// %TypedArray%.prototype.slice (23.2.3.27).
fn slice(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let lenf = len as f64;
    let start = relative(agent, arg(args, 0), lenf, 0.0)?;
    let fin = relative(agent, arg(args, 1), lenf, lenf)?;
    let count = (fin - start).max(0.0);
    let a = species_create(agent, o, &[Value::Number(count)], true)?;
    if count > 0.0 {
        let Some(len) = length(agent, o) else {
            return Err(agent.type_error("the typed array is detached or out of bounds"));
        };
        let fin = fin.min(len as f64);
        let count = (fin - start).max(0.0) as usize;
        let (se, te) = (data(agent, o).unwrap().elem, data(agent, a).unwrap().elem);
        if se == te {
            let (sb, so) = {
                let t = data(agent, o).unwrap();
                (t.buffer, t.offset)
            };
            let (tb, to) = {
                let t = data(agent, a).unwrap();
                (t.buffer, t.offset)
            };
            let size = se.size();
            let from = start as usize * size + so;
            let n = count * size;
            // Byte by byte, forward, as the spec copies (a species view of the same buffer sees it so).
            let src = buffer::buffer(agent, sb).unwrap().bytes.as_ref().map(|b| b.len()).unwrap_or(0);
            let dst_len = buffer::buffer(agent, tb).unwrap().bytes.as_ref().map(|b| b.len()).unwrap_or(0);
            let n = n.min(src.saturating_sub(from)).min(dst_len.saturating_sub(to));
            if n == 0 {
                // Shrunk to nothing to copy: `from` may lie past the end.
            } else if sb == tb {
                let bytes = buffer::buffer_mut(agent, sb).bytes.as_mut().unwrap();
                for i in 0..n {
                    bytes[to + i] = bytes[from + i];
                }
            } else {
                let piece = buffer::buffer(agent, sb).unwrap().bytes.as_ref().unwrap()[from..from + n].to_vec();
                buffer::buffer_mut(agent, tb).bytes.as_mut().unwrap()[to..to + n].copy_from_slice(&piece);
            }
        } else {
            let mut k = start;
            let mut n = 0.0;
            while k < fin {
                agent.native_step()?;
                let v = get_element(agent, o, k);
                let key = key_of(agent, n);
                agent.set_prop(a, key, v, true)?;
                k += 1.0;
                n += 1.0;
            }
        }
    }
    Ok(Value::Object(a))
}

/// The default and the comparator's order of two elements (23.2.4.7 TypedArray SortCompare).
fn compare(agent: &mut Agent, f: Value, x: Value, y: Value) -> JsResult<Ordering> {
    if !f.is_undefined() {
        let r = agent.call(f, Value::Undefined, &[x, y])?;
        let v = agent.to_number(r)?;
        return Ok(if v < 0.0 {
            Ordering::Less
        } else if v > 0.0 {
            Ordering::Greater
        } else {
            Ordering::Equal
        });
    }
    Ok(match (x, y) {
        (Value::Number(a), Value::Number(b)) => match (a.is_nan(), b.is_nan()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ if a == 0.0 && b == 0.0 => b.is_sign_negative().cmp(&a.is_sign_negative()),
            _ => a.partial_cmp(&b).unwrap(),
        },
        (Value::BigInt(a), Value::BigInt(b)) => agent.heap.bigint(a).cmp(agent.heap.bigint(b)),
        _ => Ordering::Equal,
    })
}

/// A stable merge sort that stops on the first error (n log n comparisons at most).
fn sorted(agent: &mut Agent, o: ObjRef, len: usize, f: Value) -> JsResult<Vec<Value>> {
    let items: Vec<Value> = (0..len).map(|k| get_element(agent, o, k as f64)).collect();
    let n = items.len();
    let mut src: Vec<usize> = (0..n).collect();
    let mut dst = vec![0; n];
    let mut width = 1;
    while width < n {
        let mut lo = 0;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = (lo + 2 * width).min(n);
            let (mut i, mut j, mut k) = (lo, mid, lo);
            while i < mid && j < hi {
                agent.native_step()?;
                if compare(agent, f, items[src[i]], items[src[j]])? == Ordering::Greater {
                    dst[k] = src[j];
                    j += 1;
                } else {
                    dst[k] = src[i];
                    i += 1;
                }
                k += 1;
            }
            dst[k..k + (mid - i)].copy_from_slice(&src[i..mid]);
            k += mid - i;
            dst[k..k + (hi - j)].copy_from_slice(&src[j..hi]);
            lo = hi;
        }
        std::mem::swap(&mut src, &mut dst);
        width *= 2;
    }
    Ok(src.into_iter().map(|i| items[i]).collect())
}

fn check_comparefn(agent: &mut Agent, f: Value) -> JsResult<()> {
    if f.is_undefined() || agent.is_callable(f) {
        Ok(())
    } else {
        Err(agent.type_error("The comparison function must be either a function or undefined"))
    }
}

fn sort(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let f = arg(args, 0);
    check_comparefn(agent, f)?;
    let (o, len) = validate(agent, this)?;
    must_write(agent, o)?;
    let items = sorted(agent, o, len, f)?;
    for (k, v) in items.into_iter().enumerate() {
        if let Some(i) = valid_index(agent, o, k as f64) {
            write(agent, o, i, v);
        }
    }
    Ok(Value::Object(o))
}

fn to_sorted(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let f = arg(args, 0);
    check_comparefn(agent, f)?;
    let (o, len) = validate(agent, this)?;
    let a = create_same_type(agent, o, len)?;
    let items = sorted(agent, o, len, f)?;
    for (k, v) in items.into_iter().enumerate() {
        if let Some(i) = valid_index(agent, a, k as f64) {
            write(agent, a, i, v);
        }
    }
    Ok(Value::Object(a))
}

fn to_reversed(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let a = create_same_type(agent, o, len)?;
    for k in 0..len {
        agent.native_step()?;
        let v = get_element(agent, o, (len - 1 - k) as f64);
        set_element(agent, a, k as f64, v)?;
    }
    Ok(Value::Object(a))
}

/// %TypedArray%.prototype.with (23.2.3.36).
fn with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    let r = agent.to_integer_or_infinity(arg(args, 0))?;
    let actual = if r >= 0.0 { r } else { len as f64 + r };
    let e = data(agent, o).unwrap().elem;
    let v = buffer::to_numeric_for(agent, e, arg(args, 1))?;
    if valid_index(agent, o, actual).is_none() {
        return Err(agent.range_error("Invalid typed array index"));
    }
    let a = create_same_type(agent, o, len)?;
    for k in 0..len {
        agent.native_step()?;
        // Set: an element gone with a shrunk buffer reads undefined, stored as NaN or 0 (a
        // TypeError for BigInt).
        let x = if k as f64 == actual { v } else { get_element(agent, o, k as f64) };
        set_element(agent, a, k as f64, x)?;
    }
    Ok(Value::Object(a))
}

/// %TypedArray%.prototype.subarray (23.2.3.30).
fn subarray(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = require(agent, this)?;
    let (b, size, off, auto) = {
        let t = data(agent, o).unwrap();
        (t.buffer, t.elem.size(), t.offset, t.length.is_none())
    };
    let len = length(agent, o).unwrap_or(0) as f64;
    let start = relative(agent, arg(args, 0), len, 0.0)?;
    let begin = off as f64 + start * size as f64;
    let end = arg(args, 1);
    let list = if auto && end.is_undefined() {
        vec![Value::Object(b), Value::Number(begin)]
    } else {
        let fin = relative(agent, end, len, len)?;
        vec![Value::Object(b), Value::Number(begin), Value::Number((fin - start).max(0.0))]
    };
    Ok(Value::Object(species_create(agent, o, &list, false)?))
}

fn to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = validate(agent, this)?;
    // ECMA-402 19.5.1 / 23.2.3.31: each element gets the locales and options.
    let pass = [args.first().copied().unwrap_or(Value::Undefined), args.get(1).copied().unwrap_or(Value::Undefined)];
    let mut out: Vec<u16> = Vec::new();
    let kt = agent.heap.key("toLocaleString");
    for k in 0..len {
        agent.native_step()?;
        if k > 0 {
            out.push(b',' as u16);
        }
        let v = get_element(agent, o, k as f64);
        if !v.is_nullish() {
            let f = agent.get_v(v, kt)?;
            let r = agent.call(f, v, &pass)?;
            let s = agent.to_string(r)?;
            out.extend(agent.heap.units_of(s).iter());
        }
        if out.len() > crate::runtime::string::MAX_STRING_LENGTH {
            return Err(agent.range_error("Invalid string length"));
        }
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

// ---------------------------------------------------------------------------- base64 and hex (ES2026)

fn syntax_error(agent: &mut Agent, m: &str) -> Value {
    agent.syntax_error(m)
}

/// ValidateUint8Array: `this` must be a Uint8Array.
fn validate_uint8_write(agent: &mut Agent, v: Value) -> JsResult<ObjRef> {
    let o = validate_uint8(agent, v)?;
    must_write(agent, o)?;
    Ok(o)
}

fn validate_uint8(agent: &mut Agent, v: Value) -> JsResult<ObjRef> {
    match v {
        Value::Object(o) if data(agent, o).is_some_and(|t| t.elem == Elem::Uint8) => Ok(o),
        _ => Err(agent.type_error("not a Uint8Array")),
    }
}

/// GetOptionsObject: undefined is no options; anything but an object is a TypeError.
fn options(agent: &mut Agent, v: Value) -> JsResult<Option<ObjRef>> {
    match v {
        Value::Undefined => Ok(None),
        Value::Object(o) => Ok(Some(o)),
        _ => Err(agent.type_error("options must be an object")),
    }
}

fn option(agent: &mut Agent, opts: Option<ObjRef>, name: &str) -> JsResult<Value> {
    match opts {
        Some(o) => {
            let k = agent.heap.key(name);
            agent.get_prop(o, k)
        }
        None => Ok(Value::Undefined),
    }
}

/// One of `allowed` (exactly that string), or the first when undefined.
fn option_text(agent: &mut Agent, v: Value, allowed: &[&str], what: &str) -> JsResult<usize> {
    if v.is_undefined() {
        return Ok(0);
    }
    if let Value::String(s) = v {
        let t = agent.heap.to_rust_string(s);
        if let Some(i) = allowed.iter().position(|a| *a == t) {
            return Ok(i);
        }
    }
    Err(agent.type_error(&format!("{what} must be one of {}", allowed.join(", "))))
}

fn string_units(agent: &mut Agent, v: Value) -> JsResult<Vec<u16>> {
    match v {
        Value::String(s) => Ok(agent.heap.units_of(s).to_vec()),
        _ => Err(agent.type_error("the argument must be a string")),
    }
}

/// The bytes of a Uint8Array now (GetUint8ArrayBytes).
fn uint8_bytes(agent: &mut Agent, o: ObjRef) -> JsResult<Vec<u8>> {
    let Some(len) = length(agent, o) else {
        return Err(agent.type_error("the typed array is detached or out of bounds"));
    };
    let t = data(agent, o).unwrap();
    let (b, off) = (t.buffer, t.offset);
    Ok(buffer::buffer(agent, b).unwrap().bytes.as_ref().unwrap()[off..off + len].to_vec())
}

fn b64_value(c: u16) -> Option<u32> {
    Some(match c {
        0x41..=0x5A => c as u32 - 0x41,
        0x61..=0x7A => c as u32 - 0x61 + 26,
        0x30..=0x39 => c as u32 - 0x30 + 52,
        0x2B => 62,
        0x2F => 63,
        _ => return None,
    })
}

fn decode_chunk(chunk: &[u16]) -> [u8; 3] {
    let n = chunk.iter().fold(0u32, |acc, &c| (acc << 6) | b64_value(c).unwrap());
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

/// DecodeFinalBase64Chunk: None when extra bits are set and must not be.
fn decode_final(chunk: &[u16], strict: bool) -> Option<Vec<u8>> {
    let mut c = chunk.to_vec();
    let n = c.len();
    while c.len() < 4 {
        c.push(b'A' as u16);
    }
    let b = decode_chunk(&c);
    if strict && b[n - 1] != 0 {
        return None;
    }
    Some(b[..n - 1].to_vec())
}

fn skip_ws(s: &[u16], mut i: usize) -> usize {
    while i < s.len() && matches!(s[i], 0x09 | 0x0A | 0x0C | 0x0D | 0x20) {
        i += 1;
    }
    i
}

/// FromBase64: (read, bytes, error). `last`: 0 loose, 1 strict, 2 stop-before-partial.
fn from_base64(s: &[u16], url: bool, last: usize, max: usize) -> (usize, Vec<u8>, Option<&'static str>) {
    const BAD: Option<&str> = Some("invalid base64 string");
    let mut bytes = Vec::new();
    if max == 0 {
        return (0, bytes, None);
    }
    let (mut read, mut chunk, mut i) = (0usize, Vec::<u16>::with_capacity(4), 0usize);
    loop {
        i = skip_ws(s, i);
        if i == s.len() {
            if !chunk.is_empty() {
                match last {
                    2 => return (read, bytes, None),
                    0 if chunk.len() == 1 => return (read, bytes, BAD),
                    0 => bytes.extend(decode_final(&chunk, false).unwrap()),
                    _ => return (read, bytes, BAD),
                }
            }
            return (s.len(), bytes, None);
        }
        let mut c = s[i];
        i += 1;
        if c == b'=' as u16 {
            if chunk.len() < 2 {
                return (read, bytes, BAD);
            }
            i = skip_ws(s, i);
            if chunk.len() == 2 {
                if i == s.len() {
                    return (read, bytes, if last == 2 { None } else { BAD });
                }
                if s[i] == b'=' as u16 {
                    i = skip_ws(s, i + 1);
                }
            }
            if i < s.len() {
                return (read, bytes, BAD);
            }
            match decode_final(&chunk, last == 1) {
                Some(b) => bytes.extend(b),
                None => return (read, bytes, BAD),
            }
            return (s.len(), bytes, None);
        }
        if url {
            if c == b'+' as u16 || c == b'/' as u16 {
                return (read, bytes, BAD);
            }
            if c == b'-' as u16 {
                c = b'+' as u16;
            } else if c == b'_' as u16 {
                c = b'/' as u16;
            }
        }
        if b64_value(c).is_none() {
            return (read, bytes, BAD);
        }
        let remaining = max - bytes.len();
        if (remaining == 1 && chunk.len() == 2) || (remaining == 2 && chunk.len() == 3) {
            return (read, bytes, None);
        }
        chunk.push(c);
        if chunk.len() == 4 {
            bytes.extend(decode_chunk(&chunk));
            chunk.clear();
            read = i;
            if bytes.len() == max {
                return (read, bytes, None);
            }
        }
    }
}

/// FromHex: (read, bytes, error).
fn from_hex(s: &[u16], max: usize) -> (usize, Vec<u8>, Option<&'static str>) {
    let mut bytes = Vec::new();
    if s.len() % 2 != 0 {
        return (0, bytes, Some("a hex string must have an even length"));
    }
    let hex = |c: u16| (c < 128).then(|| (c as u8 as char).to_digit(16)).flatten();
    let mut read = 0;
    while read < s.len() && bytes.len() < max {
        let (Some(a), Some(b)) = (hex(s[read]), hex(s[read + 1])) else {
            return (read, bytes, Some("invalid hex string"));
        };
        read += 2;
        bytes.push((a * 16 + b) as u8);
    }
    (read, bytes, None)
}

fn new_uint8(agent: &mut Agent, bytes: &[u8]) -> JsResult<Value> {
    let i = kind_index(Elem::Uint8);
    let proto = agent.intrinsics.typed_protos[i];
    let o = allocate(agent, Elem::Uint8, proto, bytes.len() as f64)?;
    let b = data(agent, o).unwrap().buffer;
    buffer::buffer_mut(agent, b).bytes.as_mut().unwrap().copy_from_slice(bytes);
    Ok(Value::Object(o))
}

/// The alphabet and lastChunkHandling options, read in the spec's order.
fn base64_options(agent: &mut Agent, v: Value) -> JsResult<(bool, usize)> {
    let opts = options(agent, v)?;
    let a = option(agent, opts, "alphabet")?;
    let url = option_text(agent, a, &["base64", "base64url"], "alphabet")? == 1;
    let l = option(agent, opts, "lastChunkHandling")?;
    let last = option_text(agent, l, &["loose", "strict", "stop-before-partial"], "lastChunkHandling")?;
    Ok((url, last))
}

fn from_base64_fn(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = string_units(agent, arg(args, 0))?;
    let (url, last) = base64_options(agent, arg(args, 1))?;
    let (_, bytes, err) = from_base64(&s, url, last, usize::MAX);
    if let Some(m) = err {
        return Err(syntax_error(agent, m));
    }
    new_uint8(agent, &bytes)
}

fn from_hex_fn(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = string_units(agent, arg(args, 0))?;
    let (_, bytes, err) = from_hex(&s, usize::MAX);
    if let Some(m) = err {
        return Err(syntax_error(agent, m));
    }
    new_uint8(agent, &bytes)
}

/// Writes what was decoded, then throws the error if there was one, else { read, written }.
fn set_from(agent: &mut Agent, into: ObjRef, read: usize, bytes: Vec<u8>, err: Option<&str>) -> JsResult<Value> {
    let (b, off) = {
        let t = data(agent, into).unwrap();
        (t.buffer, t.offset)
    };
    buffer::buffer_mut(agent, b).bytes.as_mut().unwrap()[off..off + bytes.len()].copy_from_slice(&bytes);
    if let Some(m) = err {
        return Err(syntax_error(agent, m));
    }
    let r = agent.new_plain_object();
    let (kr, kw) = (agent.heap.key("read"), agent.heap.key("written"));
    agent.create_data_property_or_throw(r, kr, Value::Number(read as f64))?;
    agent.create_data_property_or_throw(r, kw, Value::Number(bytes.len() as f64))?;
    Ok(Value::Object(r))
}

fn set_from_base64(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let into = validate_uint8_write(agent, this)?;
    let s = string_units(agent, arg(args, 0))?;
    let (url, last) = base64_options(agent, arg(args, 1))?;
    let Some(len) = length(agent, into) else {
        return Err(agent.type_error("the typed array is detached or out of bounds"));
    };
    let (read, bytes, err) = from_base64(&s, url, last, len);
    set_from(agent, into, read, bytes, err)
}

fn set_from_hex(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let into = validate_uint8_write(agent, this)?;
    let s = string_units(agent, arg(args, 0))?;
    let Some(len) = length(agent, into) else {
        return Err(agent.type_error("the typed array is detached or out of bounds"));
    };
    let (read, bytes, err) = from_hex(&s, len);
    set_from(agent, into, read, bytes, err)
}

fn to_base64(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = validate_uint8(agent, this)?;
    let opts = options(agent, arg(args, 0))?;
    let a = option(agent, opts, "alphabet")?;
    let url = option_text(agent, a, &["base64", "base64url"], "alphabet")? == 1;
    let p = option(agent, opts, "omitPadding")?;
    let omit = agent.to_boolean(p);
    let bytes = uint8_bytes(agent, o)?;
    let table: &[u8; 64] = if url {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    };
    let mut out: Vec<u16> = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        let chars = c.len() + 1;
        for k in 0..4 {
            if k < chars {
                out.push(table[(n >> (18 - 6 * k) & 63) as usize] as u16);
            } else if !omit {
                out.push(b'=' as u16);
            }
        }
    }
    if out.len() > crate::runtime::string::MAX_STRING_LENGTH {
        return Err(agent.range_error("Invalid string length"));
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

fn to_hex(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = validate_uint8(agent, this)?;
    let bytes = uint8_bytes(agent, o)?;
    if bytes.len() * 2 > crate::runtime::string::MAX_STRING_LENGTH {
        return Err(agent.range_error("Invalid string length"));
    }
    let out: Vec<u16> = bytes.iter().flat_map(|b| format!("{b:02x}").encode_utf16().collect::<Vec<_>>()).collect();
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

// ---------------------------------------------------------------------------- install

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let wc = Attrs::data(true, false, true);
    let none = Attrs::data(false, false, false);
    let op = agent.intrinsics.object_prototype;
    let fp = agent.intrinsics.function_prototype;
    let tap = agent.new_object(Some(op));
    agent.intrinsics.typed_array_prototype = tap;
    let ta = agent.new_native_function(abstract_ctor, "TypedArray", 0, true);
    agent.intrinsics.typed_array = ta;
    agent.link_constructor(ta, tap);
    agent.define_builtin(ta, "from", from, 1);
    agent.define_builtin(ta, "of", of, 0);
    let ks = PropertyKey::Symbol(agent.symbols.species);
    let sg = agent.new_native_function(species, "get [Symbol.species]", 0, false);
    agent.heap.own_put(ta, ks, Attrs::accessor(false, true), PropValue::Accessor { get: Some(sg), set: None });

    for (name, f) in [
        ("buffer", get_buffer as NativeFn),
        ("byteLength", get_byte_length),
        ("byteOffset", get_byte_offset),
        ("length", get_length),
    ] {
        let gf = agent.new_native_function(f, &format!("get {name}"), 0, false);
        let k = agent.heap.key(name);
        agent.heap.own_put(tap, k, Attrs::accessor(false, true), PropValue::Accessor { get: Some(gf), set: None });
    }
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let tg = agent.new_native_function(get_tag, "get [Symbol.toStringTag]", 0, false);
    agent.heap.own_put(tap, tag, Attrs::accessor(false, true), PropValue::Accessor { get: Some(tg), set: None });
    for (name, f, len) in [
        ("at", at as NativeFn, 1),
        ("copyWithin", copy_within, 2),
        ("entries", entries, 0),
        ("every", every, 1),
        ("fill", fill, 1),
        ("filter", filter, 1),
        ("find", find, 1),
        ("findIndex", find_index, 1),
        ("findLast", find_last, 1),
        ("findLastIndex", find_last_index, 1),
        ("forEach", for_each, 1),
        ("includes", includes, 1),
        ("indexOf", index_of, 1),
        ("join", join, 1),
        ("keys", keys, 0),
        ("lastIndexOf", last_index_of, 1),
        ("map", map, 1),
        ("reduce", reduce, 1),
        ("reduceRight", reduce_right, 1),
        ("reverse", reverse, 0),
        ("set", set, 1),
        ("slice", slice, 2),
        ("some", some, 1),
        ("sort", sort, 1),
        ("subarray", subarray, 2),
        ("toLocaleString", to_locale_string, 0),
        ("toReversed", to_reversed, 0),
        ("toSorted", to_sorted, 1),
        ("with", with, 2),
    ] {
        agent.define_builtin(tap, name, f, len);
    }
    let values_fn = agent.new_native_function(values, "values", 0, false);
    let kv = agent.heap.key("values");
    agent.heap.own_put(tap, kv, wc, PropValue::Data(Value::Object(values_fn)));
    let ki = PropertyKey::Symbol(agent.symbols.iterator);
    agent.heap.own_put(tap, ki, wc, PropValue::Data(Value::Object(values_fn)));
    // toString is Array.prototype.toString itself (23.2.3.35).
    let kt = agent.heap.key("toString");
    let ap = agent.intrinsics.array_prototype;
    if let Some((_, PropValue::Data(f))) = agent.heap.own_raw(ap, kt) {
        agent.heap.own_put(tap, kt, wc, PropValue::Data(f));
    }

    let ctors: [NativeFn; 12] = [
        int8_ctor, uint8_ctor, uint8c_ctor, int16_ctor, uint16_ctor, int32_ctor, uint32_ctor, bigint64_ctor,
        biguint64_ctor, float16_ctor, float32_ctor, float64_ctor,
    ];
    let kb = agent.heap.key("BYTES_PER_ELEMENT");
    for (i, (e, name)) in KINDS.iter().enumerate() {
        let p = agent.new_object(Some(tap));
        let c = agent.new_native_function(ctors[i], name, 3, true);
        agent.heap.obj_mut(c).proto = Some(ta);
        agent.link_constructor(c, p);
        let size = Value::Number(e.size() as f64);
        agent.heap.own_put(c, kb, none, PropValue::Data(size));
        agent.heap.own_put(p, kb, none, PropValue::Data(size));
        agent.intrinsics.typed_ctors[i] = c;
        agent.intrinsics.typed_protos[i] = p;
        agent.define_value(g, name, Value::Object(c), wc);
    }
    let i = kind_index(Elem::Uint8);
    let (u8c, u8p) = (agent.intrinsics.typed_ctors[i], agent.intrinsics.typed_protos[i]);
    agent.define_builtin(u8c, "fromBase64", from_base64_fn, 1);
    agent.define_builtin(u8c, "fromHex", from_hex_fn, 1);
    for (name, f, len) in [
        ("setFromBase64", set_from_base64 as NativeFn, 1),
        ("setFromHex", set_from_hex, 1),
        ("toBase64", to_base64, 0),
        ("toHex", to_hex, 0),
    ] {
        agent.define_builtin(u8p, name, f, len);
    }
    let _ = fp;
}
