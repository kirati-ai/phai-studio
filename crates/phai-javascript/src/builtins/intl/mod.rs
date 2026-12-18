//! ECMA-402, the ECMAScript Internationalization API: the Intl object (8), the abstract
//! operations every service shares (9: CanonicalizeLocaleList, ResolveLocale, LookupMatcher,
//! SupportedLocales, GetOption and friends), and the services in the files beside this one.
//! The Unicode and CLDR work under them is `crate::intl`.
//!
//! Locales with data: Thai and English (`th`, `th-TH`, `en`, `en-US`, `en-GB`), with German
//! (`de`) for collation; any other request falls back to the default locale
//! ([`Agent::default_locale`], Thai unless the host says otherwise), as LookupMatcher does.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

pub mod collator;
pub mod locale_obj;
pub mod plural;
pub mod number;
pub mod segmenter;
pub mod datetime;
pub mod misc;
pub mod reltime;
pub mod duration;

use std::collections::HashMap;

use crate::intl::locale::{self, LanguageTag};
use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::{Handle, ObjRef};
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

pub(crate) fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// The slots of an Intl object.
pub enum IntlData {
    Collator(collator::CollatorData),
    Locale(Box<locale_obj::LocaleObj>),
    PluralRules(Box<plural::PluralRulesData>),
    NumberFormat(Box<number::NumberFormatData>),
    DateTimeFormat(Box<datetime::DateTimeFormatData>),
    Segmenter(Box<segmenter::SegmenterData>),
    Segments(Box<segmenter::SegmentsData>),
    SegmentIterator(Box<segmenter::SegmentIterData>),
    ListFormat(Box<misc::ListFormatData>),
    RelativeTimeFormat(Box<reltime::RelativeTimeFormatData>),
    DisplayNames(Box<misc::DisplayNamesData>),
    DurationFormat(Box<duration::DurationFormatData>),
}

pub struct IntlObject {
    pub data: IntlData,
    /// [[BoundCompare]] / [[BoundFormat]], made on first read.
    pub bound: Option<ObjRef>,
    /// Values the object holds (a Segments object's string and segmenter...).
    pub refs: Vec<Value>,
}

impl IntlObject {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        if let Some(b) = self.bound {
            out.push(b.0);
        }
        for v in &self.refs {
            v.trace(out);
        }
    }
}

/// The Intl object's data of `v` when it is of the kind `pick` accepts.
pub(crate) fn intl_of<T>(agent: &Agent, v: Value, pick: impl Fn(&IntlData) -> Option<&T>) -> Option<&T> {
    let Value::Object(o) = v else { return None };
    match &agent.heap.obj(o).kind {
        ObjectKind::Intl(d) => pick(&d.data),
        _ => None,
    }
}

pub(crate) fn intl_obj_mut(agent: &mut Agent, o: ObjRef) -> Option<&mut IntlObject> {
    match &mut agent.heap.obj_mut(o).kind {
        ObjectKind::Intl(d) => Some(d),
        _ => None,
    }
}

pub(crate) fn new_intl(agent: &mut Agent, proto: ObjRef, data: IntlData) -> ObjRef {
    agent.new_object_of(Some(proto), ObjectKind::Intl(Box::new(IntlObject { data, bound: None, refs: Vec::new() })))
}

// ---------------------------------------------------------------------------- locales

/// The locales with data, as the services see them (no Unicode extensions).
pub(crate) const AVAILABLE: &[&str] = &["en", "en-GB", "en-US", "th", "th-TH"];
pub(crate) const AVAILABLE_COLLATOR: &[&str] = &["de", "de-DE", "en", "en-GB", "en-US", "th", "th-TH"];

/// DefaultLocale (6.2.4): the host's, when it is one this engine has; else Thai.
pub(crate) fn default_locale(agent: &Agent) -> String {
    let d = locale::canonical_tag(&agent.default_locale).unwrap_or_default();
    let base = locale::parse(&d).map(|t| t.without_u().to_tag()).unwrap_or_default();
    if AVAILABLE.contains(&base.as_str()) {
        base
    } else {
        "th-TH".to_string()
    }
}

