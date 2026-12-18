//! CLDR data, kept compressed in the binary (`data/*.z`, written by `tools/gen_intl_data.py`) and
//! read into tables the first time something needs them; agents and threads share them.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::inflate::inflate;

static LOCALE_Z: &[u8] = include_bytes!("data/locale.z");
static PLURAL_Z: &[u8] = include_bytes!("data/plural.z");

pub(crate) fn text(z: &[u8]) -> String {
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
    /// Every IANA name CLDR knows (lower case) -> (the name as written, its primary name).
    pub zone_names: HashMap<String, (String, String)>,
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
                "TZ" => {
                    d.time_zones.push((f[1].to_string(), f[3].to_string()));
                    for a in f.get(4).copied().unwrap_or("").split(' ').filter(|a| !a.is_empty()) {
                        d.zone_names.insert(a.to_ascii_lowercase(), (a.to_string(), f[3].to_string()));
                    }
                }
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
    /// The locale's default numbering system (CLDR's defaultNumberingSystem: ar-EG arab).
    pub default_nu: String,
    /// Its native numbering system (CLDR's otherNumberingSystems/native: ar arab, hi deva).
    pub native_nu: String,
    /// (numbering system, key) -> a symbol of that system where it is not latn's.
    pub nu_symbols: HashMap<(String, String), String>,
}

impl NumLocale {
    /// A number symbol as numbering system `nu` writes it in this locale: the locale's own for
    /// that system, else root's (arab's decimal U+066B), else the locale's latn one.
    pub fn symbol(&self, nu: &str, key: &str) -> Option<&str> {
        if nu != "latn" {
            let k = (nu.to_string(), key.to_string());
            if let Some(v) = self.nu_symbols.get(&k).or_else(|| root_nu_symbols().get(&k)) {
                return Some(v);
            }
        }
        self.symbols.get(key).map(|s| s.as_str())
    }
}

static ROOT_NU_SYMBOLS: OnceLock<HashMap<(String, String), String>> = OnceLock::new();

/// Root's symbols of the numbering systems that have their own (arab, arabext).
fn root_nu_symbols() -> &'static HashMap<(String, String), String> {
    numbers();
    ROOT_NU_SYMBOLS.get_or_init(HashMap::new)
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
                "NS" => l.default_nu = s(2),
                "NN" => l.native_nu = s(2),
                "SN" => {
                    l.nu_symbols.insert((s(2), s(3)), s(4));
                }
                _ => {}
            }
        }
        // Root's lines are not a locale's.
        let root = m.remove("root").map(|l| l.nu_symbols).unwrap_or_default();
        let _ = ROOT_NU_SYMBOLS.set(root);
        m
    })
}

static DATES_Z: &[u8] = include_bytes!("data/dates.z");

/// One calendar's names and patterns in one locale (`tools/gen_dates.py`).
#[derive(Default)]
pub struct CalData {
    /// (format|stand-alone, wide|abbreviated|narrow) -> 12 names (13 in coptic and ethiopic;
    /// hebrew's 14th is month 7 in a leap year).
    pub months: HashMap<(String, String), Vec<String>>,
    /// (format|stand-alone|numeric, width) -> a leap month's pattern ("{0}bis", "闰{0}").
    pub leap_patterns: HashMap<(String, String), String>,
    /// The 60 cyclic year names (甲子...), abbreviated.
    pub cyclic_years: Vec<String>,
    /// (context, wide|abbreviated|short|narrow) -> 7 names, Sunday first.
    pub days: HashMap<(String, String), Vec<String>>,
    /// eraAbbr|eraNames|eraNarrow -> names by era number.
    pub eras: HashMap<String, Vec<String>>,
    /// (context, width) -> period (am, pm, noon, morning1...) -> name.
    pub periods: HashMap<(String, String), HashMap<String, String>>,
    /// (date|time|dt|dtAt, full|long|medium|short) -> pattern.
    pub formats: HashMap<(String, String), String>,
    /// availableFormats: skeleton -> pattern, in CLDR's order.
    pub available: Vec<(String, String)>,
    /// (skeleton, greatest difference) -> interval pattern.
    pub intervals: HashMap<(String, String), String>,
    pub interval_fallback: String,
}

#[derive(Default)]
pub struct DateLocale {
    pub cals: HashMap<String, CalData>,
    /// hourFormat, gmtFormat, gmtZeroFormat, utcLong, utcShort, gmtLong.
    pub tz: HashMap<String, String>,
}

