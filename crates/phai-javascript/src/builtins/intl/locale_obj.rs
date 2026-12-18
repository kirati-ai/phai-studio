//! Intl.Locale (ECMA-402 14) with the locale info getters (getCalendars ... getWeekInfo).

use super::*;
use crate::intl::locale::{add_likely, canonicalize, parse, remove_likely};

pub struct LocaleObj {
    pub tag: LanguageTag,
}

/// The [[Locale]] of an Intl.Locale object.
pub(crate) fn locale_tag(agent: &Agent, v: Value) -> Option<String> {
    intl_of(agent, v, |d| if let IntlData::Locale(l) = d { Some(l) } else { None }).map(|l| l.tag.to_tag())
}


/// WeekdayToString (14.5.x): "0".."7" to a weekday name.
fn weekday_to_string(fw: &str) -> String {
    match fw {
        "0" | "7" => "sun",
        "1" => "mon",
        "2" => "tue",
        "3" => "wed",
        "4" => "thu",
        "5" => "fri",
        "6" => "sat",
        _ => return fw.to_string(),
    }
    .to_string()
}

fn ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor Intl.Locale requires 'new'")) };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[4])?;
    let tag_v = arg(args, 0);
    if !matches!(tag_v, Value::String(_) | Value::Object(_)) {
        return Err(agent.type_error("First argument to Intl.Locale constructor can't be empty or missing"));
    }
    let tag = match locale_tag(agent, tag_v) {
        Some(t) => t,
        None => {
            let s = agent.to_string(tag_v)?;
            agent.heap.to_rust_string(s)
        }
    };
    let o = coerce_options_to_object(agent, arg(args, 1))?;
    let Some(mut t) = parse(&tag) else {
        return Err(agent.range_error(&format!("Incorrect locale information provided: {}", short(&tag))));
    };
    canonicalize(&mut t);
    // UpdateLanguageId (14.1.2).
    let language = get_string_option(agent, o, "language", &[], Some(&t.id.language.clone()))?.unwrap_or_default();
    if !locale::is_language(&language) {
        return Err(agent.range_error("Invalid language"));
    }
    let script = get_string_option(agent, o, "script", &[], t.id.script.clone().as_deref())?;
    if let Some(s) = &script {
        if !locale::is_script(s) {
            return Err(agent.range_error("Invalid script"));
        }
    }
    let region = get_string_option(agent, o, "region", &[], t.id.region.clone().as_deref())?;
    if let Some(r) = &region {
        if !locale::is_region(r) {
            return Err(agent.range_error("Invalid region"));
        }
    }
    let base_variants = if t.id.variants.is_empty() { None } else { Some(t.id.variants.join("-")) };
    let variants = get_string_option(agent, o, "variants", &[], base_variants.as_deref())?;
    let mut vlist: Vec<String> = Vec::new();
    if let Some(v) = &variants {
        if v.is_empty() {
            return Err(agent.range_error("Invalid variants"));
        }
        for p in v.to_ascii_lowercase().split('-') {
            if !locale::is_variant(p) || vlist.iter().any(|x| x == p) {
                return Err(agent.range_error("Invalid variants"));
            }
            vlist.push(p.to_string());
        }
    }
    t.id.language = language.to_ascii_lowercase();
    t.id.script = script.map(|s| {
        let mut c = s.to_ascii_lowercase();
        c[..1].make_ascii_uppercase();
        c
    });
    t.id.region = region.map(|r| r.to_ascii_uppercase());
    t.id.variants = vlist;
    // The options of the relevant extension keys (14.1.1 steps 13-27), in their order.
    let mut opt: Vec<(&str, Option<String>)> = Vec::new();
    let check = |agent: &mut Agent, v: &Option<String>, what: &str| -> JsResult<()> {
        if let Some(x) = v {
            if !is_type_sequence(x) {
                return Err(agent.range_error(&format!("Invalid {what}")));
            }
        }
        Ok(())
    };
    let ca = get_string_option(agent, o, "calendar", &[], None)?;
    check(agent, &ca, "calendar")?;
    opt.push(("ca", ca));
    let co = get_string_option(agent, o, "collation", &[], None)?;
    check(agent, &co, "collation")?;
    opt.push(("co", co));
    let fw = get_string_option(agent, o, "firstDayOfWeek", &[], None)?.map(|f| weekday_to_string(&f));
    check(agent, &fw, "firstDayOfWeek")?;
    opt.push(("fw", fw));
    let hc = get_string_option(agent, o, "hourCycle", &["h11", "h12", "h23", "h24"], None)?;
    opt.push(("hc", hc));
    let kf = get_string_option(agent, o, "caseFirst", &["upper", "lower", "false"], None)?;
    opt.push(("kf", kf));
    let kn = get_bool_option(agent, o, "numeric", None)?.map(|b| b.to_string());
    opt.push(("kn", kn));
    let nu = get_string_option(agent, o, "numberingSystem", &[], None)?;
    check(agent, &nu, "numberingSystem")?;
    opt.push(("nu", nu));
    // MakeLocaleRecord (14.1.3).
    for (k, v) in opt {
        if let Some(v) = v {
            let cv = canonical_u_value(k, &v.to_ascii_lowercase());
            t.set_keyword(k, if cv.is_empty() { "true" } else { &cv });
        }
    }
    // The new tag must still be valid (a language from the options may make "root"...).
    let text = t.to_tag();
    let Some(mut t2) = parse(&text) else { return Err(agent.range_error("Incorrect locale information provided")) };
    canonicalize(&mut t2);
    Ok(Value::Object(new_intl(agent, proto, IntlData::Locale(Box::new(LocaleObj { tag: t2 })))))
}

