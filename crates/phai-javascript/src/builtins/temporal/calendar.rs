//! The calendars of Temporal and Intl.DateTimeFormat other than ISO 8601, each worked out
//! from its own rules (Dershowitz and Reingold, Calendrical Calculations; the Intl era and
//! month code proposal for the eras, the month codes and the years Temporal counts):
//!
//! - gregory, buddhist, japanese, roc: ISO 8601's months and days, their own years and eras.
//! - coptic, ethiopic, ethioaa: twelve months of 30 days and a thirteenth of 5 or 6.
//! - persian: the 33-year arithmetic cycle; indian: the Saka calendar on Gregorian leap years.
//! - islamic-civil, islamic-tbla: the arithmetic Islamic calendar (a Friday and a Thursday
//!   epoch); islamic-umalqura is islamic-civil outside the years of Umm al-Qura's tables.
//! - hebrew: the arithmetic calendar of the molad and the four postponements.
//! - chinese, dangi: astronomical: new moons (Meeus, Astronomical Algorithms ch. 49) and the
//!   sun's longitude (Bretagnon and Simon's series as Calendrical Calculations gives it), in
//!   Beijing's and Seoul's time; years past a few thousand from now use the mean motions.
//!
//! Dates are counted in R.D. days (1 is 0001-01-01 proleptic Gregorian). A calendar's year is
//! the one Temporal shows (a Chinese year is the ISO year its new year falls in).

use super::core::IsoDate;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// R.D. day of 1970-01-01.
const RD_1970: i64 = 719_163;

pub fn rd(d: &IsoDate) -> i64 {
    d.epoch_days() + RD_1970
}

pub fn iso_of_rd(r: i64) -> IsoDate {
    IsoDate::from_epoch_days(r - RD_1970)
}

fn rd_of(y: i64, m: i64, d: i64) -> i64 {
    rd(&IsoDate::new(y, m, d))
}

/// A month code: its number and whether it is a leap month (M05L).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonthCode {
    pub n: i64,
    pub leap: bool,
}

impl MonthCode {
    pub fn plain(n: i64) -> MonthCode {
        MonthCode { n, leap: false }
    }

    pub fn text(&self) -> String {
        format!("M{:02}{}", self.n, if self.leap { "L" } else { "" })
    }

    /// The form M00 to M99 with an optional L ("M00" alone is not one).
    pub fn parse(s: &str) -> Option<MonthCode> {
        let b = s.as_bytes();
        let ok = (b.len() == 3 || (b.len() == 4 && b[3] == b'L')) && b[0] == b'M' && b[1].is_ascii_digit() && b[2].is_ascii_digit();
        if !ok {
            return None;
        }
        let n = ((b[1] - b'0') * 10 + (b[2] - b'0')) as i64;
        if n == 0 && b.len() == 3 {
            return None;
        }
        Some(MonthCode { n, leap: b.len() == 4 })
    }
}

/// A date in a calendar: its year, its month in the year (1 for the first), the month's code
/// and the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalDate {
    pub year: i64,
    pub month: i64,
    pub code: MonthCode,
    pub day: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// ISO 8601's months; the calendar's year is the ISO year plus this.
    Iso(i64),
    /// Coptic arithmetic from this epoch; the calendar's year is the arithmetic one plus this.
    Coptic(i64, i64),
    Persian,
    Indian,
    /// Arithmetic Islamic from this epoch.
    Islamic(i64),
    UmmAlQura,
    Hebrew,
    /// Chinese (false) or Korean (true).
    Chinese(bool),
}

const COPTIC_EPOCH: i64 = 103_605;
const ETHIOPIC_EPOCH: i64 = 2_796;
const ISLAMIC_EPOCH: i64 = 227_015;
/// 1 Farvardin 1 AP: with it the 33-year rule gives the Nowruz of every year 1206-1498 as the
/// Iranian calendar authority lists it.
const PERSIAN_EPOCH: i64 = 226_895;
const HEBREW_EPOCH: i64 = -1_373_427;

/// The calendars Temporal knows, in the order Intl.supportedValuesOf lists them.
pub const CALENDARS: [&str; 16] = [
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

/// CanonicalizeCalendar: the identifier in lower case, aliases to their calendar.
pub fn canonical(id: &str) -> Option<&'static str> {
    let l = id.to_ascii_lowercase();
    let l = match l.as_str() {
        "islamicc" => "islamic-civil",
        "ethiopic-amete-alem" => "ethioaa",
        "gregorian" => "gregory",
        other => other,
    };
    CALENDARS.iter().copied().find(|c| *c == l)
}

fn kind(cal: &str) -> Kind {
    match cal {
        "buddhist" => Kind::Iso(543),
        "roc" => Kind::Iso(-1911),
        "coptic" => Kind::Coptic(COPTIC_EPOCH, 0),
        "ethiopic" => Kind::Coptic(ETHIOPIC_EPOCH, 0),
        "ethioaa" => Kind::Coptic(ETHIOPIC_EPOCH, 5500),
        "persian" => Kind::Persian,
        "indian" => Kind::Indian,
        "islamic-civil" => Kind::Islamic(ISLAMIC_EPOCH),
        "islamic-tbla" => Kind::Islamic(ISLAMIC_EPOCH - 1),
        "islamic-umalqura" => Kind::UmmAlQura,
        "hebrew" => Kind::Hebrew,
        "chinese" => Kind::Chinese(false),
        "dangi" => Kind::Chinese(true),
        _ => Kind::Iso(0),
    }
}

/// Whether the calendar's months are ISO 8601's (it adds and subtracts as ISO 8601 does).
pub fn is_iso_like(cal: &str) -> bool {
    matches!(kind(cal), Kind::Iso(_))
}

/// For a calendar with ISO 8601's months, how far its years are from ISO years.
pub fn iso_year_offset(cal: &str) -> Option<i64> {
    match kind(cal) {
        Kind::Iso(o) => Some(o),
        _ => None,
    }
}

/// Whether a year's months depend on the year (leap months).
pub fn is_lunisolar(cal: &str) -> bool {
    matches!(kind(cal), Kind::Hebrew | Kind::Chinese(_))
}

/// The common month a leap month gives way to: Adar for Adar I, the month of the same
/// number in the Chinese calendars.
pub fn leap_fallback(cal: &str, c: MonthCode) -> MonthCode {
    match kind(cal) {
        Kind::Hebrew => MonthCode::plain(6),
        _ => MonthCode::plain(c.n),
    }
}

// ---------------------------------------------------------------------------- per calendar

fn coptic_fixed(epoch: i64, y: i64, m: i64, d: i64) -> i64 {
    epoch - 1 + 365 * (y - 1) + y.div_euclid(4) + 30 * (m - 1) + d
}

fn coptic_from(epoch: i64, date: i64) -> (i64, i64, i64) {
    let mut y = (4 * (date - epoch) + 1463).div_euclid(1461);
    while coptic_fixed(epoch, y, 1, 1) > date {
        y -= 1;
    }
    while coptic_fixed(epoch, y + 1, 1, 1) <= date {
        y += 1;
    }
    let m = (1 + (date - coptic_fixed(epoch, y, 1, 1)).div_euclid(30)).min(13);
    (y, m, date + 1 - coptic_fixed(epoch, y, m, 1))
}

