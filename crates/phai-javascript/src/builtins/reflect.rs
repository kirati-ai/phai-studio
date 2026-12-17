//! The Reflect object (28.1): the object internal methods as functions.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use super::list_from_array_like;
use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

fn target(agent: &mut Agent, args: &[Value], what: &str) -> JsResult<ObjRef> {
    match arg(args, 0) {
        Value::Object(o) => Ok(o),
        _ => Err(agent.type_error(&format!("Reflect.{what} called on non-object"))),
    }
}

fn args_list(agent: &mut Agent, v: Value) -> JsResult<Vec<Value>> {
    if !matches!(v, Value::Object(_)) {
        return Err(agent.type_error("CreateListFromArrayLike called on non-object"));
    }
    list_from_array_like(agent, v)
}

fn reflect_apply(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let f = arg(args, 0);
    if !agent.is_callable(f) {
        return Err(agent.type_error("Reflect.apply target is not callable"));
    }
    let list = args_list(agent, arg(args, 2))?;
    agent.call(f, arg(args, 1), &list)
}

fn reflect_construct(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let f = arg(args, 0);
    if !agent.is_constructor(f) {
        return Err(agent.type_error("Reflect.construct target is not a constructor"));
    }
    let nt = if args.len() > 2 { arg(args, 2) } else { f };
    let Value::Object(nto) = nt else { return Err(agent.type_error("Reflect.construct newTarget is not a constructor")) };
    if !agent.is_constructor(nt) {
        return Err(agent.type_error("Reflect.construct newTarget is not a constructor"));
    }
    let list = args_list(agent, arg(args, 1))?;
    agent.construct(f, &list, Some(nto))
}

fn reflect_define_property(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "defineProperty")?;
    let k = agent.to_property_key(arg(args, 1))?;
    let d = agent.to_property_descriptor(arg(args, 2))?;
    Ok(Value::Bool(agent.define_own_property(o, k, d)?))
}

fn reflect_delete_property(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "deleteProperty")?;
    let k = agent.to_property_key(arg(args, 1))?;
    Ok(Value::Bool(agent.delete(o, k)?))
}

fn reflect_get(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "get")?;
    let k = agent.to_property_key(arg(args, 1))?;
    let receiver = if args.len() > 2 { arg(args, 2) } else { Value::Object(o) };
    agent.get(o, k, receiver)
}

fn reflect_get_own_property_descriptor(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "getOwnPropertyDescriptor")?;
    let k = agent.to_property_key(arg(args, 1))?;
    let d = agent.get_own_property(o, k)?;
    Ok(agent.from_property_descriptor(d))
}

fn reflect_get_prototype_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "getPrototypeOf")?;
    Ok(agent.get_prototype_of(o)?.map_or(Value::Null, Value::Object))
}

fn reflect_has(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "has")?;
    let k = agent.to_property_key(arg(args, 1))?;
    Ok(Value::Bool(agent.has_property(o, k)?))
}

fn reflect_is_extensible(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "isExtensible")?;
    Ok(Value::Bool(agent.is_extensible(o)?))
}

fn reflect_own_keys(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "ownKeys")?;
    let keys = agent.own_property_keys(o)?;
    let list: Vec<Value> = keys.into_iter().map(|k| agent.heap.key_to_value(k)).collect();
    Ok(Value::Object(agent.create_array_from_list(&list)))
}

fn reflect_prevent_extensions(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "preventExtensions")?;
    Ok(Value::Bool(agent.prevent_extensions(o)?))
}

fn reflect_set(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "set")?;
    let k = agent.to_property_key(arg(args, 1))?;
    let receiver = if args.len() > 3 { arg(args, 3) } else { Value::Object(o) };
    Ok(Value::Bool(agent.set(o, k, arg(args, 2), receiver)?))
}

fn reflect_set_prototype_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = target(agent, args, "setPrototypeOf")?;
    let proto = match arg(args, 1) {
        Value::Object(p) => Some(p),
        Value::Null => None,
        _ => return Err(agent.type_error("Object prototype may only be an Object or null")),
    };
    Ok(Value::Bool(agent.set_prototype_of(o, proto)?))
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let op = agent.intrinsics.object_prototype;
    let r = agent.new_object_of(Some(op), ObjectKind::Ordinary);
    let fns: [(&str, NativeFn, u32); 13] = [
        ("apply", reflect_apply, 3),
        ("construct", reflect_construct, 2),
        ("defineProperty", reflect_define_property, 3),
        ("deleteProperty", reflect_delete_property, 2),
        ("get", reflect_get, 2),
        ("getOwnPropertyDescriptor", reflect_get_own_property_descriptor, 2),
        ("getPrototypeOf", reflect_get_prototype_of, 1),
        ("has", reflect_has, 2),
        ("isExtensible", reflect_is_extensible, 1),
        ("ownKeys", reflect_own_keys, 1),
        ("preventExtensions", reflect_prevent_extensions, 1),
        ("set", reflect_set, 3),
        ("setPrototypeOf", reflect_set_prototype_of, 2),
    ];
    for (name, f, len) in fns {
        agent.define_builtin(r, name, f, len);
    }
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let s = agent.string("Reflect");
    agent.heap.own_put(r, tag, Attrs::data(false, false, true), PropValue::Data(s));
    agent.define_value(g, "Reflect", Value::Object(r), Attrs::data(true, false, true));
}
