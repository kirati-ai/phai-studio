//! encodeURI, encodeURIComponent, decodeURI, decodeURIComponent (19.2.6), and Annex B's
//! escape and unescape (B.2.1.1, B.2.1.2), which a web browser host has.
//!
//! Linear in the string's length; a lone surrogate to encode, a broken escape or a malformed
//! UTF-8 sequence to decode (overlong, a surrogate, past U+10FFFF) is a URIError, never a panic.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::value::Value;

const RESERVED: &[u8] = b";/?:@&=+$,#";
const MARKS: &[u8] = b"-_.!~*'()";

fn uri_error(agent: &mut Agent, message: &str) -> Value {
    let p = agent.intrinsics.uri_error_prototype;
    agent.new_error(p, message)
}

fn units_of(agent: &mut Agent, args: &[Value]) -> JsResult<Vec<u16>> {
    let s = agent.to_string(args.first().copied().unwrap_or(Value::Undefined))?;
    Ok(agent.heap.units_of(s).to_vec())
}

fn unreserved(c: u16, component: bool) -> bool {
    c < 128 && {
        let b = c as u8;
        b.is_ascii_alphanumeric() || MARKS.contains(&b) || (!component && RESERVED.contains(&b))
    }
}

/// Encode (19.2.6.5).
fn encode(agent: &mut Agent, args: &[Value], component: bool) -> JsResult<Value> {
    let s = units_of(agent, args)?;
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    let mut k = 0;
    while k < s.len() {
        let c = s[k];
        if unreserved(c, component) {
            out.push(c);
            k += 1;
            continue;
        }
        let cp = match c {
            0xD800..=0xDBFF if k + 1 < s.len() && (0xDC00..=0xDFFF).contains(&s[k + 1]) => {
                k += 1;
                0x10000 + (((c as u32) - 0xD800) << 10) + (s[k] as u32 - 0xDC00)
            }
            0xD800..=0xDFFF => return Err(uri_error(agent, "URI malformed")),
            _ => c as u32,
        };
        k += 1;
        let ch = char::from_u32(cp).unwrap();
        let mut buf = [0u8; 4];
        for b in ch.encode_utf8(&mut buf).bytes() {
            for u in format!("%{b:02X}").encode_utf16() {
                out.push(u);
            }
        }
        if out.len() > crate::runtime::string::MAX_STRING_LENGTH {
            return Err(agent.range_error("Invalid string length"));
        }
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

fn hex(u: u16) -> Option<u8> {
    (u < 128).then_some(u as u8).and_then(|b| (b as char).to_digit(16)).map(|d| d as u8)
}

/// The byte of "%XY" at `k`.
fn byte_at(s: &[u16], k: usize) -> Option<u8> {
    if s.get(k) != Some(&(b'%' as u16)) {
        return None;
    }
    Some(hex(*s.get(k + 1)?)? * 16 + hex(*s.get(k + 2)?)?)
}

/// Decode (19.2.6.6).
fn decode(agent: &mut Agent, args: &[Value], component: bool) -> JsResult<Value> {
    let s = units_of(agent, args)?;
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    let mut k = 0;
    while k < s.len() {
        if s[k] != b'%' as u16 {
            out.push(s[k]);
            k += 1;
            continue;
        }
        let Some(b) = byte_at(&s, k) else { return Err(uri_error(agent, "URI malformed")) };
        if b < 0x80 {
            if !component && RESERVED.contains(&b) {
                out.extend_from_slice(&s[k..k + 3]);
            } else {
                out.push(b as u16);
            }
            k += 3;
            continue;
        }
        let n = b.leading_ones() as usize;
        if n == 1 || n > 4 {
            return Err(uri_error(agent, "URI malformed"));
        }
        let mut bytes = vec![b];
        for j in 1..n {
            match byte_at(&s, k + 3 * j) {
                Some(c) if c & 0xC0 == 0x80 => bytes.push(c),
                _ => return Err(uri_error(agent, "URI malformed")),
            }
        }
        // Rust's decoder rejects overlong forms, surrogates and code points past U+10FFFF.
        let Ok(text) = std::str::from_utf8(&bytes) else { return Err(uri_error(agent, "URI malformed")) };
        out.extend(text.encode_utf16());
        k += 3 * n;
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

fn encode_uri(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    encode(agent, args, false)
}
fn encode_uri_component(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    encode(agent, args, true)
}
fn decode_uri(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    decode(agent, args, false)
}
fn decode_uri_component(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    decode(agent, args, true)
}

/// escape (B.2.1.1): code units outside A-Z a-z 0-9 @*_+-./ as %XX below 256, %uXXXX above.
fn escape(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = units_of(agent, args)?;
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    for &c in &s {
        if c < 128 && ((c as u8).is_ascii_alphanumeric() || b"@*_+-./".contains(&(c as u8))) {
            out.push(c);
        } else if c < 256 {
            out.extend(format!("%{c:02X}").encode_utf16());
        } else {
            out.extend(format!("%u{c:04X}").encode_utf16());
        }
        if out.len() > crate::runtime::string::MAX_STRING_LENGTH {
            return Err(agent.range_error("Invalid string length"));
        }
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

/// unescape (B.2.1.2): %uXXXX and %XX back to their code units; anything else as it is.
fn unescape(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = units_of(agent, args)?;
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    let mut k = 0;
    while k < s.len() {
        let c = s[k];
        if c == b'%' as u16 {
            if s.get(k + 1) == Some(&(b'u' as u16)) && k + 6 <= s.len() {
                let h: Option<Vec<u8>> = s[k + 2..k + 6].iter().map(|&u| hex(u)).collect();
                if let Some(h) = h {
                    out.push(h.iter().fold(0u16, |a, &d| a * 16 + d as u16));
                    k += 6;
                    continue;
                }
            }
            if let Some(b) = byte_at(&s, k) {
                out.push(b as u16);
                k += 3;
                continue;
            }
        }
        out.push(c);
        k += 1;
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    // As String.prototype.substr and the other Annex B built-ins: always there.
    agent.define_builtin(g, "escape", escape, 1);
    agent.define_builtin(g, "unescape", unescape, 1);
    for (name, f) in [
        ("decodeURI", decode_uri as NativeFn),
        ("decodeURIComponent", decode_uri_component),
        ("encodeURI", encode_uri),
        ("encodeURIComponent", encode_uri_component),
    ] {
        agent.define_builtin(g, name, f, 1);
    }
}