fn islamic_fixed(epoch: i64, y: i64, m: i64, d: i64) -> i64 {
    d + 29 * (m - 1) + (6 * m - 1).div_euclid(11) + (y - 1) * 354 + (3 + 11 * y).div_euclid(30) + epoch - 1
}

fn islamic_leap(y: i64) -> bool {
    (14 + 11 * y).rem_euclid(30) < 11
}

fn islamic_from(epoch: i64, date: i64) -> (i64, i64, i64) {
    let mut y = (30 * (date - epoch) + 10646).div_euclid(10631);
    while islamic_fixed(epoch, y, 1, 1) > date {
        y -= 1;
    }
    while islamic_fixed(epoch, y + 1, 1, 1) <= date {
        y += 1;
    }
    let mut m = ((11 * (date - islamic_fixed(epoch, y, 1, 1)) + 330).div_euclid(325)).clamp(1, 12);
    while m > 1 && islamic_fixed(epoch, y, m, 1) > date {
        m -= 1;
    }
    while m < 12 && islamic_fixed(epoch, y, m + 1, 1) <= date {
        m += 1;
    }
    (y, m, date + 1 - islamic_fixed(epoch, y, m, 1))
}

fn persian_fixed(y: i64, m: i64, d: i64) -> i64 {
    let before = if m <= 7 { 31 * (m - 1) } else { 30 * (m - 1) + 6 };
    PERSIAN_EPOCH - 1 + 365 * (y - 1) + (8 * y + 21).div_euclid(33) + before + d
}

fn persian_leap(y: i64) -> bool {
    persian_fixed(y + 1, 1, 1) - persian_fixed(y, 1, 1) == 366
}

fn persian_from(date: i64) -> (i64, i64, i64) {
    let mut y = 1 + (33 * (date - PERSIAN_EPOCH) + 3).div_euclid(12053);
    while persian_fixed(y, 1, 1) > date {
        y -= 1;
    }
    while persian_fixed(y + 1, 1, 1) <= date {
        y += 1;
    }
    let doy = date - persian_fixed(y, 1, 1);
    let m = if doy < 216 { doy / 31 + 1 } else { (doy - 6) / 30 + 1 };
    (y, m, date + 1 - persian_fixed(y, m, 1))
}

fn indian_start(y: i64) -> i64 {
    let g = y + 78;
    rd_of(g, 3, if super::core::is_leap(g) { 21 } else { 22 })
}

fn indian_dim(y: i64, m: i64) -> i64 {
    match m {
        1 => {
            if super::core::is_leap(y + 78) {
                31
            } else {
                30
            }
        }
        2..=6 => 31,
        _ => 30,
    }
}

fn indian_fixed(y: i64, m: i64, d: i64) -> i64 {
    let mut r = indian_start(y);
    for k in 1..m {
        r += indian_dim(y, k);
    }
    r + d - 1
}

fn indian_from(date: i64) -> (i64, i64, i64) {
    let mut y = iso_of_rd(date).year - 78;
    if date < indian_start(y) {
        y -= 1;
    }
    let mut left = date - indian_start(y);
    let mut m = 1;
    while m < 12 && left >= indian_dim(y, m) {
        left -= indian_dim(y, m);
        m += 1;
    }
    (y, m, left + 1)
}

fn hebrew_leap(y: i64) -> bool {
    (7 * y + 1).rem_euclid(19) < 7
}

fn hebrew_elapsed(y: i64) -> i64 {
    let months = (235 * y - 234).div_euclid(19);
    let parts = 12084 + 13753 * months;
    let days = 29 * months + parts.div_euclid(25920);
    if (3 * (days + 1)).rem_euclid(7) < 3 {
        days + 1
    } else {
        days
    }
}

fn hebrew_new_year(y: i64) -> i64 {
    let (n0, n1, n2) = (hebrew_elapsed(y - 1), hebrew_elapsed(y), hebrew_elapsed(y + 1));
    let correction = if n2 - n1 == 356 {
        2
    } else if n1 - n0 == 382 {
        1
    } else {
        0
    };
    HEBREW_EPOCH + n1 + correction
}

/// The months of a Hebrew year from Tishri: their lengths and codes.
fn hebrew_months(y: i64) -> Vec<(i64, MonthCode)> {
    let len = hebrew_new_year(y + 1) - hebrew_new_year(y);
    let long_heshvan = len % 10 == 5;
    let short_kislev = len % 10 == 3;
    let mut v = vec![
        (30, MonthCode::plain(1)),
        (if long_heshvan { 30 } else { 29 }, MonthCode::plain(2)),
        (if short_kislev { 29 } else { 30 }, MonthCode::plain(3)),
        (29, MonthCode::plain(4)),
        (30, MonthCode::plain(5)),
    ];
    if hebrew_leap(y) {
        v.push((30, MonthCode { n: 5, leap: true }));
    }
    for (i, l) in [29, 30, 29, 30, 29, 30, 29].into_iter().enumerate() {
        v.push((l, MonthCode::plain(6 + i as i64)));
    }
    v
}

fn hebrew_year_of(date: i64) -> i64 {
    let mut y = ((date - HEBREW_EPOCH) * 98_496).div_euclid(35_975_351) + 1;
    while hebrew_new_year(y) > date {
        y -= 1;
    }
    while hebrew_new_year(y + 1) <= date {
        y += 1;
    }
    y
}

// ---------------------------------------------------------------------------- astronomy

const MEAN_SYNODIC_MONTH: f64 = 29.530588861;
const MEAN_TROPICAL_YEAR: f64 = 365.242189;
const J2000: f64 = 730_120.5;
/// Past this many centuries from J2000 the series are no better than the mean motions.
const SERIES_CENTURIES: f64 = 25.0;

fn sin_deg(x: f64) -> f64 {
    x.rem_euclid(360.0).to_radians().sin()
}

fn cos_deg(x: f64) -> f64 {
    x.rem_euclid(360.0).to_radians().cos()
}

