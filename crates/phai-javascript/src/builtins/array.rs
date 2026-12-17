//! Array (23.1): the constructor, Array.from / of, and Array.prototype's methods, each the
//! spec's generic steps (they work on any array-like `this`).
//!
//! What a hostile page can give these: lengths up to 2^53 - 1 (every loop counts against the
//! script's step budget, so a loop over a huge sparse length is stopped like any other long
//! loop), arrays nested deep enough to overflow Rust's stack (flat checks the native stack),
//! callbacks that change the array while it is walked (every step reads it again, as the spec
//! says), comparators that throw or lie (sort is a merge sort that stops on the first error and
//! stays within n log n calls however the comparator answers).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::cmp::Ordering;

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

/// 2^53 - 1: the largest length an array-like may have.
const MAX_SAFE: f64 = 9007199254740991.0;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// The property key of index `n` (an integer, 0 <= n <= 2^53 - 1).
pub(crate) fn pk(agent: &mut Agent, n: f64) -> PropertyKey {
    if n < 4294967295.0 {
        PropertyKey::Index(n as u32)
    } else {
        agent.to_property_key(Value::Number(n)).expect("a number is always a key")
    }
}

fn len_key(agent: &Agent) -> PropertyKey {
    agent.names.length
}

/// A step of a long built-in loop, counted against the script's step budget.
fn tick(agent: &mut Agent) -> JsResult<()> {
    agent.native_step()
}

/// A relative index (as `start` and `end` take) clamped to 0..=len.
fn relative(agent: &mut Agent, v: Value, len: f64) -> JsResult<f64> {
    let r = agent.to_integer_or_infinity(v)?;
    Ok(if r < 0.0 { (len + r).max(0.0) } else { r.min(len) })
}

/// IsArray (7.2.2).
pub(crate) fn is_array(agent: &mut Agent, v: Value) -> JsResult<bool> {
    let Value::Object(mut o) = v else { return Ok(false) };
    // Through proxies to their target (a chain of them is walked, not recursed).
    while agent.is_proxy(o) {
        agent.native_step()?;
        o = agent.proxy_target(o)?;
    }
    Ok(agent.heap.obj(o).kind_is_array())
}

/// GetPrototypeFromConstructor (10.1.14): `new_target.prototype`, or `default` if not an object.
/// The one copy every constructor uses.
pub(crate) fn proto_from_ctor(agent: &mut Agent, new_target: Option<ObjRef>, default: ObjRef) -> JsResult<ObjRef> {
    let Some(nt) = new_target else { return Ok(default) };
    let kp = agent.names.prototype;
    match agent.get_prop(nt, kp)? {
        Value::Object(p) => Ok(p),
        _ => {
            // The default is the same intrinsic of the constructor's realm (7.3.24).
            let r = get_function_realm(agent, nt)?;
            Ok(agent.intrinsic_in(r, default))
        }
    }
}

/// GetFunctionRealm (7.3.24): through bound functions and proxies, as many levels as they go
/// (a loop); a TypeError for a revoked proxy.
pub(crate) fn get_function_realm(agent: &mut Agent, mut f: ObjRef) -> JsResult<u16> {
    loop {
        agent.native_step()?;
        match &agent.heap.obj(f).kind {
            ObjectKind::BoundFunction(b) => f = b.target,
            ObjectKind::Proxy(p) => match p.target {
                Some(t) => f = t,
                None => return Err(agent.type_error("Cannot get the realm of a revoked Proxy")),
            },
            _ => return Ok(agent.realm_of(f)),
        }
    }
}

/// ArraySpeciesCreate (10.4.2.3).
fn species_create(agent: &mut Agent, o: ObjRef, len: f64) -> JsResult<ObjRef> {
    if !is_array(agent, Value::Object(o))? {
        return array_create(agent, len);
    }
    let kc = agent.names.constructor;
    let mut c = agent.get_prop(o, kc)?;
    if let Value::Object(co) = c {
        // Another realm's %Array% makes an array of this realm (10.4.2.3 step 5).
        if agent.is_constructor(c) {
            let r = get_function_realm(agent, co)?;
            if r != agent.current_realm() {
                let theirs = agent.intrinsics.array_constructor.map(|a| agent.intrinsic_in(r, a));
                if theirs == Some(co) {
                    c = Value::Undefined;
                }
            }
        }
    }
    if let Value::Object(co) = c {
        let ks = PropertyKey::Symbol(agent.symbols.species);
        c = agent.get_prop(co, ks)?;
        if matches!(c, Value::Null) {
            c = Value::Undefined;
        }
    }
    if c.is_undefined() {
        return array_create(agent, len);
    }
    if !agent.is_constructor(c) {
        return Err(agent.type_error("Array species is not a constructor"));
    }
    match agent.construct(c, &[Value::Number(len)], None)? {
        Value::Object(a) => Ok(a),
        _ => Err(agent.type_error("Array species constructor did not make an object")),
    }
}

/// ArrayCreate (10.4.2.2) with %Array.prototype%.
fn array_create(agent: &mut Agent, len: f64) -> JsResult<ObjRef> {
    agent.array_create(len, None)
}

