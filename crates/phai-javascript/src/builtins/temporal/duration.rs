//! Temporal.Duration, and the duration arithmetic every type shares: internal duration
//! records (a date part and an exact time part in nanoseconds), differences between dates,
//! date-times and instants, and rounding relative to a starting point (RoundRelativeDuration
//! with its nudges and bubbling).

use super::core::*;
use super::*;
use crate::builtins::intl::get_string_option;

pub type Dur = [f64; 10];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateDur {
    pub y: i64,
    pub m: i64,
    pub w: i64,
    pub d: i64,
}

impl DateDur {
    pub fn sign(&self) -> i32 {
        for v in [self.y, self.m, self.w, self.d] {
            if v != 0 {
                return v.signum() as i32;
            }
        }
        0
    }
}

/// An Internal Duration Record.
#[derive(Clone, Copy, Debug, Default)]
pub struct Internal {
    pub date: DateDur,
    pub time: i128,
}

impl Internal {
    pub fn sign(&self) -> i32 {
        let s = self.date.sign();
        if s != 0 {
            s
        } else {
            self.time.signum() as i32
        }
    }
}

// ---------------------------------------------------------------------------- validity

/// IsValidDuration on exact parts: one sign; years, months, weeks below 2^32; the days and
/// time below 2^53 seconds.
fn valid_parts(v: &[i128; 10]) -> bool {
    let mut sign = 0;
    for x in v {
        if *x != 0 {
            let s = x.signum();
            if sign != 0 && s != sign {
                return false;
            }
            sign = s;
        }
    }
    if v[0].abs() >= 1 << 32 || v[1].abs() >= 1 << 32 || v[2].abs() >= 1 << 32 {
        return false;
    }
    let mults: [i128; 7] = [NS_PER_DAY, 3_600_000_000_000, 60_000_000_000, 1_000_000_000, 1_000_000, 1_000, 1];
    let mut total: i128 = 0;
    for (i, m) in mults.iter().enumerate() {
        let Some(p) = v[i + 3].checked_mul(*m) else { return false };
        let Some(t) = total.checked_add(p) else { return false };
        total = t;
    }
    total.abs() <= MAX_TIME_DURATION
}

pub fn is_valid(d: &Dur) -> bool {
    let mut v = [0i128; 10];
    for i in 0..10 {
        if !d[i].is_finite() || d[i].abs() > 1e30 {
            return false;
        }
        v[i] = d[i] as i128;
    }
    valid_parts(&v)
}

pub fn dur_sign(d: &Dur) -> i32 {
    for v in d {
        if *v != 0.0 {
            return if *v < 0.0 { -1 } else { 1 };
        }
    }
    0
}

/// CreateTemporalDuration.
pub fn new_duration(agent: &mut Agent, d: Dur, nt: Option<ObjRef>) -> JsResult<Value> {
    if !is_valid(&d) {
        return Err(agent.range_error("The duration is not valid"));
    }
    let mut d = d;
    for v in d.iter_mut() {
        *v += 0.0;
    }
    create(agent, TemporalData::Duration(d), nt)
}

/// CreateDateDurationRecord.
pub fn date_dur(agent: &mut Agent, y: i64, m: i64, w: i64, d: i64) -> JsResult<DateDur> {
    let v = [y as i128, m as i128, w as i128, d as i128, 0, 0, 0, 0, 0, 0];
    if !valid_parts(&v) {
        return Err(agent.range_error("The duration is not valid"));
    }
    Ok(DateDur { y, m, w, d })
}

fn time_from_components(d: &Dur) -> i128 {
    d[4] as i128 * 3_600_000_000_000
        + d[5] as i128 * 60_000_000_000
        + d[6] as i128 * 1_000_000_000
        + d[7] as i128 * 1_000_000
        + d[8] as i128 * 1_000
        + d[9] as i128
}

/// ToInternalDurationRecord.
pub fn to_internal(d: &Dur) -> Internal {
    Internal { date: DateDur { y: d[0] as i64, m: d[1] as i64, w: d[2] as i64, d: d[3] as i64 }, time: time_from_components(d) }
}

/// Add24HourDaysToTimeDuration.
pub fn add_24h_days(agent: &mut Agent, t: i128, days: i64) -> JsResult<i128> {
    let r = t + days as i128 * NS_PER_DAY;
    if r.abs() > MAX_TIME_DURATION {
        return Err(agent.range_error("The duration is too long"));
    }
    Ok(r)
}

pub fn add_time_durations(agent: &mut Agent, a: i128, b: i128) -> JsResult<i128> {
    let r = a + b;
    if r.abs() > MAX_TIME_DURATION {
        return Err(agent.range_error("The duration is too long"));
    }
    Ok(r)
}

/// ToInternalDurationRecordWith24HourDays.
pub fn to_internal_24h(agent: &mut Agent, d: &Dur) -> JsResult<Internal> {
    let time = add_24h_days(agent, time_from_components(d), d[3] as i64)?;
    Ok(Internal { date: DateDur { y: d[0] as i64, m: d[1] as i64, w: d[2] as i64, d: 0 }, time })
}

/// ToDateDurationRecordWithoutTime.
pub fn date_without_time(agent: &mut Agent, d: &Dur) -> JsResult<DateDur> {
    let i = to_internal_24h(agent, d)?;
    let days = (i.time / NS_PER_DAY) as i64;
    date_dur(agent, i.date.y, i.date.m, i.date.w, days)
}

/// TemporalDurationFromInternal.
pub fn from_internal(agent: &mut Agent, i: &Internal, largest: Unit) -> JsResult<Dur> {
    let sign = i.time.signum();
    let mut n = i.time.abs();
    let (mut d, mut h, mut mi, mut s, mut ms, mut us) = (0i128, 0i128, 0i128, 0i128, 0i128, 0i128);
    if largest <= 3 {
        us = n / 1000;
        n %= 1000;
        ms = us / 1000;
        us %= 1000;
        s = ms / 1000;
        ms %= 1000;
        mi = s / 60;
        s %= 60;
        h = mi / 60;
        mi %= 60;
        d = h / 24;
        h %= 24;
    } else if largest == 4 {
        us = n / 1000;
        n %= 1000;
        ms = us / 1000;
        us %= 1000;
        s = ms / 1000;
        ms %= 1000;
        mi = s / 60;
        s %= 60;
        h = mi / 60;
        mi %= 60;
    } else if largest == 5 {
        us = n / 1000;
        n %= 1000;
        ms = us / 1000;
        us %= 1000;
        s = ms / 1000;
        ms %= 1000;
        mi = s / 60;
        s %= 60;
    } else if largest == 6 {
        us = n / 1000;
        n %= 1000;
        ms = us / 1000;
        us %= 1000;
        s = ms / 1000;
        ms %= 1000;
    } else if largest == 7 {
        us = n / 1000;
        n %= 1000;
        ms = us / 1000;
        us %= 1000;
    } else if largest == 8 {
        us = n / 1000;
        n %= 1000;
    }
    let v = [
        i.date.y as i128,
        i.date.m as i128,
        i.date.w as i128,
        i.date.d as i128 + d * sign,
        h * sign,
        mi * sign,
        s * sign,
        ms * sign,
        us * sign,
        n * sign,
    ];
    if !valid_parts(&v) {
        return Err(agent.range_error("The duration is not valid"));
    }
    let mut out = [0f64; 10];
    for k in 0..10 {
        out[k] = v[k] as f64 + 0.0;
    }
    Ok(out)
}

