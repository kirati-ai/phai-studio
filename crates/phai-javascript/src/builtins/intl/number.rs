//! Intl.NumberFormat (ECMA-402 16) and Number/BigInt.prototype.toLocaleString (20.1, 20.3), on
//! the exact decimals of `crate::intl::decimal` and CLDR's number data (`data::numbers()`):
//! styles decimal, percent, currency (code, symbol, narrow symbol, name; accounting) and unit
//! (the sanctioned units and their -per- compounds), notations standard, scientific,
//! engineering and compact, every sign display, grouping and rounding option, numbering
//! systems with simple digits, formatToParts, formatRange and formatRangeToParts.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::*;
use crate::intl::data::{self, NumLocale};
use crate::intl::decimal::{self, Dec, Mode};
use crate::intl::plural_rules::{self, Operands};
use crate::runtime::convert::Hint;

/// The locales with number data (`tools/gen_numbers.py`).
/// NumberFormat's available locales: every locale the number data has (tools/gen_numbers.py:
/// 18 in full, every other base language CLDR has with its symbols and patterns).
pub(crate) fn num_available() -> &'static [&'static str] {
    static A: OnceLock<Vec<&'static str>> = OnceLock::new();
    A.get_or_init(|| {
        let mut v: Vec<&'static str> = data::numbers().keys().map(|k| &*Box::leak(k.clone().into_boxed_str())).collect();
        v.sort_unstable();
        v
    })
}

// ---------------------------------------------------------------------------- digit options

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundingType {
    Fraction,
    Significant,
    More,
    Less,
}

/// The slots SetNumberFormatDigitOptions (16.1.3) fills; NumberFormat and PluralRules share it.
#[derive(Clone, Debug)]
pub struct Digits {
    pub min_int: i64,
    pub min_frac: Option<i64>,
    pub max_frac: Option<i64>,
    pub min_sig: Option<i64>,
    pub max_sig: Option<i64>,
    pub rounding_type: RoundingType,
    pub computed_priority: String,
    pub increment: u32,
    pub mode: Mode,
    pub mode_name: String,
    pub trailing_zero: String,
}

const INCREMENTS: &[u32] = &[1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 2500, 5000];

/// SetNumberFormatDigitOptions (16.1.3).
pub(crate) fn set_digit_options(
    agent: &mut Agent,
    o: ObjRef,
    mnfd_default: i64,
    mut mxfd_default: i64,
    notation: &str,
) -> JsResult<Digits> {
    let min_int = get_number_option(agent, o, "minimumIntegerDigits", 1.0, 21.0, Some(1.0))?.unwrap_or(1.0) as i64;
    let get = |agent: &mut Agent, n: &str| -> JsResult<Value> {
        let k = agent.heap.key(n);
        agent.get_prop(o, k)
    };
    let mnfd = get(agent, "minimumFractionDigits")?;
    let mxfd = get(agent, "maximumFractionDigits")?;
    let mnsd = get(agent, "minimumSignificantDigits")?;
    let mxsd = get(agent, "maximumSignificantDigits")?;
    let increment = get_number_option(agent, o, "roundingIncrement", 1.0, 5000.0, Some(1.0))?.unwrap_or(1.0) as u32;
    if !INCREMENTS.contains(&increment) {
        return Err(agent.range_error("roundingIncrement value is out of range"));
    }
    let mode_name = get_string_option(
        agent,
        o,
        "roundingMode",
        &["ceil", "floor", "expand", "trunc", "halfCeil", "halfFloor", "halfExpand", "halfTrunc", "halfEven"],
        Some("halfExpand"),
    )?
    .unwrap_or_default();
    let priority = get_string_option(agent, o, "roundingPriority", &["auto", "morePrecision", "lessPrecision"], Some("auto"))?
        .unwrap_or_default();
    let trailing_zero =
        get_string_option(agent, o, "trailingZeroDisplay", &["auto", "stripIfInteger"], Some("auto"))?.unwrap_or_default();
    if increment != 1 {
        mxfd_default = mnfd_default;
    }
    let has_sd = !mnsd.is_undefined() || !mxsd.is_undefined();
    let has_fd = !mnfd.is_undefined() || !mxfd.is_undefined();
    let mut need_sd = true;
    let mut need_fd = true;
    if priority == "auto" {
        need_sd = has_sd;
        if need_sd || (!has_fd && notation == "compact") {
            need_fd = false;
        }
    }
    let mut d = Digits {
        min_int,
        min_frac: None,
        max_frac: None,
        min_sig: None,
        max_sig: None,
        rounding_type: RoundingType::Fraction,
        computed_priority: "auto".to_string(),
        increment,
        mode: Mode::parse(&mode_name).unwrap_or(Mode::HalfExpand),
        mode_name,
        trailing_zero,
    };
    if need_sd {
        if has_sd {
            let a = default_number_option(agent, mnsd, 1.0, 21.0, Some(1.0), "minimumSignificantDigits")?.unwrap_or(1.0);
            let b = default_number_option(agent, mxsd, a, 21.0, Some(21.0), "maximumSignificantDigits")?.unwrap_or(21.0);
            d.min_sig = Some(a as i64);
            d.max_sig = Some(b as i64);
        } else {
            d.min_sig = Some(1);
            d.max_sig = Some(21);
        }
    }
    if need_fd {
        if has_fd {
            let a = default_number_option(agent, mnfd, 0.0, 100.0, None, "minimumFractionDigits")?;
            let b = default_number_option(agent, mxfd, 0.0, 100.0, None, "maximumFractionDigits")?;
            let (a, b) = match (a, b) {
                (None, Some(b)) => ((mnfd_default as f64).min(b), b),
                (Some(a), None) => (a, (mxfd_default as f64).max(a)),
                (Some(a), Some(b)) => {
                    if a > b {
                        return Err(agent.range_error("minimumFractionDigits is greater than maximumFractionDigits"));
                    }
                    (a, b)
                }
                (None, None) => (mnfd_default as f64, mxfd_default as f64),
            };
            d.min_frac = Some(a as i64);
            d.max_frac = Some(b as i64);
        } else {
            d.min_frac = Some(mnfd_default);
            d.max_frac = Some(mxfd_default);
        }
    }
    if !need_sd && !need_fd {
        d.min_frac = Some(0);
        d.max_frac = Some(0);
        d.min_sig = Some(1);
        d.max_sig = Some(2);
        d.rounding_type = RoundingType::More;
        d.computed_priority = "morePrecision".to_string();
    } else if priority == "auto" {
        d.rounding_type = if has_sd { RoundingType::Significant } else { RoundingType::Fraction };
    } else {
        d.rounding_type = if priority == "morePrecision" { RoundingType::More } else { RoundingType::Less };
        d.computed_priority = priority;
    }
    if increment != 1 {
        if d.rounding_type != RoundingType::Fraction {
            return Err(agent.type_error("roundingIncrement needs fraction digits rounding"));
        }
        if d.max_frac != d.min_frac {
            return Err(agent.range_error("roundingIncrement needs maximumFractionDigits equal to minimumFractionDigits"));
        }
    }
    Ok(d)
}

