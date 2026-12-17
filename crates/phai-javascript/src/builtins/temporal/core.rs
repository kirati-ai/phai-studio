//! Temporal's shared parts (ECMA-262 Temporal, the proposal as merged): ISO dates and times
//! and their arithmetic, epoch nanoseconds, the ISO 8601 / RFC 9557 string grammar, options,
//! rounding, calendars and time zones (on the IANA data of `crate::intl::tz`).
//!
//! Every count that can grow past 2^53 (nanoseconds, time durations) is an i128, so the
//! arithmetic is exact; dates are (year, month, day) with years well inside i64.

use crate::builtins::date::{civil_from_days, days_from_civil};
use crate::builtins::intl::short;
use crate::runtime::agent::{Agent, JsResult};
use crate::runtime::gc::ObjRef;
use crate::runtime::value::Value;

pub const NS_PER_DAY: i128 = 86_400_000_000_000;
/// nsMaxInstant: 10^8 days on either side of the epoch.
pub const NS_MAX_INSTANT: i128 = 8_640_000_000_000_000_000_000;
/// The largest time duration: 2^53 seconds, exclusive.
pub const MAX_TIME_DURATION: i128 = 9_007_199_254_740_992 * 1_000_000_000 - 1;

// ---------------------------------------------------------------------------- ISO dates

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct IsoDate {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Time {
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub ms: i64,
    pub us: i64,
    pub ns: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct DateTime {
    pub date: IsoDate,
    pub time: Time,
}

pub fn is_leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub fn days_in_year(y: i64) -> i64 {
    if is_leap(y) {
        366
    } else {
        365
    }
}

pub fn is_valid_date(y: i64, m: i64, d: i64) -> bool {
    (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)
}

impl IsoDate {
    pub fn new(year: i64, month: i64, day: i64) -> IsoDate {
        IsoDate { year, month, day }
    }
    /// Days from 1970-01-01.
    pub fn epoch_days(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }
    pub fn from_epoch_days(d: i64) -> IsoDate {
        let (y, m, dd) = civil_from_days(d);
        IsoDate { year: y, month: m, day: dd }
    }
    /// 1 Monday ... 7 Sunday.
    pub fn day_of_week(&self) -> i64 {
        (self.epoch_days() + 3).rem_euclid(7) + 1
    }
    pub fn day_of_year(&self) -> i64 {
        self.epoch_days() - days_from_civil(self.year, 1, 1) + 1
    }
    /// ISO week number and week-year (ISO 8601: weeks start on Monday, week 1 holds 4 January).
    pub fn week_of_year(&self) -> (i64, i64) {
        let doy = self.day_of_year();
        let dow = self.day_of_week();
        let w = (doy - dow + 10).div_euclid(7);
        if w < 1 {
            let py = self.year - 1;
            let dec31 = IsoDate::new(py, 12, 31);
            return (dec31.week_of_year().0, py);
        }
        let weeks_in_year = |y: i64| {
            let jan1 = IsoDate::new(y, 1, 1).day_of_week();
            if jan1 == 4 || (jan1 == 3 && is_leap(y)) {
                53
            } else {
                52
            }
        };
        if w > weeks_in_year(self.year) {
            return (1, self.year + 1);
        }
        (w, self.year)
    }
}

/// BalanceISODate: a year, any month and any day, made a real date.
pub fn balance_date(y: i64, m: i64, d: i64) -> IsoDate {
    let y = y + (m - 1).div_euclid(12);
    let m = (m - 1).rem_euclid(12) + 1;
    IsoDate::from_epoch_days(days_from_civil(y, m, 1) + d - 1)
}

/// BalanceISOYearMonth.
pub fn balance_year_month(y: i64, m: i64) -> (i64, i64) {
    (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1)
}

pub fn is_valid_time(t: &Time) -> bool {
    (0..24).contains(&t.hour)
        && (0..60).contains(&t.minute)
        && (0..60).contains(&t.second)
        && (0..1000).contains(&t.ms)
        && (0..1000).contains(&t.us)
        && (0..1000).contains(&t.ns)
}

impl Time {
    pub fn total_ns(&self) -> i128 {
        ((((self.hour as i128 * 60 + self.minute as i128) * 60 + self.second as i128) * 1000 + self.ms as i128) * 1000
            + self.us as i128)
            * 1000
            + self.ns as i128
    }
    /// BalanceTime on a count of nanoseconds: (days carried, the time of day).
    pub fn from_ns(ns: i128) -> (i64, Time) {
        let days = ns.div_euclid(NS_PER_DAY);
        let mut r = ns.rem_euclid(NS_PER_DAY);
        let n = (r % 1000) as i64;
        r /= 1000;
        let us = (r % 1000) as i64;
        r /= 1000;
        let ms = (r % 1000) as i64;
        r /= 1000;
        let s = (r % 60) as i64;
        r /= 60;
        let mi = (r % 60) as i64;
        r /= 60;
        (days as i64, Time { hour: r as i64, minute: mi, second: s, ms, us, ns: n })
    }
}

/// The nanoseconds of a date-time read as UTC.
pub fn utc_ns(dt: &DateTime) -> i128 {
    dt.date.epoch_days() as i128 * NS_PER_DAY + dt.time.total_ns()
}

pub fn from_utc_ns(ns: i128) -> DateTime {
    let (days, time) = Time::from_ns(ns);
    DateTime { date: IsoDate::from_epoch_days(days), time }
}

/// ISODateTimeWithinLimits: within a day of the instants' range.
pub fn datetime_within_limits(dt: &DateTime) -> bool {
    if dt.date.year.abs() > 300_000 {
        return false;
    }
    let ns = utc_ns(dt);
    ns > -NS_MAX_INSTANT - NS_PER_DAY && ns < NS_MAX_INSTANT + NS_PER_DAY
}

/// ISODateWithinLimits: the date at noon within the limits.
pub fn date_within_limits(d: &IsoDate) -> bool {
    datetime_within_limits(&DateTime { date: *d, time: Time { hour: 12, ..Default::default() } })
}

pub fn is_valid_epoch_ns(ns: i128) -> bool {
    (-NS_MAX_INSTANT..=NS_MAX_INSTANT).contains(&ns)
}

// ---------------------------------------------------------------------------- numbers

/// ToIntegerWithTruncation.
pub fn to_integer_with_truncation(agent: &mut Agent, v: Value, what: &str) -> JsResult<f64> {
    let n = agent.to_number(v)?;
    if !n.is_finite() {
        return Err(agent.range_error(&format!("{what} must be a finite number")));
    }
    Ok(n.trunc() + 0.0)
}

/// ToPositiveIntegerWithTruncation.
pub fn to_positive_integer(agent: &mut Agent, v: Value, what: &str) -> JsResult<f64> {
    let n = to_integer_with_truncation(agent, v, what)?;
    if n <= 0.0 {
        return Err(agent.range_error(&format!("{what} must be a positive integer")));
    }
    Ok(n)
}

/// ToIntegerIfIntegral.
pub fn to_integer_if_integral(agent: &mut Agent, v: Value, what: &str) -> JsResult<f64> {
    let n = agent.to_number(v)?;
    if !n.is_finite() || n.trunc() != n {
        return Err(agent.range_error(&format!("{what} must be an integer")));
    }
    Ok(n + 0.0)
}

// ---------------------------------------------------------------------------- the string grammar

/// What a string was parsed as.
#[derive(Clone, Debug, Default)]
pub struct Parsed {
    pub date: Option<IsoDate>,
    /// The date had no day (a year-month) or no year (a month-day).
    pub no_day: bool,
    pub no_year: bool,
    pub time: Option<Time>,
    pub z: bool,
    /// The UTC offset written after the time: nanoseconds, and whether it had sub-minute parts.
    pub offset: Option<(i128, bool)>,
    /// The bracketed time zone: a name or an offset, as written.
    pub tz: Option<String>,
    pub calendar: Option<String>,
}

struct Cursor<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn peek_at(&self, k: usize) -> Option<u8> {
        self.s.get(self.i + k).copied()
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn digits(&mut self, n: usize) -> Option<i64> {
        if self.i + n > self.s.len() {
            return None;
        }
        let mut v = 0i64;
        for k in 0..n {
            let c = self.s[self.i + k];
            if !c.is_ascii_digit() {
                return None;
            }
            v = v * 10 + (c - b'0') as i64;
        }
        self.i += n;
        Some(v)
    }
    fn digit_count(&self) -> usize {
        self.s[self.i..].iter().take_while(|c| c.is_ascii_digit()).count()
    }
    fn done(&self) -> bool {
        self.i >= self.s.len()
    }
}

fn parse_year(c: &mut Cursor) -> Option<i64> {
    match c.peek()? {
        b'+' | b'-' => {
            let neg = c.peek() == Some(b'-');
            c.i += 1;
            let y = c.digits(6)?;
            if neg && y == 0 {
                return None;
            }
            Some(if neg { -y } else { y })
        }
        _ => c.digits(4),
    }
}

/// Year, month and day: YYYY-MM-DD or YYYYMMDD.
fn parse_date(c: &mut Cursor) -> Option<IsoDate> {
    let y = parse_year(c)?;
    let ext = c.eat(b'-');
    let m = c.digits(2)?;
    if ext && !c.eat(b'-') {
        return None;
    }
    let d = c.digits(2)?;
    if !is_valid_date(y, m, d) {
        return None;
    }
    Some(IsoDate::new(y, m, d))
}

/// A fraction of a second, 1 to 9 digits after "." or ",": nanoseconds.
fn parse_fraction(c: &mut Cursor) -> Option<Option<i64>> {
    if c.peek() != Some(b'.') && c.peek() != Some(b',') {
        return Some(None);
    }
    c.i += 1;
    let n = c.digit_count();
    if n == 0 || n > 9 {
        return None;
    }
    let mut v = c.digits(n)?;
    for _ in n..9 {
        v *= 10;
    }
    Some(Some(v))
}

/// HH[:MM[:SS[.fff]]] or HH[MM[SS[.fff]]].
fn parse_time(c: &mut Cursor) -> Option<Time> {
    let h = c.digits(2)?;
    if h > 23 {
        return None;
    }
    let mut t = Time { hour: h, ..Default::default() };
    let ext = c.peek() == Some(b':');
    let at_minutes = if ext { c.peek_at(1).is_some_and(|x| x.is_ascii_digit()) } else { c.peek().is_some_and(|x| x.is_ascii_digit()) };
    if !at_minutes {
        return Some(t);
    }
    if ext {
        c.i += 1;
    }
    t.minute = c.digits(2)?;
    if t.minute > 59 {
        return None;
    }
    let more = if ext { c.peek() == Some(b':') } else { c.peek().is_some_and(|x| x.is_ascii_digit()) };
    if !more {
        return Some(t);
    }
    if ext {
        c.i += 1;
    }
    let s = c.digits(2)?;
    if s > 60 {
        return None;
    }
    t.second = s.min(59);
    if let Some(f) = parse_fraction(c)? {
        t.ms = f / 1_000_000;
        t.us = f / 1000 % 1000;
        t.ns = f % 1000;
    }
    Some(t)
}

/// ±HH[:MM[:SS[.fff]]] (or without the colons): nanoseconds and whether below a minute.
fn parse_offset(c: &mut Cursor) -> Option<(i128, bool)> {
    let sign: i128 = match c.peek()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    c.i += 1;
    let h = c.digits(2)?;
    if h > 23 {
        return None;
    }
    let mut ns = h as i128 * 3_600_000_000_000;
    let ext = c.peek() == Some(b':');
    let has_min = if ext { c.peek_at(1).is_some_and(|x| x.is_ascii_digit()) } else { c.peek().is_some_and(|x| x.is_ascii_digit()) };
    let mut sub = false;
    if has_min {
        if ext {
            c.i += 1;
        }
        let m = c.digits(2)?;
        if m > 59 {
            return None;
        }
        ns += m as i128 * 60_000_000_000;
        let has_sec = if ext { c.peek() == Some(b':') } else { c.peek().is_some_and(|x| x.is_ascii_digit()) };
        if has_sec {
            if ext {
                c.i += 1;
            }
            let s = c.digits(2)?;
            if s > 59 {
                return None;
            }
            ns += s as i128 * 1_000_000_000;
            sub = true;
            if let Some(f) = parse_fraction(c)? {
                ns += f as i128;
            }
        }
    }
    Some((sign * ns, sub))
}

/// An offset time zone identifier: ±HH:MM or ±HHMM (minute precision): minutes.
pub fn parse_offset_identifier(s: &str) -> Option<i64> {
    let mut c = Cursor { s: s.as_bytes(), i: 0 };
    let (ns, sub) = parse_offset(&mut c)?;
    if sub || !c.done() {
        return None;
    }
    Some((ns / 60_000_000_000) as i64)
}

/// A UTC offset string with optional sub-minute parts (an "offset" field): nanoseconds.
pub fn parse_offset_string(s: &str) -> Option<i128> {
    let mut c = Cursor { s: s.as_bytes(), i: 0 };
    let (ns, _) = parse_offset(&mut c)?;
    c.done().then_some(ns)
}

fn is_tz_name_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+' | b'/')
}

/// The bracketed annotations: a time zone first, then key=value pairs. Err on a critical
/// unknown key or a bad form.
fn parse_annotations(c: &mut Cursor, p: &mut Parsed) -> Option<()> {
    let mut first = true;
    let mut cal_count = 0;
    let mut cal_critical = false;
    while c.eat(b'[') {
        let critical = c.eat(b'!');
        let start = c.i;
        while c.peek().is_some_and(|b| b != b']') {
            c.i += 1;
        }
        if c.done() {
            return None;
        }
        let body = std::str::from_utf8(&c.s[start..c.i]).ok()?;
        c.i += 1;
        if let Some((k, v)) = body.split_once('=') {
            let kb = k.as_bytes();
            if kb.is_empty()
                || !(kb[0].is_ascii_lowercase() || kb[0] == b'_')
                || !kb.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
            {
                return None;
            }
            let ok_value = !v.is_empty()
                && v.split('-').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()));
            if !ok_value {
                return None;
            }
            if k == "u-ca" {
                cal_count += 1;
                cal_critical |= critical;
                if p.calendar.is_none() {
                    p.calendar = Some(v.to_string());
                }
            } else if critical {
                return None;
            }
        } else {
            if !first || body.is_empty() {
                return None;
            }
            let b = body.as_bytes();
            if b[0] == b'+' || b[0] == b'-' {
                parse_offset_identifier(body)?;
            } else if !b.iter().all(|x| is_tz_name_char(*x)) || !(b[0].is_ascii_alphabetic() || b[0] == b'.' || b[0] == b'_') {
                return None;
            }
            p.tz = Some(body.to_string());
        }
        first = false;
    }
    if cal_count > 1 && cal_critical {
        return None;
    }
    Some(())
}

