//! Intl.DateTimeFormat (ECMA-402 11) and Date.prototype.toLocaleString, toLocaleDateString and
//! toLocaleTimeString (ECMA-402 21.4), on CLDR's calendar data (`data::dates()`): the
//! Gregorian and the Buddhist calendar (Thailand's own: th-TH formats พ.ศ. years by default),
//! components matched to CLDR's availableFormats as a pattern generator does (closest skeleton,
//! field widths adjusted, date and time joined by the locale's glue), date and time styles,
//! hour cycles, flexible day periods, fractional seconds, time zone names in the GMT format,
//! formatToParts, formatRange and formatRangeToParts on CLDR's interval formats.

use std::collections::HashMap;

use super::*;
use crate::intl::data::{self, CalData, DateLocale};
use crate::intl::tz;

/// The locales with date data (`tools/gen_dates.py`): the number data's.
/// The locales the date data has (tools/gen_dates.py's LOCALES).
const DTF_LOCALES: &[&str] = &[
    "ar", "de", "de-DE", "en", "en-GB", "en-IN", "en-US", "ja", "ja-JP", "ko", "ko-KR", "pt", "pt-PT", "th", "th-TH", "zh",
    "zh-Hant", "zh-Hant-TW", "zh-TW",
];

/// The locales DateTimeFormat has: those of the date data, and the regions of their languages
/// whose numbers differ (ar-EG and ar-SA write arab digits; they take ar's names).
pub(crate) fn dtf_available() -> &'static [&'static str] {
    static A: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        let mut v: Vec<&'static str> = DTF_LOCALES.to_vec();
        for k in data::numbers().keys() {
            if let Some((lang, _)) = k.split_once('-') {
                if DTF_LOCALES.contains(&lang) && !v.contains(&k.as_str()) {
                    v.push(Box::leak(k.clone().into_boxed_str()));
                }
            }
        }
        v.sort_unstable();
        v
    })
}

/// A number symbol of a locale (or its shorter forms) as numbering system `nu` writes it.
pub(crate) fn number_symbol(locale: &str, nu: &str, key: &str) -> Option<String> {
    let m = data::numbers();
    let mut tag = locale;
    loop {
        if let Some(l) = m.get(tag) {
            return l.symbol(nu, key).map(String::from);
        }
        tag = &tag[..tag.rfind('-')?];
    }
}

/// The date data of a locale, or of its shorter forms (ar-EG takes ar's), or en's.
fn date_locale(data_locale: &str) -> &'static DateLocale {
    let d = data::dates();
    let mut tag = data_locale;
    loop {
        if let Some(l) = d.locales.get(tag) {
            return l;
        }
        match tag.rfind('-') {
            Some(i) => tag = &tag[..i],
            None => return d.locales.get("en").expect("date data has en"),
        }
    }
}

pub(crate) const CALENDAR_KEYS: &[&str] = &[
    "buddhist",
    "chinese",
    "coptic",
    "dangi",
    "ethioaa",
    "ethiopic",
    "gregory",
    "hebrew",
    "indian",
    "islamic-civil",
    "islamic-tbla",
    "islamic-umalqura",
    "iso8601",
    "japanese",
    "persian",
    "roc",
];

// ---------------------------------------------------------------------------- locale data

/// The region a locale's preferences come from (UTS #35: -u-rg- first, then the region
/// subtag, then -u-sd-, then the likely one).
pub(crate) fn region_of(t: &LanguageTag) -> Option<String> {
    let valid = |r: &str| r.len() == 2 && r.bytes().all(|b| b.is_ascii_alphabetic());
    if let Some(rg) = t.keyword("rg") {
        let r = rg.get(..2).unwrap_or("").to_ascii_uppercase();
        if rg.len() == 6 && rg.ends_with("zzzz") && valid(&r) {
            return Some(r);
        }
    }
    if let Some(r) = &t.id.region {
        return Some(r.clone());
    }
    if let Some(sd) = t.keyword("sd") {
        let r = sd.get(..2).unwrap_or("").to_ascii_uppercase();
        if sd.len() >= 3 && valid(&r) {
            return Some(r);
        }
    }
    locale::add_likely(&t.id).and_then(|m| m.region)
}

/// The calendars a region uses, in order, as BCP 47 names.
pub(crate) fn calendars_for(region: Option<&str>) -> Vec<String> {
    let d = data::dates();
    let list = region.and_then(|r| d.calendars.get(r)).or_else(|| d.calendars.get("001"));
    let mut v: Vec<String> = list
        .map(|l| l.iter().map(|c| if c == "gregorian" { "gregory".to_string() } else { c.clone() }).collect())
        .unwrap_or_else(|| vec!["gregory".to_string()]);
    v.dedup();
    v
}

fn hc_of_letter(c: char) -> &'static str {
    match c {
        'K' => "h11",
        'h' => "h12",
        'k' => "h24",
        _ => "h23",
    }
}

/// The region's hour cycles: (preferred, the 12-hour one, the 24-hour one).
/// The hour cycles of a region (preferred, 12-hour, 24-hour); CLDR's time data for the
/// language in that region first (fr_CA prefers 24 hours, en_CA 12).
pub(crate) fn hour_cycles_for(lang: Option<&str>, region: Option<&str>) -> (&'static str, &'static str, &'static str) {
    let d = data::dates();
    let by_lang = lang.zip(region).and_then(|(l, r)| d.hours.get(&format!("{l}_{r}")));
    let Some((pref, allowed)) = by_lang.or_else(|| region.and_then(|r| d.hours.get(r))).or_else(|| d.hours.get("001")) else {
        return ("h23", "h12", "h23");
    };
    let pref = hc_of_letter(pref.chars().next().unwrap_or('H'));
    let mut h12 = "h12";
    let mut h24 = "h23";
    for a in allowed {
        match a.as_str() {
            "K" => {
                h12 = "h11";
                break;
            }
            "h" => break,
            _ => {}
        }
    }
    for a in allowed {
        if a == "k" {
            h24 = "h24";
            break;
        }
        if a == "H" {
            break;
        }
    }
    (pref, h12, h24)
}

/// The locale's default hour cycle (Intl.Locale's getHourCycles).
pub(crate) fn default_hour_cycle(t: &LanguageTag) -> &'static str {
    hour_cycles_for(Some(t.id.language.as_str()), region_of(t).as_deref()).0
}

fn cal_data(data_locale: &str, calendar: &str) -> &'static CalData {
    let l = date_locale(data_locale);
    let key = match calendar {
        "buddhist" | "chinese" | "dangi" | "coptic" | "ethiopic" | "hebrew" | "indian" | "japanese" | "persian" | "roc" => calendar,
        "ethioaa" => "ethiopic",
        c if c.starts_with("islamic") => "islamic",
        _ => "gregory",
    };
    l.cals.get(key).or_else(|| l.cals.get("gregory")).expect("date data has gregory")
}

fn loc_data(data_locale: &str) -> &'static DateLocale {
    date_locale(data_locale)
}

// ---------------------------------------------------------------------------- skeletons

/// The kind of a pattern letter.
fn kind(c: char) -> Option<char> {
    Some(match c {
        'G' => 'G',
        'y' | 'Y' | 'u' | 'r' => 'y',
        'M' | 'L' => 'M',
        'E' | 'c' | 'e' => 'E',
        'd' => 'd',
        'a' | 'b' | 'B' => 'a',
        'h' | 'H' | 'K' | 'k' => 'h',
        'm' => 'm',
        's' => 's',
        'S' => 'S',
        'z' | 'Z' | 'O' | 'v' | 'V' | 'X' | 'x' => 'z',
        _ => return None,
    })
}

/// The fields of a skeleton or pattern (quotes skipped): (letter, count) in order.
fn fields(p: &str) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::new();
    let mut quote = false;
    let mut prev: Option<char> = None;
    for c in p.chars() {
        if c == '\'' {
            quote = !quote;
            prev = None;
            continue;
        }
        if quote || !c.is_ascii_alphabetic() {
            prev = None;
            continue;
        }
        if prev == Some(c) {
            if let Some(l) = out.last_mut() {
                l.1 += 1;
            }
        } else {
            out.push((c, 1));
        }
        prev = Some(c);
    }
    out
}

fn is_text(k: char, n: usize) -> bool {
    match k {
        'M' => n >= 3,
        'E' | 'G' | 'a' | 'z' => true,
        _ => false,
    }
}

/// The distance from a requested skeleton to a candidate (None: the candidate has a field not
/// asked for), and how many asked-for fields it lacks.
fn distance(req: &[(char, usize)], cand: &[(char, usize)]) -> Option<(usize, usize)> {
    let mut d = 0;
    for &(c, n) in cand {
        let k = kind(c)?;
        let Some(&(rc, rn)) = req.iter().find(|(r, _)| kind(*r) == Some(k)) else { return None };
        if is_text(k, n) != is_text(k, rn) {
            d += 0x100;
        } else {
            d += n.abs_diff(rn);
        }
        if k == 'h' && (c == 'H' || c == 'k') != (rc == 'H' || rc == 'k') {
            d += 0x1000;
        }
        if k == 'a' && (c == 'B') != (rc == 'B') {
            d += 0x1000;
        }
    }
    let missing = req.iter().filter(|(r, _)| !cand.iter().any(|(c, _)| kind(*c) == kind(*r))).count();
    Some((missing, d))
}

/// The best availableFormats pattern for a skeleton, with the fields it lacks.
fn best_available(cal: &CalData, req: &[(char, usize)]) -> Option<(String, Vec<(char, usize)>)> {
    let mut best: Option<((usize, usize), &str, Vec<(char, usize)>)> = None;
    for (id, pat) in &cal.available {
        let cand = fields(id);
        if cand.iter().any(|(c, _)| kind(*c).is_none()) {
            continue;
        }
        let Some(score) = distance(req, &cand) else { continue };
        if score.0 == req.len() {
            continue;
        }
        if best.as_ref().is_none_or(|(s, _, _)| score < *s) {
            let missing: Vec<(char, usize)> =
                req.iter().filter(|(r, _)| !cand.iter().any(|(c, _)| kind(*c) == kind(*r))).copied().collect();
            best = Some((score, pat, missing));
        }
    }
    best.map(|(_, p, m)| (p.to_string(), m))
}

