//! Intl.PluralRules (ECMA-402 17): CLDR's plural rules of every language
//! (`crate::intl::plural_rules`), on numbers rounded as NumberFormat rounds them.

use super::number::{self, Digits};
use super::*;
use crate::intl::decimal::Dec;
use crate::intl::plural_rules::{self, Operands};

pub struct PluralRulesData {
    pub locale: String,
    pub ordinal: bool,
    pub notation: String,
    pub compact_display: Option<String>,
    pub digits: Digits,
}

/// InitializePluralRules (17.1.2) after OrdinaryCreateFromConstructor.
fn init(agent: &mut Agent, locales: Value, options: Value) -> JsResult<PluralRulesData> {
    let requested = canonicalize_locale_list(agent, locales)?;
    let o = coerce_options_to_object(agent, options)?;
    locale_matcher(agent, o)?;
    let t = get_string_option(agent, o, "type", &["cardinal", "ordinal"], Some("cardinal"))?.unwrap_or_default();
    let notation = get_string_option(agent, o, "notation", &["standard", "scientific", "engineering", "compact"], Some("standard"))?
        .unwrap_or_default();
    let compact = get_string_option(agent, o, "compactDisplay", &["short", "long"], Some("short"))?.unwrap_or_default();
    let digits = number::set_digit_options(agent, o, 0, 3, &notation)?;
    let none = std::collections::HashMap::new();
    let r = resolve_locale(agent, number::plural_available(), &requested, &[], &|_, _| vec![None], &none);
    Ok(PluralRulesData {
        locale: r.locale,
        ordinal: t == "ordinal",
        compact_display: if notation == "compact" { Some(compact) } else { None },
        notation,
        digits,
    })
}

impl PluralRulesData {
    /// ResolvePlural (17.5.2): the category and the digits it was chosen on.
    fn resolve(&self, n: f64) -> (String, String) {
        if !n.is_finite() {
            return ("other".to_string(), String::new());
        }
        let x = Dec::from_f64(n);
        // The exponent of the notation (as NumberFormat's ComputeExponent).
        let exp = if x.is_zero() {
            0
        } else {
            let m = x.magnitude();
            match self.notation.as_str() {
                "scientific" => m,
                "engineering" => m.div_euclid(3) * 3,
                "compact" if m >= 3 => {
                    // CLDR's common compact steps (thousand, million...) for the plural only.
                    m.div_euclid(3) * 3
                }
                _ => 0,
            }
        };
        let (_, s) = number::format_numeric_to_string(&self.digits, &x.scale(-exp));
        let mut ops = Operands::from_text(&s);
        ops.exp = exp.max(0) as u32;
        let lang = self.locale.split("-u-").next().unwrap_or(&self.locale);
        (plural_rules::select(lang, self.ordinal, &ops), format!("{s}e{exp}"))
    }
}

fn this_pr(agent: &mut Agent, this: Value, method: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if pr_of(agent, this).is_some() => Ok(o),
        _ => Err(agent.type_error(&format!("Intl.PluralRules.prototype.{method} called on an incompatible receiver"))),
    }
}

fn pr_of(agent: &Agent, v: Value) -> Option<&PluralRulesData> {
    intl_of(agent, v, |d| if let IntlData::PluralRules(p) = d { Some(&**p) } else { None })
}

fn ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor Intl.PluralRules requires 'new'")) };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[3])?;
    let data = init(agent, arg(args, 0), arg(args, 1))?;
    Ok(Value::Object(new_intl(agent, proto, IntlData::PluralRules(Box::new(data)))))
}

/// Intl.PluralRules.prototype.select (17.3.4).
fn select(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let pr = this_pr(agent, this, "select")?;
    let n = agent.to_number(arg(args, 0))?;
    let c = pr_of(agent, Value::Object(pr)).map(|p| p.resolve(n).0).unwrap_or_default();
    Ok(agent.string(&c))
}

/// Intl.PluralRules.prototype.selectRange (17.3.5).
fn select_range(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let pr = this_pr(agent, this, "selectRange")?;
    let (a, b) = (arg(args, 0), arg(args, 1));
    if a.is_undefined() || b.is_undefined() {
        return Err(agent.type_error("start and end are required"));
    }
    let x = agent.to_number(a)?;
    let y = agent.to_number(b)?;
    if x.is_nan() || y.is_nan() {
        return Err(agent.range_error("Invalid number range: NaN"));
    }
    let Some(p) = pr_of(agent, Value::Object(pr)) else { unreachable!() };
    let (xc, xs) = p.resolve(x);
    let (yc, ys) = p.resolve(y);
    let c = if xs == ys {
        xc
    } else if p.ordinal {
        yc
    } else {
        plural_rules::select_range(&p.locale, &xc, &yc)
    };
    Ok(agent.string(&c))
}

/// Intl.PluralRules.prototype.resolvedOptions (17.3.3).
fn resolved_options(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let pr = this_pr(agent, this, "resolvedOptions")?;
    let Some(p) = pr_of(agent, Value::Object(pr)) else { unreachable!() };
    let (locale, ordinal, notation, compact, digits) =
        (p.locale.clone(), p.ordinal, p.notation.clone(), p.compact_display.clone(), p.digits.clone());
    let lang = locale.split("-u-").next().unwrap_or(&locale).to_string();
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &locale);
    put_str(agent, o, "type", if ordinal { "ordinal" } else { "cardinal" });
    put_str(agent, o, "notation", &notation);
    if let Some(c) = &compact {
        put_str(agent, o, "compactDisplay", c);
    }
    number::put_digits_head(agent, o, &digits);
    let cats: Vec<Value> = plural_rules::categories(&lang, ordinal).iter().map(|c| agent.string(c)).collect();
    let arr = agent.create_array_from_list(&cats);
    put(agent, o, "pluralCategories", Value::Object(arr));
    number::put_digits_tail(agent, o, &digits);
    Ok(Value::Object(o))
}

fn supported_locales_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, number::plural_available(), &req, arg(args, 1))
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "PluralRules",
        ctor,
        0,
        &[("supportedLocalesOf", supported_locales_of, 1)],
        &[("select", select, 1), ("selectRange", select_range, 2), ("resolvedOptions", resolved_options, 0)],
        None,
    );
    agent.intrinsics.intl_protos[3] = p;
    agent.intrinsics.intl_ctors[3] = Some(c);
}

