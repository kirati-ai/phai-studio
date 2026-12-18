//! Time zones for Intl.DateTimeFormat: the IANA names CLDR knows (`data::locale().zone_names`,
//! matched without regard to case and kept as written: "Asia/Calcutta" stays itself) and their
//! offsets from UTC at any time, from the IANA time zone database (`data/zones.z`, compiled by
//! `tools/gen_tz.py` from the tzdata release `tools/get_tzdata.sh` fetches; `version()` says
//! which). Each zone keeps its transitions up to the year its rules stop changing, and the rules
//! that go on for ever after that (2:00 on the second Sunday of March...), worked out for the year
//! asked: any time a Date can hold gets an answer, with no table that grows with it.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::data;
use crate::builtins::date::{civil_from_days, days_from_civil};

static ZONES_Z: &[u8] = include_bytes!("data/zones.z");

/// A rule of a zone's tail: on (month, day) at `at` seconds of the day, the save becomes `save`.
struct Rule {
    month: i64,
    /// 0 the day `day`, 1 the last `dow` of the month, 2 the first `dow` on or after `day`,
    /// 3 the last `dow` on or before `day`.
    kind: u8,
    day: i64,
    dow: i64,
    at: i64,
    /// b'w' wall clock, b's' standard time, b'u' UTC.
    at_kind: u8,
    save: i64,
}

struct Zone {
    initial: i32,
    times: Vec<i64>,
    offsets: Vec<i32>,
    /// Whether each offset is daylight (summer) time.
    dst: Vec<bool>,
    /// From this UTC second on, `std` and `rules` give the offset (when there are rules).
    tail_from: i64,
    std: i64,
    rules: Vec<Rule>,
}

struct Zones {
    version: String,
    zones: Vec<Zone>,
    /// Lower-case zone or link name -> zone.
    names: HashMap<String, usize>,
    /// Lower-case zone or link name -> the name as tzdata spells it.
    spelled: HashMap<String, String>,
    /// Each zone's name, as tzdata spells it.
    zone_names: Vec<String>,
}

fn zones() -> &'static Zones {
    static Z: OnceLock<Zones> = OnceLock::new();
    Z.get_or_init(|| {
        let text = data::text(ZONES_Z);
        let mut z = Zones {
            version: String::new(),
            zones: Vec::new(),
            names: HashMap::new(),
            spelled: HashMap::new(),
            zone_names: Vec::new(),
        };
        let mut links: Vec<(String, String)> = Vec::new();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "V" if f.len() > 1 => z.version = f[1].to_string(),
                "Z" if f.len() >= 6 => {
                    let mut zone = Zone {
                        initial: f[2].parse().unwrap_or(0),
                        times: Vec::new(),
                        offsets: Vec::new(),
                        dst: Vec::new(),
                        tail_from: f[4].parse().unwrap_or(i64::MAX),
                        std: 0,
                        rules: Vec::new(),
                    };
                    let mut t = 0i64;
                    for p in f[3].split(' ').filter(|p| !p.is_empty()) {
                        let mut v = p.split(',');
                        t += v.next().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
                        zone.times.push(t);
                        zone.offsets.push(v.next().and_then(|x| x.parse().ok()).unwrap_or(0));
                        zone.dst.push(v.next() == Some("d"));
                    }
                    let mut tail = f[5].split('|');
                    if let Some(std) = tail.next().filter(|s| !s.is_empty()) {
                        zone.std = std.parse().unwrap_or(0);
                        for r in tail {
                            let v: Vec<&str> = r.split(',').collect();
                            if v.len() != 7 {
                                continue;
                            }
                            let n = |i: usize| v[i].parse::<i64>().unwrap_or(0);
                            zone.rules.push(Rule {
                                month: n(0),
                                kind: n(1) as u8,
                                day: n(2),
                                dow: n(3),
                                at: n(4),
                                at_kind: v[5].bytes().next().unwrap_or(b'w'),
                                save: n(6),
                            });
                        }
                    }
                    z.names.insert(f[1].to_ascii_lowercase(), z.zones.len());
                    z.spelled.insert(f[1].to_ascii_lowercase(), f[1].to_string());
                    z.zone_names.push(f[1].to_string());
                    z.zones.push(zone);
                }
                "L" if f.len() > 2 => {
                    z.spelled.insert(f[1].to_ascii_lowercase(), f[1].to_string());
                    links.push((f[1].to_ascii_lowercase(), f[2].to_ascii_lowercase()))
                }
                _ => {}
            }
        }
        for (name, target) in links {
            if let Some(&i) = z.names.get(&target) {
                z.names.insert(name, i);
            }
        }
        z
    })
}

/// The tzdata release the offsets come from ("2025b").
pub fn version() -> &'static str {
    &zones().version
}

