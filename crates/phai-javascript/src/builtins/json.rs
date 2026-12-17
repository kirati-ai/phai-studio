//! The JSON object (25.5): parse (ECMA-404's grammar, with a reviver) and stringify.
//!
//! What a hostile page can give: text nested a million levels deep (parse keeps its own stack,
//! not Rust's, so it only costs memory, counted against the heap's limit), huge texts (each
//! value is a step of the budget), objects that point back at themselves (a TypeError, as the
//! spec says), structures deep enough to overflow Rust's stack while stringified or revived
//! (both check the native stack and give a RangeError), getters and toJSON that change the
//! object while it is written (every step reads it again).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::collections::{HashMap, HashSet};

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::string::MAX_STRING_LENGTH;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

fn syntax_error(agent: &mut Agent, what: &str, at: usize) -> Value {
    let proto = agent.intrinsics.syntax_error_prototype;
    agent.new_error(proto, &format!("JSON.parse: {what} at position {at}"))
}

/// QuoteJSONString (25.5.2.3).
pub(crate) fn quote_json(units: &[u16], out: &mut Vec<u16>) {
    out.push(b'"' as u16);
    let mut i = 0;
    while i < units.len() {
        let c = units[i];
        let esc: Option<&str> = match c {
            0x08 => Some("\\b"),
            0x09 => Some("\\t"),
            0x0A => Some("\\n"),
            0x0C => Some("\\f"),
            0x0D => Some("\\r"),
            0x22 => Some("\\\""),
            0x5C => Some("\\\\"),
            _ => None,
        };
        if let Some(e) = esc {
            out.extend(e.encode_utf16());
        } else if c < 0x20 {
            out.extend(format!("\\u{c:04x}").encode_utf16());
        } else if (0xD800..0xDC00).contains(&c) && i + 1 < units.len() && (0xDC00..0xE000).contains(&units[i + 1]) {
            out.push(c);
            out.push(units[i + 1]);
            i += 1;
        } else if (0xD800..0xE000).contains(&c) {
            out.extend(format!("\\u{c:04x}").encode_utf16());
        } else {
            out.push(c);
        }
        i += 1;
    }
    out.push(b'"' as u16);
}

/// EnumerableOwnProperties(o, key) (7.3.23): the own enumerable string keys, in order.
fn enumerable_own_keys(agent: &mut Agent, o: ObjRef) -> JsResult<Vec<PropertyKey>> {
    let keys = agent.own_property_keys(o)?;
    let mut out = Vec::new();
    for k in keys {
        if matches!(k, PropertyKey::Symbol(_)) {
            continue;
        }
        if let Some(d) = agent.get_own_property(o, k)? {
            if d.enumerable == Some(true) {
                out.push(k);
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------- parse

/// The containers parse is inside, innermost last: what comes next goes into the last one.
enum Open {
    Array(ObjRef, u32),
    Object(ObjRef, PropertyKey),
}

struct Parser<'a> {
    s: &'a [u16],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], 0x09 | 0x0A | 0x0D | 0x20) {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u16> {
        self.s.get(self.i).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c as u16) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn lit(&mut self, word: &str) -> bool {
        let w: Vec<u16> = word.encode_utf16().collect();
        if self.s[self.i..].starts_with(&w) {
            self.i += w.len();
            true
        } else {
            false
        }
    }

    /// A string after its opening quote, as code units.
    fn string(&mut self) -> Result<Vec<u16>, &'static str> {
        let mut out = Vec::new();
        loop {
            let Some(c) = self.peek() else { return Err("unterminated string") };
            self.i += 1;
            match c {
                0x22 => return Ok(out),
                0x5C => {
                    let Some(e) = self.peek() else { return Err("unterminated string") };
                    self.i += 1;
                    out.push(match e as u8 {
                        b'"' => 0x22,
                        b'\\' => 0x5C,
                        b'/' => 0x2F,
                        b'b' => 0x08,
                        b'f' => 0x0C,
                        b'n' => 0x0A,
                        b'r' => 0x0D,
                        b't' => 0x09,
                        b'u' if e < 0x80 => {
                            let mut v: u16 = 0;
                            for _ in 0..4 {
                                let d = self.peek().and_then(|d| char::from_u32(d as u32)).and_then(|d| d.to_digit(16));
                                let Some(d) = d else { return Err("bad \\u escape") };
                                v = v * 16 + d as u16;
                                self.i += 1;
                            }
                            v
                        }
                        _ => return Err("bad escape"),
                    });
                }
                c if c < 0x20 => return Err("control character in string"),
                c => out.push(c),
            }
        }
    }

    /// A number at its first character.
    fn number(&mut self) -> Result<f64, &'static str> {
        let start = self.i;
        self.eat(b'-');
        let digit = |c: Option<u16>| c.is_some_and(|c| (b'0' as u16..=b'9' as u16).contains(&c));
        if self.eat(b'0') {
        } else if digit(self.peek()) {
            while digit(self.peek()) {
                self.i += 1;
            }
        } else {
            return Err("bad number");
        }
        if self.eat(b'.') {
            if !digit(self.peek()) {
                return Err("bad number");
            }
            while digit(self.peek()) {
                self.i += 1;
            }
        }
        if self.eat(b'e') || self.eat(b'E') {
            if !self.eat(b'+') {
                self.eat(b'-');
            }
            if !digit(self.peek()) {
                return Err("bad number");
            }
            while digit(self.peek()) {
                self.i += 1;
            }
        }
        let text: String = self.s[start..self.i].iter().map(|&c| c as u8 as char).collect();
        text.parse::<f64>().map_err(|_| "bad number")
    }
}