/// ΔT (TT - UT) in days at a moment, Espenak and Meeus's polynomials.
fn delta_t(t: f64) -> f64 {
    let y = 2000.0 + (t - J2000) / 365.2425;
    let s = if y < -500.0 || y >= 2150.0 {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    } else if y < 500.0 {
        let u = y / 100.0;
        10583.6 - 1014.41 * u + 33.78311 * u.powi(2) - 5.952053 * u.powi(3) - 0.1798452 * u.powi(4)
            + 0.022174192 * u.powi(5)
            + 0.0090316521 * u.powi(6)
    } else if y < 1600.0 {
        let u = (y - 1000.0) / 100.0;
        1574.2 - 556.01 * u + 71.23472 * u.powi(2) + 0.319781 * u.powi(3) - 0.8503463 * u.powi(4) - 0.005050998 * u.powi(5)
            + 0.0083572073 * u.powi(6)
    } else if y < 1700.0 {
        let t = y - 1600.0;
        120.0 - 0.9808 * t - 0.01532 * t * t + t.powi(3) / 7129.0
    } else if y < 1800.0 {
        let t = y - 1700.0;
        8.83 + 0.1603 * t - 0.0059285 * t * t + 0.00013336 * t.powi(3) - t.powi(4) / 1_174_000.0
    } else if y < 1860.0 {
        let t = y - 1800.0;
        13.72 - 0.332447 * t + 0.0068612 * t * t + 0.0041116 * t.powi(3) - 0.00037436 * t.powi(4) + 0.0000121272 * t.powi(5)
            - 0.0000001699 * t.powi(6)
            + 0.000000000875 * t.powi(7)
    } else if y < 1900.0 {
        let t = y - 1860.0;
        7.62 + 0.5737 * t - 0.251754 * t * t + 0.01680668 * t.powi(3) - 0.0004473624 * t.powi(4) + t.powi(5) / 233_174.0
    } else if y < 1920.0 {
        let t = y - 1900.0;
        -2.79 + 1.494119 * t - 0.0598939 * t * t + 0.0061966 * t.powi(3) - 0.000197 * t.powi(4)
    } else if y < 1941.0 {
        let t = y - 1920.0;
        21.20 + 0.84493 * t - 0.076100 * t * t + 0.0020936 * t.powi(3)
    } else if y < 1961.0 {
        let t = y - 1950.0;
        29.07 + 0.407 * t - t * t / 233.0 + t.powi(3) / 2547.0
    } else if y < 1986.0 {
        let t = y - 1975.0;
        45.45 + 1.067 * t - t * t / 260.0 - t.powi(3) / 718.0
    } else if y < 2005.0 {
        let t = y - 2000.0;
        63.86 + 0.3345 * t - 0.060374 * t * t + 0.0017275 * t.powi(3) + 0.000651814 * t.powi(4) + 0.00002373599 * t.powi(5)
    } else if y < 2050.0 {
        let t = y - 2000.0;
        62.92 + 0.32217 * t + 0.005589 * t * t
    } else {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u - 0.5628 * (2150.0 - y)
    };
    s / 86_400.0
}

/// Julian centuries of dynamical time from J2000 at a universal moment.
fn centuries(t: f64) -> f64 {
    (t + delta_t(t) - J2000) / 36_525.0
}

#[rustfmt::skip]
const SOLAR: [(f64, f64, f64); 49] = [
    (403406.0, 270.54861, 0.9287892), (195207.0, 340.19128, 35999.1376958), (119433.0, 63.91854, 35999.4089666),
    (112392.0, 331.26220, 35998.7287385), (3891.0, 317.843, 71998.20261), (2819.0, 86.631, 71998.4403),
    (1721.0, 240.052, 36000.35726), (660.0, 310.26, 71997.4812), (350.0, 247.23, 32964.4678),
    (334.0, 260.87, -19.4410), (314.0, 297.82, 445267.1117), (268.0, 343.14, 45036.8840),
    (242.0, 166.79, 3.1008), (234.0, 81.53, 22518.4434), (158.0, 3.50, -19.9739),
    (132.0, 132.75, 65928.9345), (129.0, 182.95, 9038.0293), (114.0, 162.03, 3034.7684),
    (99.0, 29.8, 33718.148), (93.0, 266.4, 3034.448), (86.0, 249.2, -2280.773),
    (78.0, 157.6, 29929.992), (72.0, 257.8, 31556.493), (68.0, 185.1, 149.588),
    (64.0, 69.9, 9037.750), (46.0, 8.0, 107997.405), (38.0, 197.1, -4444.176),
    (37.0, 250.4, 151.771), (32.0, 65.3, 67555.316), (29.0, 162.7, 31556.080),
    (28.0, 341.5, -4561.540), (27.0, 291.6, 107996.706), (27.0, 98.5, 1221.655),
    (25.0, 146.7, 62894.167), (24.0, 110.0, 31437.369), (21.0, 5.2, 14578.298),
    (21.0, 342.6, -31931.757), (20.0, 230.9, 34777.243), (18.0, 256.1, 1221.999),
    (17.0, 45.3, 62894.511), (14.0, 242.9, -4442.039), (13.0, 115.2, 107997.909),
    (13.0, 151.8, 119.066), (13.0, 285.3, 16859.071), (12.0, 53.3, -4.578),
    (10.0, 126.6, 26895.292), (10.0, 205.7, -39.127), (10.0, 85.9, 12297.536),
    (10.0, 146.1, 90073.778),
];

/// The sun's apparent longitude in degrees at a universal moment.
fn solar_longitude(t: f64) -> f64 {
    let c = centuries(t);
    if c.abs() > SERIES_CENTURIES {
        let c = (t - J2000) / 36_525.0;
        return (280.46646 + 36000.76983 * c).rem_euclid(360.0);
    }
    let sum: f64 = SOLAR.iter().map(|&(x, y, z)| x * sin_deg(y + z * c)).sum();
    let lambda = 282.7771834 + 36000.76953744 * c + 0.000005729577951308232 * sum;
    let aberration = 0.0000974 * cos_deg(177.63 + 35999.01848 * c) - 0.005575;
    let a = 124.90 - 1934.134 * c + 0.002063 * c * c;
    let b = 201.11 + 72001.5377 * c + 0.00057 * c * c;
    let nutation = -0.004778 * sin_deg(a) - 0.0003667 * sin_deg(b);
    (lambda + aberration + nutation).rem_euclid(360.0)
}

#[rustfmt::skip]
const MOON: [(f64, i32, f64, f64, f64); 24] = [
    (-0.40720, 0, 0.0, 1.0, 0.0), (0.17241, 1, 1.0, 0.0, 0.0), (0.01608, 0, 0.0, 2.0, 0.0),
    (0.01039, 0, 0.0, 0.0, 2.0), (0.00739, 1, -1.0, 1.0, 0.0), (-0.00514, 1, 1.0, 1.0, 0.0),
    (0.00208, 2, 2.0, 0.0, 0.0), (-0.00111, 0, 0.0, 1.0, -2.0), (-0.00057, 0, 0.0, 1.0, 2.0),
    (0.00056, 1, 1.0, 2.0, 0.0), (-0.00042, 0, 0.0, 3.0, 0.0), (0.00042, 1, 1.0, 0.0, 2.0),
    (0.00038, 1, 1.0, 0.0, -2.0), (-0.00024, 1, -1.0, 2.0, 0.0), (-0.00007, 0, 2.0, 1.0, 0.0),
    (0.00004, 0, 0.0, 2.0, -2.0), (0.00004, 0, 3.0, 0.0, 0.0), (0.00003, 0, 1.0, 1.0, -2.0),
    (0.00003, 0, 0.0, 2.0, 2.0), (-0.00003, 0, 1.0, 1.0, 2.0), (0.00003, 0, -1.0, 1.0, 2.0),
    (-0.00002, 0, -1.0, 1.0, -2.0), (-0.00002, 0, 1.0, 3.0, 0.0), (0.00002, 0, 0.0, 4.0, 0.0),
];

