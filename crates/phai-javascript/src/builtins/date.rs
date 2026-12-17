//! Date (ECMA-262 21.4, Annex B.2.3): time values in milliseconds from the epoch, exact calendar
//! arithmetic on whole days (no loop over years), the Date Time String Format (21.4.1.32) and
//! the forms toString and toUTCString give, read back by Date.parse.
//!
//! The local time zone is the host's: `Agent::local_tz_offset` gives the offset in
//! milliseconds for a time value (21.4.1.25 LocalTime, 21.4.1.26 UTC); without a host it is UTC.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::convert::Hint;
use crate::runtime::gc::ObjRef;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

const MS_PER_DAY: f64 = 86_400_000.0;
const MS_PER_HOUR: f64 = 3_600_000.0;
const MS_PER_MINUTE: f64 = 60_000.0;
/// The largest time value (21.4.1.31): 100,000,000 days either side of the epoch.
const MAX_TIME: f64 = 8.64e15;

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The offset of no time zone: UTC, until the host gives its own.
pub fn utc_offset(_t: f64, _is_utc: bool) -> f64 {
    0.0
}

// ---------------------------------------------------------------------- time arithmetic

/// The day number of a proleptic Gregorian date (month 1-12), days from 1970-01-01.
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The year, month (1-12) and day of a day number.
pub(crate) fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Day (21.4.1.3) of a finite time value.
fn day(t: f64) -> f64 {
    (t / MS_PER_DAY).floor()
}

/// TimeWithinDay (21.4.1.4).
fn time_within_day(t: f64) -> f64 {
    t.rem_euclid(MS_PER_DAY)
}

/// The parts of a finite time value: year, month 0-11, date 1-31, weekday 0-6, hours,
/// minutes, seconds, milliseconds.
#[derive(Clone, Copy)]
struct Parts {
    year: i64,
    month: i64,
    date: i64,
    weekday: i64,
    hour: i64,
    minute: i64,
    second: i64,
    ms: i64,
}

fn parts(t: f64) -> Parts {
    let d = day(t) as i64;
    let (year, m, date) = civil_from_days(d);
    let w = time_within_day(t) as i64;
    Parts {
        year,
        month: m - 1,
        date,
        weekday: (d + 4).rem_euclid(7),
        hour: w / 3_600_000,
        minute: w / 60_000 % 60,
        second: w / 1000 % 60,
        ms: w % 1000,
    }
}

/// ToIntegerOrInfinity on a Number already converted.
fn integer(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else {
        x.trunc() + 0.0
    }
}

/// MakeTime (21.4.1.27).
fn make_time(h: f64, m: f64, s: f64, ms: f64) -> f64 {
    if !(h.is_finite() && m.is_finite() && s.is_finite() && ms.is_finite()) {
        return f64::NAN;
    }
    integer(h) * MS_PER_HOUR + integer(m) * MS_PER_MINUTE + integer(s) * 1000.0 + integer(ms)
}

/// MakeDay (21.4.1.28).
fn make_day(year: f64, month: f64, date: f64) -> f64 {
    if !(year.is_finite() && month.is_finite() && date.is_finite()) {
        return f64::NAN;
    }
    let (y, m, dt) = (integer(year), integer(month), integer(date));
    let ym = y + (m / 12.0).floor();
    // Past a billion years no day can come back into the time range.
    if !ym.is_finite() || ym.abs() > 1e9 {
        return f64::NAN;
    }
    let mn = m.rem_euclid(12.0) as i64;
    days_from_civil(ym as i64, mn + 1, 1) as f64 + dt - 1.0
}

/// MakeDate (21.4.1.29).
fn make_date(day: f64, time: f64) -> f64 {
    if !(day.is_finite() && time.is_finite()) {
        return f64::NAN;
    }
    let tv = day * MS_PER_DAY + time;
    if tv.is_finite() {
        tv
    } else {
        f64::NAN
    }
}

