//! BigInt arithmetic for phai-javascript (milestone จ1: values).
//!
//! Written from ECMA-262 only:
//! - 6.1.6.2 The BigInt Type, and its numeric operations 6.1.6.2.1 to 6.1.6.2.21;
//! - 7.1.14 StringToBigInt (and its grammar StringIntegerLiteral, 7.1.14.1);
//! - 7.1.15 ToBigInt64 and 7.1.16 ToBigUint64 (the wrapping conversions);
//! - 21.2.1.1.1 NumberToBigInt; 21.2.2.1 BigInt.asIntN; 21.2.2.2 BigInt.asUintN;
//! - IsLessThan and IsLooselyEqual (7.2) for comparing a BigInt with a Number;
//! - 6.1.6.1 "the Number value for x" (round to nearest, ties to even) for Number(bigint).
//!
//! Representation: a sign and a magnitude. The magnitude is a vector of 32-bit
//! limbs, least significant first, with no high zero limbs. Zero has no limbs
//! and is never negative, so the derived `Eq` and `Hash` follow the value.
//!
//! The algorithms are the textbook ones, written here from their descriptions:
//! schoolbook and Karatsuba multiplication, Knuth's Algorithm D (TAOCP Vol. 2,
//! 4.3.1) for long division, and base conversion in chunks of the largest power
//! of the radix that fits a 32-bit word.
//!
//! The spec sets no limit on a BigInt's size; an engine has to. A result that
//! would need more than `MAX_BITS` bits is refused with `BigIntError::TooBig`
//! (the caller throws a RangeError). Where the size can be known before the
//! work (mul, pow, shl, asUintN, parsing), it is checked first.
//!
//! Nothing here panics on any input: no `unsafe`, arithmetic that is proven not
//! to overflow, and slice access that is either proven in range or uses `get`.

use std::cmp::Ordering;

/// The largest number of bits a BigInt result may have (like SpiderMonkey's limit).
pub const MAX_BITS: u64 = 1 << 20;

/// Below this many limbs (of the shorter factor) multiplication is schoolbook.
const KARATSUBA_THRESHOLD: usize = 32;

/// Digits for radixes up to 36, lowercase (6.1.6.2.21 BigInt::toString uses
/// the letters a-z for digit values 10 to 35).
const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// A JavaScript BigInt value (6.1.6.2): an integer of any size up to `MAX_BITS`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct BigInt {
    /// True only for values below zero.
    negative: bool,
    /// |value| in base 2^32, least significant limb first, no high zero limbs.
    mag: Vec<u32>,
}

/// Why an operation has no BigInt result. The caller turns these into
/// RangeError (all three, as 6.1.6.2.3, 6.1.6.2.5 and 6.1.6.2.6 say for the first two).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BigIntError {
    /// Division or remainder by 0n (6.1.6.2.5, 6.1.6.2.6).
    DivisionByZero,
    /// A negative exponent (6.1.6.2.3).
    NegativeExponent,
    /// The result would have more than `MAX_BITS` bits (an engine limit).
    TooBig,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ParseError {
    Invalid,
    TooBig,
}

// ---------------------------------------------------------------------------
// Magnitude helpers: unsigned numbers as limb slices, least significant first.
// They accept slices with high zero limbs; vectors they return are trimmed.
// ---------------------------------------------------------------------------

fn trim(v: &mut Vec<u32>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

fn trimmed(s: &[u32]) -> &[u32] {
    let mut n = s.len();
    while n > 0 && s[n - 1] == 0 {
        n -= 1;
    }
    &s[..n]
}

/// Number of significant bits of a magnitude (0 for zero).
fn mag_bits(m: &[u32]) -> u64 {
    let m = trimmed(m);
    match m.last() {
        None => 0,
        Some(&top) => (m.len() as u64 - 1) * 32 + u64::from(32 - top.leading_zeros()),
    }
}

fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
    let a = trimmed(a);
    let b = trimmed(b);
    if a.len() != b.len() {
        return a.len().cmp(&b.len());
    }
    for (x, y) in a.iter().rev().zip(b.iter().rev()) {
        if x != y {
            return x.cmp(y);
        }
    }
    Ordering::Equal
}

fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = Vec::with_capacity(long.len() + 1);
    let mut carry = 0u64;
    for (i, &x) in long.iter().enumerate() {
        let s = u64::from(x) + u64::from(short.get(i).copied().unwrap_or(0)) + carry;
        out.push(s as u32);
        carry = s >> 32;
    }
    if carry != 0 {
        out.push(carry as u32);
    }
    trim(&mut out);
    out
}

/// a - b, for a >= b. (If a < b by mistake the result is wrong but nothing panics.)
fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0u64;
    for (i, &x) in a.iter().enumerate() {
        let d = u64::from(x).wrapping_sub(u64::from(b.get(i).copied().unwrap_or(0))).wrapping_sub(borrow);
        out.push(d as u32);
        borrow = d >> 63;
    }
    trim(&mut out);
    out
}

/// dst += src * 2^(32*off), carries going up as far as dst reaches.
fn add_at(dst: &mut [u32], src: &[u32], off: usize) {
    let mut carry = 0u64;
    let mut i = 0usize;
    loop {
        if i >= src.len() && carry == 0 {
            break;
        }
        let Some(k) = off.checked_add(i) else { break };
        let Some(slot) = dst.get_mut(k) else { break };
        let s = u64::from(*slot) + u64::from(src.get(i).copied().unwrap_or(0)) + carry;
        *slot = s as u32;
        carry = s >> 32;
        i += 1;
    }
}

/// dst -= src, for dst >= src.
fn sub_in_place(dst: &mut [u32], src: &[u32]) {
    let mut borrow = 0u64;
    let mut i = 0usize;
    loop {
        if i >= src.len() && borrow == 0 {
            break;
        }
        let Some(slot) = dst.get_mut(i) else { break };
        let d = u64::from(*slot).wrapping_sub(u64::from(src.get(i).copied().unwrap_or(0))).wrapping_sub(borrow);
        *slot = d as u32;
        borrow = d >> 63;
        i += 1;
    }
}

/// mag = mag * m + a, for small m and a.
fn mul_small_add(mag: &mut Vec<u32>, m: u32, a: u32) {
    let mut carry = u64::from(a);
    for x in mag.iter_mut() {
        // (2^32-1)^2 + (2^32-1) < 2^64
        let t = u64::from(*x) * u64::from(m) + carry;
        *x = t as u32;
        carry = t >> 32;
    }
    if carry != 0 {
        mag.push(carry as u32);
    }
    trim(mag);
}

/// out += a * b, schoolbook. out must be long enough for the sum.
fn schoolbook_add(out: &mut [u32], a: &[u32], b: &[u32]) {
    for (i, &x) in a.iter().enumerate() {
        if x == 0 {
            continue;
        }
        let end = i + b.len();
        let Some(row) = out.get_mut(i..end) else { continue };
        let mut carry = 0u64;
        for (o, &y) in row.iter_mut().zip(b.iter()) {
            // (2^32-1)^2 + 2*(2^32-1) = 2^64 - 1: never overflows.
            let t = u64::from(x) * u64::from(y) + u64::from(*o) + carry;
            *o = t as u32;
            carry = t >> 32;
        }
        add_at(out, &[carry as u32], end);
    }
}

/// out += a * b. Karatsuba when both factors are long, schoolbook otherwise;
/// a very unbalanced product is cut into pieces of the shorter factor's length.
fn mul_into(out: &mut [u32], a: &[u32], b: &[u32]) {
    let (a, b) = (trimmed(a), trimmed(b));
    let (a, b) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    if b.is_empty() {
        return;
    }
    if b.len() < KARATSUBA_THRESHOLD {
        schoolbook_add(out, a, b);
        return;
    }
    if a.len() >= 2 * b.len() {
        let mut start = 0usize;
        while start < a.len() {
            let end = (start + b.len()).min(a.len());
            if let Some(dst) = out.get_mut(start..) {
                mul_into(dst, &a[start..end], b);
            }
            start = end;
        }
        return;
    }
    // Karatsuba: a = a1*B^m + a0, b = b1*B^m + b0 (here a.len()/2 < b.len()).
    let m = (a.len() / 2).min(b.len());
    let (a0, a1) = a.split_at(m);
    let (b0, b1) = b.split_at(m);
    let z0 = mul_mag(a0, b0);
    let z2 = mul_mag(a1, b1);
    let sa = add_mag(trimmed(a0), a1);
    let sb = add_mag(trimmed(b0), b1);
    let mut z1 = mul_mag(&sa, &sb);
    sub_in_place(&mut z1, &z0);
    sub_in_place(&mut z1, &z2);
    trim(&mut z1);
    add_at(out, &z0, 0);
    add_at(out, &z1, m);
    add_at(out, &z2, 2 * m);
}

fn mul_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (a, b) = (trimmed(a), trimmed(b));
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u32; a.len() + b.len()];
    mul_into(&mut out, a, b);
    trim(&mut out);
    out
}

/// a << s for s < 32; always returns a.len() + 1 limbs (the top may be 0).
fn shl_small(a: &[u32], s: u32) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len() + 1);
    if s == 0 || s >= 32 {
        out.extend_from_slice(a);
        out.push(0);
        return out;
    }
    let mut carry = 0u32;
    for &x in a {
        out.push((x << s) | carry);
        carry = x >> (32 - s);
    }
    out.push(carry);
    out
}

/// a << n bits. The caller bounds n (it allocates n/32 limbs).
fn mag_shl(a: &[u32], n: u64) -> Vec<u32> {
    let a = trimmed(a);
    if a.is_empty() {
        return Vec::new();
    }
    let limbs = (n / 32) as usize;
    let bits = (n % 32) as u32;
    let mut out = vec![0u32; limbs];
    out.reserve(a.len() + 1);
    if bits == 0 {
        out.extend_from_slice(a);
    } else {
        let mut carry = 0u32;
        for &x in a {
            out.push((x << bits) | carry);
            carry = x >> (32 - bits);
        }
        out.push(carry);
    }
    trim(&mut out);
    out
}