/// What a string is to be read as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// PlainDate, PlainDateTime, a relativeTo: a date with an optional time.
    DateTime,
    Time,
    YearMonth,
    MonthDay,
    Instant,
    Zoned,
}

/// Parses an ISO 8601 / RFC 9557 string as `kind` asks; None when it is not one.
pub fn parse_iso(s: &str, kind: Kind) -> Option<Parsed> {
    if !s.is_ascii() || s.len() > 512 {
        return None;
    }
    let bytes = s.as_bytes();
    // A date with a time and the rest.
    let full = |c: &mut Cursor| -> Option<Parsed> {
        let mut p = Parsed { date: Some(parse_date(c)?), ..Default::default() };
        if matches!(c.peek(), Some(b'T' | b't' | b' ')) {
            c.i += 1;
            p.time = Some(parse_time(c)?);
        }
        if matches!(c.peek(), Some(b'Z' | b'z')) {
            if p.time.is_none() {
                return None;
            }
            c.i += 1;
            p.z = true;
        } else if matches!(c.peek(), Some(b'+' | b'-')) {
            if p.time.is_none() {
                return None;
            }
            p.offset = Some(parse_offset(c)?);
        }
        parse_annotations(c, &mut p)?;
        c.done().then_some(p)
    };
    let mut c = Cursor { s: bytes, i: 0 };
    let parsed = full(&mut c);
    match kind {
        Kind::DateTime => {
            let p = parsed?;
            (!p.z).then_some(p)
        }
        Kind::Instant => {
            let p = parsed?;
            (p.z || p.offset.is_some()).then_some(p)
        }
        Kind::Zoned => {
            let p = parsed?;
            p.tz.is_some().then_some(p)
        }
        Kind::YearMonth => {
            if let Some(p) = parsed {
                return (!p.z).then_some(p);
            }
            let mut c = Cursor { s: bytes, i: 0 };
            let y = parse_year(&mut c)?;
            c.eat(b'-');
            let m = c.digits(2)?;
            if !(1..=12).contains(&m) {
                return None;
            }
            let mut p = Parsed { date: Some(IsoDate::new(y, m, 1)), no_day: true, ..Default::default() };
            parse_annotations(&mut c, &mut p)?;
            if p.tz.is_some() && false {
                return None;
            }
            c.done().then_some(p)
        }
        Kind::MonthDay => {
            if let Some(p) = parsed {
                return (!p.z).then_some(p);
            }
            let mut c = Cursor { s: bytes, i: 0 };
            if c.eat(b'-') && !c.eat(b'-') {
                return None;
            }
            let m = c.digits(2)?;
            c.eat(b'-');
            let d = c.digits(2)?;
            if !is_valid_date(1972, m, d) {
                return None;
            }
            let mut p = Parsed { date: Some(IsoDate::new(1972, m, d)), no_year: true, ..Default::default() };
            parse_annotations(&mut c, &mut p)?;
            c.done().then_some(p)
        }
        Kind::Time => {
            if let Some(p) = parsed {
                return (p.time.is_some() && !p.z).then_some(p);
            }
            let mut c = Cursor { s: bytes, i: 0 };
            let designated = c.eat(b'T') || c.eat(b't');
            let t = parse_time(&mut c)?;
            let mut p = Parsed { time: Some(t), ..Default::default() };
            if matches!(c.peek(), Some(b'Z' | b'z')) {
                return None;
            }
            if matches!(c.peek(), Some(b'+' | b'-')) {
                p.offset = Some(parse_offset(&mut c)?);
            }
            parse_annotations(&mut c, &mut p)?;
            if !c.done() {
                return None;
            }
            if !designated {
                // A time without "T" must not read as a month-day or a year-month as well.
                let body_end = s.find('[').unwrap_or(s.len());
                let body = &s[..body_end];
                if parse_iso_plain(body, Kind::MonthDay) || parse_iso_plain(body, Kind::YearMonth) {
                    return None;
                }
            }
            Some(p)
        }
    }
}