/// MakeFullYear (21.4.1.30): years 0-99 are 1900-1999.
fn make_full_year(y: f64) -> f64 {
    if y.is_nan() {
        return f64::NAN;
    }
    let t = integer(y);
    if (0.0..=99.0).contains(&t) {
        1900.0 + t
    } else {
        y
    }
}

/// TimeClip (21.4.1.31).
pub(crate) fn time_clip(t: f64) -> f64 {
    if !t.is_finite() || t.abs() > MAX_TIME {
        return f64::NAN;
    }
    integer(t)
}

impl Agent {
    /// LocalTime (21.4.1.25).
    fn local_time(&self, t: f64) -> f64 {
        t + (self.local_tz_offset)(t, true)
    }

    /// UTC (21.4.1.26) of a local time.
    fn utc(&self, t: f64) -> f64 {
        if !t.is_finite() {
            return f64::NAN;
        }
        t - (self.local_tz_offset)(t, false)
    }
}

/// The current time value (Intl.DateTimeFormat's format of undefined).
pub(crate) fn now_ms() -> f64 {
    now()
}

fn now() -> f64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_millis() as f64,
        Err(e) => -(e.duration().as_millis() as f64),
    }
}

// ---------------------------------------------------------------------- formatting

fn year_text(y: i64) -> String {
    if y >= 0 {
        format!("{y:04}")
    } else {
        format!("-{:04}", -y)
    }
}

/// DateString (21.4.4.41.2) of a local time.
fn date_string(p: &Parts) -> String {
    format!("{} {} {:02} {}", WEEKDAYS[p.weekday as usize], MONTHS[p.month as usize], p.date, year_text(p.year))
}

/// TimeString (21.4.4.41.1).
fn time_string(p: &Parts) -> String {
    format!("{:02}:{:02}:{:02} GMT", p.hour, p.minute, p.second)
}

/// TimeZoneString (21.4.4.41.3): the offset, with no name.
fn time_zone_string(agent: &Agent, tv: f64) -> String {
    let off = (agent.local_tz_offset)(tv, true);
    let sign = if off >= 0.0 { '+' } else { '-' };
    let mins = (off.abs() / MS_PER_MINUTE).floor() as i64;
    format!("{sign}{:02}{:02}", mins / 60, mins % 60)
}

/// ToDateString (21.4.4.41.4).
fn to_date_string(agent: &Agent, tv: f64) -> String {
    if tv.is_nan() {
        return "Invalid Date".to_string();
    }
    let p = parts(agent.local_time(tv));
    format!("{} {}{}", date_string(&p), time_string(&p), time_zone_string(agent, tv))
}

fn utc_string(tv: f64) -> String {
    let p = parts(tv);
    format!(
        "{}, {:02} {} {} {}",
        WEEKDAYS[p.weekday as usize],
        p.date,
        MONTHS[p.month as usize],
        year_text(p.year),
        time_string(&p)
    )
}

fn iso_string(tv: f64) -> String {
    let p = parts(tv);
    let year = if (0..=9999).contains(&p.year) {
        format!("{:04}", p.year)
    } else if p.year < 0 {
        format!("-{:06}", -p.year)
    } else {
        format!("+{:06}", p.year)
    };
    format!(
        "{year}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        p.month + 1,
        p.date,
        p.hour,
        p.minute,
        p.second,
        p.ms
    )
}

// ---------------------------------------------------------------------- parsing

/// Reads `n` digits at `i`.
fn digits(b: &[u8], i: &mut usize, n: usize) -> Option<i64> {
    if *i + n > b.len() || !b[*i..*i + n].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let v = b[*i..*i + n].iter().fold(0i64, |a, d| a * 10 + (d - b'0') as i64);
    *i += n;
    Some(v)
}