#[derive(Default)]
pub struct DateData {
    pub locales: HashMap<String, DateLocale>,
    /// language -> (period, at|from|before, minutes since midnight).
    pub day_rules: HashMap<String, Vec<(String, String, u32)>>,
    /// region -> (preferred hour letter, allowed).
    pub hours: HashMap<String, (String, Vec<String>)>,
    /// region -> calendars in order (CLDR names: gregorian, buddhist...).
    pub calendars: HashMap<String, Vec<String>>,
}

pub fn dates() -> &'static DateData {
    static D: OnceLock<DateData> = OnceLock::new();
    D.get_or_init(|| {
        let mut d = DateData::default();
        let days = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
        let mut same: Vec<(String, String, String, String)> = Vec::new();
        for line in text(DATES_Z).lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let s = |i: usize| f.get(i).copied().unwrap_or("").to_string();
            match f[0] {
                "HC" => {
                    d.hours.insert(s(1), (s(2), f.get(3).unwrap_or(&"").split(' ').map(String::from).collect()));
                    continue;
                }
                "CAL" => {
                    d.calendars.insert(s(1), f.get(2).unwrap_or(&"").split(' ').map(String::from).collect());
                    continue;
                }
                "DPR" => {
                    let (h, m) = f.get(4).and_then(|t| t.split_once(':')).unwrap_or(("0", "0"));
                    let mins = h.parse::<u32>().unwrap_or(0) * 60 + m.parse::<u32>().unwrap_or(0);
                    d.day_rules.entry(s(1)).or_default().push((s(2), s(3), mins));
                    continue;
                }
                "TZ" => {
                    d.locales.entry(s(1)).or_default().tz.insert(s(2), s(3));
                    continue;
                }
                "AS" => {
                    same.push((s(1), s(2), s(3), s(4)));
                    continue;
                }
                _ => {}
            }
            if f.len() < 4 {
                continue;
            }
            let c = d.locales.entry(s(1)).or_default().cals.entry(s(2)).or_default();
            match f[0] {
                "MO" => {
                    let v = c.months.entry((s(3), s(4))).or_default();
                    let n: usize = f[5].parse().unwrap_or(1);
                    if (1..=14).contains(&n) {
                        if v.len() < n {
                            v.resize(n, String::new());
                        }
                        v[n - 1] = s(6);
                    }
                }
                "MP" => {
                    c.leap_patterns.insert((s(3), s(4)), s(5));
                }
                "CY" => {
                    let n: usize = f[3].parse().unwrap_or(0);
                    if (1..=60).contains(&n) {
                        if c.cyclic_years.len() < n {
                            c.cyclic_years.resize(n, String::new());
                        }
                        c.cyclic_years[n - 1] = s(4);
                    }
                }
                "DA" => {
                    let v = c.days.entry((s(3), s(4))).or_insert_with(|| vec![String::new(); 7]);
                    if let Some(i) = days.iter().position(|x| *x == f[5]) {
                        v[i] = s(6);
                    }
                }
                "ER" => {
                    let v = c.eras.entry(s(3)).or_default();
                    let n: usize = f[4].parse().unwrap_or(0);
                    if v.len() <= n {
                        v.resize(n + 1, String::new());
                    }
                    v[n] = s(5);
                }
                "DP" => {
                    c.periods.entry((s(3), s(4))).or_default().insert(s(5), s(6));
                }
                "DF" => {
                    c.formats.insert((s(3), s(4)), s(5));
                }
                "AF" => c.available.push((s(3), s(4))),
                "IF" => {
                    c.intervals.insert((s(3), s(4)), s(5));
                }
                "IFB" => c.interval_fallback = s(3),
                _ => {}
            }
        }
        // A calendar's lines of one kind that are another calendar's (written once): only that
        // field is copied.
        for (loc, cal, kind, other) in same {
            let Some(l) = d.locales.get_mut(&loc) else { continue };
            macro_rules! copy {
                ($f:ident) => {{
                    if let Some(v) = l.cals.get(&other).map(|c| c.$f.clone()) {
                        l.cals.entry(cal).or_default().$f = v;
                    }
                }};
            }
            match kind.as_str() {
                "MO" => copy!(months),
                "DA" => copy!(days),
                "DP" => copy!(periods),
                "ER" => copy!(eras),
                "DF" => copy!(formats),
                "AF" => copy!(available),
                "IF" => copy!(intervals),
                "IFB" => copy!(interval_fallback),
                "MP" => copy!(leap_patterns),
                "CY" => copy!(cyclic_years),
                _ => {}
            }
        }
        d
    })
}
