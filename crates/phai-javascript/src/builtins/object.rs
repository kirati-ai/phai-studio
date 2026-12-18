//! More of Object (20.1) and the Annex B accessors on Object.prototype (B.2.2), Error.isError,
//! Symbol.for / keyFor (the GlobalSymbolRegistry, 20.4.2.2), Object.groupBy and Map.groupBy.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use std::collections::HashMap;

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::ops::PropertyDescriptor;
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// The own enumerable string-keyed properties: keys, values, or [key, value] pairs (7.3.23).
fn enumerable_own(agent: &mut Agent, o: ObjRef, kind: u8) -> JsResult<Vec<Value>> {
    let keys = agent.own_property_keys(o)?;
    let mut out = Vec::new();
    for k in keys {
        if matches!(k, PropertyKey::Symbol(_)) {
            continue;
        }
        agent.native_step()?;
        let Some(d) = agent.get_own_property(o, k)? else { continue };
        if d.enumerable != Some(true) {
            continue;
        }
        let kv = agent.heap.key_to_value(k);
        out.push(match kind {
            0 => kv,
            1 => agent.get_prop(o, k)?,
            _ => {
                let v = agent.get_prop(o, k)?;
                Value::Object(agent.create_array_from_list(&[kv, v]))
            }
        });
    }
    Ok(out)
}

fn entries_like(agent: &mut Agent, args: &[Value], kind: u8) -> JsResult<Value> {
    let o = agent.to_object(arg(args, 0))?;
    let list = enumerable_own(agent, o, kind)?;
    Ok(Value::Object(agent.create_array_from_list(&list)))
}

fn object_values(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    entries_like(agent, args, 1)
}
fn object_entries(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    entries_like(agent, args, 2)
}

/// Object.assign (20.1.2.1).
fn object_assign(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let to = agent.to_object(arg(args, 0))?;
    for src in args.iter().skip(1) {
        if src.is_nullish() {
            continue;
        }
        let from = agent.to_object(*src)?;
        let keys = agent.own_property_keys(from)?;
        for k in keys {
            agent.native_step()?;
            if let Some(d) = agent.get_own_property(from, k)? {
                if d.enumerable == Some(true) {
                    let v = agent.get_prop(from, k)?;
                    agent.set_prop(to, k, v, true)?;
                }
            }
        }
    }
    Ok(Value::Object(to))
}

/// Object.getOwnPropertyDescriptors (20.1.2.9).
fn object_get_own_property_descriptors(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = agent.to_object(arg(args, 0))?;
    let keys = agent.own_property_keys(o)?;
    let out = agent.new_plain_object();
    for k in keys {
        agent.native_step()?;
        let d = agent.get_own_property(o, k)?;
        let dv = agent.from_property_descriptor(d);
        if !dv.is_undefined() {
            agent.create_data_property_or_throw(out, k, dv)?;
        }
    }
    Ok(Value::Object(out))
}

/// Object.hasOwn (20.1.2.13).
fn object_has_own(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = agent.to_object(arg(args, 0))?;
    let k = agent.to_property_key(arg(args, 1))?;
    Ok(Value::Bool(agent.has_own_property(o, k)?))
}

/// Runs `f` and, if it throws, closes the iterator record `r` before passing the error on.
fn or_close<T>(agent: &mut Agent, r: ObjRef, f: impl FnOnce(&mut Agent) -> JsResult<T>) -> JsResult<T> {
    match f(agent) {
        Ok(v) => Ok(v),
        Err(e) => {
            agent.iterator_close(r, false)?;
            Err(e)
        }
    }
}

/// Object.fromEntries (20.1.2.7).
fn object_from_entries(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let iterable = arg(args, 0);
    if iterable.is_nullish() {
        return Err(agent.type_error("Object.fromEntries requires an iterable"));
    }
    let obj = agent.new_plain_object();
    let r = agent.get_iterator(iterable)?;
    while let Some(next) = agent.iterator_step_value(r)? {
        agent.native_step()?;
        or_close(agent, r, |agent| {
            let Value::Object(n) = next else {
                return Err(agent.type_error("Iterator value is not an entry object"));
            };
            let k = agent.get_prop(n, PropertyKey::Index(0))?;
            let v = agent.get_prop(n, PropertyKey::Index(1))?;
            let key = agent.to_property_key(k)?;
            agent.create_data_property_or_throw(obj, key, v)
        })?;
    }
    Ok(Value::Object(obj))
}

