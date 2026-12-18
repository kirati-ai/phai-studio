//! Intl.Collator (ECMA-402 10) and String.prototype.localeCompare (19.1.1), on the collation of
//! `crate::intl::collate`.

use std::collections::HashMap;

use super::*;
use crate::intl::collate::{self, CaseFirst, Strength};

pub struct CollatorData {
    pub locale: String,
    pub usage: String,
    pub sensitivity: String,
    pub ignore_punctuation: bool,
    pub collation: String,
    pub numeric: bool,
    pub case_first: String,
    pub options: collate::Options,
}

/// The BCP 47 collation names this engine has a tailoring for in some locale, and their CLDR
/// names; "und" is root's, which every locale has (eor, emoji).
const COLLATIONS: &[(&str, &str, &str)] = &[("de", "phonebk", "phonebook"), ("und", "emoji", "emoji"), ("und", "eor", "eor")];

pub(crate) fn collation_known(co: &str) -> bool {
    COLLATIONS.iter().any(|&(l, c, typ)| c == co && collate::has_tailoring(l, typ))
}

/// The collation types a language has (its own and root's), as Intl.Locale's getCollations
/// lists them: sorted, without "standard" and "search".
pub(crate) fn collations_for(lang: &str) -> Vec<String> {
    let mut v: Vec<String> = COLLATIONS
        .iter()
        .filter(|&&(l, _, typ)| (l == lang || l == "und") && collate::has_tailoring(l, typ))
        .map(|&(_, c, _)| c.to_string())
        .collect();
    v.sort();
    v
}

/// The language and CLDR type of a collation for a language: its own, else root's.
fn collation_type(lang: &str, co: &str) -> Option<(&'static str, &'static str)> {
    COLLATIONS
        .iter()
        .find(|&&(l, c, _)| l == lang && c == co)
        .or_else(|| COLLATIONS.iter().find(|&&(l, c, _)| l == "und" && c == co))
        .map(|&(l, _, t)| (l, t))
}

fn language_of(locale: &str) -> String {
    locale.split('-').next().unwrap_or("").to_string()
}

fn key_values(data_locale: &str, key: &str) -> Vec<Option<String>> {
    let lang = language_of(data_locale);
    match key {
        "co" => {
            let mut v = vec![None];
            v.extend(collations_for(&lang).into_iter().map(Some));
            v
        }
        "kf" => ["false", "lower", "upper"].iter().map(|s| Some(s.to_string())).collect(),
        "kn" => ["false", "true"].iter().map(|s| Some(s.to_string())).collect(),
        _ => vec![None],
    }
}

/// The steps of the Intl.Collator constructor (10.1.1) after OrdinaryCreateFromConstructor.
pub(crate) fn init(agent: &mut Agent, locales: Value, options: Value) -> JsResult<CollatorData> {
    let requested = canonicalize_locale_list(agent, locales)?;
    let o = coerce_options_to_object(agent, options)?;
    let usage = get_string_option(agent, o, "usage", &["sort", "search"], Some("sort"))?.unwrap_or_default();
    locale_matcher(agent, o)?;
    let collation = get_string_option(agent, o, "collation", &[], None)?;
    if let Some(c) = &collation {
        if !is_type_sequence(c) {
            return Err(agent.range_error(&format!("Invalid collation: {}", short(c))));
        }
    }
    let numeric = get_bool_option(agent, o, "numeric", None)?.map(|b| b.to_string());
    let case_first = get_string_option(agent, o, "caseFirst", &["upper", "lower", "false"], None)?;
    let mut opts: HashMap<&str, Option<String>> = HashMap::new();
    opts.insert("co", collation);
    opts.insert("kn", numeric);
    opts.insert("kf", case_first);
    let r = resolve_locale(agent, AVAILABLE_COLLATOR, &requested, &["co", "kf", "kn"], &key_values, &opts);
    let collation = r.get("co").unwrap_or("default").to_string();
    let numeric = r.get("kn") == Some("true");
    let case_first = r.get("kf").unwrap_or("false").to_string();
    let sensitivity = get_string_option(agent, o, "sensitivity", &["base", "accent", "case", "variant"], None)?
        .unwrap_or_else(|| "variant".to_string());
    let lang = language_of(&r.data_locale);
    let tailoring = match collation_type(&lang, &collation) {
        Some((l, t)) => collate::tailoring(l, t),
        None if usage == "search" && collate::has_tailoring(&lang, "search") => collate::tailoring(&lang, "search"),
        None => None,
    }
    .or_else(|| collate::tailoring(&lang, "standard"));
    let default_ip = tailoring.is_some_and(|t| t.shifted_default);
    let ignore_punctuation = get_bool_option(agent, o, "ignorePunctuation", Some(default_ip))?.unwrap_or(default_ip);
    let options = collate::Options {
        tailoring,
        strength: match sensitivity.as_str() {
            "base" => Strength::Base,
            "accent" => Strength::Accent,
            "case" => Strength::Case,
            _ => Strength::Variant,
        },
        shifted: ignore_punctuation,
        numeric,
        case_first: match case_first.as_str() {
            "upper" => CaseFirst::Upper,
            "lower" => CaseFirst::Lower,
            _ => CaseFirst::Off,
        },
    };
    Ok(CollatorData { locale: r.locale, usage, sensitivity, ignore_punctuation, collation, numeric, case_first, options })
}