#[rustfmt::skip]
const PLANETARY: [(f64, f64, f64); 13] = [
    (251.88, 0.016321, 0.000165), (251.83, 26.651886, 0.000164), (349.42, 36.412478, 0.000126),
    (84.66, 18.206239, 0.000110), (141.74, 53.303771, 0.000062), (207.14, 2.453732, 0.000060),
    (154.84, 7.306860, 0.000056), (34.52, 27.261239, 0.000047), (207.19, 0.121824, 0.000042),
    (291.34, 1.844379, 0.000040), (161.72, 24.198154, 0.000037), (239.56, 25.513099, 0.000035),
    (331.55, 3.592518, 0.000023),
];

/// Months from R.D. 0 to the new moon of 2000-01-06.
const MOON_N0: i64 = 24_724;

/// The moment (universal time) of the nth new moon counted from R.D. 0.
fn nth_new_moon(n: i64) -> f64 {
    let k = (n - MOON_N0) as f64;
    let c = k / 1236.85;
    let mean = J2000 + 5.09766 + MEAN_SYNODIC_MONTH * 1236.85 * c;
    if c.abs() > SERIES_CENTURIES {
        return mean;
    }
    let approx = mean + 0.00015437 * c * c - 0.000000150 * c.powi(3) + 0.00000000073 * c.powi(4);
    let e = 1.0 - 0.002516 * c - 0.0000074 * c * c;
    let sa = 2.5534 + 1236.85 * 29.10535670 * c - 0.0000014 * c * c - 0.00000011 * c.powi(3);
    let la = 201.5643 + 385.81693528 * 1236.85 * c + 0.0107582 * c * c + 0.00001238 * c.powi(3) - 0.000000058 * c.powi(4);
    let ma = 160.7108 + 390.67050284 * 1236.85 * c - 0.0016118 * c * c - 0.00000227 * c.powi(3) + 0.000000011 * c.powi(4);
    let omega = 124.7746 + -1.56375588 * 1236.85 * c + 0.0020672 * c * c + 0.00000215 * c.powi(3);
    let mut correction = -0.00017 * sin_deg(omega);
    for &(v, w, x, y, z) in &MOON {
        correction += v * e.powi(w) * sin_deg(x * sa + y * la + z * ma);
    }
    let extra = 0.000325 * sin_deg(299.77 + 132.8475848 * c - 0.009173 * c * c);
    let additional: f64 = PLANETARY.iter().map(|&(i, j, l)| l * sin_deg(i + j * k)).sum();
    let tt = approx + correction + extra + additional;
    tt - delta_t(tt)
}

fn moon_index_estimate(t: f64) -> i64 {
    ((t - J2000 - 5.09766) / MEAN_SYNODIC_MONTH).floor() as i64 + MOON_N0
}

/// The first new moon at or after a moment.
fn new_moon_at_or_after(t: f64) -> f64 {
    let mut n = moon_index_estimate(t);
    for _ in 0..8 {
        if nth_new_moon(n - 1) >= t {
            n -= 1;
        } else {
            break;
        }
    }
    for _ in 0..8 {
        if nth_new_moon(n) < t {
            n += 1;
        } else {
            break;
        }
    }
    nth_new_moon(n)
}

/// The last new moon before a moment.
fn new_moon_before(t: f64) -> f64 {
    let mut n = moon_index_estimate(t);
    for _ in 0..8 {
        if nth_new_moon(n) >= t {
            n -= 1;
        } else {
            break;
        }
    }
    for _ in 0..8 {
        if nth_new_moon(n + 1) < t {
            n += 1;
        } else {
            break;
        }
    }
    nth_new_moon(n)
}

/// A moment shortly before `t` when the sun's longitude was `lambda`.
fn estimate_prior_solar_longitude(lambda: f64, t: f64) -> f64 {
    let rate = MEAN_TROPICAL_YEAR / 360.0;
    let tau = t - rate * (solar_longitude(t) - lambda).rem_euclid(360.0);
    let delta = (solar_longitude(tau) - lambda + 180.0).rem_euclid(360.0) - 180.0;
    t.min(tau - rate * delta)
}

// ---------------------------------------------------------------------------- Chinese and Korean

/// The time zone of the calendar's reckoning on a day, in days east of UTC.
fn chinese_zone(dangi: bool, t: f64) -> f64 {
    let hours = if dangi {
        if t < rd_of(1908, 4, 1) as f64 {
            3809.0 / 450.0
        } else if t < rd_of(1912, 1, 1) as f64 {
            8.5
        } else if t < rd_of(1954, 3, 21) as f64 {
            9.0
        } else if t < rd_of(1961, 8, 10) as f64 {
            8.5
        } else {
            9.0
        }
    } else if t < rd_of(1929, 1, 1) as f64 {
        1397.0 / 180.0
    } else {
        8.0
    };
    hours / 24.0
}

fn midnight(dangi: bool, date: i64) -> f64 {
    date as f64 - chinese_zone(dangi, date as f64)
}

fn local_day(dangi: bool, t: f64) -> i64 {
    (t + chinese_zone(dangi, t)).floor() as i64
}

fn winter_solstice_on_or_before(dangi: bool, date: i64) -> i64 {
    let approx = estimate_prior_solar_longitude(270.0, midnight(dangi, date + 1));
    let mut day = approx.floor() as i64 - 1;
    for _ in 0..8 {
        let l = solar_longitude(midnight(dangi, day + 1));
        if (270.0..300.0).contains(&l) {
            break;
        }
        day += 1;
    }
    day
}

fn nm_on_or_after(dangi: bool, date: i64) -> i64 {
    local_day(dangi, new_moon_at_or_after(midnight(dangi, date)))
}

fn nm_before(dangi: bool, date: i64) -> i64 {
    local_day(dangi, new_moon_before(midnight(dangi, date)))
}

fn major_term(dangi: bool, date: i64) -> i64 {
    let s = solar_longitude(midnight(dangi, date));
    (2 + (s / 30.0).floor() as i64 - 1).rem_euclid(12) + 1
}

fn no_major_term(dangi: bool, date: i64) -> bool {
    major_term(dangi, date) == major_term(dangi, nm_on_or_after(dangi, date + 1))
}

#[derive(Clone, Copy)]
struct Sui {
    m12: i64,
    leap_month: Option<i64>,
}

fn sui(dangi: bool, s1: i64) -> Sui {
    thread_local! {
        static CACHE: RefCell<HashMap<(bool, i64), Sui>> = RefCell::new(HashMap::new());
    }
    if let Some(s) = CACHE.with(|c| c.borrow().get(&(dangi, s1)).copied()) {
        return s;
    }
    let s2 = winter_solstice_on_or_before(dangi, s1 + 370);
    let m12 = nm_on_or_after(dangi, s1 + 1);
    let next_m11 = nm_before(dangi, s2 + 1);
    let leap_year = ((next_m11 - m12) as f64 / MEAN_SYNODIC_MONTH).round() as i64 == 12;
    let mut leap_month = None;
    if leap_year {
        let mut m = m12;
        for _ in 0..14 {
            if m >= next_m11 {
                break;
            }
            if no_major_term(dangi, m) {
                leap_month = Some(m);
                break;
            }
            m = nm_on_or_after(dangi, m + 1);
        }
    }
    let s = Sui { m12, leap_month };
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 4096 {
            c.clear();
        }
        c.insert((dangi, s1), s);
    });
    s
}