/// A JSON Parse Record (json-parse-with-source): the value parsed at a place, the span of
/// its source if it is a primitive, and the records of its elements or entries. Kept in a
/// flat arena (`Records`), so text nested a million deep is not a million-deep Rust tree.
struct Record {
    value: Value,
    src: Option<(usize, usize)>,
    elements: Vec<usize>,
    /// The last record for each key (a repeated key's later value wins, as in the object).
    entries: HashMap<PropertyKey, usize>,
}

#[derive(Default)]
struct Records(Vec<Record>);

impl Records {
    fn add(&mut self, value: Value, src: Option<(usize, usize)>) -> usize {
        self.0.push(Record { value, src, elements: Vec::new(), entries: HashMap::new() });
        self.0.len() - 1
    }
}

fn parse_text(agent: &mut Agent, s: &[u16]) -> JsResult<Value> {
    parse_text_with(agent, s, None)
}

/// Parses `s`; with `records`, also the parse records (the root is the last one added).
fn parse_text_with(agent: &mut Agent, s: &[u16], mut records: Option<&mut Records>) -> JsResult<Value> {
    let mut p = Parser { s, i: 0 };
    let mut open: Vec<Open> = Vec::new();
    // The records of what is open, beside `open`; `cur` is the value just completed.
    let mut open_recs: Vec<usize> = Vec::new();
    let mut cur: usize = 0;
    macro_rules! fail {
        ($what:expr) => {
            return Err(syntax_error(agent, $what, p.i))
        };
    }
    // A key and its colon, after the opening quote has been eaten.
    macro_rules! key {
        () => {{
            let k = match p.string() {
                Ok(k) => k,
                Err(e) => fail!(e),
            };
            p.ws();
            if !p.eat(b':') {
                fail!("expected ':'");
            }
            let ks = agent.heap.alloc_units(&k);
            agent.to_property_key(Value::String(ks))?
        }};
    }
    'value: loop {
        agent.native_step()?;
        p.ws();
        let start = p.i;
        let mut v = match p.peek().map(|c| c as u8) {
            Some(b'{') => {
                p.i += 1;
                let o = agent.new_plain_object();
                p.ws();
                if let Some(r) = records.as_deref_mut() {
                    cur = r.add(Value::Object(o), None);
                }
                if p.eat(b'}') {
                    Value::Object(o)
                } else {
                    if !p.eat(b'"') {
                        fail!("expected a key");
                    }
                    let k = key!();
                    open.push(Open::Object(o, k));
                    open_recs.push(cur);
                    continue 'value;
                }
            }
            Some(b'[') => {
                p.i += 1;
                let a = agent.array_create(0.0, None)?;
                p.ws();
                if let Some(r) = records.as_deref_mut() {
                    cur = r.add(Value::Object(a), None);
                }
                if p.eat(b']') {
                    Value::Object(a)
                } else {
                    open.push(Open::Array(a, 0));
                    open_recs.push(cur);
                    continue 'value;
                }
            }
            Some(b'"') => {
                p.i += 1;
                match p.string() {
                    Ok(u) => Value::String(agent.heap.alloc_units(&u)),
                    Err(e) => fail!(e),
                }
            }
            Some(b't') if p.lit("true") => Value::Bool(true),
            Some(b'f') if p.lit("false") => Value::Bool(false),
            Some(b'n') if p.lit("null") => Value::Null,
            Some(b'-' | b'0'..=b'9') => match p.number() {
                Ok(n) => Value::Number(n),
                Err(e) => fail!(e),
            },
            None => fail!("unexpected end of text"),
            _ => fail!("unexpected character"),
        };
        if let (Some(r), false) = (records.as_deref_mut(), matches!(v, Value::Object(_))) {
            cur = r.add(v, Some((start, p.i)));
        }
        // The value is complete: put it into what is open, closing what ends here.
        loop {
            match open.last_mut() {
                None => {
                    p.ws();
                    if p.i != s.len() {
                        fail!("unexpected text after the value");
                    }
                    return Ok(v);
                }
                Some(Open::Object(o, k)) => {
                    let (o, k) = (*o, *k);
                    agent.create_data_property(o, k, v)?;
                    if let (Some(r), Some(&parent)) = (records.as_deref_mut(), open_recs.last()) {
                        r.0[parent].entries.insert(k, cur);
                    }
                    p.ws();
                    if p.eat(b',') {
                        p.ws();
                        if !p.eat(b'"') {
                            fail!("expected a key");
                        }
                        let nk = key!();
                        if let Some(Open::Object(_, k)) = open.last_mut() {
                            *k = nk;
                        }
                        continue 'value;
                    }
                    if !p.eat(b'}') {
                        fail!("expected ',' or '}'");
                    }
                    open.pop();
                    cur = open_recs.pop().unwrap_or(0);
                    v = Value::Object(o);
                }
                Some(Open::Array(a, i)) => {
                    let (a, at) = (*a, *i);
                    *i += 1;
                    agent.create_data_property(a, PropertyKey::Index(at), v)?;
                    if let (Some(r), Some(&parent)) = (records.as_deref_mut(), open_recs.last()) {
                        r.0[parent].elements.push(cur);
                    }
                    p.ws();
                    if p.eat(b',') {
                        continue 'value;
                    }
                    if !p.eat(b']') {
                        fail!("expected ',' or ']'");
                    }
                    open.pop();
                    cur = open_recs.pop().unwrap_or(0);
                    v = Value::Object(a);
                }
            }
        }
    }
}

