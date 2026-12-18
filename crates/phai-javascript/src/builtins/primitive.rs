//! Number (21.1), Boolean (20.3), the wrapper side of String (22.1.1, 22.1.3.29/36) and the
//! global functions on numbers (19.2.2-19.2.5): isFinite, isNaN, parseFloat, parseInt.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::convert::Numeric;
use crate::runtime::gc::ObjRef;
use crate::runtime::number;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::Value;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// GetPrototypeFromConstructor (10.1.14) for a built-in constructor called with `new`.
fn proto_from(agent: &mut Agent, nt: ObjRef, default: ObjRef) -> JsResult<ObjRef> {
    super::array::proto_from_ctor(agent, Some(nt), default)
}

/// The primitive inside `this`: itself, or a wrapper's (thisNumberValue and the others).
fn this_primitive(agent: &Agent, this: Value) -> Value {
    match this {
        Value::Object(o) => match agent.heap.obj(o).kind {
            ObjectKind::Primitive(v) => v,
            _ => Value::Undefined,
        },
        v => v,
    }
}

// ---------------------------------------------------------------------------------- Number

fn number_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let n = if args.is_empty() {
        0.0
    } else {
        match agent.to_numeric(args[0])? {
            Numeric::Number(n) => n,
            Numeric::BigInt(b) => b.to_f64(),
        }
    };
    match nt {
        None => Ok(Value::Number(n)),
        Some(nt) => {
            let np = agent.intrinsics.number_prototype;
            let p = proto_from(agent, nt, np)?;
            Ok(Value::Object(agent.wrap_primitive(Value::Number(n), Some(p))))
        }
    }
}

fn this_number(agent: &mut Agent, this: Value) -> JsResult<f64> {
    match this_primitive(agent, this) {
        Value::Number(n) => Ok(n),
        _ => Err(agent.type_error("Number.prototype method called on a non-number")),
    }
}

fn number_proto_value_of(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Number(this_number(agent, this)?))
}

/// Number.prototype.toString (21.1.3.6) and toLocaleString.
/// Number.prototype.toLocaleString (ECMA-402 20.1.1).
fn number_proto_to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let x = this_number(agent, this)?;
    crate::builtins::intl::number::to_locale_string(agent, Value::Number(x), arg(args, 0), arg(args, 1))
}

fn number_proto_to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let x = this_number(agent, this)?;
    let radix = match arg(args, 0) {
        Value::Undefined => 10.0,
        r => agent.to_integer_or_infinity(r)?,
    };
    if !(2.0..=36.0).contains(&radix) {
        return Err(agent.range_error("toString() radix must be between 2 and 36"));
    }
    let s = if radix == 10.0 { number::to_string(x) } else { to_radix_string(x, radix as u32) };
    Ok(agent.string(&s))
}

/// A Number in another radix (21.1.3.6 step 6, implementation-approximated): the integer
/// part exactly by digits of the f64, then up to 52 fraction digits, trailing zeros dropped.
fn to_radix_string(x: f64, radix: u32) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x == 0.0 {
        return "0".into();
    }
    let neg = x < 0.0;
    let x = x.abs();
    let digit = |d: u32| std::char::from_digit(d, radix).unwrap();
    let mut int = x.trunc();
    let mut frac = x - int;
    let mut ip = Vec::new();
    let r = radix as f64;
    if int == 0.0 {
        ip.push('0');
    }
    while int > 0.0 {
        let d = (int % r) as u32;
        ip.push(digit(d));
        int = ((int - d as f64) / r).trunc();
    }
    ip.reverse();
    let mut s: String = ip.into_iter().collect();
    if frac > 0.0 {
        s.push('.');
        let mut n = 0;
        while frac > 0.0 && n < 52 {
            frac *= r;
            let d = frac.trunc() as u32;
            s.push(digit(d));
            frac -= d as f64;
            n += 1;
        }
        while s.ends_with('0') {
            s.pop();
        }
    }
    if neg {
        s.insert(0, '-');
    }
    s
}

fn number_is_finite(_: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(matches!(arg(args, 0), Value::Number(n) if n.is_finite())))
}

