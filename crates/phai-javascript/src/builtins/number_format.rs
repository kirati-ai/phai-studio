//! Number.prototype.toFixed, toExponential and toPrecision (21.1.3.2, 21.1.3.3, 21.1.3.5).
//!
//! Each picks "the n for which n × 10^k − x is closest to zero, the larger n if there are two":
//! rounding half up on the exact value of the double. A double is m × 2^e, a finite decimal
//! fraction of at most 767 significant digits, so it is expanded exactly (a small big-integer
//! in base 10^9) and rounded on its digits; no floating-point formatting decides a digit.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use crate::runtime::agent::{Agent, JsResult};
use crate::runtime::gc::ObjRef;
use crate::runtime::value::Value;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// The exact decimal digits of a finite x > 0: (digits, exp) with x = digits × 10^exp, the
/// digits without leading or trailing zeros.
pub(crate) fn exact_digits(x: f64) -> (Vec<u8>, i32) {
    debug_assert!(x.is_finite() && x > 0.0);
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let (m, e) = if raw_exp == 0 { (frac, -1074) } else { (frac | (1u64 << 52), raw_exp - 1075) };
    // Little-endian limbs of base 10^9.
    const BASE: u64 = 1_000_000_000;
    let mut limbs: Vec<u64> = vec![m % BASE, (m / BASE) % BASE, m / BASE / BASE];
    let mul = |limbs: &mut Vec<u64>, k: u64| {
        let mut carry = 0u64;
        for l in limbs.iter_mut() {
            let v = *l * k + carry;
            *l = v % BASE;
            carry = v / BASE;
        }
        while carry > 0 {
            limbs.push(carry % BASE);
            carry /= BASE;
        }
    };
    // x = m × 2^e: for e < 0, m × 5^-e × 10^e.
    let (mut times, factor, exp10) = if e >= 0 { (e, 2u64, 0) } else { (-e, 5u64, e) };
    while times > 0 {
        let step = times.min(12); // 5^12 × (10^9) fits in u64
        mul(&mut limbs, factor.pow(step as u32));
        times -= step;
    }
    let mut digits = Vec::with_capacity(limbs.len() * 9);
    for (i, l) in limbs.iter().rev().enumerate() {
        let s = if i == 0 { l.to_string() } else { format!("{l:09}") };
        digits.extend(s.bytes().map(|b| b - b'0'));
    }
    let first = digits.iter().position(|&d| d != 0).unwrap_or(digits.len());
    digits.drain(..first);
    let mut exp = exp10;
    while digits.last() == Some(&0) {
        digits.pop();
        exp += 1;
    }
    (digits, exp)
}

/// Adds one to a decimal digit string; true if it grew a digit (999 → 1000).
fn increment(d: &mut Vec<u8>) -> bool {
    for i in (0..d.len()).rev() {
        if d[i] == 9 {
            d[i] = 0;
        } else {
            d[i] += 1;
            return false;
        }
    }
    d.insert(0, 1);
    true
}

/// x rounded (half up) to `p` significant digits: (exactly p digits, the exponent of the first).
fn round_significant(x: f64, p: usize) -> (Vec<u8>, i32) {
    let (d, exp) = exact_digits(x);
    let mut e = d.len() as i32 - 1 + exp;
    let mut n: Vec<u8> = d.iter().copied().take(p).collect();
    n.resize(p, 0);
    if d.len() > p && d[p] >= 5 && increment(&mut n) {
        n.pop();
        e += 1;
    }
    (n, e)
}

/// x × 10^f rounded half up, as decimal digits without leading zeros ("0" for zero).
fn round_fixed(x: f64, f: i32) -> Vec<u8> {
    if x == 0.0 {
        return vec![0];
    }
    let (d, exp) = exact_digits(x);
    let shift = exp + f;
    let mut n: Vec<u8>;
    if shift >= 0 {
        n = d;
        n.extend(std::iter::repeat_n(0, shift as usize));
    } else {
        let drop = (-shift) as usize;
        if drop > d.len() {
            return vec![0];
        }
        let keep = d.len() - drop;
        n = d[..keep].to_vec();
        if d[keep] >= 5 {
            increment(&mut n);
        }
        if n.is_empty() {
            n.push(0);
        }
    }
    n
}

fn text(d: &[u8]) -> String {
    d.iter().map(|&b| (b'0' + b) as char).collect()
}

fn this_number(agent: &mut Agent, this: Value, method: &str) -> JsResult<f64> {
    match this {
        Value::Number(n) => Ok(n),
        Value::Object(o) => match &agent.heap.obj(o).kind {
            crate::runtime::object::ObjectKind::Primitive(Value::Number(n)) => Ok(*n),
            _ => Err(agent.type_error(&format!("Number.prototype.{method} called on a non-number"))),
        },
        _ => Err(agent.type_error(&format!("Number.prototype.{method} called on a non-number"))),
    }
}

