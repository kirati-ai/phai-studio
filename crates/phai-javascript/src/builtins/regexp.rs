//! RegExp (ECMA-262 22.2.4-22.2.9, Annex B.2.4): the constructor, RegExpBuiltinExec, the flag
//! accessors, @@match / @@matchAll / @@replace / @@search / @@split, the RegExp String Iterator,
//! RegExp.escape and Annex B's compile. Matching is `regex_engine`'s; a match that passes its
//! step or memory bound is a RangeError here, never a hang.
//!
//! Compiled patterns are kept in a small cache on the agent (by source and flags), so a
//! literal in a loop compiles once.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use std::sync::Arc;

use crate::regex_engine::{self, CompileError, Limit, Regex, Text};
use crate::runtime::string::Units;
use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::{Handle, ObjRef, StrRef};
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::string::MAX_STRING_LENGTH;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// A RegExp's internal slots: [[RegExpMatcher]] (None until RegExpInitialize),
/// [[OriginalSource]] and [[OriginalFlags]].
pub struct RegExpData {
    pub re: Option<Arc<Regex>>,
    /// [[LegacyFeaturesEnabled]]: made by its realm's %RegExp% itself (not a subclass).
    pub legacy: bool,
    pub source: Value,
    pub flags: Value,
}

impl RegExpData {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        self.source.trace(out);
        self.flags.trace(out);
    }
}

/// A RegExp String Iterator's slots (22.2.9).
pub struct RxIter {
    pub r: ObjRef,
    pub s: Value,
    pub global: bool,
    pub unicode: bool,
    pub done: bool,
}

impl RxIter {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        out.push(self.r.0);
        self.s.trace(out);
    }
}

/// How many compiled patterns the cache keeps.
const CACHE: usize = 64;

fn units(agent: &mut Agent, s: StrRef) -> Vec<u16> {
    agent.heap.units_of(s).to_vec()
}

fn new_str(agent: &mut Agent, u: &[u16]) -> JsResult<Value> {
    if u.len() > MAX_STRING_LENGTH {
        return Err(agent.range_error("Invalid string length"));
    }
    Ok(Value::String(agent.heap.alloc_units(u)))
}

/// `s[a..b]` as a new string, copying only those units.
fn substring(agent: &mut Agent, s: StrRef, a: usize, b: usize) -> JsResult<Value> {
    let len = agent.heap.str_len(s);
    let b = b.min(len);
    let a = a.min(b);
    let part: Vec<u16> = match agent.heap.units_of(s) {
        Units::Latin1(x) => x[a..b].iter().map(|&c| c as u16).collect(),
        Units::Utf16(u) => u[a..b].to_vec(),
    };
    new_str(agent, &part)
}

fn to_length(agent: &mut Agent, v: Value) -> JsResult<f64> {
    let n = agent.to_number(v)?;
    Ok(crate::runtime::number::to_length(n))
}

fn key(agent: &mut Agent, s: &str) -> PropertyKey {
    agent.heap.key(s)
}

fn data(agent: &Agent, o: ObjRef) -> Option<&RegExpData> {
    match &agent.heap.obj(o).kind {
        ObjectKind::RegExp(d) => Some(d),
        _ => None,
    }
}

pub fn is_regexp_object(agent: &Agent, v: Value) -> bool {
    matches!(v, Value::Object(o) if data(agent, o).is_some())
}

/// The compiled pattern, from the cache or newly.
fn compiled(agent: &mut Agent, pattern: &[u16], flags: &str) -> JsResult<Arc<Regex>> {
    if let Some((_, _, re)) = agent.regex_cache.iter().find(|(p, f, _)| p == pattern && f == flags) {
        return Ok(re.clone());
    }
    match regex_engine::compile(pattern, flags, true) {
        Ok(re) => {
            let re = Arc::new(re);
            if agent.regex_cache.len() >= CACHE {
                agent.regex_cache.remove(0);
            }
            agent.regex_cache.push((pattern.to_vec(), flags.to_string(), re.clone()));
            Ok(re)
        }
        Err(CompileError::Syntax(m)) => Err(agent.syntax_error(&format!("Invalid regular expression: {m}"))),
        Err(CompileError::Unsupported(m)) => Err(agent.abort_unsupported(m)),
    }
}

/// RegExpAlloc (22.2.3.2).
fn alloc(agent: &mut Agent, nt: ObjRef) -> JsResult<ObjRef> {
    let rp = agent.intrinsics.regexp_prototype;
    let proto = super::array::proto_from_ctor(agent, Some(nt), rp)?;
    let legacy = agent.intrinsics.regexp_constructor == Some(nt);
    let o = agent.new_object_of(
        Some(proto),
        ObjectKind::RegExp(Box::new(RegExpData { re: None, legacy, source: Value::Undefined, flags: Value::Undefined })),
    );
    let k = key(agent, "lastIndex");
    agent.heap.own_put(o, k, Attrs::data(true, false, false), PropValue::Data(Value::Number(0.0)));
    Ok(o)
}

/// RegExpInitialize (22.2.3.3).
fn initialize(agent: &mut Agent, o: ObjRef, pattern: Value, flags: Value) -> JsResult<Value> {
    let p = if pattern.is_undefined() { agent.names.empty } else { agent.to_string(pattern)? };
    let f = if flags.is_undefined() { agent.names.empty } else { agent.to_string(flags)? };
    let pu = units(agent, p);
    let fs = agent.heap.to_rust_string(f);
    if regex_engine::Flags::parse(&fs).is_none() {
        return Err(agent.syntax_error(&format!("Invalid regular expression flags '{fs}'")));
    }
    let re = compiled(agent, &pu, &fs)?;
    if let ObjectKind::RegExp(d) = &mut agent.heap.obj_mut(o).kind {
        d.re = Some(re);
        d.source = Value::String(p);
        d.flags = Value::String(f);
    }
    let k = key(agent, "lastIndex");
    agent.set_prop(o, k, Value::Number(0.0), true)?;
    Ok(Value::Object(o))
}