/// a >> n bits, and whether any 1 bit was shifted out.
fn mag_shr(a: &[u32], n: u64) -> (Vec<u32>, bool) {
    let a = trimmed(a);
    if n >= mag_bits(a) {
        return (Vec::new(), !a.is_empty());
    }
    // n < 32 * a.len(), so limbs < a.len().
    let limbs = (n / 32) as usize;
    let bits = (n % 32) as u32;
    let lost = a[..limbs].iter().any(|&x| x != 0) || (bits > 0 && a[limbs] & ((1u32 << bits) - 1) != 0);
    let mut out = Vec::with_capacity(a.len() - limbs);
    for i in limbs..a.len() {
        let lo = a[i] >> bits;
        let hi = if bits == 0 { 0 } else { a.get(i + 1).copied().unwrap_or(0) << (32 - bits) };
        out.push(lo | hi);
    }
    trim(&mut out);
    (out, lost)
}

/// The low `bits` bits of a (a mod 2^bits).
fn mag_low_bits(a: &[u32], bits: u64) -> Vec<u32> {
    let a = trimmed(a);
    if bits >= mag_bits(a) {
        return a.to_vec();
    }
    // bits < 32 * a.len(), so limbs <= a.len().
    let limbs = ((bits + 31) / 32) as usize;
    let mut out = a[..limbs].to_vec();
    let rem = (bits % 32) as u32;
    if rem != 0 {
        if let Some(top) = out.last_mut() {
            *top &= (1u32 << rem) - 1;
        }
    }
    trim(&mut out);
    out
}

fn mag_test_bit(a: &[u32], i: u64) -> bool {
    let limb = i / 32;
    if limb >= a.len() as u64 {
        return false;
    }
    (a[limb as usize] >> (i % 32)) & 1 == 1
}

fn mag_is_power_of_two(a: &[u32]) -> bool {
    let a = trimmed(a);
    match a.split_last() {
        None => false,
        Some((top, rest)) => top.is_power_of_two() && rest.iter().all(|&x| x == 0),
    }
}

/// (a / d, a % d) for one nonzero limb d.
fn divrem_small(a: &[u32], d: u32) -> (Vec<u32>, u32) {
    if d == 0 {
        return (Vec::new(), 0);
    }
    let d = u64::from(d);
    let mut q = vec![0u32; a.len()];
    let mut r = 0u64;
    for (qi, &x) in q.iter_mut().zip(a.iter()).rev() {
        let cur = (r << 32) | u64::from(x); // r < d <= 2^32 - 1
        *qi = (cur / d) as u32;
        r = cur % d;
    }
    trim(&mut q);
    (q, r as u32)
}

/// work = work / D, returning work % D; D a constant so the compiler turns the
/// division into a multiplication (used for radix 10 printing).
fn div_rem_const<const D: u64>(work: &mut Vec<u32>) -> u32 {
    let mut r = 0u64;
    for x in work.iter_mut().rev() {
        let cur = (r << 32) | u64::from(*x);
        *x = (cur / D) as u32;
        r = cur % D;
    }
    trim(work);
    r as u32
}

/// work = work / d, returning work % d (d nonzero).
fn div_rem_in_place(work: &mut Vec<u32>, d: u32) -> u32 {
    if d == 0 {
        work.clear();
        return 0;
    }
    let d = u64::from(d);
    let mut r = 0u64;
    for x in work.iter_mut().rev() {
        let cur = (r << 32) | u64::from(*x);
        *x = (cur / d) as u32;
        r = cur % d;
    }
    trim(work);
    r as u32
}

/// (a / b, a % b) for magnitudes, b nonzero. Knuth, TAOCP Vol. 2, 4.3.1,
/// Algorithm D, with base 2^32.
fn divrem_mag(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let a = trimmed(a);
    let b = trimmed(b);
    if b.is_empty() {
        return (Vec::new(), Vec::new());
    }
    if cmp_mag(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    if b.len() == 1 {
        let (q, r) = divrem_small(a, b[0]);
        let mut rv = vec![r];
        trim(&mut rv);
        return (q, rv);
    }
    let n = b.len();
    // D1: normalize so the divisor's top limb has its high bit set.
    let s = b[n - 1].leading_zeros();
    let mut v = shl_small(b, s);
    v.truncate(n); // the extra limb is 0 since s only fills the top limb
    let mut u = shl_small(a, s); // a.len() + 1 limbs
    let m = a.len() - n; // a >= b, so a.len() >= n
    let mut q = vec![0u32; m + 1];
    const BASE: u64 = 1 << 32;
    let vtop = u64::from(v[n - 1]);
    let vnext = u64::from(v[n - 2]);
    for j in (0..=m).rev() {
        // D3: estimate the quotient limb from the top two limbs.
        let num = (u64::from(u[j + n]) << 32) | u64::from(u[j + n - 1]);
        let mut qhat = num / vtop;
        let mut rhat = num % vtop;
        while qhat >= BASE || qhat * vnext > ((rhat << 32) | u64::from(u[j + n - 2])) {
            qhat -= 1;
            rhat += vtop;
            if rhat >= BASE {
                break;
            }
        }
        // Knuth shows qhat < BASE here; the min only guards the arithmetic below.
        let mut qhat = qhat.min(BASE - 1);
        // D4: multiply and subtract.
        let mut carry = 0u64;
        let mut borrow = 0u64;
        for (ui, &vi) in u[j..j + n].iter_mut().zip(v.iter()) {
            let p = qhat * u64::from(vi) + carry; // < 2^64
            carry = p >> 32;
            let d = u64::from(*ui).wrapping_sub(p & 0xffff_ffff).wrapping_sub(borrow);
            *ui = d as u32;
            borrow = d >> 63;
        }
        let d = u64::from(u[j + n]).wrapping_sub(carry).wrapping_sub(borrow);
        u[j + n] = d as u32;
        // D5/D6: if it went below zero, qhat was one too big: add back.
        if d >> 63 != 0 {
            qhat = qhat.saturating_sub(1);
            let mut c = 0u64;
            for (ui, &vi) in u[j..j + n].iter_mut().zip(v.iter()) {
                let t = u64::from(*ui) + u64::from(vi) + c;
                *ui = t as u32;
                c = t >> 32;
            }
            u[j + n] = u[j + n].wrapping_add(c as u32);
        }
        q[j] = qhat as u32;
    }
    // D8: the remainder is u[0..n] shifted back.
    let mut r = Vec::with_capacity(n);
    for i in 0..n {
        let lo = u[i] >> s;
        let hi = if s == 0 { 0 } else { u.get(i + 1).copied().unwrap_or(0) << (32 - s) };
        r.push(lo | hi);
    }
    trim(&mut q);
    trim(&mut r);
    (q, r)
}

/// Below this many limbs a number is printed by chunked division.
const DC_PRINT_THRESHOLD: usize = 48;

fn digit_char(d: u64) -> u8 {
    DIGITS.get(d as usize).copied().unwrap_or(b'?')
}

/// Digits of x in a radix that is not a power of two, most significant first,
/// by chunked division: each pass divides by radix^per (10^9 for radix 10,
/// a constant the compiler turns into a multiplication). pad > 0 asks for
/// exactly that many digits, leading zeros included; pad = 0 for none.
fn write_digits_chunked(x: &[u32], radix: u32, pad: usize, out: &mut Vec<u8>) {
    let (pw, per) = radix_chunk(radix);
    let r64 = u64::from(radix);
    let mut work = trimmed(x).to_vec();
    let mut rev: Vec<u8> = Vec::new();
    while !work.is_empty() {
        let mut chunk = if radix == 10 {
            u64::from(div_rem_const::<1_000_000_000>(&mut work))
        } else {
            u64::from(div_rem_in_place(&mut work, pw))
        };
        if work.is_empty() {
            // The most significant chunk: no leading zeros.
            while chunk > 0 {
                rev.push(digit_char(chunk % r64));
                chunk /= r64;
            }
        } else {
            for _ in 0..per {
                rev.push(digit_char(chunk % r64));
                chunk /= r64;
            }
        }
    }
    for _ in rev.len()..pad {
        out.push(b'0');
    }
    out.extend(rev.iter().rev());
}

/// Digits of x, divide and conquer: x = q * P + r with P = pows[k] =
/// (radix^per)^(2^k) about half of x's size; then q's digits and r's, the
/// latter padded to per * 2^k digits. Each division is quadratic (Algorithm D),
/// so the whole is quadratic too, but with about half the steps of one pass
/// per chunk and a much shorter chain of dependent operations in each step.
fn write_digits_dc(x: &[u32], radix: u32, pows: &[Vec<u32>], per: usize, pad: usize, out: &mut Vec<u8>) {
    let x = trimmed(x);
    let mut k = pows.len();
    while k > 0 && pows[k - 1].len() * 2 > x.len() + 1 {
        k -= 1;
    }
    if x.len() < DC_PRINT_THRESHOLD || k == 0 {
        write_digits_chunked(x, radix, pad, out);
        return;
    }
    let k = k - 1;
    let (q, r) = divrem_mag(x, &pows[k]);
    let low = per << k;
    let qpad = if pad > 0 { pad.saturating_sub(low) } else { 0 };
    write_digits_dc(&q, radix, pows, per, qpad, out);
    write_digits_dc(&r, radix, pows, per, low, out);
}

/// The largest power of the radix that fits a u32, and its exponent.
fn radix_chunk(radix: u32) -> (u32, usize) {
    let r = u64::from(radix.clamp(2, 36));
    let mut pw = r;
    let mut count = 1usize;
    while pw * r <= u64::from(u32::MAX) {
        pw *= r;
        count += 1;
    }
    (pw as u32, count)
}

/// The value of one digit character (0-9, a-z, A-Z), or 99 for anything else.
fn digit_value(c: u8) -> u32 {
    match c {
        b'0'..=b'9' => u32::from(c - b'0'),
        b'a'..=b'z' => u32::from(c - b'a') + 10,
        b'A'..=b'Z' => u32::from(c - b'A') + 10,
        _ => 99,
    }
}

/// Digits (no sign, prefix or separators) in the given radix to a magnitude.
fn parse_mag(digits: &[u8], radix: u32) -> Result<Vec<u32>, ParseError> {
    if !(2..=36).contains(&radix) || digits.is_empty() {
        return Err(ParseError::Invalid);
    }
    if digits.iter().any(|&c| digit_value(c) >= radix) {
        return Err(ParseError::Invalid);
    }
    let start = digits.iter().position(|&c| c != b'0').unwrap_or(digits.len());
    let sig = &digits[start..];
    if sig.is_empty() {
        return Ok(Vec::new());
    }
    // The value is at least radix^(len-1), which has more than (len-1)*log2(radix)
    // bits: refuse before doing the quadratic work. (The exact check is below.)
    let lower = (sig.len() as f64 - 1.0) * f64::from(radix).log2();
    if lower > MAX_BITS as f64 + 1.0 {
        return Err(ParseError::TooBig);
    }
    let mut out: Vec<u32>;
    if radix.is_power_of_two() {
        // Each digit is k bits: pack them from the least significant end.
        let k = radix.trailing_zeros();
        out = Vec::with_capacity(sig.len() * k as usize / 32 + 1);
        let mut acc = 0u64;
        let mut nbits = 0u32;
        for &c in sig.iter().rev() {
            acc |= u64::from(digit_value(c)) << nbits;
            nbits += k;
            if nbits >= 32 {
                out.push(acc as u32);
                acc >>= 32;
                nbits -= 32;
            }
        }
        if nbits > 0 {
            out.push(acc as u32);
        }
        trim(&mut out);
    } else {
        // Chunks of `per` digits: out = out * radix^per + chunk.
        let (_, per) = radix_chunk(radix);
        out = Vec::with_capacity(sig.len() / per + 1);
        let first = match sig.len() % per {
            0 => per,
            f => f,
        };
        let mut pos = 0usize;
        let mut take = first;
        while pos < sig.len() {
            let end = (pos + take).min(sig.len());
            let mut val = 0u64;
            let mut mult = 1u64;
            for &c in &sig[pos..end] {
                val = val * u64::from(radix) + u64::from(digit_value(c));
                mult *= u64::from(radix);
            }
            // val < mult <= radix^per <= u32::MAX
            mul_small_add(&mut out, mult as u32, val as u32);
            pos = end;
            take = per;
        }
    }
    if mag_bits(&out) > MAX_BITS {
        return Err(ParseError::TooBig);
    }
    Ok(out)
}

/// ECMA-262 WhiteSpace and LineTerminator (12.2, 12.3), the code points that
/// StrWhiteSpaceChar (7.1.4.1.1) allows around a StringIntegerLiteral.
/// WhiteSpace: TAB, VT, FF, ZWNBSP, and every Zs code point (U+0020, U+00A0,
/// U+1680, U+2000-U+200A, U+202F, U+205F, U+3000). LineTerminator: LF, CR, LS, PS.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{B}' | '\u{C}' | '\u{20}' | '\u{A0}' | '\u{FEFF}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{A}' | '\u{D}' | '\u{2028}' | '\u{2029}'
    )
}

