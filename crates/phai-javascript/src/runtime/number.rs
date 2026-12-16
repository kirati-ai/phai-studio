//! The Number type's operations (6.1.6.1) and the numeric conversions of 7.1 that need no heap.

use crate::unicode::{is_line_terminator, is_whitespace};

/// Number::exponentiate (6.1.6.1.3). Differs from IEEE `pow` where the spec says NaN:
/// `1 ** NaN` and `(±1) ** ±Infinity`.
pub fn exponentiate(base: f64, exponent: f64) -> f64 {
    if exponent.is_nan() {
        return f64::NAN;
    }
    if exponent == 0.0 {
        return 1.0;
    }
    if base.is_nan() {
        return f64::NAN;
    }
    if exponent.is_infinite() && base.abs() == 1.0 {
        return f64::NAN;
    }
    // The other cases of the spec's list are what IEEE 754 pow gives.
    base.powf(exponent)
}

/// Number::remainder (6.1.6.1.6): the sign of the dividend, as C's fmod.
pub fn remainder(n: f64, d: f64) -> f64 {
    n % d
}

/// Number::lessThan (6.1.6.1.12): None (undefined) when either is NaN.
pub fn less_than(x: f64, y: f64) -> Option<bool> {
    if x.is_nan() || y.is_nan() {
        None
    } else {
        Some(x < y)
    }
}

/// Number::sameValue (6.1.6.1.14): NaN is NaN, +0 is not -0.
pub fn same_value(x: f64, y: f64) -> bool {
    if x.is_nan() && y.is_nan() {
        return true;
    }
    x.to_bits() == y.to_bits() || (x == y && x != 0.0)
}

/// Number::sameValueZero (6.1.6.1.15): NaN is NaN, +0 is -0.
pub fn same_value_zero(x: f64, y: f64) -> bool {
    (x.is_nan() && y.is_nan()) || x == y
}

/// ToIntegerOrInfinity (7.1.5) of a Number.
pub fn to_integer_or_infinity(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        return 0.0;
    }
    if x.is_infinite() {
        return x;
    }
    x.trunc() + 0.0
}

/// The integer of `x` modulo 2^bits, as 7.1.6-7.1.12 take it (NaN, ±0, ±∞ give 0).
fn modulo_bits(x: f64, bits: u32) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return 0.0;
    }
    x.trunc().rem_euclid((bits as f64).exp2())
}

/// ToInt32 (7.1.6).
pub fn to_int32(x: f64) -> i32 {
    modulo_bits(x, 32) as u32 as i32
}

/// ToUint32 (7.1.7).
pub fn to_uint32(x: f64) -> u32 {
    modulo_bits(x, 32) as u32
}

/// ToInt16 (7.1.8).
pub fn to_int16(x: f64) -> i16 {
    modulo_bits(x, 16) as u16 as i16
}

/// ToUint16 (7.1.9).
pub fn to_uint16(x: f64) -> u16 {
    modulo_bits(x, 16) as u16
}

/// ToInt8 (7.1.10).
pub fn to_int8(x: f64) -> i8 {
    modulo_bits(x, 8) as u8 as i8
}

/// ToUint8 (7.1.11).
pub fn to_uint8(x: f64) -> u8 {
    modulo_bits(x, 8) as u8
}

/// ToUint8Clamp (7.1.12): rounds half to even.
pub fn to_uint8_clamp(x: f64) -> u8 {
    if x.is_nan() || x <= 0.0 {
        return 0;
    }
    if x >= 255.0 {
        return 255;
    }
    let f = x.floor();
    if f + 0.5 < x {
        return (f + 1.0) as u8;
    }
    if x < f + 0.5 {
        return f as u8;
    }
    if f as u8 % 2 == 1 {
        f as u8 + 1
    } else {
        f as u8
    }
}

/// ToLength (7.1.20) of a Number: an integer from 0 to 2^53 - 1.
pub fn to_length(x: f64) -> f64 {
    let len = to_integer_or_infinity(x);
    if len <= 0.0 {
        0.0
    } else {
        len.min(9007199254740991.0)
    }
}