/// A new object made by `this` (Array.from / of) if it is a constructor, else an array.
fn construct_this(agent: &mut Agent, c: Value, len: Option<f64>) -> JsResult<ObjRef> {
    if agent.is_constructor(c) {
        let args: Vec<Value> = len.map(Value::Number).into_iter().collect();
        return match agent.construct(c, &args, None)? {
            Value::Object(a) => Ok(a),
            _ => Err(agent.type_error("constructor did not make an object")),
        };
    }
    array_create(agent, len.unwrap_or(0.0))
}

fn set_len(agent: &mut Agent, o: ObjRef, n: f64) -> JsResult<()> {
    let kl = len_key(agent);
    agent.set_prop(o, kl, Value::Number(n), true)
}

fn callable(agent: &mut Agent, f: Value, what: &str) -> JsResult<()> {
    if agent.is_callable(f) {
        Ok(())
    } else {
        Err(agent.type_error(&format!("Array.prototype.{what}: callback is not a function")))
    }
}

/// `this` as an object and its length.
fn this_len(agent: &mut Agent, this: Value) -> JsResult<(ObjRef, f64)> {
    let o = agent.to_object(this)?;
    let len = agent.length_of_array_like(o)?;
    Ok((o, len))
}

// ---------------------------------------------------------------------------- the constructor

/// Array (23.1.1.1).
fn array_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let ap = agent.intrinsics.array_prototype;
    let proto = proto_from_ctor(agent, nt, ap)?;
    match args.len() {
        0 => Ok(Value::Object(agent.array_create(0.0, Some(proto))?)),
        1 => {
            let a = agent.array_create(0.0, Some(proto))?;
            let len = args[0];
            let int_len = match len {
                Value::Number(n) => {
                    let u = crate::runtime::number::to_uint32(n) as f64;
                    if u != n {
                        return Err(agent.range_error("Invalid array length"));
                    }
                    u
                }
                v => {
                    agent.create_data_property_or_throw(a, PropertyKey::Index(0), v)?;
                    1.0
                }
            };
            set_len(agent, a, int_len)?;
            Ok(Value::Object(a))
        }
        n => {
            let a = agent.array_create(n as f64, Some(proto))?;
            for (i, v) in args.iter().enumerate() {
                agent.create_data_property_or_throw(a, PropertyKey::Index(i as u32), *v)?;
            }
            Ok(Value::Object(a))
        }
    }
}

/// Array.isArray (23.1.2.2).
fn array_is_array(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(is_array(agent, arg(args, 0))?))
}

/// Array.of (23.1.2.3).
fn array_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let len = args.len() as f64;
    let a = construct_this(agent, this, Some(len))?;
    for (i, v) in args.iter().enumerate() {
        agent.create_data_property_or_throw(a, PropertyKey::Index(i as u32), *v)?;
    }
    set_len(agent, a, len)?;
    Ok(Value::Object(a))
}

/// Array.from (23.1.2.1).
fn array_from(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (items, mapfn, this_arg) = (arg(args, 0), arg(args, 1), arg(args, 2));
    let mapping = !mapfn.is_undefined();
    if mapping && !agent.is_callable(mapfn) {
        return Err(agent.type_error("Array.from: the map function is not callable"));
    }
    let ki = PropertyKey::Symbol(agent.symbols.iterator);
    let using_iterator = if items.is_nullish() {
        Value::Undefined
    } else {
        let m = agent.get_v(items, ki)?;
        if m.is_nullish() {
            Value::Undefined
        } else if !agent.is_callable(m) {
            return Err(agent.type_error("Array.from: Symbol.iterator is not a function"));
        } else {
            m
        }
    };
    if !using_iterator.is_undefined() {
        let a = construct_this(agent, this, None)?;
        let r = agent.get_iterator_from_method(items, using_iterator)?;
        let mut k = 0.0;
        loop {
            if k >= MAX_SAFE {
                let e = agent.type_error("Array.from: too many items");
                agent.iterator_close(r, false)?;
                return Err(e);
            }
            let Some(next) = agent.iterator_step_value(r)? else {
                set_len(agent, a, k)?;
                return Ok(Value::Object(a));
            };
            let step = (|| {
                let v = if mapping { agent.call(mapfn, this_arg, &[next, Value::Number(k)])? } else { next };
                let key = pk(agent, k);
                agent.create_data_property_or_throw(a, key, v)
            })();
            if let Err(e) = step {
                agent.iterator_close(r, false)?;
                return Err(e);
            }
            k += 1.0;
        }
    }
    let array_like = agent.to_object(items)?;
    let len = agent.length_of_array_like(array_like)?;
    let a = construct_this(agent, this, Some(len))?;
    let mut k = 0.0;
    while k < len {
        tick(agent)?;
        let key = pk(agent, k);
        let v = agent.get_prop(array_like, key)?;
        let v = if mapping { agent.call(mapfn, this_arg, &[v, Value::Number(k)])? } else { v };
        agent.create_data_property_or_throw(a, key, v)?;
        k += 1.0;
    }
    set_len(agent, a, len)?;
    Ok(Value::Object(a))
}

fn array_species(_: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(this)
}