/// 2^k as an f64, for 0 <= k <= 1023.
fn pow2_f64(k: u64) -> f64 {
    f64::from_bits((1023 + k.min(1023)) << 52)
}

impl BigInt {
    fn from_parts(negative: bool, mut mag: Vec<u32>) -> Self {
        trim(&mut mag);
        let negative = negative && !mag.is_empty();
        BigInt { negative, mag }
    }

    fn one() -> Self {
        BigInt { negative: false, mag: vec![1] }
    }

    /// TooBig if the value has more than MAX_BITS bits.
    fn checked(self) -> Result<Self, BigIntError> {
        if self.bit_length() > MAX_BITS {
            Err(BigIntError::TooBig)
        } else {
            Ok(self)
        }
    }

    /// The low 64 bits of the magnitude.
    fn low_u64(&self) -> u64 {
        let lo = u64::from(self.mag.first().copied().unwrap_or(0));
        let hi = u64::from(self.mag.get(1).copied().unwrap_or(0));
        lo | (hi << 32)
    }

    /// The magnitude, if it fits a u64.
    fn mag_u64(&self) -> Option<u64> {
        if self.mag.len() <= 2 {
            Some(self.low_u64())
        } else {
            None
        }
    }

    /// 0n.
    pub fn zero() -> Self {
        BigInt { negative: false, mag: Vec::new() }
    }

    pub fn from_i64(v: i64) -> Self {
        let m = v.unsigned_abs();
        Self::from_parts(v < 0, vec![m as u32, (m >> 32) as u32])
    }

    pub fn from_u64(v: u64) -> Self {
        Self::from_parts(false, vec![v as u32, (v >> 32) as u32])
    }