/// DefaultTemporalLargestUnit.
pub fn default_largest_unit(d: &Dur) -> Unit {
    (0..10).find(|&i| d[i] != 0.0).unwrap_or(NANOSECOND)
}

/// RoundTimeDurationToIncrement.
pub fn round_time_to_increment(agent: &mut Agent, t: i128, increment: i128, mode: RoundingMode) -> JsResult<i128> {
    let r = round_to_increment(t, increment, mode);
    if r.abs() > MAX_TIME_DURATION {
        return Err(agent.range_error("The rounded duration is too long"));
    }
    Ok(r)
}

/// RoundTimeDuration.
pub fn round_time_duration(agent: &mut Agent, t: i128, inc: i128, unit: Unit, mode: RoundingMode) -> JsResult<i128> {
    round_time_to_increment(agent, t, unit_ns(unit) * inc, mode)
}

/// A rational number as the nearest double.
pub fn rational_to_f64(num: i128, den: i128) -> f64 {
    let (mut num, mut den) = (num, den);
    if den < 0 {
        num = -num;
        den = -den;
    }
    let neg = num < 0;
    let n = num.unsigned_abs();
    let den = den as u128;
    let q = n / den;
    let mut r = n % den;
    let mut s = q.to_string();
    if r != 0 {
        s.push('.');
        for _ in 0..60 {
            r *= 10;
            s.push((b'0' + (r / den) as u8) as char);
            r %= den;
            if r == 0 {
                break;
            }
        }
        if r != 0 {
            s.push('1');
        }
    }
    let v: f64 = s.parse().unwrap_or(0.0);
    if neg {
        -v
    } else {
        v
    }
}

/// TotalTimeDuration.
pub fn total_time(t: i128, unit: Unit) -> f64 {
    rational_to_f64(t, unit_ns(unit))
}

// ---------------------------------------------------------------------------- calendar arithmetic

/// CalendarDateAdd: ISO 8601's months for the calendars that have them; otherwise the
/// years by the month code (a leap month the new year lacks constrained or a RangeError),
/// then the months counted through the years, then the day regulated, then weeks and days.
pub fn calendar_date_add(agent: &mut Agent, cal: Cal, date: &IsoDate, dd: &DateDur, reject: bool) -> JsResult<IsoDate> {
    let reg = if calendar::is_iso_like(cal) {
        let (y, m) = balance_year_month(date.year + dd.y, date.month + dd.m);
        regulate_date(agent, y as f64, m as f64, date.day as f64, reject)?
    } else {
        let out = |agent: &mut Agent| agent.range_error("The date is outside the range Temporal allows");
        let cd = calendar::from_iso(cal, date);
        let y0 = cd.year.saturating_add(dd.y);
        if !calendar::year_in_range(cal, y0) || dd.m.abs() > 4_000_000 {
            return Err(out(agent));
        }
        let m0 = match calendar::code_month(cal, y0, cd.code) {
            Some(m) => m,
            None if reject => return Err(agent.range_error(&format!("The year {y0} has no month {}", cd.code.text()))),
            None => calendar::code_month_constrained(cal, y0, cd.code).unwrap_or(1),
        };
        let (y1, m1) = calendar::add_months(cal, y0, m0, dd.m);
        if !calendar::year_in_range(cal, y1) {
            return Err(out(agent));
        }
        let dim = calendar::days_in_month(cal, y1, m1);
        if cd.day > dim && reject {
            return Err(agent.range_error("The day is not valid"));
        }
        calendar::to_iso(cal, y1, m1, cd.day.min(dim))
    };
    let days = dd.d + 7 * dd.w;
    let r = IsoDate::from_epoch_days(reg.epoch_days() + days);
    if !date_within_limits(&r) {
        return Err(agent.range_error("The date is outside the range Temporal allows"));
    }
    Ok(r)
}

/// ISODateSurpasses with no weeks or days: whether base + years and months, its day as it is,
/// lies beyond `two` in the direction of `sign`.
fn surpasses(sign: i64, base: &IsoDate, two: &IsoDate, years: i64, months: i64) -> bool {
    let (y0, m0) = balance_year_month(base.year + years, base.month + months);
    let a = (y0, m0, base.day);
    let b = (two.year, two.month, two.day);
    if a == b {
        return false;
    }
    let c = if a > b { 1 } else { -1 };
    sign * c > 0
}

/// NonISODateSurpasses with no weeks or days: whether `a` moved by years (its month code
/// kept, then constrained) and months lies beyond `b` in the direction of `sign`.
fn nc_surpasses(cal: Cal, sign: i64, a: &calendar::CalDate, b: &calendar::CalDate, years: i64, months: i64) -> bool {
    use std::cmp::Ordering;
    let beyond = |y: i64, by_month: Ordering, d: i64| -> bool {
        if y != b.year {
            return sign * (y - b.year).signum() > 0;
        }
        if by_month != Ordering::Equal {
            return sign * by_month as i64 > 0;
        }
        sign * (d - b.day).signum() > 0
    };
    let y0 = a.year + years;
    if beyond(y0, a.code.cmp(&b.code), a.day) {
        return true;
    }
    let m0 = calendar::code_month_constrained(cal, y0, a.code).unwrap_or(1);
    let (y1, m1) = calendar::add_months(cal, y0, m0, months);
    beyond(y1, m1.cmp(&b.month), a.day)
}

/// CalendarDateUntil for a calendar without ISO 8601's months: the most whole years, then
/// months, that do not pass the end, from estimates checked one step each way.
fn nc_date_until(cal: Cal, one: &IsoDate, two: &IsoDate, sign: i64, largest: Unit) -> DateDur {
    let a = calendar::from_iso(cal, one);
    let b = calendar::from_iso(cal, two);
    let settle = |mut c: i64, f: &dyn Fn(i64) -> bool| -> i64 {
        if c * sign < 0 {
            c = 0;
        }
        while c != 0 && f(c) {
            c -= sign;
        }
        let mut guard = 0;
        while guard < 64 && !f(c + sign) {
            c += sign;
            guard += 1;
        }
        c
    };
    let mut years = 0;
    if largest == YEAR {
        years = settle(b.year - a.year, &|k| nc_surpasses(cal, sign, &a, &b, k, 0));
    }
    let y0 = a.year + years;
    let m0 = calendar::code_month_constrained(cal, y0, a.code).unwrap_or(1);
    let mut months = 0;
    if largest <= MONTH {
        let est = calendar::month_index(cal, b.year, b.month) - calendar::month_index(cal, y0, m0);
        months = settle(est, &|k| nc_surpasses(cal, sign, &a, &b, years, k));
    }
    let (y1, m1) = calendar::add_months(cal, y0, m0, months);
    let day = a.day.min(calendar::days_in_month(cal, y1, m1));
    let reg = calendar::to_iso(cal, y1, m1, day);
    let dd = two.epoch_days() - reg.epoch_days();
    let (weeks, days) = if largest == WEEK { (dd / 7, dd % 7) } else { (0, dd) };
    DateDur { y: years, m: months, w: weeks, d: days }
}

