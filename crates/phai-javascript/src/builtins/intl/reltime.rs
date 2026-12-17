//! Intl.RelativeTimeFormat (ECMA-402 17): CLDR's date fields (`tools/gen_fields.py`): the
//! relative words ("yesterday", "พรุ่งนี้") and the future and past patterns of each plural
//! category, the number formatted by the service's NumberFormat and its category chosen as
//! PluralRules chooses it.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::number::{self, Num, NumberFormatData};
use super::*;
use crate::intl::decimal::Dec;
use crate::intl::plural_rules::{self, Operands};

static FIELDS_Z: &[u8] = include_bytes!("../../intl/data/fields.z");

/// CLDR's date fields: (locale, field) -> key -> text (keys as gen_fields.py writes them).
pub(crate) fn fields() -> &'static HashMap<(String, String), HashMap<String, String>> {
    static F: OnceLock<HashMap<(String, String), HashMap<String, String>>> = OnceLock::new();
    F.get_or_init(|| {
        let mut m: HashMap<(String, String), HashMap<String, String>> = HashMap::new();
        for line in crate::intl::data::text(FIELDS_Z).lines() {
            let f: Vec<&str> = line.splitn(5, '\t').collect();
            if f.len() == 5 && f[0] == "F" {
                m.entry((f[1].to_string(), f[2].to_string())).or_default().insert(f[3].to_string(), f[4].to_string());
            }
        }
        m
    })
}

/// The locales the field data has.
pub(crate) fn fields_available() -> &'static [&'static str] {
    static A: OnceLock<Vec<&'static str>> = OnceLock::new();
    A.get_or_init(|| {
        let mut v: Vec<&'static str> = fields().keys().map(|(l, _)| &*Box::leak(l.clone().into_boxed_str())).collect();
        v.sort_unstable();
        v.dedup();
        v
    })
}

/// A field's item in a style ("", "-short", "-narrow"), narrow falling back to short and short
/// to long as CLDR's aliases do.
pub(crate) fn field_item(locale: &str, field: &str, style: &str, key: &str) -> Option<&'static str> {
    let f = fields();
    let styles: &[&str] = match style {
        "-narrow" => &["-narrow", "-short", ""],
        "-short" => &["-short", ""],
        _ => &[""],
    };
    for s in styles {
        if let Some(v) = f.get(&(locale.to_string(), format!("{field}{s}"))).and_then(|m| m.get(key)) {
            return Some(v.as_str());
        }
    }
    None
}

pub struct RelativeTimeFormatData {
    pub locale: String,
    pub data_locale: String,
    pub style: &'static str,
    pub numeric: &'static str,
    pub numbering: String,
    pub nf: Box<NumberFormatData>,
    /// The language PluralRules would resolve to.
    pub plural_lang: String,
}

fn ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor Intl.RelativeTimeFormat requires 'new'")) };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[9])?;
    // InitializeRelativeTimeFormat (17.1.2).
    let requested = canonicalize_locale_list(agent, arg(args, 0))?;
    let o = coerce_options_to_object(agent, arg(args, 1))?;
    locale_matcher(agent, o)?;
    let nu = get_string_option(agent, o, "numberingSystem", &[], None)?;
    if let Some(n) = &nu {
        if !is_type_sequence(n) {
            return Err(agent.range_error(&format!("Invalid numberingSystem: {}", short(n))));
        }
    }
    let mut opts: HashMap<&str, Option<String>> = HashMap::new();
    opts.insert("nu", nu);
    let r = resolve_locale(agent, fields_available(), &requested, &["nu"], &number::nu_values, &opts);
    let numbering = r.get("nu").unwrap_or("latn").to_string();
    let st = get_string_option(agent, o, "style", &["long", "short", "narrow"], Some("long"))?.unwrap_or_default();
    let nm = get_string_option(agent, o, "numeric", &["always", "auto"], Some("always"))?.unwrap_or_default();
    let style: &'static str = match st.as_str() {
        "short" => "short",
        "narrow" => "narrow",
        _ => "long",
    };
    let numeric: &'static str = if nm == "auto" { "auto" } else { "always" };
    // [[NumberFormat]]: ! Construct(%NumberFormat%, « locale, { numberingSystem } »).
    let nf_opts = agent.new_object(None);
    put_str(agent, nf_opts, "numberingSystem", &numbering);
    let loc = agent.string(&r.locale);
    let nf = number::init(agent, loc, Value::Object(nf_opts))?;
    let data_locale = best_available(fields_available(), &r.data_locale).unwrap_or_else(|| "en".to_string());
    let base = r.locale.split("-u-").next().unwrap_or(&r.locale).to_string();
    let plural_lang = best_available(number::plural_available(), &base).unwrap_or_else(|| "en".to_string());
    let d = RelativeTimeFormatData { locale: r.locale, data_locale, style, numeric, numbering, nf: Box::new(nf), plural_lang };
    Ok(Value::Object(new_intl(agent, proto, IntlData::RelativeTimeFormat(Box::new(d)))))
}

fn rtf_of(agent: &Agent, v: Value) -> Option<&RelativeTimeFormatData> {
    intl_of(agent, v, |d| if let IntlData::RelativeTimeFormat(s) = d { Some(&**s) } else { None })
}

