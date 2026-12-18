//! Intl.DurationFormat (ECMA-402 15, 2025): each unit of a duration formatted by a NumberFormat
//! (a unit style, or numeric with the locale's time separator: 1:02:03.5), the pieces joined by
//! ListFormat's unit list of the style.

use std::collections::HashMap;

use super::misc::{list_patterns, ListFormatData};
use super::number::{self, Num, NumberFormatData};
use super::*;
use crate::intl::decimal::Dec;

/// The units in order, their styles and their digital style (Table 20).
const UNITS: [(&str, &[&str], &str); 10] = [
    ("years", &["long", "short", "narrow"], "short"),
    ("months", &["long", "short", "narrow"], "short"),
    ("weeks", &["long", "short", "narrow"], "short"),
    ("days", &["long", "short", "narrow"], "short"),
    ("hours", &["long", "short", "narrow", "numeric", "2-digit"], "numeric"),
    ("minutes", &["long", "short", "narrow", "numeric", "2-digit"], "numeric"),
    ("seconds", &["long", "short", "narrow", "numeric", "2-digit"], "numeric"),
    ("milliseconds", &["long", "short", "narrow", "numeric"], "numeric"),
    ("microseconds", &["long", "short", "narrow", "numeric"], "numeric"),
    ("nanoseconds", &["long", "short", "narrow", "numeric"], "numeric"),
];

pub struct DurationFormatData {
    pub locale: String,
    pub data_locale: String,
    pub numbering: String,
    pub style: &'static str,
    /// Each unit's style (long, short, narrow, numeric, 2-digit, fractional) and display
    /// (auto, always), in UNITS' order.
    pub units: [(&'static str, &'static str); 10],
    pub fractional_digits: Option<u8>,
}

fn intern(s: &str) -> &'static str {
    const ALL: [&str; 10] = ["long", "short", "narrow", "numeric", "2-digit", "fractional", "digital", "auto", "always", ""];
    ALL.iter().copied().find(|a| *a == s).unwrap_or("")
}

/// GetDurationUnitOptions (15.5.6): (style, display).
fn unit_options(
    agent: &mut Agent,
    o: ObjRef,
    unit: &str,
    base: &str,
    styles: &[&str],
    digital_base: &'static str,
    prev: &str,
) -> JsResult<(&'static str, &'static str)> {
    let s = get_string_option(agent, o, unit, styles, None)?;
    let mut display_default = "always";
    let mut style: &'static str = match s {
        Some(s) => intern(&s),
        None => {
            if base == "digital" {
                if !matches!(unit, "hours" | "minutes" | "seconds") {
                    display_default = "auto";
                }
                digital_base
            } else if matches!(prev, "fractional" | "numeric" | "2-digit") {
                if !matches!(unit, "minutes" | "seconds") {
                    display_default = "auto";
                }
                "numeric"
            } else {
                display_default = "auto";
                intern(base)
            }
        }
    };
    if style == "numeric" && matches!(unit, "milliseconds" | "microseconds" | "nanoseconds") {
        style = "fractional";
        display_default = "auto";
    }
    let field = format!("{unit}Display");
    let display = get_string_option(agent, o, &field, &["auto", "always"], Some(display_default))?.unwrap_or_default();
    let display = intern(&display);
    if display == "always" && style == "fractional" {
        return Err(agent.range_error(&format!("Intl.DurationFormat: {unit} cannot be displayed always when fractional")));
    }
    if prev == "fractional" && style != "fractional" {
        return Err(agent.range_error(&format!("Intl.DurationFormat: {unit} must be numeric after a fractional unit")));
    }
    if matches!(prev, "numeric" | "2-digit") {
        if !matches!(style, "fractional" | "numeric" | "2-digit") {
            return Err(agent.range_error(&format!("Intl.DurationFormat: {unit} must be numeric after a numeric unit")));
        }
        if matches!(unit, "minutes" | "seconds") {
            style = "2-digit";
        }
    }
    Ok((style, display))
}