/// The IANA name as CLDR spells it, for a name in any case; None if it is not one.
pub fn identifier(s: &str) -> Option<String> {
    if s.len() > 64 {
        return None;
    }
    data::locale().zone_names.get(&s.to_ascii_lowercase()).map(|(n, _)| n.clone())
}

/// Whether a zone is UTC or GMT (its names, "UTC" and "Coordinated Universal Time").
pub fn is_utc(name: &str) -> bool {
    match data::locale().zone_names.get(&name.to_ascii_lowercase()) {
        Some((_, primary)) => primary == "Etc/UTC" || primary == "Etc/GMT" || primary == "Etc/UCT",
        None => name.eq_ignore_ascii_case("UTC"),
    }
}

fn find(name: &str) -> Option<&'static Zone> {
    let z = zones();
    let lower = name.to_ascii_lowercase();
    if let Some(&i) = z.names.get(&lower) {
        return Some(&z.zones[i]);
    }
    // A name CLDR knows and tzdata spells otherwise: through CLDR's primary name.
    let (_, primary) = data::locale().zone_names.get(&lower)?;
    z.names.get(&primary.to_ascii_lowercase()).map(|&i| &z.zones[i])
}

/// The zone's offset from UTC in seconds at the time value `t` (ms): local time is UTC plus it.
/// A name no zone has, or a time that is not a number, is UTC's.
pub fn offset_seconds(name: &str, t: f64) -> i32 {
    offset_info(name, t).0
}

/// The zone's offset in seconds at `t` (ms) and whether it is daylight (summer) time then.
pub fn offset_info(name: &str, t: f64) -> (i32, bool) {
    let Some(zone) = find(name) else {
        return (0, false);
    };
    if !t.is_finite() {
        return (zone.initial, false);
    }
    // Any time value is within ±8.64e15 ms; clamp anything beyond so the arithmetic stays exact.
    let s = (t / 1000.0).floor().clamp(-1e13, 1e13) as i64;
    if s >= zone.tail_from && !zone.rules.is_empty() {
        if let Some(r) = tail_offset(zone, s) {
            return r;
        }
    }
    match zone.times.partition_point(|&x| x <= s) {
        0 => (zone.initial, false),
        i => (zone.offsets[i - 1], zone.dst[i - 1]),
    }
}

/// The zone's offset from UTC in whole minutes (seconds dropped toward zero).
pub fn offset_minutes(name: &str, t: f64) -> i32 {
    offset_seconds(name, t) / 60
}

/// The day number of a rule's day in year `y`.
fn rule_day(r: &Rule, y: i64) -> i64 {
    let weekday = |d: i64| (d + 4).rem_euclid(7); // 1970-01-01 was a Thursday
    match r.kind {
        1 => {
            let next = if r.month == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, r.month + 1, 1) };
            let last = next - 1;
            last - (weekday(last) - r.dow).rem_euclid(7)
        }
        2 => {
            let first = days_from_civil(y, r.month, r.day);
            first + (r.dow - weekday(first)).rem_euclid(7)
        }
        3 => {
            let first = days_from_civil(y, r.month, r.day);
            first - (weekday(first) - r.dow).rem_euclid(7)
        }
        _ => days_from_civil(y, r.month, r.day),
    }
}

/// The offset by the zone's tail rules at UTC second `s`, and whether it is daylight time: the
/// rules' transitions of the year before last to this one, in order, wall times read with the
/// save before each. In rules that save below zero in winter, a save of zero is the summer's.
fn tail_offset(zone: &Zone, s: i64) -> Option<(i32, bool)> {
    let negative = zone.rules.iter().any(|r| r.save < 0);
    let (y, _, _) = civil_from_days(s.div_euclid(86_400));
    let std = zone.std;
    let mut ev: Vec<(i64, i64, u8, i64)> = Vec::with_capacity(zone.rules.len() * 4);
    for year in y - 2..=y + 1 {
        for r in &zone.rules {
            let local = rule_day(r, year) * 86_400 + r.at;
            let key = local + if r.at_kind == b'u' { std } else { 0 };
            ev.push((key, local, r.at_kind, r.save));
        }
    }
    ev.sort_by_key(|e| e.0);
    let mut prev = 0;
    let mut save = None;
    for (_, local, kind, sv) in ev {
        let utc = match kind {
            b'u' => local,
            b's' => local - std,
            _ => local - std - prev,
        };
        if utc > s {
            break;
        }
        save = Some(sv);
        prev = sv;
    }
    save.map(|sv| ((std + sv) as i32, sv > 0 || (negative && sv == 0)))
}

// ---------------------------------------------------------------------------- zone names

static TZNAMES_Z: &[u8] = include_bytes!("data/tznames.z");

