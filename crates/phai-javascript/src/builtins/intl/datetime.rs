//! Intl.DateTimeFormat (ECMA-402 11).

use super::*;

pub struct DateTimeFormatData {}

pub(crate) fn install(_agent: &mut Agent, _intl: ObjRef) {}

/// The locale's default hour cycle (CLDR timeData, for the locales this engine has).
pub(crate) fn default_hour_cycle(language: &str, region: Option<&str>) -> &'static str {
    match (language, region) {
        ("en", Some("US" | "CA" | "AU" | "NZ" | "IN" | "PH")) | ("en", None) => "h12",
        _ => "h23",
    }
}
