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
}

fn zones() -> &'static Zones {
    static Z: OnceLock<Zones> = OnceLock::new();
    Z.get_or_init(|| {
        let text = data::text(ZONES_Z);
        let mut z = Zones { version: String::new(), zones: Vec::new(), names: HashMap::new() };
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
                        tail_from: f[4].parse().unwrap_or(i64::MAX),
                        std: 0,
                        rules: Vec::new(),
                    };
                    let mut t = 0i64;
                    for p in f[3].split(' ').filter(|p| !p.is_empty()) {
                        let (dt, off) = p.split_once(',').unwrap_or(("0", "0"));
                        t += dt.parse::<i64>().unwrap_or(0);
                        zone.times.push(t);
                        zone.offsets.push(off.parse().unwrap_or(0));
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
                    z.zones.push(zone);
                }
                "L" if f.len() > 2 => links.push((f[1].to_ascii_lowercase(), f[2].to_ascii_lowercase())),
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
    let Some(zone) = find(name) else {
        return 0;
    };
    if !t.is_finite() {
        return zone.initial;
    }
    // Any time value is within ±8.64e15 ms; clamp anything beyond so the arithmetic stays exact.
    let s = (t / 1000.0).floor().clamp(-1e13, 1e13) as i64;
    if s >= zone.tail_from && !zone.rules.is_empty() {
        if let Some(off) = tail_offset(zone, s) {
            return off;
        }
    }
    match zone.times.partition_point(|&x| x <= s) {
        0 => zone.initial,
        i => zone.offsets[i - 1],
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

/// The offset by the zone's tail rules at UTC second `s`: the rules' transitions of the year
/// before last to this one, in order, wall times read with the save before each.
fn tail_offset(zone: &Zone, s: i64) -> Option<i32> {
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
    save.map(|sv| (std + sv) as i32)
}