/// The Date Time String Format (21.4.1.32): a time value, or None when the text is not one.
fn parse_iso(agent: &Agent, s: &str) -> Option<f64> {
    let b = s.as_bytes();
    let mut i = 0;
    let year = match b.first()? {
        b'+' | b'-' => {
            let neg = b[0] == b'-';
            i = 1;
            let y = digits(b, &mut i, 6)?;
            if neg && y == 0 {
                return None;
            }
            if neg {
                -y
            } else {
                y
            }
        }
        _ => digits(b, &mut i, 4)?,
    };
    let (mut month, mut date) = (1, 1);
    if b.get(i) == Some(&b'-') {
        i += 1;
        month = digits(b, &mut i, 2)?;
        if b.get(i) == Some(&b'-') {
            i += 1;
            date = digits(b, &mut i, 2)?;
        }
    }
    if !(1..=12).contains(&month) || date < 1 || date > days_in_month(year, month) {
        return None;
    }
    let (mut h, mut mi, mut sec, mut ms) = (0, 0, 0, 0);
    let mut has_time = false;
    let mut offset: Option<i64> = None;
    if b.get(i) == Some(&b'T') {
        has_time = true;
        i += 1;
        h = digits(b, &mut i, 2)?;
        if b.get(i) != Some(&b':') {
            return None;
        }
        i += 1;
        mi = digits(b, &mut i, 2)?;
        if b.get(i) == Some(&b':') {
            i += 1;
            sec = digits(b, &mut i, 2)?;
            if b.get(i) == Some(&b'.') {
                i += 1;
                let start = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                // Milliseconds from the first three digits; more are read and dropped.
                let frac = &b[start..i.min(start + 3)];
                ms = frac.iter().fold(0i64, |a, d| a * 10 + (d - b'0') as i64) * 10i64.pow(3 - frac.len() as u32);
            }
        }
        if h > 24 || mi > 59 || sec > 59 || (h == 24 && (mi, sec, ms) != (0, 0, 0)) {
            return None;
        }
        match b.get(i) {
            Some(b'Z') => {
                i += 1;
                offset = Some(0);
            }
            Some(&c @ (b'+' | b'-')) => {
                i += 1;
                let oh = digits(b, &mut i, 2)?;
                if b.get(i) != Some(&b':') {
                    return None;
                }
                i += 1;
                let om = digits(b, &mut i, 2)?;
                if oh > 23 || om > 59 {
                    return None;
                }
                let o = (oh * 60 + om) * 60_000;
                offset = Some(if c == b'-' { -o } else { o });
            }
            _ => {}
        }
    }
    if i != b.len() {
        return None;
    }
    let t = make_date(
        make_day(year as f64, (month - 1) as f64, date as f64),
        make_time(h as f64, mi as f64, sec as f64, ms as f64),
    );
    // A date alone is UTC; a date and time with no offset is local time.
    let t = match offset {
        Some(o) => t - o as f64,
        None if has_time => agent.utc(t),
        None => t,
    };
    Some(time_clip(t))
}

