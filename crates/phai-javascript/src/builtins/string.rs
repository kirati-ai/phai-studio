//! String (22.1): String.fromCharCode / fromCodePoint / raw and String.prototype's methods,
//! with Annex B's (substr, the HTML methods, trimLeft / trimRight).
//!
//! Strings are UTF-16 code units, as the spec says; lone surrogates pass through every method
//! untouched (case mapping too). Searching is linear in the lengths (a long needle in a long
//! haystack is found by KMP, never by trying each place), and every method that makes a string
//! checks the result's length before it builds it, so `"x".repeat(2 ** 29).padEnd(2 ** 31)`
//! is a RangeError, not an allocation that stops the process.
//!
//! Not here yet: RegExp (จ5), so match / matchAll / search with a pattern that is not an
//! object with its own @@match... stop the run as unsupported. normalize is UAX #15
//! (`crate::intl::normalize`).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::{ObjRef, StrRef};
use crate::runtime::number::is_str_whitespace;
use crate::runtime::object::PropValue;
use crate::runtime::shape::Attrs;
use crate::runtime::string::{Units, MAX_STRING_LENGTH};
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

fn too_long(agent: &mut Agent) -> Value {
    agent.range_error("Invalid string length")
}

fn new_str(agent: &mut Agent, units: &[u16]) -> JsResult<Value> {
    if units.len() > MAX_STRING_LENGTH {
        return Err(too_long(agent));
    }
    Ok(Value::String(agent.heap.alloc_units(units)))
}

fn units(agent: &mut Agent, s: StrRef) -> Vec<u16> {
    agent.heap.units_of(s).to_vec()
}

/// RequireObjectCoercible(this) then ToString: the string a method works on.
fn this_str(agent: &mut Agent, this: Value, name: &str) -> JsResult<StrRef> {
    if this.is_nullish() {
        return Err(agent.type_error(&format!("String.prototype.{name} called on null or undefined")));
    }
    agent.to_string(this)
}

fn this_units(agent: &mut Agent, this: Value, name: &str) -> JsResult<Vec<u16>> {
    let s = this_str(agent, this, name)?;
    Ok(units(agent, s))
}

fn arg_units(agent: &mut Agent, v: Value) -> JsResult<Vec<u16>> {
    let s = agent.to_string(v)?;
    Ok(units(agent, s))
}

// In-place reading of a string's units, as the heap keeps them (Latin-1 or UTF-16): the
// methods a loop calls once per place (charCodeAt, indexOf from a position, startsWith at a
// position...) never copy the whole string, or such a loop would be quadratic.

fn unit_at(agent: &mut Agent, s: StrRef, i: usize) -> u16 {
    match agent.heap.units_of(s) {
        Units::Latin1(b) => b[i] as u16,
        Units::Utf16(u) => u[i],
    }
}

/// A needle narrowed to Latin-1, or None when a unit of it is past 0xFF (so it is in no
/// Latin-1 string).
fn narrow(needle: &[u16]) -> Option<Vec<u8>> {
    needle.iter().map(|&c| u8::try_from(c).ok()).collect()
}

fn index_of_in(agent: &mut Agent, s: StrRef, needle: &[u16], from: usize) -> Option<usize> {
    match agent.heap.units_of(s) {
        Units::Utf16(u) => index_of(u, needle, from),
        Units::Latin1(b) => index_of(b, &narrow(needle)?, from),
    }
}

fn last_index_of_in(agent: &mut Agent, s: StrRef, needle: &[u16], start: usize) -> Option<usize> {
    match agent.heap.units_of(s) {
        Units::Utf16(u) => last_index_of_units(u, needle, start),
        Units::Latin1(b) => last_index_of_units(b, &narrow(needle)?, start),
    }
}

/// Whether `needle` is at `at` (which with the needle's length must be in range).
fn region_eq(agent: &mut Agent, s: StrRef, at: usize, needle: &[u16]) -> bool {
    match agent.heap.units_of(s) {
        Units::Utf16(u) => u[at..at + needle.len()] == *needle,
        Units::Latin1(b) => b[at..at + needle.len()].iter().zip(needle).all(|(&x, &y)| x as u16 == y),
    }
}

/// An integer (from ToIntegerOrInfinity) clamped to 0..=len.
fn clamp(n: f64, len: usize) -> usize {
    if n <= 0.0 {
        0
    } else if n >= len as f64 {
        len
    } else {
        n as usize
    }
}