fn number_is_nan(_: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(matches!(arg(args, 0), Value::Number(n) if n.is_nan())))
}

fn number_is_integer(_: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(matches!(arg(args, 0), Value::Number(n) if n.is_finite() && n.trunc() == n)))
}

fn number_is_safe_integer(_: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(matches!(arg(args, 0), Value::Number(n) if n.is_finite() && n.trunc() == n && n.abs() <= 9007199254740991.0)))
}

// ---------------------------------------------------------------------------------- Boolean

fn boolean_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let b = agent.to_boolean(arg(args, 0));
    match nt {
        None => Ok(Value::Bool(b)),
        Some(nt) => {
            let bp = agent.intrinsics.boolean_prototype;
            let p = proto_from(agent, nt, bp)?;
            Ok(Value::Object(agent.wrap_primitive(Value::Bool(b), Some(p))))
        }
    }
}

fn this_boolean(agent: &mut Agent, this: Value) -> JsResult<bool> {
    match this_primitive(agent, this) {
        Value::Bool(b) => Ok(b),
        _ => Err(agent.type_error("Boolean.prototype method called on a non-boolean")),
    }
}

fn boolean_proto_value_of(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(this_boolean(agent, this)?))
}

fn boolean_proto_to_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let b = this_boolean(agent, this)?;
    Ok(agent.string(if b { "true" } else { "false" }))
}

// ---------------------------------------------------------------------------------- String

/// String.prototype.toString / valueOf (22.1.3.29, 22.1.3.36): thisStringValue.
fn string_proto_value_of(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    match this_primitive(agent, this) {
        Value::String(s) => Ok(Value::String(s)),
        _ => Err(agent.type_error("String.prototype.valueOf called on a non-string")),
    }
}

// ---------------------------------------------------------------------------------- globals

fn global_is_finite(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let n = agent.to_number(arg(args, 0))?;
    Ok(Value::Bool(n.is_finite()))
}

fn global_is_nan(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let n = agent.to_number(arg(args, 0))?;
    Ok(Value::Bool(n.is_nan()))
}

fn input_text(agent: &mut Agent, v: Value) -> JsResult<String> {
    let s = agent.to_string(v)?;
    let units: Vec<u16> = agent.heap.units_of(s).to_vec();
    // A lone surrogate is neither white space nor a digit.
    let t: String = char::decode_utf16(units).map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER)).collect();
    Ok(t.trim_start_matches(number::is_str_whitespace).to_string())
}

/// parseFloat (19.2.4): the longest prefix that is a StrDecimalLiteral.
fn global_parse_float(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = input_text(agent, arg(args, 0))?;
    Ok(Value::Number(parse_float_prefix(&t)))
}