/// The number and leap flag of the month that starts on `m`.
fn chinese_month_of(dangi: bool, m: i64) -> MonthCode {
    let s1 = winter_solstice_on_or_before(dangi, m);
    let s = sui(dangi, s1);
    let k = ((m - s.m12) as f64 / MEAN_SYNODIC_MONTH).round() as i64;
    let shift = if s.leap_month.is_some_and(|l| l <= m) { 1 } else { 0 };
    MonthCode { n: (k - shift - 1).rem_euclid(12) + 1, leap: s.leap_month == Some(m) }
}

fn new_year_in_sui(dangi: bool, date: i64) -> i64 {
    let s1 = winter_solstice_on_or_before(dangi, date);
    let s2 = winter_solstice_on_or_before(dangi, s1 + 370);
    let m12 = nm_on_or_after(dangi, s1 + 1);
    let m13 = nm_on_or_after(dangi, m12 + 1);
    let next_m11 = nm_before(dangi, s2 + 1);
    if ((next_m11 - m12) as f64 / MEAN_SYNODIC_MONTH).round() as i64 == 12 && (no_major_term(dangi, m12) || no_major_term(dangi, m13)) {
        nm_on_or_after(dangi, m13 + 1)
    } else {
        m13
    }
}

/// A Chinese or Korean year: the first days of its months with their codes, and the day the
/// next year begins.
struct LunarYear {
    months: Vec<(i64, MonthCode)>,
    next: i64,
}

fn new_year(dangi: bool, y: i64) -> i64 {
    new_year_in_sui(dangi, rd_of(y, 7, 1))
}

fn lunar_year(dangi: bool, y: i64) -> Rc<LunarYear> {
    thread_local! {
        static CACHE: RefCell<HashMap<(bool, i64), Rc<LunarYear>>> = RefCell::new(HashMap::new());
    }
    if let Some(v) = CACHE.with(|c| c.borrow().get(&(dangi, y)).cloned()) {
        return v;
    }
    let start = new_year(dangi, y);
    let next = new_year(dangi, y + 1);
    let mut months = Vec::with_capacity(13);
    let mut m = start;
    while m < next && months.len() < 13 {
        let code = if months.is_empty() { MonthCode::plain(1) } else { chinese_month_of(dangi, m) };
        months.push((m, code));
        m = nm_on_or_after(dangi, m + 1);
    }
    let v = Rc::new(LunarYear { months, next });
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 4096 {
            c.clear();
        }
        c.insert((dangi, y), v.clone());
    });
    v
}

fn lunar_year_of(dangi: bool, date: i64) -> i64 {
    let mut y = iso_of_rd(date).year;
    if date < lunar_year(dangi, y).months[0].0 {
        y -= 1;
    } else if date >= lunar_year(dangi, y).next {
        y += 1;
    }
    y
}

fn month_len(ly: &LunarYear, m: i64) -> i64 {
    let i = (m - 1) as usize;
    let end = ly.months.get(i + 1).map(|x| x.0).unwrap_or(ly.next);
    end - ly.months[i].0
}

// ---------------------------------------------------------------------------- Umm al-Qura

/// Umm al-Qura's month lengths for AH 1300 to 1600, from ICU (`src/intl/data/umalqura.txt`
/// says where from); outside them the year is islamic-civil's, as Temporal asks.
static UMALQURA_TXT: &str = include_str!("../../intl/data/umalqura.txt");
pub const UMALQURA_FIRST: i64 = 1300;
pub const UMALQURA_LAST: i64 = 1600;

struct UmmAlQuraTable {
    /// Each year's months as bits, Muharram the highest of 12; 1 is 30 days.
    masks: Vec<u16>,
    /// The R.D. day each year begins, and after the last the day AH 1601 begins.
    starts: Vec<i64>,
}

fn umalqura() -> &'static UmmAlQuraTable {
    static T: std::sync::OnceLock<UmmAlQuraTable> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut masks = Vec::with_capacity(301);
        for line in UMALQURA_TXT.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let (y, m) = line.split_once(' ').expect("umalqura.txt: a year and its months");
            assert_eq!(y.parse::<i64>().ok(), Some(UMALQURA_FIRST + masks.len() as i64), "umalqura.txt: years in order");
            masks.push(u16::from_str_radix(m.trim(), 16).expect("umalqura.txt: months in hex") & 0xFFF);
        }
        assert_eq!(masks.len() as i64, UMALQURA_LAST - UMALQURA_FIRST + 1, "umalqura.txt: every year");
        // AH 1300 begins on islamic-civil's 1 Muharram 1300; each year where the last ends.
        let mut starts = vec![islamic_fixed(ISLAMIC_EPOCH, UMALQURA_FIRST, 1, 1)];
        for &mask in &masks {
            let len = 12 * 29 + i64::from(mask.count_ones());
            starts.push(starts.last().unwrap() + len);
        }
        UmmAlQuraTable { masks, starts }
    })
}

fn umalqura_in_table(y: i64) -> bool {
    (UMALQURA_FIRST..=UMALQURA_LAST).contains(&y)
}

fn umalqura_month_len(y: i64, m: i64) -> i64 {
    let mask = umalqura().masks[(y - UMALQURA_FIRST) as usize];
    29 + i64::from((mask >> (12 - m)) & 1)
}

fn umalqura_fixed(y: i64, m: i64, d: i64) -> i64 {
    if !umalqura_in_table(y) {
        return islamic_fixed(ISLAMIC_EPOCH, y, m, d);
    }
    umalqura().starts[(y - UMALQURA_FIRST) as usize] + (1..m).map(|k| umalqura_month_len(y, k)).sum::<i64>() + d - 1
}

fn umalqura_from(r: i64) -> (i64, i64, i64) {
    let t = umalqura();
    if r < t.starts[0] || r >= *t.starts.last().unwrap() {
        return islamic_from(ISLAMIC_EPOCH, r);
    }
    let i = t.starts.partition_point(|&s| s <= r) - 1;
    let y = UMALQURA_FIRST + i as i64;
    let mut left = r - t.starts[i];
    let mut m = 1;
    while m < 12 && left >= umalqura_month_len(y, m) {
        left -= umalqura_month_len(y, m);
        m += 1;
    }
    (y, m, left + 1)
}

/// The day Umm al-Qura's table begins and the day after it ends, as ISO dates (tests).
pub fn umalqura_table_bounds() -> (IsoDate, IsoDate) {
    let t = umalqura();
    (iso_of_rd(t.starts[0]), iso_of_rd(*t.starts.last().unwrap()))
}

// ---------------------------------------------------------------------------- the interface

