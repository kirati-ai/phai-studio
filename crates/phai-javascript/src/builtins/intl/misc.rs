//! Intl.ListFormat (13), Intl.DisplayNames (12).

use std::collections::HashMap;

use super::*;

pub struct ListFormatData {
    pub locale: String,
    pub typ: &'static str,
    pub style: &'static str,
    /// The patterns start, middle, end and "2" (CLDR's listPatternParts).
    pub patterns: [String; 4],
}

static LISTS_Z: &[u8] = include_bytes!("../../intl/data/lists.z");

/// CLDR's list patterns (`tools/gen_lists.py`): (locale, type) -> [start, middle, end, 2].
fn lists() -> &'static std::collections::HashMap<(String, String), [String; 4]> {
    static L: std::sync::OnceLock<std::collections::HashMap<(String, String), [String; 4]>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let mut m: std::collections::HashMap<(String, String), [String; 4]> = std::collections::HashMap::new();
        for line in crate::intl::data::text(LISTS_Z).lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 5 {
                continue;
            }
            let i = match f[3] {
                "start" => 0,
                "middle" => 1,
                "end" => 2,
                _ => 3,
            };
            m.entry((f[1].to_string(), f[2].to_string())).or_default()[i] = f[4].to_string();
        }
        m
    })
}

/// ListFormat's available locales: every locale the list data has.
fn list_available() -> &'static [&'static str] {
    static A: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        let mut v: Vec<&'static str> = lists().keys().map(|(l, _)| &*Box::leak(l.clone().into_boxed_str())).collect();
        v.sort_unstable();
        v.dedup();
        v
    })
}

/// The list patterns (start, middle, end, 2) of a locale and CLDR type ("unit-short"...), the
/// locale's best available, else English's.
pub(crate) fn list_patterns(locale: &str, cldr: &str) -> [String; 4] {
    let l = super::best_available(list_available(), locale).unwrap_or_else(|| "en".to_string());
    lists()
        .get(&(l, cldr.to_string()))
        .or_else(|| lists().get(&("en".to_string(), cldr.to_string())))
        .cloned()
        .unwrap_or_default()
}

fn list_format_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor Intl.ListFormat requires 'new'")) };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[8])?;
    let requested = canonicalize_locale_list(agent, arg(args, 0))?;
    let o = get_options_object(agent, arg(args, 1))?;
    locale_matcher(agent, o)?;
    let none = std::collections::HashMap::new();
    let r = resolve_locale(agent, list_available(), &requested, &[], &|_, _| vec![None], &none);
    let t = get_string_option(agent, o, "type", &["conjunction", "disjunction", "unit"], Some("conjunction"))?.unwrap_or_default();
    let st = get_string_option(agent, o, "style", &["long", "short", "narrow"], Some("long"))?.unwrap_or_default();
    let typ: &'static str = match t.as_str() {
        "disjunction" => "disjunction",
        "unit" => "unit",
        _ => "conjunction",
    };
    let style: &'static str = match st.as_str() {
        "short" => "short",
        "narrow" => "narrow",
        _ => "long",
    };
    let cldr = match (typ, style) {
        ("conjunction", "long") => "standard".to_string(),
        ("conjunction", s) => format!("standard-{s}"),
        ("disjunction", "long") => "or".to_string(),
        ("disjunction", s) => format!("or-{s}"),
        (_, "long") => "unit".to_string(),
        (_, s) => format!("unit-{s}"),
    };
    let data_locale = super::best_available(list_available(), &r.data_locale).unwrap_or_else(|| "en".to_string());
    let patterns = lists()
        .get(&(data_locale.clone(), cldr.clone()))
        .or_else(|| lists().get(&("en".to_string(), cldr)))
        .cloned()
        .unwrap_or_default();
    let data = ListFormatData { locale: r.locale, typ, style, patterns };
    Ok(Value::Object(new_intl(agent, proto, IntlData::ListFormat(Box::new(data)))))
}

fn list_format_of(agent: &Agent, v: Value) -> Option<&ListFormatData> {
    intl_of(agent, v, |d| if let IntlData::ListFormat(s) = d { Some(&**s) } else { None })
}