/// Whether `s` alone (no annotations) is a month-day or year-month in the short forms.
fn parse_iso_plain(s: &str, kind: Kind) -> bool {
    let mut c = Cursor { s: s.as_bytes(), i: 0 };
    match kind {
        Kind::MonthDay => {
            if c.eat(b'-') && !c.eat(b'-') {
                return false;
            }
            let (Some(m), _) = (c.digits(2), ()) else { return false };
            c.eat(b'-');
            let Some(d) = c.digits(2) else { return false };
            c.done() && is_valid_date(1972, m, d)
        }
        _ => {
            let Some(_) = parse_year(&mut c) else { return false };
            c.eat(b'-');
            let Some(m) = c.digits(2) else { return false };
            c.done() && (1..=12).contains(&m)
        }
    }
}

// ---------------------------------------------------------------------------- durations in strings

/// An ISO 8601 duration ("P1Y2M3W4DT5H6M7.008S", "-PT1H"): the ten fields, each an integer
/// (a fraction on the last time unit spread over the smaller ones). None when it is not one.
pub fn parse_duration(s: &str) -> Option<[f64; 10]> {
    if !s.is_ascii() || s.len() > 512 {
        return None;
    }
    let b = s.as_bytes();
    let mut i = 0;
    let mut sign = 1.0;
    if b.first() == Some(&b'+') || b.first() == Some(&b'-') {
        if b[0] == b'-' {
            sign = -1.0;
        }
        i = 1;
    }
    if !matches!(b.get(i), Some(b'P' | b'p')) {
        return None;
    }
    i += 1;
    let mut out = [0.0f64; 10];
    let mut in_time = false;
    let mut any = false;
    let mut last_date = -1i32;
    let mut last_time = -1i32;
    let mut fraction_seen = false;
    let mut time_any = false;
    while i < b.len() {
        if matches!(b[i], b'T' | b't') {
            if in_time {
                return None;
            }
            in_time = true;
            i += 1;
            continue;
        }
        if fraction_seen {
            return None;
        }
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        let whole: f64 = s[start..i].parse().ok()?;
        let mut frac: Option<(i128, usize)> = None;
        if i < b.len() && (b[i] == b'.' || b[i] == b',') {
            i += 1;
            let fs = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let n = i - fs;
            if n == 0 || n > 9 {
                return None;
            }
            frac = Some((s[fs..i].parse().ok()?, n));
        }
        let unit = (*b.get(i)?).to_ascii_uppercase();
        i += 1;
        let idx: i32 = match (in_time, unit) {
            (false, b'Y') => 0,
            (false, b'M') => 1,
            (false, b'W') => 2,
            (false, b'D') => 3,
            (true, b'H') => 4,
            (true, b'M') => 5,
            (true, b'S') => 6,
            _ => return None,
        };
        if in_time {
            if idx <= last_time {
                return None;
            }
            last_time = idx;
            time_any = true;
        } else {
            if idx <= last_date {
                return None;
            }
            last_date = idx;
        }
        if frac.is_some() && !in_time {
            return None;
        }
        out[idx as usize] = whole;
        if let Some((f, n)) = frac {
            fraction_seen = true;
            // The fraction of an hour, minute or second in nanoseconds of that unit.
            let unit_ns: i128 = match idx {
                4 => 3_600_000_000_000,
                5 => 60_000_000_000,
                _ => 1_000_000_000,
            };
            let mut ns = f * unit_ns;
            for _ in 0..n {
                ns /= 10;
            }
            // Spread over the smaller units as whole numbers.
            let mut rest = ns;
            let mut fields = [0i128; 6]; // minutes, seconds, ms, us, ns (indices 5..10)
            let units: [(usize, i128); 5] =
                [(5, 60_000_000_000), (6, 1_000_000_000), (7, 1_000_000), (8, 1_000), (9, 1)];
            for (k, u) in units {
                if k as i32 <= idx {
                    continue;
                }
                fields[k - 5] = rest / u;
                rest %= u;
            }
            for k in (idx as usize + 1)..10 {
                out[k] = fields[k - 5] as f64;
            }
        }
        any = true;
    }
    if !any || (in_time && !time_any) {
        return None;
    }
    for v in out.iter_mut() {
        *v = *v * sign + 0.0;
    }
    Some(out)
}