/// StringIndexOf (6.1.4.1): the first place at or after `from` where `needle` is, in time
/// linear in the lengths.
pub(crate) fn index_of<T: Copy + PartialEq>(hay: &[T], needle: &[T], from: usize) -> Option<usize> {
    let (n, m) = (hay.len(), needle.len());
    if m == 0 {
        return (from <= n).then_some(from);
    }
    if from >= n || m > n - from {
        return None;
    }
    if m <= 16 {
        // Short needles: the cost is at most 16 per place.
        let first = needle[0];
        let mut i = from;
        while i + m <= n {
            if hay[i] == first && hay[i..i + m] == *needle {
                return Some(i);
            }
            i += 1;
        }
        return None;
    }
    // Knuth-Morris-Pratt.
    let mut fail = vec![0usize; m];
    let mut k = 0;
    for i in 1..m {
        while k > 0 && needle[i] != needle[k] {
            k = fail[k - 1];
        }
        if needle[i] == needle[k] {
            k += 1;
        }
        fail[i] = k;
    }
    let mut q = 0;
    for (i, &c) in hay.iter().enumerate().skip(from) {
        while q > 0 && c != needle[q] {
            q = fail[q - 1];
        }
        if c == needle[q] {
            q += 1;
        }
        if q == m {
            return Some(i + 1 - m);
        }
    }
    None
}

/// The last place at or before `start` where `needle` is (linear, as [`index_of`]).
fn last_index_of_units<T: Copy + PartialEq>(hay: &[T], needle: &[T], start: usize) -> Option<usize> {
    let m = needle.len();
    if m > hay.len() {
        return None;
    }
    let start = start.min(hay.len() - m);
    if m <= 16 {
        // Short needles: read backward in place (a loop of lastIndexOf from the end stays linear).
        return (0..=start).rev().find(|&i| hay[i..i + m] == *needle);
    }
    // Searching the reversed text from its end: the first hit there is the last one here.
    let rh: Vec<T> = hay[..start + m].iter().rev().copied().collect();
    let rn: Vec<T> = needle.iter().rev().copied().collect();
    index_of(&rh, &rn, 0).map(|i| start + m - (i + m))
}

/// IsRegExp (7.2.6).
fn is_regexp(agent: &mut Agent, v: Value) -> JsResult<bool> {
    super::regexp::is_regexp(agent, v)
}

fn no_regexp(agent: &mut Agent, v: Value, name: &str) -> JsResult<()> {
    if is_regexp(agent, v)? {
        return Err(agent.type_error(&format!("String.prototype.{name}: the first argument must not be a regular expression")));
    }
    Ok(())
}

/// GetMethod(v, @@sym), looked up only when `v` is an object (a primitive pattern's
/// prototype is never asked: ES2025, 22.1.3.13 step 2 and the others).
fn symbol_method(agent: &mut Agent, v: Value, sym: crate::runtime::gc::SymRef) -> JsResult<Option<Value>> {
    if !matches!(v, Value::Object(_)) {
        return Ok(None);
    }
    let f = agent.get_v(v, PropertyKey::Symbol(sym))?;
    if f.is_nullish() {
        return Ok(None);
    }
    if !agent.is_callable(f) {
        return Err(agent.type_error("the method is not a function"));
    }
    Ok(Some(f))
}

// ---------------------------------------------------------------------------- the constructor's

/// String.fromCharCode (22.1.2.1).
fn from_char_code(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let mut out = Vec::with_capacity(args.len());
    for v in args {
        let n = agent.to_number(*v)?;
        out.push(crate::runtime::number::to_uint16(n));
    }
    new_str(agent, &out)
}

/// String.fromCodePoint (22.1.2.2).
fn from_code_point(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let mut out = Vec::with_capacity(args.len());
    for v in args {
        let n = agent.to_number(*v)?;
        if n.fract() != 0.0 || !(0.0..=1114111.0).contains(&n) {
            return Err(agent.range_error("Invalid code point"));
        }
        push_code_point(&mut out, n as u32);
    }
    new_str(agent, &out)
}

fn push_code_point(out: &mut Vec<u16>, cp: u32) {
    if cp < 0x10000 {
        out.push(cp as u16);
    } else {
        let c = cp - 0x10000;
        out.push(0xD800 + (c >> 10) as u16);
        out.push(0xDC00 + (c & 0x3FF) as u16);
    }
}