/// CanonicalizeLocaleList (9.2.1).
pub(crate) fn canonicalize_locale_list(agent: &mut Agent, locales: Value) -> JsResult<Vec<String>> {
    if locales.is_undefined() {
        return Ok(Vec::new());
    }
    let mut seen: Vec<String> = Vec::new();
    let o = match locales {
        Value::String(_) => {
            let a = agent.create_array_from_list(&[locales]);
            a
        }
        Value::Object(x) if locale_obj::locale_tag(agent, Value::Object(x)).is_some() => {
            agent.create_array_from_list(&[locales])
        }
        _ => agent.to_object(locales)?,
    };
    let len = agent.length_of_array_like(o)?;
    let mut k = 0f64;
    while k < len {
        agent.native_step()?;
        let pk = key_of(agent, k);
        if agent.has_property(o, pk)? {
            let kv = agent.get_prop(o, pk)?;
            if !matches!(kv, Value::String(_) | Value::Object(_)) {
                return Err(agent.type_error("A locale must be a string or an object"));
            }
            let tag = match locale_obj::locale_tag(agent, kv) {
                Some(t) => t,
                None => {
                    let s = agent.to_string(kv)?;
                    agent.heap.to_rust_string(s)
                }
            };
            let Some(c) = locale::canonical_tag(&tag) else {
                return Err(agent.range_error(&format!("Incorrect locale information provided: {}", short(&tag))));
            };
            if !seen.contains(&c) {
                seen.push(c);
            }
        }
        k += 1.0;
        // Past the elements an ordinary object really has, jump to the next one (a length of
        // 2^53 - 1 with nothing in it must not take forever).
        if k < len && k > 1e6 {
            match next_index(agent, o, k)? {
                Some(n) => k = n,
                None => break,
            }
        }
    }
    Ok(seen)
}

pub(crate) fn key_of(agent: &mut Agent, k: f64) -> PropertyKey {
    if k < u32::MAX as f64 {
        PropertyKey::Index(k as u32)
    } else {
        let s = crate::runtime::number::to_string(k);
        agent.heap.key(&s)
    }
}

pub(crate) fn short(s: &str) -> String {
    let mut t: String = s.chars().take(64).collect();
    if t.len() < s.len() {
        t.push('…');
    }
    t
}

/// The least index at or after `from` that `o` or an object on its prototype chain has as a
/// property; `None` if none. Proxies (whose `has` may answer anything) take every index.
fn next_index(agent: &mut Agent, o: ObjRef, from: f64) -> JsResult<Option<f64>> {
    let mut best: Option<f64> = None;
    let mut cur = Some(o);
    while let Some(x) = cur {
        if matches!(agent.heap.obj(x).kind, ObjectKind::Proxy(_)) {
            return Ok(Some(from));
        }
        for k in agent.own_property_keys(x)? {
            let n = match k {
                PropertyKey::Index(i) => i as f64,
                PropertyKey::String(s) => {
                    let t = agent.heap.to_rust_string(s);
                    match t.parse::<f64>() {
                        Ok(n) if n >= 0.0 && n.fract() == 0.0 && n.to_string() == t => n,
                        _ => continue,
                    }
                }
                _ => continue,
            };
            if n >= from && best.is_none_or(|b| n < b) {
                best = Some(n);
            }
        }
        cur = agent.get_prototype_of(x)?;
    }
    Ok(best)
}

/// BestAvailableLocale (9.2.2).
pub(crate) fn best_available(available: &[&str], locale: &str) -> Option<String> {
    let mut candidate = locale.to_string();
    loop {
        if available.contains(&candidate.as_str()) {
            return Some(candidate);
        }
        let mut pos = candidate.rfind('-')?;
        if pos >= 2 && candidate.as_bytes()[pos - 2] == b'-' {
            pos -= 2;
        }
        candidate.truncate(pos);
    }
}