/// GroupBy (7.3.35): the groups in the order their keys were first met. `map`: keys by
/// SameValueZero (Map.groupBy), else property keys (Object.groupBy).
fn group_by(agent: &mut Agent, args: &[Value], map: bool) -> JsResult<Vec<(Value, Vec<Value>)>> {
    let (items, f) = (arg(args, 0), arg(args, 1));
    if items.is_nullish() {
        return Err(agent.type_error("groupBy requires an iterable"));
    }
    if !agent.is_callable(f) {
        return Err(agent.type_error("groupBy: the callback is not a function"));
    }
    let mut groups: Vec<(Value, Vec<Value>)> = Vec::new();
    let mut by_prop: HashMap<PropertyKey, usize> = HashMap::new();
    let mut by_zero: HashMap<super::collections::MapKey, usize> = HashMap::new();
    let r = agent.get_iterator(items)?;
    let mut k = 0.0;
    loop {
        if k >= 9007199254740991.0 {
            let e = agent.type_error("groupBy: too many items");
            agent.iterator_close(r, false)?;
            return Err(e);
        }
        let Some(v) = agent.iterator_step_value(r)? else { return Ok(groups) };
        agent.native_step()?;
        let key = or_close(agent, r, |agent| agent.call(f, Value::Undefined, &[v, Value::Number(k)]))?;
        let at = if map {
            let (mk, key) = super::collections::key_of(agent, key)?;
            *by_zero.entry(mk).or_insert_with(|| {
                groups.push((key, Vec::new()));
                groups.len() - 1
            })
        } else {
            let pk = or_close(agent, r, |agent| agent.to_property_key(key))?;
            let kv = agent.heap.key_to_value(pk);
            *by_prop.entry(pk).or_insert_with(|| {
                groups.push((kv, Vec::new()));
                groups.len() - 1
            })
        };
        groups[at].1.push(v);
        k += 1.0;
    }
}

fn object_group_by(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let groups = group_by(agent, args, false)?;
    let obj = agent.new_object(None);
    for (k, items) in groups {
        let a = agent.create_array_from_list(&items);
        let key = agent.to_property_key(k)?;
        agent.create_data_property_or_throw(obj, key, Value::Object(a))?;
    }
    Ok(Value::Object(obj))
}

fn map_group_by(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let groups = group_by(agent, args, true)?;
    let mut entries = Vec::new();
    for (k, items) in groups {
        let a = agent.create_array_from_list(&items);
        let (mk, key) = super::collections::key_of(agent, k)?;
        entries.push((mk, key, Value::Object(a)));
    }
    Ok(Value::Object(super::collections::new_map_from(agent, entries)))
}

// ---------------------------------------------------------------------------- Annex B

/// get Object.prototype.__proto__ (B.2.2.1.1).
fn proto_get(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = agent.to_object(this)?;
    Ok(agent.get_prototype_of(o)?.map_or(Value::Null, Value::Object))
}

/// set Object.prototype.__proto__ (B.2.2.1.2).
fn proto_set(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if this.is_nullish() {
        return Err(agent.type_error("Object.prototype.__proto__ called on null or undefined"));
    }
    let proto = match arg(args, 0) {
        Value::Object(p) => Some(p),
        Value::Null => None,
        _ => return Ok(Value::Undefined),
    };
    let Value::Object(o) = this else { return Ok(Value::Undefined) };
    if !agent.set_prototype_of(o, proto)? {
        return Err(agent.type_error("Object.prototype.__proto__: cannot set the prototype"));
    }
    Ok(Value::Undefined)
}

/// __defineGetter__ / __defineSetter__ (B.2.2.2-3).
fn define_accessor(agent: &mut Agent, this: Value, args: &[Value], setter: bool) -> JsResult<Value> {
    let o = agent.to_object(this)?;
    let f = arg(args, 1);
    if !agent.is_callable(f) {
        return Err(agent.type_error("Object.prototype.__defineGetter__: the accessor is not a function"));
    }
    let mut d = PropertyDescriptor { enumerable: Some(true), configurable: Some(true), ..Default::default() };
    if setter {
        d.set = Some(f);
    } else {
        d.get = Some(f);
    }
    let k = agent.to_property_key(arg(args, 0))?;
    agent.define_property_or_throw(o, k, d)?;
    Ok(Value::Undefined)
}

fn define_getter(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    define_accessor(agent, this, args, false)
}
fn define_setter(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    define_accessor(agent, this, args, true)
}