/// RegExpCreate (22.2.3.1), with %RegExp% as the new target.
pub fn regexp_create(agent: &mut Agent, pattern: Value, flags: Value) -> JsResult<ObjRef> {
    let c = agent.intrinsics.regexp_constructor.expect("RegExp is installed");
    let o = alloc(agent, c)?;
    initialize(agent, o, pattern, flags)?;
    Ok(o)
}

/// A RegExp literal's evaluation (13.2.7.3): its source and flags, already checked.
pub fn literal(agent: &mut Agent, pattern: StrRef, flags: StrRef) -> JsResult<Value> {
    let c = agent.intrinsics.regexp_constructor.expect("RegExp is installed");
    let o = alloc(agent, c)?;
    initialize(agent, o, Value::String(pattern), Value::String(flags))
}

/// IsRegExp (7.2.6).
pub fn is_regexp(agent: &mut Agent, v: Value) -> JsResult<bool> {
    let Value::Object(o) = v else { return Ok(false) };
    let km = PropertyKey::Symbol(agent.symbols.match_);
    let m = agent.get_prop(o, km)?;
    if !m.is_undefined() {
        return Ok(agent.to_boolean(m));
    }
    Ok(data(agent, o).is_some())
}

/// The RegExp constructor (22.2.4.1).
fn regexp_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let (pattern, flags) = (arg(args, 0), arg(args, 1));
    let pattern_is_regexp = is_regexp(agent, pattern)?;
    let active = agent.intrinsics.regexp_constructor.expect("RegExp is installed");
    let new_target = match nt {
        Some(n) => n,
        None => {
            if pattern_is_regexp && flags.is_undefined() {
                let Value::Object(po) = pattern else { unreachable!() };
                let kc = agent.names.constructor;
                let pc = agent.get_prop(po, kc)?;
                if matches!(pc, Value::Object(x) if x == active) {
                    return Ok(pattern);
                }
            }
            active
        }
    };
    let (p, f) = match pattern {
        Value::Object(po) if data(agent, po).is_some_and(|d| d.re.is_some()) => {
            let d = data(agent, po).unwrap();
            let src = d.source;
            let fl = if flags.is_undefined() { d.flags } else { flags };
            (src, fl)
        }
        Value::Object(po) if pattern_is_regexp => {
            let ks = key(agent, "source");
            let src = agent.get_prop(po, ks)?;
            let fl = if flags.is_undefined() {
                let kf = key(agent, "flags");
                agent.get_prop(po, kf)?
            } else {
                flags
            };
            (src, fl)
        }
        _ => (pattern, flags),
    };
    let o = alloc(agent, new_target)?;
    initialize(agent, o, p, f)
}

fn throw_limit(agent: &mut Agent, l: Limit) -> Value {
    match l {
        Limit::Host => agent.range_error("the script was stopped"),
        _ => agent.range_error("regular expression too complex (it would backtrack too long)"),
    }
}