fn ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor Intl.DurationFormat requires 'new'")) };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[11])?;
    let requested = canonicalize_locale_list(agent, arg(args, 0))?;
    let o = get_options_object(agent, arg(args, 1))?;
    locale_matcher(agent, o)?;
    let nu = get_string_option(agent, o, "numberingSystem", &[], None)?;
    if let Some(n) = &nu {
        if !is_type_sequence(n) {
            return Err(agent.range_error(&format!("Invalid numberingSystem: {}", short(n))));
        }
    }
    let mut opts: HashMap<&str, Option<String>> = HashMap::new();
    opts.insert("nu", nu);
    let r = resolve_locale(agent, number::num_available(), &requested, &["nu"], &number::nu_values, &opts);
    let numbering = r.get("nu").unwrap_or("latn").to_string();
    let style = get_string_option(agent, o, "style", &["long", "short", "narrow", "digital"], Some("short"))?.unwrap_or_default();
    let style = intern(&style);
    let mut units = [("", ""); 10];
    let mut prev: &'static str = "";
    for (i, (unit, styles, digital_base)) in UNITS.iter().enumerate() {
        let (s, d) = unit_options(agent, o, unit, style, styles, digital_base, prev)?;
        units[i] = (s, d);
        if matches!(*unit, "hours" | "minutes" | "seconds" | "milliseconds" | "microseconds") {
            prev = s;
        }
    }
    let fd = get_number_option(agent, o, "fractionalDigits", 0.0, 9.0, None)?;
    let data_locale = best_available(number::num_available(), &r.data_locale).unwrap_or_else(|| "en".to_string());
    let d = DurationFormatData {
        locale: r.locale,
        data_locale,
        numbering,
        style,
        units,
        fractional_digits: fd.map(|v| v as u8),
    };
    Ok(Value::Object(new_intl(agent, proto, IntlData::DurationFormat(Box::new(d)))))
}

fn df_of(agent: &Agent, v: Value) -> Option<&DurationFormatData> {
    intl_of(agent, v, |d| if let IntlData::DurationFormat(s) = d { Some(&**s) } else { None })
}

/// A duration record: years ... nanoseconds, in UNITS' order.
type Record = [f64; 10];

/// ToDurationRecord (15.5.1): the fields read in alphabetical order, each ToIntegerIfIntegral.
fn to_record(agent: &mut Agent, v: Value) -> JsResult<Record> {
    // A Temporal.Duration gives its own fields, not its (perhaps changed) getters.
    if let Some(crate::builtins::temporal::TemporalData::Duration(r)) = crate::builtins::temporal::data_of(agent, v) {
        return Ok(r);
    }
    // A string is a Temporal duration string (ECMA-402 with Temporal: ToTemporalDuration).
    if matches!(v, Value::String(_)) {
        return crate::builtins::temporal::duration::to_duration(agent, v);
    }
    let Value::Object(o) = v else {
        return Err(if matches!(v, Value::String(_)) {
            agent.range_error("Intl.DurationFormat: a duration must be an object, not a string")
        } else {
            agent.type_error("Intl.DurationFormat: a duration must be an object")
        });
    };
    let mut r: Record = [0.0; 10];
    let mut any = false;
    // days, hours, microseconds, milliseconds, minutes, months, nanoseconds, seconds, weeks, years
    for i in [3usize, 4, 8, 7, 5, 1, 9, 6, 2, 0] {
        let k = agent.key(UNITS[i].0);
        let x = agent.get(o, k, Value::Object(o))?;
        if x.is_undefined() {
            continue;
        }
        any = true;
        let n = agent.to_number(x)?;
        if !n.is_finite() || n.trunc() != n {
            return Err(agent.range_error(&format!("Intl.DurationFormat: {} must be an integer", UNITS[i].0)));
        }
        r[i] = n + 0.0;
    }
    if !any {
        return Err(agent.type_error("Intl.DurationFormat: a duration needs at least one unit"));
    }
    if !is_valid(&r) {
        return Err(agent.range_error("Intl.DurationFormat: the duration is out of range or has mixed signs"));
    }
    Ok(r)
}

/// IsValidDuration (Temporal 7.5.x): one sign, years / months / weeks below 2^32, and the time
/// in seconds below 2^53, counted exactly in nanoseconds.
fn is_valid(r: &Record) -> bool {
    let pos = r.iter().any(|&v| v > 0.0);
    let neg = r.iter().any(|&v| v < 0.0);
    if pos && neg {
        return false;
    }
    if r[..3].iter().any(|v| v.abs() >= 4_294_967_296.0) {
        return false;
    }
    // Each larger than this alone is beyond 2^53 seconds, and keeps the sums inside i128.
    if r[3..].iter().any(|v| v.abs() >= 1e27) {
        return false;
    }
    let ns = |v: f64, f: i128| (v as i128).checked_mul(f);
    let parts = [
        ns(r[3], 86_400_000_000_000),
        ns(r[4], 3_600_000_000_000),
        ns(r[5], 60_000_000_000),
        ns(r[6], 1_000_000_000),
        ns(r[7], 1_000_000),
        ns(r[8], 1_000),
        ns(r[9], 1),
    ];
    let mut total: i128 = 0;
    for p in parts {
        match p.and_then(|p| total.checked_add(p)) {
            Some(t) => total = t,
            None => return false,
        }
    }
    total.abs() < (1i128 << 53) * 1_000_000_000
}