/// Puts the digit options on a resolvedOptions object, in the tables' order (the fraction and
/// significant digits only where set).
pub(crate) fn put_digits_head(agent: &mut Agent, o: ObjRef, d: &Digits) {
    put(agent, o, "minimumIntegerDigits", Value::Number(d.min_int as f64));
    for (k, v) in [
        ("minimumFractionDigits", d.min_frac),
        ("maximumFractionDigits", d.max_frac),
        ("minimumSignificantDigits", d.min_sig),
        ("maximumSignificantDigits", d.max_sig),
    ] {
        if let Some(v) = v {
            put(agent, o, k, Value::Number(v as f64));
        }
    }
}

pub(crate) fn put_digits_tail(agent: &mut Agent, o: ObjRef, d: &Digits) {
    put(agent, o, "roundingIncrement", Value::Number(d.increment as f64));
    put_str(agent, o, "roundingMode", &d.mode_name);
    put_str(agent, o, "roundingPriority", &d.computed_priority);
    put_str(agent, o, "trailingZeroDisplay", &d.trailing_zero);
}

/// FormatNumericToString (16.5.3) of a finite x: the rounded number (its sign kept, -0 for a
/// negative that rounds to zero) and the digits ("1234.50", no sign).
pub(crate) fn format_numeric_to_string(d: &Digits, x: &Dec) -> (Dec, String) {
    let sig = || decimal::to_raw_precision(x, d.min_sig.unwrap_or(1), d.max_sig.unwrap_or(21), d.mode);
    let fix = || decimal::to_raw_fixed(x, d.min_frac.unwrap_or(0), d.max_frac.unwrap_or(3), d.increment, d.mode);
    let r = match d.rounding_type {
        RoundingType::Significant => sig(),
        RoundingType::Fraction => fix(),
        t => {
            let s = sig();
            let f = fix();
            let fixed_more_precise = f.rounding_magnitude <= s.rounding_magnitude;
            match (t, fixed_more_precise) {
                (RoundingType::More, true) | (RoundingType::Less, false) => f,
                _ => s,
            }
        }
    };
    let mut text = r.text;
    let rounded = r.rounded;
    if d.trailing_zero == "stripIfInteger" && rounded.is_integer() {
        if let Some(i) = text.find('.') {
            text.truncate(i);
        }
    }
    if r.int_digits < d.min_int {
        text = format!("{}{}", "0".repeat((d.min_int - r.int_digits) as usize), text);
    }
    (rounded, text)
}

// ---------------------------------------------------------------------------- values

/// An Intl mathematical value (16.5.16): NaN, ±∞ or an exact decimal (with -0).
#[derive(Clone, Debug)]
pub enum Num {
    NaN,
    Inf(bool),
    D(Dec),
}

impl Num {
    pub fn from_f64(n: f64) -> Num {
        if n.is_nan() {
            Num::NaN
        } else if n.is_infinite() {
            Num::Inf(n < 0.0)
        } else {
            Num::D(Dec::from_f64(n))
        }
    }
}

fn is_str_white(c: char) -> bool {
    matches!(c, '\u{9}' | '\u{b}' | '\u{c}' | ' ' | '\u{a0}' | '\u{feff}' | '\n' | '\r' | '\u{2028}' | '\u{2029}')
        || (c as u32 > 127 && c.is_whitespace() && c != '\u{85}')
}

/// ToIntlMathematicalValue (16.5.16).
pub(crate) fn to_intl_mv(agent: &mut Agent, v: Value) -> JsResult<Num> {
    let p = match v {
        Value::Object(_) => agent.to_primitive(v, Hint::Number)?,
        _ => v,
    };
    match p {
        Value::BigInt(b) => {
            let s = agent.heap.bigint(b).to_string_radix(10);
            Ok(Num::D(Dec::from_integer_text(s.starts_with('-'), &s)))
        }
        Value::String(sr) => {
            let s = agent.heap.to_rust_string(sr);
            let t = s.trim_matches(is_str_white);
            if t.is_empty() {
                return Ok(Num::D(Dec::zero(false)));
            }
            match t {
                "Infinity" | "+Infinity" => return Ok(Num::Inf(false)),
                "-Infinity" => return Ok(Num::Inf(true)),
                _ => {}
            }
            let decimal_like = t.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'));
            if decimal_like {
                if let Some(d) = Dec::parse(t) {
                    if d.to_f64().is_infinite() {
                        return Ok(Num::Inf(d.neg));
                    }
                    return Ok(Num::D(d));
                }
                return Ok(Num::NaN);
            }
            let n = agent.string_to_number(sr);
            Ok(Num::from_f64(n))
        }
        _ => {
            let n = agent.to_number(p)?;
            Ok(Num::from_f64(n))
        }
    }
}

// ---------------------------------------------------------------------------- the object

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grouping {
    Off,
    Always,
    Auto,
    Min2,
}

pub struct NumberFormatData {
    pub locale: String,
    pub data_locale: String,
    pub numbering: String,
    pub style: String,
    pub currency: Option<String>,
    pub currency_display: String,
    pub currency_sign: String,
    pub unit: Option<String>,
    pub unit_display: String,
    pub digits: Digits,
    pub grouping: Grouping,
    pub notation: String,
    pub compact_display: String,
    pub sign_display: String,
}

pub(crate) fn nu_values(loc: &str, key: &str) -> Vec<Option<String>> {
    if key != "nu" {
        return vec![None];
    }
    let first = default_numbering(loc);
    let mut v = vec![Some(first.clone())];
    let mut others: Vec<&String> = data::locale().digits.keys().filter(|k| **k != first).collect();
    others.sort();
    v.extend(others.into_iter().map(|s| Some(s.clone())));
    v
}