/// RegExpBuiltinExec (22.2.7.2).
fn builtin_exec(agent: &mut Agent, r: ObjRef, s: StrRef) -> JsResult<Value> {
    let kl = key(agent, "lastIndex");
    let li = agent.get_prop(r, kl)?;
    let mut last_index = to_length(agent, li)?;
    let Some(re) = data(agent, r).and_then(|d| d.re.clone()) else {
        return Err(agent.type_error("RegExp.prototype.exec called on an uninitialized RegExp"));
    };
    let f = re.flags;
    let (global, sticky, has_indices) = (f.g, f.y, f.d);
    if !global && !sticky {
        last_index = 0.0;
    }
    // The string is read where the heap keeps it: a global regexp run over a long string
    // copies only what it matches, never the whole string at each exec.
    agent.heap.flatten(s);
    let len = agent.heap.str_len(s);
    if last_index > len as f64 {
        if global || sticky {
            agent.set_prop(r, kl, Value::Number(0.0), true)?;
        }
        return Ok(Value::Null);
    }
    let max = agent.regex_step_limit;
    let result = {
        let (heap, vm) = (&agent.heap, &mut agent.vm);
        let text = match heap.units(s) {
            Units::Latin1(b) => Text::Latin1(b),
            Units::Utf16(u) => Text::Utf16(u),
        };
        // native_step's checks, on the fields the text does not borrow.
        let mut tick = || {
            if let Some(b) = vm.step_budget.as_mut() {
                if *b == 0 {
                    return false;
                }
                *b -= 1;
            }
            !heap.far_past_limit()
        };
        re.exec_limited(text, last_index as usize, sticky, max, &mut tick)
    };
    let caps = match result {
        Ok(Some(c)) => c,
        Ok(None) => {
            if global || sticky {
                agent.set_prop(r, kl, Value::Number(0.0), true)?;
            }
            return Ok(Value::Null);
        }
        Err(Limit::Host) => {
            agent.native_step()?;
            return Err(throw_limit(agent, Limit::Host));
        }
        Err(l) => return Err(throw_limit(agent, l)),
    };
    let (start, end) = (caps[0] as usize, caps[1] as usize);
    if global || sticky {
        agent.set_prop(r, kl, Value::Number(end as f64), true)?;
    }
    // The legacy statics: kept by a RegExp of this realm made by %RegExp%, else made unusable.
    if agent.realm_of(r) == agent.current_realm() {
        let legacy = data(agent, r).is_some_and(|d| d.legacy);
        update_legacy(agent, legacy.then_some((s, &caps)))?;
    }
    let n = re.captures as usize;
    let a = agent.array_create((n + 1) as f64, None)?;
    let ki = key(agent, "index");
    agent.create_data_property_or_throw(a, ki, Value::Number(start as f64))?;
    let kin = key(agent, "input");
    agent.create_data_property_or_throw(a, kin, Value::String(s))?;
    let m0 = substring(agent, s, start, end)?;
    agent.create_data_property_or_throw(a, PropertyKey::Index(0), m0)?;
    let has_groups = !re.names.is_empty();
    let groups = if has_groups { Value::Object(agent.new_object(None)) } else { Value::Undefined };
    let kg = key(agent, "groups");
    agent.create_data_property_or_throw(a, kg, groups)?;
    // Each name is given by the group of it that took part (22.2.7.2 step 33.e).
    let mut matched_names = vec![false; re.names.len()];
    let mut name_of: Vec<Option<usize>> = vec![None; n + 1];
    for i in 1..=n {
        let (cs, ce) = (caps[2 * i], caps[2 * i + 1]);
        let v = if cs < 0 || ce < 0 { Value::Undefined } else { substring(agent, s, cs as usize, ce as usize)? };
        agent.create_data_property_or_throw(a, PropertyKey::Index(i as u32), v)?;
        if let Some(k) = re.group_name.get(i).copied().flatten() {
            if !matched_names[k] {
                if !v.is_undefined() {
                    matched_names[k] = true;
                }
                name_of[i] = Some(k);
                let name: String = re.names[k].0.iter().filter_map(|&c| char::from_u32(c)).collect();
                let nk = agent.heap.key(&name);
                if let Value::Object(g) = groups {
                    agent.create_data_property_or_throw(g, nk, v)?;
                }
            }
        }
    }
    if has_indices {
        // MakeMatchIndicesIndexPairArray (22.2.7.8).
        let ia = agent.array_create((n + 1) as f64, None)?;
        let igroups = if has_groups { Value::Object(agent.new_object(None)) } else { Value::Undefined };
        agent.create_data_property_or_throw(ia, kg, igroups)?;
        for i in 0..=n {
            let (cs, ce) = (caps[2 * i], caps[2 * i + 1]);
            let pair = if cs < 0 || ce < 0 {
                Value::Undefined
            } else {
                Value::Object(agent.create_array_from_list(&[Value::Number(cs as f64), Value::Number(ce as f64)]))
            };
            agent.create_data_property_or_throw(ia, PropertyKey::Index(i as u32), pair)?;
            if let (Some(k), Value::Object(g)) = (name_of.get(i).copied().flatten(), igroups) {
                let name: String = re.names[k].0.iter().filter_map(|&c| char::from_u32(c)).collect();
                let nk = agent.heap.key(&name);
                agent.create_data_property_or_throw(g, nk, pair)?;
            }
        }
        let kd = key(agent, "indices");
        agent.create_data_property_or_throw(a, kd, Value::Object(ia))?;
    }
    Ok(Value::Object(a))
}

/// RegExpExec (22.2.7.1).
pub fn regexp_exec(agent: &mut Agent, r: ObjRef, s: StrRef) -> JsResult<Value> {
    let ke = key(agent, "exec");
    let exec = agent.get_prop(r, ke)?;
    if agent.is_callable(exec) {
        let result = agent.call(exec, Value::Object(r), &[Value::String(s)])?;
        if !matches!(result, Value::Object(_) | Value::Null) {
            return Err(agent.type_error("exec must return an object or null"));
        }
        return Ok(result);
    }
    if data(agent, r).is_none() {
        return Err(agent.type_error("RegExp exec method called on an incompatible receiver"));
    }
    builtin_exec(agent, r, s)
}

fn this_obj(agent: &mut Agent, this: Value, name: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) => Ok(o),
        _ => Err(agent.type_error(&format!("RegExp.prototype.{name} called on a non-object"))),
    }
}

/// RegExp.prototype.exec (22.2.6.2).
fn exec(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = match this {
        Value::Object(o) if data(agent, o).is_some() => o,
        _ => return Err(agent.type_error("RegExp.prototype.exec called on an incompatible receiver")),
    };
    let s = agent.to_string(arg(args, 0))?;
    builtin_exec(agent, r, s)
}

/// RegExp.prototype.test (22.2.6.16).
fn test(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = this_obj(agent, this, "test")?;
    let s = agent.to_string(arg(args, 0))?;
    Ok(Value::Bool(!matches!(regexp_exec(agent, r, s)?, Value::Null)))
}

/// RegExp.prototype.toString (22.2.6.17).
fn to_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = this_obj(agent, this, "toString")?;
    let ks = key(agent, "source");
    let src = agent.get_prop(r, ks)?;
    let src = agent.to_string(src)?;
    let kf = key(agent, "flags");
    let fl = agent.get_prop(r, kf)?;
    let fl = agent.to_string(fl)?;
    let mut out = vec![b'/' as u16];
    out.extend(units(agent, src));
    out.push(b'/' as u16);
    out.extend(units(agent, fl));
    new_str(agent, &out)
}