/// StringListFromIterable (14.5.3).
fn string_list(agent: &mut Agent, v: Value) -> JsResult<Vec<Vec<u16>>> {
    if v.is_undefined() {
        return Ok(Vec::new());
    }
    let rec = agent.get_iterator(v)?;
    let mut out = Vec::new();
    while let Some(x) = agent.iterator_step_value(rec)? {
        let Value::String(s) = x else {
            let e = agent.type_error("Intl.ListFormat: every element of the list must be a String");
            agent.iterator_close(rec, false)?;
            return Err(e);
        };
        out.push(agent.heap.units_of(s).to_vec());
    }
    Ok(out)
}

/// CreatePartsFromList (14.5.2): (is element, text) pieces, the last element inmost.
pub(crate) fn list_parts(d: &ListFormatData, list: &[Vec<u16>]) -> Vec<(bool, Vec<u16>)> {
    let n = list.len();
    if n == 0 {
        return Vec::new();
    }
    let fill = |pat: &str, first: Vec<(bool, Vec<u16>)>, rest: Vec<(bool, Vec<u16>)>| -> Vec<(bool, Vec<u16>)> {
        let mut out = Vec::new();
        let mut first = Some(first);
        let mut rest = Some(rest);
        let mut lit = String::new();
        let mut it = pat.char_indices().peekable();
        let bytes = pat.as_bytes();
        while let Some((i, c)) = it.next() {
            if c == '{' && i + 2 < bytes.len() && (bytes[i + 1] == b'0' || bytes[i + 1] == b'1') && bytes[i + 2] == b'}' {
                if !lit.is_empty() {
                    out.push((false, lit.encode_utf16().collect()));
                    lit.clear();
                }
                let piece = if bytes[i + 1] == b'0' { first.take() } else { rest.take() };
                out.extend(piece.unwrap_or_default());
                it.next();
                it.next();
            } else {
                lit.push(c);
            }
        }
        if !lit.is_empty() {
            out.push((false, lit.encode_utf16().collect()));
        }
        out
    };
    let elem = |i: usize| vec![(true, list[i].clone())];
    if n == 1 {
        return elem(0);
    }
    if n == 2 {
        return fill(&d.patterns[3], elem(0), elem(1));
    }
    let mut acc = elem(n - 1);
    for i in (0..n - 1).rev() {
        let pat = if i == n - 2 { &d.patterns[2] } else if i == 0 { &d.patterns[0] } else { &d.patterns[1] };
        acc = fill(pat, elem(i), acc);
    }
    acc
}

fn this_list_format(agent: &mut Agent, this: Value, method: &str) -> JsResult<()> {
    if list_format_of(agent, this).is_none() {
        return Err(agent.type_error(&format!("Intl.ListFormat.prototype.{method} called on an incompatible receiver")));
    }
    Ok(())
}

fn list_format_m(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_list_format(agent, this, "format")?;
    let list = string_list(agent, arg(args, 0))?;
    let Some(d) = list_format_of(agent, this) else { unreachable!() };
    let units: Vec<u16> = list_parts(d, &list).into_iter().flat_map(|p| p.1).collect();
    Ok(Value::String(agent.heap.alloc_units(&units)))
}

fn list_format_to_parts(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_list_format(agent, this, "formatToParts")?;
    let list = string_list(agent, arg(args, 0))?;
    let Some(d) = list_format_of(agent, this) else { unreachable!() };
    let parts = list_parts(d, &list);
    let a = agent.array_create(0.0, None)?;
    for (i, (is_elem, text)) in parts.into_iter().enumerate() {
        let o = agent.new_plain_object();
        put_str(agent, o, "type", if is_elem { "element" } else { "literal" });
        let v = Value::String(agent.heap.alloc_units(&text));
        put(agent, o, "value", v);
        agent.create_data_property_or_throw(a, PropertyKey::Index(i as u32), Value::Object(o))?;
    }
    Ok(Value::Object(a))
}

fn list_resolved_options(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_list_format(agent, this, "resolvedOptions")?;
    let Some(d) = list_format_of(agent, this) else { unreachable!() };
    let (locale, typ, style) = (d.locale.clone(), d.typ, d.style);
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &locale);
    put_str(agent, o, "type", typ);
    put_str(agent, o, "style", style);
    Ok(Value::Object(o))
}