fn ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let nt = match nt {
        Some(n) => n,
        None => agent.intrinsics.intl_ctors[0].unwrap_or(agent.intrinsics.object_constructor),
    };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[0])?;
    let data = init(agent, arg(args, 0), arg(args, 1))?;
    Ok(Value::Object(new_intl(agent, proto, IntlData::Collator(data))))
}

fn this_collator(agent: &mut Agent, this: Value, method: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if intl_of(agent, this, |d| if let IntlData::Collator(c) = d { Some(c) } else { None }).is_some() => Ok(o),
        _ => Err(agent.type_error(&format!("Intl.Collator.prototype.{method} called on an incompatible receiver"))),
    }
}

fn compare_with(agent: &mut Agent, c: ObjRef, x: Value, y: Value) -> JsResult<Value> {
    let xs = agent.to_string(x)?;
    let ys = agent.to_string(y)?;
    let a = agent.heap.units_of(xs).to_vec();
    let b = agent.heap.units_of(ys).to_vec();
    let Some(d) = intl_of(agent, Value::Object(c), |d| if let IntlData::Collator(c) = d { Some(c) } else { None }) else {
        return Err(agent.type_error("not a collator"));
    };
    Ok(Value::Number(match collate::compare(&d.options, &a, &b) {
        std::cmp::Ordering::Less => -1.0,
        std::cmp::Ordering::Equal => 0.0,
        std::cmp::Ordering::Greater => 1.0,
    }))
}

/// The [[BoundCompare]] function (10.3.3.1): its collator in its slot.
fn bound_compare(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let c = match &agent.heap.obj(f).kind {
        ObjectKind::Closure(cl) => cl.slots[0],
        _ => Value::Undefined,
    };
    let Value::Object(c) = c else { return Err(agent.type_error("not a collator")) };
    compare_with(agent, c, arg(args, 0), arg(args, 1))
}

/// get Intl.Collator.prototype.compare (10.3.3).
fn compare_getter(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let c = this_collator(agent, this, "compare")?;
    if let Some(b) = intl_obj_mut(agent, c).and_then(|o| o.bound) {
        return Ok(Value::Object(b));
    }
    let f = agent.new_closure(bound_compare, vec![Value::Object(c)], 2);
    if let Some(o) = intl_obj_mut(agent, c) {
        o.bound = Some(f);
    }
    Ok(Value::Object(f))
}

/// Intl.Collator.prototype.resolvedOptions (10.3.4).
fn resolved_options(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let c = this_collator(agent, this, "resolvedOptions")?;
    let Some(d) = intl_of(agent, Value::Object(c), |d| if let IntlData::Collator(c) = d { Some(c) } else { None }) else {
        unreachable!()
    };
    let (locale, usage, sens, ip, col, num, cf) =
        (d.locale.clone(), d.usage.clone(), d.sensitivity.clone(), d.ignore_punctuation, d.collation.clone(), d.numeric, d.case_first.clone());
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &locale);
    put_str(agent, o, "usage", &usage);
    put_str(agent, o, "sensitivity", &sens);
    put(agent, o, "ignorePunctuation", Value::Bool(ip));
    put_str(agent, o, "collation", &col);
    put(agent, o, "numeric", Value::Bool(num));
    put_str(agent, o, "caseFirst", &cf);
    Ok(Value::Object(o))
}

fn supported_locales_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, AVAILABLE_COLLATOR, &req, arg(args, 1))
}

/// String.prototype.localeCompare (ECMA-402 19.1.1).
pub(crate) fn locale_compare(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if this.is_nullish() {
        return Err(agent.type_error("String.prototype.localeCompare called on null or undefined"));
    }
    let s = agent.to_string(this)?;
    let that = agent.to_string(arg(args, 0))?;
    let proto = agent.intrinsics.intl_protos[0];
    let data = init(agent, arg(args, 1), arg(args, 2))?;
    let c = new_intl(agent, proto, IntlData::Collator(data));
    compare_with(agent, c, Value::String(s), Value::String(that))
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "Collator",
        ctor,
        0,
        &[("supportedLocalesOf", supported_locales_of, 1)],
        &[("resolvedOptions", resolved_options, 0)],
        None,
    );
    getter(agent, p, "compare", compare_getter);
    agent.intrinsics.intl_protos[0] = p;
    agent.intrinsics.intl_ctors[0] = Some(c);
}