/// CalendarDateUntil (the loops of the specification, each worked out at once).
pub fn calendar_date_until(cal: Cal, one: &IsoDate, two: &IsoDate, largest: Unit) -> DateDur {
    if !calendar::is_iso_like(cal) && largest <= MONTH {
        let sign: i64 = match one.cmp(two) {
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Greater => -1,
            std::cmp::Ordering::Equal => return DateDur::default(),
        };
        return nc_date_until(cal, one, two, sign, largest);
    }
    let sign: i64 = match one.cmp(two) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Greater => -1,
        std::cmp::Ordering::Equal => return DateDur::default(),
    };
    let mut years = 0;
    if largest == YEAR {
        let mut c = two.year - one.year;
        if c != 0 && surpasses(sign, one, two, c, 0) {
            c -= sign;
        }
        years = c;
    }
    let mut months = 0;
    if largest <= MONTH {
        let base = (one.year + years) * 12 + one.month - 1;
        let target = two.year * 12 + two.month - 1;
        let mut c = target - base;
        if c != 0 && surpasses(sign, one, two, years, c) {
            c -= sign;
        }
        months = c;
    }
    let (y, m) = balance_year_month(one.year + years, one.month + months);
    let reg = IsoDate::new(y, m, one.day.min(days_in_month(y, m)));
    let dd = two.epoch_days() - reg.epoch_days();
    let (weeks, days) = if largest == WEEK { (dd / 7, dd % 7) } else { (0, dd) };
    DateDur { y: years, m: months, w: weeks, d: days }
}

/// AddTime: (days carried, the new time).
pub fn add_time(t: &Time, d: i128) -> (i64, Time) {
    Time::from_ns(t.total_ns() + d)
}

/// DifferenceISODateTime.
pub fn difference_iso_datetime(agent: &mut Agent, one: &DateTime, two: &DateTime, cal: Cal, largest: Unit) -> JsResult<Internal> {
    let mut time = two.time.total_ns() - one.time.total_ns();
    let time_sign = time.signum() as i32;
    let date_sign = match two.date.cmp(&one.date) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
        _ => 0,
    };
    let mut adjusted = two.date;
    if time_sign != 0 && time_sign == -date_sign {
        adjusted = balance_date(adjusted.year, adjusted.month, adjusted.day + time_sign as i64);
        time = add_24h_days(agent, time, -time_sign as i64)?;
    }
    let date_largest = largest.min(DAY);
    let mut dd = calendar_date_until(cal, &one.date, &adjusted, date_largest);
    if date_largest != largest {
        time = add_24h_days(agent, time, dd.d)?;
        dd.d = 0;
    }
    Ok(Internal { date: dd, time })
}

/// DifferencePlainDateTimeWithRounding.
#[allow(clippy::too_many_arguments)]
pub fn difference_plain_rounding(
    agent: &mut Agent,
    one: &DateTime,
    two: &DateTime,
    cal: Cal,
    largest: Unit,
    inc: i128,
    smallest: Unit,
    mode: RoundingMode,
) -> JsResult<Internal> {
    if one == two {
        return Ok(Internal::default());
    }
    if !datetime_within_limits(one) || !datetime_within_limits(two) {
        return Err(agent.range_error("The date-time is outside the range Temporal allows"));
    }
    let diff = difference_iso_datetime(agent, one, two, cal, largest)?;
    if smallest == NANOSECOND && inc == 1 {
        return Ok(diff);
    }
    let dest = utc_ns(two);
    round_relative(agent, diff, utc_ns(one), dest, one, None, cal, largest, inc, smallest, mode)
}

/// DifferencePlainDateTimeWithTotal.
pub fn difference_plain_total(agent: &mut Agent, one: &DateTime, two: &DateTime, cal: Cal, unit: Unit) -> JsResult<f64> {
    if one == two {
        return Ok(0.0);
    }
    if !datetime_within_limits(one) || !datetime_within_limits(two) {
        return Err(agent.range_error("The date-time is outside the range Temporal allows"));
    }
    let diff = difference_iso_datetime(agent, one, two, cal, unit)?;
    if unit == NANOSECOND {
        return Ok(diff.time as f64);
    }
    let dest = utc_ns(two);
    total_relative(agent, diff, utc_ns(one), dest, one, None, cal, unit)
}

/// DifferenceZonedDateTime.
pub fn difference_zoned(agent: &mut Agent, ns1: i128, ns2: i128, zone: &Zone, cal: Cal, largest: Unit) -> JsResult<Internal> {
    if ns1 == ns2 {
        return Ok(Internal::default());
    }
    let start = datetime_in_zone(zone, ns1);
    let end = datetime_in_zone(zone, ns2);
    if start.date == end.date {
        return Ok(Internal { date: DateDur::default(), time: ns2 - ns1 });
    }
    let sign: i64 = if ns2 - ns1 < 0 { -1 } else { 1 };
    let max_correction = if sign == 1 { 2 } else { 1 };
    let mut correction = 0;
    let time = end.time.total_ns() - start.time.total_ns();
    if time.signum() as i64 == -sign {
        correction += 1;
    }
    let mut found = None;
    while correction <= max_correction {
        let idate = balance_date(end.date.year, end.date.month, end.date.day - correction * sign);
        let idt = DateTime { date: idate, time: start.time };
        let ins = epoch_ns_for(agent, zone, &idt, Disambiguation::Compatible)?;
        let t = ns2 - ins;
        correction += 1;
        if t.signum() as i64 != -sign {
            found = Some((idt, t));
            break;
        }
    }
    let Some((idt, t)) = found else {
        return Err(agent.range_error("The time zone's offsets give no answer"));
    };
    let dd = calendar_date_until(cal, &start.date, &idt.date, largest.min(DAY));
    Ok(Internal { date: dd, time: t })
}

/// DifferenceInstant.
pub fn difference_instant(agent: &mut Agent, ns1: i128, ns2: i128, inc: i128, smallest: Unit, mode: RoundingMode) -> JsResult<Internal> {
    let t = round_time_duration(agent, ns2 - ns1, inc, smallest, mode)?;
    Ok(Internal { date: DateDur::default(), time: t })
}

/// DifferenceZonedDateTimeWithRounding.
#[allow(clippy::too_many_arguments)]
pub fn difference_zoned_rounding(
    agent: &mut Agent,
    ns1: i128,
    ns2: i128,
    zone: &Zone,
    cal: Cal,
    largest: Unit,
    inc: i128,
    smallest: Unit,
    mode: RoundingMode,
) -> JsResult<Internal> {
    if largest >= HOUR {
        return difference_instant(agent, ns1, ns2, inc, smallest, mode);
    }
    let diff = difference_zoned(agent, ns1, ns2, zone, cal, largest)?;
    if smallest == NANOSECOND && inc == 1 {
        return Ok(diff);
    }
    let dt = datetime_in_zone(zone, ns1);
    round_relative(agent, diff, ns1, ns2, &dt, Some(zone), cal, largest, inc, smallest, mode)
}

/// DifferenceZonedDateTimeWithTotal.
pub fn difference_zoned_total(agent: &mut Agent, ns1: i128, ns2: i128, zone: &Zone, cal: Cal, unit: Unit) -> JsResult<f64> {
    if unit >= HOUR {
        return Ok(total_time(ns2 - ns1, unit));
    }
    let diff = difference_zoned(agent, ns1, ns2, zone, cal, unit)?;
    let dt = datetime_in_zone(zone, ns1);
    total_relative(agent, diff, ns1, ns2, &dt, Some(zone), cal, unit)
}

// ---------------------------------------------------------------------------- rounding relative to a date

struct Nudge {
    duration: Internal,
    nudged: i128,
    expanded: bool,
}

