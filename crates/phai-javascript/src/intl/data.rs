//! CLDR data, kept compressed in the binary (`data/*.z`, written by `tools/gen_intl_data.py`) and
//! read into tables the first time something needs them; agents and threads share them.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::inflate::inflate;

static LOCALE_Z: &[u8] = include_bytes!("data/locale.z");
static PLURAL_Z: &[u8] = include_bytes!("data/plural.z");

fn text(z: &[u8]) -> String {
    let bytes = inflate(z, 16 << 20).expect("built-in Intl data is damaged");
    String::from_utf8(bytes).expect("built-in Intl data is not UTF-8")
}

#[derive(Default)]
pub struct LocaleData {
    /// languageAlias type ("sgn_GR", "art_lojban", "cmn") -> replacement ("gss", "jbo", "zh").
    pub language_alias: HashMap<String, String>,
    pub script_alias: HashMap<String, String>,
    pub region_alias: HashMap<String, Vec<String>>,
    pub variant_alias: HashMap<String, String>,
    pub subdivision_alias: HashMap<String, Vec<String>>,
    /// likelySubtags: "und_Thai" -> "th_Thai_TH".
    pub likely: HashMap<String, String>,
    /// (extension, key) -> its values (empty: open, as "kr", "rg", "sd", "vt").
    pub keys: HashMap<(char, String), HashSet<String>>,
    /// (extension, key, alias) -> the canonical value.
    pub value_alias: HashMap<(char, String, String), String>,
    pub currencies: Vec<String>,
    /// Numbering systems with simple digits: id -> its ten digits.
    pub digits: HashMap<String, Vec<char>>,
    /// Currency -> (digits, rounding).
    pub currency_digits: HashMap<String, (u8, u32)>,
    /// Time zones: (BCP 47 id, IANA name).
    pub time_zones: Vec<(String, String)>,
}

pub fn locale() -> &'static LocaleData {
    static D: OnceLock<LocaleData> = OnceLock::new();
    D.get_or_init(|| {
        let mut d = LocaleData::default();
        for line in text(LOCALE_Z).lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "LA" => {
                    d.language_alias.insert(f[1].to_string(), f[2].to_string());
                }
                "SA" => {
                    d.script_alias.insert(f[1].to_string(), f[2].to_string());
                }
                "RA" => {
                    d.region_alias.insert(f[1].to_string(), f[2].split(' ').map(String::from).collect());
                }
                "VA" => {
                    d.variant_alias.insert(f[1].to_lowercase(), f[2].to_string());
                }
                "DA" => {
                    d.subdivision_alias.insert(f[1].to_string(), f[2].split(' ').map(String::from).collect());
                }
                "LS" => {
                    d.likely.insert(f[1].to_string(), f[2].to_string());
                }
                "Ku" | "Kt" => {
                    let ext = if f[0] == "Ku" { 'u' } else { 't' };
                    d.keys.entry((ext, f[1].to_string())).or_default();
                }
                "Tu" | "Tt" => {
                    let ext = if f[0] == "Tu" { 'u' } else { 't' };
                    d.keys.entry((ext, f[1].to_string())).or_default().insert(f[2].to_string());
                }
                "TAu" | "TAt" => {
                    let ext = if f[0] == "TAu" { 'u' } else { 't' };
                    d.value_alias.insert((ext, f[1].to_string(), f[2].to_string()), f[3].to_string());
                }
                "CUR" => d.currencies.extend(f[1].split(' ').map(String::from)),
                "NS" => {
                    d.digits.insert(f[1].to_string(), f[2].chars().collect());
                }
                "TZ" => d.time_zones.push((f[1].to_string(), f[3].to_string())),
                "CD" => {
                    let digits = f[2].parse().unwrap_or(2);
                    let rounding = f[3].parse().unwrap_or(0);
                    d.currency_digits.insert(f[1].to_string(), (digits, rounding));
                }
                _ => {}
            }
        }
        d
    })
}

/// A plural rule set: (category, condition text) in CLDR's order ("other" last, with no condition).
pub type Rules = Vec<(String, String)>;