/// The calendar's date of an ISO date.
pub fn from_iso(cal: &str, d: &IsoDate) -> CalDate {
    let r = rd(d);
    let (year, month, day) = match kind(cal) {
        Kind::Iso(off) => (d.year + off, d.month, d.day),
        Kind::Coptic(e, off) => {
            let (y, m, dd) = coptic_from(e, r);
            (y + off, m, dd)
        }
        Kind::Persian => persian_from(r),
        Kind::Indian => indian_from(r),
        Kind::Islamic(e) => islamic_from(e, r),
        Kind::UmmAlQura => umalqura_from(r),
        Kind::Hebrew => {
            let y = hebrew_year_of(r);
            let mut left = r - hebrew_new_year(y);
            let months = hebrew_months(y);
            let mut m = 1;
            while (m as usize) < months.len() && left >= months[m as usize - 1].0 {
                left -= months[m as usize - 1].0;
                m += 1;
            }
            return CalDate { year: y, month: m, code: months[m as usize - 1].1, day: left + 1 };
        }
        Kind::Chinese(dangi) => {
            let y = lunar_year_of(dangi, r);
            let ly = lunar_year(dangi, y);
            let i = ly.months.iter().rposition(|(s, _)| *s <= r).unwrap_or(0);
            return CalDate { year: y, month: i as i64 + 1, code: ly.months[i].1, day: r - ly.months[i].0 + 1 };
        }
    };
    CalDate { year, month, code: MonthCode::plain(month), day }
}

/// The ISO date of a calendar date (the month and day must be the calendar's).
pub fn to_iso(cal: &str, y: i64, m: i64, d: i64) -> IsoDate {
    let r = match kind(cal) {
        Kind::Iso(off) => return IsoDate::new(y - off, m, d),
        Kind::Coptic(e, off) => coptic_fixed(e, y - off, m, d),
        Kind::Persian => persian_fixed(y, m, d),
        Kind::Indian => indian_fixed(y, m, d),
        Kind::Islamic(e) => islamic_fixed(e, y, m, d),
        Kind::UmmAlQura => umalqura_fixed(y, m, d),
        Kind::Hebrew => {
            let months = hebrew_months(y);
            hebrew_new_year(y) + months.iter().take((m - 1) as usize).map(|x| x.0).sum::<i64>() + d - 1
        }
        Kind::Chinese(dangi) => lunar_year(dangi, y).months[(m - 1) as usize].0 + d - 1,
    };
    iso_of_rd(r)
}

pub fn months_in_year(cal: &str, y: i64) -> i64 {
    match kind(cal) {
        Kind::Coptic(..) => 13,
        Kind::Hebrew => {
            if hebrew_leap(y) {
                13
            } else {
                12
            }
        }
        Kind::Chinese(dangi) => lunar_year(dangi, y).months.len() as i64,
        _ => 12,
    }
}

pub fn days_in_month(cal: &str, y: i64, m: i64) -> i64 {
    match kind(cal) {
        Kind::Iso(off) => super::core::days_in_month(y - off, m),
        Kind::Coptic(_, off) => {
            if m < 13 {
                30
            } else if (y - off).rem_euclid(4) == 3 {
                6
            } else {
                5
            }
        }
        Kind::Persian => match m {
            1..=6 => 31,
            7..=11 => 30,
            _ => {
                if persian_leap(y) {
                    30
                } else {
                    29
                }
            }
        },
        Kind::Indian => indian_dim(y, m),
        Kind::UmmAlQura if umalqura_in_table(y) => umalqura_month_len(y, m),
        Kind::Islamic(_) | Kind::UmmAlQura => {
            if m % 2 == 1 || (m == 12 && islamic_leap(y)) {
                30
            } else {
                29
            }
        }
        Kind::Hebrew => hebrew_months(y).get((m - 1) as usize).map(|x| x.0).unwrap_or(29),
        Kind::Chinese(dangi) => month_len(&lunar_year(dangi, y), m),
    }
}

pub fn days_in_year(cal: &str, y: i64) -> i64 {
    match kind(cal) {
        Kind::Iso(off) => super::core::days_in_year(y - off),
        Kind::Hebrew => hebrew_new_year(y + 1) - hebrew_new_year(y),
        Kind::Chinese(dangi) => {
            let ly = lunar_year(dangi, y);
            ly.next - ly.months[0].0
        }
        _ => {
            let n = months_in_year(cal, y);
            (1..=n).map(|m| days_in_month(cal, y, m)).sum()
        }
    }
}

pub fn in_leap_year(cal: &str, y: i64) -> bool {
    match kind(cal) {
        Kind::Iso(off) => super::core::is_leap(y - off),
        Kind::Coptic(_, off) => (y - off).rem_euclid(4) == 3,
        Kind::Persian => persian_leap(y),
        Kind::Indian => super::core::is_leap(y + 78),
        Kind::UmmAlQura if umalqura_in_table(y) => days_in_year(cal, y) == 355,
        Kind::Islamic(_) | Kind::UmmAlQura => islamic_leap(y),
        Kind::Hebrew => hebrew_leap(y),
        Kind::Chinese(_) => months_in_year(cal, y) == 13,
    }
}

/// The day of the year (1 for the first).
pub fn day_of_year(cal: &str, d: &CalDate) -> i64 {
    rd(&to_iso(cal, d.year, d.month, d.day)) - rd(&to_iso(cal, d.year, 1, 1)) + 1
}

/// The code of a month of a year.
pub fn month_code(cal: &str, y: i64, m: i64) -> MonthCode {
    match kind(cal) {
        Kind::Hebrew => hebrew_months(y)[(m - 1) as usize].1,
        Kind::Chinese(dangi) => lunar_year(dangi, y).months[(m - 1) as usize].1,
        _ => MonthCode::plain(m),
    }
}

/// Whether the calendar ever has a month of this code (IsValidMonthCodeForCalendar).
pub fn code_valid(cal: &str, c: MonthCode) -> bool {
    match kind(cal) {
        Kind::Coptic(..) => !c.leap && (1..=13).contains(&c.n),
        Kind::Hebrew => (1..=12).contains(&c.n) && (!c.leap || c.n == 5),
        Kind::Chinese(_) => (1..=12).contains(&c.n),
        _ => !c.leap && (1..=12).contains(&c.n),
    }
}

/// The month of a year with this code, if the year has it.
pub fn code_month(cal: &str, y: i64, c: MonthCode) -> Option<i64> {
    match kind(cal) {
        Kind::Hebrew => hebrew_months(y).iter().position(|x| x.1 == c).map(|i| i as i64 + 1),
        Kind::Chinese(dangi) => lunar_year(dangi, y).months.iter().position(|x| x.1 == c).map(|i| i as i64 + 1),
        _ => (code_valid(cal, c)).then_some(c.n),
    }
}