/// CLDR's time zone names (`tools/gen_tznames.py`).
struct TzNames {
    /// Zone -> (from, to, metazone), UTC seconds, open ends as i64::MIN / MAX.
    meta: HashMap<String, Vec<(i64, i64, String)>>,
    tags: HashMap<String, String>,
    parents: HashMap<String, String>,
    /// (cid, metazone or zone, kind) -> name; zones' own names under "Z:" + zone.
    names: HashMap<(String, String, String), String>,
}

fn tz_names() -> &'static TzNames {
    static N: OnceLock<TzNames> = OnceLock::new();
    N.get_or_init(|| {
        let mut n = TzNames { meta: HashMap::new(), tags: HashMap::new(), parents: HashMap::new(), names: HashMap::new() };
        for line in data::text(TZNAMES_Z).lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match (f[0], f.len()) {
                ("M", 5) => {
                    let from = f[2].parse().unwrap_or(i64::MIN);
                    let to = f[3].parse().unwrap_or(i64::MAX);
                    n.meta.entry(f[1].to_string()).or_default().push((from, to, f[4].to_string()));
                }
                ("T", 3) => {
                    n.tags.insert(f[1].to_string(), f[2].to_string());
                }
                ("P", 3) => {
                    n.parents.insert(f[1].to_string(), f[2].to_string());
                }
                ("N", 5) => {
                    n.names.insert((f[1].to_string(), f[2].to_string(), f[3].to_string()), f[4].to_string());
                }
                ("Z", 5) => {
                    n.names.insert((f[1].to_string(), format!("Z:{}", f[2]), f[3].to_string()), f[4].to_string());
                }
                _ => {}
            }
        }
        n
    })
}

fn tz_name_of(cid: &str, what: &str, kind: &str) -> Option<&'static str> {
    let n = tz_names();
    let mut c = cid.to_string();
    for _ in 0..16 {
        if let Some(v) = n.names.get(&(c.clone(), what.to_string(), kind.to_string())) {
            // "∅∅∅": CLDR's "no name in this locale".
            return if v == "\u{2205}\u{2205}\u{2205}" { None } else { Some(v.as_str()) };
        }
        c = n.parents.get(&c)?.clone();
    }
    None
}

/// The locale's name of a zone at `t` (ms): `long` or short, `generic` ("Pacific Time") or
/// specific ("Pacific Daylight Time", "PDT" in summer); the zone's own name first, then its
/// metazone's at that time. None when the locale has none (the caller writes GMT-7).
pub fn display_name(locale: &str, zone: &str, t: f64, long: bool, generic: bool) -> Option<String> {
    let n = tz_names();
    let cid = n.tags.get(locale)?;
    let primary = data::locale()
        .zone_names
        .get(&zone.to_ascii_lowercase())
        .map(|(_, p)| p.clone())
        .unwrap_or_else(|| zone.to_string());
    let kind = if generic {
        "generic"
    } else if offset_info(zone, t).1 {
        "daylight"
    } else {
        "standard"
    };
    let kind = format!("{}.{kind}", if long { "long" } else { "short" });
    if let Some(v) = tz_name_of(cid, &format!("Z:{primary}"), &kind) {
        return Some(v.to_string());
    }
    let s = if t.is_finite() { (t / 1000.0).floor().clamp(-1e13, 1e13) as i64 } else { 0 };
    let mz = n.meta.get(&primary)?.iter().find(|(from, to, _)| *from <= s && s < *to)?;
    tz_name_of(cid, &mz.2, &kind).map(str::to_string)
}

// ---------------------------------------------------------------------------- for Temporal

/// The zone or link name as tzdata spells it, for a name in any case ("asia/calcutta" ->
/// "Asia/Calcutta"); "UTC" for any case of it.
pub fn iana_name(s: &str) -> Option<String> {
    if s.len() > 64 {
        return None;
    }
    let l = s.to_ascii_lowercase();
    if l == "utc" {
        return Some("UTC".into());
    }
    zones().spelled.get(&l).cloned()
}

/// The zone a name stands for (a link's target), as tzdata spells it; UTC's links are "UTC".
pub fn canonical_name(s: &str) -> Option<String> {
    let z = zones();
    let l = s.to_ascii_lowercase();
    // CLDR's primary name groups the names of one zone in one country (Asia/Chongqing is
    // Asia/Shanghai, Atlantic/Jan_Mayen is Arctic/Longyearbyen), as ECMA-402 asks.
    if let Some((_, p)) = data::locale().zone_names.get(&l) {
        if matches!(p.as_str(), "Etc/UTC" | "Etc/GMT" | "Etc/UCT") {
            return Some("UTC".into());
        }
        // A legacy name of no country (CST6CDT, CET, EST) that CLDR keeps as its own but IANA
        // has made a link since 2024b follows IANA (CST6CDT is America/Chicago).
        if !p.contains('/') {
            if let Some(&i) = z.names.get(&p.to_ascii_lowercase()) {
                return Some(z.zone_names[i].clone());
            }
        }
        return Some(p.clone());
    }
    let &i = z.names.get(&l).or_else(|| (l == "utc").then_some(&usize::MAX))?;
    if i == usize::MAX {
        return Some("UTC".into());
    }
    let n = &z.zone_names[i];
    if matches!(n.as_str(), "Etc/UTC" | "Etc/GMT" | "Etc/UCT" | "UTC") {
        return Some("UTC".into());
    }
    Some(n.clone())
}