/// __lookupGetter__ / __lookupSetter__ (B.2.2.4-5).
fn lookup_accessor(agent: &mut Agent, this: Value, args: &[Value], setter: bool) -> JsResult<Value> {
    let mut o = agent.to_object(this)?;
    let k = agent.to_property_key(arg(args, 0))?;
    loop {
        agent.native_step()?;
        if let Some(d) = agent.get_own_property(o, k)? {
            if d.is_accessor() {
                return Ok((if setter { d.set } else { d.get }).unwrap_or(Value::Undefined));
            }
            return Ok(Value::Undefined);
        }
        match agent.get_prototype_of(o)? {
            Some(p) => o = p,
            None => return Ok(Value::Undefined),
        }
    }
}

fn lookup_getter(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    lookup_accessor(agent, this, args, false)
}
fn lookup_setter(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    lookup_accessor(agent, this, args, true)
}

// ---------------------------------------------------------------------------- Error, Symbol

/// Error.isError (20.5.2.1): whether it has [[ErrorData]].
fn error_is_error(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(matches!(arg(args, 0), Value::Object(o) if matches!(agent.heap.obj(o).kind, ObjectKind::Error))))
}

/// Symbol.for (20.4.2.2).
fn symbol_for(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = agent.to_string(arg(args, 0))?;
    let s = agent.heap.intern(s);
    if let Some(&sym) = agent.symbol_registry.get(&s) {
        return Ok(Value::Symbol(sym));
    }
    let sym = agent.heap.alloc_symbol(Some(s));
    agent.symbol_registry.insert(s, sym);
    agent.symbol_keys.insert(sym, s);
    Ok(Value::Symbol(sym))
}

/// Symbol.keyFor (20.4.2.6).
fn symbol_key_for(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Symbol(sym) = arg(args, 0) else {
        return Err(agent.type_error("Symbol.keyFor: not a symbol"));
    };
    Ok(agent.symbol_keys.get(&sym).map_or(Value::Undefined, |s| Value::String(*s)))
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let wc = Attrs::data(true, false, true);
    let ko = agent.heap.key("Object");
    let Some((_, PropValue::Data(Value::Object(object)))) = agent.heap.own_raw(g, ko) else { unreachable!("Object is installed first") };
    for (name, f, len) in [
        ("assign", object_assign as NativeFn, 2),
        ("entries", object_entries, 1),
        ("fromEntries", object_from_entries, 1),
        ("getOwnPropertyDescriptors", object_get_own_property_descriptors, 1),
        ("groupBy", object_group_by, 2),
        ("hasOwn", object_has_own, 2),
        ("values", object_values, 1),
    ] {
        agent.define_builtin(object, name, f, len);
    }
    let op = agent.intrinsics.object_prototype;
    for (name, f, len) in [
        ("__defineGetter__", define_getter as NativeFn, 2),
        ("__defineSetter__", define_setter, 2),
        ("__lookupGetter__", lookup_getter, 1),
        ("__lookupSetter__", lookup_setter, 1),
    ] {
        agent.define_builtin(op, name, f, len);
    }
    let get = agent.new_native_function(proto_get, "get __proto__", 0, false);
    let set = agent.new_native_function(proto_set, "set __proto__", 1, false);
    let kp = agent.heap.key("__proto__");
    agent.heap.own_put(op, kp, Attrs::accessor(false, true), PropValue::Accessor { get: Some(get), set: Some(set) });
    let ke = agent.heap.key("Error");
    if let Some((_, PropValue::Data(Value::Object(error)))) = agent.heap.own_raw(g, ke) {
        agent.define_builtin(error, "isError", error_is_error, 1);
    }
    let km = agent.heap.key("Map");
    if let Some((_, PropValue::Data(Value::Object(map)))) = agent.heap.own_raw(g, km) {
        agent.define_builtin(map, "groupBy", map_group_by, 2);
    }
    let ks = agent.heap.key("Symbol");
    if let Some((_, PropValue::Data(Value::Object(symbol)))) = agent.heap.own_raw(g, ks) {
        agent.define_builtin(symbol, "for", symbol_for, 1);
        agent.define_builtin(symbol, "keyFor", symbol_key_for, 1);
        let fixed = Attrs::data(false, false, false);
        for (name, sym) in [("asyncDispose", agent.symbols.async_dispose), ("dispose", agent.symbols.dispose)] {
            agent.define_value(symbol, name, Value::Symbol(sym), fixed);
        }
    }
    let _ = wc;
}