/// InternalizeJSONProperty (25.5.1.1, with json-parse-with-source): the reviver's third
/// argument is a context, with the source text of a primitive the reviver has not replaced.
fn internalize(agent: &mut Agent, holder: ObjRef, name: PropertyKey, reviver: Value, text: &[u16], recs: &Records, rec: Option<usize>) -> JsResult<Value> {
    agent.check_native_stack()?;
    let val = agent.get_prop(holder, name)?;
    let op = agent.intrinsics.object_prototype;
    let context = agent.new_object(Some(op));
    let rec = rec.filter(|&r| agent.same_value(recs.0[r].value, val));
    if let Some(r) = rec {
        if let (Some((a, b)), false) = (recs.0[r].src, matches!(val, Value::Object(_))) {
            let src = agent.heap.alloc_units(&text[a..b]);
            let ks = agent.heap.key("source");
            agent.create_data_property_or_throw(context, ks, Value::String(src))?;
        }
    }
    if let Value::Object(o) = val {
        let keys: Vec<PropertyKey> = if super::array::is_array(agent, val)? {
            let len = agent.length_of_array_like(o)?;
            let mut ks = Vec::new();
            let mut i = 0.0;
            while i < len {
                agent.native_step()?;
                ks.push(agent.to_property_key(Value::Number(i))?);
                i += 1.0;
            }
            ks
        } else {
            enumerable_own_keys(agent, o)?
        };
        for (i, k) in keys.into_iter().enumerate() {
            agent.native_step()?;
            let child = rec.and_then(|r| {
                let r = &recs.0[r];
                match k {
                    _ if !r.elements.is_empty() => r.elements.get(i).copied(),
                    k => r.entries.get(&k).copied(),
                }
            });
            let e = internalize(agent, o, k, reviver, text, recs, child)?;
            if e.is_undefined() {
                agent.delete(o, k)?;
            } else {
                agent.create_data_property(o, k, e)?;
            }
        }
    }
    let nv = agent.heap.key_to_value(name);
    agent.call(reviver, Value::Object(holder), &[nv, val, Value::Object(context)])
}