fn epoch_of(agent: &mut Agent, zone: Option<&Zone>, dt: &DateTime) -> JsResult<i128> {
    match zone {
        None => Ok(utc_ns(dt)),
        Some(z) => epoch_ns_for(agent, z, dt, Disambiguation::Compatible),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unsigned {
    Zero,
    Infinity,
    HalfZero,
    HalfInfinity,
    HalfEven,
}

fn unsigned_mode(mode: RoundingMode, negative: bool) -> Unsigned {
    use RoundingMode::*;
    match (mode, negative) {
        (Ceil, false) | (Floor, true) | (Expand, _) => Unsigned::Infinity,
        (Ceil, true) | (Floor, false) | (Trunc, _) => Unsigned::Zero,
        (HalfCeil, false) | (HalfFloor, true) | (HalfExpand, _) => Unsigned::HalfInfinity,
        (HalfCeil, true) | (HalfFloor, false) | (HalfTrunc, _) => Unsigned::HalfZero,
        (HalfEven, _) => Unsigned::HalfEven,
    }
}

/// NudgeToCalendarUnit: the nudge, and the total as a fraction (numerator, denominator).
#[allow(clippy::too_many_arguments)]
fn nudge_calendar(
    agent: &mut Agent,
    sign: i64,
    d: &Internal,
    origin: i128,
    dest: i128,
    dt: &DateTime,
    zone: Option<&Zone>,
    cal: Cal,
    inc: i64,
    unit: Unit,
    mode: RoundingMode,
) -> JsResult<(Nudge, i128, i128)> {
    let trunc = |x: i64| -> i64 { (x / inc) * inc };
    let (r1, _r2, start_d, end_d) = match unit {
        0 => {
            let r1 = trunc(d.date.y);
            let r2 = r1 + inc * sign;
            (r1, r2, date_dur(agent, r1, 0, 0, 0)?, date_dur(agent, r2, 0, 0, 0)?)
        }
        1 => {
            let r1 = trunc(d.date.m);
            let r2 = r1 + inc * sign;
            (r1, r2, date_dur(agent, d.date.y, r1, 0, 0)?, date_dur(agent, d.date.y, r2, 0, 0)?)
        }
        2 => {
            let ym = date_dur(agent, d.date.y, d.date.m, 0, 0)?;
            let weeks_start = calendar_date_add(agent, cal, &dt.date, &ym, false)?;
            let weeks_end = IsoDate::from_epoch_days(weeks_start.epoch_days() + d.date.d);
            let until = calendar_date_until(cal, &weeks_start, &weeks_end, WEEK);
            let r1 = trunc(d.date.w + until.w);
            let r2 = r1 + inc * sign;
            (r1, r2, date_dur(agent, d.date.y, d.date.m, r1, 0)?, date_dur(agent, d.date.y, d.date.m, r2, 0)?)
        }
        _ => {
            let r1 = trunc(d.date.d);
            let r2 = r1 + inc * sign;
            (r1, r2, date_dur(agent, d.date.y, d.date.m, d.date.w, r1)?, date_dur(agent, d.date.y, d.date.m, d.date.w, r2)?)
        }
    };
    let (mut r1, mut start_d, mut end_d) = (r1, start_d, end_d);
    let mut shifted = false;
    let start = calendar_date_add(agent, cal, &dt.date, &start_d, false)?;
    let end = calendar_date_add(agent, cal, &dt.date, &end_d, false)?;
    // No date added: the start is the origin itself (in a repeated hour the wall clock
    // would name the other instant; proposal-temporal #3149).
    let mut start_ns = if start_d.sign() == 0 { origin } else { epoch_of(agent, zone, &DateTime { date: start, time: dt.time })? };
    let mut end_ns = epoch_of(agent, zone, &DateTime { date: end, time: dt.time })?;
    // A month or year added to the end of a month is constrained, so the difference can
    // reach past the window's end (proposal-temporal #3168): the window moves on by one.
    if (sign == 1 && dest > end_ns) || (sign == -1 && dest < end_ns) {
        let step = inc * sign;
        shifted = true;
        r1 += step;
        start_d = end_d;
        end_d = match unit {
            0 => DateDur { y: end_d.y + step, ..end_d },
            1 => DateDur { m: end_d.m + step, ..end_d },
            2 => DateDur { w: end_d.w + step, ..end_d },
            _ => DateDur { d: end_d.d + step, ..end_d },
        };
        let end_d2 = date_dur(agent, end_d.y, end_d.m, end_d.w, end_d.d)?;
        end_d = end_d2;
        start_ns = end_ns;
        let end = calendar_date_add(agent, cal, &dt.date, &end_d, false)?;
        end_ns = epoch_of(agent, zone, &DateTime { date: end, time: dt.time })?;
    }
    let ok = if sign == 1 { start_ns <= dest && dest <= end_ns } else { end_ns <= dest && dest <= start_ns };
    if !ok || start_ns == end_ns {
        return Err(agent.range_error("The duration cannot be rounded from this starting point"));
    }
    let span = end_ns - start_ns;
    let part = dest - start_ns;
    // total = r1 + sign * inc * part / span
    let num = r1 as i128 * span + sign as i128 * inc as i128 * part;
    let den = span;
    // The unsigned rounding: compare the progress with the half.
    let p = (inc as i128 * part).abs();
    let q = span.abs();
    let rounded_is_r2 = if part == span {
        true
    } else if p == 0 {
        false
    } else {
        match unsigned_mode(mode, sign < 0) {
            Unsigned::Zero => false,
            Unsigned::Infinity => true,
            u => {
                let twice = 2 * p;
                let half = inc as i128 * q;
                if twice < half {
                    false
                } else if twice > half {
                    true
                } else {
                    match u {
                        Unsigned::HalfZero => false,
                        Unsigned::HalfInfinity => true,
                        _ => (r1.abs() / inc) % 2 != 0,
                    }
                }
            }
        }
    };
    let nudge = if rounded_is_r2 {
        Nudge { duration: Internal { date: end_d, time: 0 }, nudged: end_ns, expanded: true }
    } else {
        Nudge { duration: Internal { date: start_d, time: 0 }, nudged: start_ns, expanded: shifted }
    };
    Ok((nudge, num, den))
}

/// NudgeToZonedTime.
#[allow(clippy::too_many_arguments)]
fn nudge_zoned_time(
    agent: &mut Agent,
    sign: i64,
    d: &Internal,
    dt: &DateTime,
    zone: &Zone,
    cal: Cal,
    inc: i128,
    unit: Unit,
    mode: RoundingMode,
) -> JsResult<Nudge> {
    let start = calendar_date_add(agent, cal, &dt.date, &d.date, false)?;
    let end = balance_date(start.year, start.month, start.day + sign);
    let start_ns = epoch_ns_for(agent, zone, &DateTime { date: start, time: dt.time }, Disambiguation::Compatible)?;
    let end_ns = epoch_ns_for(agent, zone, &DateTime { date: end, time: dt.time }, Disambiguation::Compatible)?;
    let day_span = end_ns - start_ns;
    if day_span.signum() as i64 != sign {
        return Err(agent.range_error("The time zone's day has no length"));
    }
    let len = unit_ns(unit) * inc;
    let mut rounded = round_time_to_increment(agent, d.time, len, mode)?;
    let beyond = rounded - day_span;
    let (expanded, delta, nudged) = if beyond.signum() as i64 != -sign {
        rounded = round_time_to_increment(agent, beyond, len, mode)?;
        (true, sign, rounded + end_ns)
    } else {
        (false, 0, rounded + start_ns)
    };
    let date = date_dur(agent, d.date.y, d.date.m, d.date.w, d.date.d + delta)?;
    Ok(Nudge { duration: Internal { date, time: rounded }, nudged, expanded })
}

/// NudgeToDayOrTime.
fn nudge_day_or_time(
    agent: &mut Agent,
    d: &Internal,
    dest: i128,
    largest: Unit,
    inc: i128,
    smallest: Unit,
    mode: RoundingMode,
) -> JsResult<Nudge> {
    let time = add_24h_days(agent, d.time, d.date.d)?;
    let rounded = round_time_to_increment(agent, time, unit_ns(smallest) * inc, mode)?;
    let diff = rounded - time;
    let whole = time / NS_PER_DAY;
    let rounded_whole = rounded / NS_PER_DAY;
    let delta = rounded_whole - whole;
    let expanded = delta != 0 && delta.signum() == time.signum();
    let nudged = diff + dest;
    let (days, remainder) = if largest <= DAY { (rounded_whole as i64, rounded - rounded_whole * NS_PER_DAY) } else { (0, rounded) };
    let date = date_dur(agent, d.date.y, d.date.m, d.date.w, days)?;
    Ok(Nudge { duration: Internal { date, time: remainder }, nudged, expanded })
}

/// BubbleRelativeDuration.
#[allow(clippy::too_many_arguments)]
fn bubble(
    agent: &mut Agent,
    sign: i64,
    mut d: Internal,
    nudged: i128,
    dt: &DateTime,
    zone: Option<&Zone>,
    cal: Cal,
    largest: Unit,
    smallest: Unit,
) -> JsResult<Internal> {
    if smallest == largest {
        return Ok(d);
    }
    let mut unit = smallest as i64 - 1;
    while unit >= largest as i64 {
        let u = unit as usize;
        if u != WEEK || largest == WEEK {
            let end_d = match u {
                0 => date_dur(agent, d.date.y + sign, 0, 0, 0)?,
                1 => date_dur(agent, d.date.y, d.date.m + sign, 0, 0)?,
                _ => date_dur(agent, d.date.y, d.date.m, d.date.w + sign, 0)?,
            };
            let end = calendar_date_add(agent, cal, &dt.date, &end_d, false)?;
            let end_ns = epoch_of(agent, zone, &DateTime { date: end, time: dt.time })?;
            let beyond = nudged - end_ns;
            if beyond.signum() as i64 != -sign {
                d = Internal { date: end_d, time: 0 };
            } else {
                break;
            }
        }
        unit -= 1;
    }
    Ok(d)
}

/// RoundRelativeDuration.
#[allow(clippy::too_many_arguments)]
pub fn round_relative(
    agent: &mut Agent,
    d: Internal,
    origin: i128,
    dest: i128,
    dt: &DateTime,
    zone: Option<&Zone>,
    cal: Cal,
    largest: Unit,
    inc: i128,
    smallest: Unit,
    mode: RoundingMode,
) -> JsResult<Internal> {
    let irregular = smallest <= WEEK || (zone.is_some() && smallest == DAY);
    let sign: i64 = if d.sign() < 0 { -1 } else { 1 };
    let nudge = if irregular {
        nudge_calendar(agent, sign, &d, origin, dest, dt, zone, cal, inc as i64, smallest, mode)?.0
    } else if let Some(z) = zone {
        nudge_zoned_time(agent, sign, &d, dt, z, cal, inc, smallest, mode)?
    } else {
        nudge_day_or_time(agent, &d, dest, largest, inc, smallest, mode)?
    };
    let mut out = nudge.duration;
    if nudge.expanded && smallest != WEEK {
        let start_unit = smallest.min(DAY);
        out = bubble(agent, sign, out, nudge.nudged, dt, zone, cal, largest, start_unit)?;
    }
    Ok(out)
}

/// TotalRelativeDuration.
pub fn total_relative(
    agent: &mut Agent,
    d: Internal,
    origin: i128,
    dest: i128,
    dt: &DateTime,
    zone: Option<&Zone>,
    cal: Cal,
    unit: Unit,
) -> JsResult<f64> {
    if unit <= WEEK || (zone.is_some() && unit == DAY) {
        let sign: i64 = if d.sign() < 0 { -1 } else { 1 };
        let (_, num, den) = nudge_calendar(agent, sign, &d, origin, dest, dt, zone, cal, 1, unit, RoundingMode::Trunc)?;
        return Ok(rational_to_f64(num, den));
    }
    let t = add_24h_days(agent, d.time, d.date.d)?;
    Ok(total_time(t, unit))
}

// ---------------------------------------------------------------------------- adding to instants

/// AddInstant.
pub fn add_instant(agent: &mut Agent, ns: i128, t: i128) -> JsResult<i128> {
    let r = ns + t;
    if !is_valid_epoch_ns(r) {
        return Err(agent.range_error("The instant is outside the range Temporal allows"));
    }
    Ok(r)
}

/// AddZonedDateTime.
pub fn add_zoned(agent: &mut Agent, ns: i128, zone: &Zone, cal: Cal, d: &Internal, reject: bool) -> JsResult<i128> {
    if d.date.sign() == 0 {
        return add_instant(agent, ns, d.time);
    }
    let dt = datetime_in_zone(zone, ns);
    let added = calendar_date_add(agent, cal, &dt.date, &d.date, reject)?;
    let idt = DateTime { date: added, time: dt.time };
    if !datetime_within_limits(&idt) {
        return Err(agent.range_error("The date-time is outside the range Temporal allows"));
    }
    let ins = epoch_ns_for(agent, zone, &idt, Disambiguation::Compatible)?;
    add_instant(agent, ins, d.time)
}

// ---------------------------------------------------------------------------- offsets

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OffsetBehaviour {
    Option,
    Exact,
    Wall,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OffsetOption {
    Prefer,
    Use,
    Ignore,
    Reject,
}

pub fn get_offset_option(agent: &mut Agent, o: ObjRef, default: &str) -> JsResult<OffsetOption> {
    let s = get_string_option(agent, o, "offset", &["prefer", "use", "ignore", "reject"], Some(default))?;
    Ok(match s.as_deref() {
        Some("prefer") => OffsetOption::Prefer,
        Some("use") => OffsetOption::Use,
        Some("ignore") => OffsetOption::Ignore,
        _ => OffsetOption::Reject,
    })
}

/// InterpretISODateTimeOffset (`time` None: the start of the day).
#[allow(clippy::too_many_arguments)]
pub fn interpret_offset(
    agent: &mut Agent,
    date: &IsoDate,
    time: Option<Time>,
    beh: OffsetBehaviour,
    offset_ns: i128,
    zone: &Zone,
    dis: Disambiguation,
    opt: OffsetOption,
    match_minutes: bool,
) -> JsResult<i128> {
    let Some(time) = time else {
        return start_of_day(agent, zone, date);
    };
    let dt = DateTime { date: *date, time };
    if beh == OffsetBehaviour::Wall || (beh == OffsetBehaviour::Option && opt == OffsetOption::Ignore) {
        return epoch_ns_for(agent, zone, &dt, dis);
    }
    if beh == OffsetBehaviour::Exact || (beh == OffsetBehaviour::Option && opt == OffsetOption::Use) {
        let b = from_utc_ns(utc_ns(&dt) - offset_ns);
        check_days_range(agent, &b.date)?;
        let ns = utc_ns(&b);
        if !is_valid_epoch_ns(ns) {
            return Err(agent.range_error("The instant is outside the range Temporal allows"));
        }
        return Ok(ns);
    }
    check_days_range(agent, date)?;
    let utc = utc_ns(&dt);
    let poss = possible_epoch_ns_checked(agent, zone, &dt)?;
    for c in &poss {
        let off = utc - c;
        if off == offset_ns {
            return Ok(*c);
        }
        if match_minutes && round_to_increment(off, 60_000_000_000, RoundingMode::HalfExpand) == offset_ns {
            return Ok(*c);
        }
    }
    if opt == OffsetOption::Reject {
        return Err(agent.range_error("The offset does not match the time zone"));
    }
    disambiguate(agent, &poss, zone, &dt, dis)
}

// ---------------------------------------------------------------------------- relativeTo

pub enum RelativeTo {
    None,
    Plain(IsoDate, Cal),
    Zoned(i128, Zone, Cal),
}

/// GetTemporalRelativeToOption.
pub fn relative_to_option(agent: &mut Agent, o: ObjRef) -> JsResult<RelativeTo> {
    let k = agent.heap.key("relativeTo");
    let v = agent.get_prop(o, k)?;
    if v.is_undefined() {
        return Ok(RelativeTo::None);
    }
    let mut beh = OffsetBehaviour::Option;
    let mut match_minutes = false;
    let (date, time, zone, offset, cal);
    if let Value::Object(obj) = v {
        match data_of(agent, v) {
            Some(TemporalData::Zoned(ns, z, c)) => return Ok(RelativeTo::Zoned(ns, z, c)),
            Some(TemporalData::PlainDate(d, c)) => return Ok(RelativeTo::Plain(d, c)),
            Some(TemporalData::PlainDateTime(dt, c)) => return Ok(RelativeTo::Plain(dt.date, c)),
            _ => {}
        }
        let c = calendar_with_iso_default(agent, obj)?;
        let f = prepare_fields(agent, c, obj, DATE_FIELDS, &[TIME_FIELDS, &[F::Offset, F::TimeZone]].concat(), Required::List(&[]))?;
        zone = f.time_zone.clone();
        offset = f.offset.clone();
        let dt = datetime_from_fields(agent, c, f, false)?;
        date = dt.date;
        time = Some(dt.time);
        cal = c;
        if offset.is_none() {
            beh = OffsetBehaviour::Wall;
        }
    } else {
        let Some(s) = rust_string(agent, v) else {
            return Err(agent.type_error("relativeTo must be a string or an object"));
        };
        let p = parse_iso(&s, Kind::DateTime)
            .or_else(|| parse_iso(&s, Kind::Zoned).filter(|p| p.tz.is_some()))
            .ok_or_else(|| agent.range_error(&format!("Invalid relativeTo: {}", short(&s))))?;
        match &p.tz {
            None => zone = None,
            Some(tz) => {
                zone = Some(zone_from_identifier(tz).ok_or_else(|| agent.range_error(&format!("Invalid time zone: {}", short(tz))))?);
                if p.z {
                    beh = OffsetBehaviour::Exact;
                } else if p.offset.is_none() {
                    beh = OffsetBehaviour::Wall;
                }
                match_minutes = true;
            }
        }
        offset = p.offset.map(|(ns, _)| format_offset_ns(ns));
        if p.offset.is_some_and(|(_, sub)| sub) {
            match_minutes = false;
        }
        cal = parsed_calendar(agent, &p)?;
        date = p.date.unwrap_or_default();
        time = p.time;
    }
    let Some(zone) = zone else {
        if !date_within_limits(&date) {
            return Err(agent.range_error("relativeTo is outside the range Temporal allows"));
        }
        return Ok(RelativeTo::Plain(date, cal));
    };
    let offset_ns = if beh == OffsetBehaviour::Option { offset.as_deref().and_then(parse_offset_string).unwrap_or(0) } else { 0 };
    let ns = interpret_offset(
        agent,
        &date,
        time,
        beh,
        offset_ns,
        &zone,
        Disambiguation::Compatible,
        OffsetOption::Reject,
        match_minutes,
    )?;
    Ok(RelativeTo::Zoned(ns, zone, cal))
}

// ---------------------------------------------------------------------------- ToTemporalDuration

const DUR_NAMES: [&str; 10] =
    ["years", "months", "weeks", "days", "hours", "minutes", "seconds", "milliseconds", "microseconds", "nanoseconds"];

/// ToTemporalPartialDurationRecord: the fields in alphabetical order.
fn partial_duration(agent: &mut Agent, v: Value) -> JsResult<[Option<f64>; 10]> {
    let Value::Object(o) = v else {
        return Err(agent.type_error("A duration-like object is required"));
    };
    let order = [3usize, 4, 8, 7, 5, 1, 9, 6, 2, 0];
    let mut out = [None; 10];
    let mut any = false;
    for i in order {
        let k = agent.heap.key(DUR_NAMES[i]);
        let x = agent.get_prop(o, k)?;
        if !x.is_undefined() {
            any = true;
            out[i] = Some(to_integer_if_integral(agent, x, DUR_NAMES[i])?);
        }
    }
    if !any {
        return Err(agent.type_error("The object has none of a duration's properties"));
    }
    Ok(out)
}

/// ToTemporalDuration.
pub fn to_duration(agent: &mut Agent, v: Value) -> JsResult<Dur> {
    if let Some(TemporalData::Duration(d)) = data_of(agent, v) {
        return Ok(d);
    }
    if !matches!(v, Value::Object(_)) {
        let Some(s) = rust_string(agent, v) else {
            return Err(agent.type_error("A duration must be a string or an object"));
        };
        let d = parse_duration(&s).ok_or_else(|| agent.range_error(&format!("Invalid duration: {}", short(&s))))?;
        if !is_valid(&d) {
            return Err(agent.range_error("The duration is not valid"));
        }
        return Ok(d);
    }
    let p = partial_duration(agent, v)?;
    let d: Dur = std::array::from_fn(|i| p[i].unwrap_or(0.0));
    if !is_valid(&d) {
        return Err(agent.range_error("The duration is not valid"));
    }
    Ok(d)
}

pub fn negate(d: &Dur) -> Dur {
    std::array::from_fn(|i| -d[i] + 0.0)
}

// ---------------------------------------------------------------------------- difference settings

pub struct Settings {
    pub largest: Unit,
    pub smallest: Unit,
    pub inc: i128,
    pub mode: RoundingMode,
}

/// GetDifferenceSettings.
pub fn difference_settings(
    agent: &mut Agent,
    since: bool,
    o: ObjRef,
    group: UnitGroup,
    disallowed: &[Unit],
    fallback_smallest: Unit,
    default_largest: Unit,
) -> JsResult<Settings> {
    let largest = get_unit_option(agent, o, "largestUnit")?;
    let inc = get_rounding_increment(agent, o)?;
    let mut mode = get_rounding_mode(agent, o, RoundingMode::Trunc)?;
    let smallest = get_unit_option(agent, o, "smallestUnit")?;
    check_unit_group(agent, "largestUnit", largest, group, true, false)?;
    check_unit_group(agent, "smallestUnit", smallest, group, false, false)?;
    let largest = largest.unwrap_or(None);
    if let Some(l) = largest {
        if disallowed.contains(&l) {
            return Err(agent.range_error(&format!("largestUnit {} is not allowed", UNITS[l])));
        }
    }
    if let Some(Some(s)) = smallest {
        if disallowed.contains(&s) {
            return Err(agent.range_error(&format!("smallestUnit {} is not allowed", UNITS[s])));
        }
    }
    if since {
        mode = mode.negate();
    }
    let smallest = smallest.flatten().unwrap_or(fallback_smallest);
    let largest = largest.unwrap_or(default_largest.min(smallest));
    if largest > smallest {
        return Err(agent.range_error("largestUnit must not be smaller than smallestUnit"));
    }
    if let Some(max) = max_increment(smallest) {
        validate_increment(agent, inc, max, false)?;
    }
    Ok(Settings { largest, smallest, inc, mode })
}

// ---------------------------------------------------------------------------- Temporal.Duration

fn this_duration(agent: &mut Agent, this: Value, what: &str) -> JsResult<Dur> {
    match data_of(agent, this) {
        Some(TemporalData::Duration(d)) => Ok(d),
        _ => Err(agent.type_error(&format!("Temporal.Duration.prototype.{what} called on an object that is not a Duration"))),
    }
}

fn ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    need_new(agent, nt, "Duration")?;
    let mut d = [0f64; 10];
    for (i, item) in d.iter_mut().enumerate() {
        let v = arg(args, i);
        if !v.is_undefined() {
            *item = to_integer_if_integral(agent, v, DUR_NAMES[i])?;
        }
    }
    new_duration(agent, d, nt)
}

fn from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = to_duration(agent, arg(args, 0))?;
    new_duration(agent, d, None)
}

fn compare(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let one = to_duration(agent, arg(args, 0))?;
    let two = to_duration(agent, arg(args, 1))?;
    let o = options_object(agent, arg(args, 2))?;
    let rel = relative_to_option(agent, o)?;
    if one == two {
        return Ok(Value::Number(0.0));
    }
    let l1 = default_largest_unit(&one);
    let l2 = default_largest_unit(&two);
    let d1 = to_internal(&one);
    let d2 = to_internal(&two);
    if let RelativeTo::Zoned(ns, zone, cal) = &rel {
        if l1 <= DAY || l2 <= DAY {
            let a = add_zoned(agent, *ns, zone, cal, &d1, false)?;
            let b = add_zoned(agent, *ns, zone, cal, &d2, false)?;
            return Ok(Value::Number(a.cmp(&b) as i32 as f64));
        }
    }
    let (days1, days2) = if l1 <= WEEK || l2 <= WEEK {
        let RelativeTo::Plain(date, cal) = &rel else {
            return Err(agent.range_error("Comparing durations with years, months or weeks needs relativeTo"));
        };
        (date_duration_days(agent, &d1.date, date, cal)?, date_duration_days(agent, &d2.date, date, cal)?)
    } else {
        (one[3] as i64, two[3] as i64)
    };
    let t1 = add_24h_days(agent, d1.time, days1)?;
    let t2 = add_24h_days(agent, d2.time, days2)?;
    Ok(Value::Number(t1.cmp(&t2) as i32 as f64))
}

/// DateDurationDays.
fn date_duration_days(agent: &mut Agent, dd: &DateDur, rel: &IsoDate, cal: Cal) -> JsResult<i64> {
    let ymw = DateDur { d: 0, ..*dd };
    if ymw.sign() == 0 {
        return Ok(dd.d);
    }
    let later = calendar_date_add(agent, cal, rel, &ymw, false)?;
    Ok(dd.d + later.epoch_days() - rel.epoch_days())
}

macro_rules! dur_getters {
    ($($fname:ident = $i:expr, $name:literal);* $(;)?) => {
        $( fn $fname(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            let d = this_duration(agent, this, $name)?;
            Ok(Value::Number(d[$i]))
        } )*
    };
}
dur_getters! {
    g_years = 0, "years"; g_months = 1, "months"; g_weeks = 2, "weeks"; g_days = 3, "days";
    g_hours = 4, "hours"; g_minutes = 5, "minutes"; g_seconds = 6, "seconds";
    g_ms = 7, "milliseconds"; g_us = 8, "microseconds"; g_ns = 9, "nanoseconds";
}

fn g_sign(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "sign")?;
    Ok(Value::Number(dur_sign(&d) as f64))
}