/// The month a missing leap month gives way to when constraining: Adar for Adar I, the month
/// of the same number in the Chinese calendars.
pub fn code_month_constrained(cal: &str, y: i64, c: MonthCode) -> Option<i64> {
    if let Some(m) = code_month(cal, y, c) {
        return Some(m);
    }
    if !code_valid(cal, c) || !c.leap {
        return None;
    }
    let fallback = match kind(cal) {
        Kind::Hebrew => MonthCode::plain(6),
        _ => MonthCode::plain(c.n),
    };
    code_month(cal, y, fallback)
}

/// The approximate ISO year a calendar year lies in.
fn approx_iso_year(cal: &str, y: i64) -> i64 {
    match kind(cal) {
        Kind::Iso(off) => y - off,
        Kind::Coptic(e, off) => y - off + if e == COPTIC_EPOCH { 283 } else { 7 },
        Kind::Persian => y + 621,
        Kind::Indian => y + 78,
        Kind::Islamic(_) | Kind::UmmAlQura => (y as f64 * 0.970224 + 621.6) as i64,
        Kind::Hebrew => y - 3760,
        Kind::Chinese(_) => y,
    }
}

/// Whether a calendar year is near enough to Temporal's range to be worked out (a year far
/// past it is refused before any of its months are computed).
pub fn year_in_range(cal: &str, y: i64) -> bool {
    y.abs() < 1_000_000_000 && approx_iso_year(cal, y).abs() <= 275_762
}

/// The year and month `n` months after a month (n may be negative).
pub fn add_months(cal: &str, y: i64, m: i64, n: i64) -> (i64, i64) {
    match kind(cal) {
        Kind::Coptic(..) => {
            let t = y * 13 + m - 1 + n;
            (t.div_euclid(13), t.rem_euclid(13) + 1)
        }
        Kind::Hebrew => {
            let elapsed = |y: i64| (235 * y - 234).div_euclid(19);
            let t = elapsed(y) + m - 1 + n;
            let mut yy = (19 * t + 234).div_euclid(235);
            while elapsed(yy) > t {
                yy -= 1;
            }
            while elapsed(yy + 1) <= t {
                yy += 1;
            }
            (yy, t - elapsed(yy) + 1)
        }
        Kind::Chinese(dangi) => {
            let start = lunar_year(dangi, y).months[(m - 1) as usize].0;
            if n == 0 {
                return (y, m);
            }
            // The new moon near n mean months away, then the month it starts.
            let target = start as f64 + n as f64 * MEAN_SYNODIC_MONTH + 15.0;
            let target = target.clamp(-1.0e9, 1.0e9) as i64;
            let first = nm_before(dangi, target);
            let mut r = from_iso(cal, &iso_of_rd(first));
            // Step to exactly n months away (the estimate is off by at most one).
            let mut have = lunar_distance(cal, y, m, r.year, r.month);
            let mut guard = 0;
            while have != n && guard < 4 {
                let (ny, nm) = if have < n { step_month(cal, r.year, r.month, 1) } else { step_month(cal, r.year, r.month, -1) };
                r.year = ny;
                r.month = nm;
                have += if have < n { 1 } else { -1 };
                guard += 1;
            }
            (r.year, r.month)
        }
        _ => {
            let t = y * 12 + m - 1 + n;
            (t.div_euclid(12), t.rem_euclid(12) + 1)
        }
    }
}

fn step_month(cal: &str, y: i64, m: i64, d: i64) -> (i64, i64) {
    if d > 0 {
        if m < months_in_year(cal, y) {
            (y, m + 1)
        } else {
            (y + 1, 1)
        }
    } else if m > 1 {
        (y, m - 1)
    } else {
        (y - 1, months_in_year(cal, y - 1))
    }
}

/// Months from one Chinese month to another, counted by their first days.
fn lunar_distance(cal: &str, y1: i64, m1: i64, y2: i64, m2: i64) -> i64 {
    let a = rd(&to_iso(cal, y1, m1, 1));
    let b = rd(&to_iso(cal, y2, m2, 1));
    ((b - a) as f64 / MEAN_SYNODIC_MONTH).round() as i64
}

/// A month's place in a count of all months, for working out how many lie between two.
pub fn month_index(cal: &str, y: i64, m: i64) -> i64 {
    match kind(cal) {
        Kind::Coptic(..) => y * 13 + m - 1,
        Kind::Hebrew => (235 * y - 234).div_euclid(19) + m - 1,
        Kind::Chinese(_) => {
            let a = rd(&to_iso(cal, y, m, 1));
            ((a as f64 - J2000) / MEAN_SYNODIC_MONTH).round() as i64
        }
        _ => y * 12 + m - 1,
    }
}

// ---------------------------------------------------------------------------- eras

pub fn has_eras(cal: &str) -> bool {
    !matches!(cal, "iso8601" | "chinese" | "dangi")
}

/// Japanese eras from Meiji 6 (the Gregorian calendar's first year in Japan): their codes,
/// first days and the ISO year before their first year.
const JAPANESE: [(&str, (i64, i64, i64), i64); 5] = [
    ("reiwa", (2019, 5, 1), 2018),
    ("heisei", (1989, 1, 8), 1988),
    ("showa", (1926, 12, 25), 1925),
    ("taisho", (1912, 7, 30), 1911),
    ("meiji", (1873, 1, 1), 1867),
];

/// A date's era and year in the era (None for a calendar without eras).
pub fn era(cal: &str, d: &CalDate, iso: &IsoDate) -> Option<(&'static str, i64)> {
    let y = d.year;
    Some(match cal {
        "gregory" => {
            if y >= 1 {
                ("ce", y)
            } else {
                ("bce", 1 - y)
            }
        }
        "japanese" => {
            let at = (iso.year, iso.month, iso.day);
            for (name, start, before) in JAPANESE {
                if at >= start {
                    return Some((name, y - before));
                }
            }
            if y >= 1 {
                ("ce", y)
            } else {
                ("bce", 1 - y)
            }
        }
        "buddhist" => ("be", y),
        "roc" => {
            if y >= 1 {
                ("roc", y)
            } else {
                ("broc", 1 - y)
            }
        }
        "coptic" => ("am", y),
        "ethiopic" => {
            if y >= 1 {
                ("am", y)
            } else {
                ("aa", y + 5500)
            }
        }
        "ethioaa" => ("aa", y),
        "persian" => ("ap", y),
        "indian" => ("shaka", y),
        "hebrew" => ("am", y),
        "islamic-civil" | "islamic-tbla" | "islamic-umalqura" => {
            if y >= 1 {
                ("ah", y)
            } else {
                ("bh", 1 - y)
            }
        }
        _ => return None,
    })
}

/// The era an era code names in a calendar (aliases to their era).
pub fn canonical_era(cal: &str, era: &str) -> Option<&'static str> {
    Some(match (cal, era) {
        ("gregory" | "japanese", "ce" | "ad") => "ce",
        ("gregory" | "japanese", "bce" | "bc") => "bce",
        ("japanese", e) => JAPANESE.iter().find(|x| x.0 == e)?.0,
        ("buddhist", "be") => "be",
        ("roc", "roc") => "roc",
        ("roc", "broc") => "broc",
        ("coptic" | "hebrew", "am") => "am",
        ("ethiopic", "am") => "am",
        ("ethiopic" | "ethioaa", "aa") => "aa",
        ("persian", "ap") => "ap",
        ("indian", "shaka") => "shaka",
        ("islamic-civil" | "islamic-tbla" | "islamic-umalqura", "ah") => "ah",
        ("islamic-civil" | "islamic-tbla" | "islamic-umalqura", "bh") => "bh",
        _ => return None,
    })
}