/// AvailablePrimaryTimeZoneIdentifiers: every zone and link name taken to its primary
/// identifier (Asia/Chongqing is Asia/Shanghai, Etc/UTC is UTC), each once, sorted.
pub fn primary_names() -> Vec<String> {
    let z = zones();
    let mut v: Vec<String> = z.spelled.values().filter_map(|n| canonical_name(n)).collect();
    v.push("UTC".into());
    v.sort();
    v.dedup();
    v
}

/// Every zone's name (not links), sorted.
pub fn zone_list() -> Vec<String> {
    let mut v = zones().zone_names.clone();
    v.sort();
    v
}

/// The tail rules' transitions of the years y0 to y1: (UTC second, offset after).
fn tail_transitions(zone: &Zone, y0: i64, y1: i64) -> Vec<(i64, i32)> {
    let std = zone.std;
    let mut ev: Vec<(i64, i64, u8, i64, i64)> = Vec::new();
    for year in y0 - 1..=y1 {
        for r in &zone.rules {
            let local = rule_day(r, year) * 86_400 + r.at;
            let key = local + if r.at_kind == b'u' { std } else { 0 };
            ev.push((key, local, r.at_kind, r.save, year));
        }
    }
    ev.sort_by_key(|e| e.0);
    let mut out = Vec::new();
    let mut prev = 0;
    let mut last_off: Option<i64> = None;
    for (_, local, kind, sv, year) in ev {
        let utc = match kind {
            b'u' => local,
            b's' => local - std,
            _ => local - std - prev,
        };
        prev = sv;
        let off = std + sv;
        if year >= y0 && last_off.is_some_and(|l| l != off) {
            out.push((utc, off as i32));
        }
        last_off = Some(off);
    }
    out
}

/// The first instant after `ns` (epoch nanoseconds) at which the zone's offset changes.
pub fn next_transition(name: &str, ns: i128) -> Option<i128> {
    let zone = find(name)?;
    let s = ns.div_euclid(1_000_000_000) as i64; // transitions are whole seconds: t*1e9 > ns iff t > s
    let mut prev_off = zone.initial;
    let start = zone.times.partition_point(|&x| x <= s);
    if start > 0 {
        prev_off = zone.offsets[start - 1];
    }
    for i in start..zone.times.len() {
        if zone.times[i] >= zone.tail_from && !zone.rules.is_empty() {
            break;
        }
        if zone.offsets[i] != prev_off {
            return Some(zone.times[i] as i128 * 1_000_000_000);
        }
        prev_off = zone.offsets[i];
    }
    if zone.rules.is_empty() {
        return None;
    }
    let from = s.max(zone.tail_from - 1);
    let (y, _, _) = civil_from_days(from.div_euclid(86_400));
    for y0 in [y, y + 1, y + 2] {
        if let Some(t) = tail_transitions(zone, y0, y0).into_iter().map(|e| e.0).find(|&t| t > s) {
            return Some(t as i128 * 1_000_000_000);
        }
    }
    None
}

/// The last instant before `ns` at which the zone's offset changed.
pub fn previous_transition(name: &str, ns: i128) -> Option<i128> {
    let zone = find(name)?;
    // t*1e9 < ns iff t < ceil(ns / 1e9)
    let s = -((-ns).div_euclid(1_000_000_000)) as i64;
    if !zone.rules.is_empty() && s > zone.tail_from {
        let (y, _, _) = civil_from_days((s - 1).div_euclid(86_400));
        let lo_year = civil_from_days(zone.tail_from.div_euclid(86_400)).0;
        let mut year = y;
        while year >= lo_year {
            if let Some(t) = tail_transitions(zone, year, year).into_iter().map(|e| e.0).filter(|&t| t < s && t >= zone.tail_from).last() {
                return Some(t as i128 * 1_000_000_000);
            }
            year -= 1;
        }
    }
    let end = zone.times.partition_point(|&x| x < s);
    for i in (0..end).rev() {
        let before = if i == 0 { zone.initial } else { zone.offsets[i - 1] };
        if zone.offsets[i] != before {
            return Some(zone.times[i] as i128 * 1_000_000_000);
        }
    }
    None
}