pub(crate) struct Match {
    pub locale: String,
    pub extension: Option<LanguageTag>,
}

/// LookupMatcher (9.2.3); BestFitMatcher (9.2.4) is the same here.
pub(crate) fn lookup_matcher(agent: &Agent, available: &[&str], requested: &[String]) -> Match {
    for l in requested {
        let Some(t) = locale::parse(l) else { continue };
        let no_ext = t.without_u().to_tag();
        if let Some(a) = best_available(available, &no_ext) {
            let ext = if t.has_u && (!t.u_keywords.is_empty() || !t.u_attributes.is_empty()) { Some(t) } else { None };
            return Match { locale: a, extension: ext };
        }
    }
    Match { locale: default_locale(agent), extension: None }
}

pub(crate) struct Resolved {
    pub locale: String,
    pub data_locale: String,
    pub values: HashMap<String, Option<String>>,
}

impl Resolved {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.values.get(k).and_then(|v| v.as_deref())
    }
}

/// ResolveLocale (9.2.7). `key_values(data_locale, key)` is the [[<key>]] list of the
/// locale's data, its default first (`None` for null). `options` holds what the options asked
/// for each key (already read).
pub(crate) fn resolve_locale(
    agent: &Agent,
    available: &[&str],
    requested: &[String],
    relevant: &[&str],
    key_values: &dyn Fn(&str, &str) -> Vec<Option<String>>,
    options: &HashMap<&str, Option<String>>,
) -> Resolved {
    let r = lookup_matcher(agent, available, requested);
    let found = r.locale.clone();
    let mut supported: Vec<(String, String)> = Vec::new();
    let mut values = HashMap::new();
    for &key in relevant {
        let list = key_values(&found, key);
        let mut value: Option<String> = list.first().cloned().flatten();
        let mut keyword: Option<(String, String)> = None;
        if let Some(ext) = &r.extension {
            if let Some(req) = ext.keyword(key) {
                if !req.is_empty() {
                    if list.iter().any(|v| v.as_deref() == Some(req)) {
                        value = Some(req.to_string());
                        keyword = Some((key.to_string(), req.to_string()));
                    }
                } else if list.iter().any(|v| v.as_deref() == Some("true")) {
                    value = Some("true".to_string());
                    keyword = Some((key.to_string(), String::new()));
                }
            }
        }
        if let Some(Some(ov)) = options.get(key) {
            let mut ov = canonical_u_value(key, &ov.to_ascii_lowercase());
            if ov.is_empty() {
                ov = "true".to_string();
            }
            if value.as_deref() != Some(ov.as_str()) && list.iter().any(|v| v.as_deref() == Some(ov.as_str())) {
                value = Some(ov);
                keyword = None;
            }
        }
        if let Some(kw) = keyword {
            supported.push(kw);
        }
        values.insert(key.to_string(), value);
    }
    let mut locale = found.clone();
    if !supported.is_empty() {
        if let Some(mut t) = locale::parse(&found) {
            // Attributes are not carried into the resolved locale.
            t.has_u = true;
            t.u_attributes.clear();
            t.u_keywords = supported.into_iter().map(|(k, v)| (k, if v == "true" { String::new() } else { v })).collect();
            locale::canonicalize(&mut t);
            locale = t.to_tag();
        }
    }
    Resolved { locale, data_locale: found, values }
}

/// The canonical form of a -u- value (UTS #35 aliases, "true" as "").
pub(crate) fn canonical_u_value(key: &str, v: &str) -> String {
    let tag = format!("und-u-{key}-{v}");
    match locale::parse(&tag) {
        Some(mut t) if t.u_keywords.len() == 1 => {
            locale::canonicalize(&mut t);
            t.u_keywords.first().map(|(_, v)| v.clone()).unwrap_or_default()
        }
        _ => v.to_string(),
    }
}