fn list_supported_locales_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, list_available(), &req, arg(args, 1))
}

// ---------------------------------------------------------------------------- DisplayNames

static NAMES_Z: &[u8] = include_bytes!("../../intl/data/names.z");

/// CLDR's display names (`tools/gen_names.py`): tags, each locale's parent, and each locale's
/// own names (what differs from its parent's).
struct Names {
    tags: HashMap<String, String>,
    parents: HashMap<String, String>,
    names: HashMap<(String, String), String>,
}

fn names() -> &'static Names {
    static N: std::sync::OnceLock<Names> = std::sync::OnceLock::new();
    N.get_or_init(|| {
        let mut n = Names { tags: HashMap::new(), parents: HashMap::new(), names: HashMap::new() };
        for line in crate::intl::data::text(NAMES_Z).lines() {
            let f: Vec<&str> = line.splitn(4, '\t').collect();
            match (f[0], f.len()) {
                ("T", 3) => {
                    n.tags.insert(f[1].to_string(), f[2].to_string());
                }
                ("P", 3) => {
                    n.parents.insert(f[1].to_string(), f[2].to_string());
                }
                ("N", 4) => {
                    n.names.insert((f[1].to_string(), f[2].to_string()), f[3].to_string());
                }
                _ => {}
            }
        }
        n
    })
}

fn names_available() -> &'static [&'static str] {
    static A: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        let mut v: Vec<&'static str> = names().tags.keys().map(|k| &*Box::leak(k.clone().into_boxed_str())).collect();
        v.sort_unstable();
        v
    })
}

/// The currencies DisplayNames names in English: those Intl.supportedValuesOf("currency") lists
/// (each code it lists has a name, and each code with a name is listed).
pub(crate) fn named_currencies() -> Vec<String> {
    let mut v: Vec<String> = names()
        .names
        .keys()
        .filter_map(|(_, k)| k.strip_prefix("y:"))
        .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
        .filter(|c| name_of("en", &format!("y:{c}")).is_some())
        .map(String::from)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// A name of a CLDR locale, looked for up its chain to root.
fn name_of(cid: &str, key: &str) -> Option<&'static str> {
    let n = names();
    let mut c = cid.to_string();
    for _ in 0..16 {
        if let Some(v) = n.names.get(&(c.clone(), key.to_string())) {
            return Some(v.as_str());
        }
        match n.parents.get(&c) {
            Some(p) => c = p.clone(),
            None => return None,
        }
    }
    None
}

pub struct DisplayNamesData {
    pub locale: String,
    pub data_locale: String,
    pub cid: String,
    pub style: &'static str,
    pub typ: &'static str,
    pub fallback: &'static str,
    pub language_display: &'static str,
}

