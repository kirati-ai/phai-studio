//! The BigInt constructor and BigInt.prototype (21.2).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use crate::bigint::BigInt;
use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::convert::Hint;
use crate::runtime::gc::ObjRef;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

fn big(agent: &mut Agent, b: BigInt) -> Value {
    Value::BigInt(agent.heap.alloc_bigint(b))
}

/// ToIndex (7.1.22).
pub(crate) fn to_index(agent: &mut Agent, v: Value) -> JsResult<f64> {
    let i = agent.to_integer_or_infinity(v)?;
    if !(0.0..=9007199254740991.0).contains(&i) {
        return Err(agent.range_error("Invalid index"));
    }
    Ok(i)
}

/// BigInt (21.2.1.1).
fn bigint_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    if nt.is_some() {
        return Err(agent.type_error("BigInt is not a constructor"));
    }
    let prim = agent.to_primitive(arg(args, 0), Hint::Number)?;
    if let Value::Number(n) = prim {
        // NumberToBigInt (21.2.1.1.1).
        return match BigInt::from_f64(n) {
            Some(b) if n.fract() == 0.0 => Ok(big(agent, b)),
            _ => Err(agent.range_error("The number cannot be converted to a BigInt because it is not an integer")),
        };
    }
    let b = agent.to_bigint(prim)?;
    Ok(big(agent, b))
}

fn as_n(agent: &mut Agent, args: &[Value], signed: bool) -> JsResult<Value> {
    let bits = to_index(agent, arg(args, 0))? as u64;
    let b = agent.to_bigint(arg(args, 1))?;
    let r = if signed { b.as_int_n(bits) } else { b.as_uint_n(bits) };
    match r {
        Ok(r) => Ok(big(agent, r)),
        Err(_) => Err(agent.range_error("Maximum BigInt size exceeded")),
    }
}

fn as_int_n(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    as_n(agent, args, true)
}
fn as_uint_n(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    as_n(agent, args, false)
}

/// thisBigIntValue (21.2.3.4.1).
fn this_bigint(agent: &mut Agent, this: Value) -> JsResult<Value> {
    match this {
        Value::BigInt(_) => Ok(this),
        Value::Object(o) => match agent.heap.obj(o).kind {
            ObjectKind::Primitive(v @ Value::BigInt(_)) => Ok(v),
            _ => Err(agent.type_error("BigInt.prototype method called on a non-BigInt")),
        },
        _ => Err(agent.type_error("BigInt.prototype method called on a non-BigInt")),
    }
}

fn to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::BigInt(b) = this_bigint(agent, this)? else { unreachable!() };
    let radix = match arg(args, 0) {
        Value::Undefined => 10.0,
        v => agent.to_integer_or_infinity(v)?,
    };
    if !(2.0..=36.0).contains(&radix) {
        return Err(agent.range_error("toString() radix must be between 2 and 36"));
    }
    let s = agent.heap.bigint(b).to_string_radix(radix as u32);
    Ok(agent.string(&s))
}

/// BigInt.prototype.toLocaleString (ECMA-402 20.3.1).
fn to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let x = this_bigint(agent, this)?;
    let l = args.first().copied().unwrap_or(Value::Undefined);
    let o = args.get(1).copied().unwrap_or(Value::Undefined);
    crate::builtins::intl::number::to_locale_string(agent, x, l, o)
}

fn value_of(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_bigint(agent, this)
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let c = agent.new_native_function(bigint_ctor, "BigInt", 1, true);
    let bp = agent.intrinsics.bigint_prototype;
    agent.link_constructor(c, bp);
    agent.define_builtin(c, "asIntN", as_int_n as NativeFn, 2);
    agent.define_builtin(c, "asUintN", as_uint_n, 2);
    for (name, f, len) in [("toLocaleString", to_locale_string as NativeFn, 0), ("toString", to_string, 0), ("valueOf", value_of, 0)] {
        agent.define_builtin(bp, name, f, len);
    }
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let t = agent.string("BigInt");
    agent.heap.own_put(bp, tag, Attrs::data(false, false, true), PropValue::Data(t));
    agent.define_value(g, "BigInt", Value::Object(c), Attrs::data(true, false, true));
}