    pub fn is_zero(&self) -> bool {
        self.mag.is_empty()
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    /// Number of bits of |self| (0 for 0n).
    pub fn bit_length(&self) -> u64 {
        mag_bits(&self.mag)
    }

    /// NumberToBigInt (21.2.1.1.1): None (the caller's RangeError) unless x is an
    /// integral Number (finite, no fraction). -0 gives 0n.
    pub fn from_f64(x: f64) -> Option<Self> {
        if !x.is_finite() || x.trunc() != x {
            return None;
        }
        if x == 0.0 {
            return Some(Self::zero());
        }
        let bits = x.to_bits();
        let negative = bits >> 63 == 1;
        let exp = ((bits >> 52) & 0x7ff) as i64;
        let frac = bits & ((1u64 << 52) - 1);
        // value = mant * 2^e
        let (mant, e) = if exp == 0 { (frac, -1074i64) } else { (frac | (1u64 << 52), exp - 1075) };
        let mant_limbs = [mant as u32, (mant >> 32) as u32];
        let mag = if e < 0 {
            mag_shr(&mant_limbs, e.unsigned_abs()).0
        } else {
            mag_shl(&mant_limbs, e as u64) // e <= 971
        };
        Some(Self::from_parts(negative, mag))
    }

    /// Number(bigint): "the Number value for" the integer (6.1.6.1), round to
    /// nearest, ties to even; values too large give +Infinity or -Infinity.
    pub fn to_f64(&self) -> f64 {
        let bl = self.bit_length();
        let m = if bl == 0 {
            0.0
        } else if bl <= 64 {
            // `as` rounds to nearest, ties to even.
            self.low_u64() as f64
        } else if bl > 1024 {
            f64::INFINITY
        } else {
            // Keep the top 64 bits and fold every lower 1 bit into the lowest
            // bit (a "sticky" bit): rounding 64 bits to 53 then gives the same
            // answer as rounding the whole number.
            let shift = bl - 64;
            let (top, lost) = mag_shr(&self.mag, shift);
            let mut t =
                u64::from(top.first().copied().unwrap_or(0)) | (u64::from(top.get(1).copied().unwrap_or(0)) << 32);
            if lost {
                t |= 1;
            }
            // Exact scaling by a power of two; rounding up to 2^1024 overflows
            // to Infinity, as it must.
            (t as f64) * pow2_f64(shift)
        };
        if self.negative {
            -m
        } else {
            m
        }
    }

    /// ToBigInt64's last steps (7.1.15): the value modulo 2^64, as a signed
    /// two's complement 64-bit integer.
    pub fn to_i64_wrapping(&self) -> i64 {
        self.to_u64_wrapping() as i64
    }

    /// ToBigUint64's last steps (7.1.16): the value modulo 2^64.
    pub fn to_u64_wrapping(&self) -> u64 {
        let lo = self.low_u64();
        if self.negative {
            lo.wrapping_neg()
        } else {
            lo
        }
    }

    /// Literal digits in a radix (2 to 36), as the lexer gives them after taking
    /// off the prefix, the separators and the `n`. No sign. None if a character
    /// is not a digit of the radix, the string is empty, the radix is out of
    /// range, or the value would have more than MAX_BITS bits (see
    /// `from_digits_checked` to tell these apart).
    pub fn from_digits(digits: &str, radix: u32) -> Option<Self> {
        Self::from_digits_checked(digits, radix).ok().flatten()
    }

    /// Like `from_digits`, but Ok(None) for a malformed literal and
    /// Err(TooBig) for one that is well formed but past MAX_BITS.
    pub fn from_digits_checked(digits: &str, radix: u32) -> Result<Option<Self>, BigIntError> {
        match parse_mag(digits.as_bytes(), radix) {
            Ok(m) => Ok(Some(Self::from_parts(false, m))),
            Err(ParseError::Invalid) => Ok(None),
            Err(ParseError::TooBig) => Err(BigIntError::TooBig),
        }
    }

    /// StringToBigInt (7.1.14). None where the spec gives undefined (a
    /// SyntaxError for BigInt(string)), and also when the value would have more
    /// than MAX_BITS bits (see `from_js_string_checked` to tell these apart).
    pub fn from_js_string(s: &str) -> Option<Self> {
        Self::from_js_string_checked(s).ok().flatten()
    }

    /// StringToBigInt (7.1.14) with the size limit kept apart: Ok(None) when the
    /// text is not a StringIntegerLiteral, Err(TooBig) when it is one but its
    /// value is past MAX_BITS.
    ///
    /// StringIntegerLiteral (7.1.14.1): StrWhiteSpace, or StrWhiteSpace? then
    /// StrIntegerLiteral then StrWhiteSpace?, where StrIntegerLiteral is
    /// SignedInteger[~Sep] (decimal digits with an optional + or -) or
    /// NonDecimalIntegerLiteral[~Sep] (0x, 0o or 0b, either case, no sign).
    /// Empty or only white space gives 0n. No separators, no `n`, no `.`, no
    /// exponent, no "Infinity".
    pub fn from_js_string_checked(s: &str) -> Result<Option<Self>, BigIntError> {
        let t = s.trim_matches(is_js_space);
        if t.is_empty() {
            return Ok(Some(Self::zero()));
        }
        let b = t.as_bytes();
        let (negative, digits, radix) =
            if b.len() >= 2 && b[0] == b'0' && matches!(b[1], b'x' | b'X' | b'o' | b'O' | b'b' | b'B') {
                let radix = match b[1] {
                    b'x' | b'X' => 16,
                    b'o' | b'O' => 8,
                    _ => 2,
                };
                (false, &b[2..], radix)
            } else {
                match b[0] {
                    b'+' => (false, &b[1..], 10),
                    b'-' => (true, &b[1..], 10),
                    _ => (false, b, 10),
                }
            };
        match parse_mag(digits, radix) {
            Ok(m) => Ok(Some(Self::from_parts(negative, m))),
            Err(ParseError::Invalid) => Ok(None),
            Err(ParseError::TooBig) => Err(BigIntError::TooBig),
        }
    }

    /// BigInt::toString (6.1.6.2.21): digits in the radix, lowercase letters,
    /// "-" before a negative value. A radix outside 2..=36 is taken as 10 (the
    /// caller has already thrown its RangeError for those).
    ///
    /// Powers of two take bits straight out of the limbs (linear time). Other
    /// radixes split the number in halves by powers radix^(per*2^k) (divide and
    /// conquer), and print pieces under DC_PRINT_THRESHOLD limbs by chunked
    /// division by radix^per (10^9 for radix 10). Quadratic, never cubic.
    pub fn to_string_radix(&self, radix: u32) -> String {
        let radix = if (2..=36).contains(&radix) { radix } else { 10 };
        if self.mag.is_empty() {
            return "0".to_string();
        }
        let mut out: Vec<u8> = Vec::new();
        if self.negative {
            out.push(b'-');
        }
        if radix.is_power_of_two() {
            let k = u64::from(radix.trailing_zeros());
            let mask = u64::from(radix - 1);
            let n = (self.bit_length() + k - 1) / k;
            out.reserve(n as usize);
            for i in (0..n).rev() {
                let pos = i * k;
                let limb = (pos / 32) as usize;
                let lo = u64::from(self.mag.get(limb).copied().unwrap_or(0))
                    | (u64::from(self.mag.get(limb + 1).copied().unwrap_or(0)) << 32);
                out.push(digit_char((lo >> (pos % 32)) & mask));
            }
        } else {
            out.reserve((self.bit_length() as f64 / f64::from(radix).log2()) as usize + 2);
            // pows[k] = (radix^per)^(2^k), up to about half the number's size.
            let (pw, per) = radix_chunk(radix);
            let mut pows: Vec<Vec<u32>> = vec![vec![pw]];
            while let Some(last) = pows.last() {
                if last.len() * 4 > self.mag.len() + 1 {
                    break;
                }
                let sq = mul_mag(last, last);
                pows.push(sq);
            }
            write_digits_dc(&self.mag, radix, &pows, per, 0, &mut out);
        }
        String::from_utf8(out).unwrap_or_default()
    }

    /// BigInt::unaryMinus (6.1.6.2.1). -0n is 0n.
    pub fn neg(&self) -> Self {
        Self::from_parts(!self.negative, self.mag.clone())
    }

    fn add_signed(&self, o_negative: bool, o_mag: &[u32]) -> Self {
        if self.negative == o_negative {
            return Self::from_parts(self.negative, add_mag(&self.mag, o_mag));
        }
        match cmp_mag(&self.mag, o_mag) {
            Ordering::Equal => Self::zero(),
            Ordering::Greater => Self::from_parts(self.negative, sub_mag(&self.mag, o_mag)),
            Ordering::Less => Self::from_parts(o_negative, sub_mag(o_mag, &self.mag)),
        }
    }

    /// BigInt::add (6.1.6.2.7).
    pub fn add(&self, o: &Self) -> Result<Self, BigIntError> {
        self.add_signed(o.negative, &o.mag).checked()
    }

    /// BigInt::subtract (6.1.6.2.8).
    pub fn sub(&self, o: &Self) -> Result<Self, BigIntError> {
        self.add_signed(!o.negative, &o.mag).checked()
    }

    /// BigInt::multiply (6.1.6.2.4). A product of a and b has bit_length(a) +
    /// bit_length(b) or one fewer bits, so a product sure to be too big is
    /// refused before it is computed.
    pub fn mul(&self, o: &Self) -> Result<Self, BigIntError> {
        if self.is_zero() || o.is_zero() {
            return Ok(Self::zero());
        }
        if self.bit_length() + o.bit_length() - 1 > MAX_BITS {
            return Err(BigIntError::TooBig);
        }
        Self::from_parts(self.negative != o.negative, mul_mag(&self.mag, &o.mag)).checked()
    }

    /// BigInt::divide (6.1.6.2.5): the quotient truncated toward zero;
    /// division by 0n is an error.
    pub fn div(&self, o: &Self) -> Result<Self, BigIntError> {
        if o.is_zero() {
            return Err(BigIntError::DivisionByZero);
        }
        let (q, _) = divrem_mag(&self.mag, &o.mag);
        Ok(Self::from_parts(self.negative != o.negative, q))
    }

    /// BigInt::remainder (6.1.6.2.6): the remainder takes the dividend's sign;
    /// by 0n is an error.
    pub fn rem(&self, o: &Self) -> Result<Self, BigIntError> {
        if o.is_zero() {
            return Err(BigIntError::DivisionByZero);
        }
        let (_, r) = divrem_mag(&self.mag, &o.mag);
        Ok(Self::from_parts(self.negative, r))
    }

    /// BigInt::exponentiate (6.1.6.2.3): a negative exponent is an error
    /// (checked first, so 0n ** -1n is an error too); 0n ** 0n is 1n.
    ///
    /// 0n, 1n and -1n answer at once for any exponent. For |base| >= 2 the
    /// result has at least (bit_length(base) - 1) * e + 1 bits, so a result
    /// sure to be past MAX_BITS is refused before any work. Otherwise it is
    /// computed left to right (square, then multiply), so every intermediate
    /// value is a power of the base no larger than the result and the last
    /// multiplication's own check catches the rest. A power of two base is a
    /// shift.
    pub fn pow(&self, e: &Self) -> Result<Self, BigIntError> {
        if e.negative {
            return Err(BigIntError::NegativeExponent);
        }
        if e.is_zero() {
            return Ok(Self::one());
        }
        if self.is_zero() {
            return Ok(Self::zero());
        }
        let odd = e.mag.first().copied().unwrap_or(0) & 1 == 1;
        if self.mag == [1] {
            return Ok(Self::from_parts(self.negative && odd, vec![1]));
        }
        // |base| >= 2, so the result is at least 2^e.
        let ev = match e.mag_u64() {
            Some(v) if v < MAX_BITS => v,
            _ => return Err(BigIntError::TooBig),
        };
        let bl = self.bit_length(); // <= MAX_BITS + 1, so the products below fit u64
        if mag_is_power_of_two(&self.mag) {
            let shift = (bl - 1) * ev;
            if shift + 1 > MAX_BITS {
                return Err(BigIntError::TooBig);
            }
            return Ok(Self::from_parts(self.negative && odd, mag_shl(&[1], shift)));
        }
        if (bl - 1) * ev + 1 > MAX_BITS {
            return Err(BigIntError::TooBig);
        }
        let top = 63 - ev.leading_zeros(); // ev >= 1
        let mut r = self.clone();
        for i in (0..top).rev() {
            r = r.mul(&r)?;
            if (ev >> i) & 1 == 1 {
                r = r.mul(self)?;
            }
        }
        Ok(r)
    }

    /// x * 2^count for a count given by its magnitude.
    fn shift_left_mag(&self, count: &[u32]) -> Result<Self, BigIntError> {
        let count = trimmed(count);
        if self.is_zero() || count.is_empty() {
            return Ok(self.clone());
        }
        if count.len() > 2 {
            return Err(BigIntError::TooBig);
        }
        let c = u64::from(count[0]) | (u64::from(count.get(1).copied().unwrap_or(0)) << 32);
        if c > MAX_BITS || self.bit_length() + c > MAX_BITS {
            return Err(BigIntError::TooBig);
        }
        Ok(Self::from_parts(self.negative, mag_shl(&self.mag, c)))
    }

    /// floor(x / 2^count) for a count given by its magnitude: a count past the
    /// value's bits gives 0n, or -1n for a negative value.
    fn shift_right_mag(&self, count: &[u32]) -> Self {
        let count = trimmed(count);
        if self.is_zero() || count.is_empty() {
            return self.clone();
        }
        let c = if count.len() > 2 {
            u64::MAX
        } else {
            u64::from(count[0]) | (u64::from(count.get(1).copied().unwrap_or(0)) << 32)
        };
        let (q, lost) = mag_shr(&self.mag, c);
        if self.negative && lost {
            // floor of a negative quotient that lost bits is one further down.
            Self::from_parts(true, add_mag(&q, &[1]))
        } else {
            Self::from_parts(self.negative, q)
        }
    }

    /// BigInt::leftShift (6.1.6.2.9): x * 2^n; a negative n shifts right.
    /// 0n shifted any way is 0n; a nonzero value shifted left past MAX_BITS is
    /// TooBig, however large the count (even one that does not fit 64 bits).
    pub fn shl(&self, n: &Self) -> Result<Self, BigIntError> {
        if n.negative {
            Ok(self.shift_right_mag(&n.mag))
        } else {
            self.shift_left_mag(&n.mag)
        }
    }

    /// BigInt::signedRightShift (6.1.6.2.10) = leftShift(x, -n) = floor(x / 2^n).
    /// A huge right shift gives 0n or -1n, never TooBig.
    pub fn shr(&self, n: &Self) -> Result<Self, BigIntError> {
        if n.negative {
            self.shift_left_mag(&n.mag)
        } else {
            Ok(self.shift_right_mag(&n.mag))
        }
    }

    /// The low 32*len bits of the value's infinite two's complement form.
    fn to_twos(&self, len: usize) -> Vec<u32> {
        let mut v = self.mag.clone();
        v.resize(len.max(v.len()), 0);
        if self.negative {
            let mut carry = 1u64;
            for x in v.iter_mut() {
                let s = u64::from(!*x) + carry;
                *x = s as u32;
                carry = s >> 32;
            }
        }
        v
    }

    /// The value of a two's complement word string (its top bit is the sign).
    fn from_twos(mut v: Vec<u32>) -> Self {
        let negative = v.last().map_or(false, |&x| x >> 31 == 1);
        if negative {
            let mut carry = 1u64;
            for x in v.iter_mut() {
                let s = u64::from(!*x) + carry;
                *x = s as u32;
                carry = s >> 32;
            }
        }
        Self::from_parts(negative, v)
    }

    /// BigIntBitwiseOp (6.1.6.2.17): both operands as infinite two's
    /// complement strings, one word longer than the longer magnitude so the
    /// sign bit is past every value bit.
    fn bitwise(&self, o: &Self, f: impl Fn(u32, u32) -> u32) -> Self {
        let len = self.mag.len().max(o.mag.len()) + 1;
        let a = self.to_twos(len);
        let b = o.to_twos(len);
        Self::from_twos(a.iter().zip(b.iter()).map(|(&x, &y)| f(x, y)).collect())
    }

    /// BigInt::bitwiseAND (6.1.6.2.18).
    pub fn bitand(&self, o: &Self) -> Self {
        self.bitwise(o, |x, y| x & y)
    }

    /// BigInt::bitwiseOR (6.1.6.2.20).
    pub fn bitor(&self, o: &Self) -> Self {
        self.bitwise(o, |x, y| x | y)
    }

    /// BigInt::bitwiseXOR (6.1.6.2.19).
    pub fn bitxor(&self, o: &Self) -> Self {
        self.bitwise(o, |x, y| x ^ y)
    }

    /// BigInt::bitwiseNOT (6.1.6.2.2): -x - 1.
    ///
    /// The bitwise operations are not checked against MAX_BITS: their result
    /// lies in the two's complement range of their operands, so it never needs
    /// more than one bit past the operands (not(2^MAX_BITS - 1) is -2^MAX_BITS)
    /// and repeating them never grows a value further.
    pub fn not(&self) -> Self {
        if self.negative {
            Self::from_parts(false, sub_mag(&self.mag, &[1]))
        } else {
            Self::from_parts(true, add_mag(&self.mag, &[1]))
        }
    }

    /// BigInt.asUintN (21.2.2.2): self modulo 2^bits. The caller has applied
    /// ToIndex, so bits <= 2^53 - 1. A negative value with bits past its own
    /// length becomes a number of exactly `bits` bits, TooBig past MAX_BITS.
    pub fn as_uint_n(&self, bits: u64) -> Result<Self, BigIntError> {
        if bits == 0 || self.is_zero() {
            return Ok(Self::zero());
        }
        if !self.negative {
            return Ok(Self::from_parts(false, mag_low_bits(&self.mag, bits)));
        }
        if bits > MAX_BITS && bits > self.bit_length() {
            return Err(BigIntError::TooBig);
        }
        Self::from_parts(false, self.uint_n_negative(bits)).checked()
    }

    /// For a negative self and a bits bounded by the caller: 2^bits - (|self|
    /// mod 2^bits), or 0 when 2^bits divides self.
    fn uint_n_negative(&self, bits: u64) -> Vec<u32> {
        let m = mag_low_bits(&self.mag, bits);
        if m.is_empty() {
            return m;
        }
        sub_mag(&mag_shl(&[1], bits), &m)
    }

    /// BigInt.asIntN (21.2.2.1): mod = self modulo 2^bits; mod - 2^bits if
    /// mod >= 2^(bits-1), else mod. A value that already fits (bits past its
    /// bit length) comes back unchanged, so the result never grows past the
    /// input and this never fails; the Result is kept for a uniform API.
    pub fn as_int_n(&self, bits: u64) -> Result<Self, BigIntError> {
        if bits == 0 || self.is_zero() {
            return Ok(Self::zero());
        }
        if bits > self.bit_length() {
            return Ok(self.clone());
        }
        // bits <= bit_length: everything below is bounded by the input's size.
        let u = if self.negative { self.uint_n_negative(bits) } else { mag_low_bits(&self.mag, bits) };
        if mag_test_bit(&u, bits - 1) {
            Ok(Self::from_parts(true, sub_mag(&mag_shl(&[1], bits), &u)))
        } else {
            Ok(Self::from_parts(false, u))
        }
    }

    /// Compare with a Number exactly, as IsLessThan and IsLooselyEqual (7.2)
    /// do for a BigInt and a Number: None for NaN; -Infinity is below every
    /// BigInt and +Infinity above; otherwise the mathematical values compare,
    /// with no rounding of the BigInt to a Number.
    pub fn cmp_f64(&self, x: f64) -> Option<Ordering> {
        if x.is_nan() {
            return None;
        }
        if x == f64::INFINITY {
            return Some(Ordering::Less);
        }
        if x == f64::NEG_INFINITY {
            return Some(Ordering::Greater);
        }
        // floor(x) is an exact integral Number; compare with it, then x itself
        // lies strictly between floor(x) and floor(x) + 1 when it has a fraction.
        let f = x.floor();
        let fb = Self::from_f64(f)?;
        let c = self.cmp(&fb);
        if f == x {
            Some(c)
        } else if c == Ordering::Greater {
            Some(Ordering::Greater)
        } else {
            Some(Ordering::Less)
        }
    }
}

/// BigInt::lessThan and BigInt::equal (6.1.6.2.12, 6.1.6.2.13) as a total order.
impl Ord for BigInt {
    fn cmp(&self, o: &Self) -> Ordering {
        match (self.negative, o.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => cmp_mag(&self.mag, &o.mag),
            (true, true) => cmp_mag(&o.mag, &self.mag),
        }
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::{Equal, Greater, Less};

    /// Decimal with an optional sign (test helper).
    fn d(s: &str) -> BigInt {
        BigInt::from_js_string(s).expect("decimal")
    }

    /// Signed hex (test helper).
    fn hx(s: &str) -> BigInt {
        let (neg, digits) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s),
        };
        let v = BigInt::from_digits(digits, 16).expect("hex");
        if neg {
            v.neg()
        } else {
            v
        }
    }