/// get RegExp.prototype.flags (22.2.6.4).
fn get_flags(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = this_obj(agent, this, "flags")?;
    let mut out = String::new();
    for (name, c) in [
        ("hasIndices", 'd'),
        ("global", 'g'),
        ("ignoreCase", 'i'),
        ("multiline", 'm'),
        ("dotAll", 's'),
        ("unicode", 'u'),
        ("unicodeSets", 'v'),
        ("sticky", 'y'),
    ] {
        let k = key(agent, name);
        let v = agent.get_prop(r, k)?;
        if agent.to_boolean(v) {
            out.push(c);
        }
    }
    Ok(agent.string(&out))
}

/// The flag accessors (22.2.6.3 and the others): RegExpHasFlag.
fn has_flag(agent: &mut Agent, this: Value, c: char, name: &str) -> JsResult<Value> {
    let Value::Object(r) = this else {
        return Err(agent.type_error(&format!("RegExp.prototype.{name} getter called on a non-object")));
    };
    match data(agent, r) {
        Some(d) => {
            let fl = d.flags;
            let Value::String(s) = fl else { return Ok(Value::Undefined) };
            Ok(Value::Bool(agent.heap.to_rust_string(s).contains(c)))
        }
        None if r == agent.intrinsics.regexp_prototype => Ok(Value::Undefined),
        None => Err(agent.type_error(&format!("RegExp.prototype.{name} getter called on an incompatible receiver"))),
    }
}

macro_rules! flag_getters {
    ($($f:ident, $c:expr, $n:expr;)*) => {
        $(fn $f(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            has_flag(agent, this, $c, $n)
        })*
    };
}

flag_getters! {
    get_has_indices, 'd', "hasIndices";
    get_global, 'g', "global";
    get_ignore_case, 'i', "ignoreCase";
    get_multiline, 'm', "multiline";
    get_dot_all, 's', "dotAll";
    get_unicode, 'u', "unicode";
    get_unicode_sets, 'v', "unicodeSets";
    get_sticky, 'y', "sticky";
}

/// get RegExp.prototype.source (22.2.6.13) with EscapeRegExpPattern (22.2.6.13.1).
fn get_source(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(r) = this else { return Err(agent.type_error("RegExp.prototype.source getter called on a non-object")) };
    let src = match data(agent, r) {
        Some(d) => d.source,
        None if r == agent.intrinsics.regexp_prototype => return Ok(agent.string("(?:)")),
        None => return Err(agent.type_error("RegExp.prototype.source getter called on an incompatible receiver")),
    };
    let Value::String(s) = src else { return Ok(agent.string("(?:)")) };
    let u = units(agent, s);
    if u.is_empty() {
        return Ok(agent.string("(?:)"));
    }
    let mut out = Vec::with_capacity(u.len());
    let (mut escaped, mut class) = (false, false);
    for &c in &u {
        match c {
            0x0A => out.extend("\\n".encode_utf16()),
            0x0D => out.extend("\\r".encode_utf16()),
            0x2028 => out.extend("\\u2028".encode_utf16()),
            0x2029 => out.extend("\\u2029".encode_utf16()),
            0x2F if !escaped && !class => out.extend("\\/".encode_utf16()),
            _ => out.push(c),
        }
        if !escaped {
            if c == b'[' as u16 {
                class = true;
            } else if c == b']' as u16 {
                class = false;
            }
        }
        escaped = !escaped && c == b'\\' as u16;
    }
    new_str(agent, &out)
}

/// AdvanceStringIndex (22.2.7.3).
fn advance(s: &[u16], i: f64, unicode: bool) -> f64 {
    if !unicode || i + 1.0 >= s.len() as f64 {
        return i + 1.0;
    }
    let k = i as usize;
    if (0xD800..0xDC00).contains(&s[k]) && (0xDC00..0xE000).contains(&s[k + 1]) {
        i + 2.0
    } else {
        i + 1.0
    }
}

fn flags_of(agent: &mut Agent, r: ObjRef) -> JsResult<Vec<u16>> {
    let kf = key(agent, "flags");
    let f = agent.get_prop(r, kf)?;
    let f = agent.to_string(f)?;
    Ok(units(agent, f))
}

fn has(f: &[u16], c: char) -> bool {
    f.contains(&(c as u16))
}

/// Sets lastIndex past an empty match (the @@match / @@replace / iterator step).
fn skip_empty(agent: &mut Agent, r: ObjRef, s: StrRef, unicode: bool) -> JsResult<()> {
    let kl = key(agent, "lastIndex");
    let li = agent.get_prop(r, kl)?;
    let this_index = to_length(agent, li)?;
    // Read in place (a Latin-1 string has no surrogate pairs): never a copy per empty match.
    let next = match agent.heap.units_of(s) {
        Units::Latin1(_) => this_index + 1.0,
        Units::Utf16(u) => advance(u, this_index, unicode),
    };
    agent.set_prop(r, kl, Value::Number(next), true)?;
    Ok(())
}

fn match_string(agent: &mut Agent, result: ObjRef) -> JsResult<StrRef> {
    let v = agent.get_prop(result, PropertyKey::Index(0))?;
    agent.to_string(v)
}

/// RegExp.prototype[@@match] (22.2.6.8).
fn symbol_match(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let rx = this_obj(agent, this, "[Symbol.match]")?;
    let s = agent.to_string(arg(args, 0))?;
    let flags = flags_of(agent, rx)?;
    if !has(&flags, 'g') {
        return regexp_exec(agent, rx, s);
    }
    let unicode = has(&flags, 'u') || has(&flags, 'v');
    let kl = key(agent, "lastIndex");
    agent.set_prop(rx, kl, Value::Number(0.0), true)?;
    let mut found: Vec<Value> = Vec::new();
    loop {
        agent.native_step()?;
        let result = regexp_exec(agent, rx, s)?;
        let Value::Object(res) = result else {
            return Ok(if found.is_empty() { Value::Null } else { Value::Object(agent.create_array_from_list(&found)) });
        };
        let m = match_string(agent, res)?;
        let empty = agent.heap.units_of(m).is_empty();
        found.push(Value::String(m));
        // The list grows as the matches do: past the largest array it is an error.
        if found.len() as u64 >= u32::MAX as u64 {
            return Err(agent.range_error("Invalid array length"));
        }
        if empty {
            skip_empty(agent, rx, s, unicode)?;
        }
    }
}