pub(crate) fn parse_float_prefix(t: &str) -> f64 {
    let b = t.as_bytes();
    let mut i = 0;
    let neg = matches!(b.first(), Some(b'-'));
    if matches!(b.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    if t[i..].starts_with("Infinity") {
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let start_digits = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - start_digits;
    if i < b.len() && b[i] == b'.' {
        let dot = i;
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - dot - 1;
        if digits == 0 {
            return f64::NAN;
        }
    }
    if digits == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let ds = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > ds {
            i = j;
        }
    }
    t[..i].parse::<f64>().unwrap_or(f64::NAN)
}

/// parseInt (19.2.5).
fn global_parse_int(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = input_text(agent, arg(args, 0))?;
    let mut r = agent.to_int32(arg(args, 1))?;
    let mut s = t.as_str();
    let neg = s.starts_with('-');
    if s.starts_with('-') || s.starts_with('+') {
        s = &s[1..];
    }
    let mut strip_prefix = true;
    if r != 0 {
        if !(2..=36).contains(&r) {
            return Ok(Value::Number(f64::NAN));
        }
        if r != 16 {
            strip_prefix = false;
        }
    } else {
        r = 10;
    }
    if strip_prefix && (s.starts_with("0x") || s.starts_with("0X")) {
        s = &s[2..];
        r = 16;
    }
    let end = s.find(|c: char| !c.is_digit(r as u32)).unwrap_or(s.len());
    let z = &s[..end];
    if z.is_empty() {
        return Ok(Value::Number(f64::NAN));
    }
    let n = if r == 10 {
        // Correctly rounded, as the decimal digits are a decimal literal.
        z.parse::<f64>().unwrap_or(f64::NAN)
    } else {
        crate::lexer::radix_to_f64(z, r as u32)
    };
    Ok(Value::Number(if neg { -n } else { n }))
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let wc = Attrs::data(true, false, true);
    let frozen = Attrs::data(false, false, false);
    let i_np = agent.intrinsics.number_prototype;
    let i_bp = agent.intrinsics.boolean_prototype;
    let i_sp = agent.intrinsics.string_prototype;
    // The prototypes are wrappers themselves (21.1.3, 20.3.3, 22.1.3).
    agent.heap.obj_mut(i_np).kind = ObjectKind::Primitive(Value::Number(0.0));
    agent.heap.obj_mut(i_bp).kind = ObjectKind::Primitive(Value::Bool(false));
    let empty = agent.names.empty;
    agent.heap.obj_mut(i_sp).kind = ObjectKind::Primitive(Value::String(empty));
    let kl = agent.names.length;
    agent.heap.own_put(i_sp, kl, frozen, PropValue::Data(Value::Number(0.0)));
    agent.define_builtin(i_sp, "toString", string_proto_value_of, 0);
    agent.define_builtin(i_sp, "valueOf", string_proto_value_of, 0);

    let global_fns: Vec<(&str, NativeFn, u32)> = vec![
        ("isFinite", global_is_finite, 1),
        ("isNaN", global_is_nan, 1),
        ("parseFloat", global_parse_float, 1),
        ("parseInt", global_parse_int, 2),
    ];
    let mut made = Vec::new();
    for (name, f, len) in global_fns {
        made.push(agent.define_builtin(g, name, f, len));
    }

    let number = agent.new_native_function(number_ctor, "Number", 1, true);
    agent.link_constructor(number, i_np);
    agent.define_value(g, "Number", Value::Object(number), wc);
    for (name, v) in [
        ("EPSILON", f64::EPSILON),
        ("MAX_SAFE_INTEGER", 9007199254740991.0),
        ("MAX_VALUE", f64::MAX),
        ("MIN_SAFE_INTEGER", -9007199254740991.0),
        ("MIN_VALUE", 5e-324),
        ("NaN", f64::NAN),
        ("NEGATIVE_INFINITY", f64::NEG_INFINITY),
        ("POSITIVE_INFINITY", f64::INFINITY),
    ] {
        agent.define_value(number, name, Value::Number(v), frozen);
    }
    for (name, f, len) in [
        ("isFinite", number_is_finite as NativeFn, 1),
        ("isInteger", number_is_integer, 1),
        ("isNaN", number_is_nan, 1),
        ("isSafeInteger", number_is_safe_integer, 1),
    ] {
        agent.define_builtin(number, name, f, len);
    }
    // Number.parseFloat and Number.parseInt are the global functions themselves (21.1.2.12-13).
    agent.define_value(number, "parseFloat", Value::Object(made[2]), wc);
    agent.define_value(number, "parseInt", Value::Object(made[3]), wc);
    for (name, f, len) in [
        ("toString", number_proto_to_string as NativeFn, 1),
        ("toLocaleString", number_proto_to_locale_string, 0),
        ("valueOf", number_proto_value_of, 0),
        ("toFixed", super::number_format::to_fixed, 1),
        ("toExponential", super::number_format::to_exponential, 1),
        ("toPrecision", super::number_format::to_precision, 1),
    ] {
        agent.define_builtin(i_np, name, f, len);
    }

    let boolean = agent.new_native_function(boolean_ctor, "Boolean", 1, true);
    agent.link_constructor(boolean, i_bp);
    agent.define_value(g, "Boolean", Value::Object(boolean), wc);
    agent.define_builtin(i_bp, "toString", boolean_proto_to_string, 0);
    agent.define_builtin(i_bp, "valueOf", boolean_proto_value_of, 0);
}