fn this_rtf(agent: &mut Agent, this: Value, method: &str) -> JsResult<()> {
    if rtf_of(agent, this).is_none() {
        return Err(agent.type_error(&format!("Intl.RelativeTimeFormat.prototype.{method} called on an incompatible receiver")));
    }
    Ok(())
}

/// SingularRelativeTimeUnit (17.5.1).
fn singular(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "second" | "seconds" => "second",
        "minute" | "minutes" => "minute",
        "hour" | "hours" => "hour",
        "day" | "days" => "day",
        "week" | "weeks" => "week",
        "month" | "months" => "month",
        "quarter" | "quarters" => "quarter",
        "year" | "years" => "year",
        _ => return None,
    })
}

/// A part: its type, its text and the unit it belongs to (None for literals).
type RtPart = (&'static str, String, Option<&'static str>);

/// PartitionRelativeTimePattern (17.5.2) after the arguments are read; Err is a RangeError's
/// message.
fn partition(d: &RelativeTimeFormatData, value: f64, unit: &str) -> Result<Vec<RtPart>, String> {
    if !value.is_finite() {
        return Err("Intl.RelativeTimeFormat: the value must be finite".into());
    }
    let Some(unit) = singular(unit) else {
        return Err(format!("Invalid unit argument for format() '{}'", short(unit)));
    };
    let style = match d.style {
        "short" => "-short",
        "narrow" => "-narrow",
        _ => "",
    };
    let item = |key: &str| field_item(&d.data_locale, unit, style, key).or_else(|| field_item("en", unit, style, key));
    if d.numeric == "auto" {
        let vs = crate::number_to_string(value);
        if let Some(w) = item(&format!("r{vs}")) {
            return Ok(vec![("literal", w.to_string(), None)]);
        }
    }
    let past = value < 0.0 || (value == 0.0 && value.is_sign_negative());
    let v = value.abs();
    let num = Num::from_f64(v);
    let parts = d.nf.partition(&num);
    // ResolvePlural with PluralRules' default digits, which are NumberFormat's here.
    let (_, digits) = number::format_numeric_to_string(&d.nf.digits, &Dec::from_f64(v));
    let category = plural_rules::select(&d.plural_lang, false, &Operands::from_text(&digits));
    let t = if past { 'p' } else { 'f' };
    let pattern = item(&format!("{t}:{category}"))
        .or_else(|| item(&format!("{t}:other")))
        .unwrap_or(if past { "-{0}" } else { "+{0}" });
    // MakePartsList (17.5.3).
    let mut out: Vec<RtPart> = Vec::new();
    match pattern.find("{0}") {
        Some(i) => {
            if i > 0 {
                out.push(("literal", pattern[..i].to_string(), None));
            }
            for p in parts {
                out.push((p.typ, p.value, Some(unit)));
            }
            if i + 3 < pattern.len() {
                out.push(("literal", pattern[i + 3..].to_string(), None));
            }
        }
        None => out.push(("literal", pattern.to_string(), None)),
    }
    Ok(out)
}

fn read_args(agent: &mut Agent, this: Value, args: &[Value], method: &str) -> JsResult<Vec<RtPart>> {
    this_rtf(agent, this, method)?;
    let value = agent.to_number(arg(args, 0))?;
    let u = agent.to_string(arg(args, 1))?;
    let unit = agent.heap.to_rust_string(u);
    let Some(d) = rtf_of(agent, this) else { unreachable!() };
    partition(d, value, &unit).map_err(|m| agent.range_error(&m))
}

fn format(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let parts = read_args(agent, this, args, "format")?;
    let s: String = parts.into_iter().map(|p| p.1).collect();
    Ok(agent.string(&s))
}

fn format_to_parts(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let parts = read_args(agent, this, args, "formatToParts")?;
    let a = agent.array_create(0.0, None)?;
    for (i, (typ, value, unit)) in parts.into_iter().enumerate() {
        let o = agent.new_plain_object();
        put_str(agent, o, "type", typ);
        put_str(agent, o, "value", &value);
        if let Some(u) = unit {
            put_str(agent, o, "unit", u);
        }
        agent.create_data_property_or_throw(a, PropertyKey::Index(i as u32), Value::Object(o))?;
    }
    Ok(Value::Object(a))
}

fn resolved_options(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_rtf(agent, this, "resolvedOptions")?;
    let Some(d) = rtf_of(agent, this) else { unreachable!() };
    let (locale, style, numeric, numbering) = (d.locale.clone(), d.style, d.numeric, d.numbering.clone());
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &locale);
    put_str(agent, o, "style", style);
    put_str(agent, o, "numeric", numeric);
    put_str(agent, o, "numberingSystem", &numbering);
    Ok(Value::Object(o))
}

fn supported_locales_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, fields_available(), &req, arg(args, 1))
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "RelativeTimeFormat",
        ctor,
        0,
        &[("supportedLocalesOf", supported_locales_of, 1)],
        &[("format", format, 2), ("formatToParts", format_to_parts, 2), ("resolvedOptions", resolved_options, 0)],
        None,
    );
    agent.intrinsics.intl_protos[9] = p;
    agent.intrinsics.intl_ctors[9] = Some(c);
}
