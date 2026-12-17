//! Intl.ListFormat (13), Intl.RelativeTimeFormat (17), Intl.DisplayNames (12).

use super::*;

pub struct ListFormatData {
    pub locale: String,
    pub typ: &'static str,
    pub style: &'static str,
    /// The patterns start, middle, end and "2" (CLDR's listPatternParts).
    pub patterns: [String; 4],
}
pub struct RelativeTimeFormatData {}
pub struct DisplayNamesData {}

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
fn list_parts(d: &ListFormatData, list: &[Vec<u16>]) -> Vec<(bool, Vec<u16>)> {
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

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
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
    // Soft_Dotted (PropList.txt), the ones a Lithuanian text meets.
    let soft_dotted = |c: u32| {
        matches!(c, 0x69 | 0x6A | 0x12F | 0x249 | 0x268 | 0x29D | 0x2B2 | 0x3F3 | 0x456 | 0x458 | 0x1D62 | 0x1D96 | 0x1DA4 | 0x1DA8 | 0x1E2D | 0x1ECB | 0x2071 | 0x2148 | 0x2149 | 0x2C7C)
    };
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