/// String.raw (22.1.2.4).
fn raw(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let subs = if args.len() > 1 { &args[1..] } else { &[][..] };
    let cooked = agent.to_object(arg(args, 0))?;
    let kr = agent.heap.key("raw");
    let r = agent.get_prop(cooked, kr)?;
    let literals = agent.to_object(r)?;
    let count = agent.length_of_array_like(literals)?;
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0.0;
    while i < count {
        agent.native_step()?;
        let key = agent.to_property_key(Value::Number(i))?;
        let lit = agent.get_prop(literals, key)?;
        out.extend(arg_units(agent, lit)?);
        if i + 1.0 == count {
            break;
        }
        if (i as usize) < subs.len() {
            out.extend(arg_units(agent, subs[i as usize])?);
        }
        if out.len() > MAX_STRING_LENGTH {
            return Err(too_long(agent));
        }
        i += 1.0;
    }
    new_str(agent, &out)
}

// ---------------------------------------------------------------------------- reading

fn at(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "at")?;
    let len = agent.heap.str_len(s);
    let r = agent.to_integer_or_infinity(arg(args, 0))?;
    let k = if r >= 0.0 { r } else { len as f64 + r };
    if k < 0.0 || k >= len as f64 {
        return Ok(Value::Undefined);
    }
    let c = unit_at(agent, s, k as usize);
    new_str(agent, &[c])
}

fn char_at(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "charAt")?;
    let p = agent.to_integer_or_infinity(arg(args, 0))?;
    if p < 0.0 || p >= agent.heap.str_len(s) as f64 {
        return Ok(Value::String(agent.names.empty));
    }
    let c = unit_at(agent, s, p as usize);
    new_str(agent, &[c])
}

fn char_code_at(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "charCodeAt")?;
    let p = agent.to_integer_or_infinity(arg(args, 0))?;
    if p < 0.0 || p >= agent.heap.str_len(s) as f64 {
        return Ok(Value::Number(f64::NAN));
    }
    Ok(Value::Number(unit_at(agent, s, p as usize) as f64))
}

/// CodePointAt (11.1.4): the code point at `i` (a lone surrogate is itself).
fn code_point_at_units(s: &[u16], i: usize) -> (u32, usize) {
    let c = s[i];
    if (0xD800..0xDC00).contains(&c) && i + 1 < s.len() && (0xDC00..0xE000).contains(&s[i + 1]) {
        let cp = 0x10000 + (((c as u32) - 0xD800) << 10) + (s[i + 1] as u32 - 0xDC00);
        return (cp, 2);
    }
    (c as u32, 1)
}

fn code_point_at(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "codePointAt")?;
    let p = agent.to_integer_or_infinity(arg(args, 0))?;
    let len = agent.heap.str_len(s);
    if p < 0.0 || p >= len as f64 {
        return Ok(Value::Undefined);
    }
    let i = p as usize;
    let pair = [unit_at(agent, s, i), if i + 1 < len { unit_at(agent, s, i + 1) } else { 0 }];
    let n = if i + 1 < len { 2 } else { 1 };
    Ok(Value::Number(code_point_at_units(&pair[..n], 0).0 as f64))
}

fn concat(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let mut out = this_units(agent, this, "concat")?;
    for v in args {
        out.extend(arg_units(agent, *v)?);
        if out.len() > MAX_STRING_LENGTH {
            return Err(too_long(agent));
        }
    }
    new_str(agent, &out)
}

fn ends_with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "endsWith")?;
    no_regexp(agent, arg(args, 0), "endsWith")?;
    let search = arg_units(agent, arg(args, 0))?;
    let len = agent.heap.str_len(s);
    let end = match arg(args, 1) {
        Value::Undefined => len,
        v => {
            let p = agent.to_integer_or_infinity(v)?;
            clamp(p, len)
        }
    };
    if search.len() > end {
        return Ok(Value::Bool(search.is_empty()));
    }
    Ok(Value::Bool(region_eq(agent, s, end - search.len(), &search)))
}

fn starts_with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "startsWith")?;
    no_regexp(agent, arg(args, 0), "startsWith")?;
    let search = arg_units(agent, arg(args, 0))?;
    let p = agent.to_integer_or_infinity(arg(args, 1))?;
    let len = agent.heap.str_len(s);
    let start = clamp(p, len);
    if start + search.len() > len {
        return Ok(Value::Bool(false));
    }
    Ok(Value::Bool(region_eq(agent, s, start, &search)))
}

fn includes(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "includes")?;
    no_regexp(agent, arg(args, 0), "includes")?;
    let search = arg_units(agent, arg(args, 0))?;
    let p = agent.to_integer_or_infinity(arg(args, 1))?;
    let from = clamp(p, agent.heap.str_len(s));
    Ok(Value::Bool(index_of_in(agent, s, &search, from).is_some()))
}