fn this_locale(agent: &mut Agent, this: Value, method: &str) -> JsResult<LanguageTag> {
    match intl_of(agent, this, |d| if let IntlData::Locale(l) = d { Some(l) } else { None }) {
        Some(l) => Ok(l.tag.clone()),
        None => Err(agent.type_error(&format!("Intl.Locale.prototype.{method} called on an incompatible receiver"))),
    }
}

fn new_locale(agent: &mut Agent, tag: LanguageTag) -> Value {
    let proto = agent.intrinsics.intl_protos[4];
    Value::Object(new_intl(agent, proto, IntlData::Locale(Box::new(LocaleObj { tag }))))
}

fn opt_str(agent: &mut Agent, s: Option<&str>) -> Value {
    match s {
        Some(s) => agent.string(s),
        None => Value::Undefined,
    }
}

macro_rules! getters {
    ($($f:ident, $name:expr, |$agent:ident, $t:ident| $body:expr;)*) => {$(
        fn $f($agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            let $t = this_locale($agent, this, $name)?;
            Ok($body)
        }
    )*};
}

getters! {
    base_name, "baseName", |agent, t| { let s = t.id.to_tag(); agent.string(&s) };
    calendar, "calendar", |agent, t| opt_str(agent, t.keyword("ca"));
    case_first, "caseFirst", |agent, t| opt_str(agent, t.keyword("kf"));
    collation, "collation", |agent, t| opt_str(agent, t.keyword("co"));
    first_day, "firstDayOfWeek", |agent, t| opt_str(agent, t.keyword("fw"));
    hour_cycle, "hourCycle", |agent, t| opt_str(agent, t.keyword("hc"));
    numbering_system, "numberingSystem", |agent, t| opt_str(agent, t.keyword("nu"));
    numeric, "numeric", |agent, t| { let _ = &agent; Value::Bool(matches!(t.keyword("kn"), Some("") | Some("true"))) };
    language, "language", |agent, t| agent.string(&t.id.language);
    script, "script", |agent, t| opt_str(agent, t.id.script.as_deref());
    region, "region", |agent, t| opt_str(agent, t.id.region.as_deref());
    variants, "variants", |agent, t| { let v = t.id.variants.join("-"); if v.is_empty() { Value::Undefined } else { agent.string(&v) } };
    to_string, "toString", |agent, t| { let s = t.to_tag(); agent.string(&s) };
    maximize, "maximize", |agent, t| {
        let mut t = t;
        if let Some(m) = add_likely(&t.id) { t.id = m; }
        new_locale(agent, t)
    };
    minimize, "minimize", |agent, t| {
        let mut t = t;
        t.id = remove_likely(&t.id);
        new_locale(agent, t)
    };
}

fn list(agent: &mut Agent, items: &[String]) -> Value {
    let v: Vec<Value> = items.iter().map(|s| agent.string(s)).collect();
    Value::Object(agent.create_array_from_list(&v))
}

fn max_region(t: &LanguageTag) -> Option<String> {
    datetime::region_of(t)
}