fn g_blank(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "blank")?;
    Ok(Value::Bool(dur_sign(&d) == 0))
}

fn with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "with")?;
    let p = partial_duration(agent, arg(args, 0))?;
    let r: Dur = std::array::from_fn(|i| p[i].unwrap_or(d[i]));
    new_duration(agent, r, None)
}

fn negated(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "negated")?;
    new_duration(agent, negate(&d), None)
}

fn abs(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "abs")?;
    new_duration(agent, std::array::from_fn(|i| d[i].abs()), None)
}

fn add_durations(agent: &mut Agent, this: Value, args: &[Value], sign: f64, what: &str) -> JsResult<Value> {
    let d = this_duration(agent, this, what)?;
    let mut other = to_duration(agent, arg(args, 0))?;
    if sign < 0.0 {
        other = negate(&other);
    }
    let largest = default_largest_unit(&d).min(default_largest_unit(&other));
    if largest <= WEEK {
        return Err(agent.range_error("Durations with years, months or weeks cannot be added without a starting point"));
    }
    let a = to_internal_24h(agent, &d)?;
    let b = to_internal_24h(agent, &other)?;
    let t = add_time_durations(agent, a.time, b.time)?;
    let r = from_internal(agent, &Internal { date: DateDur::default(), time: t }, largest)?;
    new_duration(agent, r, None)
}