/// What toString, toUTCString and the like give, in any order of their parts: weekday and
/// month names, the day, a year (signed), HH:mm(:ss), and GMT/UTC/Z with an offset ±HHMM.
fn parse_loose(agent: &Agent, s: &str) -> f64 {
    let (mut year, mut month, mut date): (Option<i64>, Option<i64>, Option<i64>) = (None, None, None);
    let (mut h, mut mi, mut sec) = (0i64, 0i64, 0i64);
    let mut offset: Option<i64> = None;
    let text = match s.find('(') {
        Some(p) => &s[..p],
        None => s,
    };
    for tok in text.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()) {
        let lower = tok.to_ascii_lowercase();
        if let Some(m) = MONTHS.iter().position(|m| lower.starts_with(&m.to_ascii_lowercase())) {
            if month.is_some() {
                return f64::NAN;
            }
            month = Some(m as i64);
            continue;
        }
        if WEEKDAYS.iter().any(|w| lower.starts_with(&w.to_ascii_lowercase())) {
            continue;
        }
        let zone = ["gmt", "utc", "z"].iter().find(|z| lower.starts_with(**z)).copied();
        let rest = match zone {
            Some(z) => {
                offset.get_or_insert(0);
                &tok[z.len()..]
            }
            None => tok,
        };
        if rest.is_empty() {
            continue;
        }
        let rb = rest.as_bytes();
        if rest.contains(':') {
            let f: Vec<&str> = rest.split(':').collect();
            let num = |x: &str| if !x.is_empty() && x.len() <= 2 && x.bytes().all(|c| c.is_ascii_digit()) { x.parse::<i64>().ok() } else { None };
            match f.as_slice() {
                [a, b2] => {
                    let (Some(a), Some(b2)) = (num(a), num(b2)) else { return f64::NAN };
                    (h, mi) = (a, b2);
                }
                [a, b2, c] => {
                    let (Some(a), Some(b2), Some(c)) = (num(a), num(b2), num(c)) else { return f64::NAN };
                    (h, mi, sec) = (a, b2, c);
                }
                _ => return f64::NAN,
            }
            if h > 24 || mi > 59 || sec > 59 {
                return f64::NAN;
            }
            continue;
        }
        let signed = matches!(rb[0], b'+' | b'-');
        let body = if signed { &rest[1..] } else { rest };
        if body.is_empty() || !body.bytes().all(|c| c.is_ascii_digit()) || body.len() > 9 {
            return f64::NAN;
        }
        let n: i64 = body.parse().unwrap_or(0);
        if signed && (zone.is_some() || (year.is_some() && body.len() == 4)) {
            // An offset: ±HHMM.
            if body.len() != 4 || n / 100 > 23 || n % 100 > 59 {
                return f64::NAN;
            }
            let o = ((n / 100) * 60 + n % 100) * 60_000;
            offset = Some(if rb[0] == b'-' { -o } else { o });
        } else if signed {
            if year.is_some() {
                return f64::NAN;
            }
            year = Some(if rb[0] == b'-' { -n } else { n });
        } else if date.is_none() && body.len() <= 2 && (1..=31).contains(&n) {
            date = Some(n);
        } else if year.is_none() {
            year = Some(n);
        } else {
            return f64::NAN;
        }
    }
    let (Some(y), Some(m), Some(d)) = (year, month, date) else { return f64::NAN };
    if d > days_in_month(y, m + 1) {
        return f64::NAN;
    }
    let t = make_date(make_day(y as f64, m as f64, d as f64), make_time(h as f64, mi as f64, sec as f64, 0.0));
    let t = match offset {
        Some(o) => t - o as f64,
        None => agent.utc(t),
    };
    time_clip(t)
}

/// Date.parse's reading (21.4.3.2): the format first, then the forms this engine writes.
fn parse_date(agent: &Agent, s: &str) -> f64 {
    let s = s.trim();
    // Long texts are not dates: nothing is read past this.
    if s.len() > 256 {
        return f64::NAN;
    }
    match parse_iso(agent, s) {
        Some(t) => t,
        None => parse_loose(agent, s),
    }
}

// ---------------------------------------------------------------------- the constructor

fn this_time_value(agent: &mut Agent, this: Value) -> JsResult<(ObjRef, f64)> {
    if let Value::Object(o) = this {
        if let ObjectKind::Date(t) = agent.heap.obj(o).kind {
            return Ok((o, t));
        }
    }
    Err(agent.type_error("this is not a Date object"))
}

fn set_time_value(agent: &mut Agent, o: ObjRef, t: f64) -> Value {
    agent.heap.obj_mut(o).kind = ObjectKind::Date(t);
    Value::Number(t)
}

/// The Date constructor (21.4.2.1).
fn date_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else {
        let s = to_date_string(agent, now());
        return Ok(agent.string(&s));
    };
    let dv = match args.len() {
        0 => now(),
        1 => {
            let value = args[0];
            let tv = match value {
                Value::Object(o) if matches!(agent.heap.obj(o).kind, ObjectKind::Date(_)) => {
                    let ObjectKind::Date(t) = agent.heap.obj(o).kind else { unreachable!() };
                    t
                }
                _ => match agent.to_primitive(value, Hint::Default)? {
                    Value::String(s) => {
                        let s = agent.heap.to_rust_string(s);
                        parse_date(agent, &s)
                    }
                    v => agent.to_number(v)?,
                },
            };
            time_clip(tv)
        }
        _ => {
            let mut n = [f64::NAN, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
            for (i, slot) in n.iter_mut().enumerate().take(args.len().min(7)) {
                *slot = agent.to_number(args[i])?;
            }
            let yr = make_full_year(n[0]);
            let final_date = make_date(make_day(yr, n[1], n[2]), make_time(n[3], n[4], n[5], n[6]));
            time_clip(agent.utc(final_date))
        }
    };
    let dp = agent.intrinsics.date_prototype;
    let proto = super::array::proto_from_ctor(agent, Some(nt), dp)?;
    Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::Date(dv))))
}