// ---------------------------------------------------------------------------- reading

/// Array.prototype.at (23.1.3.1).
fn at(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let r = agent.to_integer_or_infinity(arg(args, 0))?;
    let k = if r >= 0.0 { r } else { len + r };
    if k < 0.0 || k >= len {
        return Ok(Value::Undefined);
    }
    let key = pk(agent, k);
    agent.get_prop(o, key)
}

/// IsConcatSpreadable (23.1.3.2.1).
fn is_concat_spreadable(agent: &mut Agent, v: Value) -> JsResult<bool> {
    let Value::Object(o) = v else { return Ok(false) };
    let ks = PropertyKey::Symbol(agent.symbols.is_concat_spreadable);
    let s = agent.get_prop(o, ks)?;
    if !s.is_undefined() {
        return Ok(agent.to_boolean(s));
    }
    is_array(agent, v)
}

/// Array.prototype.concat (23.1.3.2).
fn concat(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = agent.to_object(this)?;
    let a = species_create(agent, o, 0.0)?;
    let mut n = 0.0;
    let items: Vec<Value> = std::iter::once(Value::Object(o)).chain(args.iter().copied()).collect();
    for e in items {
        if is_concat_spreadable(agent, e)? {
            let Value::Object(eo) = e else { unreachable!() };
            let len = agent.length_of_array_like(eo)?;
            if n + len > MAX_SAFE {
                return Err(agent.type_error("Array.prototype.concat: the result is too long"));
            }
            let mut k = 0.0;
            while k < len {
                tick(agent)?;
                let key = pk(agent, k);
                if agent.has_property(eo, key)? {
                    let v = agent.get_prop(eo, key)?;
                    let to = pk(agent, n);
                    agent.create_data_property_or_throw(a, to, v)?;
                }
                n += 1.0;
                k += 1.0;
            }
        } else {
            if n >= MAX_SAFE {
                return Err(agent.type_error("Array.prototype.concat: the result is too long"));
            }
            let to = pk(agent, n);
            agent.create_data_property_or_throw(a, to, e)?;
            n += 1.0;
        }
    }
    set_len(agent, a, n)?;
    Ok(Value::Object(a))
}

/// What the callback-taking methods do with its answer.
#[derive(Clone, Copy, PartialEq)]
enum Each {
    Every,
    Some,
    ForEach,
    Map,
    Filter,
}

