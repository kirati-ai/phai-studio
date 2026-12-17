//! Time zone offsets from the IANA database (src/intl/data/zones.z, tools/gen_tz.py), checked at
//! the moments zones change: summer time starting and ending, saves of half an hour and below
//! zero, Ramadan in Casablanca, a day skipped in Samoa, local mean time before 1883, and years
//! far past the last table entry, where the rules that go on for ever answer.

use phai_javascript::intl::tz::{offset_seconds, version};
use phai_javascript::runtime::{Agent, Value};

/// UTC milliseconds of a date and time.
fn utc(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> f64 {
    let yy = if mo <= 2 { y - 1 } else { y };
    let era = (if yy >= 0 { yy } else { yy - 399 }) / 400;
    let yoe = yy - era * 400;
    let doy = (153 * ((mo + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    ((days * 86_400 + h * 3600 + mi * 60 + s) * 1000) as f64
}

const H: i32 = 3600;

#[test]
fn data_is_2025b() {
    assert_eq!(version(), "2025b");
}

#[test]
fn summer_time_starts_and_ends() {
    let la = "America/Los_Angeles";
    assert_eq!(offset_seconds(la, utc(2024, 3, 10, 9, 59, 59)), -8 * H);
    assert_eq!(offset_seconds(la, utc(2024, 3, 10, 10, 0, 0)), -7 * H);
    assert_eq!(offset_seconds(la, utc(2024, 11, 3, 8, 59, 59)), -7 * H);
    assert_eq!(offset_seconds(la, utc(2024, 11, 3, 9, 0, 0)), -8 * H);
    // Before 2007 the US changed on the first Sunday of April and the last of October.
    assert_eq!(offset_seconds(la, utc(2006, 4, 2, 9, 59, 59)), -8 * H);
    assert_eq!(offset_seconds(la, utc(2006, 4, 2, 10, 0, 0)), -7 * H);
    let ldn = "Europe/London";
    assert_eq!(offset_seconds(ldn, utc(2024, 3, 31, 0, 59, 59)), 0);
    assert_eq!(offset_seconds(ldn, utc(2024, 3, 31, 1, 0, 0)), H);
    assert_eq!(offset_seconds(ldn, utc(2024, 10, 27, 0, 59, 59)), H);
    assert_eq!(offset_seconds(ldn, utc(2024, 10, 27, 1, 0, 0)), 0);
    // British Standard Time, 1968-1971: an hour ahead all year.
    assert_eq!(offset_seconds(ldn, utc(1970, 1, 1, 0, 0, 0)), H);
    let syd = "Australia/Sydney";
    assert_eq!(offset_seconds(syd, utc(2024, 1, 15, 0, 0, 0)), 11 * H);
    assert_eq!(offset_seconds(syd, utc(2024, 4, 6, 15, 59, 59)), 11 * H);
    assert_eq!(offset_seconds(syd, utc(2024, 4, 6, 16, 0, 0)), 10 * H);
    assert_eq!(offset_seconds("America/St_Johns", utc(2024, 1, 15, 0, 0, 0)), -(3 * H + 1800));
    assert_eq!(offset_seconds("America/St_Johns", utc(2024, 7, 15, 0, 0, 0)), -(2 * H + 1800));
}

#[test]
fn odd_saves_and_changes() {
    // Ireland's winter time is a save of -1:00 from Irish Standard Time.
    assert_eq!(offset_seconds("Europe/Dublin", utc(2024, 1, 15, 0, 0, 0)), 0);
    assert_eq!(offset_seconds("Europe/Dublin", utc(2024, 7, 15, 0, 0, 0)), H);
    // Lord Howe Island saves half an hour.
    assert_eq!(offset_seconds("Australia/Lord_Howe", utc(2024, 1, 15, 0, 0, 0)), 11 * H);
    assert_eq!(offset_seconds("Australia/Lord_Howe", utc(2024, 7, 15, 0, 0, 0)), 10 * H + 1800);
    // Morocco goes back to +00 in Ramadan (2025: 23 February to 6 April).
    assert_eq!(offset_seconds("Africa/Casablanca", utc(2025, 3, 15, 12, 0, 0)), 0);
    assert_eq!(offset_seconds("Africa/Casablanca", utc(2025, 5, 1, 12, 0, 0)), H);
    // Samoa skipped 30 December 2011 when it crossed the date line.
    assert_eq!(offset_seconds("Pacific/Apia", utc(2011, 12, 29, 12, 0, 0)), -10 * H);
    assert_eq!(offset_seconds("Pacific/Apia", utc(2012, 1, 15, 0, 0, 0)), 14 * H);
    // Brazil stopped summer time in 2019, Iran in 2022.
    assert_eq!(offset_seconds("America/Sao_Paulo", utc(2018, 1, 15, 0, 0, 0)), -2 * H);
    assert_eq!(offset_seconds("America/Sao_Paulo", utc(2024, 1, 15, 0, 0, 0)), -3 * H);
    assert_eq!(offset_seconds("Asia/Tehran", utc(2021, 7, 1, 0, 0, 0)), 4 * H + 1800);
    assert_eq!(offset_seconds("Asia/Tehran", utc(2024, 7, 1, 0, 0, 0)), 3 * H + 1800);
    assert_eq!(offset_seconds("Asia/Kathmandu", utc(2024, 7, 1, 0, 0, 0)), 5 * H + 2700);
}

#[test]
fn local_mean_time_and_links() {
    // New York kept its local mean time, -4:56:02, until noon of 18 November 1883.
    assert_eq!(offset_seconds("America/New_York", utc(1883, 11, 18, 16, 59, 59)), -(4 * H + 56 * 60 + 2));
    assert_eq!(offset_seconds("America/New_York", utc(1883, 11, 18, 17, 0, 0)), -5 * H);
    // Bangkok Mean Time, 6:42:04, until 1920.
    assert_eq!(offset_seconds("Asia/Bangkok", utc(1900, 1, 1, 0, 0, 0)), 6 * H + 42 * 60 + 4);
    assert_eq!(offset_seconds("Asia/Bangkok", utc(2024, 1, 1, 0, 0, 0)), 7 * H);
    // Names in any case, links, CLDR's spellings, fixed zones, and names no zone has.
    assert_eq!(offset_seconds("asia/calcutta", utc(2024, 1, 1, 0, 0, 0)), 5 * H + 1800);
    assert_eq!(offset_seconds("Asia/Kolkata", utc(2024, 1, 1, 0, 0, 0)), 5 * H + 1800);
    assert_eq!(offset_seconds("US/Pacific", utc(2024, 7, 1, 0, 0, 0)), -7 * H);
    assert_eq!(offset_seconds("Etc/GMT+5", utc(2024, 7, 1, 0, 0, 0)), -5 * H);
    assert_eq!(offset_seconds("UTC", utc(2024, 7, 1, 0, 0, 0)), 0);
    assert_eq!(offset_seconds("Europe/Oslo", utc(2024, 7, 1, 0, 0, 0)), 2 * H);
    assert_eq!(offset_seconds("Not/A_Zone", utc(2024, 7, 1, 0, 0, 0)), 0);
}

#[test]
fn far_years_and_odd_times() {
    let la = "America/Los_Angeles";
    // Past the table: the rules that go on for ever, worked out for the year asked.
    assert_eq!(offset_seconds(la, utc(2100, 7, 1, 0, 0, 0)), -7 * H);
    assert_eq!(offset_seconds(la, utc(2100, 1, 1, 0, 0, 0)), -8 * H);
    assert_eq!(offset_seconds(la, utc(2200, 3, 9, 9, 59, 59)), -8 * H); // second Sunday: 9 March 2200
    assert_eq!(offset_seconds(la, utc(2200, 3, 9, 10, 0, 0)), -7 * H);
    assert_eq!(offset_seconds("Australia/Sydney", utc(2300, 1, 1, 0, 0, 0)), 11 * H);
    // The ends of a Date's range and things that are not times.
    assert!([-8 * H, -7 * H].contains(&offset_seconds(la, 8.64e15)));
    assert_eq!(offset_seconds(la, -8.64e15), -(7 * H + 52 * 60 + 58));
    assert_eq!(offset_seconds(la, f64::NAN), -(7 * H + 52 * 60 + 58));
    assert_eq!(offset_seconds(la, f64::INFINITY), -(7 * H + 52 * 60 + 58));
    // Every zone answers at many times without trouble, quickly.
    let start = std::time::Instant::now();
    let mut n = 0;
    for name in ["America/Los_Angeles", "Europe/Berlin", "Asia/Bangkok", "Africa/Casablanca", "Australia/Lord_Howe"] {
        let mut t = -8.64e15;
        while t < 8.64e15 {
            let o = offset_seconds(name, t);
            assert!(o.abs() < 16 * H, "{name} {t} {o}");
            t += 8.64e15 / 20_000.0;
            n += 1;
        }
    }
    assert!(start.elapsed().as_secs_f64() < 5.0, "{n} lookups took {:?}", start.elapsed());
}

fn run(src: &str) -> String {
    let mut a = Agent::new();
    match a.eval_script(src) {
        Ok(Value::Object(_)) => "[object]".into(),
        Ok(v) => {
            let s = a.to_string(v).unwrap();
            a.heap.to_rust_string(s)
        }
        Err(_) => "throw".into(),
    }
}

#[test]
fn date_time_format_uses_the_zone() {
    let f = |zone: &str, t: &str| {
        run(&format!(
            "new Intl.DateTimeFormat('en-US', {{ timeZone: '{zone}', hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZoneName: 'shortOffset' }}).format({t})"
        ))
    };
    assert_eq!(f("America/Los_Angeles", "Date.UTC(2024, 6, 1, 19)"), "12:00 GMT-7");
    assert_eq!(f("America/Los_Angeles", "Date.UTC(2024, 0, 1, 20)"), "12:00 GMT-8");
    assert_eq!(f("Asia/Bangkok", "Date.UTC(2024, 0, 1, 5)"), "12:00 GMT+7");
    assert_eq!(f("America/New_York", "Date.UTC(1880, 0, 1, 17)"), "12:03 GMT-4:56:02");
    // Thai: the Buddhist year and Bangkok's time.
    let th = run("new Intl.DateTimeFormat('th-TH', { timeZone: 'Asia/Bangkok', dateStyle: 'long', timeStyle: 'short' }).format(Date.UTC(2024, 11, 31, 17, 30))");
    assert!(th.contains("2568") && th.contains("00:30"), "{th}");
}

#[test]
fn zone_names_in_the_locale() {
    let name = |loc: &str, zone: &str, style: &str, t: &str| {
        run(&format!(
            "new Intl.DateTimeFormat('{loc}', {{ timeZone: '{zone}', timeZoneName: '{style}' }}).formatToParts({t}).find(p => p.type === 'timeZoneName').value"
        ))
    };
    let summer = "Date.UTC(2024, 6, 1, 12)";
    let winter = "Date.UTC(2024, 0, 1, 12)";
    assert_eq!(name("en-US", "America/Los_Angeles", "short", summer), "PDT");
    assert_eq!(name("en-US", "America/Los_Angeles", "short", winter), "PST");
    assert_eq!(name("en-US", "America/Los_Angeles", "long", summer), "Pacific Daylight Time");
    assert_eq!(name("en-US", "America/Los_Angeles", "shortGeneric", summer), "PT");
    assert_eq!(name("en-US", "America/Los_Angeles", "longGeneric", winter), "Pacific Time");
    // British English has no American abbreviations: the offset stands instead.
    assert_eq!(name("en-GB", "America/Los_Angeles", "short", summer), "GMT-7");
    assert_eq!(name("th", "America/Los_Angeles", "long", summer), "เวลาออมแสงแปซิฟิกในอเมริกาเหนือ");
    assert_eq!(name("th", "America/Los_Angeles", "short", summer), "GMT-7");
    assert_eq!(name("th", "Asia/Bangkok", "long", summer), "เวลาอินโดจีน");
    assert_eq!(name("en", "Asia/Bangkok", "long", summer), "Indochina Time");
    assert_eq!(name("en", "Europe/London", "long", summer), "British Summer Time");
    assert_eq!(name("en", "Europe/London", "long", winter), "Greenwich Mean Time");
    assert_eq!(name("en", "Europe/Dublin", "long", summer), "Irish Standard Time");
    assert_eq!(name("en", "Europe/Dublin", "long", winter), "Greenwich Mean Time");
    assert_eq!(name("en", "America/Los_Angeles", "shortOffset", summer), "GMT-7");
}