/// Date.now (21.4.3.1).
fn date_now(_: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Number(now()))
}

/// Date.parse (21.4.3.2).
fn date_parse(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = agent.to_string(arg(args, 0))?;
    let s = agent.heap.to_rust_string(s);
    Ok(Value::Number(parse_date(agent, &s)))
}

/// Date.UTC (21.4.3.4).
fn date_utc(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let mut n = [f64::NAN, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    for (i, slot) in n.iter_mut().enumerate().take(args.len().min(7)) {
        *slot = agent.to_number(args[i])?;
    }
    let yr = make_full_year(n[0]);
    Ok(Value::Number(time_clip(make_date(make_day(yr, n[1], n[2]), make_time(n[3], n[4], n[5], n[6])))))
}

// ---------------------------------------------------------------------- getters

#[derive(Clone, Copy)]
enum Field {
    Year,
    Month,
    Date,
    Day,
    Hours,
    Minutes,
    Seconds,
    Ms,
}

fn field_of(p: &Parts, f: Field) -> f64 {
    (match f {
        Field::Year => p.year,
        Field::Month => p.month,
        Field::Date => p.date,
        Field::Day => p.weekday,
        Field::Hours => p.hour,
        Field::Minutes => p.minute,
        Field::Seconds => p.second,
        Field::Ms => p.ms,
    }) as f64
}

fn get_field(agent: &mut Agent, this: Value, f: Field, local: bool) -> JsResult<Value> {
    let (_, t) = this_time_value(agent, this)?;
    if t.is_nan() {
        return Ok(Value::Number(f64::NAN));
    }
    let t = if local { agent.local_time(t) } else { t };
    Ok(Value::Number(field_of(&parts(t), f)))
}

macro_rules! getters {
    ($($name:ident => $field:ident, $local:expr;)*) => {
        $(fn $name(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            get_field(agent, this, Field::$field, $local)
        })*
    };
}

getters! {
    get_full_year => Year, true;
    get_month => Month, true;
    get_date => Date, true;
    get_day => Day, true;
    get_hours => Hours, true;
    get_minutes => Minutes, true;
    get_seconds => Seconds, true;
    get_milliseconds => Ms, true;
    get_utc_full_year => Year, false;
    get_utc_month => Month, false;
    get_utc_date => Date, false;
    get_utc_day => Day, false;
    get_utc_hours => Hours, false;
    get_utc_minutes => Minutes, false;
    get_utc_seconds => Seconds, false;
    get_utc_milliseconds => Ms, false;
}

/// getTime and valueOf (21.4.4.10, 21.4.4.44).
fn get_time(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (_, t) = this_time_value(agent, this)?;
    Ok(Value::Number(t))
}

/// getTimezoneOffset (21.4.4.11).
fn get_timezone_offset(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (_, t) = this_time_value(agent, this)?;
    if t.is_nan() {
        return Ok(Value::Number(f64::NAN));
    }
    Ok(Value::Number((t - agent.local_time(t)) / MS_PER_MINUTE))
}

/// getYear (B.2.3.1).
fn get_year(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (_, t) = this_time_value(agent, this)?;
    if t.is_nan() {
        return Ok(Value::Number(f64::NAN));
    }
    Ok(Value::Number(parts(agent.local_time(t)).year as f64 - 1900.0))
}

// ---------------------------------------------------------------------- setters

/// The setters of the time of day and of the date (21.4.4.20-28): `first` is the first field
/// the method sets (its argument); the rest of the fields it may take follow in order. Every
/// argument given is converted before the time value is looked at.
fn set_fields(agent: &mut Agent, this: Value, args: &[Value], first: Field, local: bool) -> JsResult<Value> {
    let (o, t) = this_time_value(agent, this)?;
    // How many fields this setter can take: setHours 4, setMinutes 3, setSeconds 2,
    // setMilliseconds 1, setFullYear 3, setMonth 2, setDate 1.
    let max = match first {
        Field::Hours => 4,
        Field::Minutes => 3,
        Field::Seconds => 2,
        Field::Ms => 1,
        Field::Year => 3,
        Field::Month => 2,
        Field::Date => 1,
        Field::Day => 0,
    };
    let mut given = [None; 4];
    let n = args.len().clamp(1, max);
    for (i, g) in given.iter_mut().enumerate().take(n) {
        *g = Some(agent.to_number(arg(args, i))?);
    }
    let t = if t.is_nan() {
        // setFullYear starts from +0 when the date is invalid (21.4.4.21 step 4).
        if !matches!(first, Field::Year) {
            return Ok(Value::Number(f64::NAN));
        }
        0.0
    } else if local {
        agent.local_time(t)
    } else {
        t
    };
    let p = parts(t);
    let pick = |i: usize, f: Field| given[i].unwrap_or_else(|| field_of(&p, f));
    let new = match first {
        Field::Year | Field::Month | Field::Date => {
            let (y, m, d) = match first {
                Field::Year => (pick(0, Field::Year), pick(1, Field::Month), pick(2, Field::Date)),
                Field::Month => (p.year as f64, pick(0, Field::Month), pick(1, Field::Date)),
                _ => (p.year as f64, p.month as f64, pick(0, Field::Date)),
            };
            make_date(make_day(y, m, d), time_within_day(t))
        }
        _ => {
            let order = [Field::Hours, Field::Minutes, Field::Seconds, Field::Ms];
            let start = order.iter().position(|f| std::mem::discriminant(f) == std::mem::discriminant(&first)).unwrap();
            let mut v = [p.hour as f64, p.minute as f64, p.second as f64, p.ms as f64];
            for (i, slot) in v.iter_mut().enumerate().skip(start) {
                *slot = pick(i - start, order[i]);
            }
            make_date(day(t), make_time(v[0], v[1], v[2], v[3]))
        }
    };
    let u = time_clip(if local { agent.utc(new) } else { new });
    Ok(set_time_value(agent, o, u))
}

macro_rules! setters {
    ($($name:ident => $field:ident, $local:expr;)*) => {
        $(fn $name(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            set_fields(agent, this, args, Field::$field, $local)
        })*
    };
}

setters! {
    set_full_year => Year, true;
    set_month => Month, true;
    set_date => Date, true;
    set_hours => Hours, true;
    set_minutes => Minutes, true;
    set_seconds => Seconds, true;
    set_milliseconds => Ms, true;
    set_utc_full_year => Year, false;
    set_utc_month => Month, false;
    set_utc_date => Date, false;
    set_utc_hours => Hours, false;
    set_utc_minutes => Minutes, false;
    set_utc_seconds => Seconds, false;
    set_utc_milliseconds => Ms, false;
}

/// setTime (21.4.4.27).
fn set_time(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, _) = this_time_value(agent, this)?;
    let t = agent.to_number(arg(args, 0))?;
    Ok(set_time_value(agent, o, time_clip(t)))
}