/// Whether `s` is a Unicode locale extension `type` (UTS #35: (3*8alphanum) *("-" (3*8alphanum))).
pub(crate) fn is_type_sequence(s: &str) -> bool {
    !s.is_empty() && s.split('-').all(|p| (3..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// SupportedLocales (9.2.10) as an array.
pub(crate) fn supported_locales(agent: &mut Agent, available: &[&str], requested: &[String], options: Value) -> JsResult<Value> {
    let o = coerce_options_to_object(agent, options)?;
    get_string_option(agent, o, "localeMatcher", &["lookup", "best fit"], Some("best fit"))?;
    let mut out = Vec::new();
    for l in requested {
        let Some(t) = locale::parse(l) else { continue };
        if best_available(available, &t.without_u().to_tag()).is_some() {
            let s = agent.string(l);
            out.push(s);
        }
    }
    Ok(Value::Object(agent.create_array_from_list(&out)))
}

// ---------------------------------------------------------------------------- options

/// CoerceOptionsToObject (9.2.12).
pub(crate) fn coerce_options_to_object(agent: &mut Agent, v: Value) -> JsResult<ObjRef> {
    if v.is_undefined() {
        return Ok(agent.new_object(None));
    }
    agent.to_object(v)
}

/// GetOptionsObject (9.2.11 in ECMA-262's GetOptionsObject).
pub(crate) fn get_options_object(agent: &mut Agent, v: Value) -> JsResult<ObjRef> {
    match v {
        Value::Undefined => Ok(agent.new_object(None)),
        Value::Object(o) => Ok(o),
        _ => Err(agent.type_error("Options must be an object")),
    }
}

/// GetOption (9.2.13) for a string option: `None` when undefined and no default.
pub(crate) fn get_string_option(
    agent: &mut Agent,
    o: ObjRef,
    name: &str,
    values: &[&str],
    default: Option<&str>,
) -> JsResult<Option<String>> {
    let k = agent.heap.key(name);
    let v = agent.get_prop(o, k)?;
    if v.is_undefined() {
        return Ok(default.map(String::from));
    }
    let s = agent.to_string(v)?;
    let s = agent.heap.to_rust_string(s);
    if !values.is_empty() && !values.contains(&s.as_str()) {
        return Err(agent.range_error(&format!("Value {} out of range for option {name}", short(&s))));
    }
    Ok(Some(s))
}

/// GetOption (9.2.13) for a boolean option.
pub(crate) fn get_bool_option(agent: &mut Agent, o: ObjRef, name: &str, default: Option<bool>) -> JsResult<Option<bool>> {
    let k = agent.heap.key(name);
    let v = agent.get_prop(o, k)?;
    if v.is_undefined() {
        return Ok(default);
    }
    Ok(Some(agent.to_boolean(v)))
}

/// DefaultNumberOption (9.2.15).
pub(crate) fn default_number_option(agent: &mut Agent, v: Value, min: f64, max: f64, fallback: Option<f64>, name: &str) -> JsResult<Option<f64>> {
    if v.is_undefined() {
        return Ok(fallback);
    }
    let n = agent.to_number(v)?;
    if n.is_nan() || n < min || n > max {
        return Err(agent.range_error(&format!("{name} value is out of range")));
    }
    Ok(Some(n.floor()))
}

/// GetNumberOption (9.2.14).
pub(crate) fn get_number_option(agent: &mut Agent, o: ObjRef, name: &str, min: f64, max: f64, fallback: Option<f64>) -> JsResult<Option<f64>> {
    let k = agent.heap.key(name);
    let v = agent.get_prop(o, k)?;
    default_number_option(agent, v, min, max, fallback, name)
}

/// Reads the "localeMatcher" option (every service does, first).
pub(crate) fn locale_matcher(agent: &mut Agent, o: ObjRef) -> JsResult<String> {
    Ok(get_string_option(agent, o, "localeMatcher", &["lookup", "best fit"], Some("best fit"))?.unwrap_or_default())
}

/// Puts `key: value` on a plain object (resolvedOptions).
pub(crate) fn put(agent: &mut Agent, o: ObjRef, key: &str, v: Value) {
    let k = agent.heap.key(key);
    let _ = agent.create_data_property_or_throw(o, k, v);
}

pub(crate) fn put_str(agent: &mut Agent, o: ObjRef, key: &str, s: &str) {
    let v = agent.string(s);
    put(agent, o, key, v);
}

// ---------------------------------------------------------------------------- installing

pub(crate) fn tag(agent: &mut Agent, o: ObjRef, text: &str) {
    let k = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let t = agent.string(text);
    agent.heap.own_put(o, k, Attrs::data(false, false, true), PropValue::Data(t));
}

/// A service constructor on Intl with its prototype ("prototype" not writable) and methods;
/// returns (constructor, prototype).
pub(crate) fn class(
    agent: &mut Agent,
    intl: ObjRef,
    name: &str,
    ctor: NativeFn,
    len: u32,
    statics: &[(&str, NativeFn, u32)],
    methods: &[(&str, NativeFn, u32)],
    tag_name: Option<&str>,
) -> (ObjRef, ObjRef) {
    let op = agent.intrinsics.object_prototype;
    let p = agent.new_object(Some(op));
    let c = agent.new_native_function(ctor, name, len, true);
    let kp = agent.names.prototype;
    agent.heap.own_put(c, kp, Attrs::data(false, false, false), PropValue::Data(Value::Object(p)));
    let kc = agent.names.constructor;
    agent.heap.own_put(p, kc, Attrs::data(true, false, true), PropValue::Data(Value::Object(c)));
    for (n, f, l) in statics {
        agent.define_builtin(c, n, *f, *l);
    }
    for (n, f, l) in methods {
        agent.define_builtin(p, n, *f, *l);
    }
    tag(agent, p, tag_name.unwrap_or(&format!("Intl.{name}")));
    agent.define_value(intl, name, Value::Object(c), Attrs::data(true, false, true));
    (c, p)
}

/// A getter on a prototype.
pub(crate) fn getter(agent: &mut Agent, o: ObjRef, name: &str, f: NativeFn) {
    let g = agent.new_native_function(f, &format!("get {name}"), 0, false);
    let k = agent.heap.key(name);
    agent.heap.own_put(o, k, Attrs::accessor(false, true), PropValue::Accessor { get: Some(g), set: None });
}

/// Intl.getCanonicalLocales (8.3.1).
fn get_canonical_locales(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ll = canonicalize_locale_list(agent, arg(args, 0))?;
    let vals: Vec<Value> = ll.iter().map(|s| agent.string(s)).collect();
    Ok(Value::Object(agent.create_array_from_list(&vals)))
}

/// The units NumberFormat takes (6.6.2, table 2: the sanctioned single units).
pub(crate) const SANCTIONED_UNITS: &[&str] = &[
    "acre", "bit", "byte", "celsius", "centimeter", "day", "degree", "fahrenheit", "fluid-ounce", "foot", "gallon",
    "gigabit", "gigabyte", "gram", "hectare", "hour", "inch", "kilobit", "kilobyte", "kilogram", "kilometer", "liter",
    "megabit", "megabyte", "meter", "microsecond", "mile", "mile-scandinavian", "milliliter", "millimeter",
    "millisecond", "minute", "month", "nanosecond", "ounce", "percent", "petabyte", "pound", "second", "stone",
    "terabit", "terabyte", "week", "yard", "year",
];

pub(crate) const CALENDARS: &[&str] = datetime::CALENDAR_KEYS;

/// Intl.supportedValuesOf (8.3.2).
fn supported_values_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let k = agent.to_string(arg(args, 0))?;
    let key = agent.heap.to_rust_string(k);
    let d = crate::intl::data::locale();
    let mut list: Vec<String> = match key.as_str() {
        "calendar" => CALENDARS.iter().map(|s| s.to_string()).collect(),
        "collation" => vec!["emoji".to_string(), "eor".to_string(), "phonebk".to_string()]
            .into_iter()
            .filter(|c| collator::collation_known(c))
            .collect(),
        "currency" => misc::named_currencies(),
        "numberingSystem" => d.digits.keys().cloned().collect(),
        "timeZone" => crate::intl::tz::primary_names(),
        "unit" => SANCTIONED_UNITS.iter().map(|s| s.to_string()).collect(),
        _ => return Err(agent.range_error(&format!("Invalid key : {}", short(&key)))),
    };
    list.sort();
    list.dedup();
    let vals: Vec<Value> = list.iter().map(|s| agent.string(s)).collect();
    Ok(Value::Object(agent.create_array_from_list(&vals)))
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let op = agent.intrinsics.object_prototype;
    let intl = agent.new_object(Some(op));
    tag(agent, intl, "Intl");
    // %Intl%.[[FallbackSymbol]], new in each realm.
    let d = agent.heap.alloc_str("IntlLegacyConstructedSymbol");
    agent.intrinsics.intl_fallback = Some(agent.heap.alloc_symbol(Some(d)));
    agent.define_builtin(intl, "getCanonicalLocales", get_canonical_locales, 1);
    agent.define_builtin(intl, "supportedValuesOf", supported_values_of, 1);
    collator::install(agent, intl);
    number::install(agent, intl);
    datetime::install(agent, intl);
    plural::install(agent, intl);
    locale_obj::install(agent, intl);
    segmenter::install(agent, intl);
    misc::install(agent, intl);
    reltime::install(agent, intl);
    duration::install(agent, intl);
    agent.define_value(g, "Intl", Value::Object(intl), Attrs::data(true, false, true));
}

// ---------------------------------------------------------------------------- legacy constructors

/// ChainNumberFormat / ChainDateTimeFormat (ECMA-402 4.3 Note 1, the normative optional
/// constructor mode): a call without `new` on an object that inherits from the constructor
/// keeps the new service object under %Intl%.[[FallbackSymbol]] of `this`, and returns `this`.
pub(crate) fn chain_legacy(agent: &mut Agent, this: Value, nt: Option<ObjRef>, index: usize, made: ObjRef) -> JsResult<Value> {
    if nt.is_none() {
        if let (Some(c), Value::Object(t)) = (agent.intrinsics.intl_ctors[index], this) {
            if agent.ordinary_has_instance(Value::Object(c), this)? {
                let k = PropertyKey::Symbol(agent.intrinsics.intl_fallback.unwrap_or(agent.symbols.intl_fallback));
                let d = crate::runtime::ops::PropertyDescriptor::data(Value::Object(made), false, false, false);
                agent.define_property_or_throw(t, k, d)?;
                return Ok(this);
            }
        }
    }
    Ok(Value::Object(made))
}

/// UnwrapNumberFormat / UnwrapDateTimeFormat (16.5.1, 11.5.1): an object that is not one but
/// inherits from the constructor gives what its [[FallbackSymbol]] property holds.
pub(crate) fn unwrap_legacy(agent: &mut Agent, v: Value, index: usize, is_kind: fn(&IntlData) -> bool) -> JsResult<Value> {
    let Value::Object(o) = v else { return Ok(v) };
    if intl_of(agent, v, |d| if is_kind(d) { Some(&()) } else { None }).is_some() {
        return Ok(v);
    }
    if let Some(c) = agent.intrinsics.intl_ctors[index] {
        if agent.ordinary_has_instance(Value::Object(c), v)? {
            let k = PropertyKey::Symbol(agent.intrinsics.intl_fallback.unwrap_or(agent.symbols.intl_fallback));
            return agent.get_prop(o, k);
        }
    }
    Ok(v)
}