/// The seconds (exponent 9), milliseconds (6) or microseconds (3) with the smaller units as
/// their fraction, exactly (ComputeFractionalDigits).
fn fractional(r: &Record, exponent: u32) -> Num {
    let (whole, smaller) = match exponent {
        9 => (r[6], &r[7..]),
        6 => (r[7], &r[8..]),
        _ => (r[8], &r[9..]),
    };
    if smaller.iter().all(|v| *v == 0.0) {
        return Num::from_f64(whole);
    }
    let mut ns: i128 = r[9] as i128;
    if exponent >= 3 {
        ns += r[8] as i128 * 1_000;
    }
    if exponent >= 6 {
        ns += r[7] as i128 * 1_000_000;
    }
    if exponent >= 9 {
        ns += r[6] as i128 * 1_000_000_000;
    }
    let e = 10i128.pow(exponent);
    let (q, rem) = (ns.abs() / e, ns.abs() % e);
    let frac = format!("{:0width$}", rem, width = exponent as usize);
    let frac = frac.trim_end_matches('0');
    let text = format!("{}{q}{}{frac}", if ns < 0 { "-" } else { "" }, if frac.is_empty() { "" } else { "." });
    Dec::parse(&text).map(Num::D).unwrap_or(Num::NaN)
}

/// A part: type, text, unit (None for the list's literals).
type DfPart = (&'static str, String, Option<&'static str>);

fn make_nf(agent: &mut Agent, locale: &str, opts: &[(&str, Value)]) -> JsResult<NumberFormatData> {
    let o = agent.new_object(None);
    for (k, v) in opts {
        put(agent, o, k, *v);
    }
    let loc = agent.string(locale);
    number::init(agent, loc, Value::Object(o))
}

/// PartitionDurationFormatPattern (15.5.7).
fn partition(agent: &mut Agent, d: &DurationFormatData, r: &Record) -> JsResult<Vec<DfPart>> {
    // The numbering system's own (arabext writes U+066B between hours and minutes).
    let sep = super::datetime::number_symbol(&d.data_locale, &d.numbering, "timeSeparator").unwrap_or_else(|| ":".to_string());
    let negative = r.iter().any(|&v| v < 0.0);
    let mut result: Vec<Vec<DfPart>> = Vec::new();
    let mut need_separator = false;
    let mut show_sign = true;
    for (i, (unit, _, _)) in UNITS.iter().enumerate() {
        let (style, display) = d.units[i];
        let nf_unit: &'static str = &unit[..unit.len() - 1];
        let nf_unit: &'static str = match nf_unit {
            "year" => "year",
            "month" => "month",
            "week" => "week",
            "day" => "day",
            "hour" => "hour",
            "minute" => "minute",
            "second" => "second",
            "millisecond" => "millisecond",
            "microsecond" => "microsecond",
            _ => "nanosecond",
        };
        let mut value = Num::from_f64(r[i]);
        let mut opts: Vec<(&str, Value)> = Vec::new();
        let mut done = false;
        if (6..=8).contains(&i) && d.units[i + 1].0 == "fractional" {
            value = fractional(r, [9, 6, 3][i - 6]);
            let max = d.fractional_digits.unwrap_or(9) as f64;
            let min = d.fractional_digits.unwrap_or(0) as f64;
            opts.push(("maximumFractionDigits", Value::Number(max)));
            opts.push(("minimumFractionDigits", Value::Number(min)));
            let trunc = agent.string("trunc");
            opts.push(("roundingMode", trunc));
            done = true;
        }
        let mut required = false;
        if *unit == "minutes" && need_separator {
            required = d.units[6].1 == "always" || r[6..].iter().any(|v| *v != 0.0);
        }
        let is_zero = match &value {
            Num::D(x) => x.is_zero(),
            _ => false,
        };
        if !is_zero || display != "auto" || required {
            if show_sign {
                show_sign = false;
                if is_zero && negative {
                    value = Num::from_f64(-0.0);
                }
            } else {
                let never = agent.string("never");
                opts.push(("signDisplay", never));
            }
            let nu = agent.string(&d.numbering);
            opts.push(("numberingSystem", nu));
            if style == "2-digit" {
                opts.push(("minimumIntegerDigits", Value::Number(2.0)));
            }
            if !matches!(style, "numeric" | "2-digit" | "fractional") {
                let u = agent.string("unit");
                opts.push(("style", u));
                let un = agent.string(nf_unit);
                opts.push(("unit", un));
                let ud = agent.string(style);
                opts.push(("unitDisplay", ud));
            } else {
                opts.push(("useGrouping", Value::Bool(false)));
            }
            let nf = make_nf(agent, &d.locale, &opts)?;
            let mut list: Vec<DfPart> = if need_separator { result.pop().unwrap_or_default() } else { Vec::new() };
            if need_separator {
                list.push(("literal", sep.clone(), None));
            }
            for p in nf.partition(&value) {
                list.push((p.typ, p.value, Some(nf_unit)));
            }
            if !need_separator && matches!(style, "2-digit" | "numeric") {
                need_separator = true;
            }
            result.push(list);
        }
        if done {
            break;
        }
    }
    // ListFormat of type unit, the duration's style (digital as short).
    let list_style = match d.style {
        "long" => "unit",
        "narrow" => "unit-narrow",
        _ => "unit-short",
    };
    let lf = ListFormatData {
        locale: d.locale.clone(),
        typ: "unit",
        style: "short",
        patterns: list_patterns(&d.data_locale, list_style),
    };
    let strings: Vec<Vec<u16>> =
        result.iter().map(|ps| ps.iter().map(|p| p.1.as_str()).collect::<String>().encode_utf16().collect()).collect();
    let mut out: Vec<DfPart> = Vec::new();
    let mut pieces = result.into_iter();
    for (is_elem, text) in super::misc::list_parts(&lf, &strings) {
        if is_elem {
            out.extend(pieces.next().unwrap_or_default());
        } else {
            out.push(("literal", String::from_utf16_lossy(&text), None));
        }
    }
    Ok(out)
}