/// The pattern of one field on its own.
fn field_text(c: char, n: usize) -> String {
    std::iter::repeat_n(c, n).collect()
}

/// Sets each field of `pat` to the width (and hour or zone letter) asked for.
fn adjust(pat: &str, req: &[(char, usize)], decimal: &str) -> String {
    let mut out = String::new();
    let mut quote = false;
    let chars: Vec<char> = pat.chars().collect();
    let mut i = 0;
    let frac = req.iter().find(|(c, _)| *c == 'S').map(|&(_, n)| n);
    let mut frac_done = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            quote = !quote;
            out.push(c);
            i += 1;
            continue;
        }
        if quote || !c.is_ascii_alphabetic() {
            out.push(c);
            i += 1;
            continue;
        }
        let mut n = 1;
        while i + n < chars.len() && chars[i + n] == c {
            n += 1;
        }
        i += n;
        let k = kind(c);
        let r = k.and_then(|k| req.iter().find(|(rc, _)| kind(*rc) == Some(k)).copied());
        let (letter, count) = match (k, r) {
            (Some('h'), Some((rc, rn))) => (rc, rn.max(n)),
            (Some('z'), Some((rc, rn))) => (rc, rn),
            (Some('a'), Some((rc, rn))) if rc == 'B' => ('B', rn),
            (Some('M'), Some((_, rn))) if is_text('M', rn) == is_text('M', n) => (c, rn),
            (Some('M'), Some((_, rn))) if is_text('M', rn) => (c, rn),
            (Some('E'), Some((_, rn))) => (c, rn.max(if c == 'c' && rn < 3 { 3 } else { rn })),
            // The related Gregorian year (chinese "r") keeps its letter.
            (Some('y'), Some(_)) if c == 'r' => ('r', n),
            (Some('y'), Some((_, rn))) => ('y', rn),
            (Some('d' | 'm' | 's'), Some((_, rn))) => (c, rn.max(n)),
            (Some('G'), Some((_, rn))) => ('G', rn),
            (Some('S'), Some((_, rn))) => {
                frac_done = true;
                ('S', rn)
            }
            _ => (c, n),
        };
        out.push_str(&field_text(letter, count));
        if c == 's' && !frac_done {
            if let Some(f) = frac {
                out.push_str(decimal);
                out.push_str(&field_text('S', f));
                frac_done = true;
            }
        }
    }
    out
}

/// Joins a date pattern and a time pattern with the locale's glue.
fn glue(cal: &CalData, date: &str, time: &str, length: &str, at: bool) -> String {
    let key = if at { "dtAt" } else { "dt" };
    let g = cal
        .formats
        .get(&(key.to_string(), length.to_string()))
        .or_else(|| cal.formats.get(&("dt".to_string(), length.to_string())))
        .cloned()
        .unwrap_or_else(|| "{1}, {0}".to_string());
    g.replace("{1}", "\u{1}").replace("{0}", time).replace('\u{1}', date)
}

/// A pattern for a skeleton (date and time parts matched apart and joined).
fn pattern_for(cal: &CalData, req: &[(char, usize)], decimal: &str) -> String {
    let date: Vec<(char, usize)> = req.iter().filter(|(c, _)| matches!(kind(*c), Some('G' | 'y' | 'M' | 'E' | 'd'))).copied().collect();
    let time: Vec<(char, usize)> = req.iter().filter(|(c, _)| !matches!(kind(*c), Some('G' | 'y' | 'M' | 'E' | 'd'))).copied().collect();
    let part = |req: &[(char, usize)]| -> String {
        if req.is_empty() {
            return String::new();
        }
        let core: Vec<(char, usize)> = req.iter().filter(|(c, _)| *c != 'S').copied().collect();
        if core.is_empty() {
            return req.iter().map(|&(c, n)| field_text(c, n)).collect();
        }
        let mut p = match best_available(cal, &core) {
            Some((p, missing)) => {
                let mut p = p;
                for (c, n) in missing {
                    if kind(c) == Some('a') && c != 'B' {
                        continue;
                    }
                    p = format!("{p} {}", field_text(c, n));
                }
                p
            }
            None => core.iter().map(|&(c, n)| field_text(c, n)).collect::<Vec<_>>().join(" "),
        };
        // An hour without its day period gets one on a 12-hour clock.
        let hc = req.iter().find(|(c, _)| kind(*c) == Some('h')).map(|&(c, _)| c);
        if matches!(hc, Some('h' | 'K')) && !fields(&p).iter().any(|(c, _)| kind(*c) == Some('a')) {
            p = format!("{p} a");
        }
        p = adjust(&p, req, decimal);
        if matches!(hc, Some('H' | 'k')) {
            p = drop_day_period(&p);
        }
        p
    };
    let dp = part(&date);
    let tp = part(&time);
    if dp.is_empty() {
        return tp;
    }
    if tp.is_empty() {
        return dp;
    }
    let month = date.iter().find(|(c, _)| *c == 'M').map(|&(_, n)| n).unwrap_or(0);
    let weekday = date.iter().any(|(c, _)| *c == 'E');
    let length = if month >= 4 && weekday {
        "full"
    } else if month >= 4 {
        "long"
    } else if month == 3 {
        "medium"
    } else {
        "short"
    };
    glue(cal, &dp, &tp, length, false)
}