fn add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    add_durations(agent, this, args, 1.0, "add")
}

fn subtract(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    add_durations(agent, this, args, -1.0, "subtract")
}

fn round(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "round")?;
    let o = round_to_options(agent, arg(args, 0), "smallestUnit")?;
    let largest_opt = get_unit_option(agent, o, "largestUnit")?;
    let rel = relative_to_option(agent, o)?;
    let inc = get_rounding_increment(agent, o)?;
    let mode = get_rounding_mode(agent, o, RoundingMode::HalfExpand)?;
    let smallest_opt = get_unit_option(agent, o, "smallestUnit")?;
    check_unit_group(agent, "largestUnit", largest_opt, UnitGroup::DateTime, true, false)?;
    check_unit_group(agent, "smallestUnit", smallest_opt, UnitGroup::DateTime, false, false)?;
    let smallest_present = smallest_opt.is_some();
    let smallest = smallest_opt.flatten().unwrap_or(NANOSECOND);
    let existing = default_largest_unit(&d);
    let default_largest = existing.min(smallest);
    let largest_present = largest_opt.is_some();
    let largest = match largest_opt {
        None | Some(None) => default_largest,
        Some(Some(u)) => u,
    };
    if !smallest_present && !largest_present {
        return Err(agent.range_error("round() needs smallestUnit or largestUnit"));
    }
    if largest > smallest {
        return Err(agent.range_error("largestUnit must not be smaller than smallestUnit"));
    }
    if let Some(max) = max_increment(smallest) {
        validate_increment(agent, inc, max, false)?;
    }
    if inc > 1 && largest != smallest && smallest <= DAY {
        return Err(agent.range_error("A roundingIncrement above 1 needs largestUnit equal to smallestUnit for date units"));
    }
    match rel {
        RelativeTo::Zoned(ns, zone, cal) => {
            let i = to_internal(&d);
            let target = add_zoned(agent, ns, &zone, cal, &i, false)?;
            let r = difference_zoned_rounding(agent, ns, target, &zone, cal, largest, inc, smallest, mode)?;
            let l = if largest <= DAY { HOUR } else { largest };
            let out = from_internal(agent, &r, l)?;
            new_duration(agent, out, None)
        }
        RelativeTo::Plain(date, cal) => {
            let i = to_internal_24h(agent, &d)?;
            let (days, time) = add_time(&Time::default(), i.time);
            let dd = date_dur(agent, i.date.y, i.date.m, i.date.w, days)?;
            let target = calendar_date_add(agent, cal, &date, &dd, false)?;
            let one = DateTime { date, time: Time::default() };
            let two = DateTime { date: target, time };
            let r = difference_plain_rounding(agent, &one, &two, cal, largest, inc, smallest, mode)?;
            let out = from_internal(agent, &r, largest)?;
            new_duration(agent, out, None)
        }
        RelativeTo::None => {
            if existing <= WEEK || largest <= WEEK {
                return Err(agent.range_error("Rounding years, months or weeks needs relativeTo"));
            }
            let i = to_internal_24h(agent, &d)?;
            let r = if smallest == DAY {
                let days = round_to_increment(i.time, inc * NS_PER_DAY, mode) / NS_PER_DAY;
                let dd = date_dur(agent, 0, 0, 0, days as i64)?;
                Internal { date: dd, time: 0 }
            } else {
                let t = round_time_duration(agent, i.time, inc, smallest, mode)?;
                Internal { date: DateDur::default(), time: t }
            };
            let out = from_internal(agent, &r, largest)?;
            new_duration(agent, out, None)
        }
    }
}