fn pick(v: &str, all: &[&'static str]) -> &'static str {
    all.iter().copied().find(|a| *a == v).unwrap_or(all[0])
}

/// Intl.DisplayNames (12.1.1).
fn display_names_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor Intl.DisplayNames requires 'new'")) };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[10])?;
    let requested = canonicalize_locale_list(agent, arg(args, 0))?;
    let o = get_options_object(agent, arg(args, 1))?;
    locale_matcher(agent, o)?;
    let none = HashMap::new();
    let r = resolve_locale(agent, names_available(), &requested, &[], &|_, _| vec![None], &none);
    let style = get_string_option(agent, o, "style", &["narrow", "short", "long"], Some("long"))?.unwrap_or_default();
    let types = ["language", "region", "script", "currency", "calendar", "dateTimeField"];
    let Some(t) = get_string_option(agent, o, "type", &types, None)? else {
        return Err(agent.type_error("Intl.DisplayNames: the type option is required"));
    };
    let fallback = get_string_option(agent, o, "fallback", &["code", "none"], Some("code"))?.unwrap_or_default();
    let ld = get_string_option(agent, o, "languageDisplay", &["dialect", "standard"], Some("dialect"))?.unwrap_or_default();
    let data_locale = best_available(names_available(), &r.data_locale).unwrap_or_else(|| "en".to_string());
    let cid = names().tags.get(&data_locale).cloned().unwrap_or_else(|| "en".to_string());
    let d = DisplayNamesData {
        locale: r.locale,
        data_locale,
        cid,
        style: pick(&style, &["long", "short", "narrow"]),
        typ: pick(&t, &types),
        fallback: pick(&fallback, &["code", "none"]),
        language_display: pick(&ld, &["dialect", "standard"]),
    };
    Ok(Value::Object(new_intl(agent, proto, IntlData::DisplayNames(Box::new(d)))))
}

fn display_names_of(agent: &Agent, v: Value) -> Option<&DisplayNamesData> {
    intl_of(agent, v, |d| if let IntlData::DisplayNames(s) = d { Some(&**s) } else { None })
}

/// Whether `code` is a unicode_language_id with a language subtag and no repeated variant (as
/// IsStructurallyValidLanguageTag asks), with nothing after it.
fn is_language_id(code: &str) -> bool {
    use crate::intl::locale::{is_language, is_region, is_script, is_variant};
    let parts: Vec<&str> = code.split('-').collect();
    if !is_language(parts[0]) {
        return false;
    }
    let mut i = 1;
    if i < parts.len() && is_script(parts[i]) {
        i += 1;
    }
    if i < parts.len() && is_region(parts[i]) {
        i += 1;
    }
    let mut seen: Vec<String> = Vec::new();
    for p in &parts[i..] {
        if !is_variant(p) {
            return false;
        }
        let l = p.to_ascii_lowercase();
        if seen.contains(&l) {
            return false;
        }
        seen.push(l);
    }
    true
}

/// CanonicalCodeForDisplayNames (12.5.1): the code to look up, or a RangeError's message.
fn canonical_code(typ: &str, code: &str) -> Result<String, String> {
    let bad = || Err(format!("Invalid code for Intl.DisplayNames of type {typ}: {}", short(code)));
    let alpha = |s: &str| s.bytes().all(|b| b.is_ascii_alphabetic());
    match typ {
        "language" => {
            if !is_language_id(code) {
                return bad();
            }
            crate::intl::locale::canonical_tag(code).map_or_else(bad, Ok)
        }
        "region" => {
            if !crate::intl::locale::is_region(code) {
                return bad();
            }
            Ok(code.to_ascii_uppercase())
        }
        "script" => {
            if !crate::intl::locale::is_script(code) {
                return bad();
            }
            let l = code.to_ascii_lowercase();
            Ok(l[..1].to_ascii_uppercase() + &l[1..])
        }
        "calendar" => {
            if !is_type_sequence(code) {
                return bad();
            }
            Ok(code.to_ascii_lowercase())
        }
        "dateTimeField" => {
            const F: [&str; 12] =
                ["era", "year", "quarter", "month", "weekOfYear", "weekday", "day", "dayPeriod", "hour", "minute", "second", "timeZoneName"];
            if !F.contains(&code) {
                return bad();
            }
            Ok(code.to_string())
        }
        _ => {
            if code.len() != 3 || !alpha(code) {
                return bad();
            }
            Ok(code.to_ascii_uppercase())
        }
    }
}

/// The name of a language tag: dialect names (en_US "American English") when asked and known,
/// the rest of the tag's names in the locale's pattern ("อังกฤษ (สหรัฐอเมริกา)").
fn language_name(d: &DisplayNamesData, code: &str) -> Option<String> {
    let id = crate::intl::locale::parse(code)?.id;
    let alt = |key: String| -> Option<&'static str> {
        let short = match d.style {
            "long" => None,
            _ => name_of(&d.cid, &format!("{key}:short")),
        };
        short.or_else(|| name_of(&d.cid, &key))
    };
    let mut script = id.script.clone();
    let mut region = id.region.clone();
    let mut base: Option<&'static str> = None;
    if d.language_display == "dialect" {
        let tries: [(bool, bool); 3] = [(true, true), (false, true), (true, false)];
        for (s, r) in tries {
            if (s && script.is_none()) || (r && region.is_none()) {
                continue;
            }
            let mut k = format!("l:{}", id.language);
            if s {
                k.push('_');
                k.push_str(script.as_deref().unwrap_or(""));
            }
            if r {
                k.push('_');
                k.push_str(region.as_deref().unwrap_or(""));
            }
            if let Some(n) = alt(k) {
                base = Some(n);
                if s {
                    script = None;
                }
                if r {
                    region = None;
                }
                break;
            }
        }
    }
    let base = match base {
        Some(b) => b.to_string(),
        None => alt(format!("l:{}", id.language))?.to_string(),
    };
    let mut rest: Vec<String> = Vec::new();
    if let Some(s) = &script {
        rest.push(alt(format!("s:{s}")).map(str::to_string).unwrap_or_else(|| s.clone()));
    }
    if let Some(r) = &region {
        rest.push(alt(format!("r:{r}")).map(str::to_string).unwrap_or_else(|| r.clone()));
    }
    for v in &id.variants {
        let up = v.to_ascii_uppercase();
        rest.push(name_of(&d.cid, &format!("v:{up}")).map(str::to_string).unwrap_or_else(|| v.clone()));
    }
    if rest.is_empty() {
        return Some(base);
    }
    let sep = name_of(&d.cid, "pat:sep").unwrap_or("{0}, {1}");
    let mut joined = rest[0].clone();
    for r in &rest[1..] {
        joined = sep.replace("{0}", &joined).replace("{1}", r);
    }
    let pat = name_of(&d.cid, "pat:locale").unwrap_or("{0} ({1})");
    Some(pat.replace("{0}", &base).replace("{1}", &joined))
}