/// RegExp.prototype[@@search] (22.2.6.12).
fn symbol_search(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let rx = this_obj(agent, this, "[Symbol.search]")?;
    let s = agent.to_string(arg(args, 0))?;
    let kl = key(agent, "lastIndex");
    let prev = agent.get_prop(rx, kl)?;
    if !agent.same_value(prev, Value::Number(0.0)) {
        agent.set_prop(rx, kl, Value::Number(0.0), true)?;
    }
    let result = regexp_exec(agent, rx, s)?;
    let cur = agent.get_prop(rx, kl)?;
    if !agent.same_value(cur, prev) {
        agent.set_prop(rx, kl, prev, true)?;
    }
    match result {
        Value::Object(r) => {
            let ki = key(agent, "index");
            agent.get_prop(r, ki)
        }
        _ => Ok(Value::Number(-1.0)),
    }
}

/// RegExp.prototype[@@replace] (22.2.6.11).
fn symbol_replace(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let rx = this_obj(agent, this, "[Symbol.replace]")?;
    let s = agent.to_string(arg(args, 0))?;
    let su = units(agent, s);
    let mut replace_value = arg(args, 1);
    let functional = agent.is_callable(replace_value);
    if !functional {
        replace_value = Value::String(agent.to_string(replace_value)?);
    }
    let flags = flags_of(agent, rx)?;
    let global = has(&flags, 'g');
    let unicode = has(&flags, 'u') || has(&flags, 'v');
    let kl = key(agent, "lastIndex");
    if global {
        agent.set_prop(rx, kl, Value::Number(0.0), true)?;
    }
    let mut results: Vec<ObjRef> = Vec::new();
    loop {
        agent.native_step()?;
        let result = regexp_exec(agent, rx, s)?;
        let Value::Object(res) = result else { break };
        // Kept alive by the heap: what is born before a nested run (a user exec) is a root in it.
        results.push(res);
        if !global {
            break;
        }
        let m = match_string(agent, res)?;
        if agent.heap.units_of(m).is_empty() {
            skip_empty(agent, rx, s, unicode)?;
        }
    }
    let out = replace_results(agent, &su, &results, replace_value, functional)?;
    new_str(agent, &out)
}

fn replace_results(agent: &mut Agent, su: &[u16], results: &[ObjRef], replace_value: Value, functional: bool) -> JsResult<Vec<u16>> {
    let mut acc: Vec<u16> = Vec::new();
    let mut next_pos = 0usize;
    let kidx = key(agent, "index");
    let kg = key(agent, "groups");
    for &res in results {
        agent.native_step()?;
        let ncap = agent.length_of_array_like(res)?;
        let ncap = (ncap - 1.0).max(0.0) as usize;
        let matched = match_string(agent, res)?;
        let matched = units(agent, matched);
        let pos = agent.get_prop(res, kidx)?;
        let pos = agent.to_integer_or_infinity(pos)?;
        let position = pos.max(0.0).min(su.len() as f64) as usize;
        let mut captures: Vec<Value> = Vec::with_capacity(ncap);
        for n in 1..=ncap {
            let c = agent.get_prop(res, PropertyKey::Index(n as u32))?;
            let c = if c.is_undefined() { c } else { Value::String(agent.to_string(c)?) };
            captures.push(c);
        }
        let named = agent.get_prop(res, kg)?;
        let replacement: Vec<u16> = if functional {
            let mut call_args = vec![new_str(agent, &matched)?];
            call_args.extend_from_slice(&captures);
            call_args.push(Value::Number(position as f64));
            call_args.push(Value::String(agent.heap.alloc_units(su)));
            if !named.is_undefined() {
                call_args.push(named);
            }
            let r = agent.call(replace_value, Value::Undefined, &call_args)?;
            let r = agent.to_string(r)?;
            units(agent, r)
        } else {
            let named = if named.is_undefined() { named } else { Value::Object(agent.to_object(named)?) };
            let Value::String(t) = replace_value else { unreachable!() };
            let template = units(agent, t);
            super::string::get_substitution(agent, &matched, su, position, &captures, named, &template)?
        };
        if position >= next_pos {
            acc.extend_from_slice(&su[next_pos..position]);
            acc.extend_from_slice(&replacement);
            if acc.len() > MAX_STRING_LENGTH {
                return Err(agent.range_error("Invalid string length"));
            }
            next_pos = position + matched.len();
        }
    }
    if next_pos < su.len() {
        acc.extend_from_slice(&su[next_pos..]);
    }
    Ok(acc)
}