    fn pow2(k: u64) -> BigInt {
        BigInt::from_u64(1).shl(&BigInt::from_u64(k)).unwrap()
    }

    #[test]
    fn string_to_bigint_7_1_14() {
        assert_eq!(BigInt::from_js_string(""), Some(BigInt::zero()));
        assert_eq!(BigInt::from_js_string(" \t\n\r\u{B}\u{C}"), Some(BigInt::zero()));
        assert_eq!(BigInt::from_js_string("  12  "), Some(BigInt::from_i64(12)));
        assert_eq!(BigInt::from_js_string("\u{FEFF}5\u{2029}"), Some(BigInt::from_i64(5)));
        assert_eq!(BigInt::from_js_string("\u{3000}\u{A0}\u{1680}7\u{2028}\u{205F}"), Some(BigInt::from_i64(7)));
        assert_eq!(BigInt::from_js_string("\u{85}5"), None); // NEL is not JS white space
        assert_eq!(BigInt::from_js_string("\u{200B}5"), None); // ZWSP is not Zs
        assert_eq!(BigInt::from_js_string("-0"), Some(BigInt::zero()));
        assert!(!BigInt::from_js_string("-0").unwrap().is_negative());
        assert_eq!(BigInt::from_js_string("+0"), Some(BigInt::zero()));
        assert_eq!(BigInt::from_js_string("-123"), Some(BigInt::from_i64(-123)));
        assert_eq!(BigInt::from_js_string("+123"), Some(BigInt::from_i64(123)));
        assert_eq!(BigInt::from_js_string("000123"), Some(BigInt::from_i64(123)));
        assert_eq!(BigInt::from_js_string("0x1F"), Some(BigInt::from_i64(31)));
        assert_eq!(BigInt::from_js_string("0XfF"), Some(BigInt::from_i64(255)));
        assert_eq!(BigInt::from_js_string("0o17"), Some(BigInt::from_i64(15)));
        assert_eq!(BigInt::from_js_string("0O17"), Some(BigInt::from_i64(15)));
        assert_eq!(BigInt::from_js_string("0b101"), Some(BigInt::from_i64(5)));
        assert_eq!(BigInt::from_js_string("0B11"), Some(BigInt::from_i64(3)));
        for bad in [
            "0x",
            "0o",
            "0b",
            "-0x1",
            "+0x1",
            "0b102",
            "0o8",
            "0xg",
            "1n",
            "1.0",
            "1.",
            ".5",
            "1e3",
            "Infinity",
            "-Infinity",
            "NaN",
            "+",
            "-",
            "--1",
            "+-1",
            "1_000",
            "0x1_0",
            "1 2",
            "١٢",
            "\u{0}1",
            "12\u{0}",
            "0x\u{FEFF}1",
        ] {
            assert_eq!(BigInt::from_js_string(bad), None, "{bad:?}");
        }
        // Too big is told apart from malformed.
        let big = "1".repeat(400_000);
        assert_eq!(BigInt::from_js_string_checked(&big), Err(BigIntError::TooBig));
        assert_eq!(BigInt::from_js_string(&big), None);
        let malformed_big = format!("{big}x");
        assert_eq!(BigInt::from_js_string_checked(&malformed_big), Ok(None));
        // Leading zeros do not count toward the size.
        let zeros = format!("{}1", "0".repeat(2_000_000));
        assert_eq!(BigInt::from_js_string(&zeros), Some(BigInt::from_i64(1)));
        // Exactly at the limit, and one past it.
        let at = format!("0x{}", "f".repeat((MAX_BITS / 4) as usize));
        assert_eq!(BigInt::from_js_string(&at).map(|v| v.bit_length()), Some(MAX_BITS));
        let past = format!("0x1{}", "0".repeat((MAX_BITS / 4) as usize));
        assert_eq!(BigInt::from_js_string_checked(&past), Err(BigIntError::TooBig));
    }

    #[test]
    fn from_digits_rules() {
        assert_eq!(BigInt::from_digits("zz", 36), Some(BigInt::from_i64(35 * 36 + 35)));
        assert_eq!(BigInt::from_digits("ZZ", 36), Some(BigInt::from_i64(35 * 36 + 35)));
        assert_eq!(BigInt::from_digits("777", 8), Some(BigInt::from_i64(511)));
        assert_eq!(BigInt::from_digits("", 10), None);
        assert_eq!(BigInt::from_digits("-1", 10), None);
        assert_eq!(BigInt::from_digits("1_0", 10), None);
        assert_eq!(BigInt::from_digits("12", 2), None);
        assert_eq!(BigInt::from_digits("1", 1), None);
        assert_eq!(BigInt::from_digits("1", 37), None);
        assert_eq!(BigInt::from_digits("1", 0), None);
        assert_eq!(BigInt::from_digits("0000", 10), Some(BigInt::zero()));
    }