fn display_name(d: &DisplayNamesData, code: &str) -> Option<String> {
    let with_style = |key: String| -> Option<&'static str> {
        let short = match d.style {
            "long" => None,
            _ => name_of(&d.cid, &format!("{key}:short")),
        };
        short.or_else(|| name_of(&d.cid, &key))
    };
    match d.typ {
        "language" => language_name(d, code),
        "region" => with_style(format!("r:{code}")).map(str::to_string),
        "script" => with_style(format!("s:{code}")).map(str::to_string),
        "calendar" => {
            let cldr = match code {
                "gregory" => "gregorian",
                "ethioaa" => "ethiopic-amete-alem",
                c => c,
            };
            name_of(&d.cid, &format!("c:{cldr}")).map(str::to_string)
        }
        "dateTimeField" => {
            let field = match code {
                "weekOfYear" => "week",
                "dayPeriod" => "dayperiod",
                "timeZoneName" => "zone",
                c => c,
            };
            let style = match d.style {
                "short" => "-short",
                "narrow" => "-narrow",
                _ => "",
            };
            super::reltime::field_item(&d.data_locale, field, style, "d").map(str::to_string)
        }
        _ => match d.style {
            "long" => name_of(&d.cid, &format!("y:{code}")),
            "short" => name_of(&d.cid, &format!("y:{code}:symbol")),
            _ => name_of(&d.cid, &format!("y:{code}:narrow")).or_else(|| name_of(&d.cid, &format!("y:{code}:symbol"))),
        }
        .map(str::to_string),
    }
}

fn display_names_of_m(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if display_names_of(agent, this).is_none() {
        return Err(agent.type_error("Intl.DisplayNames.prototype.of called on an incompatible receiver"));
    }
    let s = agent.to_string(arg(args, 0))?;
    let code = agent.heap.to_rust_string(s);
    let Some(d) = display_names_of(agent, this) else { unreachable!() };
    let code = match canonical_code(d.typ, &code) {
        Ok(c) => c,
        Err(m) => return Err(agent.range_error(&m)),
    };
    let fallback = d.fallback;
    match display_name(d, &code) {
        Some(n) => Ok(agent.string(&n)),
        None if fallback == "code" => Ok(agent.string(&code)),
        None => Ok(Value::Undefined),
    }
}

fn display_names_resolved(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Some(d) = display_names_of(agent, this) else {
        return Err(agent.type_error("Intl.DisplayNames.prototype.resolvedOptions called on an incompatible receiver"));
    };
    let (locale, style, typ, fallback, ld) = (d.locale.clone(), d.style, d.typ, d.fallback, d.language_display);
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &locale);
    put_str(agent, o, "style", style);
    put_str(agent, o, "type", typ);
    put_str(agent, o, "fallback", fallback);
    if typ == "language" {
        put_str(agent, o, "languageDisplay", ld);
    }
    Ok(Value::Object(o))
}