fn index_of_m(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "indexOf")?;
    let search = arg_units(agent, arg(args, 0))?;
    let p = agent.to_integer_or_infinity(arg(args, 1))?;
    let from = clamp(p, agent.heap.str_len(s));
    Ok(Value::Number(index_of_in(agent, s, &search, from).map_or(-1.0, |i| i as f64)))
}

fn last_index_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "lastIndexOf")?;
    let search = arg_units(agent, arg(args, 0))?;
    let n = agent.to_number(arg(args, 1))?;
    let p = if n.is_nan() { f64::INFINITY } else { crate::runtime::number::to_integer_or_infinity(n) };
    let len = agent.heap.str_len(s);
    if search.len() > len {
        return Ok(Value::Number(-1.0));
    }
    let start = clamp(p, len - search.len());
    Ok(Value::Number(last_index_of_in(agent, s, &search, start).map_or(-1.0, |i| i as f64)))
}

fn is_lone(s: &[u16], i: usize) -> bool {
    let c = s[i];
    if (0xD800..0xDC00).contains(&c) {
        return !(i + 1 < s.len() && (0xDC00..0xE000).contains(&s[i + 1]));
    }
    if (0xDC00..0xE000).contains(&c) {
        return !(i > 0 && (0xD800..0xDC00).contains(&s[i - 1]));
    }
    false
}

fn is_well_formed(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_units(agent, this, "isWellFormed")?;
    Ok(Value::Bool(!(0..s.len()).any(|i| is_lone(&s, i))))
}

fn to_well_formed(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_units(agent, this, "toWellFormed")?;
    let out: Vec<u16> = (0..s.len()).map(|i| if is_lone(&s, i) { 0xFFFD } else { s[i] }).collect();
    new_str(agent, &out)
}

fn normalize(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_str(agent, this, "normalize")?;
    let form = match arg(args, 0) {
        Value::Undefined => "NFC".to_string(),
        v => {
            let f = agent.to_string(v)?;
            agent.heap.to_rust_string(f)
        }
    };
    use crate::intl::normalize::{normalize as norm, Form};
    let f = match form.as_str() {
        "NFC" => Form::Nfc,
        "NFD" => Form::Nfd,
        "NFKC" => Form::Nfkc,
        "NFKD" => Form::Nfkd,
        _ => return Err(agent.range_error("The normalization form should be one of NFC, NFD, NFKC, NFKD")),
    };
    let u = units(agent, s);
    match norm(&u, f) {
        None => Ok(Value::String(s)),
        Some(out) => new_str(agent, &out),
    }
}

// ---------------------------------------------------------------------------- making

fn pad(agent: &mut Agent, this: Value, args: &[Value], start: bool) -> JsResult<Value> {
    let s = this_units(agent, this, if start { "padStart" } else { "padEnd" })?;
    let n = agent.to_number(arg(args, 0))?;
    let max = crate::runtime::number::to_length(n);
    if max <= s.len() as f64 {
        return new_str(agent, &s);
    }
    let filler = match arg(args, 1) {
        Value::Undefined => vec![b' ' as u16],
        v => arg_units(agent, v)?,
    };
    if filler.is_empty() {
        return new_str(agent, &s);
    }
    if max > MAX_STRING_LENGTH as f64 {
        return Err(too_long(agent));
    }
    let fill_len = max as usize - s.len();
    let fill: Vec<u16> = filler.iter().copied().cycle().take(fill_len).collect();
    let out = if start { [fill, s].concat() } else { [s, fill].concat() };
    new_str(agent, &out)
}

fn pad_start(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pad(agent, this, args, true)
}
fn pad_end(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pad(agent, this, args, false)
}

fn repeat(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_units(agent, this, "repeat")?;
    let n = agent.to_integer_or_infinity(arg(args, 0))?;
    if n < 0.0 || n == f64::INFINITY {
        return Err(agent.range_error("Invalid count value"));
    }
    if n == 0.0 || s.is_empty() {
        return Ok(Value::String(agent.names.empty));
    }
    if n * s.len() as f64 > MAX_STRING_LENGTH as f64 {
        return Err(too_long(agent));
    }
    new_str(agent, &s.repeat(n as usize))
}

fn slice(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_units(agent, this, "slice")?;
    let len = s.len() as f64;
    let rel = |r: f64| if r < 0.0 { (len + r).max(0.0) } else { r.min(len) };
    let from = rel(agent.to_integer_or_infinity(arg(args, 0))?);
    let to = match arg(args, 1) {
        Value::Undefined => len,
        v => rel(agent.to_integer_or_infinity(v)?),
    };
    if from >= to {
        return Ok(Value::String(agent.names.empty));
    }
    new_str(agent, &s[from as usize..to as usize])
}

