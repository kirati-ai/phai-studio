//! Time zones for Intl.DateTimeFormat: the IANA names CLDR knows (`data::locale().zone_names`,
//! matched without regard to case and kept as written: "Asia/Calcutta" stays itself) and
//! their offsets from UTC. UTC and the fixed Etc/GMT±N zones are computed here; zones with
//! changing offsets need the IANA time zone database's rules, which this engine does not
//! carry yet: they are taken as UTC until it does (HANDOFF, จ5).

use super::data;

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

/// The zone's offset from UTC in minutes at the time value `t` (ms).
pub fn offset_minutes(name: &str, _t: f64) -> i32 {
    let primary = data::locale()
        .zone_names
        .get(&name.to_ascii_lowercase())
        .map(|(_, p)| p.as_str())
        .unwrap_or(name);
    // Etc/GMT+5 is five hours behind UTC (POSIX's sign).
    if let Some(rest) = primary.strip_prefix("Etc/GMT") {
        if let Ok(h) = rest.parse::<i32>() {
            return -h * 60;
        }
    }
    0
}