/// every / some / forEach / map / filter (23.1.3.6, .29, .15, .21, .8): holes are skipped.
fn each(agent: &mut Agent, this: Value, args: &[Value], kind: Each, name: &str) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let (f, this_arg) = (arg(args, 0), arg(args, 1));
    callable(agent, f, name)?;
    let a = match kind {
        Each::Map => Some(species_create(agent, o, len)?),
        Each::Filter => Some(species_create(agent, o, 0.0)?),
        _ => None,
    };
    let (mut k, mut to) = (0.0, 0.0);
    while k < len {
        tick(agent)?;
        let key = pk(agent, k);
        if agent.has_property(o, key)? {
            let v = agent.get_prop(o, key)?;
            let r = agent.call(f, this_arg, &[v, Value::Number(k), Value::Object(o)])?;
            match kind {
                Each::Every if !agent.to_boolean(r) => return Ok(Value::Bool(false)),
                Each::Some if agent.to_boolean(r) => return Ok(Value::Bool(true)),
                Each::Map => agent.create_data_property_or_throw(a.unwrap(), key, r)?,
                Each::Filter if agent.to_boolean(r) => {
                    let tk = pk(agent, to);
                    agent.create_data_property_or_throw(a.unwrap(), tk, v)?;
                    to += 1.0;
                }
                _ => {}
            }
        }
        k += 1.0;
    }
    Ok(match kind {
        Each::Every => Value::Bool(true),
        Each::Some => Value::Bool(false),
        Each::ForEach => Value::Undefined,
        Each::Map | Each::Filter => Value::Object(a.unwrap()),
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
fn map(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    each(agent, this, args, Each::Map, "map")
}
fn filter(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    each(agent, this, args, Each::Filter, "filter")
}

/// find / findIndex / findLast / findLastIndex (23.1.3.9-12): every index is read, holes too.
fn find_via(agent: &mut Agent, this: Value, args: &[Value], last: bool, index: bool, name: &str) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let (f, this_arg) = (arg(args, 0), arg(args, 1));
    callable(agent, f, name)?;
    let mut i = 0.0;
    while i < len {
        tick(agent)?;
        let k = if last { len - 1.0 - i } else { i };
        let key = pk(agent, k);
        let v = agent.get_prop(o, key)?;
        let r = agent.call(f, this_arg, &[v, Value::Number(k), Value::Object(o)])?;
        if agent.to_boolean(r) {
            return Ok(if index { Value::Number(k) } else { v });
        }
        i += 1.0;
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

/// Array.prototype.includes (23.1.3.16).
fn includes(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    if len == 0.0 {
        return Ok(Value::Bool(false));
    }
    let n = agent.to_integer_or_infinity(arg(args, 1))?;
    if n == f64::INFINITY {
        return Ok(Value::Bool(false));
    }
    let mut k = if n >= 0.0 { n } else { (len + n).max(0.0) };
    let target = arg(args, 0);
    while k < len {
        tick(agent)?;
        let key = pk(agent, k);
        let v = agent.get_prop(o, key)?;
        if agent.same_value_zero(v, target) {
            return Ok(Value::Bool(true));
        }
        k += 1.0;
    }
    Ok(Value::Bool(false))
}

/// Array.prototype.indexOf (23.1.3.17).
fn index_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    if len == 0.0 {
        return Ok(Value::Number(-1.0));
    }
    let n = agent.to_integer_or_infinity(arg(args, 1))?;
    if n == f64::INFINITY {
        return Ok(Value::Number(-1.0));
    }
    let mut k = if n >= 0.0 { n } else { (len + n).max(0.0) };
    let target = arg(args, 0);
    while k < len {
        tick(agent)?;
        let key = pk(agent, k);
        if agent.has_property(o, key)? {
            let v = agent.get_prop(o, key)?;
            if agent.is_strictly_equal(v, target) {
                return Ok(Value::Number(k));
            }
        }
        k += 1.0;
    }
    Ok(Value::Number(-1.0))
}

/// Array.prototype.lastIndexOf (23.1.3.20).
fn last_index_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    if len == 0.0 {
        return Ok(Value::Number(-1.0));
    }
    let n = if args.len() > 1 { agent.to_integer_or_infinity(args[1])? } else { len - 1.0 };
    if n == f64::NEG_INFINITY {
        return Ok(Value::Number(-1.0));
    }
    let mut k = if n >= 0.0 { n.min(len - 1.0) } else { len + n };
    let target = arg(args, 0);
    while k >= 0.0 {
        tick(agent)?;
        let key = pk(agent, k);
        if agent.has_property(o, key)? {
            let v = agent.get_prop(o, key)?;
            if agent.is_strictly_equal(v, target) {
                return Ok(Value::Number(k));
            }
        }
        k -= 1.0;
    }
    Ok(Value::Number(-1.0))
}

/// Array.prototype.join (23.1.3.18).
fn join(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let sep: Vec<u16> = match arg(args, 0) {
        Value::Undefined => vec![b',' as u16],
        v => {
            let s = agent.to_string(v)?;
            agent.heap.units_of(s).to_vec()
        }
    };
    let mut out: Vec<u16> = Vec::new();
    let mut k = 0.0;
    while k < len {
        tick(agent)?;
        if k > 0.0 {
            out.extend_from_slice(&sep);
        }
        let key = pk(agent, k);
        let e = agent.get_prop(o, key)?;
        if !e.is_nullish() {
            let s = agent.to_string(e)?;
            out.extend(agent.heap.units_of(s).iter());
        }
        if out.len() > crate::runtime::string::MAX_STRING_LENGTH {
            return Err(agent.range_error("Invalid string length"));
        }
        k += 1.0;
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

/// Array.prototype.toString (23.1.3.36).
fn to_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let a = agent.to_object(this)?;
    let kj = agent.heap.key("join");
    let f = agent.get_prop(a, kj)?;
    if agent.is_callable(f) {
        return agent.call(f, Value::Object(a), &[]);
    }
    super::object_proto_to_string(agent, Value::Object(a), &[], None)
}

/// Array.prototype.toLocaleString (23.1.3.32; ECMA-402's separator is the host's, here ",").
fn to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    // ECMA-402 19.5.1 / 23.2.3.31: each element gets the locales and options.
    let pass = [args.first().copied().unwrap_or(Value::Undefined), args.get(1).copied().unwrap_or(Value::Undefined)];
    let mut out: Vec<u16> = Vec::new();
    let kl = agent.heap.key("toLocaleString");
    let mut k = 0.0;
    while k < len {
        tick(agent)?;
        if k > 0.0 {
            out.push(b',' as u16);
        }
        let key = pk(agent, k);
        let e = agent.get_prop(o, key)?;
        if !e.is_nullish() {
            let f = agent.get_v(e, kl)?;
            let r = agent.call(f, e, &pass)?;
            let s = agent.to_string(r)?;
            out.extend(agent.heap.units_of(s).iter());
        }
        if out.len() > crate::runtime::string::MAX_STRING_LENGTH {
            return Err(agent.range_error("Invalid string length"));
        }
        k += 1.0;
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

/// reduce / reduceRight (23.1.3.24-25).
fn reduce_via(agent: &mut Agent, this: Value, args: &[Value], right: bool) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let f = arg(args, 0);
    callable(agent, f, if right { "reduceRight" } else { "reduce" })?;
    if len == 0.0 && args.len() < 2 {
        return Err(agent.type_error("Reduce of an empty array with no initial value"));
    }
    let at = |i: f64| if right { len - 1.0 - i } else { i };
    let mut i = 0.0;
    let mut acc = if args.len() >= 2 {
        args[1]
    } else {
        let mut found = None;
        while found.is_none() && i < len {
            tick(agent)?;
            let key = pk(agent, at(i));
            if agent.has_property(o, key)? {
                found = Some(agent.get_prop(o, key)?);
            }
            i += 1.0;
        }
        match found {
            Some(v) => v,
            None => return Err(agent.type_error("Reduce of an empty array with no initial value")),
        }
    };
    while i < len {
        tick(agent)?;
        let k = at(i);
        let key = pk(agent, k);
        if agent.has_property(o, key)? {
            let v = agent.get_prop(o, key)?;
            acc = agent.call(f, Value::Undefined, &[acc, v, Value::Number(k), Value::Object(o)])?;
        }
        i += 1.0;
    }
    Ok(acc)
}

fn reduce(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    reduce_via(agent, this, args, false)
}
fn reduce_right(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    reduce_via(agent, this, args, true)
}

/// Array.prototype.slice (23.1.3.28).
fn slice(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let mut k = relative(agent, arg(args, 0), len)?;
    let fin = match arg(args, 1) {
        Value::Undefined => len,
        v => relative(agent, v, len)?,
    };
    let count = (fin - k).max(0.0);
    let a = species_create(agent, o, count)?;
    let mut n = 0.0;
    while k < fin {
        tick(agent)?;
        let key = pk(agent, k);
        if agent.has_property(o, key)? {
            let v = agent.get_prop(o, key)?;
            let to = pk(agent, n);
            agent.create_data_property_or_throw(a, to, v)?;
        }
        k += 1.0;
        n += 1.0;
    }
    set_len(agent, a, n)?;
    Ok(Value::Object(a))
}

/// FlattenIntoArray (23.1.3.13.1): gives the next target index.
#[allow(clippy::too_many_arguments)]
fn flatten_into(
    agent: &mut Agent,
    target: ObjRef,
    source: ObjRef,
    source_len: f64,
    start: f64,
    depth: f64,
    mapper: Option<(Value, Value)>,
) -> JsResult<f64> {
    agent.check_native_stack()?;
    let mut t = start;
    let mut s = 0.0;
    while s < source_len {
        tick(agent)?;
        let key = pk(agent, s);
        if agent.has_property(source, key)? {
            let mut e = agent.get_prop(source, key)?;
            if let Some((f, this_arg)) = mapper {
                e = agent.call(f, this_arg, &[e, Value::Number(s), Value::Object(source)])?;
            }
            if depth > 0.0 && is_array(agent, e)? {
                let Value::Object(eo) = e else { unreachable!() };
                let elen = agent.length_of_array_like(eo)?;
                t = flatten_into(agent, target, eo, elen, t, depth - 1.0, None)?;
            } else {
                if t >= MAX_SAFE {
                    return Err(agent.type_error("Array.prototype.flat: the result is too long"));
                }
                let tk = pk(agent, t);
                agent.create_data_property_or_throw(target, tk, e)?;
                t += 1.0;
            }
        }
        s += 1.0;
    }
    Ok(t)
}

/// Array.prototype.flat (23.1.3.13).
fn flat(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let depth = match arg(args, 0) {
        Value::Undefined => 1.0,
        v => agent.to_integer_or_infinity(v)?.max(0.0),
    };
    let a = species_create(agent, o, 0.0)?;
    flatten_into(agent, a, o, len, 0.0, depth, None)?;
    Ok(Value::Object(a))
}

/// Array.prototype.flatMap (23.1.3.14).
fn flat_map(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let f = arg(args, 0);
    callable(agent, f, "flatMap")?;
    let a = species_create(agent, o, 0.0)?;
    flatten_into(agent, a, o, len, 0.0, 1.0, Some((f, arg(args, 1))))?;
    Ok(Value::Object(a))
}

// ---------------------------------------------------------------------------- changing

/// Array.prototype.push (23.1.3.23).
fn push(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, mut len) = this_len(agent, this)?;
    if len + args.len() as f64 > MAX_SAFE {
        return Err(agent.type_error("Array.prototype.push: the result is too long"));
    }
    for v in args {
        let key = pk(agent, len);
        agent.set_prop(o, key, *v, true)?;
        len += 1.0;
    }
    set_len(agent, o, len)?;
    Ok(Value::Number(len))
}

/// Array.prototype.pop (23.1.3.22).
fn pop(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    if len == 0.0 {
        set_len(agent, o, 0.0)?;
        return Ok(Value::Undefined);
    }
    let key = pk(agent, len - 1.0);
    let e = agent.get_prop(o, key)?;
    agent.delete_property_or_throw(o, key)?;
    set_len(agent, o, len - 1.0)?;
    Ok(e)
}

/// Moves index `from` to `to`: its value if it has one, else `to` is deleted.
fn move_index(agent: &mut Agent, o: ObjRef, from: f64, to: f64) -> JsResult<()> {
    tick(agent)?;
    let fk = pk(agent, from);
    let tk = pk(agent, to);
    if agent.has_property(o, fk)? {
        let v = agent.get_prop(o, fk)?;
        agent.set_prop(o, tk, v, true)
    } else {
        agent.delete_property_or_throw(o, tk)
    }
}

/// Array.prototype.shift (23.1.3.27).
fn shift(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    if len == 0.0 {
        set_len(agent, o, 0.0)?;
        return Ok(Value::Undefined);
    }
    let first = agent.get_prop(o, PropertyKey::Index(0))?;
    let mut k = 1.0;
    while k < len {
        move_index(agent, o, k, k - 1.0)?;
        k += 1.0;
    }
    let last = pk(agent, len - 1.0);
    agent.delete_property_or_throw(o, last)?;
    set_len(agent, o, len - 1.0)?;
    Ok(first)
}

/// Array.prototype.unshift (23.1.3.37).
fn unshift(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let n = args.len() as f64;
    if n > 0.0 {
        if len + n > MAX_SAFE {
            return Err(agent.type_error("Array.prototype.unshift: the result is too long"));
        }
        let mut k = len;
        while k > 0.0 {
            move_index(agent, o, k - 1.0, k + n - 1.0)?;
            k -= 1.0;
        }
        for (j, v) in args.iter().enumerate() {
            agent.set_prop(o, PropertyKey::Index(j as u32), *v, true)?;
        }
    }
    set_len(agent, o, len + n)?;
    Ok(Value::Number(len + n))
}

/// Array.prototype.splice (23.1.3.31).
fn splice(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let start = relative(agent, arg(args, 0), len)?;
    let items = if args.len() > 2 { &args[2..] } else { &[][..] };
    let ic = items.len() as f64;
    let dc = match args.len() {
        0 => 0.0,
        1 => len - start,
        _ => agent.to_integer_or_infinity(args[1])?.max(0.0).min(len - start),
    };
    if len + ic - dc > MAX_SAFE {
        return Err(agent.type_error("Array.prototype.splice: the result is too long"));
    }
    let a = species_create(agent, o, dc)?;
    let mut k = 0.0;
    while k < dc {
        tick(agent)?;
        let fk = pk(agent, start + k);
        if agent.has_property(o, fk)? {
            let v = agent.get_prop(o, fk)?;
            let tk = pk(agent, k);
            agent.create_data_property_or_throw(a, tk, v)?;
        }
        k += 1.0;
    }
    set_len(agent, a, dc)?;
    if ic < dc {
        let mut k = start;
        while k < len - dc {
            move_index(agent, o, k + dc, k + ic)?;
            k += 1.0;
        }
        let mut k = len;
        while k > len - dc + ic {
            tick(agent)?;
            let key = pk(agent, k - 1.0);
            agent.delete_property_or_throw(o, key)?;
            k -= 1.0;
        }
    } else if ic > dc {
        let mut k = len - dc;
        while k > start {
            move_index(agent, o, k + dc - 1.0, k + ic - 1.0)?;
            k -= 1.0;
        }
    }
    for (i, v) in items.iter().enumerate() {
        let key = pk(agent, start + i as f64);
        agent.set_prop(o, key, *v, true)?;
    }
    set_len(agent, o, len - dc + ic)?;
    Ok(Value::Object(a))
}

/// Array.prototype.reverse (23.1.3.26).
fn reverse(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let middle = (len / 2.0).floor();
    let mut lower = 0.0;
    while lower != middle {
        tick(agent)?;
        let upper = len - lower - 1.0;
        let (lk, uk) = (pk(agent, lower), pk(agent, upper));
        let lower_exists = agent.has_property(o, lk)?;
        let lv = if lower_exists { agent.get_prop(o, lk)? } else { Value::Undefined };
        let upper_exists = agent.has_property(o, uk)?;
        let uv = if upper_exists { agent.get_prop(o, uk)? } else { Value::Undefined };
        match (lower_exists, upper_exists) {
            (true, true) => {
                agent.set_prop(o, lk, uv, true)?;
                agent.set_prop(o, uk, lv, true)?;
            }
            (false, true) => {
                agent.set_prop(o, lk, uv, true)?;
                agent.delete_property_or_throw(o, uk)?;
            }
            (true, false) => {
                agent.delete_property_or_throw(o, lk)?;
                agent.set_prop(o, uk, lv, true)?;
            }
            (false, false) => {}
        }
        lower += 1.0;
    }
    Ok(Value::Object(o))
}

/// Array.prototype.fill (23.1.3.7).
fn fill(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let mut k = relative(agent, arg(args, 1), len)?;
    let fin = match arg(args, 2) {
        Value::Undefined => len,
        v => relative(agent, v, len)?,
    };
    let v = arg(args, 0);
    while k < fin {
        tick(agent)?;
        let key = pk(agent, k);
        agent.set_prop(o, key, v, true)?;
        k += 1.0;
    }
    Ok(Value::Object(o))
}

/// Array.prototype.copyWithin (23.1.3.4).
fn copy_within(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let mut to = relative(agent, arg(args, 0), len)?;
    let mut from = relative(agent, arg(args, 1), len)?;
    let fin = match arg(args, 2) {
        Value::Undefined => len,
        v => relative(agent, v, len)?,
    };
    let mut count = (fin - from).min(len - to);
    let dir = if from < to && to < from + count {
        from += count - 1.0;
        to += count - 1.0;
        -1.0
    } else {
        1.0
    };
    while count > 0.0 {
        move_index(agent, o, from, to)?;
        from += dir;
        to += dir;
        count -= 1.0;
    }
    Ok(Value::Object(o))
}

// ---------------------------------------------------------------------------- sorting

/// SortCompare (23.1.3.30.2) with `comparefn` (undefined: by code units of ToString).
fn sort_compare(agent: &mut Agent, comparefn: Value, x: Value, y: Value) -> JsResult<Ordering> {
    match (x.is_undefined(), y.is_undefined()) {
        (true, true) => return Ok(Ordering::Equal),
        (true, false) => return Ok(Ordering::Greater),
        (false, true) => return Ok(Ordering::Less),
        _ => {}
    }
    if !comparefn.is_undefined() {
        let r = agent.call(comparefn, Value::Undefined, &[x, y])?;
        let v = agent.to_number(r)?;
        return Ok(if v < 0.0 {
            Ordering::Less
        } else if v > 0.0 {
            Ordering::Greater
        } else {
            Ordering::Equal
        });
    }
    let xs = agent.to_string(x)?;
    let ys = agent.to_string(y)?;
    agent.heap.flatten(xs);
    agent.heap.flatten(ys);
    Ok(agent.heap.units(xs).cmp_units(&agent.heap.units(ys)))
}

/// A stable merge sort that stops on the first error: n log n comparisons at most, however
/// the comparator answers (an inconsistent one only gives an implementation-defined order).
fn merge_sort(agent: &mut Agent, items: Vec<Value>, comparefn: Value) -> JsResult<Vec<Value>> {
    let n = items.len();
    // Primitives other than symbols turn into the same strings every time, without running
    // code: with the default order they are turned once, not at each comparison.
    let keys: Option<Vec<Vec<u16>>> = if comparefn.is_undefined()
        && items.iter().all(|v| matches!(v, Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null | Value::BigInt(_)))
    {
        let mut ks = Vec::with_capacity(n);
        for v in &items {
            let s = agent.to_string(*v)?;
            ks.push(agent.heap.units_of(s).to_vec());
        }
        Some(ks)
    } else {
        None
    };
    let mut src: Vec<usize> = (0..n).collect();
    let mut dst: Vec<usize> = vec![0; n];
    let mut width = 1;
    while width < n {
        let mut lo = 0;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = (lo + 2 * width).min(n);
            let (mut i, mut j, mut k) = (lo, mid, lo);
            while i < mid && j < hi {
                tick(agent)?;
                let (a, b) = (src[i], src[j]);
                let ord = match &keys {
                    Some(ks) => ks[a].cmp(&ks[b]),
                    None => sort_compare(agent, comparefn, items[a], items[b])?,
                };
                if ord == Ordering::Greater {
                    dst[k] = b;
                    j += 1;
                } else {
                    dst[k] = a;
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

/// SortIndexedProperties (23.1.3.30.1): the values, holes skipped or read through.
fn sort_indexed(agent: &mut Agent, o: ObjRef, len: f64, comparefn: Value, skip_holes: bool) -> JsResult<Vec<Value>> {
    let mut items = Vec::new();
    let mut k = 0.0;
    while k < len {
        tick(agent)?;
        let key = pk(agent, k);
        if !skip_holes || agent.has_property(o, key)? {
            items.push(agent.get_prop(o, key)?);
        }
        k += 1.0;
    }
    merge_sort(agent, items, comparefn)
}

fn check_comparefn(agent: &mut Agent, f: Value) -> JsResult<()> {
    if f.is_undefined() || agent.is_callable(f) {
        Ok(())
    } else {
        Err(agent.type_error("The comparison function must be either a function or undefined"))
    }
}

/// Array.prototype.sort (23.1.3.30).
fn sort(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let comparefn = arg(args, 0);
    check_comparefn(agent, comparefn)?;
    let (o, len) = this_len(agent, this)?;
    let sorted = sort_indexed(agent, o, len, comparefn, true)?;
    let mut j = 0.0;
    for v in &sorted {
        let key = pk(agent, j);
        agent.set_prop(o, key, *v, true)?;
        j += 1.0;
    }
    while j < len {
        tick(agent)?;
        let key = pk(agent, j);
        agent.delete_property_or_throw(o, key)?;
        j += 1.0;
    }
    Ok(Value::Object(o))
}

/// Array.prototype.toSorted (23.1.3.34).
fn to_sorted(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let comparefn = arg(args, 0);
    check_comparefn(agent, comparefn)?;
    let (o, len) = this_len(agent, this)?;
    let a = array_create(agent, len)?;
    let sorted = sort_indexed(agent, o, len, comparefn, false)?;
    for (j, v) in sorted.iter().enumerate() {
        agent.create_data_property_or_throw(a, PropertyKey::Index(j as u32), *v)?;
    }
    Ok(Value::Object(a))
}

// ---------------------------------------------------------------------------- copying

/// Array.prototype.toReversed (23.1.3.33).
fn to_reversed(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let a = array_create(agent, len)?;
    let mut k = 0.0;
    while k < len {
        tick(agent)?;
        let from = pk(agent, len - k - 1.0);
        let v = agent.get_prop(o, from)?;
        agent.create_data_property_or_throw(a, PropertyKey::Index(k as u32), v)?;
        k += 1.0;
    }
    Ok(Value::Object(a))
}

/// Array.prototype.toSpliced (23.1.3.35).
fn to_spliced(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let start = relative(agent, arg(args, 0), len)?;
    let items = if args.len() > 2 { &args[2..] } else { &[][..] };
    let skip = match args.len() {
        0 => 0.0,
        1 => len - start,
        _ => agent.to_integer_or_infinity(args[1])?.max(0.0).min(len - start),
    };
    let new_len = len + items.len() as f64 - skip;
    if new_len > MAX_SAFE {
        return Err(agent.type_error("Array.prototype.toSpliced: the result is too long"));
    }
    let a = array_create(agent, new_len)?;
    let mut i = 0.0;
    let mut r = start + skip;
    while i < start {
        tick(agent)?;
        let key = pk(agent, i);
        let v = agent.get_prop(o, key)?;
        agent.create_data_property_or_throw(a, key, v)?;
        i += 1.0;
    }
    for v in items {
        let key = pk(agent, i);
        agent.create_data_property_or_throw(a, key, *v)?;
        i += 1.0;
    }
    while i < new_len {
        tick(agent)?;
        let from = pk(agent, r);
        let v = agent.get_prop(o, from)?;
        let key = pk(agent, i);
        agent.create_data_property_or_throw(a, key, v)?;
        i += 1.0;
        r += 1.0;
    }
    Ok(Value::Object(a))
}

/// Array.prototype.with (23.1.3.39).
fn with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, len) = this_len(agent, this)?;
    let r = agent.to_integer_or_infinity(arg(args, 0))?;
    let at = if r >= 0.0 { r } else { len + r };
    if at >= len || at < 0.0 {
        return Err(agent.range_error("Array.prototype.with: index out of range"));
    }
    let a = array_create(agent, len)?;
    let mut k = 0.0;
    while k < len {
        tick(agent)?;
        let key = pk(agent, k);
        let v = if k == at { arg(args, 1) } else { agent.get_prop(o, key)? };
        agent.create_data_property_or_throw(a, key, v)?;
        k += 1.0;
    }
    Ok(Value::Object(a))
}

// ---------------------------------------------------------------------------- install

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let wc = Attrs::data(true, false, true);
    let array = agent.new_native_function(array_ctor, "Array", 1, true);
    agent.intrinsics.array_constructor = Some(array);
    let ap = agent.intrinsics.array_prototype;
    agent.link_constructor(array, ap);
    agent.define_builtin(array, "isArray", array_is_array, 1);
    agent.define_builtin(array, "from", array_from, 1);
    agent.define_builtin(array, "fromAsync", super::from_async::from_async, 1);
    agent.define_builtin(array, "of", array_of, 0);
    let ks = PropertyKey::Symbol(agent.symbols.species);
    let getter = agent.new_native_function(array_species, "get [Symbol.species]", 0, false);
    agent.heap.own_put(array, ks, Attrs::accessor(false, true), PropValue::Accessor { get: Some(getter), set: None });
    for (name, f, len) in [
        ("at", at as NativeFn, 1),
        ("concat", concat, 1),
        ("copyWithin", copy_within, 2),
        ("every", every, 1),
        ("fill", fill, 1),
        ("filter", filter, 1),
        ("find", find, 1),
        ("findIndex", find_index, 1),
        ("findLast", find_last, 1),
        ("findLastIndex", find_last_index, 1),
        ("flat", flat, 0),
        ("flatMap", flat_map, 1),
        ("forEach", for_each, 1),
        ("includes", includes, 1),
        ("indexOf", index_of, 1),
        ("join", join, 1),
        ("lastIndexOf", last_index_of, 1),
        ("map", map, 1),
        ("pop", pop, 0),
        ("push", push, 1),
        ("reduce", reduce, 1),
        ("reduceRight", reduce_right, 1),
        ("reverse", reverse, 0),
        ("shift", shift, 0),
        ("slice", slice, 2),
        ("some", some, 1),
        ("sort", sort, 1),
        ("splice", splice, 2),
        ("toLocaleString", to_locale_string, 0),
        ("toReversed", to_reversed, 0),
        ("toSorted", to_sorted, 1),
        ("toSpliced", to_spliced, 2),
        ("toString", to_string, 0),
        ("unshift", unshift, 1),
        ("with", with, 2),
    ] {
        agent.define_builtin(ap, name, f, len);
    }
    // Array.prototype [ %Symbol.unscopables% ] (23.1.3.41).
    let un = agent.new_object_of(None, ObjectKind::Ordinary);
    for name in [
        "at", "copyWithin", "entries", "fill", "find", "findIndex", "findLast", "findLastIndex", "flat", "flatMap",
        "includes", "keys", "toReversed", "toSorted", "toSpliced", "values",
    ] {
        let k = agent.heap.key(name);
        agent.heap.own_put(un, k, Attrs::DEFAULT, PropValue::Data(Value::Bool(true)));
    }
    let ku = PropertyKey::Symbol(agent.symbols.unscopables);
    agent.heap.own_put(ap, ku, Attrs::data(false, false, true), PropValue::Data(Value::Object(un)));
    agent.define_value(g, "Array", Value::Object(array), wc);
}