/// JSON.parse (25.5.1).
fn parse(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = agent.to_string(arg(args, 0))?;
    let units = agent.heap.units_of(s).to_vec();
    let reviver = arg(args, 1);
    if !agent.is_callable(reviver) {
        return parse_text(agent, &units);
    }
    let mut recs = Records::default();
    let v = parse_text_with(agent, &units, Some(&mut recs))?;
    let root = agent.new_plain_object();
    let empty = agent.names.empty;
    let k = agent.to_property_key(Value::String(empty))?;
    agent.create_data_property_or_throw(root, k, v)?;
    // The root's record is the first added: the root starts the text.
    let top = (!recs.0.is_empty()).then_some(0);
    internalize(agent, root, k, reviver, &units, &recs, top)
}

/// JSON.rawJSON (text): a frozen null-prototype object whose "rawJSON" is the text of one
/// JSON primitive, written as it is by stringify.
fn raw_json(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = agent.to_string(arg(args, 0))?;
    let units = agent.heap.units_of(s).to_vec();
    let edge = |c: Option<&u16>| matches!(c, None | Some(0x09 | 0x0A | 0x0D | 0x20));
    if edge(units.first()) || edge(units.last()) {
        return Err(agent.syntax_error("JSON.rawJSON: the text is empty or starts or ends with white space"));
    }
    if matches!(units[0], 0x7B | 0x5B) {
        return Err(agent.syntax_error("JSON.rawJSON: the text must be a primitive, not an object or array"));
    }
    parse_text(agent, &units)?;
    let o = agent.new_object_of(None, ObjectKind::RawJSON);
    let kr = agent.heap.key("rawJSON");
    agent.create_data_property_or_throw(o, kr, Value::String(s))?;
    agent.set_integrity_level(o, true)?;
    Ok(Value::Object(o))
}

/// JSON.isRawJSON (O).
fn is_raw_json(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(matches!(arg(args, 0), Value::Object(o) if matches!(agent.heap.obj(o).kind, ObjectKind::RawJSON))))
}

// ---------------------------------------------------------------------------- stringify

struct State {
    replacer: Option<Value>,
    keys: Option<Vec<PropertyKey>>,
    gap: Vec<u16>,
    indent: Vec<u16>,
    stack: HashSet<ObjRef>,
}

fn push_str(out: &mut Vec<u16>, s: &str) {
    out.extend(s.encode_utf16());
}