/// Number::leftShift (6.1.6.1.9).
pub fn left_shift(x: f64, y: f64) -> f64 {
    to_int32(x).wrapping_shl(to_uint32(y) & 31) as f64
}

/// Number::signedRightShift (6.1.6.1.10).
pub fn signed_right_shift(x: f64, y: f64) -> f64 {
    (to_int32(x) >> (to_uint32(y) & 31)) as f64
}

/// Number::unsignedRightShift (6.1.6.1.11).
pub fn unsigned_right_shift(x: f64, y: f64) -> f64 {
    (to_uint32(x) >> (to_uint32(y) & 31)) as f64
}

/// Number::bitwiseAND, XOR, OR (6.1.6.1.17-19) and bitwiseNOT (6.1.6.1.2).
pub fn bitwise_and(x: f64, y: f64) -> f64 {
    (to_int32(x) & to_int32(y)) as f64
}

pub fn bitwise_xor(x: f64, y: f64) -> f64 {
    (to_int32(x) ^ to_int32(y)) as f64
}

pub fn bitwise_or(x: f64, y: f64) -> f64 {
    (to_int32(x) | to_int32(y)) as f64
}

pub fn bitwise_not(x: f64) -> f64 {
    !to_int32(x) as f64
}

/// Number::toString(x, 10) (6.1.6.1.20).
pub fn to_string(x: f64) -> String {
    crate::number_to_string(x)
}

/// StrWhiteSpaceChar (7.1.4.1): WhiteSpace or LineTerminator.
pub fn is_str_whitespace(c: char) -> bool {
    is_whitespace(c) || is_line_terminator(c)
}

/// StringToNumber (7.1.4.1.1) of a string's code units: NaN unless the whole string, its
/// white space trimmed, is a StringNumericLiteral (no numeric separators, no BigInt `n`, no
/// legacy octal; `0x` `0o` `0b` take no sign; "Infinity" may).
pub fn string_to_number(units: impl Iterator<Item = u16>) -> f64 {
    // A lone surrogate is not white space and no digit: char::REPLACEMENT_CHARACTER stands for it.
    let text: String = char::decode_utf16(units).map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER)).collect();
    let t = text.trim_matches(is_str_whitespace);
    if t.is_empty() {
        return 0.0;
    }
    let b = t.as_bytes();
    if b.len() > 2 && b[0] == b'0' {
        let radix = match b[1] {
            b'x' | b'X' => 16,
            b'o' | b'O' => 8,
            b'b' | b'B' => 2,
            _ => 0,
        };
        if radix != 0 {
            let digits = &t[2..];
            if digits.chars().all(|c| c.is_digit(radix)) {
                return crate::lexer::radix_to_f64(digits, radix);
            }
            return f64::NAN;
        }
    }
    let (sign, rest) = match b[0] {
        b'+' => (1.0, &t[1..]),
        b'-' => (-1.0, &t[1..]),
        _ => (1.0, t),
    };
    if rest == "Infinity" {
        return sign * f64::INFINITY;
    }
    if !is_str_unsigned_decimal(rest) {
        return f64::NAN;
    }
    match rest.parse::<f64>() {
        Ok(v) => sign * v,
        Err(_) => f64::NAN,
    }
}