// ---------------------------------------------------------------------------- units and options

pub const UNITS: [&str; 10] =
    ["year", "month", "week", "day", "hour", "minute", "second", "millisecond", "microsecond", "nanosecond"];

/// A unit: 0 year ... 9 nanosecond.
pub type Unit = usize;
pub const YEAR: Unit = 0;
pub const MONTH: Unit = 1;
pub const WEEK: Unit = 2;
pub const DAY: Unit = 3;
pub const HOUR: Unit = 4;
pub const NANOSECOND: Unit = 9;

/// Nanoseconds in a time unit (a day as 24 hours).
pub fn unit_ns(u: Unit) -> i128 {
    match u {
        3 => NS_PER_DAY,
        4 => 3_600_000_000_000,
        5 => 60_000_000_000,
        6 => 1_000_000_000,
        7 => 1_000_000,
        8 => 1_000,
        _ => 1,
    }
}

pub fn unit_from(s: &str) -> Option<Unit> {
    UNITS.iter().position(|u| *u == s || format!("{u}s") == s)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitGroup {
    Date,
    Time,
    DateTime,
}

/// A unit option's value: None when absent, Some(None) for "auto".
pub type UnitValue = Option<Option<Unit>>;

/// GetTemporalUnitValuedOption: reads `key` (Get, ToString), plural forms and "auto" allowed;
/// RangeError for anything else.
pub fn get_unit_option(agent: &mut Agent, o: ObjRef, key: &str) -> JsResult<UnitValue> {
    let k = agent.heap.key(key);
    let v = agent.get_prop(o, k)?;
    if v.is_undefined() {
        return Ok(None);
    }
    let s = agent.to_string(v)?;
    let s = agent.heap.to_rust_string(s);
    if s == "auto" {
        return Ok(Some(None));
    }
    match unit_from(&s) {
        Some(u) => Ok(Some(Some(u))),
        None => Err(agent.range_error(&format!("{} is not a valid value for {key}", short(&s)))),
    }
}

/// ValidateTemporalUnitValue: the unit is in the group; "auto" only when `auto_ok`, day
/// beside time units when `extra_day_ok`.
pub fn check_unit_group(
    agent: &mut Agent,
    key: &str,
    v: UnitValue,
    group: UnitGroup,
    auto_ok: bool,
    extra_day_ok: bool,
) -> JsResult<()> {
    if v == Some(None) && !auto_ok {
        return Err(agent.range_error(&format!("auto is not allowed for {key}")));
    }
    if let Some(Some(u)) = v {
        let ok = match group {
            UnitGroup::Date => u <= DAY,
            UnitGroup::Time => u >= HOUR || (extra_day_ok && u == DAY),
            UnitGroup::DateTime => true,
        };
        if !ok {
            return Err(agent.range_error(&format!("{} is not allowed for {key}", UNITS[u])));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoundingMode {
    Ceil,
    Floor,
    Expand,
    Trunc,
    HalfCeil,
    HalfFloor,
    HalfExpand,
    HalfTrunc,
    HalfEven,
}

pub fn get_rounding_mode(agent: &mut Agent, o: ObjRef, default: RoundingMode) -> JsResult<RoundingMode> {
    let all = ["ceil", "floor", "expand", "trunc", "halfCeil", "halfFloor", "halfExpand", "halfTrunc", "halfEven"];
    let s = crate::builtins::intl::get_string_option(agent, o, "roundingMode", &all, None)?;
    Ok(match s.as_deref() {
        None => default,
        Some("ceil") => RoundingMode::Ceil,
        Some("floor") => RoundingMode::Floor,
        Some("expand") => RoundingMode::Expand,
        Some("trunc") => RoundingMode::Trunc,
        Some("halfCeil") => RoundingMode::HalfCeil,
        Some("halfFloor") => RoundingMode::HalfFloor,
        Some("halfTrunc") => RoundingMode::HalfTrunc,
        Some("halfEven") => RoundingMode::HalfEven,
        _ => RoundingMode::HalfExpand,
    })
}

impl RoundingMode {
    pub fn negate(self) -> RoundingMode {
        match self {
            RoundingMode::Ceil => RoundingMode::Floor,
            RoundingMode::Floor => RoundingMode::Ceil,
            RoundingMode::HalfCeil => RoundingMode::HalfFloor,
            RoundingMode::HalfFloor => RoundingMode::HalfCeil,
            m => m,
        }
    }
}

/// GetRoundingIncrementOption: 1 when absent; 1 to 10^9.
pub fn get_rounding_increment(agent: &mut Agent, o: ObjRef) -> JsResult<i128> {
    let k = agent.heap.key("roundingIncrement");
    let v = agent.get_prop(o, k)?;
    if v.is_undefined() {
        return Ok(1);
    }
    let n = to_integer_with_truncation(agent, v, "roundingIncrement")?;
    if !(1.0..=1e9).contains(&n) {
        return Err(agent.range_error("roundingIncrement must be from 1 to 1e9"));
    }
    Ok(n as i128)
}

/// ValidateTemporalRoundingIncrement: the increment divides `dividend` (and is below it when
/// `inclusive` is false).
pub fn validate_increment(agent: &mut Agent, inc: i128, dividend: i128, inclusive: bool) -> JsResult<()> {
    let max = if inclusive { dividend } else { dividend - 1 };
    if inc > max || dividend % inc != 0 {
        return Err(agent.range_error(&format!("roundingIncrement {inc} does not divide {dividend}")));
    }
    Ok(())
}

/// The maximum increment of a unit, as the spec's MaximumTemporalDurationRoundingIncrement:
/// None for date units (no limit).
pub fn max_increment(u: Unit) -> Option<i128> {
    match u {
        0..=3 => None,
        4 => Some(24),
        5 | 6 => Some(60),
        _ => Some(1000),
    }
}

/// RoundNumberToIncrement on an exact count: `x` rounded to a multiple of `inc`.
pub fn round_to_increment(x: i128, inc: i128, mode: RoundingMode) -> i128 {
    round_inc(x, inc, mode, x < 0)
}

/// RoundNumberToIncrementAsIfPositive (instants before 1970 round as later ones do).
pub fn round_as_if_positive(x: i128, inc: i128, mode: RoundingMode) -> i128 {
    round_inc(x, inc, mode, false)
}

fn round_inc(x: i128, inc: i128, mode: RoundingMode, neg: bool) -> i128 {
    let q = x.div_euclid(inc);
    let r = x.rem_euclid(inc);
    if r == 0 {
        return x;
    }
    // x lies between q*inc (below) and (q+1)*inc (above).
    let below = q * inc;
    let above = below + inc;
    let twice = 2 * r;
    let up = match mode {
        RoundingMode::Ceil => true,
        RoundingMode::Floor => false,
        RoundingMode::Expand => !neg,
        RoundingMode::Trunc => neg,
        _ => {
            if twice > inc {
                true
            } else if twice < inc {
                false
            } else {
                match mode {
                    RoundingMode::HalfCeil => true,
                    RoundingMode::HalfFloor => false,
                    RoundingMode::HalfExpand => !neg,
                    RoundingMode::HalfTrunc => neg,
                    _ => q.rem_euclid(2) != 0,
                }
            }
        }
    };
    if up {
        above
    } else {
        below
    }
}

/// GetTemporalFractionalSecondDigitsOption: None for "auto", else 0 to 9.
pub fn get_fractional_digits(agent: &mut Agent, o: ObjRef) -> JsResult<Option<u32>> {
    let k = agent.heap.key("fractionalSecondDigits");
    let v = agent.get_prop(o, k)?;
    match v {
        Value::Undefined => Ok(None),
        Value::Number(n) => {
            if !n.is_finite() {
                return Err(agent.range_error("fractionalSecondDigits must be 0 to 9 or 'auto'"));
            }
            let d = n.floor();
            if !(0.0..=9.0).contains(&d) {
                return Err(agent.range_error("fractionalSecondDigits must be 0 to 9 or 'auto'"));
            }
            Ok(Some(d as u32))
        }
        _ => {
            let s = agent.to_string(v)?;
            let s = agent.heap.to_rust_string(s);
            if s != "auto" {
                return Err(agent.range_error("fractionalSecondDigits must be 0 to 9 or 'auto'"));
            }
            Ok(None)
        }
    }
}

/// ToSecondsStringPrecisionRecord: (digits: None for auto, the unit, the increment).
pub fn seconds_precision(
    agent: &mut Agent,
    smallest: Option<Unit>,
    digits: Option<u32>,
) -> JsResult<(Option<u32>, Unit, i128)> {
    match smallest {
        Some(4) => Err(agent.range_error("smallestUnit hour is not allowed here")),
        Some(5) => Ok((Some(99), 5, 1)), // minute: no seconds shown
        Some(6) => Ok((Some(0), 6, 1)),
        Some(7) => Ok((Some(3), 7, 1)),
        Some(8) => Ok((Some(6), 8, 1)),
        Some(9) => Ok((Some(9), 9, 1)),
        Some(u) => Err(agent.range_error(&format!("smallestUnit {} is not allowed here", UNITS[u]))),
        None => match digits {
            None => Ok((None, 9, 1)),
            Some(0) => Ok((Some(0), 6, 1)),
            Some(d) if d <= 3 => Ok((Some(d), 7, 10i128.pow(3 - d))),
            Some(d) if d <= 6 => Ok((Some(d), 8, 10i128.pow(6 - d))),
            Some(d) => Ok((Some(d), 9, 10i128.pow(9 - d))),
        },
    }
}

/// GetTemporalOverflowOption: true for "reject".
pub fn get_overflow(agent: &mut Agent, o: ObjRef) -> JsResult<bool> {
    let s = crate::builtins::intl::get_string_option(agent, o, "overflow", &["constrain", "reject"], Some("constrain"))?;
    Ok(s.as_deref() == Some("reject"))
}

/// GetOptionsObject.
pub fn options_object(agent: &mut Agent, v: Value) -> JsResult<ObjRef> {
    crate::builtins::intl::get_options_object(agent, v)
}

// ---------------------------------------------------------------------------- formatting

pub fn format_year(y: i64) -> String {
    if (0..=9999).contains(&y) {
        format!("{y:04}")
    } else if y < 0 {
        format!("-{:06}", -y)
    } else {
        format!("+{y:06}")
    }
}

pub fn format_date(d: &IsoDate) -> String {
    format!("{}-{:02}-{:02}", format_year(d.year), d.month, d.day)
}

/// The fraction of a second: digits None ("auto": no trailing zeros), Some(n) exactly n.
pub fn format_fraction(sub_ns: i64, digits: Option<u32>) -> String {
    match digits {
        Some(0) | Some(99) => String::new(),
        Some(n) => {
            let s = format!("{sub_ns:09}");
            format!(".{}", &s[..n as usize])
        }
        None => {
            if sub_ns == 0 {
                return String::new();
            }
            let s = format!("{sub_ns:09}");
            format!(".{}", s.trim_end_matches('0'))
        }
    }
}

/// HH:MM[:SS[.fff]] (digits Some(99): no seconds).
pub fn format_time(t: &Time, digits: Option<u32>) -> String {
    if digits == Some(99) {
        return format!("{:02}:{:02}", t.hour, t.minute);
    }
    let sub = t.ms * 1_000_000 + t.us * 1000 + t.ns;
    format!("{:02}:{:02}:{:02}{}", t.hour, t.minute, t.second, format_fraction(sub, digits))
}

/// ±HH:MM, with seconds and their fraction when there are some.
pub fn format_offset_ns(ns: i128) -> String {
    let sign = if ns < 0 { '-' } else { '+' };
    let a = ns.abs();
    let h = a / 3_600_000_000_000;
    let m = a / 60_000_000_000 % 60;
    let s = a / 1_000_000_000 % 60;
    let sub = (a % 1_000_000_000) as i64;
    if s == 0 && sub == 0 {
        format!("{sign}{h:02}:{m:02}")
    } else {
        format!("{sign}{h:02}:{m:02}:{s:02}{}", format_fraction(sub, None))
    }
}

/// ±HH:MM rounded to the minute (FormatDateTimeUTCOffsetRounded).
pub fn format_offset_rounded(ns: i128) -> String {
    let r = round_to_increment(ns, 60_000_000_000, RoundingMode::HalfExpand);
    format_offset_ns(r)
}

// ---------------------------------------------------------------------------- calendars

/// The calendars Temporal knows here: ISO 8601, and the Gregorian and Buddhist calendars
/// (the same months and days, their own eras and years).
pub const CALENDARS: [&str; 3] = ["iso8601", "gregory", "buddhist"];

/// CanonicalizeCalendar: the identifier in lower case, if it is one this engine has.
pub fn canonical_calendar(id: &str) -> Option<&'static str> {
    let l = id.to_ascii_lowercase();
    CALENDARS.iter().copied().find(|c| *c == l)
}

/// The calendar's era and year in the era for an ISO year (None for iso8601).
pub fn calendar_era(cal: &str, y: i64) -> Option<(&'static str, i64)> {
    match cal {
        "gregory" => Some(if y >= 1 { ("ce", y) } else { ("bce", 1 - y) }),
        "buddhist" => Some(("be", y + 543)),
        _ => None,
    }
}

/// The calendar's year for an ISO year.
pub fn calendar_year(cal: &str, y: i64) -> i64 {
    if cal == "buddhist" {
        y + 543
    } else {
        y
    }
}

/// The ISO year of a calendar year.
pub fn iso_year(cal: &str, y: i64) -> i64 {
    if cal == "buddhist" {
        y - 543
    } else {
        y
    }
}

/// "M01" ... "M12" for a month.
pub fn month_code(m: i64) -> String {
    format!("M{m:02}")
}

/// ToMonthCode's form: M, two digits, an optional L; "M00" alone is not one.
pub fn month_code_form_ok(s: &str) -> bool {
    let b = s.as_bytes();
    let form = (b.len() == 3 || (b.len() == 4 && b[3] == b'L')) && b[0] == b'M' && b[1].is_ascii_digit() && b[2].is_ascii_digit();
    form && !(b.len() == 3 && b[1] == b'0' && b[2] == b'0')
}

/// A month code's month in these calendars (no leap months): None when it names none.
pub fn month_code_month(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 3 || !month_code_form_ok(s) {
        return None;
    }
    let m = ((b[1] - b'0') * 10 + (b[2] - b'0')) as i64;
    (1..=12).contains(&m).then_some(m)
}

// ---------------------------------------------------------------------------- time zones

/// A time zone: UTC offsets in minutes, or a named IANA zone (its name as tzdata spells it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Zone {
    Offset(i64),
    Named(String),
}

impl Zone {
    pub fn id(&self) -> String {
        match self {
            Zone::Offset(m) => format_offset_ns(*m as i128 * 60_000_000_000),
            Zone::Named(n) => n.clone(),
        }
    }
    /// GetOffsetNanosecondsFor.
    pub fn offset_ns(&self, epoch_ns: i128) -> i128 {
        match self {
            Zone::Offset(m) => *m as i128 * 60_000_000_000,
            Zone::Named(n) => {
                let ms = epoch_ns.div_euclid(1_000_000) as f64;
                crate::intl::tz::offset_seconds(n, ms) as i128 * 1_000_000_000
            }
        }
    }
    /// The zone's canonical identity, for equals(): the zone a link points to.
    pub fn canonical(&self) -> String {
        match self {
            Zone::Offset(_) => self.id(),
            Zone::Named(n) => crate::intl::tz::canonical_name(n).unwrap_or_else(|| n.clone()),
        }
    }
}

/// GetAvailableNamedTimeZoneIdentifier / ParseTimeZoneIdentifier: a zone for an identifier
/// (a name in any case, or a minute-precision offset).
pub fn zone_from_identifier(id: &str) -> Option<Zone> {
    if id.starts_with('+') || id.starts_with('-') {
        return parse_offset_identifier(id).map(Zone::Offset);
    }
    crate::intl::tz::iana_name(id).map(Zone::Named)
}

/// CheckISODaysRange: within 10^8 days of the epoch.
pub fn check_days_range(agent: &mut Agent, d: &IsoDate) -> JsResult<()> {
    if d.year.abs() > 300_000 || d.epoch_days().abs() > 100_000_000 {
        return Err(agent.range_error("The date is outside the range Temporal allows"));
    }
    Ok(())
}

/// GetPossibleEpochNanoseconds with its checks: RangeError when the date-time is too far or
/// an instant falls outside the range.
pub fn possible_epoch_ns_checked(agent: &mut Agent, zone: &Zone, dt: &DateTime) -> JsResult<Vec<i128>> {
    match zone {
        Zone::Offset(m) => {
            let b = from_utc_ns(utc_ns(dt) - *m as i128 * 60_000_000_000);
            check_days_range(agent, &b.date)?;
        }
        // A wall clock a day past the limits can still name an instant inside them (the
        // first instant in Vancouver is -271821-04-19T15:47:32 there): the instants decide.
        Zone::Named(_) => {
            if dt.date.year.abs() > 300_000 || dt.date.epoch_days().abs() > 100_000_001 {
                return Err(agent.range_error("The date is outside the range Temporal allows"));
            }
        }
    }
    let v = possible_epoch_ns(zone, dt);
    if v.iter().any(|n| !is_valid_epoch_ns(*n)) {
        return Err(agent.range_error("The date-time is outside the range of instants"));
    }
    Ok(v)
}

/// GetPossibleEpochNanoseconds: the instants a wall-clock date-time can be in the zone (none
/// in a gap, two in an overlap).
pub fn possible_epoch_ns(zone: &Zone, dt: &DateTime) -> Vec<i128> {
    let local = utc_ns(dt);
    match zone {
        Zone::Offset(m) => vec![local - *m as i128 * 60_000_000_000],
        Zone::Named(_) => {
            let before = zone.offset_ns(local - NS_PER_DAY);
            let after = zone.offset_ns(local + NS_PER_DAY);
            let mut out = Vec::with_capacity(2);
            for off in [before, after] {
                let cand = local - off;
                if zone.offset_ns(cand) == off && !out.contains(&cand) {
                    out.push(cand);
                }
            }
            out.sort();
            out
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Disambiguation {
    Compatible,
    Earlier,
    Later,
    Reject,
}

pub fn get_disambiguation(agent: &mut Agent, o: ObjRef) -> JsResult<Disambiguation> {
    let s = crate::builtins::intl::get_string_option(
        agent,
        o,
        "disambiguation",
        &["compatible", "earlier", "later", "reject"],
        Some("compatible"),
    )?;
    Ok(match s.as_deref() {
        Some("earlier") => Disambiguation::Earlier,
        Some("later") => Disambiguation::Later,
        Some("reject") => Disambiguation::Reject,
        _ => Disambiguation::Compatible,
    })
}

/// DisambiguatePossibleEpochNanoseconds (GetEpochNanosecondsFor).
pub fn epoch_ns_for(agent: &mut Agent, zone: &Zone, dt: &DateTime, d: Disambiguation) -> JsResult<i128> {
    let poss = possible_epoch_ns_checked(agent, zone, dt)?;
    disambiguate(agent, &poss, zone, dt, d)
}

/// DisambiguatePossibleEpochNanoseconds.
pub fn disambiguate(agent: &mut Agent, poss: &[i128], zone: &Zone, dt: &DateTime, d: Disambiguation) -> JsResult<i128> {
    let n = poss.len();
    if n == 1 {
        return Ok(poss[0]);
    }
    if n > 1 {
        return match d {
            Disambiguation::Earlier | Disambiguation::Compatible => Ok(poss[0]),
            Disambiguation::Later => Ok(poss[n - 1]),
            Disambiguation::Reject => Err(agent.range_error("The date-time is ambiguous in the time zone")),
        };
    }
    if d == Disambiguation::Reject {
        return Err(agent.range_error("The date-time does not exist in the time zone"));
    }
    // In a gap: the offsets a day before and after; earlier goes back by the gap, the others forward.
    let local = utc_ns(dt);
    let day_before = local - NS_PER_DAY;
    let day_after = local + NS_PER_DAY;
    if !is_valid_epoch_ns(day_before) || !is_valid_epoch_ns(day_after) {
        return Err(agent.range_error("The date-time is outside the range of instants"));
    }
    let gap = zone.offset_ns(day_after) - zone.offset_ns(day_before);
    let shifted = if d == Disambiguation::Earlier { local - gap } else { local + gap };
    let dt2 = from_utc_ns(shifted);
    let poss = possible_epoch_ns_checked(agent, zone, &dt2)?;
    let ns = if d == Disambiguation::Earlier { poss.first().copied() } else { poss.last().copied() };
    ns.ok_or_else(|| agent.range_error("The date-time does not exist in the time zone"))
}

/// GetStartOfDay: the first instant of a date in the zone.
pub fn start_of_day(agent: &mut Agent, zone: &Zone, date: &IsoDate) -> JsResult<i128> {
    let dt = DateTime { date: *date, time: Time::default() };
    let poss = possible_epoch_ns_checked(agent, zone, &dt)?;
    if let Some(ns) = poss.first() {
        return Ok(*ns);
    }
    // Midnight falls in a gap: the day starts at the transition after a day before.
    let day_before = utc_ns(&dt) - NS_PER_DAY;
    if !is_valid_epoch_ns(day_before) {
        return Err(agent.range_error("The date is outside the range of instants"));
    }
    match crate::intl::tz::next_transition(&zone.id(), day_before) {
        Some(t) if is_valid_epoch_ns(t) => Ok(t),
        _ => Err(agent.range_error("The date is outside the range of instants")),
    }
}

/// The wall-clock date-time of an instant in a zone.
pub fn datetime_in_zone(zone: &Zone, ns: i128) -> DateTime {
    from_utc_ns(ns + zone.offset_ns(ns))
}

// ---------------------------------------------------------------------------- BigInt bridges

pub fn bigint_value(agent: &mut Agent, v: i128) -> Value {
    let b = crate::bigint::BigInt::from_digits(&v.abs().to_string(), 10).unwrap_or_else(crate::bigint::BigInt::zero);
    let b = if v < 0 { b.neg() } else { b };
    Value::BigInt(agent.heap.alloc_bigint(b))
}

/// A BigInt's value when it fits in an i128 (instants all do).
pub fn bigint_to_i128(agent: &Agent, v: Value) -> Option<i128> {
    let Value::BigInt(b) = v else { return None };
    let s = agent.heap.bigint(b).to_string_radix(10);
    if s.len() > 38 {
        return None;
    }
    s.parse().ok()
}