/// setYear (B.2.3.2).
fn set_year(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, t) = this_time_value(agent, this)?;
    let y = agent.to_number(arg(args, 0))?;
    let t = if t.is_nan() { 0.0 } else { agent.local_time(t) };
    let yyyy = make_full_year(y);
    if yyyy.is_nan() {
        return Ok(set_time_value(agent, o, f64::NAN));
    }
    let p = parts(t);
    let d = make_day(yyyy, p.month as f64, p.date as f64);
    let date = make_date(d, time_within_day(t));
    let u = time_clip(agent.utc(date));
    Ok(set_time_value(agent, o, u))
}

// ---------------------------------------------------------------------- strings

#[derive(Clone, Copy)]
enum Form {
    Full,
    DateOnly,
    TimeOnly,
    Utc,
}

fn to_form(agent: &mut Agent, this: Value, form: Form) -> JsResult<Value> {
    let (_, tv) = this_time_value(agent, this)?;
    if tv.is_nan() {
        return Ok(agent.string("Invalid Date"));
    }
    let s = match form {
        Form::Full => to_date_string(agent, tv),
        Form::DateOnly => date_string(&parts(agent.local_time(tv))),
        Form::TimeOnly => {
            let p = parts(agent.local_time(tv));
            format!("{}{}", time_string(&p), time_zone_string(agent, tv))
        }
        Form::Utc => utc_string(tv),
    };
    Ok(agent.string(&s))
}

