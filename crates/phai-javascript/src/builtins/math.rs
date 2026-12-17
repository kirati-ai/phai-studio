//! The Math object (21.3): its values and functions, each from its section of ECMA-262.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::cell::Cell;

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::number;
use crate::runtime::object::PropValue;
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

fn num(agent: &mut Agent, args: &[Value], i: usize) -> JsResult<f64> {
    agent.to_number(args.get(i).copied().unwrap_or(Value::Undefined))
}

/// The functions of one Number argument, as Rust's f64 gives them (IEEE 754, which the
/// sections' special cases match).
macro_rules! unary {
    ($($name:ident => $f:expr;)*) => {
        $(
            fn $name(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
                let x = num(agent, args, 0)?;
                let f: fn(f64) -> f64 = $f;
                Ok(Value::Number(f(x)))
            }
        )*
    };
}

unary! {
    abs => f64::abs;
    acos => f64::acos;
    acosh => f64::acosh;
    asin => f64::asin;
    asinh => |x| if x == 0.0 { x } else { x.asinh() };
    atan => f64::atan;
    atanh => |x| if x == 0.0 { x } else { x.atanh() };
    cbrt => f64::cbrt;
    ceil => f64::ceil;
    cos => f64::cos;
    cosh => f64::cosh;
    exp => f64::exp;
    expm1 => |x| if x == 0.0 { x } else { x.exp_m1() };
    floor => f64::floor;
    fround => |x| x as f32 as f64;
    log => f64::ln;
    log1p => |x| if x == 0.0 { x } else { x.ln_1p() };
    log10 => f64::log10;
    log2 => f64::log2;
    round => round_half_up;
    sign => |x| if x.is_nan() || x == 0.0 { x } else { x.signum() };
    sin => f64::sin;
    sinh => |x| if x == 0.0 { x } else { x.sinh() };
    sqrt => f64::sqrt;
    tan => f64::tan;
    tanh => |x| if x == 0.0 { x } else { x.tanh() };
    trunc => f64::trunc;
}

/// Math.round (21.3.2.28): the integer closest, ties toward +∞; -0 for -0.5 <= x < 0.
fn round_half_up(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 || x.fract() == 0.0 {
        return x;
    }
    if x < 0.0 && x >= -0.5 {
        return -0.0;
    }
    let r = x.floor();
    if x - r >= 0.5 {
        r + 1.0
    } else {
        r
    }
}

fn atan2(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let y = num(agent, args, 0)?;
    let x = num(agent, args, 1)?;
    Ok(Value::Number(y.atan2(x)))
}

fn pow(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let b = num(agent, args, 0)?;
    let e = num(agent, args, 1)?;
    Ok(Value::Number(number::exponentiate(b, e)))
}

fn clz32(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let n = agent.to_uint32(args.first().copied().unwrap_or(Value::Undefined))?;
    Ok(Value::Number(n.leading_zeros() as f64))
}

fn imul(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let a = agent.to_uint32(args.first().copied().unwrap_or(Value::Undefined))?;
    let b = agent.to_uint32(args.get(1).copied().unwrap_or(Value::Undefined))?;
    Ok(Value::Number(a.wrapping_mul(b) as i32 as f64))
}

/// All arguments to numbers first, in order (21.3.2.24-25 step 1), then the result.
fn all_numbers(agent: &mut Agent, args: &[Value]) -> JsResult<Vec<f64>> {
    let mut out = Vec::with_capacity(args.len());
    for &a in args {
        out.push(agent.to_number(a)?);
    }
    Ok(out)
}

fn max(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let mut r = f64::NEG_INFINITY;
    for x in all_numbers(agent, args)? {
        if x.is_nan() {
            r = f64::NAN;
        } else if !r.is_nan() && (x > r || (x == 0.0 && r == 0.0 && r.is_sign_negative())) {
            r = x;
        }
    }
    Ok(Value::Number(r))
}