fn total(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "total")?;
    let o = round_to_options(agent, arg(args, 0), "unit")?;
    let rel = relative_to_option(agent, o)?;
    let unit = get_unit_option(agent, o, "unit")?;
    check_unit_group(agent, "unit", unit, UnitGroup::DateTime, false, false)?;
    let Some(Some(unit)) = unit else {
        return Err(agent.range_error("total() needs a unit"));
    };
    let t = match rel {
        RelativeTo::Zoned(ns, zone, cal) => {
            let i = to_internal(&d);
            let target = add_zoned(agent, ns, &zone, cal, &i, false)?;
            difference_zoned_total(agent, ns, target, &zone, cal, unit)?
        }
        RelativeTo::Plain(date, cal) => {
            let i = to_internal_24h(agent, &d)?;
            let (days, time) = add_time(&Time::default(), i.time);
            let dd = date_dur(agent, i.date.y, i.date.m, i.date.w, days)?;
            let target = calendar_date_add(agent, cal, &date, &dd, false)?;
            let one = DateTime { date, time: Time::default() };
            let two = DateTime { date: target, time };
            difference_plain_total(agent, &one, &two, cal, unit)?
        }
        RelativeTo::None => {
            let largest = default_largest_unit(&d);
            if largest <= WEEK || unit <= WEEK {
                return Err(agent.range_error("A total in years, months or weeks needs relativeTo"));
            }
            let i = to_internal_24h(agent, &d)?;
            total_time(i.time, unit)
        }
    };
    Ok(Value::Number(t))
}