fn display_names_supported(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, names_available(), &req, arg(args, 1))
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "DisplayNames",
        display_names_ctor,
        2,
        &[("supportedLocalesOf", display_names_supported, 1)],
        &[("of", display_names_of_m, 1), ("resolvedOptions", display_names_resolved, 0)],
        None,
    );
    agent.intrinsics.intl_protos[10] = p;
    agent.intrinsics.intl_ctors[10] = Some(c);

    let (c, p) = class(
        agent,
        intl,
        "ListFormat",
        list_format_ctor,
        0,
        &[("supportedLocalesOf", list_supported_locales_of, 1)],
        &[("format", list_format_m, 1), ("formatToParts", list_format_to_parts, 1), ("resolvedOptions", list_resolved_options, 0)],
        None,
    );
    agent.intrinsics.intl_protos[8] = p;
    agent.intrinsics.intl_ctors[8] = Some(c);
}

/// The language-sensitive mappings of SpecialCasing.txt (tr, az, lt), applied before the
/// general case mapping: the text with them made, whose general mapping is then the result;
/// `None` when the language has none or the text needs none.
pub(crate) fn special_casing(lang: &str, s: &[u16], upper: bool) -> Option<Vec<u16>> {
    use crate::intl::normalize::{ccc, code_points, to_utf16};
    if !matches!(lang, "tr" | "az" | "lt") {
        return None;
    }
    let cps = code_points(s);
    // Soft_Dotted (PropList.txt), all of it: the table the regular expressions' \p{Soft_Dotted}
    // uses (pairs of first and last code points).
    let soft_dotted = |c: u32| crate::regex_props::has_binary("Soft_Dotted", c);
    // Before_Dot: a U+0307 follows with only marks of other classes than 0 and 230 between.
    let before_dot = |i: usize| {
        for &c in &cps[i + 1..] {
            if c == 0x307 {
                return true;
            }
            let k = ccc(c);
            if k == 0 || k == 230 {
                return false;
            }
        }
        false
    };
    // More_Above: a mark of class 230 follows with no starter between.
    let more_above = |i: usize| {
        for &c in &cps[i + 1..] {
            let k = ccc(c);
            if k == 0 {
                return false;
            }
            if k == 230 {
                return true;
            }
        }
        false
    };
    // After_Soft_Dotted / After_I: what comes before, past marks of other classes than 0 and 230.
    let after = |i: usize, f: &dyn Fn(u32) -> bool| {
        for &c in cps[..i].iter().rev() {
            if f(c) {
                return true;
            }
            let k = ccc(c);
            if k == 0 || k == 230 {
                return false;
            }
        }
        false
    };
    let mut out: Vec<u32> = Vec::with_capacity(cps.len());
    let mut changed = false;
    for (i, &c) in cps.iter().enumerate() {
        let rep: Option<&[u32]> = match (lang, upper, c) {
            ("tr" | "az", false, 0x130) => Some(&[0x69]),
            ("tr" | "az", false, 0x307) if after(i, &|x| x == 0x49) => Some(&[]),
            ("tr" | "az", false, 0x49) if !before_dot(i) => Some(&[0x131]),
            ("tr" | "az", false, 0x49) => Some(&[0x69]),
            ("tr" | "az", true, 0x69) => Some(&[0x130]),
            ("lt", false, 0x49) if more_above(i) => Some(&[0x69, 0x307]),
            ("lt", false, 0x4A) if more_above(i) => Some(&[0x6A, 0x307]),
            ("lt", false, 0x12E) if more_above(i) => Some(&[0x12F, 0x307]),
            ("lt", false, 0xCC) => Some(&[0x69, 0x307, 0x300]),
            ("lt", false, 0xCD) => Some(&[0x69, 0x307, 0x301]),
            ("lt", false, 0x128) => Some(&[0x69, 0x307, 0x303]),
            ("lt", true, 0x307) if after(i, &soft_dotted) => Some(&[]),
            _ => None,
        };
        match rep {
            Some(r) => {
                out.extend_from_slice(r);
                changed = true;
            }
            None => out.push(c),
        }
    }
    changed.then(|| to_utf16(&out))
}