/// StrUnsignedDecimalLiteral without "Infinity": `1`, `1.`, `.5`, `1.5e-3`, `1E+9`.
fn is_str_unsigned_decimal(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - int_start;
    let mut frac_digits = 0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let f = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        frac_digits = i - f;
    }
    if int_digits + frac_digits == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let e = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == e {
            return false;
        }
    }
    i == b.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s2n(s: &str) -> f64 {
        string_to_number(s.encode_utf16())
    }

    #[test]
    fn string_to_number_grammar() {
        assert_eq!(s2n(""), 0.0);
        assert_eq!(s2n("  \n\t\u{a0}\u{feff}\u{2028} "), 0.0);
        assert_eq!(s2n(" 42 "), 42.0);
        assert_eq!(s2n("-0").to_bits(), (-0.0f64).to_bits());
        assert_eq!(s2n("1."), 1.0);
        assert_eq!(s2n(".5"), 0.5);
        assert_eq!(s2n("+.5e1"), 5.0);
        assert_eq!(s2n("1e1000"), f64::INFINITY);
        assert_eq!(s2n("-Infinity"), f64::NEG_INFINITY);
        assert_eq!(s2n("0x1F"), 31.0);
        assert_eq!(s2n("0B101"), 5.0);
        assert_eq!(s2n("0o17"), 15.0);
        assert_eq!(s2n("010"), 10.0, "no legacy octal");
        for bad in [
            "0x",
            "-0x1",
            "1_000",
            "1n",
            ".",
            "e5",
            "1e",
            "1e+",
            "inf",
            "infinity",
            "NaN",
            "Infinityx",
            "0x1g",
            "1 2",
            "+-1",
            "١",
        ] {
            assert!(s2n(bad).is_nan(), "{bad}");
        }
        // Correct rounding of long inputs.
        assert_eq!(s2n("9007199254740993"), 9007199254740992.0);
        assert_eq!(s2n("0x20000000000001"), 9007199254740992.0);
        assert_eq!(s2n("0x20000000000003"), 9007199254740996.0);
        // A lone surrogate makes it NaN.
        assert!(string_to_number([0x31, 0xD800].into_iter()).is_nan());
    }

    #[test]
    fn integer_conversions() {
        assert_eq!(to_int32(4294967296.0 + 5.0), 5);
        assert_eq!(to_int32(2147483648.0), -2147483648);
        assert_eq!(to_int32(-1.5), -1);
        assert_eq!(to_int32(f64::NAN), 0);
        assert_eq!(to_int32(f64::INFINITY), 0);
        assert_eq!(to_int32(1e21), (1e21f64.rem_euclid(4294967296.0)) as u32 as i32);
        assert_eq!(to_uint32(-1.0), 4294967295);
        assert_eq!(to_uint16(65537.0), 1);
        assert_eq!(to_int8(200.0), -56);
        assert_eq!(to_uint8(-1.0), 255);
        assert_eq!(to_uint8_clamp(2.5), 2);
        assert_eq!(to_uint8_clamp(3.5), 4);
        assert_eq!(to_uint8_clamp(254.6), 255);
        assert_eq!(to_uint8_clamp(-0.1), 0);
        assert_eq!(to_length(-5.0), 0.0);
        assert_eq!(to_length(1e300), 9007199254740991.0);
        assert_eq!(to_integer_or_infinity(-0.7).to_bits(), 0.0f64.to_bits());
    }

    #[test]
    fn number_ops() {
        assert!(exponentiate(1.0, f64::NAN).is_nan());
        assert!(exponentiate(-1.0, f64::INFINITY).is_nan());
        assert_eq!(exponentiate(f64::NAN, 0.0), 1.0);
        assert_eq!(exponentiate(-0.0, -3.0), f64::NEG_INFINITY);
        assert_eq!(exponentiate(-8.0, 1.0 / 3.0).is_nan(), true);
        assert_eq!(remainder(-5.0, 3.0), -2.0);
        assert_eq!(remainder(-0.0, 3.0).to_bits(), (-0.0f64).to_bits());
        assert_eq!(left_shift(1.0, 33.0), 2.0);
        assert_eq!(signed_right_shift(-8.0, 1.0), -4.0);
        assert_eq!(unsigned_right_shift(-1.0, 0.0), 4294967295.0);
        assert_eq!(bitwise_not(0.0), -1.0);
        assert!(same_value(f64::NAN, f64::NAN));
        assert!(!same_value(0.0, -0.0));
        assert!(same_value_zero(0.0, -0.0));
        assert_eq!(less_than(1.0, f64::NAN), None);
    }
}