/// RegExp.prototype[@@split] (22.2.6.14).
fn symbol_split(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let rx = this_obj(agent, this, "[Symbol.split]")?;
    let s = agent.to_string(arg(args, 0))?;
    let default = Value::Object(agent.intrinsics.regexp_constructor.expect("RegExp"));
    let c = super::buffer::species_constructor(agent, rx, default)?;
    let flags = flags_of(agent, rx)?;
    let unicode = has(&flags, 'u') || has(&flags, 'v');
    let mut new_flags = flags.clone();
    if !has(&flags, 'y') {
        new_flags.push(b'y' as u16);
    }
    let nf = new_str(agent, &new_flags)?;
    let splitter = agent.construct(c, &[Value::Object(rx), nf], None)?;
    let Value::Object(splitter) = splitter else { return Err(agent.type_error("species constructor made no object")) };
    let limit = arg(args, 1);
    let lim = if limit.is_undefined() { u32::MAX } else { agent.to_uint32(limit)? };
    let a = agent.array_create(0.0, None)?;
    if lim == 0 {
        return Ok(Value::Object(a));
    }
    let su = units(agent, s);
    let size = su.len();
    if size == 0 {
        if matches!(regexp_exec(agent, splitter, s)?, Value::Null) {
            agent.create_data_property_or_throw(a, PropertyKey::Index(0), Value::String(s))?;
        }
        return Ok(Value::Object(a));
    }
    let kl = key(agent, "lastIndex");
    let mut length_a: u32 = 0;
    let (mut p, mut q) = (0usize, 0usize);
    while q < size {
        agent.native_step()?;
        agent.set_prop(splitter, kl, Value::Number(q as f64), true)?;
        let z = regexp_exec(agent, splitter, s)?;
        let Value::Object(z) = z else {
            q = advance(&su, q as f64, unicode) as usize;
            continue;
        };
        let li = agent.get_prop(splitter, kl)?;
        let e = to_length(agent, li)?.min(size as f64) as usize;
        if e == p {
            q = advance(&su, q as f64, unicode) as usize;
            continue;
        }
        let t = new_str(agent, &su[p..q.min(size)])?;
        agent.create_data_property_or_throw(a, PropertyKey::Index(length_a), t)?;
        length_a += 1;
        if length_a == lim {
            return Ok(Value::Object(a));
        }
        p = e;
        let n = agent.length_of_array_like(z)?;
        let n = (n - 1.0).max(0.0) as u64;
        for i in 1..=n {
            let cap = agent.get_prop(z, PropertyKey::Index(i as u32))?;
            agent.create_data_property_or_throw(a, PropertyKey::Index(length_a), cap)?;
            length_a += 1;
            if length_a == lim {
                return Ok(Value::Object(a));
            }
        }
        q = p;
    }
    let t = new_str(agent, &su[p.min(size)..])?;
    agent.create_data_property_or_throw(a, PropertyKey::Index(length_a), t)?;
    Ok(Value::Object(a))
}

/// RegExp.prototype[@@matchAll] (22.2.6.9).
fn symbol_match_all(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = this_obj(agent, this, "[Symbol.matchAll]")?;
    let s = agent.to_string(arg(args, 0))?;
    let default = Value::Object(agent.intrinsics.regexp_constructor.expect("RegExp"));
    let c = super::buffer::species_constructor(agent, r, default)?;
    let flags = flags_of(agent, r)?;
    let fv = new_str(agent, &flags)?;
    let matcher = agent.construct(c, &[Value::Object(r), fv], None)?;
    let Value::Object(matcher) = matcher else { return Err(agent.type_error("species constructor made no object")) };
    let kl = key(agent, "lastIndex");
    let li = agent.get_prop(r, kl)?;
    let li = to_length(agent, li)?;
    agent.set_prop(matcher, kl, Value::Number(li), true)?;
    let proto = agent.intrinsics.regexp_string_iterator_prototype;
    let it = RxIter { r: matcher, s: Value::String(s), global: has(&flags, 'g'), unicode: has(&flags, 'u') || has(&flags, 'v'), done: false };
    Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::RegExpStringIter(Box::new(it)))))
}

/// %RegExpStringIteratorPrototype%.next (22.2.9.2.1).
fn iter_next(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, r, s, global, unicode, done) = match this {
        Value::Object(o) => match &agent.heap.obj(o).kind {
            ObjectKind::RegExpStringIter(it) => (o, it.r, it.s, it.global, it.unicode, it.done),
            _ => return Err(agent.type_error("not a RegExp String Iterator")),
        },
        _ => return Err(agent.type_error("not a RegExp String Iterator")),
    };
    if done {
        return Ok(agent.iter_result(Value::Undefined, true));
    }
    let Value::String(sr) = s else { unreachable!() };
    let set_done = |agent: &mut Agent| {
        if let ObjectKind::RegExpStringIter(it) = &mut agent.heap.obj_mut(o).kind {
            it.done = true;
        }
    };
    let m = regexp_exec(agent, r, sr)?;
    let Value::Object(mo) = m else {
        set_done(agent);
        return Ok(agent.iter_result(Value::Undefined, true));
    };
    if !global {
        set_done(agent);
        return Ok(agent.iter_result(m, false));
    }
    let ms = match_string(agent, mo)?;
    if agent.heap.units_of(ms).is_empty() {
        skip_empty(agent, r, sr, unicode)?;
    }
    Ok(agent.iter_result(m, false))
}

/// RegExp.prototype.compile (B.2.4.1).
fn compile(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = match this {
        Value::Object(o) if data(agent, o).is_some() => o,
        _ => return Err(agent.type_error("RegExp.prototype.compile called on an incompatible receiver")),
    };
    // Annex B: only a RegExp of this realm that %RegExp% itself made.
    if agent.realm_of(o) != agent.current_realm() || !data(agent, o).is_some_and(|d| d.legacy) {
        return Err(agent.type_error("RegExp.prototype.compile called on a RegExp of a subclass or another realm"));
    }
    let (pattern, flags) = (arg(args, 0), arg(args, 1));
    let (p, f) = match pattern {
        Value::Object(po) if data(agent, po).is_some() => {
            if !flags.is_undefined() {
                return Err(agent.type_error("RegExp.prototype.compile: flags must be undefined with a RegExp"));
            }
            let d = data(agent, po).unwrap();
            (d.source, d.flags)
        }
        _ => (pattern, flags),
    };
    initialize(agent, o, p, f)
}