/// "e+3", "e-7", "e+0".
fn exponent(e: i32) -> String {
    format!("e{}{}", if e < 0 { '-' } else { '+' }, e.abs())
}

/// Number.prototype.toFixed (21.1.3.3).
pub(crate) fn to_fixed(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let x = this_number(agent, this, "toFixed")?;
    let f = agent.to_integer_or_infinity(arg(args, 0))?;
    if !(0.0..=100.0).contains(&f) {
        return Err(agent.range_error("toFixed() digits must be between 0 and 100"));
    }
    if !x.is_finite() {
        return Ok(agent.string(&crate::number_to_string(x)));
    }
    let f = f as i32;
    let (sign, x) = if x < 0.0 { ("-", -x) } else { ("", x) };
    let m = if x >= 1e21 {
        crate::number_to_string(x)
    } else {
        let mut m = text(&round_fixed(x, f));
        if f != 0 {
            let fu = f as usize;
            if m.len() <= fu {
                m = format!("{}{m}", "0".repeat(fu + 1 - m.len()));
            }
            let k = m.len();
            m = format!("{}.{}", &m[..k - fu], &m[k - fu..]);
        }
        m
    };
    Ok(agent.string(&format!("{sign}{m}")))
}

/// Number.prototype.toExponential (21.1.3.2).
pub(crate) fn to_exponential(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let x = this_number(agent, this, "toExponential")?;
    let fd = arg(args, 0);
    let f = agent.to_integer_or_infinity(fd)?;
    if !x.is_finite() {
        return Ok(agent.string(&crate::number_to_string(x)));
    }
    if !(0.0..=100.0).contains(&f) {
        return Err(agent.range_error("toExponential() digits must be between 0 and 100"));
    }
    let (sign, x) = if x < 0.0 { ("-", -x) } else { ("", x) };
    let (digits, e) = if x == 0.0 {
        (vec![0; f as usize + 1], 0)
    } else if fd.is_undefined() {
        // The fewest digits that still say x: Number::toString's own.
        let s = format!("{x:e}");
        let (mant, exp) = s.split_once('e').unwrap();
        (mant.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect(), exp.parse().unwrap())
    } else {
        round_significant(x, f as usize + 1)
    };
    let mut m = text(&digits[..1]);
    if digits.len() > 1 {
        m.push('.');
        m.push_str(&text(&digits[1..]));
    }
    Ok(agent.string(&format!("{sign}{m}{}", exponent(e))))
}

/// Number.prototype.toPrecision (21.1.3.5).
pub(crate) fn to_precision(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let x = this_number(agent, this, "toPrecision")?;
    let precision = arg(args, 0);
    if precision.is_undefined() {
        return Ok(agent.string(&crate::number_to_string(x)));
    }
    let p = agent.to_integer_or_infinity(precision)?;
    if !x.is_finite() {
        return Ok(agent.string(&crate::number_to_string(x)));
    }
    if !(1.0..=100.0).contains(&p) {
        return Err(agent.range_error("toPrecision() argument must be between 1 and 100"));
    }
    let p = p as usize;
    let (sign, x) = if x < 0.0 { ("-", -x) } else { ("", x) };
    let (digits, e) = if x == 0.0 { (vec![0; p], 0) } else { round_significant(x, p) };
    let m = text(&digits);
    let out = if e < -6 || e >= p as i32 {
        let mut s = m[..1].to_string();
        if p != 1 {
            s.push('.');
            s.push_str(&m[1..]);
        }
        s + &exponent(e)
    } else if e == p as i32 - 1 {
        m
    } else if e >= 0 {
        let k = e as usize + 1;
        format!("{}.{}", &m[..k], &m[k..])
    } else {
        format!("0.{}{m}", "0".repeat((-(e + 1)) as usize))
    };
    Ok(agent.string(&format!("{sign}{out}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_expansion() {
        assert_eq!(exact_digits(1.0), (vec![1], 0));
        assert_eq!(exact_digits(0.5), (vec![5], -1));
        assert_eq!(exact_digits(1e21), (vec![1], 21));
        let (d, e) = exact_digits(0.1);
        assert_eq!((d.len(), e), (55, -55)); // 0.1000000000000000055511151231257827021181583404541015625
        assert_eq!(text(&d[..20]), "10000000000000000555");
        let (d, e) = exact_digits(f64::from_bits(1)); // 5e-324, 751 significant digits
        assert_eq!((d.len(), e), (751, -1074));
        let (d, _) = exact_digits(f64::MAX);
        assert_eq!((d.len(), d[0], *d.last().unwrap()), (309, 1, 8)); // 2^1024 - 2^971, an integer ending in 8
    }
}