/// A locale's numbering systems for Intl.Locale's getNumberingSystems: its default first, then
/// its native one (ar: latn, arab; ar-SA: arab), each one this engine has digits for.
pub(crate) fn locale_numberings(loc: &str) -> Vec<String> {
    let mut v = vec![default_numbering(loc)];
    let m = data::numbers();
    let mut tag = loc.split("-u-").next().unwrap_or(loc).to_string();
    loop {
        if let Some(l) = m.get(&tag) {
            let n = &l.native_nu;
            if !n.is_empty() && !v.contains(n) && data::locale().digits.contains_key(n) {
                v.push(n.clone());
            }
            break;
        }
        match tag.rfind('-') {
            Some(i) => tag.truncate(i),
            None => break,
        }
    }
    v
}

/// A locale's default numbering system (CLDR: ar-EG arab, fa arabext, th latn), looked up in
/// the number data by the locale and then its shorter forms; latn when none says. Only a
/// system this engine has digits for.
pub(crate) fn default_numbering(loc: &str) -> String {
    let m = data::numbers();
    let mut tag = loc.split("-u-").next().unwrap_or(loc).to_string();
    loop {
        if let Some(l) = m.get(&tag) {
            if !l.default_nu.is_empty() && (l.default_nu == "latn" || data::locale().digits.contains_key(&l.default_nu)) {
                return l.default_nu.clone();
            }
            return "latn".into();
        }
        match tag.rfind('-') {
            Some(i) => tag.truncate(i),
            None => return "latn".into(),
        }
    }
}

pub(crate) fn is_well_formed_unit(u: &str) -> bool {
    if SANCTIONED_UNITS.contains(&u) {
        return true;
    }
    match u.split_once("-per-") {
        Some((a, b)) => SANCTIONED_UNITS.contains(&a) && SANCTIONED_UNITS.contains(&b),
        None => false,
    }
}

pub(crate) fn currency_digits(code: &str) -> i64 {
    data::locale().currency_digits.get(code).map(|&(d, _)| d as i64).unwrap_or(2)
}

/// InitializeNumberFormat (16.1.2) after OrdinaryCreateFromConstructor.
pub(crate) fn init(agent: &mut Agent, locales: Value, options: Value) -> JsResult<NumberFormatData> {
    let requested = canonicalize_locale_list(agent, locales)?;
    let o = coerce_options_to_object(agent, options)?;
    locale_matcher(agent, o)?;
    let nu = get_string_option(agent, o, "numberingSystem", &[], None)?;
    if let Some(n) = &nu {
        if !is_type_sequence(n) {
            return Err(agent.range_error(&format!("Invalid numberingSystem: {}", short(n))));
        }
    }
    let mut opts: HashMap<&str, Option<String>> = HashMap::new();
    opts.insert("nu", nu);
    let r = resolve_locale(agent, num_available(), &requested, &["nu"], &nu_values, &opts);
    let numbering = r.get("nu").unwrap_or("latn").to_string();
    // SetNumberFormatUnitOptions (16.1.4).
    let style =
        get_string_option(agent, o, "style", &["decimal", "percent", "currency", "unit"], Some("decimal"))?.unwrap_or_default();
    let currency = get_string_option(agent, o, "currency", &[], None)?;
    match &currency {
        None if style == "currency" => return Err(agent.type_error("Currency code is required with currency style")),
        Some(c) if !(c.len() == 3 && c.bytes().all(|b| b.is_ascii_alphabetic())) => {
            return Err(agent.range_error(&format!("Invalid currency code : {}", short(c))));
        }
        _ => {}
    }
    let currency_display =
        get_string_option(agent, o, "currencyDisplay", &["code", "symbol", "narrowSymbol", "name"], Some("symbol"))?
            .unwrap_or_default();
    let currency_sign =
        get_string_option(agent, o, "currencySign", &["standard", "accounting"], Some("standard"))?.unwrap_or_default();
    let unit = get_string_option(agent, o, "unit", &[], None)?;
    match &unit {
        None if style == "unit" => return Err(agent.type_error("Unit is required with unit style")),
        Some(u) if !is_well_formed_unit(u) => return Err(agent.range_error(&format!("Invalid unit argument: {}", short(u)))),
        _ => {}
    }
    let unit_display =
        get_string_option(agent, o, "unitDisplay", &["short", "narrow", "long"], Some("short"))?.unwrap_or_default();
    let notation = get_string_option(agent, o, "notation", &["standard", "scientific", "engineering", "compact"], Some("standard"))?
        .unwrap_or_default();
    let currency = currency.map(|c| c.to_ascii_uppercase());
    let (mnfd, mxfd) = match (&currency, style.as_str(), notation.as_str()) {
        (Some(c), "currency", "standard") => {
            let d = currency_digits(c);
            (d, d)
        }
        (_, "percent", _) => (0, 0),
        _ => (0, 3),
    };
    let digits = set_digit_options(agent, o, mnfd, mxfd, &notation)?;
    let compact_display = get_string_option(agent, o, "compactDisplay", &["short", "long"], Some("short"))?.unwrap_or_default();
    let default_grouping = if notation == "compact" { "min2" } else { "auto" };
    let grouping = {
        let k = agent.heap.key("useGrouping");
        let v = agent.get_prop(o, k)?;
        if v.is_undefined() {
            default_grouping.to_string()
        } else if matches!(v, Value::Bool(true)) {
            "always".to_string()
        } else if !agent.to_boolean(v) {
            "false".to_string()
        } else {
            let s = agent.to_string(v)?;
            let s = agent.heap.to_rust_string(s);
            match s.as_str() {
                "true" | "false" => default_grouping.to_string(),
                "min2" | "auto" | "always" => s,
                _ => return Err(agent.range_error(&format!("Value {} out of range for option useGrouping", short(&s)))),
            }
        }
    };
    let grouping = match grouping.as_str() {
        "false" => Grouping::Off,
        "always" => Grouping::Always,
        "min2" => Grouping::Min2,
        _ => Grouping::Auto,
    };
    let sign_display = get_string_option(
        agent,
        o,
        "signDisplay",
        &["auto", "never", "always", "exceptZero", "negative"],
        Some("auto"),
    )?
    .unwrap_or_default();
    Ok(NumberFormatData {
        locale: r.locale,
        data_locale: r.data_locale,
        numbering,
        style: style.clone(),
        currency: if style == "currency" { currency } else { None },
        currency_display,
        currency_sign,
        unit: if style == "unit" { unit } else { None },
        unit_display,
        digits,
        grouping,
        notation,
        compact_display,
        sign_display,
    })
}

// ---------------------------------------------------------------------------- formatting

/// A part of a formatted number, and the layer it belongs to (0 the number, 1 the pattern's
/// affixes: sign, currency, percent; 2 the unit or currency-name pattern around them).
#[derive(Clone, Debug)]
pub struct Part {
    pub typ: &'static str,
    pub value: String,
    pub layer: u8,
}