/// The calendar year of a year in an era (the era canonical). Done in f64: the era year may
/// be any integral Number.
pub fn era_year_to_year(cal: &str, era: &str, ey: f64) -> f64 {
    match (cal, era) {
        (_, "bce" | "broc" | "bh") => 1.0 - ey,
        ("ethiopic", "aa") => ey - 5500.0,
        ("japanese", e) => match JAPANESE.iter().find(|x| x.0 == e) {
            Some(x) => x.2 as f64 + ey,
            None => ey,
        },
        _ => ey,
    }
}

// ---------------------------------------------------------------------------- reference dates

/// The ISO date a PlainMonthDay of this calendar keeps: the latest on or before 1972-12-31
/// whose calendar date has this month code and day, searched back to 1900; failing that the
/// first after 1972, up to 2050 (rare Chinese leap months: M09L in 2014, M11L in 2033).
pub fn month_day_reference(cal: &str, c: MonthCode, day: i64) -> Option<IsoDate> {
    let end = IsoDate::new(1972, 12, 31);
    let found = |y: i64| -> Option<IsoDate> {
        let m = code_month(cal, y, c)?;
        (day <= days_in_month(cal, y, m)).then(|| to_iso(cal, y, m, day))
    };
    let last = from_iso(cal, &end).year;
    let first = from_iso(cal, &IsoDate::new(1900, 1, 1)).year;
    let mut y = last;
    while y >= first {
        if let Some(iso) = found(y).filter(|d| *d <= end) {
            return Some(iso);
        }
        y -= 1;
    }
    let stop = from_iso(cal, &IsoDate::new(2050, 12, 31)).year;
    for y in last..=stop {
        if let Some(iso) = found(y).filter(|d| *d > end) {
            return Some(iso);
        }
    }
    None
}

/// The most days a month of this code ever has.
pub fn max_days(cal: &str, c: MonthCode) -> i64 {
    match kind(cal) {
        Kind::Iso(_) => super::core::days_in_month(1972, c.n.clamp(1, 12)),
        Kind::Coptic(..) => {
            if c.n == 13 {
                6
            } else {
                30
            }
        }
        Kind::Persian | Kind::Indian => {
            if c.n <= 6 {
                31
            } else {
                30
            }
        }
        Kind::Islamic(_) => {
            if c.n % 2 == 1 || c.n == 12 {
                30
            } else {
                29
            }
        }
        Kind::Hebrew => {
            if !c.leap && matches!(c.n, 4 | 6 | 8 | 10 | 12) {
                29
            } else {
                30
            }
        }
        Kind::UmmAlQura | Kind::Chinese(_) => 30,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cd(cal: &str, y: i64, m: i64, d: i64) -> CalDate {
        from_iso(cal, &IsoDate::new(y, m, d))
    }

    #[test]
    fn round_trips() {
        for cal in CALENDARS {
            let mut r = rd(&IsoDate::new(1890, 1, 1));
            while r < rd(&IsoDate::new(2110, 1, 1)) {
                let iso = iso_of_rd(r);
                let c = from_iso(cal, &iso);
                assert!(c.day >= 1 && c.day <= days_in_month(cal, c.year, c.month), "{cal} {iso:?} {c:?}");
                assert_eq!(to_iso(cal, c.year, c.month, c.day), iso, "{cal} {c:?}");
                assert_eq!(month_code(cal, c.year, c.month), c.code);
                r += 13;
            }
        }
    }

    /// Every day of Umm al-Qura's table round-trips, the table meets islamic-civil at both
    /// ends (1882-11-12 and 2174-11-26), and every month has 29 or 30 days.
    #[test]
    fn umalqura_table() {
        let (first, after) = umalqura_table_bounds();
        assert_eq!(first, IsoDate::new(1882, 11, 12));
        assert_eq!(after, IsoDate::new(2174, 11, 26));
        assert_eq!(from_iso("islamic-civil", &after), CalDate { year: 1601, month: 1, code: MonthCode::plain(1), day: 1 });
        let cal = "islamic-umalqura";
        let mut r = rd(&first) - 400;
        let mut days = 0;
        while r < rd(&after) + 400 {
            let iso = iso_of_rd(r);
            let c = from_iso(cal, &iso);
            assert!((1..=12).contains(&c.month) && c.day >= 1 && c.day <= days_in_month(cal, c.year, c.month), "{iso:?} {c:?}");
            assert_eq!(to_iso(cal, c.year, c.month, c.day), iso, "{c:?}");
            if (UMALQURA_FIRST..=UMALQURA_LAST).contains(&c.year) {
                days += 1;
            }
            r += 1;
        }
        assert_eq!(days, rd(&after) - rd(&first));
        for y in UMALQURA_FIRST..=UMALQURA_LAST {
            assert!((354..=355).contains(&days_in_year(cal, y)), "{y}");
            assert_eq!(in_leap_year(cal, y), days_in_year(cal, y) == 355);
        }
    }

    #[test]
    fn known_dates() {
        // Chinese New Year 2024 (Feb 10), 2023 with leap month 2 (M02L from 2023-03-22).
        assert_eq!(cd("chinese", 2024, 2, 10), CalDate { year: 2024, month: 1, code: MonthCode::plain(1), day: 1 });
        assert_eq!(cd("chinese", 2023, 3, 22).code, MonthCode { n: 2, leap: true });
        // Rosh Hashanah 5785 was 2024-10-03; 5784 was a leap year.
        assert_eq!(cd("hebrew", 2024, 10, 3), CalDate { year: 5785, month: 1, code: MonthCode::plain(1), day: 1 });
        assert!(in_leap_year("hebrew", 5784));
        // Nowruz 1403 was 2024-03-20.
        assert_eq!(cd("persian", 2024, 3, 20), CalDate { year: 1403, month: 1, code: MonthCode::plain(1), day: 1 });
        // 1 Muharram 1446 is 2024-07-08 in the civil calendar (Test262 checks its epoch at both ends).
        assert_eq!(cd("islamic-civil", 2024, 7, 8), CalDate { year: 1446, month: 1, code: MonthCode::plain(1), day: 1 });
        // Coptic new year 1741: 2024-09-11; Ethiopian 2017 the same day.
        assert_eq!(cd("coptic", 2024, 9, 11), CalDate { year: 1741, month: 1, code: MonthCode::plain(1), day: 1 });
        assert_eq!(cd("ethiopic", 2024, 9, 11).year, 2017);
        // Saka 1946 began 2024-03-21.
        assert_eq!(cd("indian", 2024, 3, 21), CalDate { year: 1946, month: 1, code: MonthCode::plain(1), day: 1 });
    }
}