/// SerializeJSONProperty (25.5.2.2): appends the text of `holder[key]`, or gives false
/// (undefined: nothing to write).
fn serialize_property(agent: &mut Agent, st: &mut State, key: PropertyKey, holder: ObjRef, out: &mut Vec<u16>) -> JsResult<bool> {
    agent.native_step()?;
    let mut value = agent.get_prop(holder, key)?;
    if matches!(value, Value::Object(_) | Value::BigInt(_)) {
        let kt = agent.heap.key("toJSON");
        let f = agent.get_v(value, kt)?;
        if agent.is_callable(f) {
            let kv = agent.heap.key_to_value(key);
            value = agent.call(f, value, &[kv])?;
        }
    }
    if let Some(r) = st.replacer {
        let kv = agent.heap.key_to_value(key);
        value = agent.call(r, Value::Object(holder), &[kv, value])?;
    }
    if let Value::Object(o) = value {
        if matches!(agent.heap.obj(o).kind, ObjectKind::RawJSON) {
            let kr = agent.heap.key("rawJSON");
            let raw = agent.get_prop(o, kr)?;
            let r = agent.to_string(raw)?;
            out.extend(agent.heap.units_of(r).iter());
            return Ok(true);
        }
        match agent.heap.obj(o).kind {
            ObjectKind::Primitive(Value::Number(_)) => value = Value::Number(agent.to_number(value)?),
            ObjectKind::Primitive(Value::String(_)) => value = Value::String(agent.to_string(value)?),
            ObjectKind::Primitive(p @ (Value::Bool(_) | Value::BigInt(_))) => value = p,
            _ => {}
        }
    }
    match value {
        Value::Null => push_str(out, "null"),
        Value::Bool(b) => push_str(out, if b { "true" } else { "false" }),
        Value::String(s) => {
            let u = agent.heap.units_of(s).to_vec();
            quote_json(&u, out);
        }
        Value::Number(n) if n.is_finite() => {
            let s = agent.to_string(value)?;
            out.extend(agent.heap.units_of(s).iter());
        }
        Value::Number(_) => push_str(out, "null"),
        Value::BigInt(_) => return Err(agent.type_error("Do not know how to serialize a BigInt")),
        Value::Object(o) if !agent.is_callable(value) => {
            if super::array::is_array(agent, value)? {
                serialize_array(agent, st, o, out)?;
            } else {
                serialize_object(agent, st, o, out)?;
            }
        }
        _ => return Ok(false),
    }
    if out.len() > MAX_STRING_LENGTH {
        return Err(agent.range_error("Invalid string length"));
    }
    Ok(true)
}

fn enter(agent: &mut Agent, st: &mut State, o: ObjRef) -> JsResult<Vec<u16>> {
    agent.check_native_stack()?;
    if !st.stack.insert(o) {
        return Err(agent.type_error("Converting a circular structure to JSON"));
    }
    let stepback = st.indent.clone();
    st.indent.extend_from_slice(&st.gap.clone());
    Ok(stepback)
}

/// Closes the members written into `out` from `start` (each after a ','-less separator).
fn close(st: &State, out: &mut Vec<u16>, parts: Vec<Vec<u16>>, stepback: &[u16], open: char, close: char) {
    out.push(open as u16);
    if !parts.is_empty() {
        let n = parts.len();
        for (i, p) in parts.into_iter().enumerate() {
            if !st.gap.is_empty() {
                out.push(b'\n' as u16);
                out.extend_from_slice(&st.indent);
            }
            out.extend(p);
            if i + 1 < n {
                out.push(b',' as u16);
            }
        }
        if !st.gap.is_empty() {
            out.push(b'\n' as u16);
            out.extend_from_slice(stepback);
        }
    }
    out.push(close as u16);
}

/// SerializeJSONObject (25.5.2.5).
fn serialize_object(agent: &mut Agent, st: &mut State, o: ObjRef, out: &mut Vec<u16>) -> JsResult<()> {
    let stepback = enter(agent, st, o)?;
    let keys = match &st.keys {
        Some(k) => k.clone(),
        None => enumerable_own_keys(agent, o)?,
    };
    let mut parts = Vec::new();
    for k in keys {
        let mut p = Vec::new();
        let ku: Vec<u16> = match agent.heap.key_to_value(k) {
            Value::String(ks) => agent.heap.units_of(ks).to_vec(),
            _ => unreachable!("enumerable own keys and property lists are strings"),
        };
        quote_json(&ku, &mut p);
        p.push(b':' as u16);
        if !st.gap.is_empty() {
            p.push(b' ' as u16);
        }
        if serialize_property(agent, st, k, o, &mut p)? {
            parts.push(p);
        }
    }
    st.stack.remove(&o);
    close(st, out, parts, &stepback, '{', '}');
    st.indent = stepback;
    Ok(())
}