fn part(typ: &'static str, value: impl Into<String>, layer: u8) -> Part {
    Part { typ, value: value.into(), layer }
}

fn locale_data(d: &NumberFormatData) -> &'static NumLocale {
    let m = data::numbers();
    m.get(&d.data_locale).or_else(|| m.get("en")).expect("number data has en")
}

/// A symbol of the locale as the numbering system writes it (arab's decimal is U+066B).
fn sym<'a>(l: &'a NumLocale, nu: &str, k: &str, dflt: &'a str) -> &'a str {
    l.symbol(nu, k).unwrap_or(dflt)
}

/// A CLDR number pattern split into its affixes and its number's grouping sizes.
struct Pattern {
    pos_prefix: String,
    pos_suffix: String,
    neg_prefix: String,
    neg_suffix: String,
    primary: usize,
    secondary: usize,
}

fn split_affixes(p: &str) -> (String, String, String) {
    // Returns (prefix, core, suffix), quotes kept in the affixes.
    let mut in_quote = false;
    let mut start = None;
    let mut end = 0;
    for (i, c) in p.char_indices() {
        if c == '\'' {
            in_quote = !in_quote;
            continue;
        }
        if !in_quote && matches!(c, '#' | '0'..='9' | ',' | '.' | '@' | 'E') {
            if start.is_none() {
                start = Some(i);
            }
            end = i + c.len_utf8();
        }
    }
    match start {
        Some(s) => (p[..s].to_string(), p[s..end].to_string(), p[end..].to_string()),
        None => (p.to_string(), String::new(), String::new()),
    }
}

fn parse_pattern(p: &str) -> Pattern {
    let (pos, neg) = match p.split_once(';') {
        Some((a, b)) => (a, Some(b)),
        None => (p, None),
    };
    let (pp, core, ps) = split_affixes(pos);
    let (np, ns) = match neg {
        Some(n) => {
            let (a, _, b) = split_affixes(n);
            (a, b)
        }
        None => (format!("-{pp}"), ps.clone()),
    };
    let int_part = core.split('.').next().unwrap_or("");
    let groups: Vec<&str> = int_part.split(',').collect();
    let (primary, secondary) = if groups.len() >= 2 {
        let p = groups[groups.len() - 1].len();
        let s = if groups.len() >= 3 { groups[groups.len() - 2].len() } else { p };
        (p, s)
    } else {
        (0, 0)
    };
    Pattern { pos_prefix: pp, pos_suffix: ps, neg_prefix: np, neg_suffix: ns, primary, secondary }
}

/// The parts of an affix: % ¤ - + ‰ and quoted or plain literal text.
fn affix_parts(a: &str, l: &NumLocale, nu: &str, currency: &str, out: &mut Vec<Part>) {
    let mut lit = String::new();
    let mut chars = a.chars().peekable();
    let flush = |lit: &mut String, out: &mut Vec<Part>| {
        if !lit.is_empty() {
            out.push(part("literal", std::mem::take(lit), 1));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                    lit.push('\'');
                    continue;
                }
                for q in chars.by_ref() {
                    if q == '\'' {
                        break;
                    }
                    lit.push(q);
                }
            }
            '%' => {
                flush(&mut lit, out);
                out.push(part("percentSign", sym(l, nu, "percentSign", "%"), 1));
            }
            '‰' => {
                flush(&mut lit, out);
                out.push(part("percentSign", sym(l, nu, "perMille", "‰"), 1));
            }
            '-' => {
                flush(&mut lit, out);
                out.push(part("minusSign", sym(l, nu, "minusSign", "-"), 1));
            }
            '+' => {
                flush(&mut lit, out);
                out.push(part("plusSign", sym(l, nu, "plusSign", "+"), 1));
            }
            '¤' => {
                while chars.peek() == Some(&'¤') {
                    chars.next();
                }
                flush(&mut lit, out);
                out.push(part("currency", currency, 1));
            }
            _ => lit.push(c),
        }
    }
    flush(&mut lit, out);
}

/// The plural category of formatted digits (with a compact exponent).
fn plural_of(locale: &str, text: &str, exp: u32) -> String {
    let mut ops = Operands::from_text(text);
    ops.exp = exp;
    plural_rules::select(locale, false, &ops)
}

impl NumberFormatData {
    fn transliterate(&self, s: &str) -> String {
        if self.numbering == "latn" {
            return s.to_string();
        }
        match data::locale().digits.get(&self.numbering) {
            Some(digits) if digits.len() == 10 => {
                s.chars().map(|c| if c.is_ascii_digit() { digits[(c as u8 - b'0') as usize] } else { c }).collect()
            }
            _ => s.to_string(),
        }
    }