    #[test]
    fn number_conversions() {
        // NumberToBigInt (21.2.1.1.1)
        assert_eq!(BigInt::from_f64(-0.0), Some(BigInt::zero()));
        assert!(!BigInt::from_f64(-0.0).unwrap().is_negative());
        assert_eq!(BigInt::from_f64(f64::NAN), None);
        assert_eq!(BigInt::from_f64(f64::INFINITY), None);
        assert_eq!(BigInt::from_f64(f64::NEG_INFINITY), None);
        assert_eq!(BigInt::from_f64(0.5), None);
        assert_eq!(BigInt::from_f64(5e-324), None); // subnormal
        assert_eq!(BigInt::from_f64(-3.0), Some(BigInt::from_i64(-3)));
        assert_eq!(BigInt::from_f64(9007199254740992.0), Some(pow2(53)));
        assert_eq!(BigInt::from_f64(f64::MAX).map(|v| v.bit_length()), Some(1024));
        // Number(bigint): ties to even around 2^53
        let p53 = pow2(53);
        let one = BigInt::from_i64(1);
        assert_eq!(p53.add(&one).unwrap().to_f64(), 9007199254740992.0);
        assert_eq!(p53.add(&BigInt::from_i64(3)).unwrap().to_f64(), 9007199254740996.0);
        assert_eq!(p53.sub(&one).unwrap().to_f64(), 9007199254740991.0);
        // Past 64 bits, the sticky bit decides a tie that is not quite a tie.
        let t = pow2(100).add(&pow2(47)).unwrap(); // exactly halfway: down to even
        assert_eq!(t.to_f64(), 2f64.powi(100));
        let t1 = t.add(&one).unwrap(); // a hair above halfway: up
        assert_eq!(t1.to_f64(), 2f64.powi(100) + 2f64.powi(48));
        // The top of the double range.
        let top = pow2(1024).sub(&pow2(970)).unwrap(); // halfway to 2^1024: ties to even = Infinity
        assert_eq!(top.to_f64(), f64::INFINITY);
        assert_eq!(top.neg().to_f64(), f64::NEG_INFINITY);
        assert_eq!(top.sub(&one).unwrap().to_f64(), f64::MAX);
        assert_eq!(pow2(1024).to_f64(), f64::INFINITY);
        assert_eq!(pow2(1023).to_f64(), 2f64.powi(1023));
        assert_eq!(BigInt::zero().to_f64(), 0.0);
        assert!(BigInt::zero().to_f64().is_sign_positive());
        // ToBigInt64 / ToBigUint64
        assert_eq!(BigInt::from_i64(-1).to_u64_wrapping(), u64::MAX);
        assert_eq!(BigInt::from_i64(-1).to_i64_wrapping(), -1);
        assert_eq!(pow2(63).to_i64_wrapping(), i64::MIN);
        assert_eq!(pow2(64).to_u64_wrapping(), 0);
        assert_eq!(pow2(64).neg().sub(&one).unwrap().to_i64_wrapping(), -1);
        assert_eq!(BigInt::from_i64(i64::MIN).to_i64_wrapping(), i64::MIN);
        assert_eq!(BigInt::from_u64(u64::MAX).to_u64_wrapping(), u64::MAX);
    }

    #[test]
    fn compare_with_number() {
        let x = pow2(53).add(&BigInt::from_i64(1)).unwrap();
        // 2^53 + 1 rounds to 2^53 as a Number, but the comparison is exact.
        assert_eq!(x.cmp_f64(9007199254740992.0), Some(Greater));
        assert_eq!(x.neg().cmp_f64(-9007199254740992.0), Some(Less));
        assert_eq!(BigInt::from_i64(1).cmp_f64(0.5), Some(Greater));
        assert_eq!(BigInt::from_i64(0).cmp_f64(0.5), Some(Less));
        assert_eq!(BigInt::from_i64(0).cmp_f64(-0.5), Some(Greater));
        assert_eq!(BigInt::from_i64(-1).cmp_f64(-0.5), Some(Less));
        assert_eq!(BigInt::from_i64(0).cmp_f64(-0.0), Some(Equal));
        assert_eq!(BigInt::from_i64(0).cmp_f64(5e-324), Some(Less));
        assert_eq!(BigInt::from_i64(0).cmp_f64(-5e-324), Some(Greater));
        assert_eq!(BigInt::from_i64(0).cmp_f64(f64::NAN), None);
        assert_eq!(pow2(5000).cmp_f64(f64::INFINITY), Some(Less));
        assert_eq!(pow2(5000).neg().cmp_f64(f64::NEG_INFINITY), Some(Greater));
        assert_eq!(pow2(5000).cmp_f64(f64::MAX), Some(Greater));
        assert_eq!(pow2(1023).cmp_f64(2f64.powi(1023)), Some(Equal));
    }

    #[test]
    fn exponentiate_6_1_6_2_3() {
        let huge = d("10000000000");
        let two = BigInt::from_i64(2);
        let t = std::time::Instant::now();
        assert_eq!(two.pow(&huge), Err(BigIntError::TooBig));
        assert_eq!(d("3").pow(&huge), Err(BigIntError::TooBig));
        assert_eq!(d("3").pow(&d("2000000")), Err(BigIntError::TooBig));
        assert_eq!(pow2(1000).pow(&d("2000")), Err(BigIntError::TooBig));
        assert_eq!(d("-12345").pow(&pow2(100)), Err(BigIntError::TooBig));
        assert!(t.elapsed().as_millis() < 200, "TooBig must be found before the work");
        let very_huge = pow2(200);
        assert_eq!(BigInt::from_i64(1).pow(&very_huge), Ok(BigInt::from_i64(1)));
        assert_eq!(BigInt::from_i64(-1).pow(&very_huge), Ok(BigInt::from_i64(1)));
        assert_eq!(BigInt::from_i64(-1).pow(&very_huge.add(&BigInt::from_i64(1)).unwrap()), Ok(BigInt::from_i64(-1)));
        assert_eq!(BigInt::zero().pow(&very_huge), Ok(BigInt::zero()));
        assert_eq!(BigInt::zero().pow(&BigInt::zero()), Ok(BigInt::from_i64(1)));
        assert_eq!(d("5").pow(&BigInt::zero()), Ok(BigInt::from_i64(1)));
        assert_eq!(BigInt::zero().pow(&BigInt::from_i64(-1)), Err(BigIntError::NegativeExponent));
        assert_eq!(d("2").pow(&BigInt::from_i64(-1)), Err(BigIntError::NegativeExponent));
        assert_eq!(d("-2").pow(&d("3")), Ok(d("-8")));
        assert_eq!(d("-2").pow(&d("4")), Ok(d("16")));
        // Right at the limit: 2^(MAX_BITS-1) fits, 2^MAX_BITS does not.
        assert_eq!(two.pow(&BigInt::from_u64(MAX_BITS - 1)).map(|v| v.bit_length()), Ok(MAX_BITS));
        assert_eq!(two.pow(&BigInt::from_u64(MAX_BITS)), Err(BigIntError::TooBig));
        assert_eq!(d("-4").pow(&BigInt::from_u64(MAX_BITS / 2 - 1)).map(|v| v.is_negative()), Ok(true));
        // 3^661000 has about 1,047,668 bits: allowed (2 bits per factor would refuse it);
        // 3^662000 is past the limit.
        let r = d("3").pow(&d("661000")).unwrap();
        assert!(r.bit_length() <= MAX_BITS && r.bit_length() > 1_047_000, "{}", r.bit_length());
        // 3^661000 mod 7: 3 has order 6 mod 7 and 661000 mod 6 = 4, so 3^4 mod 7 = 4.
        assert_eq!(r.rem(&d("7")), Ok(d("4")));
        assert_eq!(d("3").pow(&d("662000")), Err(BigIntError::TooBig));
    }

    #[test]
    fn shifts_6_1_6_2_9_and_10() {
        let huge = pow2(100);
        let one = BigInt::from_i64(1);
        assert_eq!(one.shl(&huge), Err(BigIntError::TooBig));
        assert_eq!(BigInt::zero().shl(&huge), Ok(BigInt::zero()));
        assert_eq!(d("5").shr(&huge), Ok(BigInt::zero()));
        assert_eq!(d("-5").shr(&huge), Ok(d("-1")));
        assert_eq!(one.shl(&huge.neg()), Ok(BigInt::zero()));
        assert_eq!(d("-1").shl(&huge.neg()), Ok(d("-1")));
        assert_eq!(one.shr(&huge.neg()), Err(BigIntError::TooBig));
        assert_eq!(d("-7").shr(&d("1")), Ok(d("-4"))); // floor
        assert_eq!(d("-8").shr(&d("1")), Ok(d("-4")));
        assert_eq!(d("-8").shr(&d("3")), Ok(d("-1")));
        assert_eq!(d("-9").shr(&d("3")), Ok(d("-2")));
        assert_eq!(d("7").shr(&d("1")), Ok(d("3")));
        assert_eq!(d("3").shl(&d("-1")), Ok(d("1")));
        assert_eq!(d("-3").shl(&d("-1")), Ok(d("-2")));
        assert_eq!(d("-3").shl(&d("2")), Ok(d("-12")));
        assert_eq!(d("12345").shl(&BigInt::zero()), Ok(d("12345")));
        assert_eq!(one.shl(&BigInt::from_u64(MAX_BITS - 1)).map(|v| v.bit_length()), Ok(MAX_BITS));
        assert_eq!(one.shl(&BigInt::from_u64(MAX_BITS)), Err(BigIntError::TooBig));
        assert_eq!(one.shl(&BigInt::from_u64(u64::MAX)), Err(BigIntError::TooBig));
        assert_eq!(d("-1").shr(&BigInt::from_u64(u64::MAX)), Ok(d("-1")));
    }

    #[test]
    fn division_6_1_6_2_5_and_6() {
        assert_eq!(d("7").div(&BigInt::zero()), Err(BigIntError::DivisionByZero));
        assert_eq!(d("7").rem(&BigInt::zero()), Err(BigIntError::DivisionByZero));
        assert_eq!(BigInt::zero().div(&BigInt::zero()), Err(BigIntError::DivisionByZero));
        assert_eq!(d("-7").div(&d("2")), Ok(d("-3")));
        assert_eq!(d("-7").rem(&d("2")), Ok(d("-1")));
        assert_eq!(d("7").div(&d("-2")), Ok(d("-3")));
        assert_eq!(d("7").rem(&d("-2")), Ok(d("1")));
        assert_eq!(d("-7").div(&d("-2")), Ok(d("3")));
        assert_eq!(d("-7").rem(&d("-2")), Ok(d("-1")));
        assert_eq!(d("-6").rem(&d("3")), Ok(BigInt::zero()));
        assert!(!d("-6").rem(&d("3")).unwrap().is_negative());
        assert_eq!(d("-1").div(&d("2")), Ok(BigInt::zero()));
        assert!(!d("-1").div(&d("2")).unwrap().is_negative());
        // Divisor longer than the dividend.
        let small = d("123456789");
        let long = pow2(300).add(&d("5")).unwrap();
        assert_eq!(small.div(&long), Ok(BigInt::zero()));
        assert_eq!(small.neg().rem(&long), Ok(small.neg()));
    }