fn this_df(agent: &mut Agent, this: Value, method: &str) -> JsResult<()> {
    if df_of(agent, this).is_none() {
        return Err(agent.type_error(&format!("Intl.DurationFormat.prototype.{method} called on an incompatible receiver")));
    }
    Ok(())
}

fn parts_of(agent: &mut Agent, this: Value, args: &[Value], method: &str) -> JsResult<Vec<DfPart>> {
    this_df(agent, this, method)?;
    let r = to_record(agent, arg(args, 0))?;
    let Some(d) = df_of(agent, this) else { unreachable!() };
    let d = DurationFormatData {
        locale: d.locale.clone(),
        data_locale: d.data_locale.clone(),
        numbering: d.numbering.clone(),
        style: d.style,
        units: d.units,
        fractional_digits: d.fractional_digits,
    };
    partition(agent, &d, &r)
}

pub(crate) fn format(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let parts = parts_of(agent, this, args, "format")?;
    let s: String = parts.into_iter().map(|p| p.1).collect();
    Ok(agent.string(&s))
}

fn format_to_parts(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let parts = parts_of(agent, this, args, "formatToParts")?;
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
    this_df(agent, this, "resolvedOptions")?;
    let Some(d) = df_of(agent, this) else { unreachable!() };
    let (locale, numbering, style, units, fd) = (d.locale.clone(), d.numbering.clone(), d.style, d.units, d.fractional_digits);
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &locale);
    put_str(agent, o, "numberingSystem", &numbering);
    put_str(agent, o, "style", style);
    for (i, (unit, _, _)) in UNITS.iter().enumerate() {
        let (s, disp) = units[i];
        put_str(agent, o, unit, if s == "fractional" { "numeric" } else { s });
        put_str(agent, o, &format!("{unit}Display"), disp);
    }
    if let Some(f) = fd {
        put(agent, o, "fractionalDigits", Value::Number(f as f64));
    }
    Ok(Value::Object(o))
}

fn supported_locales_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, number::num_available(), &req, arg(args, 1))
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "DurationFormat",
        ctor,
        0,
        &[("supportedLocalesOf", supported_locales_of, 1)],
        &[("format", format, 1), ("formatToParts", format_to_parts, 1), ("resolvedOptions", resolved_options, 0)],
        None,
    );
    agent.intrinsics.intl_protos[11] = p;
    agent.intrinsics.intl_ctors[11] = Some(c);
}