    fn compact_pattern(&self, l: &'static NumLocale, pow: u32, count: &str) -> Option<&'static str> {
        let disp = self.compact_display.as_str();
        let get = |disp: &str| {
            l.compact
                .get(&(disp.to_string(), pow, count.to_string()))
                .or_else(|| l.compact.get(&(disp.to_string(), pow, "other".to_string())))
        };
        get(disp).or_else(|| get("short")).map(|s| s.as_str())
    }

    /// The largest compact type at or below 10^magnitude: (its power, the exponent it means).
    fn compact_exponent(&self, l: &'static NumLocale, magnitude: i64) -> u32 {
        if magnitude < 3 {
            return 0;
        }
        let mut pow = magnitude.min(30) as u32;
        loop {
            if let Some(p) = self.compact_pattern(l, pow, "other") {
                let zeros = p.chars().filter(|&c| c == '0').count() as u32;
                if zeros == 0 || p.trim() == "0" {
                    return 0;
                }
                return pow + 1 - zeros;
            }
            if pow <= 3 {
                return 0;
            }
            pow -= 1;
        }
    }

    fn exponent_for(&self, l: &'static NumLocale, magnitude: i64) -> i64 {
        match self.notation.as_str() {
            "scientific" => magnitude,
            "engineering" => magnitude.div_euclid(3) * 3,
            "compact" => self.compact_exponent(l, magnitude) as i64,
            _ => 0,
        }
    }

    /// ComputeExponent (16.5.4).
    fn compute_exponent(&self, l: &'static NumLocale, x: &Dec) -> (i64, i64) {
        if x.is_zero() {
            return (0, 0);
        }
        let magnitude = x.magnitude();
        let e = self.exponent_for(l, magnitude);
        let (r, _) = format_numeric_to_string(&self.digits, &x.scale(-e));
        if r.is_zero() || r.magnitude() == magnitude - e {
            return (e, magnitude);
        }
        (self.exponent_for(l, magnitude + 1), magnitude + 1)
    }

    fn currency_text(&self, l: &NumLocale, plural_text: &str) -> String {
        let code = self.currency.clone().unwrap_or_default();
        let f = l.currencies.get(&code);
        let field = |k: &str| f.and_then(|m| m.get(k)).cloned();
        match self.currency_display.as_str() {
            "code" => code,
            "narrowSymbol" => field("narrow").or_else(|| field("symbol")).unwrap_or(code),
            "name" => {
                let cat = plural_of(&self.data_locale, plural_text, 0);
                field(&format!("name-{cat}")).or_else(|| field("name-other")).or_else(|| field("name")).unwrap_or(code)
            }
            _ => field("symbol").unwrap_or(code),
        }
    }

    /// The pattern of the style (16.5.11 GetNumberFormatPattern's data), with the currency
    /// text when there is one.
    fn style_pattern(&self, l: &NumLocale, plural_text: &str) -> (Pattern, String) {
        let pat = |k: &str| l.patterns.get(k).map(|s| s.as_str());
        match self.style.as_str() {
            "percent" => (parse_pattern(pat("percent").unwrap_or("#,##0%")), String::new()),
            "currency" if self.currency_display != "name" => {
                let cur = self.currency_text(l, plural_text);
                let base = if self.currency_sign == "accounting" { "accounting" } else { "currency" };
                let p = pat(base).or_else(|| pat("currency")).unwrap_or("¤#,##0.00");
                // The alphaNextToNumber form when the currency's letter would touch a digit.
                let (pre, _, _) = split_affixes(p.split(';').next().unwrap_or(p));
                let touching = if pre.contains('¤') { cur.chars().last() } else { cur.chars().next() };
                let alpha = touching.is_some_and(|c| c.is_alphanumeric());
                let p = if alpha { pat(&format!("{base}Alpha")).unwrap_or(p) } else { p };
                (parse_pattern(p), cur)
            }
            _ => (parse_pattern(pat("decimal").unwrap_or("#,##0.###")), String::new()),
        }
    }

    /// The number's own parts: integer groups, decimal, fraction, and the exponent or the
    /// compact affix.
    fn number_parts(&self, l: &'static NumLocale, n: &str, exponent: i64, pat: &Pattern, out: &mut Vec<Part>) {
        let (compact_pre, compact_suf) = if self.notation == "compact" && exponent > 0 {
            let pow_digits = n.split('.').next().unwrap_or("").len() as u32;
            let pow = exponent as u32 + pow_digits - 1;
            let cat = plural_of(&self.data_locale, n, exponent as u32);
            match self.compact_pattern(l, pow, &cat) {
                Some(p) => {
                    let (a, _, b) = split_affixes(p);
                    (a, b)
                }
                None => (String::new(), String::new()),
            }
        } else {
            (String::new(), String::new())
        };
        let compact_affix = |a: &str, prefix: bool, out: &mut Vec<Part>| {
            let a = a.replace('\'', "");
            if a.is_empty() {
                return;
            }
            let t = a.trim_matches(|c: char| c.is_whitespace());
            let lead = &a[..a.len() - a.trim_start_matches(|c: char| c.is_whitespace()).len()];
            let trail = &a[a.trim_end_matches(|c: char| c.is_whitespace()).len()..];
            if prefix {
                if !lead.is_empty() {
                    out.push(part("literal", lead, 0));
                }
                if !t.is_empty() {
                    out.push(part("compact", t, 0));
                }
                if !trail.is_empty() {
                    out.push(part("literal", trail, 0));
                }
            } else {
                if !lead.is_empty() {
                    out.push(part("literal", lead, 0));
                }
                if !t.is_empty() {
                    out.push(part("compact", t, 0));
                }
                if !trail.is_empty() {
                    out.push(part("literal", trail, 0));
                }
            }
        };
        compact_affix(&compact_pre, true, out);
        let (int, frac) = n.split_once('.').map(|(a, b)| (a, Some(b))).unwrap_or((n, None));
        let primary = pat.primary;
        let min_group = match self.grouping {
            Grouping::Off => usize::MAX,
            Grouping::Always => 1,
            Grouping::Auto => l.min_grouping.max(1),
            Grouping::Min2 => l.min_grouping.max(2),
        };
        let group = sym(l, &self.numbering, "group", ",");
        if primary > 0 && min_group != usize::MAX && int.len() >= primary + min_group {
            let mut cuts = Vec::new();
            let mut end = int.len();
            cuts.push(end - primary);
            end -= primary;
            let sec = pat.secondary.max(1);
            while end > sec {
                end -= sec;
                cuts.push(end);
            }
            cuts.reverse();
            let mut from = 0;
            for c in cuts {
                out.push(part("integer", self.transliterate(&int[from..c]), 0));
                out.push(part("group", group, 0));
                from = c;
            }
            out.push(part("integer", self.transliterate(&int[from..]), 0));
        } else {
            out.push(part("integer", self.transliterate(int), 0));
        }
        if let Some(f) = frac {
            out.push(part("decimal", sym(l, &self.numbering, "decimal", "."), 0));
            out.push(part("fraction", self.transliterate(f), 0));
        }
        if self.notation == "scientific" || self.notation == "engineering" {
            out.push(part("exponentSeparator", sym(l, &self.numbering, "exponential", "E"), 0));
            if exponent < 0 {
                out.push(part("exponentMinusSign", sym(l, &self.numbering, "minusSign", "-"), 0));
            }
            out.push(part("exponentInteger", self.transliterate(&exponent.unsigned_abs().to_string()), 0));
        }
        compact_affix(&compact_suf, false, out);
    }

    /// PartitionNumberPattern (16.5.5): the parts, and the digits the plural forms use.
    pub fn partition(&self, x: &Num) -> Vec<Part> {
        let l = locale_data(self);
        let mut x = x.clone();
        let mut exponent = 0i64;
        let mut n = String::new();
        if let Num::D(d) = &x {
            let mut d = d.clone();
            if self.style == "percent" {
                d = d.scale(2);
            }
            let (e, _) = self.compute_exponent(l, &d);
            exponent = e;
            let (r, s) = format_numeric_to_string(&self.digits, &d.scale(-e));
            n = s;
            x = Num::D(r);
        }
        // The sign: which of the zero, positive and negative patterns (16.5.11).
        let (negative, zero) = match &x {
            Num::NaN => (false, true),
            Num::Inf(neg) => (*neg, false),
            Num::D(d) => (d.neg, d.is_zero()),
        };
        let is_nan = matches!(x, Num::NaN);
        // 0 none, 1 plus, 2 minus.
        let sign = match self.sign_display.as_str() {
            "never" => 0,
            "always" => {
                if negative && !is_nan {
                    2
                } else {
                    1
                }
            }
            "exceptZero" => {
                if is_nan || zero {
                    0
                } else if negative {
                    2
                } else {
                    1
                }
            }
            "negative" => {
                if negative && !zero && !is_nan {
                    2
                } else {
                    0
                }
            }
            _ => {
                if negative && !is_nan {
                    2
                } else {
                    0
                }
            }
        };
        let plural_text = if n.is_empty() { "0".to_string() } else { n.clone() };
        let (pat, cur) = self.style_pattern(l, &plural_text);
        let (pre, suf) = match sign {
            0 => (pat.pos_prefix.clone(), pat.pos_suffix.clone()),
            2 => (pat.neg_prefix.clone(), pat.neg_suffix.clone()),
            _ => {
                if pat.neg_prefix.contains('-') || pat.neg_suffix.contains('-') {
                    (pat.neg_prefix.replace('-', "+"), pat.neg_suffix.replace('-', "+"))
                } else {
                    (format!("+{}", pat.pos_prefix), pat.pos_suffix.clone())
                }
            }
        };
        let mut inner = Vec::new();
        affix_parts(&pre, l, &self.numbering, &cur, &mut inner);
        match &x {
            Num::NaN => inner.push(part("nan", sym(l, &self.numbering, "nan", "NaN"), 0)),
            Num::Inf(_) => inner.push(part("infinity", sym(l, &self.numbering, "infinity", "∞"), 0)),
            Num::D(_) => self.number_parts(l, &n, exponent, &pat, &mut inner),
        }
        affix_parts(&suf, l, &self.numbering, &cur, &mut inner);
        // The unit or currency-name pattern around them.
        let outer: Option<(String, &'static str, String)> = match self.style.as_str() {
            "unit" => self.unit_pattern(l, &plural_text, exponent).map(|p| (p, "unit", String::new())),
            "currency" if self.currency_display == "name" => {
                let cat = plural_of(&self.data_locale, &plural_text, exponent.max(0) as u32);
                let p = l
                    .currency_unit
                    .get(&cat)
                    .or_else(|| l.currency_unit.get("other"))
                    .cloned()
                    .unwrap_or_else(|| "{0} {1}".to_string());
                let name = self.currency_text(l, &plural_text);
                Some((p.replace("{1}", "\u{1}"), "currency", name))
            }
            _ => None,
        };
        let Some((p, kind, name)) = outer else { return inner };
        let mut out = Vec::new();
        let (before, after) = p.split_once("{0}").unwrap_or((p.as_str(), ""));
        let text_parts = |t: &str, out: &mut Vec<Part>| {
            // Each run of text: whitespace and punctuation-free text as literal around the name.
            for (i, seg) in t.split('\u{1}').enumerate() {
                if i > 0 {
                    out.push(part(kind, name.clone(), 2));
                }
                if seg.is_empty() {
                    continue;
                }
                if kind == "currency" {
                    out.push(part("literal", seg, 2));
                    continue;
                }
                let core = seg.trim_matches(|c: char| c.is_whitespace());
                let lead = &seg[..seg.len() - seg.trim_start_matches(|c: char| c.is_whitespace()).len()];
                let trail = &seg[seg.trim_end_matches(|c: char| c.is_whitespace()).len()..];
                if !lead.is_empty() {
                    out.push(part("literal", lead, 2));
                }
                if !core.is_empty() {
                    out.push(part("unit", core, 2));
                }
                if !trail.is_empty() {
                    out.push(part("literal", trail, 2));
                }
            }
        };
        text_parts(before, &mut out);
        out.extend(inner);
        text_parts(after, &mut out);
        out
    }

    /// The unit's pattern for the number's plural form: the unit's own, or a -per- compound
    /// made from the per-unit pattern or the locale's "per" pattern.
    fn unit_pattern(&self, l: &NumLocale, text: &str, exp: i64) -> Option<String> {
        let unit = self.unit.as_deref()?;
        let len = self.unit_display.as_str();
        let cat = plural_of(&self.data_locale, text, exp.max(0) as u32);
        let find = |u: &str| -> Option<&HashMap<String, String>> {
            l.units
                .get(&(u.to_string(), len.to_string()))
                .or_else(|| l.units.get(&(u.to_string(), "short".to_string())))
        };
        let count = |m: &HashMap<String, String>| m.get(&format!("count-{cat}")).or_else(|| m.get("count-other")).cloned();
        if let Some(p) = find(unit).and_then(count) {
            return Some(p);
        }
        let (a, b) = unit.split_once("-per-")?;
        let num = find(a).and_then(count)?;
        let den = find(b)?;
        if let Some(per) = den.get("per") {
            return Some(per.replace("{0}", &num));
        }
        let den_one = den.get("count-one").or_else(|| den.get("count-other"))?;
        let den_name = den_one.replace("{0}", "").trim().to_string();
        let per = l.per.get(len).or_else(|| l.per.get("short")).cloned().unwrap_or_else(|| "{0}/{1}".to_string());
        Some(per.replace("{0}", &num).replace("{1}", &den_name))
    }

    fn text(parts: &[Part]) -> String {
        parts.iter().map(|p| p.value.as_str()).collect()
    }

    pub fn format(&self, x: &Num) -> String {
        Self::text(&self.partition(x))
    }

    /// PartitionNumberRangePattern (16.5.21) and its collapsing (ICU's "auto": the unit
    /// pattern when the ends share it, the affixes when they share more than one character).
    pub fn partition_range(&self, x: &Num, y: &Num) -> Vec<(Part, &'static str)> {
        let l = locale_data(self);
        let xp = self.partition(x);
        let yp = self.partition(y);
        if Self::text(&xp) == Self::text(&yp) {
            let mut out: Vec<(Part, &'static str)> = xp.into_iter().map(|p| (p, "shared")).collect();
            let at = out.iter().position(|(p, _)| p.layer < 2).unwrap_or(0);
            let approx = l.misc.get("approximately").cloned().unwrap_or_else(|| "~{0}".to_string());
            let s = approx.split("{0}").next().unwrap_or("~").trim().to_string();
            let s = if s.is_empty() { sym(l, &self.numbering, "approximatelySign", "~").to_string() } else { s };
            out.insert(at, (part("approximatelySign", s, 1), "shared"));
            return out;
        }
        // Split each end into its outer prefix, middle prefix, number, middle suffix, outer suffix.
        fn layers(p: &[Part]) -> [std::ops::Range<usize>; 5] {
            let n = p.len();
            let mut a = 0;
            while a < n && p[a].layer == 2 {
                a += 1;
            }
            let mut b = a;
            while b < n && p[b].layer == 1 {
                b += 1;
            }
            let mut e = n;
            while e > b && p[e - 1].layer == 2 {
                e -= 1;
            }
            let mut d = e;
            while d > b && p[d - 1].layer == 1 {
                d -= 1;
            }
            [0..a, a..b, b..d, d..e, e..n]
        }
        let lx = layers(&xp);
        let ly = layers(&yp);
        let txt = |p: &[Part], r: &std::ops::Range<usize>| Self::text(&p[r.clone()]);
        let outer = txt(&xp, &lx[0]) == txt(&yp, &ly[0]) && txt(&xp, &lx[4]) == txt(&yp, &ly[4]);
        let mid_text = format!("{}{}", txt(&xp, &lx[1]), txt(&xp, &lx[3]));
        let middle = outer
            && txt(&xp, &lx[1]) == txt(&yp, &ly[1])
            && txt(&xp, &lx[3]) == txt(&yp, &ly[3])
            && mid_text.chars().count() > 1;
        let mut out: Vec<(Part, &'static str)> = Vec::new();
        let push = |out: &mut Vec<(Part, &'static str)>, p: &[Part], r: &std::ops::Range<usize>, s: &'static str| {
            out.extend(p[r.clone()].iter().cloned().map(|q| (q, s)));
        };
        if outer {
            push(&mut out, &xp, &lx[0], "shared");
        }
        if middle {
            push(&mut out, &xp, &lx[1], "shared");
        }
        if !outer {
            push(&mut out, &xp, &lx[0], "startRange");
        }
        if !middle {
            push(&mut out, &xp, &lx[1], "startRange");
        }
        push(&mut out, &xp, &lx[2], "startRange");
        if !middle {
            push(&mut out, &xp, &lx[3], "startRange");
        }
        if !outer {
            push(&mut out, &xp, &lx[4], "startRange");
        }
        let range = l.misc.get("range").cloned().unwrap_or_else(|| "{0}–{1}".to_string());
        let mut sep = range.split_once("{0}").map(|(_, b)| b).unwrap_or("–").split("{1}").next().unwrap_or("–").to_string();
        let repeat = (!outer && (!lx[0].is_empty() || !lx[4].is_empty())) || (!middle && !mid_text.is_empty());
        if repeat && !sep.starts_with(char::is_whitespace) {
            sep = format!(" {sep} ");
        }
        out.push((part("literal", sep, 1), "shared"));
        if !outer {
            push(&mut out, &yp, &ly[0], "endRange");
        }
        if !middle {
            push(&mut out, &yp, &ly[1], "endRange");
        }
        push(&mut out, &yp, &ly[2], "endRange");
        if !middle {
            push(&mut out, &yp, &ly[3], "endRange");
        }
        if !outer {
            push(&mut out, &yp, &ly[4], "endRange");
        }
        if middle {
            push(&mut out, &xp, &lx[3], "shared");
        }
        if outer {
            push(&mut out, &xp, &lx[4], "shared");
        }
        out
    }
}

// ---------------------------------------------------------------------------- the built-ins

fn nf_of(agent: &Agent, v: Value) -> Option<&NumberFormatData> {
    intl_of(agent, v, |d| if let IntlData::NumberFormat(n) = d { Some(&**n) } else { None })
}

fn ctor(agent: &mut Agent, this: Value, args: &[Value], nt0: Option<ObjRef>) -> JsResult<Value> {
    let nt = match nt0 {
        Some(n) => n,
        None => agent.intrinsics.intl_ctors[1].unwrap_or(agent.intrinsics.object_constructor),
    };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[1])?;
    let data = init(agent, arg(args, 0), arg(args, 1))?;
    let made = new_intl(agent, proto, IntlData::NumberFormat(Box::new(data)));
    chain_legacy(agent, this, nt0, 1, made)
}

fn unwrap(agent: &mut Agent, this: Value) -> JsResult<Value> {
    unwrap_legacy(agent, this, 1, |d| matches!(d, IntlData::NumberFormat(_)))
}

fn this_nf(agent: &mut Agent, this: Value, method: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if nf_of(agent, this).is_some() => Ok(o),
        _ => Err(agent.type_error(&format!("Intl.NumberFormat.prototype.{method} called on an incompatible receiver"))),
    }
}

fn format_value(agent: &mut Agent, nf: ObjRef, v: Value) -> JsResult<Value> {
    let x = to_intl_mv(agent, v)?;
    let s = nf_of(agent, Value::Object(nf)).map(|d| d.format(&x)).unwrap_or_default();
    Ok(agent.string(&s))
}

fn bound_format(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let nf = match &agent.heap.obj(f).kind {
        ObjectKind::Closure(cl) => cl.slots[0],
        _ => Value::Undefined,
    };
    let Value::Object(nf) = nf else { return Err(agent.type_error("not a NumberFormat")) };
    format_value(agent, nf, arg(args, 0))
}

/// get Intl.NumberFormat.prototype.format (16.3.3).
fn format_getter(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let this = unwrap(agent, this)?;
    let nf = this_nf(agent, this, "format")?;
    if let Some(b) = intl_obj_mut(agent, nf).and_then(|o| o.bound) {
        return Ok(Value::Object(b));
    }
    let f = agent.new_closure(bound_format, vec![Value::Object(nf)], 1);
    if let Some(o) = intl_obj_mut(agent, nf) {
        o.bound = Some(f);
    }
    Ok(Value::Object(f))
}

fn parts_array(agent: &mut Agent, parts: &[(Part, Option<&'static str>)]) -> Value {
    let mut vals = Vec::with_capacity(parts.len());
    for (p, source) in parts {
        let o = agent.new_plain_object();
        put_str(agent, o, "type", p.typ);
        put_str(agent, o, "value", &p.value);
        if let Some(s) = source {
            put_str(agent, o, "source", s);
        }
        vals.push(Value::Object(o));
    }
    Value::Object(agent.create_array_from_list(&vals))
}

fn format_to_parts(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let nf = this_nf(agent, this, "formatToParts")?;
    let x = to_intl_mv(agent, arg(args, 0))?;
    let parts: Vec<(Part, Option<&'static str>)> =
        nf_of(agent, Value::Object(nf)).map(|d| d.partition(&x)).unwrap_or_default().into_iter().map(|p| (p, None)).collect();
    Ok(parts_array(agent, &parts))
}

fn range_args(agent: &mut Agent, nf: ObjRef, args: &[Value]) -> JsResult<Vec<(Part, &'static str)>> {
    let (a, b) = (arg(args, 0), arg(args, 1));
    if a.is_undefined() || b.is_undefined() {
        return Err(agent.type_error("start and end are required"));
    }
    let x = to_intl_mv(agent, a)?;
    let y = to_intl_mv(agent, b)?;
    if matches!(x, Num::NaN) || matches!(y, Num::NaN) {
        return Err(agent.range_error("Invalid number range: NaN"));
    }
    Ok(nf_of(agent, Value::Object(nf)).map(|d| d.partition_range(&x, &y)).unwrap_or_default())
}

fn format_range(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let nf = this_nf(agent, this, "formatRange")?;
    let parts = range_args(agent, nf, args)?;
    let s: String = parts.iter().map(|(p, _)| p.value.as_str()).collect();
    Ok(agent.string(&s))
}

fn format_range_to_parts(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let nf = this_nf(agent, this, "formatRangeToParts")?;
    let parts: Vec<(Part, Option<&'static str>)> =
        range_args(agent, nf, args)?.into_iter().map(|(p, s)| (p, Some(s))).collect();
    Ok(parts_array(agent, &parts))
}

/// Intl.NumberFormat.prototype.resolvedOptions (16.3.5).
fn resolved_options(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let this = unwrap(agent, this)?;
    let nf = this_nf(agent, this, "resolvedOptions")?;
    let Some(d) = nf_of(agent, Value::Object(nf)) else { unreachable!() };
    let (locale, numbering, style) = (d.locale.clone(), d.numbering.clone(), d.style.clone());
    let (currency, cd, cs) = (d.currency.clone(), d.currency_display.clone(), d.currency_sign.clone());
    let (unit, ud) = (d.unit.clone(), d.unit_display.clone());
    let digits = d.digits.clone();
    let grouping = d.grouping;
    let (notation, compact, sign) = (d.notation.clone(), d.compact_display.clone(), d.sign_display.clone());
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &locale);
    put_str(agent, o, "numberingSystem", &numbering);
    put_str(agent, o, "style", &style);
    if let Some(c) = &currency {
        put_str(agent, o, "currency", c);
        put_str(agent, o, "currencyDisplay", &cd);
        put_str(agent, o, "currencySign", &cs);
    }
    if let Some(u) = &unit {
        put_str(agent, o, "unit", u);
        put_str(agent, o, "unitDisplay", &ud);
    }
    put_digits_head(agent, o, &digits);
    match grouping {
        Grouping::Off => put(agent, o, "useGrouping", Value::Bool(false)),
        Grouping::Always => put_str(agent, o, "useGrouping", "always"),
        Grouping::Auto => put_str(agent, o, "useGrouping", "auto"),
        Grouping::Min2 => put_str(agent, o, "useGrouping", "min2"),
    }
    put_str(agent, o, "notation", &notation);
    if notation == "compact" {
        put_str(agent, o, "compactDisplay", &compact);
    }
    put_str(agent, o, "signDisplay", &sign);
    put_digits_tail(agent, o, &digits);
    Ok(Value::Object(o))
}

fn supported_locales_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, num_available(), &req, arg(args, 1))
}

/// Number.prototype.toLocaleString (ECMA-402 20.1.1) and BigInt.prototype.toLocaleString
/// (20.3.1): `x` is this value already checked.
pub(crate) fn to_locale_string(agent: &mut Agent, x: Value, locales: Value, options: Value) -> JsResult<Value> {
    let d = init(agent, locales, options)?;
    let n = to_intl_mv(agent, x)?;
    let s = d.format(&n);
    Ok(agent.string(&s))
}

/// Available PluralRules locales: every language with CLDR plural rules.
pub(crate) fn plural_available() -> &'static [&'static str] {
    static L: OnceLock<Vec<&'static str>> = OnceLock::new();
    L.get_or_init(|| {
        let d = data::plural();
        let mut v: Vec<&'static str> = d
            .cardinal
            .keys()
            .filter(|k| *k != "root")
            .map(|k| &*Box::leak(k.replace('_', "-").into_boxed_str()))
            .collect();
        for &l in num_available() {
            if !v.contains(&l) {
                v.push(l);
            }
        }
        v.sort();
        v
    })
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "NumberFormat",
        ctor,
        0,
        &[("supportedLocalesOf", supported_locales_of, 1)],
        &[
            ("formatToParts", format_to_parts, 1),
            ("formatRange", format_range, 2),
            ("formatRangeToParts", format_range_to_parts, 2),
            ("resolvedOptions", resolved_options, 0),
        ],
        None,
    );
    getter(agent, p, "format", format_getter);
    agent.intrinsics.intl_protos[1] = p;
    agent.intrinsics.intl_ctors[1] = Some(c);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nf(locale: &str, style: &str) -> NumberFormatData {
        NumberFormatData {
            locale: locale.into(),
            data_locale: locale.into(),
            numbering: "latn".into(),
            style: style.into(),
            currency: None,
            currency_display: "symbol".into(),
            currency_sign: "standard".into(),
            unit: None,
            unit_display: "short".into(),
            digits: Digits {
                min_int: 1,
                min_frac: Some(0),
                max_frac: Some(3),
                min_sig: None,
                max_sig: None,
                rounding_type: RoundingType::Fraction,
                computed_priority: "auto".into(),
                increment: 1,
                mode: Mode::HalfExpand,
                mode_name: "halfExpand".into(),
                trailing_zero: "auto".into(),
            },
            grouping: Grouping::Auto,
            notation: "standard".into(),
            compact_display: "short".into(),
            sign_display: "auto".into(),
        }
    }

    #[test]
    fn plain_numbers() {
        let f = |d: &NumberFormatData, x: f64| d.format(&Num::from_f64(x));
        let en = nf("en-US", "decimal");
        assert_eq!(f(&en, 1234567.891), "1,234,567.891");
        assert_eq!(f(&en, -0.0), "-0");
        assert_eq!(f(&en, f64::NEG_INFINITY), "-∞");
        let ind = nf("en-IN", "decimal");
        assert_eq!(f(&ind, 123456789.0), "12,34,56,789");
        let de = nf("de-DE", "decimal");
        assert_eq!(f(&de, 1234.5), "1.234,5");
        let mut th = nf("th-TH", "currency");
        th.currency = Some("THB".into());
        th.digits.min_frac = Some(2);
        th.digits.max_frac = Some(2);
        assert_eq!(f(&th, 1234.5), "฿1,234.50");
        th.currency = Some("USD".into());
        th.currency_display = "code".into();
        assert_eq!(f(&th, -5.0), "-USD\u{a0}5.00");
    }
}