    #[test]
    fn bitwise_and_as_n() {
        assert_eq!(d("-1").bitand(&d("255")), d("255"));
        assert_eq!(d("-256").bitor(&d("255")), d("-1"));
        assert_eq!(d("-1").bitxor(&d("-1")), BigInt::zero());
        assert_eq!(d("5").not(), d("-6"));
        assert_eq!(d("-6").not(), d("5"));
        assert_eq!(BigInt::zero().not(), d("-1"));
        assert_eq!(d("-1").not(), BigInt::zero());
        // asIntN / asUintN (21.2.2.1, 21.2.2.2)
        assert_eq!(pow2(63).as_int_n(64), Ok(BigInt::from_i64(i64::MIN)));
        assert_eq!(d("255").as_int_n(8), Ok(d("-1")));
        assert_eq!(d("128").as_int_n(8), Ok(d("-128")));
        assert_eq!(d("-128").as_int_n(8), Ok(d("-128")));
        assert_eq!(d("-129").as_int_n(8), Ok(d("127")));
        assert_eq!(d("-1").as_int_n(1), Ok(d("-1")));
        assert_eq!(d("1").as_int_n(1), Ok(d("-1")));
        assert_eq!(d("12345").as_int_n(0), Ok(BigInt::zero()));
        assert_eq!(d("-1").as_uint_n(64), Ok(BigInt::from_u64(u64::MAX)));
        assert_eq!(d("-1").as_uint_n(0), Ok(BigInt::zero()));
        assert_eq!(d("5").as_uint_n((1 << 53) - 1), Ok(d("5")));
        assert_eq!(d("-5").as_int_n((1 << 53) - 1), Ok(d("-5")));
        assert_eq!(d("-1").as_uint_n((1 << 53) - 1), Err(BigIntError::TooBig));
        assert_eq!(d("-1").as_uint_n(MAX_BITS).map(|v| v.bit_length()), Ok(MAX_BITS));
        assert_eq!(d("-1").as_uint_n(MAX_BITS + 1), Err(BigIntError::TooBig));
        assert_eq!(pow2(64).neg().as_uint_n(64), Ok(BigInt::zero()));
        // The one value one bit past MAX_BITS the bitwise ops can make, and what the others do with it.
        let max = pow2(MAX_BITS - 1).sub(&d("1")).unwrap().add(&pow2(MAX_BITS - 1)).unwrap(); // 2^MAX - 1
        assert_eq!(max.bit_length(), MAX_BITS);
        let m = max.not();
        assert_eq!(m.bit_length(), MAX_BITS + 1);
        assert_eq!(m.not(), max);
        assert_eq!(m.bitand(&m), m);
        assert_eq!(m.as_int_n(MAX_BITS + 1), Ok(m.clone()));
        assert_eq!(m.as_int_n(8), Ok(BigInt::zero()));
        assert_eq!(m.add(&m), Err(BigIntError::TooBig));
        assert_eq!(m.add(&d("1")).map(|v| v.bit_length()), Ok(MAX_BITS));
        assert_eq!(m.shr(&d("1")).map(|v| v.bit_length()), Ok(MAX_BITS));
        assert_eq!(m.to_f64(), f64::NEG_INFINITY);
        assert_eq!(max.add(&max), Err(BigIntError::TooBig));
        assert_eq!(max.mul(&d("2")), Err(BigIntError::TooBig));
    }

    #[test]
    fn to_string_hand_cases() {
        assert_eq!(BigInt::zero().to_string_radix(10), "0");
        assert_eq!(BigInt::zero().to_string_radix(2), "0");
        assert_eq!(d("-255").to_string_radix(16), "-ff");
        assert_eq!(d("35").to_string_radix(36), "z");
        assert_eq!(d("1000000000").to_string_radix(10), "1000000000");
        assert_eq!(d("-1000000000000000000").to_string_radix(10), "-1000000000000000000");
        assert_eq!(d("8").to_string_radix(8), "10");
        assert_eq!(d("123").to_string_radix(1), "123"); // out of range: radix 10
        assert_eq!(d("123").to_string_radix(99), "123");
        assert_eq!(BigInt::from_i64(i64::MIN).to_string_radix(10), "-9223372036854775808");
        assert_eq!(BigInt::from_u64(u64::MAX).to_string_radix(32), "fvvvvvvvvvvvv");
    }