/// toLocaleString, toLocaleDateString, toLocaleTimeString (ECMA-402 21.4.1-3).
fn to_locale_with(agent: &mut Agent, this: Value, args: &[Value], required: &str, defaults: &str) -> JsResult<Value> {
    let (_, tv) = this_time_value(agent, this)?;
    crate::builtins::intl::datetime::to_locale(agent, tv, arg(args, 0), arg(args, 1), required, defaults)
}

fn to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    to_locale_with(agent, this, args, "any", "all")
}

fn to_locale_date_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    to_locale_with(agent, this, args, "date", "date")
}

fn to_locale_time_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    to_locale_with(agent, this, args, "time", "time")
}

/// toString and toLocaleString (21.4.4.41, 21.4.4.39: the locale's form is this one).
fn to_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    to_form(agent, this, Form::Full)
}

/// toDateString and toLocaleDateString (21.4.4.35, 21.4.4.38).
fn to_date_string_m(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    to_form(agent, this, Form::DateOnly)
}

/// toTimeString and toLocaleTimeString (21.4.4.42, 21.4.4.40).
fn to_time_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    to_form(agent, this, Form::TimeOnly)
}

/// toUTCString, and toGMTString, the same function (21.4.4.43, B.2.3.3).
fn to_utc_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    to_form(agent, this, Form::Utc)
}

/// toISOString (21.4.4.36).
fn to_iso_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (_, tv) = this_time_value(agent, this)?;
    if !tv.is_finite() {
        return Err(agent.range_error("Invalid time value"));
    }
    let s = iso_string(tv);
    Ok(agent.string(&s))
}

/// toJSON (21.4.4.37).
fn to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = agent.to_object(this)?;
    let tv = agent.to_primitive(Value::Object(o), Hint::Number)?;
    if let Value::Number(n) = tv {
        if !n.is_finite() {
            return Ok(Value::Null);
        }
    }
    let k = agent.heap.key("toISOString");
    let f = agent.get_prop(o, k)?;
    if !agent.is_callable(f) {
        return Err(agent.type_error("toISOString is not a function"));
    }
    agent.call(f, Value::Object(o), &[])
}