/// RegExp.escape (22.2.5.1).
fn escape(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::String(s) = arg(args, 0) else { return Err(agent.type_error("RegExp.escape needs a string")) };
    let u = units(agent, s);
    let mut out: Vec<u16> = Vec::with_capacity(u.len() * 2);
    let hex2 = |out: &mut Vec<u16>, c: u32| out.extend(format!("\\x{c:02x}").encode_utf16());
    let mut i = 0;
    while i < u.len() {
        let (c, len) = match (u[i], u.get(i + 1)) {
            (l @ 0xD800..=0xDBFF, Some(&t)) if (0xDC00..0xE000).contains(&t) => {
                (0x10000 + (((l as u32) - 0xD800) << 10) + (t as u32 - 0xDC00), 2)
            }
            (x, _) => (x as u32, 1),
        };
        let ch = char::from_u32(c);
        if i == 0 && ch.is_some_and(|x| x.is_ascii_alphanumeric()) {
            hex2(&mut out, c);
        } else if ch.is_some_and(|x| "^$\\.*+?()[]{}|/".contains(x)) {
            out.push(b'\\' as u16);
            out.push(c as u16);
        } else if let Some(e) = match c {
            9 => Some('t'),
            10 => Some('n'),
            11 => Some('v'),
            12 => Some('f'),
            13 => Some('r'),
            _ => None,
        } {
            out.push(b'\\' as u16);
            out.push(e as u16);
        } else if ch.is_some_and(|x| ",-=<>#&!%:;@~'`\"".contains(x))
            || ch.is_some_and(|x| crate::unicode::is_whitespace(x) || crate::unicode::is_line_terminator(x))
            || (0xD800..0xE000).contains(&c)
        {
            if c <= 0xFF {
                hex2(&mut out, c);
            } else {
                for k in 0..len {
                    out.extend(format!("\\u{:04x}", u[i + k]).encode_utf16());
                }
            }
        } else {
            out.extend_from_slice(&u[i..i + len]);
        }
        i += len;
    }
    new_str(agent, &out)
}

/// The legacy statics' slots, in this order: input, lastMatch, lastParen, leftContext,
/// rightContext, $1-$9.

/// UpdateLegacyRegExpStaticProperties, or (None) InvalidateLegacyRegExpStaticProperties. Only
/// the string and the match's positions are kept; each value is cut when it is read, so a
/// match never copies the rest of a long string.
fn update_legacy(agent: &mut Agent, m: Option<(StrRef, &Vec<i64>)>) -> JsResult<()> {
    let store = agent.intrinsics.regexp_legacy;
    let (input, caps) = match m {
        Some((s, caps)) => (Value::String(s), Some(caps.clone())),
        None => (Value::Undefined, None),
    };
    for name in ["input", "source"] {
        let k = agent.heap.key(name);
        agent.heap.own_put(store, k, Attrs::data(true, false, true), PropValue::Data(input));
    }
    let realm = agent.current_realm();
    agent.regexp_legacy_caps.insert(realm, caps);
    Ok(())
}

/// GetLegacyRegExpStaticProperty: `this` must be this realm's %RegExp%, the value not emptied.
fn legacy_get(agent: &mut Agent, this: Value, slot: usize) -> JsResult<Value> {
    if !matches!(this, Value::Object(t) if Some(t) == agent.intrinsics.regexp_constructor) {
        return Err(agent.type_error("RegExp legacy static accessor called on an incompatible receiver"));
    }
    let store = agent.intrinsics.regexp_legacy;
    let unavailable = |agent: &mut Agent| agent.type_error("RegExp legacy static property is not available");
    let k = agent.heap.key(if slot == 0 { "input" } else { "source" });
    let Value::String(src) = agent.get_prop(store, k)? else { return Err(unavailable(agent)) };
    if slot == 0 {
        return Ok(Value::String(src));
    }
    let realm = agent.current_realm();
    let caps = agent.regexp_legacy_caps.get(&realm).cloned().unwrap_or(Some(vec![0, 0]));
    let Some(caps) = caps else { return Err(unavailable(agent)) };
    let len = agent.heap.str_len(src);
    let (start, end) = (caps[0] as usize, caps[1] as usize);
    let n = caps.len() / 2 - 1;
    let cap = |agent: &mut Agent, i: usize| -> JsResult<Value> {
        match (caps.get(2 * i), caps.get(2 * i + 1)) {
            (Some(&a), Some(&b)) if i <= n && a >= 0 && b >= 0 => substring(agent, src, a as usize, b as usize),
            _ => Ok(Value::String(agent.names.empty)),
        }
    };
    match slot {
        1 => substring(agent, src, start, end),
        2 if n > 0 => cap(agent, n),
        2 => Ok(Value::String(agent.names.empty)),
        3 => substring(agent, src, 0, start),
        4 => substring(agent, src, end, len),
        k => cap(agent, k - 4),
    }
}

macro_rules! legacy_getters {
    ($($f:ident = $slot:expr;)*) => {
        $(fn $f(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            legacy_get(agent, this, $slot)
        })*
    };
}

legacy_getters! {
    legacy_input = 0;
    legacy_last_match = 1;
    legacy_last_paren = 2;
    legacy_left = 3;
    legacy_right = 4;
    legacy_1 = 5;
    legacy_2 = 6;
    legacy_3 = 7;
    legacy_4 = 8;
    legacy_5 = 9;
    legacy_6 = 10;
    legacy_7 = 11;
    legacy_8 = 12;
    legacy_9 = 13;
}