fn substring(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_units(agent, this, "substring")?;
    let a = agent.to_integer_or_infinity(arg(args, 0))?;
    let b = match arg(args, 1) {
        Value::Undefined => s.len() as f64,
        v => agent.to_integer_or_infinity(v)?,
    };
    let (a, b) = (clamp(a, s.len()), clamp(b, s.len()));
    new_str(agent, &s[a.min(b)..a.max(b)])
}

/// String.prototype.substr (B.2.2.1).
fn substr(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_units(agent, this, "substr")?;
    let size = s.len() as f64;
    let start = agent.to_integer_or_infinity(arg(args, 0))?;
    let start = if start == f64::NEG_INFINITY {
        0.0
    } else if start < 0.0 {
        (size + start).max(0.0)
    } else {
        start.min(size)
    };
    let len = match arg(args, 1) {
        Value::Undefined => size,
        v => agent.to_integer_or_infinity(v)?,
    };
    let len = len.max(0.0).min(size);
    let end = (start + len).min(size);
    if start >= end {
        return Ok(Value::String(agent.names.empty));
    }
    new_str(agent, &s[start as usize..end as usize])
}

/// toLowerCase / toUpperCase (22.1.3.28, .30): full Unicode case mapping of each run of
/// well-formed text (final sigma by its context); lone surrogates stay as they are.
fn change_case(agent: &mut Agent, this: Value, upper: bool, name: &str) -> JsResult<Value> {
    let s = this_units(agent, this, name)?;
    if s.iter().all(|&c| c < 0x80) {
        let out: Vec<u16> = s
            .iter()
            .map(|&c| {
                let b = c as u8;
                (if upper { b.to_ascii_uppercase() } else { b.to_ascii_lowercase() }) as u16
            })
            .collect();
        return new_str(agent, &out);
    }
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if is_lone(&s, i) {
            out.push(s[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < s.len() && !is_lone(&s, j) {
            j += 1;
        }
        let text = String::from_utf16(&s[i..j]).expect("no lone surrogates in the run");
        let mapped = if upper { text.to_uppercase() } else { text.to_lowercase() };
        out.extend(mapped.encode_utf16());
        if out.len() > MAX_STRING_LENGTH {
            return Err(too_long(agent));
        }
        i = j;
    }
    new_str(agent, &out)
}

fn to_lower_case(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    change_case(agent, this, false, "toLowerCase")
}
fn to_upper_case(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    change_case(agent, this, true, "toUpperCase")
}
/// toLocaleLowerCase / toLocaleUpperCase (ECMA-402 19.1.2-3, TransformCase): the language's
/// own rules of SpecialCasing.txt (Turkish, Azeri, Lithuanian) before the general mapping.
fn locale_case(agent: &mut Agent, this: Value, args: &[Value], upper: bool, name: &str) -> JsResult<Value> {
    let s = this_str(agent, this, name)?;
    let requested = super::intl::canonicalize_locale_list(agent, arg(args, 0))?;
    let lang = match requested.first() {
        Some(l) => l.split('-').next().unwrap_or("").to_string(),
        None => super::intl::default_locale(agent).split('-').next().unwrap_or("").to_string(),
    };
    let u = units(agent, s);
    match super::intl::misc::special_casing(&lang, &u, upper) {
        None => change_case(agent, Value::String(s), upper, name),
        Some(pre) => {
            let t = new_str(agent, &pre)?;
            change_case(agent, t, upper, name)
        }
    }
}

fn to_locale_lower_case(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    locale_case(agent, this, args, false, "toLocaleLowerCase")
}
fn to_locale_upper_case(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    locale_case(agent, this, args, true, "toLocaleUpperCase")
}

fn is_ws(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(is_str_whitespace)
}

/// TrimString (22.1.3.32.1).
fn trim_via(agent: &mut Agent, this: Value, start: bool, end: bool, name: &str) -> JsResult<Value> {
    let s = this_units(agent, this, name)?;
    let mut a = 0;
    let mut b = s.len();
    if start {
        while a < b && is_ws(s[a]) {
            a += 1;
        }
    }
    if end {
        while b > a && is_ws(s[b - 1]) {
            b -= 1;
        }
    }
    new_str(agent, &s[a..b])
}

fn trim(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    trim_via(agent, this, true, true, "trim")
}
fn trim_start(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    trim_via(agent, this, true, false, "trimStart")
}
fn trim_end(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    trim_via(agent, this, false, true, "trimEnd")
}

/// CreateHTML (B.2.2.2.1).
fn create_html(agent: &mut Agent, this: Value, tag: &str, attr: Option<(&str, Value)>, name: &str) -> JsResult<Value> {
    let s = this_units(agent, this, name)?;
    let mut out: Vec<u16> = format!("<{tag}").encode_utf16().collect();
    if let Some((attr, v)) = attr {
        let v = arg_units(agent, v)?;
        out.extend(format!(" {attr}=\"").encode_utf16());
        for c in v {
            if c == b'"' as u16 {
                out.extend("&quot;".encode_utf16());
            } else {
                out.push(c);
            }
        }
        out.push(b'"' as u16);
    }
    out.push(b'>' as u16);
    out.extend(s);
    out.extend(format!("</{tag}>").encode_utf16());
    new_str(agent, &out)
}

macro_rules! html {
    ($($f:ident = $name:literal, $tag:literal $(, $attr:literal)?;)*) => {$(
        fn $f(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            #[allow(unused_mut, unused_assignments)]
            let mut attr: Option<(&str, Value)> = None;
            $(attr = Some(($attr, arg(args, 0)));)?
            let _ = args;
            create_html(agent, this, $tag, attr, $name)
        }
    )*};
}

html! {
    anchor = "anchor", "a", "name";
    big = "big", "big";
    blink = "blink", "blink";
    bold = "bold", "b";
    fixed = "fixed", "tt";
    fontcolor = "fontcolor", "font", "color";
    fontsize = "fontsize", "font", "size";
    italics = "italics", "i";
    link = "link", "a", "href";
    small = "small", "small";
    strike = "strike", "strike";
    sub = "sub", "sub";
    sup = "sup", "sup";
}

// ---------------------------------------------------------------------------- patterns

/// GetSubstitution (22.1.3.19.1): `template` with $$, $&, $`, $', $n, $nn and $<name> filled in.
pub(crate) fn get_substitution(
    agent: &mut Agent,
    matched: &[u16],
    s: &[u16],
    position: usize,
    captures: &[Value],
    named: Value,
    template: &[u16],
) -> JsResult<Vec<u16>> {
    let d = |c: u16| (b'0' as u16..=b'9' as u16).contains(&c);
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0;
    while i < template.len() {
        let c = template[i];
        let next = template.get(i + 1).copied();
        if c != b'$' as u16 || next.is_none() {
            out.push(c);
            i += 1;
            continue;
        }
        let n = next.unwrap();
        if n == b'$' as u16 {
            out.push(b'$' as u16);
            i += 2;
        } else if n == b'&' as u16 {
            out.extend_from_slice(matched);
            i += 2;
        } else if n == b'`' as u16 {
            out.extend_from_slice(&s[..position.min(s.len())]);
            i += 2;
        } else if n == b'\'' as u16 {
            let tail = (position + matched.len()).min(s.len());
            out.extend_from_slice(&s[tail..]);
            i += 2;
        } else if d(n) {
            let two = template.get(i + 2).copied().filter(|&c| d(c));
            let mut digits = 1;
            let mut index = (n - b'0' as u16) as usize;
            if let Some(t) = two {
                let i2 = index * 10 + (t - b'0' as u16) as usize;
                if i2 <= captures.len() {
                    digits = 2;
                    index = i2;
                }
            }
            if (1..=captures.len()).contains(&index) {
                if let v @ Value::String(_) = captures[index - 1] {
                    out.extend(arg_units(agent, v)?);
                } else if !captures[index - 1].is_undefined() {
                    out.extend(arg_units(agent, captures[index - 1])?);
                }
            } else {
                out.extend_from_slice(&template[i..i + 1 + digits]);
            }
            i += 1 + digits;
        } else if n == b'<' as u16 {
            let gt = index_of(template, &[b'>' as u16], i);
            match (gt, named) {
                (Some(gt), Value::Object(groups)) => {
                    let name = agent.heap.alloc_units(&template[i + 2..gt]);
                    let key = agent.to_property_key(Value::String(name))?;
                    let cap = agent.get_prop(groups, key)?;
                    if !cap.is_undefined() {
                        out.extend(arg_units(agent, cap)?);
                    }
                    i = gt + 1;
                }
                _ => {
                    out.extend_from_slice(&template[i..i + 2]);
                    i += 2;
                }
            }
        } else {
            out.push(c);
            i += 1;
        }
        if out.len() > MAX_STRING_LENGTH {
            return Err(too_long(agent));
        }
    }
    Ok(out)
}

/// replace / replaceAll (22.1.3.19, .20) with a pattern that has no @@replace.
fn replace_via(agent: &mut Agent, this: Value, args: &[Value], all: bool) -> JsResult<Value> {
    let name = if all { "replaceAll" } else { "replace" };
    if this.is_nullish() {
        return Err(agent.type_error(&format!("String.prototype.{name} called on null or undefined")));
    }
    let (search_value, replace_value) = (arg(args, 0), arg(args, 1));
    if !search_value.is_nullish() {
        if all && is_regexp(agent, search_value)? {
            let Value::Object(so) = search_value else { unreachable!() };
            let kf = agent.heap.key("flags");
            let flags = agent.get_prop(so, kf)?;
            if flags.is_nullish() {
                return Err(agent.type_error("String.prototype.replaceAll: flags is undefined or null"));
            }
            let f = arg_units(agent, flags)?;
            if !f.contains(&(b'g' as u16)) {
                return Err(agent.type_error("String.prototype.replaceAll called with a non-global RegExp"));
            }
        }
        let sym = agent.symbols.replace;
        if let Some(r) = symbol_method(agent, search_value, sym)? {
            return agent.call(r, search_value, &[this, replace_value]);
        }
    }
    let s = arg_units(agent, this)?;
    let search = arg_units(agent, search_value)?;
    let functional = agent.is_callable(replace_value);
    let template = if functional { Vec::new() } else { arg_units(agent, replace_value)? };
    let mut positions = Vec::new();
    let advance = search.len().max(1);
    let mut p = index_of(&s, &search, 0);
    while let Some(i) = p {
        agent.native_step()?;
        positions.push(i);
        if !all {
            break;
        }
        p = index_of(&s, &search, i + advance);
    }
    if positions.is_empty() {
        return new_str(agent, &s);
    }
    let sv = Value::String(agent.heap.alloc_units(&s));
    let search_v = Value::String(agent.heap.alloc_units(&search));
    let mut out: Vec<u16> = Vec::new();
    let mut end = 0;
    for p in positions {
        out.extend_from_slice(&s[end..p]);
        let rep = if functional {
            let r = agent.call(replace_value, Value::Undefined, &[search_v, Value::Number(p as f64), sv])?;
            arg_units(agent, r)?
        } else {
            get_substitution(agent, &search, &s, p, &[], Value::Undefined, &template)?
        };
        out.extend(rep);
        end = p + search.len();
        if out.len() > MAX_STRING_LENGTH {
            return Err(too_long(agent));
        }
    }
    out.extend_from_slice(&s[end..]);
    new_str(agent, &out)
}

fn replace(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    replace_via(agent, this, args, false)
}
fn replace_all(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    replace_via(agent, this, args, true)
}

/// String.prototype.split (22.1.3.23).
fn split(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if this.is_nullish() {
        return Err(agent.type_error("String.prototype.split called on null or undefined"));
    }
    let (sep, limit) = (arg(args, 0), arg(args, 1));
    let sym = agent.symbols.split;
    if let Some(f) = symbol_method(agent, sep, sym)? {
        return agent.call(f, sep, &[this, limit]);
    }
    let s = arg_units(agent, this)?;
    let lim = if limit.is_undefined() { u32::MAX } else { agent.to_uint32(limit)? } as usize;
    let r = arg_units(agent, sep)?;
    if lim == 0 {
        return Ok(Value::Object(agent.create_array_from_list(&[])));
    }
    if sep.is_undefined() {
        let v = new_str(agent, &s)?;
        return Ok(Value::Object(agent.create_array_from_list(&[v])));
    }
    let mut parts: Vec<Value> = Vec::new();
    if r.is_empty() {
        for c in s.iter().take(lim) {
            agent.native_step()?;
            parts.push(new_str(agent, &[*c])?);
        }
        return Ok(Value::Object(agent.create_array_from_list(&parts)));
    }
    if s.is_empty() {
        let v = new_str(agent, &s)?;
        return Ok(Value::Object(agent.create_array_from_list(&[v])));
    }
    let mut i = 0;
    let mut j = index_of(&s, &r, 0);
    while let Some(at) = j {
        agent.native_step()?;
        parts.push(new_str(agent, &s[i..at])?);
        if parts.len() == lim {
            return Ok(Value::Object(agent.create_array_from_list(&parts)));
        }
        i = at + r.len();
        j = index_of(&s, &r, i);
    }
    parts.push(new_str(agent, &s[i..])?);
    Ok(Value::Object(agent.create_array_from_list(&parts)))
}

/// match / search / matchAll (22.1.3.13, .14, .22): through the pattern's @@match / @@search /
/// @@matchAll; a pattern that is not such an object is made a RegExp (matchAll's global).
fn match_via(agent: &mut Agent, this: Value, args: &[Value], name: &str, sym: crate::runtime::gc::SymRef) -> JsResult<Value> {
    if this.is_nullish() {
        return Err(agent.type_error(&format!("String.prototype.{name} called on null or undefined")));
    }
    let rx = arg(args, 0);
    if let Some(f) = symbol_method(agent, rx, sym)? {
        return agent.call(f, rx, &[this]);
    }
    let s = agent.to_string(this)?;
    let flags = if name == "matchAll" { agent.string("g") } else { Value::Undefined };
    let r = super::regexp::regexp_create(agent, rx, flags)?;
    agent.invoke(r, PropertyKey::Symbol(sym), &[Value::String(s)])
}

fn match_m(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let sym = agent.symbols.match_;
    match_via(agent, this, args, "match", sym)
}
fn search(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let sym = agent.symbols.search;
    match_via(agent, this, args, "search", sym)
}

/// String.prototype.matchAll (22.1.3.14).
fn match_all(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if this.is_nullish() {
        return Err(agent.type_error("String.prototype.matchAll called on null or undefined"));
    }
    let rx = arg(args, 0);
    if !rx.is_nullish() && is_regexp(agent, rx)? {
        let Value::Object(ro) = rx else { unreachable!() };
        let kf = agent.heap.key("flags");
        let flags = agent.get_prop(ro, kf)?;
        if flags.is_nullish() {
            return Err(agent.type_error("String.prototype.matchAll: flags is undefined or null"));
        }
        let f = arg_units(agent, flags)?;
        if !f.contains(&(b'g' as u16)) {
            return Err(agent.type_error("String.prototype.matchAll called with a non-global RegExp"));
        }
    }
    let sym = agent.symbols.match_all;
    match_via(agent, this, args, "matchAll", sym)
}

// ---------------------------------------------------------------------------- install

pub(crate) fn install(agent: &mut Agent, string: ObjRef) {
    for (name, f, len) in [
        ("fromCharCode", from_char_code as NativeFn, 1),
        ("fromCodePoint", from_code_point, 1),
        ("raw", raw, 1),
    ] {
        agent.define_builtin(string, name, f, len);
    }
    let sp = agent.intrinsics.string_prototype;
    for (name, f, len) in [
        ("at", at as NativeFn, 1),
        ("charAt", char_at, 1),
        ("charCodeAt", char_code_at, 1),
        ("codePointAt", code_point_at, 1),
        ("concat", concat, 1),
        ("endsWith", ends_with, 1),
        ("includes", includes, 1),
        ("indexOf", index_of_m, 1),
        ("isWellFormed", is_well_formed, 0),
        ("lastIndexOf", last_index_of, 1),
        ("localeCompare", super::intl::collator::locale_compare, 1),
        ("match", match_m, 1),
        ("matchAll", match_all, 1),
        ("normalize", normalize, 0),
        ("padEnd", pad_end, 1),
        ("padStart", pad_start, 1),
        ("repeat", repeat, 1),
        ("replace", replace, 2),
        ("replaceAll", replace_all, 2),
        ("search", search, 1),
        ("slice", slice, 2),
        ("split", split, 2),
        ("startsWith", starts_with, 1),
        ("substr", substr, 2),
        ("substring", substring, 2),
        ("toLocaleLowerCase", to_locale_lower_case, 0),
        ("toLocaleUpperCase", to_locale_upper_case, 0),
        ("toLowerCase", to_lower_case, 0),
        ("toUpperCase", to_upper_case, 0),
        ("toWellFormed", to_well_formed, 0),
        ("trim", trim, 0),
        ("anchor", anchor, 1),
        ("big", big, 0),
        ("blink", blink, 0),
        ("bold", bold, 0),
        ("fixed", fixed, 0),
        ("fontcolor", fontcolor, 1),
        ("fontsize", fontsize, 1),
        ("italics", italics, 0),
        ("link", link, 1),
        ("small", small, 0),
        ("strike", strike, 0),
        ("sub", sub, 0),
        ("sup", sup, 0),
    ] {
        agent.define_builtin(sp, name, f, len);
    }
    // trimLeft / trimRight are the same function objects as trimStart / trimEnd (B.2.2.15-16).
    let wc = Attrs::data(true, false, true);
    for (name, alias, f) in [("trimStart", "trimLeft", trim_start as NativeFn), ("trimEnd", "trimRight", trim_end)] {
        let fo = agent.define_builtin(sp, name, f, 0);
        let k = agent.heap.key(alias);
        agent.heap.own_put(sp, k, wc, PropValue::Data(Value::Object(fo)));
    }
}