getters! {
    get_calendars, "getCalendars", |agent, t| {
        let l = match t.keyword("ca") {
            Some(c) => vec![c.to_string()],
            None => datetime::calendars_for(datetime::region_of(&t).as_deref()),
        };
        list(agent, &l)
    };
    get_collations, "getCollations", |agent, t| {
        let l = match t.keyword("co") {
            Some(c) => vec![c.to_string()],
            None => collator::collations_for(&t.id.language),
        };
        list(agent, &l)
    };
    get_hour_cycles, "getHourCycles", |agent, t| {
        let l = match t.keyword("hc") {
            Some(c) => vec![c.to_string()],
            None => vec![datetime::default_hour_cycle(&t).to_string()],
        };
        list(agent, &l)
    };
    get_numbering_systems, "getNumberingSystems", |agent, t| {
        let l = match t.keyword("nu") {
            Some(c) => vec![c.to_string()],
            None => super::number::locale_numberings(&t.id.to_tag()),
        };
        list(agent, &l)
    };
    get_text_info, "getTextInfo", |agent, t| {
        // The script's direction from CLDR's script metadata; a script it does not know (Zyyy,
        // Zxxx, private use) or a language with no likely script has none.
        let script = t.id.script.clone().or_else(|| add_likely(&t.id).and_then(|m| m.script));
        let o = agent.new_plain_object();
        if let Some(dir) = script.as_deref().and_then(script_direction) {
            put_str(agent, o, "direction", dir);
        }
        Value::Object(o)
    };
    get_time_zones, "getTimeZones", |agent, t| {
        match &t.id.region {
            None => Value::Undefined,
            Some(r) => {
                let rl = r.to_ascii_lowercase();
                let mut l: Vec<String> = crate::intl::data::locale().time_zones.iter()
                    .filter(|(id, iana)| id.len() > 2 && id[..2] == rl && iana.contains('/') && !iana.starts_with("Etc/"))
                    .map(|(_, iana)| iana.clone()).collect();
                l.sort();
                l.dedup();
                list(agent, &l)
            }
        }
    };
    get_week_info, "getWeekInfo", |agent, t| {
        let region = max_region(&t);
        let (first, ws, we) = week_of(region.as_deref());
        let first = match t.keyword("fw") {
            Some(fw) => ["mon", "tue", "wed", "thu", "fri", "sat", "sun"].iter().position(|d| *d == fw).map(|i| i as u8 + 1),
            None => None,
        }.unwrap_or(first);
        // The weekend, weekendStart to weekendEnd (across Sunday when it wraps), in order.
        let mut days = Vec::new();
        let mut d = ws;
        loop {
            days.push(d as f64);
            if d == we || days.len() == 7 {
                break;
            }
            d = d % 7 + 1;
        }
        days.sort_by(|a, b| a.total_cmp(b));
        let o = agent.new_plain_object();
        put(agent, o, "firstDay", Value::Number(first as f64));
        let weekend = list_nums(agent, &days);
        put(agent, o, "weekend", weekend);
        Value::Object(o)
    };
}

/// "rtl" or "ltr" for a script CLDR's scriptMetadata.txt gives a direction (src/intl/data/scripts.txt).
fn script_direction(script: &str) -> Option<&'static str> {
    static S: &str = include_str!("../../intl/data/scripts.txt");
    S.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
        let (s, d) = l.split_once(' ')?;
        (s == script).then_some(if d.trim() == "R" { "rtl" } else { "ltr" })
    })
}

/// A region's first day of the week and its weekend's first and last days (1 Monday to 7
/// Sunday), from CLDR's weekData (src/intl/data/weeks.txt); the world's ("001") otherwise.
fn week_of(region: Option<&str>) -> (u8, u8, u8) {
    static S: &str = include_str!("../../intl/data/weeks.txt");
    let find = |r: &str| {
        S.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
            let mut f = l.split(' ');
            if f.next()? != r {
                return None;
            }
            let mut n = || f.next().and_then(|x| x.parse::<u8>().ok()).filter(|d| (1..=7).contains(d));
            Some((n()?, n()?, n()?))
        })
    };
    region.and_then(find).or_else(|| find("001")).unwrap_or((1, 6, 7))
}

fn list_nums(agent: &mut Agent, items: &[f64]) -> Value {
    let v: Vec<Value> = items.iter().map(|&n| Value::Number(n)).collect();
    Value::Object(agent.create_array_from_list(&v))
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "Locale",
        ctor,
        1,
        &[],
        &[
            ("getCalendars", get_calendars, 0),
            ("getCollations", get_collations, 0),
            ("getHourCycles", get_hour_cycles, 0),
            ("getNumberingSystems", get_numbering_systems, 0),
            ("getTextInfo", get_text_info, 0),
            ("getTimeZones", get_time_zones, 0),
            ("getWeekInfo", get_week_info, 0),
            ("maximize", maximize, 0),
            ("minimize", minimize, 0),
            ("toString", to_string, 0),
        ],
        None,
    );
    for (n, f) in [
        ("baseName", base_name as NativeFn),
        ("calendar", calendar),
        ("caseFirst", case_first),
        ("collation", collation),
        ("firstDayOfWeek", first_day),
        ("hourCycle", hour_cycle),
        ("language", language),
        ("numberingSystem", numbering_system),
        ("numeric", numeric),
        ("region", region),
        ("script", script),
        ("variants", variants),
    ] {
        getter(agent, p, n, f);
    }
    agent.intrinsics.intl_protos[4] = p;
    agent.intrinsics.intl_ctors[4] = Some(c);
}