#[derive(Default)]
pub struct PluralData {
    pub cardinal: HashMap<String, Rules>,
    pub ordinal: HashMap<String, Rules>,
    /// locale -> (start, end) -> result.
    pub ranges: HashMap<String, HashMap<(String, String), String>>,
}

pub fn plural() -> &'static PluralData {
    static D: OnceLock<PluralData> = OnceLock::new();
    D.get_or_init(|| {
        let mut d = PluralData::default();
        for line in text(PLURAL_Z).lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "Pc" | "Po" => {
                    let rules: Rules = f[2..]
                        .iter()
                        .map(|r| {
                            let (c, t) = r.split_once(':').unwrap_or((r, ""));
                            (c.to_string(), t.to_string())
                        })
                        .collect();
                    let m = if f[0] == "Pc" { &mut d.cardinal } else { &mut d.ordinal };
                    m.insert(f[1].to_string(), rules);
                }
                "PR" => {
                    d.ranges
                        .entry(f[1].to_string())
                        .or_default()
                        .insert((f[2].to_string(), f[3].to_string()), f[4].to_string());
                }
                _ => {}
            }
        }
        d
    })
}

static NUMBERS_Z: &[u8] = include_bytes!("data/numbers.z");

/// What the number formats of one locale need (`tools/gen_numbers.py`).
#[derive(Default)]
pub struct NumLocale {
    /// decimal, group, percentSign, plusSign, minusSign, exponential, infinity, nan,
    /// approximatelySign...
    pub symbols: HashMap<String, String>,
    /// decimal, percent, scientific, currency, currencyAlpha, accounting, accountingAlpha...
    pub patterns: HashMap<String, String>,
    /// (short|long, the power of ten of the type, plural count) -> pattern.
    pub compact: HashMap<(String, u32, String), String>,
    /// (power of ten, count) -> pattern, for currencies (short).
    pub compact_currency: HashMap<(u32, String), String>,
    /// currency code -> field (symbol, narrow, name, name-one...) -> text.
    pub currencies: HashMap<String, HashMap<String, String>>,
    /// count -> "{0} {1}".
    pub currency_unit: HashMap<String, String>,
    /// (unit, long|short|narrow) -> key (count-one, per, name) -> text.
    pub units: HashMap<(String, String), HashMap<String, String>>,
    /// length -> "{0}/{1}".
    pub per: HashMap<String, String>,
    /// range, approximately.
    pub misc: HashMap<String, String>,
    pub min_grouping: usize,
}

pub fn numbers() -> &'static HashMap<String, NumLocale> {
    static D: OnceLock<HashMap<String, NumLocale>> = OnceLock::new();
    D.get_or_init(|| {
        let mut m: HashMap<String, NumLocale> = HashMap::new();
        for line in text(NUMBERS_Z).lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 3 {
                continue;
            }
            let l = m.entry(f[1].to_string()).or_default();
            let s = |i: usize| f.get(i).copied().unwrap_or("").to_string();
            let pow = |t: &str| t.len().saturating_sub(1) as u32;
            match f[0] {
                "S" => {
                    l.symbols.insert(s(2), s(3));
                }
                "P" => {
                    l.patterns.insert(s(2), s(3));
                }
                "CP" => {
                    l.compact.insert((s(2), pow(f[3]), s(4)), s(5));
                }
                "CC" => {
                    l.compact_currency.insert((pow(f[2]), s(3)), s(4));
                }
                "CY" => {
                    l.currencies.entry(s(2)).or_default().insert(s(3), s(4));
                }
                "CU" => {
                    l.currency_unit.insert(s(2), s(3));
                }
                "U" => {
                    l.units.entry((s(2), s(3))).or_default().insert(s(4), s(5));
                }
                "PER" => {
                    l.per.insert(s(2), s(3));
                }
                "M" => {
                    l.misc.insert(s(2), s(3));
                }
                "MG" => l.min_grouping = f[2].parse().unwrap_or(1),
                _ => {}
            }
        }
        m
    })
}