fn min(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let mut r = f64::INFINITY;
    for x in all_numbers(agent, args)? {
        if x.is_nan() {
            r = f64::NAN;
        } else if !r.is_nan() && (x < r || (x == 0.0 && r == 0.0 && x.is_sign_negative())) {
            r = x;
        }
    }
    Ok(Value::Number(r))
}

/// Math.hypot (21.3.2.18): +∞ if any is infinite (before NaN), NaN if any is NaN; scaled by
/// the largest so the squares neither overflow nor underflow.
fn hypot(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let xs = all_numbers(agent, args)?;
    if xs.iter().any(|x| x.is_infinite()) {
        return Ok(Value::Number(f64::INFINITY));
    }
    if xs.iter().any(|x| x.is_nan()) {
        return Ok(Value::Number(f64::NAN));
    }
    let big = xs.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    if big == 0.0 {
        return Ok(Value::Number(0.0));
    }
    let sum: f64 = xs.iter().map(|x| (x / big) * (x / big)).sum();
    Ok(Value::Number(big * sum.sqrt()))
}

thread_local! {
    static SEED: Cell<u64> = const { Cell::new(0) };
}

/// Math.random (21.3.2.27): xorshift64*, seeded once per thread from the hasher keys the
/// standard library takes from the system. Not for secrets (crypto.getRandomValues is).
fn random(_: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = SEED.with(|s| {
        let mut x = s.get();
        if x == 0 {
            use std::hash::{BuildHasher, Hasher};
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(0x9e37_79b9_7f4a_7c15);
            x = h.finish() | 1;
        }
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        s.set(x);
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    });
    Ok(Value::Number((r >> 11) as f64 / (1u64 << 53) as f64))
}

pub(crate) fn install(agent: &mut Agent, global: ObjRef) {
    let math = agent.new_plain_object();
    agent.define_value(global, "Math", Value::Object(math), Attrs::data(true, false, true));
    for (name, v) in [
        ("E", std::f64::consts::E),
        ("LN10", std::f64::consts::LN_10),
        ("LN2", std::f64::consts::LN_2),
        ("LOG10E", std::f64::consts::LOG10_E),
        ("LOG2E", std::f64::consts::LOG2_E),
        ("PI", std::f64::consts::PI),
        ("SQRT1_2", std::f64::consts::FRAC_1_SQRT_2),
        ("SQRT2", std::f64::consts::SQRT_2),
    ] {
        agent.define_value(math, name, Value::Number(v), Attrs::data(false, false, false));
    }
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let s = agent.string("Math");
    agent.heap.own_put(math, tag, Attrs::data(false, false, true), PropValue::Data(s));
    for (name, f, len) in [
        ("abs", abs as NativeFn, 1),
        ("acos", acos, 1),
        ("acosh", acosh, 1),
        ("asin", asin, 1),
        ("asinh", asinh, 1),
        ("atan", atan, 1),
        ("atanh", atanh, 1),
        ("atan2", atan2, 2),
        ("cbrt", cbrt, 1),
        ("ceil", ceil, 1),
        ("clz32", clz32, 1),
        ("cos", cos, 1),
        ("cosh", cosh, 1),
        ("exp", exp, 1),
        ("expm1", expm1, 1),
        ("floor", floor, 1),
        ("fround", fround, 1),
        ("hypot", hypot, 2),
        ("imul", imul, 2),
        ("log", log, 1),
        ("log1p", log1p, 1),
        ("log10", log10, 1),
        ("log2", log2, 1),
        ("max", max, 2),
        ("min", min, 2),
        ("pow", pow, 2),
        ("random", random, 0),
        ("round", round, 1),
        ("sign", sign, 1),
        ("sin", sin, 1),
        ("sinh", sinh, 1),
        ("sqrt", sqrt, 1),
        ("tan", tan, 1),
        ("tanh", tanh, 1),
        ("trunc", trunc, 1),
    ] {
        agent.define_builtin(math, name, f, len);
    }
}