fn int_str(x: f64) -> String {
    format!("{}", x.abs() as i128)
}

/// TemporalDurationToString.
pub fn duration_to_string(d: &Dur, digits: Option<u32>) -> String {
    let sign = dur_sign(d);
    let mut date = String::new();
    for (i, u) in ["Y", "M", "W", "D"].iter().enumerate() {
        if d[i] != 0.0 {
            date.push_str(&int_str(d[i]));
            date.push_str(u);
        }
    }
    let mut time = String::new();
    if d[4] != 0.0 {
        time.push_str(&int_str(d[4]));
        time.push('H');
    }
    if d[5] != 0.0 {
        time.push_str(&int_str(d[5]));
        time.push('M');
    }
    let zero_above = d[..6].iter().all(|v| *v == 0.0);
    let secs = d[6] as i128 * 1_000_000_000 + d[7] as i128 * 1_000_000 + d[8] as i128 * 1_000 + d[9] as i128;
    if secs != 0 || zero_above || digits.is_some() {
        let a = secs.abs();
        time.push_str(&(a / 1_000_000_000).to_string());
        time.push_str(&format_fraction((a % 1_000_000_000) as i64, digits));
        time.push('S');
    }
    let mut out = String::new();
    if sign < 0 {
        out.push('-');
    }
    out.push('P');
    out.push_str(&date);
    if !time.is_empty() {
        out.push('T');
        out.push_str(&time);
    }
    out
}

fn to_string_fn(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "toString")?;
    let o = options_object(agent, arg(args, 0))?;
    let digits = get_fractional_digits(agent, o)?;
    let mode = get_rounding_mode(agent, o, RoundingMode::Trunc)?;
    let smallest = get_unit_option(agent, o, "smallestUnit")?;
    check_unit_group(agent, "smallestUnit", smallest, UnitGroup::Time, false, false)?;
    let smallest = smallest.flatten();
    if matches!(smallest, Some(4) | Some(5)) {
        return Err(agent.range_error("smallestUnit must be seconds or smaller"));
    }
    let (prec, unit, inc) = seconds_precision(agent, smallest, digits)?;
    if unit == NANOSECOND && inc == 1 {
        let s = duration_to_string(&d, prec);
        return Ok(agent.string(&s));
    }
    let largest = default_largest_unit(&d);
    let i = to_internal(&d);
    let t = round_time_duration(agent, i.time, inc, unit, mode)?;
    let r = from_internal(agent, &Internal { date: i.date, time: t }, largest.min(6))?;
    let s = duration_to_string(&r, prec);
    Ok(agent.string(&s))
}

fn to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "toJSON")?;
    let s = duration_to_string(&d, None);
    Ok(agent.string(&s))
}

fn to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let d = this_duration(agent, this, "toLocaleString")?;
    match agent.intrinsics.intl_ctors[11] {
        Some(df) => {
            let f = agent.construct(Value::Object(df), &[arg(args, 0), arg(args, 1)], None)?;
            crate::builtins::intl::duration::format(agent, f, &[this], None)
        }
        None => {
            let s = duration_to_string(&d, None);
            Ok(agent.string(&s))
        }
    }
}

pub(crate) fn install(agent: &mut Agent, t: ObjRef) {
    temporal_class(
        agent,
        t,
        "Duration",
        ctor,
        0,
        &[("from", from, 1), ("compare", compare, 2)],
        &[
            ("with", with, 1),
            ("negated", negated, 0),
            ("abs", abs, 0),
            ("add", add, 1),
            ("subtract", subtract, 1),
            ("round", round, 1),
            ("total", total, 1),
            ("toString", to_string_fn, 0),
            ("toJSON", to_json, 0),
            ("toLocaleString", to_locale_string, 0),
            ("valueOf", value_of, 0),
        ],
        &[
            ("years", g_years),
            ("months", g_months),
            ("weeks", g_weeks),
            ("days", g_days),
            ("hours", g_hours),
            ("minutes", g_minutes),
            ("seconds", g_seconds),
            ("milliseconds", g_ms),
            ("microseconds", g_us),
            ("nanoseconds", g_ns),
            ("sign", g_sign),
            ("blank", g_blank),
        ],
        P_DURATION,
    );
}