    #[test]
    fn karatsuba_matches_schoolbook() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for &(la, lb) in &[(32, 32), (33, 32), (64, 40), (100, 99), (200, 150), (1000, 40), (300, 31), (517, 260)] {
            let a: Vec<u32> = (0..la).map(|_| rng.limb()).collect();
            let b: Vec<u32> = (0..lb).map(|_| rng.limb()).collect();
            let mut want = vec![0u32; la + lb];
            schoolbook_add(&mut want, &a, &b);
            trim(&mut want);
            assert_eq!(mul_mag(&a, &b), want, "{la}x{lb}");
            // A square whose low half is zero.
            let mut z = a.clone();
            for x in z.iter_mut().take(la / 2) {
                *x = 0;
            }
            let mut want = vec![0u32; 2 * la];
            schoolbook_add(&mut want, &z, &z);
            trim(&mut want);
            assert_eq!(mul_mag(&z, &z), want, "zero half {la}");
        }
    }

    #[test]
    fn divide_and_conquer_printing_matches_chunked() {
        let mut rng = Rng(0x5851_f42d_4c95_7f2d);
        let mut vals: Vec<BigInt> = Vec::new();
        for &limbs in &[47usize, 48, 49, 96, 97, 200, 513, 1500] {
            vals.push(BigInt::from_parts(false, (0..limbs).map(|_| rng.limb()).collect()));
        }
        // Powers of ten and their neighbours: long runs of zero digits in the low halves.
        let ten = BigInt::from_i64(10);
        for e in [450u64, 900, 4000, 9000] {
            let p = ten.pow(&BigInt::from_u64(e)).unwrap();
            vals.push(p.sub(&BigInt::from_i64(1)).unwrap());
            vals.push(p.add(&BigInt::from_i64(1)).unwrap());
            vals.push(p.mul(&BigInt::from_i64(123_456_789)).unwrap());
            vals.push(p);
        }
        for v in &vals {
            for radix in [3u32, 7, 10, 36] {
                let mut want = Vec::new();
                write_digits_chunked(&v.mag, radix, 0, &mut want);
                let got = v.to_string_radix(radix);
                assert_eq!(got.as_bytes(), &want[..], "radix {radix}, {} limbs", v.mag.len());
                assert_eq!(BigInt::from_digits(&got, radix).as_ref(), Some(v));
                let n = v.neg().to_string_radix(radix);
                assert_eq!(n.strip_prefix('-'), Some(got.as_str()));
            }
        }
        assert_eq!(ten.pow(&BigInt::from_u64(4000)).unwrap().to_string_radix(10), format!("1{}", "0".repeat(4000)));
    }

    /// A tiny xorshift64 generator (Marsaglia's shifts 13, 7, 17), for tests only.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }
        fn below(&mut self, n: u64) -> u64 {
            if n == 0 {
                0
            } else {
                self.next() % n
            }
        }
        fn limb(&mut self) -> u32 {
            match self.below(8) {
                0 => 0,
                1 => u32::MAX,
                2 => 0x8000_0000,
                3 => 1,
                _ => self.next() as u32,
            }
        }
        fn bigint(&mut self, max_bits: u64) -> BigInt {
            let bits = match self.below(4) {
                0 => self.below(9),
                1 => self.below(130),
                _ => self.below(max_bits + 1),
            };
            let limbs = ((bits + 31) / 32) as usize;
            let mut mag: Vec<u32> = (0..limbs).map(|_| self.limb()).collect();
            if let Some(top) = mag.last_mut() {
                let r = (bits % 32) as u32;
                if r != 0 {
                    *top &= (1u32 << r) - 1;
                }
            }
            BigInt::from_parts(self.below(2) == 1, mag)
        }
    }

    #[test]
    fn differential_cases_from_python() {
        let data = include_str!("../tests_data/bigint_cases.txt");
        let mut checked = 0usize;
        for (no, line) in data.lines().enumerate() {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.is_empty() {
                continue;
            }
            let ctx = format!("line {}: {}", no + 1, &line[..line.len().min(120)]);
            match f[0] {
                "add" => assert_eq!(hx(f[1]).add(&hx(f[2])), Ok(hx(f[3])), "{ctx}"),
                "sub" => assert_eq!(hx(f[1]).sub(&hx(f[2])), Ok(hx(f[3])), "{ctx}"),
                "mul" => assert_eq!(hx(f[1]).mul(&hx(f[2])), Ok(hx(f[3])), "{ctx}"),
                "divrem" => {
                    assert_eq!(hx(f[1]).div(&hx(f[2])), Ok(hx(f[3])), "{ctx}");
                    assert_eq!(hx(f[1]).rem(&hx(f[2])), Ok(hx(f[4])), "{ctx}");
                }
                "pow" => assert_eq!(hx(f[1]).pow(&hx(f[2])), Ok(hx(f[3])), "{ctx}"),
                "shl" => assert_eq!(hx(f[1]).shl(&hx(f[2])), Ok(hx(f[3])), "{ctx}"),
                "shr" => assert_eq!(hx(f[1]).shr(&hx(f[2])), Ok(hx(f[3])), "{ctx}"),
                "and" => assert_eq!(hx(f[1]).bitand(&hx(f[2])), hx(f[3]), "{ctx}"),
                "or" => assert_eq!(hx(f[1]).bitor(&hx(f[2])), hx(f[3]), "{ctx}"),
                "xor" => assert_eq!(hx(f[1]).bitxor(&hx(f[2])), hx(f[3]), "{ctx}"),
                "not" => assert_eq!(hx(f[1]).not(), hx(f[2]), "{ctx}"),
                "asintn" => assert_eq!(hx(f[2]).as_int_n(f[1].parse().unwrap()), Ok(hx(f[3])), "{ctx}"),
                "asuintn" => assert_eq!(hx(f[2]).as_uint_n(f[1].parse().unwrap()), Ok(hx(f[3])), "{ctx}"),
                "wrap" => {
                    assert_eq!(hx(f[1]).to_u64_wrapping(), f[2].parse::<u64>().unwrap(), "{ctx}");
                    assert_eq!(hx(f[1]).to_i64_wrapping(), f[3].parse::<i64>().unwrap(), "{ctx}");
                }
                "str" => {
                    let radix: u32 = f[1].parse().unwrap();
                    let v = hx(f[2]);
                    assert_eq!(v.to_string_radix(radix), f[3], "{ctx}");
                    let (neg, digits) = match f[3].strip_prefix('-') {
                        Some(r) => (true, r),
                        None => (false, f[3]),
                    };
                    let back = BigInt::from_digits(digits, radix).unwrap();
                    assert_eq!(if neg { back.neg() } else { back }, v, "{ctx}");
                    if radix == 10 {
                        assert_eq!(BigInt::from_js_string(f[3]), Some(v), "{ctx}");
                    }
                }
                "tof" => {
                    let want = u64::from_str_radix(f[2], 16).unwrap();
                    assert_eq!(hx(f[1]).to_f64().to_bits(), want, "{ctx}");
                }
                "fromf" => {
                    let x = f64::from_bits(u64::from_str_radix(f[1], 16).unwrap());
                    let want = if f[2] == "none" { None } else { Some(hx(f[2])) };
                    assert_eq!(BigInt::from_f64(x), want, "{ctx}");
                }
                "cmpf" => {
                    let x = f64::from_bits(u64::from_str_radix(f[2], 16).unwrap());
                    let want = match f[3] {
                        "lt" => Some(Less),
                        "eq" => Some(Equal),
                        "gt" => Some(Greater),
                        _ => None,
                    };
                    assert_eq!(hx(f[1]).cmp_f64(x), want, "{ctx}");
                }
                other => panic!("unknown case kind {other} ({ctx})"),
            }
            checked += 1;
        }
        assert!(checked > 1000, "only {checked} cases");
        eprintln!("differential: {checked} cases checked");
    }

    fn fuzz_rounds() -> u64 {
        std::env::var("PHAI_FUZZ_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000)
    }

    #[test]
    fn fuzz_parsers_never_panic() {
        let rounds = fuzz_rounds();
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        let alphabet: &[&str] = &[
            "0", "1", "7", "9", "a", "f", "z", "Z", "x", "X", "o", "b", "B", "n", "_", ".", "e", "+", "-", " ", "\t",
            "\n", "\u{A0}", "\u{FEFF}", "\u{2028}", "\u{3000}", "\u{85}", "\u{200B}", "ก", "١", "\u{0}", "0x", "0o",
            "0b", "Infinity",
        ];
        for _ in 0..rounds {
            let len = rng.below(24) as usize;
            let mut s = String::new();
            for _ in 0..len {
                s.push_str(alphabet[rng.below(alphabet.len() as u64) as usize]);
            }
            if let Some(v) = BigInt::from_js_string(&s) {
                // Whatever parsed must print and parse back to itself.
                assert_eq!(BigInt::from_js_string(&v.to_string_radix(10)), Some(v.clone()), "{s:?}");
            }
            let radix = rng.below(40) as u32;
            if let Some(v) = BigInt::from_digits(&s, radix) {
                assert!(!v.is_negative());
                assert_eq!(BigInt::from_digits(&v.to_string_radix(radix), radix), Some(v), "{s:?} {radix}");
            }
            // Raw bytes, made into text the lossy way.
            let bytes: Vec<u8> = (0..rng.below(16)).map(|_| rng.next() as u8).collect();
            let t = String::from_utf8_lossy(&bytes);
            let _ = BigInt::from_js_string(&t);
            let _ = BigInt::from_digits(&t, radix);
        }
        eprintln!("fuzz parsers: {rounds} rounds");
    }

    #[test]
    fn fuzz_ops_never_panic_and_agree() {
        let rounds = fuzz_rounds();
        let mut rng = Rng(0xd1b5_4a32_d192_ed03);
        let one = BigInt::from_i64(1);
        for round in 0..rounds {
            let a = rng.bigint(700);
            let b = rng.bigint(700);
            // add / sub
            let s = a.add(&b).unwrap();
            assert_eq!(s.sub(&b).unwrap(), a);
            assert_eq!(a.sub(&b).unwrap(), b.sub(&a).unwrap().neg());
            assert_eq!(a.cmp(&b), a.sub(&b).unwrap().cmp(&BigInt::zero()));
            // div / rem: a = q*b + r, |r| < |b|, r has a's sign (or is 0)
            match (a.div(&b), a.rem(&b)) {
                (Ok(q), Ok(r)) => {
                    assert_eq!(q.mul(&b).unwrap().add(&r).unwrap(), a);
                    assert_eq!(cmp_mag(&r.mag, &b.mag), Less);
                    assert!(r.is_zero() || r.is_negative() == a.is_negative());
                }
                (Err(BigIntError::DivisionByZero), Err(BigIntError::DivisionByZero)) => assert!(b.is_zero()),
                other => panic!("div/rem {other:?}"),
            }
            // mul is commutative and agrees with shifts for powers of two
            assert_eq!(a.mul(&b).unwrap(), b.mul(&a).unwrap());
            let k = BigInt::from_u64(rng.below(100));
            assert_eq!(a.shl(&k).unwrap(), a.mul(&one.shl(&k).unwrap()).unwrap());
            assert_eq!(a.shl(&k).unwrap().shr(&k).unwrap(), a);
            assert_eq!(a.shr(&k).unwrap(), a.shl(&k.neg()).unwrap());
            // bitwise identities
            let and = a.bitand(&b);
            let or = a.bitor(&b);
            assert_eq!(and.add(&or).unwrap(), a.add(&b).unwrap());
            assert_eq!(a.bitxor(&b), or.sub(&and).unwrap());
            assert_eq!(a.not().not(), a);
            assert_eq!(a.not(), a.neg().sub(&one).unwrap());
            // wrapping conversions agree with asIntN / asUintN
            assert_eq!(a.as_int_n(64).unwrap(), BigInt::from_i64(a.to_i64_wrapping()));
            assert_eq!(a.as_uint_n(64).unwrap(), BigInt::from_u64(a.to_u64_wrapping()));
            let bits = rng.below(800);
            let u = a.as_uint_n(bits).unwrap();
            assert!(!u.is_negative() && u.bit_length() <= bits);
            let i = a.as_int_n(bits).unwrap();
            assert!(i.bit_length() <= a.bit_length());
            // Number round trips
            let f = a.to_f64();
            if a.bit_length() <= 53 {
                assert_eq!(BigInt::from_f64(f), Some(a.clone()));
                assert_eq!(a.cmp_f64(f), Some(Equal));
            } else if f.is_finite() {
                assert_eq!(a.cmp_f64(f) == Some(Equal), BigInt::from_f64(f).as_ref() == Some(&a));
            }
            // strings
            let radix = 2 + rng.below(35) as u32;
            let text = a.to_string_radix(radix);
            let (neg, digits) = match text.strip_prefix('-') {
                Some(r) => (true, r),
                None => (false, text.as_str()),
            };
            let back = BigInt::from_digits(digits, radix).unwrap();
            assert_eq!(if neg { back.neg() } else { back }, a);
            // small powers against repeated multiplication
            let e = rng.below(6);
            let mut want = one.clone();
            for _ in 0..e {
                want = want.mul(&a).unwrap();
            }
            assert_eq!(a.pow(&BigInt::from_u64(e)), Ok(want));
            // odd shapes: huge counts and exponents must answer at once without panicking
            let huge = rng.bigint(300).shl(&BigInt::from_u64(64)).unwrap();
            let _ = a.shl(&huge);
            let _ = a.shr(&huge);
            let _ = a.pow(&huge);
            let _ = a.as_uint_n(rng.next() >> 11);
            let _ = a.as_int_n(rng.next() >> 11);
            let _ = a.cmp_f64(f64::from_bits(rng.next()));
            let _ = BigInt::from_f64(f64::from_bits(rng.next()));
            // now and then, values near the limit
            if round % 2000 == 7 && !a.is_zero() {
                let big = a.shl(&BigInt::from_u64(MAX_BITS - a.bit_length())).unwrap();
                assert_eq!(big.bit_length(), MAX_BITS);
                assert_eq!(big.add(&big), Err(BigIntError::TooBig));
                let _ = big.mul(&b);
                assert_eq!(big.shl(&one), Err(BigIntError::TooBig));
                let _ = big.not().bitxor(&b);
                let _ = big.div(&b);
                let _ = big.as_uint_n(MAX_BITS + 1);
            }
        }
        eprintln!("fuzz ops: {rounds} rounds");
    }

    fn decimal_digits(n: usize, seed: u64) -> String {
        let mut rng = Rng(seed);
        let mut s = String::with_capacity(n);
        s.push(char::from(b'1' + rng.below(9) as u8));
        while s.len() < n {
            s.push(char::from(b'0' + rng.below(10) as u8));
        }
        s
    }

    #[test]
    fn big_decimal_round_trip() {
        // 100,000 digits; PHAI_BIG_DIGITS changes it.
        let n = std::env::var("PHAI_BIG_DIGITS").ok().and_then(|v| v.parse().ok()).unwrap_or(100_000);
        let s = decimal_digits(n, 0x1234_5678_9abc_def1);
        let t = std::time::Instant::now();
        let v = BigInt::from_js_string(&s).unwrap();
        let parsed = t.elapsed();
        let back = v.to_string_radix(10);
        let total = t.elapsed();
        assert_eq!(back, s);
        // Hex both ways is linear.
        let h = v.to_string_radix(16);
        assert_eq!(BigInt::from_digits(&h, 16), Some(v.clone()));
        eprintln!("{n}-digit decimal: parse {parsed:?}, parse + print {total:?} ({} bits)", v.bit_length());
    }

    #[test]
    fn big_mul_10k_limbs() {
        let mut rng = Rng(0x0123_4567_89ab_cdef);
        let a = BigInt::from_parts(false, (0..10_000).map(|_| rng.next() as u32 | 1).collect());
        let b = BigInt::from_parts(true, (0..10_000).map(|_| rng.next() as u32 | 1).collect());
        let t = std::time::Instant::now();
        let p = a.mul(&b).unwrap();
        let el = t.elapsed();
        assert!(p.is_negative());
        // Check modulo a few primes, and by dividing back.
        for m in [4_294_967_291u32, 1_000_000_007, 65_521] {
            let ra = u64::from(divrem_small(&a.mag, m).1);
            let rb = u64::from(divrem_small(&b.mag, m).1);
            let rp = u64::from(divrem_small(&p.mag, m).1);
            assert_eq!(ra * rb % u64::from(m), rp);
        }
        let t2 = std::time::Instant::now();
        assert!(p.div(&b) == Ok(a.clone()), "p / b");
        assert!(p.rem(&a) == Ok(BigInt::zero()), "p % a");
        let el2 = t2.elapsed();
        eprintln!("10k x 10k limb mul: {el:?}; two 20k/10k-limb divisions: {el2:?}");
    }
}