/// Date.prototype[@@toPrimitive] (21.4.4.45).
fn to_primitive(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(o) = this else { return Err(agent.type_error("Date.prototype[Symbol.toPrimitive] needs an object")) };
    let hint = match arg(args, 0) {
        Value::String(s) => agent.heap.to_rust_string(s),
        _ => String::new(),
    };
    let try_first = match hint.as_str() {
        "string" | "default" => Hint::String,
        "number" => Hint::Number,
        _ => return Err(agent.type_error("Invalid hint")),
    };
    agent.ordinary_to_primitive(o, try_first)
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let wc = Attrs::data(true, false, true);
    let op = agent.intrinsics.object_prototype;
    let p = agent.new_object(Some(op));
    agent.intrinsics.date_prototype = p;
    let c = agent.new_native_function(date_ctor, "Date", 7, true);
    agent.link_constructor(c, p);
    agent.define_builtin(c, "now", date_now, 0);
    agent.define_builtin(c, "parse", date_parse, 1);
    agent.define_builtin(c, "UTC", date_utc, 7);
    let methods: [(&str, NativeFn, u32); 43] = [
        ("getDate", get_date, 0),
        ("getDay", get_day, 0),
        ("getFullYear", get_full_year, 0),
        ("getHours", get_hours, 0),
        ("getMilliseconds", get_milliseconds, 0),
        ("getMinutes", get_minutes, 0),
        ("getMonth", get_month, 0),
        ("getSeconds", get_seconds, 0),
        ("getTime", get_time, 0),
        ("getTimezoneOffset", get_timezone_offset, 0),
        ("getUTCDate", get_utc_date, 0),
        ("getUTCDay", get_utc_day, 0),
        ("getUTCFullYear", get_utc_full_year, 0),
        ("getUTCHours", get_utc_hours, 0),
        ("getUTCMilliseconds", get_utc_milliseconds, 0),
        ("getUTCMinutes", get_utc_minutes, 0),
        ("getUTCMonth", get_utc_month, 0),
        ("getUTCSeconds", get_utc_seconds, 0),
        ("getYear", get_year, 0),
        ("setDate", set_date, 1),
        ("setFullYear", set_full_year, 3),
        ("setHours", set_hours, 4),
        ("setMilliseconds", set_milliseconds, 1),
        ("setMinutes", set_minutes, 3),
        ("setMonth", set_month, 2),
        ("setSeconds", set_seconds, 2),
        ("setTime", set_time, 1),
        ("setUTCDate", set_utc_date, 1),
        ("setUTCFullYear", set_utc_full_year, 3),
        ("setUTCHours", set_utc_hours, 4),
        ("setUTCMilliseconds", set_utc_milliseconds, 1),
        ("setUTCMinutes", set_utc_minutes, 3),
        ("setUTCMonth", set_utc_month, 2),
        ("setUTCSeconds", set_utc_seconds, 2),
        ("setYear", set_year, 1),
        ("toDateString", to_date_string_m, 0),
        ("toISOString", to_iso_string, 0),
        ("toJSON", to_json, 1),
        ("toLocaleDateString", to_locale_date_string, 0),
        ("toLocaleString", to_locale_string, 0),
        ("toLocaleTimeString", to_locale_time_string, 0),
        ("toString", to_string, 0),
        ("toTimeString", to_time_string, 0),
    ];
    for (n, f, l) in methods {
        agent.define_builtin(p, n, f, l);
    }
    let utc = agent.define_builtin(p, "toUTCString", to_utc_string, 0);
    agent.define_value(p, "toGMTString", Value::Object(utc), wc);
    agent.define_builtin(p, "valueOf", get_time, 0);
    let tp = agent.new_native_function(to_primitive, "[Symbol.toPrimitive]", 1, false);
    let ks = PropertyKey::Symbol(agent.symbols.to_primitive);
    agent.heap.own_put(p, ks, Attrs::data(false, false, true), PropValue::Data(Value::Object(tp)));
    agent.define_value(g, "Date", Value::Object(c), wc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        // The ends of the time range (21.4.1.31).
        assert_eq!(civil_from_days(100_000_000), (275_760, 9, 13));
        assert_eq!(civil_from_days(-100_000_000), (-271_821, 4, 20));
        for d in [-800_000_000i64, -1, 0, 59, 60, 365, 11_016, 100_000_000] {
            let (y, m, dd) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, dd), d);
        }
        assert_eq!(make_day(1970.0, 13.0, 1.0), 396.0);
        assert!(make_day(f64::INFINITY, 0.0, 1.0).is_nan());
        assert_eq!(iso_string(-1.0), "1969-12-31T23:59:59.999Z");
        assert_eq!(iso_string(8.64e15), "+275760-09-13T00:00:00.000Z");
        assert_eq!(iso_string(-8.64e15), "-271821-04-20T00:00:00.000Z");
    }
}