/// SerializeJSONArray (25.5.2.6).
fn serialize_array(agent: &mut Agent, st: &mut State, a: ObjRef, out: &mut Vec<u16>) -> JsResult<()> {
    let stepback = enter(agent, st, a)?;
    let len = agent.length_of_array_like(a)?;
    let mut parts = Vec::new();
    let mut i = 0.0;
    while i < len {
        let k = agent.to_property_key(Value::Number(i))?;
        let mut p = Vec::new();
        if !serialize_property(agent, st, k, a, &mut p)? {
            push_str(&mut p, "null");
        }
        parts.push(p);
        i += 1.0;
    }
    st.stack.remove(&a);
    close(st, out, parts, &stepback, '[', ']');
    st.indent = stepback;
    Ok(())
}

/// JSON.stringify (25.5.2).
fn stringify(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (value, replacer, mut space) = (arg(args, 0), arg(args, 1), arg(args, 2));
    let mut st = State { replacer: None, keys: None, gap: Vec::new(), indent: Vec::new(), stack: HashSet::new() };
    if let Value::Object(r) = replacer {
        if agent.is_callable(replacer) {
            st.replacer = Some(replacer);
        } else if super::array::is_array(agent, replacer)? {
            let len = agent.length_of_array_like(r)?;
            let mut keys: Vec<PropertyKey> = Vec::new();
            let mut seen: HashSet<PropertyKey> = HashSet::new();
            let mut k = 0.0;
            while k < len {
                agent.native_step()?;
                let pk = agent.to_property_key(Value::Number(k))?;
                let v = agent.get_prop(r, pk)?;
                let item = match v {
                    Value::String(_) | Value::Number(_) => Some(v),
                    Value::Object(o)
                        if matches!(agent.heap.obj(o).kind, ObjectKind::Primitive(Value::String(_) | Value::Number(_))) =>
                    {
                        Some(Value::String(agent.to_string(v)?))
                    }
                    _ => None,
                };
                if let Some(item) = item {
                    let s = agent.to_string(item)?;
                    let key = agent.to_property_key(Value::String(s))?;
                    if seen.insert(key) {
                        keys.push(key);
                    }
                }
                k += 1.0;
            }
            st.keys = Some(keys);
        }
    }
    if let Value::Object(o) = space {
        match agent.heap.obj(o).kind {
            ObjectKind::Primitive(Value::Number(_)) => space = Value::Number(agent.to_number(space)?),
            ObjectKind::Primitive(Value::String(_)) => space = Value::String(agent.to_string(space)?),
            _ => {}
        }
    }
    match space {
        Value::Number(_) => {
            let n = agent.to_integer_or_infinity(space)?.min(10.0);
            if n >= 1.0 {
                st.gap = vec![b' ' as u16; n as usize];
            }
        }
        Value::String(s) => st.gap = agent.heap.units_of(s).iter().take(10).collect(),
        _ => {}
    }
    let wrapper = agent.new_plain_object();
    let empty = agent.names.empty;
    let k = agent.to_property_key(Value::String(empty))?;
    agent.create_data_property_or_throw(wrapper, k, value)?;
    let mut out = Vec::new();
    if !serialize_property(agent, &mut st, k, wrapper, &mut out)? {
        return Ok(Value::Undefined);
    }
    Ok(Value::String(agent.heap.alloc_units(&out)))
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let json = agent.new_plain_object();
    agent.define_builtin(json, "parse", parse as NativeFn, 2);
    agent.define_builtin(json, "stringify", stringify, 3);
    agent.define_builtin(json, "rawJSON", raw_json, 1);
    agent.define_builtin(json, "isRawJSON", is_raw_json, 1);
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let t = agent.string("JSON");
    agent.heap.own_put(json, tag, Attrs::data(false, false, true), PropValue::Data(t));
    agent.define_value(g, "JSON", Value::Object(json), Attrs::data(true, false, true));
}