/// Removes an "a" field and the space next to it.
fn drop_day_period(p: &str) -> String {
    let mut out = String::new();
    let mut quote = false;
    let chars: Vec<char> = p.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            quote = !quote;
        }
        if !quote && c == 'a' {
            while i < chars.len() && chars[i] == 'a' {
                i += 1;
            }
            while out.ends_with(|c: char| c.is_whitespace()) {
                out.pop();
            }
            if out.is_empty() {
                while i < chars.len() && chars[i].is_whitespace() {
                    i += 1;
                }
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out.trim().to_string()
}

/// Sets the hour letter of a style pattern to the hour cycle.
fn set_hour_cycle(p: &str, hc: &str) -> String {
    let letter = match hc {
        "h11" => 'K',
        "h12" => 'h',
        "h24" => 'k',
        _ => 'H',
    };
    let mut out = String::new();
    let mut quote = false;
    let mut has_a = false;
    for c in p.chars() {
        if c == '\'' {
            quote = !quote;
        }
        if !quote && matches!(c, 'h' | 'H' | 'K' | 'k') {
            out.push(letter);
        } else {
            if !quote && c == 'a' {
                has_a = true;
            }
            out.push(c);
        }
    }
    if matches!(letter, 'H' | 'k') {
        drop_day_period(&out)
    } else if !has_a && fields(&out).iter().any(|(c, _)| kind(*c) == Some('h')) {
        format!("{out} a")
    } else {
        out
    }
}

// ---------------------------------------------------------------------------- the object

#[derive(Clone)]
pub struct DateTimeFormatData {
    pub locale: String,
    pub data_locale: String,
    pub calendar: String,
    pub numbering: String,
    pub time_zone: String,
    /// A fixed offset in minutes (an offset time zone), or None for a named one.
    pub offset: Option<i32>,
    /// No timeZone option: the host's (DefaultTimeZone), with Date's local offset.
    pub host_zone: bool,
    pub hour_cycle: Option<String>,
    pub date_style: Option<String>,
    pub time_style: Option<String>,
    pub pattern: String,
    /// The requested fields (for range patterns).
    pub skeleton: Vec<(char, usize)>,
    /// The options the components came from, for resolvedOptions: (name, value).
    pub components: Vec<(&'static str, String)>,
    /// The patterns for Temporal values (ECMA-402 with Temporal): PlainDate, PlainYearMonth,
    /// PlainMonthDay, PlainTime, PlainDateTime, Instant; None where the options leave the
    /// type nothing to show (formatting it is then a TypeError).
    pub temporal: Vec<Option<(String, Vec<(char, usize)>)>>,
}

/// The Temporal formats' places in `temporal`.
pub const T_DATE: usize = 0;
pub const T_YEAR_MONTH: usize = 1;
pub const T_MONTH_DAY: usize = 2;
pub const T_TIME: usize = 3;
pub const T_DATETIME: usize = 4;
pub const T_INSTANT: usize = 5;

const DATE_COMPONENTS: [&str; 4] = ["weekday", "year", "month", "day"];
const TIME_COMPONENTS: [&str; 5] = ["dayPeriod", "hour", "minute", "second", "fractionalSecondDigits"];

/// GetDateTimeFormat's options for one Temporal type: the explicit components it keeps, or
/// the defaults when it keeps none; None when other components were asked for.
fn temporal_components(
    explicit: &[(&'static str, String)],
    required: &[&str],
    include: &[&str],
    defaults: &[&'static str],
) -> Option<Vec<(&'static str, String)>> {
    let mut kept: Vec<(&'static str, String)> = explicit.iter().filter(|(k, _)| include.contains(k)).cloned().collect();
    if !kept.iter().any(|(k, _)| required.contains(k)) {
        let any = explicit.iter().any(|(k, _)| DATE_COMPONENTS.contains(k) || TIME_COMPONENTS.contains(k));
        if any {
            return None;
        }
        for d in defaults {
            kept.push((d, "numeric".to_string()));
        }
    }
    Some(kept)
}

/// The rows of table 16 (11.2.3) and their values.
const COMPONENTS: &[(&str, &[&str])] = &[
    ("weekday", &["narrow", "short", "long"]),
    ("era", &["narrow", "short", "long"]),
    ("year", &["2-digit", "numeric"]),
    ("month", &["2-digit", "numeric", "narrow", "short", "long"]),
    ("day", &["2-digit", "numeric"]),
    ("dayPeriod", &["narrow", "short", "long"]),
    ("hour", &["2-digit", "numeric"]),
    ("minute", &["2-digit", "numeric"]),
    ("second", &["2-digit", "numeric"]),
    ("fractionalSecondDigits", &[]),
    ("timeZoneName", &["short", "long", "shortOffset", "longOffset", "shortGeneric", "longGeneric"]),
];

fn skeleton_field(name: &str, v: &str, hour: char) -> (char, usize) {
    match (name, v) {
        ("weekday", "narrow") => ('E', 5),
        ("weekday", "short") => ('E', 3),
        ("weekday", _) => ('E', 4),
        ("era", "narrow") => ('G', 5),
        ("era", "short") => ('G', 1),
        ("era", _) => ('G', 4),
        ("year", "2-digit") => ('y', 2),
        ("year", _) => ('y', 1),
        ("month", "2-digit") => ('M', 2),
        ("month", "numeric") => ('M', 1),
        ("month", "narrow") => ('M', 5),
        ("month", "short") => ('M', 3),
        ("month", _) => ('M', 4),
        ("day", "2-digit") => ('d', 2),
        ("day", _) => ('d', 1),
        ("dayPeriod", "narrow") => ('B', 5),
        ("dayPeriod", "short") => ('B', 1),
        ("dayPeriod", _) => ('B', 4),
        ("hour", "2-digit") => (hour, 2),
        ("hour", _) => (hour, 1),
        ("minute", "2-digit") => ('m', 2),
        ("minute", _) => ('m', 1),
        ("second", "2-digit") => ('s', 2),
        ("second", _) => ('s', 1),
        ("fractionalSecondDigits", n) => ('S', n.parse().unwrap_or(1)),
        ("timeZoneName", "short") => ('z', 1),
        ("timeZoneName", "long") => ('z', 4),
        ("timeZoneName", "shortOffset") => ('O', 1),
        ("timeZoneName", "longOffset") => ('O', 4),
        ("timeZoneName", "shortGeneric") => ('v', 1),
        _ => ('v', 4),
    }
}

/// The components a pattern shows, as resolvedOptions reports them.
fn components_of(p: &str) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    for (c, n) in fields(p) {
        let e = match (c, n) {
            ('E' | 'c', 5) => ("weekday", "narrow"),
            ('E' | 'c', 4) => ("weekday", "long"),
            ('E' | 'c', _) => ("weekday", "short"),
            ('G', 5) => ("era", "narrow"),
            ('G', 4) => ("era", "long"),
            ('G', _) => ("era", "short"),
            ('y', 2) => ("year", "2-digit"),
            ('y', _) => ("year", "numeric"),
            ('M' | 'L', 1) => ("month", "numeric"),
            ('M' | 'L', 2) => ("month", "2-digit"),
            ('M' | 'L', 3) => ("month", "short"),
            ('M' | 'L', 4) => ("month", "long"),
            ('M' | 'L', _) => ("month", "narrow"),
            ('d', 2) => ("day", "2-digit"),
            ('d', _) => ("day", "numeric"),
            ('B', 5) => ("dayPeriod", "narrow"),
            ('B', 4) => ("dayPeriod", "long"),
            ('B', _) => ("dayPeriod", "short"),
            ('h' | 'H' | 'K' | 'k', 2) => ("hour", "2-digit"),
            ('h' | 'H' | 'K' | 'k', _) => ("hour", "numeric"),
            ('m', 2) => ("minute", "2-digit"),
            ('m', _) => ("minute", "numeric"),
            ('s', 2) => ("second", "2-digit"),
            ('s', _) => ("second", "numeric"),
            ('S', n) => {
                out.push(("fractionalSecondDigits", n.to_string()));
                continue;
            }
            ('z', 4) => ("timeZoneName", "long"),
            ('z', _) => ("timeZoneName", "short"),
            ('O', 4) => ("timeZoneName", "longOffset"),
            ('O', _) => ("timeZoneName", "shortOffset"),
            ('v', 4) => ("timeZoneName", "longGeneric"),
            ('v', _) => ("timeZoneName", "shortGeneric"),
            _ => continue,
        };
        if !out.iter().any(|(k, _)| *k == e.0) {
            out.push((e.0, e.1.to_string()));
        }
    }
    let order = ["weekday", "era", "year", "month", "day", "dayPeriod", "hour", "minute", "second", "fractionalSecondDigits", "timeZoneName"];
    out.sort_by_key(|(k, _)| order.iter().position(|o| o == k));
    out
}

/// Parses a UTC offset time zone (±HH, ±HHMM, ±HH:MM): minutes, or None.
fn parse_offset(s: &str) -> Option<Result<i32, ()>> {
    let b = s.as_bytes();
    if b.is_empty() || !(b[0] == b'+' || b[0] == b'-') {
        return None;
    }
    let sign = if b[0] == b'-' { -1 } else { 1 };
    let rest = &s[1..];
    let digits = |t: &str| t.len() == 2 && t.bytes().all(|c| c.is_ascii_digit());
    let (h, m) = match rest.len() {
        2 if digits(rest) => (rest, "00"),
        4 if rest.bytes().all(|c| c.is_ascii_digit()) => (&rest[..2], &rest[2..]),
        5 if rest.as_bytes()[2] == b':' && digits(&rest[..2]) && digits(&rest[3..]) => (&rest[..2], &rest[3..]),
        _ => return Some(Err(())),
    };
    let (h, m): (i32, i32) = (h.parse().ok()?, m.parse().ok()?);
    if h > 23 || m > 59 {
        return Some(Err(()));
    }
    Some(Ok(sign * (h * 60 + m)))
}

fn offset_id(mins: i32) -> String {
    let sign = if mins < 0 { '-' } else { '+' };
    format!("{sign}{:02}:{:02}", mins.abs() / 60, mins.abs() % 60)
}

/// CreateDateTimeFormat (11.1.2) after OrdinaryCreateFromConstructor. `required` is "date",
/// "time" or "any"; `defaults` "date", "time" or "all".
pub(crate) fn init(agent: &mut Agent, locales: Value, options: Value, required: &str, defaults: &str) -> JsResult<DateTimeFormatData> {
    init_zoned(agent, locales, options, required, defaults, None)
}

/// CreateDateTimeFormat with a ZonedDateTime's time zone (toLocaleString): a timeZone option
/// is then a TypeError.
pub(crate) fn init_zoned(
    agent: &mut Agent,
    locales: Value,
    options: Value,
    required: &str,
    defaults: &str,
    zone: Option<&str>,
) -> JsResult<DateTimeFormatData> {
    let requested = canonicalize_locale_list(agent, locales)?;
    let o = coerce_options_to_object(agent, options)?;
    locale_matcher(agent, o)?;
    let calendar = get_string_option(agent, o, "calendar", &[], None)?;
    if let Some(c) = &calendar {
        if !is_type_sequence(c) {
            return Err(agent.range_error(&format!("Invalid calendar : {}", short(c))));
        }
    }
    let nu = get_string_option(agent, o, "numberingSystem", &[], None)?;
    if let Some(n) = &nu {
        if !is_type_sequence(n) {
            return Err(agent.range_error(&format!("Invalid numberingSystem : {}", short(n))));
        }
    }
    let hour12 = get_bool_option(agent, o, "hour12", None)?;
    let mut hour_cycle = get_string_option(agent, o, "hourCycle", &["h11", "h12", "h23", "h24"], None)?;
    if hour12.is_some() {
        hour_cycle = None;
    }
    let mut opts: HashMap<&str, Option<String>> = HashMap::new();
    opts.insert("ca", calendar);
    opts.insert("nu", nu);
    opts.insert("hc", hour_cycle);
    let key_values = |loc: &str, key: &str| -> Vec<Option<String>> {
        match key {
            "ca" => {
                let t = locale::parse(loc);
                let region = t.as_ref().and_then(region_of);
                let mut v: Vec<Option<String>> =
                    calendars_for(region.as_deref()).into_iter().filter(|c| CALENDAR_KEYS.contains(&c.as_str())).map(Some).collect();
                for c in CALENDAR_KEYS {
                    if !v.iter().any(|x| x.as_deref() == Some(c)) {
                        v.push(Some(c.to_string()));
                    }
                }
                v
            }
            "nu" => super::number::nu_values(loc, "nu"),
            "hc" => vec![None, Some("h11".into()), Some("h12".into()), Some("h23".into()), Some("h24".into())],
            _ => vec![None],
        }
    };
    let mut r = resolve_locale(agent, dtf_available(), &requested, &["ca", "hc", "nu"], &key_values, &opts);
    // hour12 makes the hour cycle option null (step 13): ResolveLocale then drops -u-hc-.
    if hour12.is_some() {
        if let Some(mut t) = locale::parse(&r.locale) {
            if t.keyword("hc").is_some() {
                t.remove_keyword("hc");
                r.locale = t.to_tag();
            }
        }
    }
    let calendar = r.get("ca").unwrap_or("gregory").to_string();
    let numbering = r.get("nu").unwrap_or("latn").to_string();
    // The hour cycles of the locale (its -u-rg- or -u-sd- region first).
    let region = locale::parse(&r.locale).as_ref().and_then(region_of);
    let lang = locale::parse(&r.locale).map(|t| t.id.language.clone());
    let (pref, h12, h24) = hour_cycles_for(lang.as_deref(), region.as_deref());
    let hc = match hour12 {
        Some(true) => h12.to_string(),
        Some(false) => h24.to_string(),
        None => r.get("hc").map(String::from).unwrap_or_else(|| pref.to_string()),
    };
    // The time zone.
    let tzv = {
        let k = agent.heap.key("timeZone");
        agent.get_prop(o, k)?
    };
    if zone.is_some() && !tzv.is_undefined() {
        return Err(agent.type_error("toLocaleString of a ZonedDateTime takes no timeZone option"));
    }
    let (time_zone, offset) = if let Some(z) = zone {
        match parse_offset(z) {
            Some(Ok(m)) => (offset_id(m), Some(m)),
            _ => (z.to_string(), None),
        }
    } else if tzv.is_undefined() {
        ("UTC".to_string(), None)
    } else {
        let s = agent.to_string(tzv)?;
        let s = agent.heap.to_rust_string(s);
        match parse_offset(&s) {
            Some(Ok(m)) => (offset_id(m), Some(m)),
            Some(Err(())) => return Err(agent.range_error(&format!("Invalid time zone specified: {}", short(&s)))),
            None => match tz::identifier(&s) {
                Some(id) => (id, None),
                None => return Err(agent.range_error(&format!("Invalid time zone specified: {}", short(&s)))),
            },
        }
    };
    // The components.
    let mut chosen: Vec<(&'static str, String)> = Vec::new();
    for &(name, values) in COMPONENTS {
        let v = if name == "fractionalSecondDigits" {
            get_number_option(agent, o, name, 1.0, 3.0, None)?.map(|n| (n as i64).to_string())
        } else {
            get_string_option(agent, o, name, values, None)?
        };
        if let Some(v) = v {
            chosen.push((name, v));
        }
    }
    let has_explicit = !chosen.is_empty();
    let explicit = chosen.clone();
    get_string_option(agent, o, "formatMatcher", &["basic", "best fit"], Some("best fit"))?;
    let date_style = get_string_option(agent, o, "dateStyle", &["full", "long", "medium", "short"], None)?;
    let time_style = get_string_option(agent, o, "timeStyle", &["full", "long", "medium", "short"], None)?;
    let cal = cal_data(&r.data_locale, &calendar);
    let decimal = number_symbol(&r.data_locale, &numbering, "decimal").unwrap_or_else(|| ".".into());
    let hour_letter = match hc.as_str() {
        "h11" | "h12" => 'h',
        _ => 'H',
    };
    let (pattern, skeleton) = if date_style.is_some() || time_style.is_some() {
        if has_explicit {
            return Err(agent.type_error("Can't set option with dateStyle or timeStyle"));
        }
        if required == "date" && time_style.is_some() {
            return Err(agent.type_error("Invalid option : timeStyle"));
        }
        if required == "time" && date_style.is_some() {
            return Err(agent.type_error("Invalid option : dateStyle"));
        }
        let dp = date_style.as_ref().and_then(|s| cal.formats.get(&("date".to_string(), s.clone()))).cloned();
        let tp = time_style
            .as_ref()
            .and_then(|s| cal.formats.get(&("time".to_string(), s.clone())))
            .map(|p| set_hour_cycle(p, &hc));
        let p = match (dp, tp) {
            (Some(d), Some(t)) => {
                let ds = date_style.as_deref().unwrap_or("short");
                glue(cal, &d, &t, ds, matches!(ds, "full" | "long"))
            }
            (Some(d), None) => d,
            (None, Some(t)) => t,
            (None, None) => String::new(),
        };
        let sk = fields(&p).into_iter().filter(|(c, _)| kind(*c).is_some()).collect();
        (p, sk)
    } else {
        let mut need_defaults = true;
        if required == "date" || required == "any" {
            if chosen.iter().any(|(k, _)| matches!(*k, "weekday" | "year" | "month" | "day")) {
                need_defaults = false;
            }
        }
        if required == "time" || required == "any" {
            if chosen.iter().any(|(k, _)| matches!(*k, "dayPeriod" | "hour" | "minute" | "second" | "fractionalSecondDigits")) {
                need_defaults = false;
            }
        }
        if need_defaults && (defaults == "date" || defaults == "all") {
            for k in ["year", "month", "day"] {
                chosen.push((k, "numeric".to_string()));
            }
        }
        if need_defaults && (defaults == "time" || defaults == "all") {
            for k in ["hour", "minute", "second"] {
                chosen.push((k, "numeric".to_string()));
            }
        }
        // A ZonedDateTime's toLocaleString with no fields asked for names its zone too.
        if need_defaults && zone.is_some() && !chosen.iter().any(|(k, _)| *k == "timeZoneName") {
            chosen.push(("timeZoneName", "short".to_string()));
        }
        let hour = if hc == "h11" || hc == "h12" { hour_letter } else { 'H' };
        let mut sk: Vec<(char, usize)> = chosen.iter().map(|(k, v)| skeleton_field(k, v, hour)).collect();
        // A day period with an hour shows the hour's own (B) period; on a 24-hour clock a
        // requested day period still names the part of the day.
        let p = pattern_for(cal, &sk, &decimal);
        let p = match hc.as_str() {
            "h11" | "h24" => set_hour_cycle(&p, &hc),
            _ => p,
        };
        sk.sort_by_key(|(c, _)| "GyMEdBahHKkmsSzOv".find(*c));
        (p, sk)
    };
    // The Temporal types' patterns.
    let hour = if hc == "h11" || hc == "h12" { hour_letter } else { 'H' };
    let from_components = |comps: &[(&'static str, String)]| -> (String, Vec<(char, usize)>) {
        let mut sk: Vec<(char, usize)> = comps.iter().map(|(k, v)| skeleton_field(k, v, hour)).collect();
        let p = pattern_for(cal, &sk, &decimal);
        let p = match hc.as_str() {
            "h11" | "h24" => set_hour_cycle(&p, &hc),
            _ => p,
        };
        sk.sort_by_key(|(c, _)| "GyMEdBahHKkmsSzOv".find(*c));
        (p, sk)
    };
    // A style's pattern cut down to some kinds of field (AdjustDateTimeStyleFormat).
    let adjust_style = |p: &str, keep: &str| -> Option<(String, Vec<(char, usize)>)> {
        let all: Vec<(char, usize)> = fields(p).into_iter().filter(|(c, _)| kind(*c).is_some()).collect();
        let sk: Vec<(char, usize)> = all.iter().filter(|(c, _)| kind(*c).is_some_and(|k| keep.contains(k))).copied().collect();
        if sk.is_empty() {
            return None;
        }
        if sk.len() == all.len() {
            return Some((p.to_string(), sk));
        }
        let q = pattern_for(cal, &sk, &decimal);
        let q = match hc.as_str() {
            "h11" | "h24" => set_hour_cycle(&q, &hc),
            _ => q,
        };
        Some((q, sk))
    };
    let temporal: Vec<Option<(String, Vec<(char, usize)>)>> = if date_style.is_some() || time_style.is_some() {
        let dp = date_style.as_ref().and_then(|s| cal.formats.get(&("date".to_string(), s.clone()))).cloned();
        let tp = time_style.as_ref().and_then(|s| cal.formats.get(&("time".to_string(), s.clone()))).map(|p| set_hour_cycle(p, &hc));
        let date = dp.as_deref().and_then(|p| adjust_style(p, "GyMEd"));
        let ym = dp.as_deref().and_then(|p| adjust_style(p, "GyM"));
        let md = dp.as_deref().and_then(|p| adjust_style(p, "Md"));
        let time = tp.as_deref().and_then(|p| adjust_style(p, "ahmsS"));
        let dt = adjust_style(&pattern, "GyMEdahmsS");
        let inst = Some((pattern.clone(), skeleton.clone()));
        vec![date, ym, md, time, dt, inst]
    } else {
        let all_inc: Vec<&str> = COMPONENTS.iter().map(|(n, _)| *n).filter(|n| *n != "timeZoneName").collect();
        let any_req: Vec<&str> = DATE_COMPONENTS.iter().chain(TIME_COMPONENTS.iter()).copied().collect();
        let date = temporal_components(&explicit, &DATE_COMPONENTS, &["weekday", "era", "year", "month", "day"], &["year", "month", "day"]);
        let ym = temporal_components(&explicit, &["year", "month"], &["era", "year", "month"], &["year", "month"]);
        let md = temporal_components(&explicit, &["month", "day"], &["month", "day"], &["month", "day"]);
        let time = temporal_components(&explicit, &TIME_COMPONENTS, &TIME_COMPONENTS, &["hour", "minute", "second"]);
        let dt = temporal_components(&explicit, &any_req, &all_inc, &["year", "month", "day", "hour", "minute", "second"]);
        let inst = {
            let mut v = explicit.clone();
            if !v.iter().any(|(k, _)| any_req.contains(k)) {
                for d in ["year", "month", "day", "hour", "minute", "second"] {
                    v.push((d, "numeric".to_string()));
                }
            }
            Some(v)
        };
        [date, ym, md, time, dt, inst].into_iter().map(|c| c.map(|c| from_components(&c))).collect()
    };
    let has_hour = fields(&pattern).iter().any(|(c, _)| kind(*c) == Some('h'));
    let components = if date_style.is_none() && time_style.is_none() { components_of(&pattern) } else { Vec::new() };
    Ok(DateTimeFormatData {
        locale: r.locale,
        data_locale: r.data_locale,
        calendar,
        numbering,
        host_zone: tzv.is_undefined() && zone.is_none(),
        time_zone,
        offset,
        hour_cycle: if has_hour { Some(hc) } else { None },
        date_style,
        time_style,
        pattern,
        skeleton,
        components,
        temporal,
    })
}

// ---------------------------------------------------------------------------- formatting

/// The fields of a moment in the format's calendar and time zone (ToLocalTime, 11.5.12).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub era: usize,
    pub year: i64,
    pub month: i64,
    /// Which of the calendar's month names (1-based; hebrew's 14 is Adar II).
    pub month_name: usize,
    /// A leap month (chinese, dangi): written with the locale's leap pattern.
    pub leap: bool,
    /// The ISO year the calendar year begins in (chinese, dangi: the "r" field).
    pub related_year: i64,
    /// The year's place in the sixty-year cycle, 0-59 (the "U" field).
    pub cyclic: usize,
    pub day: i64,
    pub weekday: usize,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub ms: i64,
    /// The offset from UTC in seconds.
    pub offset: i32,
    /// The time value it is of (ms), for the zone's name then.
    pub time: f64,
}

impl DateTimeFormatData {
    /// The offset from UTC in seconds at `t` (a zone's local mean time has seconds: -7:52:58).
    fn offset_at(&self, agent: &Agent, t: f64) -> i32 {
        match self.offset {
            Some(m) => m * 60,
            None if self.host_zone => ((agent.local_tz_offset)(t, true) / 1000.0).round() as i32,
            None => tz::offset_seconds(&self.time_zone, t),
        }
    }

    pub fn local(&self, agent: &Agent, t: f64) -> Local {
        let offset = self.offset_at(agent, t);
        let lt = t + offset as f64 * 1000.0;
        let days = (lt / 86_400_000.0).floor() as i64;
        let ms_day = (lt - days as f64 * 86_400_000.0) as i64;
        let (y, m, d) = crate::builtins::date::civil_from_days(days);
        let weekday = (days + 4).rem_euclid(7) as usize;
        let (mut era, mut year, mut month, mut day) = if self.calendar == "buddhist" {
            (0, y + 543, m, d)
        } else if y <= 0 {
            (0, 1 - y, m, d)
        } else {
            (1, y, m, d)
        };
        let (mut month_name, mut leap, mut related_year, mut cyclic) = (m as usize, false, y, 0);
        if !matches!(self.calendar.as_str(), "gregory" | "iso8601" | "buddhist") {
            use crate::builtins::temporal::calendar as tc;
            let iso = crate::builtins::temporal::core::IsoDate::new(y, m, d);
            let cal = self.calendar.as_str();
            let cd = tc::from_iso(cal, &iso);
            month = cd.month;
            day = cd.day;
            year = cd.year;
            related_year = y;
            month_name = cd.month as usize;
            match cal {
                "chinese" | "dangi" => {
                    month = cd.code.n;
                    month_name = cd.code.n as usize;
                    leap = cd.code.leap;
                    related_year = tc::to_iso(cal, cd.year, 1, 1).year;
                    cyclic = (cd.year - 4).rem_euclid(60) as usize;
                }
                // CLDR's hebrew months: 1-5 Tishri to Shevat, 6 Adar I, 7 Adar, 8-13 Nisan to Elul,
                // 14 Adar II (month 7 of a leap year).
                "hebrew" => {
                    month_name = match (cd.code.n, cd.code.leap) {
                        (5, true) => 6,
                        (6, false) if tc::in_leap_year(cal, cd.year) => 14,
                        (n, _) if n <= 5 => n as usize,
                        (n, _) => n as usize + 1,
                    };
                }
                _ => {}
            }
            era = 0;
            if let Some((e, ey)) = tc::era(cal, &cd, &iso) {
                year = ey;
                era = match e {
                    "bce" | "broc" | "aa" | "ah" | "be" | "shaka" | "ap" => 0,
                    "ce" | "roc" | "bh" | "am" => 1,
                    "meiji" => 2,
                    "taisho" => 3,
                    "showa" => 4,
                    "heisei" => 5,
                    "reiwa" => 6,
                    _ => 0,
                };
                // CLDR numbers the hebrew calendar's one era 0 and islamic's AH 0, BH 1.
                if cal == "hebrew" || (cal.starts_with("islamic") && e == "ah") {
                    era = 0;
                } else if cal.starts_with("islamic") && e == "bh" {
                    era = 1;
                }
            }
        }
        Local {
            era,
            year,
            month,
            month_name,
            leap,
            related_year,
            cyclic,
            day,
            weekday,
            hour: ms_day / 3_600_000,
            minute: ms_day / 60_000 % 60,
            second: ms_day / 1000 % 60,
            ms: ms_day % 1000,
            offset,
            time: t,
        }
    }

    fn digits(&self, s: String) -> String {
        if self.numbering == "latn" {
            return s;
        }
        match data::locale().digits.get(&self.numbering) {
            Some(d) if d.len() == 10 => s.chars().map(|c| if c.is_ascii_digit() { d[(c as u8 - b'0') as usize] } else { c }).collect(),
            _ => s,
        }
    }

    fn num(&self, v: i64, n: usize) -> String {
        let s = if n >= 2 { format!("{:02}", v) } else { v.to_string() };
        self.digits(s)
    }

    /// "GMT+7", "GMT-07:52:58": an offset in seconds as the locale writes it, seconds only when
    /// there are some.
    fn gmt(&self, secs: i32, long: bool) -> String {
        let mins = secs / 60;
        let sec = secs.abs() % 60;
        let l = loc_data(&self.data_locale);
        let zero = l.tz.get("gmtZeroFormat").cloned().unwrap_or_else(|| "GMT".into());
        if secs == 0 {
            return zero;
        }
        let gmt = l.tz.get("gmtFormat").cloned().unwrap_or_else(|| "GMT{0}".into());
        let hf = l.tz.get("hourFormat").cloned().unwrap_or_else(|| "+HH:mm;-HH:mm".into());
        let (pos, neg) = hf.split_once(';').unwrap_or((hf.as_str(), "-HH:mm"));
        let f = if secs < 0 { neg } else { pos };
        let (h, m) = (mins.abs() / 60, mins.abs() % 60);
        let text = if sec != 0 {
            // Seconds (a local mean time): the minutes always, the hours padded only when long.
            let hh = if long { format!("{h:02}") } else { h.to_string() };
            let s = f.replace("HH", &hh).replace("mm", &format!("{m:02}"));
            match s.rfind(&format!("{m:02}")) {
                Some(i) => format!("{}:{sec:02}{}", &s[..i + 2], &s[i + 2..]),
                None => s,
            }
        } else if long {
            f.replace("HH", &format!("{h:02}")).replace("mm", &format!("{m:02}"))
        } else {
            // Short: the hours without padding, the minutes only when there are some.
            let mut s = f.replace("HH", &h.to_string()).replace('H', &h.to_string());
            if m == 0 {
                if let Some(i) = s.find(":mm").or_else(|| s.find(".mm")) {
                    s.replace_range(i..i + 3, "");
                }
                s = s.replace("mm", "");
            } else {
                s = s.replace("mm", &format!("{m:02}"));
            }
            s
        };
        gmt.replace("{0}", &self.digits(text))
    }

    fn zone_name(&self, c: char, n: usize, offset: i32, t: f64) -> String {
        let l = loc_data(&self.data_locale);
        let utc = tz::is_utc(&self.time_zone) && self.offset.is_none();
        // A named zone's name in the locale (PDT, Pacific Daylight Time, Pacific Time), when it
        // has one; otherwise its offset (GMT-7).
        if !utc && self.offset.is_none() && !self.host_zone && matches!(c, 'z' | 'v') {
            if let Some(name) = tz::display_name(&self.data_locale, &self.time_zone, t, n >= 4, c == 'v') {
                return name;
            }
        }
        match c {
            'z' if utc => {
                if n >= 4 {
                    l.tz.get("utcLong").cloned().unwrap_or_else(|| "Coordinated Universal Time".into())
                } else {
                    l.tz.get("utcShort").cloned().unwrap_or_else(|| "UTC".into())
                }
            }
            'v' if utc => self.gmt(0, n >= 4),
            'O' => self.gmt(offset, n >= 4),
            _ => self.gmt(offset, n >= 4),
        }
    }

    fn day_period(&self, f: &Local, n: usize, flexible: bool, has_minute: bool, has_second: bool) -> String {
        let cal = cal_data(&self.data_locale, &self.calendar);
        let width = match n {
            4 => "wide",
            5 => "narrow",
            _ => "abbreviated",
        };
        let names = cal
            .periods
            .get(&("format".to_string(), width.to_string()))
            .or_else(|| cal.periods.get(&("format".to_string(), "abbreviated".to_string())));
        let name = |k: &str| names.and_then(|m| m.get(k)).cloned();
        let ampm = if f.hour < 12 { "am" } else { "pm" };
        if !flexible {
            return name(ampm).unwrap_or_else(|| ampm.to_ascii_uppercase());
        }
        let lang = self.data_locale.split('-').next().unwrap_or("en");
        let rules = data::dates().day_rules.get(lang).or_else(|| data::dates().day_rules.get("en"));
        let mins = (f.hour * 60 + f.minute) as u32;
        if let Some(rules) = rules {
            if f.hour == 12 && (!has_minute || f.minute == 0) && (!has_second || f.second == 0) {
                if rules.iter().any(|(t, k, _)| t == "noon" && k == "at") {
                    if let Some(s) = name("noon") {
                        return s;
                    }
                }
            }
            let mut from: HashMap<&str, u32> = HashMap::new();
            let mut before: HashMap<&str, u32> = HashMap::new();
            for (t, k, m) in rules {
                match k.as_str() {
                    "from" => {
                        from.insert(t.as_str(), *m);
                    }
                    "before" => {
                        before.insert(t.as_str(), *m);
                    }
                    _ => {}
                }
            }
            let h = (f.hour * 60) as u32;
            let _ = mins;
            for (t, &a) in &from {
                let b = before.get(t).copied().unwrap_or(1440);
                let inside = if a < b { h >= a && h < b } else { h >= a || h < b };
                if inside {
                    if let Some(s) = name(t) {
                        return s;
                    }
                }
            }
        }
        name(ampm).unwrap_or_else(|| ampm.to_ascii_uppercase())
    }

    /// FormatDateTimePattern (11.5.6): the parts of a pattern at a moment.
    fn parts_of(&self, agent: &Agent, pattern: &str, t: f64) -> Vec<(&'static str, String)> {
        let f = self.local(agent, t);
        let cal = cal_data(&self.data_locale, &self.calendar);
        let fl = fields(pattern);
        let has_minute = fl.iter().any(|(c, _)| *c == 'm');
        let has_second = fl.iter().any(|(c, _)| *c == 's');
        let mut out: Vec<(&'static str, String)> = Vec::new();
        let mut lit = String::new();
        let chars: Vec<char> = pattern.chars().collect();
        let mut i = 0;
        let mut quote = false;
        let flush = |lit: &mut String, out: &mut Vec<(&'static str, String)>| {
            if !lit.is_empty() {
                out.push(("literal", std::mem::take(lit)));
            }
        };
        while i < chars.len() {
            let c = chars[i];
            if c == '\'' {
                if i + 1 < chars.len() && chars[i + 1] == '\'' {
                    lit.push('\'');
                    i += 2;
                    continue;
                }
                quote = !quote;
                i += 1;
                continue;
            }
            if quote || !c.is_ascii_alphabetic() {
                // CLDR 42 and later put U+202F NARROW NO-BREAK SPACE in times ("h:mm\u{202f}a");
                // the web's engines write an ordinary space there, as pages expect.
                lit.push(if c == '\u{202f}' { ' ' } else { c });
                i += 1;
                continue;
            }
            let mut n = 1;
            while i + n < chars.len() && chars[i + n] == c {
                n += 1;
            }
            i += n;
            let width = |n: usize| match n {
                4 => "wide",
                5 => "narrow",
                _ => "abbreviated",
            };
            let (typ, v): (&'static str, String) = match c {
                'G' => {
                    let w = match n {
                        4 => "eraNames",
                        5 => "eraNarrow",
                        _ => "eraAbbr",
                    };
                    let e = cal.eras.get(w).or_else(|| cal.eras.get("eraAbbr")).and_then(|v| v.get(f.era)).cloned();
                    ("era", e.unwrap_or_default())
                }
                // CLDR's chinese interval patterns write the year as "y": its related year.
                'y' | 'Y' | 'u' if matches!(self.calendar.as_str(), "chinese" | "dangi") => {
                    ("relatedYear", self.num(f.related_year, 1))
                }
                'y' | 'Y' | 'u' => {
                    let y = if n == 2 { f.year.rem_euclid(100) } else { f.year };
                    ("year", self.num(y, if n == 2 { 2 } else { 1 }))
                }
                'r' => ("relatedYear", self.num(f.related_year, 1)),
                'U' => {
                    let name = cal.cyclic_years.get(f.cyclic).filter(|s| !s.is_empty()).cloned();
                    ("yearName", name.unwrap_or_else(|| self.num(f.cyclic as i64 + 1, 1)))
                }
                'M' | 'L' => {
                    // Hebrew months are always written as names (CLDR-15510).
                    let n = if self.calendar == "hebrew" { n.max(3) } else { n };
                    let leap_pattern = |ctx: &str, w: &str| -> Option<&String> {
                        cal.leap_patterns
                            .get(&(ctx.to_string(), w.to_string()))
                            .or_else(|| cal.leap_patterns.get(&("format".to_string(), w.to_string())))
                            .or_else(|| cal.leap_patterns.get(&("format".to_string(), "wide".to_string())))
                            .or_else(|| cal.leap_patterns.get(&("numeric".to_string(), "all".to_string())))
                    };
                    if n <= 2 {
                        let v = self.num(f.month, n);
                        let v = match (f.leap, cal.leap_patterns.get(&("numeric".to_string(), "all".to_string()))) {
                            (true, Some(p)) => p.replace("{0}", &v),
                            _ => v,
                        };
                        ("month", v)
                    } else {
                        let ctx = if c == 'L' { "stand-alone" } else { "format" };
                        let m = cal
                            .months
                            .get(&(ctx.to_string(), width(n).to_string()))
                            .or_else(|| cal.months.get(&("format".to_string(), width(n).to_string())))
                            .and_then(|v| v.get(f.month_name.wrapping_sub(1)))
                            .filter(|s| !s.is_empty())
                            .cloned()
                            .unwrap_or_else(|| self.num(f.month, 1));
                        let m = match (f.leap, leap_pattern(ctx, width(n))) {
                            (true, Some(p)) => p.replace("{0}", &m),
                            _ => m,
                        };
                        ("month", m)
                    }
                }
                'E' | 'c' | 'e' => {
                    if (c == 'c' || c == 'e') && n <= 2 {
                        ("weekday", self.num(f.weekday as i64 + 1, n))
                    } else {
                        let ctx = if c == 'c' { "stand-alone" } else { "format" };
                        let w = match n {
                            4 => "wide",
                            5 => "narrow",
                            6 => "short",
                            _ => "abbreviated",
                        };
                        let d = cal
                            .days
                            .get(&(ctx.to_string(), w.to_string()))
                            .or_else(|| cal.days.get(&("format".to_string(), w.to_string())))
                            .and_then(|v| v.get(f.weekday))
                            .cloned();
                        ("weekday", d.unwrap_or_default())
                    }
                }
                'd' => ("day", self.num(f.day, n)),
                'a' | 'b' => ("dayPeriod", self.day_period(&f, n, false, has_minute, has_second)),
                'B' => ("dayPeriod", self.day_period(&f, n, true, has_minute, has_second)),
                'h' => ("hour", self.num(if f.hour % 12 == 0 { 12 } else { f.hour % 12 }, n)),
                'H' => ("hour", self.num(f.hour, n)),
                'K' => ("hour", self.num(f.hour % 12, n)),
                'k' => ("hour", self.num(if f.hour == 0 { 24 } else { f.hour }, n)),
                'm' => ("minute", self.num(f.minute, n)),
                's' => ("second", self.num(f.second, n)),
                'S' => {
                    let s = format!("{:03}", f.ms);
                    ("fractionalSecond", self.digits(s[..n.min(3)].to_string()))
                }
                'z' | 'O' | 'v' | 'V' | 'Z' | 'X' | 'x' => ("timeZoneName", self.zone_name(c, n, f.offset, f.time)),
                _ => {
                    lit.push_str(&field_text(c, n));
                    continue;
                }
            };
            flush(&mut lit, &mut out);
            out.push((typ, v));
        }
        flush(&mut lit, &mut out);
        out
    }

    pub fn partition(&self, agent: &Agent, t: f64) -> Vec<(&'static str, String)> {
        self.parts_of(agent, &self.pattern, t)
    }

    /// PartitionDateTimeRangePattern (11.5.9): CLDR's interval pattern for the greatest
    /// field that differs, or the fallback "{0} – {1}".
    pub fn partition_range(&self, agent: &Agent, x: f64, y: f64) -> Vec<(&'static str, String, &'static str)> {
        let a = self.local(agent, x);
        let b = self.local(agent, y);
        let fl = fields(&self.pattern);
        let has = |k: char| fl.iter().any(|(c, _)| kind(*c) == Some(k));
        let shows_period = fl.iter().any(|(c, _)| matches!(c, 'a' | 'b' | 'B'));
        // The greatest difference among the fields the pattern shows (a date difference counts
        // even if only time is shown).
        let diff = if a.era != b.era || a.year != b.year {
            Some('y')
        } else if a.month != b.month || a.leap != b.leap {
            Some('M')
        } else if a.day != b.day {
            Some('d')
        } else if has('h') && shows_period && (a.hour < 12) != (b.hour < 12) {
            Some('a')
        } else if has('h') && a.hour != b.hour {
            Some('h')
        } else if has('m') && a.minute != b.minute {
            Some('m')
        } else if has('s') && a.second != b.second {
            Some('s')
        } else if fl.iter().any(|(c, _)| *c == 'S') && a.ms != b.ms {
            Some('S')
        } else {
            None
        };
        let Some(diff) = diff else {
            return self.partition(agent, x).into_iter().map(|(t, v)| (t, v, "shared")).collect();
        };
        let date_shown = has('y') || has('M') || has('d') || has('E');
        let cal = cal_data(&self.data_locale, &self.calendar);
        // The interval pattern for a skeleton, if CLDR has one for the difference.
        let hour_letter = fl.iter().find(|(c, _)| kind(*c) == Some('h')).map(|&(c, _)| c);
        let diff_key = match (diff, hour_letter) {
            ('h', Some('H' | 'k')) => "H",
            ('a', _) => "a",
            ('h', _) => "h",
            ('m', _) => "m",
            ('d', _) => "d",
            ('M', _) => "M",
            _ => "y",
        };
        let find_interval = |req: &[(char, usize)]| -> Option<String> {
            let mut best: Option<((usize, usize), String)> = None;
            for ((id, g), p) in &cal.intervals {
                if g != diff_key {
                    continue;
                }
                let mut cand = fields(id);
                // An interval skeleton with a 12-hour field implies its day period ("hm" is
                // h:mm a); "Bhm" names its own (B).
                if cand.iter().any(|(c, _)| matches!(c, 'h' | 'K')) && !cand.iter().any(|(c, _)| matches!(c, 'a' | 'b' | 'B')) {
                    cand.push(('a', 1));
                }
                let Some(score) = distance(req, &cand) else { continue };
                if score.0 > 0 {
                    continue;
                }
                if best.as_ref().is_none_or(|(s, _)| score < *s) {
                    best = Some((score, p.clone()));
                }
            }
            let (_, p) = best?;
            let decimal = number_symbol(&self.data_locale, &self.numbering, "decimal").unwrap_or_else(|| ".".into());
            let mut p = adjust(&p, req, &decimal);
            if let Some(h) = &self.hour_cycle {
                if matches!(h.as_str(), "h11" | "h24") {
                    p = set_hour_cycle(&p, h);
                }
            }
            Some(p)
        };
        let mut interval: Option<String> = None;
        if matches!(diff, 'y' | 'M' | 'd' | 'a' | 'h' | 'm') && (date_shown || !matches!(diff, 'y' | 'M' | 'd')) {
            let req: Vec<(char, usize)> = self.skeleton.iter().filter(|(c, _)| *c != 'S').copied().collect();
            interval = find_interval(&req);
        }
        let mut out: Vec<(&'static str, String, &'static str)> = Vec::new();
        // The same day with only a time field apart and the date shown: the date once, then the
        // time range ("8/4/2021, 12:30:45 AM – 11:30:45 PM"), as CLDR's interval formats do.
        let span = time_span(&self.pattern);
        if interval.is_none() && date_shown && matches!(diff, 'a' | 'h' | 'm' | 's' | 'S') && span.is_some() {
            let (from, to) = span.unwrap();
            let time_pat = &self.pattern[from..to];
            let time_req: Vec<(char, usize)> =
                self.skeleton.iter().filter(|(c, _)| *c != 'S' && matches!(kind(*c), Some('a' | 'h' | 'm' | 's' | 'z'))).copied().collect();
            let found = if matches!(diff, 'a' | 'h' | 'm') { find_interval(&time_req) } else { None };
            let (first, second) = match found {
                Some(p) => split_interval(&p),
                None => {
                    let fb = if cal.interval_fallback.is_empty() { "{0} – {1}".to_string() } else { cal.interval_fallback.clone() };
                    let quote = |t: &str| if t.is_empty() { String::new() } else { format!("'{}'", t.replace('\'', "''")) };
                    let (pre, rest) = fb.split_once("{0}").unwrap_or(("", "{1}"));
                    let (mid, post) = rest.split_once("{1}").unwrap_or((rest, ""));
                    (format!("{}{}{}", quote(pre), time_pat, quote(mid)), format!("{}{}", time_pat, quote(post)))
                }
            };
            for (t, v) in self.parts_of(agent, &self.pattern[..from], x) {
                out.push((t, v, "shared"));
            }
            let start = out.len();
            for (t, v) in self.parts_of(agent, &first, x) {
                out.push((t, v, "startRange"));
            }
            for (t, v) in self.parts_of(agent, &second, y) {
                out.push((t, v, "endRange"));
            }
            mark_shared(&mut out[start..]);
            for (t, v) in self.parts_of(agent, &self.pattern[to..], y) {
                out.push((t, v, "shared"));
            }
            return out;
        }
        match interval {
            Some(p) => {
                // The pattern repeats a field where the second date begins.
                let (first, second) = split_interval(&p);
                for (t, v) in self.parts_of(agent, &first, x) {
                    out.push((t, v, "startRange"));
                }
                for (t, v) in self.parts_of(agent, &second, y) {
                    out.push((t, v, "endRange"));
                }
                // Literal text before the first field and after the last is shared.
                mark_shared(&mut out);
            }
            None => {
                let pattern = if !date_shown && matches!(diff, 'y' | 'M' | 'd') {
                    // The days differ but only time is shown: show the dates too.
                    let d = cal.formats.get(&("date".to_string(), "short".to_string())).cloned().unwrap_or_else(|| "M/d/y".into());
                    glue(cal, &d, &self.pattern, "short", false)
                } else {
                    self.pattern.clone()
                };
                let fb = if cal.interval_fallback.is_empty() { "{0} – {1}".to_string() } else { cal.interval_fallback.clone() };
                let (pre, rest) = fb.split_once("{0}").unwrap_or(("", "{1}"));
                let (mid, post) = rest.split_once("{1}").unwrap_or((rest, ""));
                if !pre.is_empty() {
                    out.push(("literal", pre.to_string(), "shared"));
                }
                for (t, v) in self.parts_of(agent, &pattern, x) {
                    out.push((t, v, "startRange"));
                }
                out.push(("literal", mid.to_string(), "shared"));
                for (t, v) in self.parts_of(agent, &pattern, y) {
                    out.push((t, v, "endRange"));
                }
                if !post.is_empty() {
                    out.push(("literal", post.to_string(), "shared"));
                }
            }
        }
        out
    }
}

/// The byte range of a pattern's time fields (hour to day period or zone, with the literals
/// between them), quoted text skipped; None when it has none.
fn time_span(p: &str) -> Option<(usize, usize)> {
    let mut quote = false;
    let mut span: Option<(usize, usize)> = None;
    let mut it = p.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c == '\'' {
            quote = !quote;
            continue;
        }
        if quote || !c.is_ascii_alphabetic() {
            continue;
        }
        let mut end = i + c.len_utf8();
        while let Some(&(j, d)) = it.peek() {
            if d != c {
                break;
            }
            end = j + d.len_utf8();
            it.next();
        }
        if matches!(kind(c), Some('a' | 'h' | 'm' | 's' | 'S' | 'z')) {
            span = Some((span.map_or(i, |s| s.0), end));
        }
    }
    span
}

/// Splits an interval pattern where a field first repeats.
fn split_interval(p: &str) -> (String, String) {
    let chars: Vec<char> = p.chars().collect();
    let mut seen: Vec<char> = Vec::new();
    let mut quote = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            quote = !quote;
            i += 1;
            continue;
        }
        if !quote && c.is_ascii_alphabetic() {
            let k = kind(c).unwrap_or(c);
            if seen.contains(&k) {
                // The second part starts at this field; the literal before it belongs to the
                // first part's tail (shared separator).
                let first: String = chars[..i].iter().collect();
                let second: String = chars[i..].iter().collect();
                return (first, second);
            }
            seen.push(k);
            while i < chars.len() && chars[i] == c {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    (p.to_string(), String::new())
}

/// In an interval's parts: the literal between the two ranges, and the literals at the very
/// start and end, are shared; fields the second range does not repeat (the year of "Jan 3 – 5,
/// 2019") are shared too.
fn mark_shared(out: &mut [(&'static str, String, &'static str)]) {
    let n = out.len();
    let first_end = out.iter().position(|p| p.2 == "endRange").unwrap_or(n);
    // The last literal of the start range is the separator.
    if first_end > 0 && out[first_end - 1].0 == "literal" {
        out[first_end - 1].2 = "shared";
    }
    let start_types: Vec<&'static str> = out[..first_end].iter().filter(|p| p.0 != "literal").map(|p| p.0).collect();
    let end_types: Vec<&'static str> = out[first_end..].iter().filter(|p| p.0 != "literal").map(|p| p.0).collect();
    // Fields shown once (only in the end range) belong to both dates.
    let mut last_end_field = None;
    for (i, p) in out.iter().enumerate().skip(first_end) {
        if p.0 != "literal" {
            if start_types.contains(&p.0) {
                last_end_field = Some(i);
            }
        }
    }
    if let Some(l) = last_end_field {
        for p in out.iter_mut().skip(l + 1) {
            p.2 = "shared";
        }
    }
    let first_shared_start = out[..first_end].iter().position(|p| p.0 != "literal" && end_types.contains(&p.0));
    if let Some(f) = first_shared_start {
        for p in out.iter_mut().take(f) {
            p.2 = "shared";
        }
    }
}

// ---------------------------------------------------------------------------- the built-ins

fn dtf_of(agent: &Agent, v: Value) -> Option<&DateTimeFormatData> {
    intl_of(agent, v, |d| if let IntlData::DateTimeFormat(n) = d { Some(&**n) } else { None })
}

fn ctor(agent: &mut Agent, this: Value, args: &[Value], nt0: Option<ObjRef>) -> JsResult<Value> {
    let nt = match nt0 {
        Some(n) => n,
        None => agent.intrinsics.intl_ctors[2].unwrap_or(agent.intrinsics.object_constructor),
    };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[2])?;
    let data = init(agent, arg(args, 0), arg(args, 1), "any", "date")?;
    let made = new_intl(agent, proto, IntlData::DateTimeFormat(Box::new(data)));
    chain_legacy(agent, this, nt0, 2, made)
}

fn unwrap(agent: &mut Agent, this: Value) -> JsResult<Value> {
    unwrap_legacy(agent, this, 2, |d| matches!(d, IntlData::DateTimeFormat(_)))
}

fn this_dtf(agent: &mut Agent, this: Value, method: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if dtf_of(agent, this).is_some() => Ok(o),
        _ => Err(agent.type_error(&format!("Intl.DateTimeFormat.prototype.{method} called on an incompatible receiver"))),
    }
}

/// The time value of a date argument (undefined: now), checked (11.5.5 step 1).
fn time_arg(agent: &mut Agent, v: Value) -> JsResult<f64> {
    let x = if v.is_undefined() { crate::builtins::date::now_ms() } else { agent.to_number(v)? };
    let t = crate::builtins::date::time_clip(x);
    if t.is_nan() {
        return Err(agent.range_error("Invalid time value"));
    }
    Ok(t)
}

/// What a format call formats: a time value with the format itself, or a Temporal value with
/// the format of its type (HandleDateTimeValue).
pub(crate) enum Formattable {
    Time(f64),
    Temporal(f64, DateTimeFormatData),
}

/// ToDateTimeFormattable and HandleDateTimeValue: undefined is now; a Temporal object brings
/// its own pattern (a plain one read in UTC); anything else is a Number.
pub(crate) fn formattable(agent: &mut Agent, dtf: &DateTimeFormatData, v: Value) -> JsResult<Formattable> {
    use crate::builtins::temporal::{self as tp, TemporalData};
    let Some(d) = tp::data_of(agent, v) else {
        return Ok(Formattable::Time(time_arg(agent, v)?));
    };
    let noon = tp::core::Time { hour: 12, ..Default::default() };
    let (slot, cal, plain, ns): (usize, Option<&str>, bool, i128) = match &d {
        TemporalData::PlainDate(date, c) => (T_DATE, Some(c), true, tp::core::utc_ns(&tp::core::DateTime { date: *date, time: noon })),
        TemporalData::PlainYearMonth(date, c) => (T_YEAR_MONTH, Some(c), true, tp::core::utc_ns(&tp::core::DateTime { date: *date, time: noon })),
        TemporalData::PlainMonthDay(date, c) => (T_MONTH_DAY, Some(c), true, tp::core::utc_ns(&tp::core::DateTime { date: *date, time: noon })),
        TemporalData::PlainTime(t) => (
            T_TIME,
            None,
            true,
            tp::core::utc_ns(&tp::core::DateTime { date: tp::core::IsoDate::new(1970, 1, 1), time: *t }),
        ),
        TemporalData::PlainDateTime(dt, c) => (T_DATETIME, Some(c), true, tp::core::utc_ns(dt)),
        TemporalData::Instant(ns) => (T_INSTANT, None, false, *ns),
        TemporalData::Zoned(..) => return Err(agent.type_error("DateTimeFormat cannot format a ZonedDateTime; use its toLocaleString")),
        TemporalData::Duration(_) => return Err(agent.type_error("DateTimeFormat cannot format a Duration")),
    };
    if let Some(c) = cal {
        let strict = matches!(slot, T_YEAR_MONTH | T_MONTH_DAY);
        let fits = c == dtf.calendar || (!strict && c == "iso8601") || (c == "iso8601" && dtf.calendar == "gregory" && !strict);
        if !fits {
            return Err(agent.range_error(&format!("The calendar {c} is not the format's calendar {}", dtf.calendar)));
        }
    }
    let Some((pattern, skeleton)) = dtf.temporal.get(slot).cloned().flatten() else {
        return Err(agent.type_error("The format's options show nothing of this Temporal type"));
    };
    let mut f = dtf.clone();
    f.pattern = pattern;
    f.skeleton = skeleton;
    if plain {
        f.offset = Some(0);
        f.host_zone = false;
        f.time_zone = "UTC".into();
    }
    Ok(Formattable::Temporal(ns.div_euclid(1_000_000) as f64, f))
}

fn format_value(agent: &mut Agent, dtf: ObjRef, v: Value) -> JsResult<Vec<(&'static str, String)>> {
    let Some(d) = dtf_of(agent, Value::Object(dtf)).cloned() else { return Ok(Vec::new()) };
    Ok(match formattable(agent, &d, v)? {
        Formattable::Time(t) => d.partition(agent, t),
        Formattable::Temporal(t, f) => f.partition(agent, t),
    })
}

fn bound_format(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let d = match &agent.heap.obj(f).kind {
        ObjectKind::Closure(cl) => cl.slots[0],
        _ => Value::Undefined,
    };
    let Value::Object(d) = d else { return Err(agent.type_error("not a DateTimeFormat")) };
    let s: String = format_value(agent, d, arg(args, 0))?.into_iter().map(|(_, v)| v).collect();
    Ok(agent.string(&s))
}

fn format_getter(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let this = unwrap(agent, this)?;
    let d = this_dtf(agent, this, "format")?;
    if let Some(b) = intl_obj_mut(agent, d).and_then(|o| o.bound) {
        return Ok(Value::Object(b));
    }
    let f = agent.new_closure(bound_format, vec![Value::Object(d)], 1);
    if let Some(o) = intl_obj_mut(agent, d) {
        o.bound = Some(f);
    }
    Ok(Value::Object(f))
}

fn parts_array(agent: &mut Agent, parts: &[(&'static str, String, Option<&'static str>)]) -> Value {
    let mut vals = Vec::with_capacity(parts.len());
    for (t, v, s) in parts {
        let o = agent.new_plain_object();
        put_str(agent, o, "type", t);
        put_str(agent, o, "value", v);
        if let Some(s) = s {
            put_str(agent, o, "source", s);
        }
        vals.push(Value::Object(o));
    }
    Value::Object(agent.create_array_from_list(&vals))
}

fn format_to_parts(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_dtf(agent, this, "formatToParts")?;
    let parts: Vec<(&'static str, String, Option<&'static str>)> =
        format_value(agent, d, arg(args, 0))?.into_iter().map(|(a, b)| (a, b, None)).collect();
    Ok(parts_array(agent, &parts))
}

fn range_parts(agent: &mut Agent, this: Value, args: &[Value], name: &str) -> JsResult<Vec<(&'static str, String, &'static str)>> {
    let d = this_dtf(agent, this, name)?;
    let (a, b) = (arg(args, 0), arg(args, 1));
    if a.is_undefined() || b.is_undefined() {
        return Err(agent.type_error("startDate and endDate are required"));
    }
    let Some(f) = dtf_of(agent, Value::Object(d)).cloned() else { return Ok(Vec::new()) };
    use crate::builtins::temporal as tp;
    let (ta, tb) = (tp::data_of(agent, a), tp::data_of(agent, b));
    // ToDateTimeFormattable: a value that is not a Temporal object becomes a Number first, both
    // before the kinds are compared (a valueOf runs once even when the kinds then differ).
    if ta.is_none() && tb.is_some() {
        agent.to_number(a)?;
    } else if ta.is_some() && tb.is_none() {
        agent.to_number(b)?;
    }
    if ta.is_some() || tb.is_some() {
        let same = match (&ta, &tb) {
            (Some(x), Some(y)) => std::mem::discriminant(x) == std::mem::discriminant(y),
            _ => false,
        };
        if !same {
            return Err(agent.type_error("formatRange needs two values of the same kind"));
        }
        let x = formattable(agent, &f, a)?;
        let y = formattable(agent, &f, b)?;
        let (Formattable::Temporal(x, g), Formattable::Temporal(y, _)) = (x, y) else { unreachable!() };
        return Ok(g.partition_range(agent, x, y));
    }
    let x = agent.to_number(a)?;
    let y = agent.to_number(b)?;
    let x = crate::builtins::date::time_clip(x);
    let y = crate::builtins::date::time_clip(y);
    if x.is_nan() || y.is_nan() {
        return Err(agent.range_error("Invalid time value"));
    }
    Ok(f.partition_range(agent, x, y))
}

fn format_range(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let p = range_parts(agent, this, args, "formatRange")?;
    let s: String = p.into_iter().map(|(_, v, _)| v).collect();
    Ok(agent.string(&s))
}

fn format_range_to_parts(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let p = range_parts(agent, this, args, "formatRangeToParts")?;
    let parts: Vec<(&'static str, String, Option<&'static str>)> = p.into_iter().map(|(a, b, c)| (a, b, Some(c))).collect();
    Ok(parts_array(agent, &parts))
}

/// Intl.DateTimeFormat.prototype.resolvedOptions (11.3.7).
fn resolved_options(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let this = unwrap(agent, this)?;
    let d = this_dtf(agent, this, "resolvedOptions")?;
    let Some(f) = dtf_of(agent, Value::Object(d)) else { unreachable!() };
    let f = f.clone();
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &f.locale);
    put_str(agent, o, "calendar", &f.calendar);
    put_str(agent, o, "numberingSystem", &f.numbering);
    put_str(agent, o, "timeZone", &f.time_zone);
    if let Some(hc) = &f.hour_cycle {
        put_str(agent, o, "hourCycle", hc);
        put(agent, o, "hour12", Value::Bool(hc == "h11" || hc == "h12"));
    }
    for (k, v) in &f.components {
        if *k == "fractionalSecondDigits" {
            put(agent, o, k, Value::Number(v.parse().unwrap_or(1.0)));
        } else {
            put_str(agent, o, k, v);
        }
    }
    if let Some(s) = &f.date_style {
        put_str(agent, o, "dateStyle", s);
    }
    if let Some(s) = &f.time_style {
        put_str(agent, o, "timeStyle", s);
    }
    Ok(Value::Object(o))
}

fn supported_locales_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, dtf_available(), &req, arg(args, 1))
}

/// Date.prototype.toLocaleString / toLocaleDateString / toLocaleTimeString (ECMA-402
/// 21.4.1-3): `t` is the date's time value.
pub(crate) fn to_locale(agent: &mut Agent, t: f64, locales: Value, options: Value, required: &str, defaults: &str) -> JsResult<Value> {
    if t.is_nan() {
        return Ok(agent.string("Invalid Date"));
    }
    let d = init(agent, locales, options, required, defaults)?;
    let s: String = d.partition(agent, t).into_iter().map(|(_, v)| v).collect();
    Ok(agent.string(&s))
}

/// toLocaleString of a Temporal value: CreateDateTimeFormat of `required` and `defaults`
/// (a ZonedDateTime's own zone and calendar), then FormatDateTime.
pub(crate) fn temporal_to_locale(
    agent: &mut Agent,
    v: Value,
    locales: Value,
    options: Value,
    required: &str,
    defaults: &str,
) -> JsResult<Value> {
    use crate::builtins::temporal::{self as tp, TemporalData};
    let parts = if let Some(TemporalData::Zoned(ns, z, c)) = tp::data_of(agent, v) {
        let id = z.id();
        let d = init_zoned(agent, locales, options, required, defaults, Some(&id))?;
        if c != "iso8601" && c != d.calendar {
            return Err(agent.range_error(&format!("The calendar {c} is not the format's calendar {}", d.calendar)));
        }
        d.partition(agent, ns.div_euclid(1_000_000) as f64)
    } else {
        let d = init(agent, locales, options, required, defaults)?;
        match formattable(agent, &d, v)? {
            Formattable::Time(t) => d.partition(agent, t),
            Formattable::Temporal(t, f) => f.partition(agent, t),
        }
    };
    let s: String = parts.into_iter().map(|(_, v)| v).collect();
    Ok(agent.string(&s))
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "DateTimeFormat",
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
    agent.intrinsics.intl_protos[2] = p;
    agent.intrinsics.intl_ctors[2] = Some(c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        let en = cal_data("en-US", "gregory");
        assert_eq!(pattern_for(en, &[('y', 1), ('M', 1), ('d', 1)], "."), "M/d/y");
        assert_eq!(pattern_for(en, &[('y', 1), ('M', 3), ('d', 1)], "."), "MMM d, y");
        assert_eq!(pattern_for(en, &[('m', 1), ('s', 1), ('S', 2)], "."), "mm:ss.SS");
        assert_eq!(pattern_for(en, &[('h', 1), ('m', 1)], "."), "h:mm\u{202f}a");
        assert_eq!(pattern_for(en, &[('H', 1), ('m', 1)], "."), "HH:mm");
        let th = cal_data("th-TH", "buddhist");
        assert_eq!(pattern_for(th, &[('y', 1), ('M', 1), ('d', 1)], "."), "d/M/y");
        assert_eq!(split_interval("MMM d – d, y"), ("MMM d – ".to_string(), "d, y".to_string()));
        assert_eq!(parse_offset("+05:30"), Some(Ok(330)));
        assert_eq!(parse_offset("-0800"), Some(Ok(-480)));
        assert_eq!(parse_offset("+3"), Some(Err(())));
    }
}