/// set RegExp.input (SetLegacyRegExpStaticProperty).
fn legacy_set_input(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !matches!(this, Value::Object(t) if Some(t) == agent.intrinsics.regexp_constructor) {
        return Err(agent.type_error("RegExp.input setter called on an incompatible receiver"));
    }
    let s = agent.to_string(arg(args, 0))?;
    let store = agent.intrinsics.regexp_legacy;
    let k = agent.heap.key("input");
    agent.heap.own_put(store, k, Attrs::data(true, false, true), PropValue::Data(Value::String(s)));
    Ok(Value::Undefined)
}

fn get_species(_: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(this)
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let wc = Attrs::data(true, false, true);
    let op = agent.intrinsics.object_prototype;
    let p = agent.new_object(Some(op));
    agent.intrinsics.regexp_prototype = p;
    let c = agent.new_native_function(regexp_ctor, "RegExp", 2, true);
    agent.intrinsics.regexp_constructor = Some(c);
    agent.link_constructor(c, p);
    agent.define_builtin(c, "escape", escape, 1);
    let sg = agent.new_native_function(get_species, "get [Symbol.species]", 0, false);
    let ks = PropertyKey::Symbol(agent.symbols.species);
    agent.heap.own_put(c, ks, Attrs::accessor(false, true), PropValue::Accessor { get: Some(sg), set: None });
    for (n, f, l) in [("compile", compile as NativeFn, 2), ("exec", exec, 1), ("test", test, 1), ("toString", to_string, 0)] {
        agent.define_builtin(p, n, f, l);
    }
    let getters: [(&str, NativeFn); 10] = [
        ("dotAll", get_dot_all),
        ("flags", get_flags),
        ("global", get_global),
        ("hasIndices", get_has_indices),
        ("ignoreCase", get_ignore_case),
        ("multiline", get_multiline),
        ("source", get_source),
        ("sticky", get_sticky),
        ("unicode", get_unicode),
        ("unicodeSets", get_unicode_sets),
    ];
    for (n, f) in getters {
        let gf = agent.new_native_function(f, &format!("get {n}"), 0, false);
        let k = agent.heap.key(n);
        agent.heap.own_put(p, k, Attrs::accessor(false, true), PropValue::Accessor { get: Some(gf), set: None });
    }
    let syms = [
        (agent.symbols.match_, "[Symbol.match]", symbol_match as NativeFn, 1),
        (agent.symbols.match_all, "[Symbol.matchAll]", symbol_match_all, 1),
        (agent.symbols.replace, "[Symbol.replace]", symbol_replace, 2),
        (agent.symbols.search, "[Symbol.search]", symbol_search, 1),
        (agent.symbols.split, "[Symbol.split]", symbol_split, 2),
    ];
    for (sym, name, f, l) in syms {
        let fo = agent.new_native_function(f, name, l, false);
        agent.heap.own_put(p, PropertyKey::Symbol(sym), wc, PropValue::Data(Value::Object(fo)));
    }
    agent.define_value(g, "RegExp", Value::Object(c), wc);
    // The legacy statics (Annex B RegExp legacy features): "" until a match. The store keeps
    // [[RegExpInput]] ("input") and the string matched ("source"); the positions are on the agent.
    let store = agent.new_object(None);
    agent.intrinsics.regexp_legacy = store;
    let empty = Value::String(agent.names.empty);
    for name in ["input", "source"] {
        let k = agent.heap.key(name);
        agent.heap.own_put(store, k, Attrs::data(true, false, true), PropValue::Data(empty));
    }
    let legacy: [(&str, &str, NativeFn); 14] = [
        ("input", "$_", legacy_input),
        ("lastMatch", "$&", legacy_last_match),
        ("lastParen", "$+", legacy_last_paren),
        ("leftContext", "$`", legacy_left),
        ("rightContext", "$'", legacy_right),
        ("$1", "", legacy_1),
        ("$2", "", legacy_2),
        ("$3", "", legacy_3),
        ("$4", "", legacy_4),
        ("$5", "", legacy_5),
        ("$6", "", legacy_6),
        ("$7", "", legacy_7),
        ("$8", "", legacy_8),
        ("$9", "", legacy_9),
    ];
    for (name, alias, f) in legacy {
        for n in [name, alias] {
            if n.is_empty() {
                continue;
            }
            let gf = agent.new_native_function(f, &format!("get {n}"), 0, false);
            let set = if name == "input" { Some(agent.new_native_function(legacy_set_input, &format!("set {n}"), 1, false)) } else { None };
            let k = agent.heap.key(n);
            agent.heap.own_put(c, k, Attrs::accessor(false, true), PropValue::Accessor { get: Some(gf), set });
        }
    }
    // %RegExpStringIteratorPrototype% (22.2.9.2).
    let ip = agent.intrinsics.iterator_prototype;
    let rsi = agent.new_object(Some(ip));
    agent.define_builtin(rsi, "next", iter_next, 0);
    let tag = agent.string("RegExp String Iterator");
    let kt = PropertyKey::Symbol(agent.symbols.to_string_tag);
    agent.heap.own_put(rsi, kt, Attrs::data(false, false, true), PropValue::Data(tag));
    agent.intrinsics.regexp_string_iterator_prototype = rsi;
}

#[cfg(test)]
mod tests {
    #[test]
    fn advance_index() {
        let s: Vec<u16> = "a\u{1F600}".encode_utf16().collect();
        assert_eq!(super::advance(&s, 1.0, true), 3.0);
        assert_eq!(super::advance(&s, 1.0, false), 2.0);
    }
}
