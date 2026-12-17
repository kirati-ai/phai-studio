//! Temporal.PlainDate, PlainTime, PlainDateTime, PlainYearMonth and PlainMonthDay: wall-clock
//! values with no time zone.

use super::core::*;
use super::duration::*;
use super::*;

// ---------------------------------------------------------------------------- conversions

fn overflow_of(agent: &mut Agent, options: Value) -> JsResult<bool> {
    let o = options_object(agent, options)?;
    get_overflow(agent, o)
}

/// ToTemporalDate.
pub fn to_date(agent: &mut Agent, v: Value, options: Value) -> JsResult<(IsoDate, Cal)> {
    if let Value::Object(o) = v {
        match data_of(agent, v) {
            Some(TemporalData::PlainDate(d, c)) => {
                overflow_of(agent, options)?;
                return Ok((d, c));
            }
            Some(TemporalData::Zoned(ns, z, c)) => {
                let dt = datetime_in_zone(&z, ns);
                overflow_of(agent, options)?;
                return Ok((dt.date, c));
            }
            Some(TemporalData::PlainDateTime(dt, c)) => {
                overflow_of(agent, options)?;
                return Ok((dt.date, c));
            }
            _ => {}
        }
        let cal = calendar_with_iso_default(agent, o)?;
        let f = prepare_fields(agent, cal, o, DATE_FIELDS, &[], Required::List(&[]))?;
        let reject = overflow_of(agent, options)?;
        let d = date_from_fields(agent, cal, f, reject)?;
        return Ok((d, cal));
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("A date must be a string or an object"));
    };
    let p = parse_iso(&s, Kind::DateTime).ok_or_else(|| agent.range_error(&format!("Invalid date: {}", short(&s))))?;
    let cal = parsed_calendar(agent, &p)?;
    overflow_of(agent, options)?;
    let d = p.date.unwrap_or_default();
    if !date_within_limits(&d) {
        return Err(agent.range_error("The date is outside the range Temporal allows"));
    }
    Ok((d, cal))
}

/// ToTemporalTimeRecord: hour, microsecond, millisecond, minute, nanosecond, second.
fn time_record(agent: &mut Agent, o: ObjRef) -> JsResult<[Option<f64>; 6]> {
    let order = [(0usize, "hour"), (4, "microsecond"), (3, "millisecond"), (1, "minute"), (5, "nanosecond"), (2, "second")];
    let mut out = [None; 6];
    let mut any = false;
    for (i, name) in order {
        let k = agent.heap.key(name);
        let v = agent.get_prop(o, k)?;
        if !v.is_undefined() {
            any = true;
            out[i] = Some(to_integer_with_truncation(agent, v, name)?);
        }
    }
    if !any {
        return Err(agent.type_error("The object has none of a time's properties"));
    }
    Ok(out)
}

/// ToTemporalTime.
pub fn to_time(agent: &mut Agent, v: Value, options: Value) -> JsResult<Time> {
    if let Value::Object(o) = v {
        match data_of(agent, v) {
            Some(TemporalData::PlainTime(t)) => {
                overflow_of(agent, options)?;
                return Ok(t);
            }
            Some(TemporalData::PlainDateTime(dt, _)) => {
                overflow_of(agent, options)?;
                return Ok(dt.time);
            }
            Some(TemporalData::Zoned(ns, z, _)) => {
                let dt = datetime_in_zone(&z, ns);
                overflow_of(agent, options)?;
                return Ok(dt.time);
            }
            _ => {}
        }
        let r = time_record(agent, o)?;
        let reject = overflow_of(agent, options)?;
        let t: [f64; 6] = std::array::from_fn(|i| r[i].unwrap_or(0.0));
        return regulate_time(agent, t, reject);
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("A time must be a string or an object"));
    };
    let p = parse_iso(&s, Kind::Time).ok_or_else(|| agent.range_error(&format!("Invalid time: {}", short(&s))))?;
    overflow_of(agent, options)?;
    Ok(p.time.unwrap_or_default())
}

/// ToTimeRecordOrMidnight.
pub fn time_or_midnight(agent: &mut Agent, v: Value) -> JsResult<Time> {
    if v.is_undefined() {
        return Ok(Time::default());
    }
    to_time(agent, v, Value::Undefined)
}

/// ToTemporalDateTime.
pub fn to_datetime(agent: &mut Agent, v: Value, options: Value) -> JsResult<(DateTime, Cal)> {
    if let Value::Object(o) = v {
        match data_of(agent, v) {
            Some(TemporalData::PlainDateTime(dt, c)) => {
                overflow_of(agent, options)?;
                return Ok((dt, c));
            }
            Some(TemporalData::Zoned(ns, z, c)) => {
                let dt = datetime_in_zone(&z, ns);
                overflow_of(agent, options)?;
                return Ok((dt, c));
            }
            Some(TemporalData::PlainDate(d, c)) => {
                overflow_of(agent, options)?;
                return Ok((DateTime { date: d, time: Time::default() }, c));
            }
            _ => {}
        }
        let cal = calendar_with_iso_default(agent, o)?;
        let f = prepare_fields(agent, cal, o, DATE_FIELDS, TIME_FIELDS, Required::List(&[]))?;
        let reject = overflow_of(agent, options)?;
        let dt = datetime_from_fields(agent, cal, f, reject)?;
        check_datetime(agent, &dt)?;
        return Ok((dt, cal));
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("A date-time must be a string or an object"));
    };
    let p = parse_iso(&s, Kind::DateTime).ok_or_else(|| agent.range_error(&format!("Invalid date-time: {}", short(&s))))?;
    let cal = parsed_calendar(agent, &p)?;
    overflow_of(agent, options)?;
    let dt = DateTime { date: p.date.unwrap_or_default(), time: p.time.unwrap_or_default() };
    check_datetime(agent, &dt)?;
    Ok((dt, cal))
}

pub fn check_datetime(agent: &mut Agent, dt: &DateTime) -> JsResult<()> {
    if !datetime_within_limits(dt) {
        return Err(agent.range_error("The date-time is outside the range Temporal allows"));
    }
    Ok(())
}

pub fn check_date(agent: &mut Agent, d: &IsoDate) -> JsResult<()> {
    if !date_within_limits(d) {
        return Err(agent.range_error("The date is outside the range Temporal allows"));
    }
    Ok(())
}

/// ToTemporalYearMonth.
pub fn to_year_month(agent: &mut Agent, v: Value, options: Value) -> JsResult<(IsoDate, Cal)> {
    if let Value::Object(o) = v {
        if let Some(TemporalData::PlainYearMonth(d, c)) = data_of(agent, v) {
            overflow_of(agent, options)?;
            return Ok((d, c));
        }
        let cal = calendar_with_iso_default(agent, o)?;
        let f = prepare_fields(agent, cal, o, &[F::Year, F::Month, F::MonthCode], &[], Required::List(&[]))?;
        let reject = overflow_of(agent, options)?;
        let d = year_month_from_fields(agent, cal, f, reject)?;
        return Ok((d, cal));
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("A year-month must be a string or an object"));
    };
    let p = parse_iso(&s, Kind::YearMonth)
        .filter(|p| !(p.no_day && p.calendar.as_deref().is_some_and(|c| !c.eq_ignore_ascii_case("iso8601"))))
        .ok_or_else(|| agent.range_error(&format!("Invalid year-month: {}", short(&s))))?;
    let cal = parsed_calendar(agent, &p)?;
    overflow_of(agent, options)?;
    let d = p.date.unwrap_or_default();
    if !year_month_within_limits(&d) {
        return Err(agent.range_error("The year and month are outside the range Temporal allows"));
    }
    let f = date_to_fields(cal, &d, FieldsType::YearMonth);
    let d = year_month_from_fields(agent, cal, f, false)?;
    Ok((d, cal))
}

/// ToTemporalMonthDay.
pub fn to_month_day(agent: &mut Agent, v: Value, options: Value) -> JsResult<(IsoDate, Cal)> {
    if let Value::Object(o) = v {
        if let Some(TemporalData::PlainMonthDay(d, c)) = data_of(agent, v) {
            overflow_of(agent, options)?;
            return Ok((d, c));
        }
        let cal = calendar_with_iso_default(agent, o)?;
        let f = prepare_fields(agent, cal, o, DATE_FIELDS, &[], Required::List(&[]))?;
        let reject = overflow_of(agent, options)?;
        let d = month_day_from_fields(agent, cal, f, reject)?;
        return Ok((d, cal));
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("A month-day must be a string or an object"));
    };
    let p = parse_iso(&s, Kind::MonthDay)
        .filter(|p| !(p.no_year && p.calendar.as_deref().is_some_and(|c| !c.eq_ignore_ascii_case("iso8601"))))
        .ok_or_else(|| agent.range_error(&format!("Invalid month-day: {}", short(&s))))?;
    let cal = parsed_calendar(agent, &p)?;
    overflow_of(agent, options)?;
    let d = p.date.unwrap_or_default();
    if cal == "iso8601" {
        return Ok((IsoDate::new(1972, d.month, d.day), cal));
    }
    check_date(agent, &d)?;
    let f = date_to_fields(cal, &d, FieldsType::MonthDay);
    let d = month_day_from_fields(agent, cal, f, false)?;
    Ok((d, cal))
}

fn ordering(o: std::cmp::Ordering) -> Value {
    Value::Number(o as i32 as f64)
}

fn str_val(agent: &mut Agent, s: String) -> JsResult<Value> {
    Ok(agent.string(&s))
}

fn ctor_calendar(agent: &mut Agent, v: Value) -> JsResult<Cal> {
    if v.is_undefined() {
        return Ok("iso8601");
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("A calendar must be a string"));
    };
    canonical_calendar(&s).ok_or_else(|| agent.range_error(&format!("Unknown calendar: {}", short(&s))))
}

fn int_arg(agent: &mut Agent, args: &[Value], i: usize, what: &str, default: f64) -> JsResult<f64> {
    let v = arg(args, i);
    if v.is_undefined() && !default.is_nan() {
        return Ok(default);
    }
    to_integer_with_truncation(agent, v, what)
}

// ---------------------------------------------------------------------------- PlainDate

fn this_date(agent: &mut Agent, this: Value, what: &str) -> JsResult<(IsoDate, Cal)> {
    match data_of(agent, this) {
        Some(TemporalData::PlainDate(d, c)) => Ok((d, c)),
        _ => Err(agent.type_error(&format!("Temporal.PlainDate.prototype.{what} called on an object that is not a PlainDate"))),
    }
}

pub fn new_date(agent: &mut Agent, d: IsoDate, cal: Cal, nt: Option<ObjRef>) -> JsResult<Value> {
    check_date(agent, &d)?;
    create(agent, TemporalData::PlainDate(d, cal), nt)
}

fn pd_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    need_new(agent, nt, "PlainDate")?;
    let y = int_arg(agent, args, 0, "year", f64::NAN)?;
    let m = int_arg(agent, args, 1, "month", f64::NAN)?;
    let d = int_arg(agent, args, 2, "day", f64::NAN)?;
    let cal = ctor_calendar(agent, arg(args, 3))?;
    if !(1.0..=12.0).contains(&m) || !(1.0..=31.0).contains(&d) || !is_valid_date(clamp_i(y), m as i64, d as i64) {
        return Err(agent.range_error("The date is not valid"));
    }
    new_date(agent, IsoDate::new(clamp_i(y), m as i64, d as i64), cal, nt)
}

fn pd_from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = to_date(agent, arg(args, 0), arg(args, 1))?;
    new_date(agent, d, c, None)
}

fn pd_compare(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (a, _) = to_date(agent, arg(args, 0), Value::Undefined)?;
    let (b, _) = to_date(agent, arg(args, 1), Value::Undefined)?;
    Ok(ordering(a.cmp(&b)))
}

fn pd_get(agent: &mut Agent, this: Value, field: &str) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, field)?;
    Ok(date_prop(agent, &d, c, field))
}

macro_rules! getters {
    ($extract:ident; $($fname:ident = $field:literal),* $(,)?) => {
        $( fn $fname(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            $extract(agent, this, $field)
        } )*
    };
}
pub(crate) use getters;

getters! { pd_get;
    pd_calendar_id = "calendarId", pd_era = "era", pd_era_year = "eraYear", pd_year = "year", pd_month = "month",
    pd_month_code = "monthCode", pd_day = "day", pd_day_of_week = "dayOfWeek", pd_day_of_year = "dayOfYear",
    pd_week_of_year = "weekOfYear", pd_year_of_week = "yearOfWeek", pd_days_in_week = "daysInWeek",
    pd_days_in_month = "daysInMonth", pd_days_in_year = "daysInYear", pd_months_in_year = "monthsInYear",
    pd_in_leap_year = "inLeapYear",
}

fn pd_to_year_month(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, "toPlainYearMonth")?;
    let f = date_to_fields(c, &d, FieldsType::Date);
    let r = year_month_from_fields(agent, c, f, false)?;
    create(agent, TemporalData::PlainYearMonth(r, c), None)
}

fn pd_to_month_day(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, "toPlainMonthDay")?;
    let f = date_to_fields(c, &d, FieldsType::Date);
    let r = month_day_from_fields(agent, c, f, false)?;
    create(agent, TemporalData::PlainMonthDay(r, c), None)
}

fn pd_add_sub(agent: &mut Agent, this: Value, args: &[Value], sign: i32, what: &str) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, what)?;
    let mut dur = to_duration(agent, arg(args, 0))?;
    if sign < 0 {
        dur = negate(&dur);
    }
    let dd = date_without_time(agent, &dur)?;
    let reject = overflow_of(agent, arg(args, 1))?;
    let r = calendar_date_add(agent, c, &d, &dd, reject)?;
    new_date(agent, r, c, None)
}

fn pd_add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pd_add_sub(agent, this, args, 1, "add")
}

fn pd_subtract(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pd_add_sub(agent, this, args, -1, "subtract")
}

fn pd_with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, "with")?;
    let o = partial_object(agent, arg(args, 0))?;
    let fields = date_to_fields(c, &d, FieldsType::Date);
    let partial = prepare_fields(agent, c, o, DATE_FIELDS, &[], Required::Partial)?;
    let merged = merge_fields(c, &fields, &partial);
    let reject = overflow_of(agent, arg(args, 1))?;
    let r = date_from_fields(agent, c, merged, reject)?;
    new_date(agent, r, c, None)
}

fn pd_with_calendar(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, _) = this_date(agent, this, "withCalendar")?;
    let c = to_calendar(agent, arg(args, 0))?;
    new_date(agent, d, c, None)
}

fn pd_diff(agent: &mut Agent, this: Value, args: &[Value], since: bool) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, if since { "since" } else { "until" })?;
    let (other, oc) = to_date(agent, arg(args, 0), Value::Undefined)?;
    if c != oc {
        return Err(agent.range_error("The dates are in different calendars"));
    }
    let o = options_object(agent, arg(args, 1))?;
    let s = difference_settings(agent, since, o, UnitGroup::Date, &[], DAY, DAY)?;
    if d == other {
        return new_duration(agent, [0.0; 10], None);
    }
    let dd = calendar_date_until(c, &d, &other, s.largest);
    let mut i = Internal { date: dd, time: 0 };
    if s.smallest != DAY || s.inc != 1 {
        let one = DateTime { date: d, time: Time::default() };
        let dest = utc_ns(&DateTime { date: other, time: Time::default() });
        i = round_relative(agent, i, utc_ns(&one), dest, &one, None, c, s.largest, s.inc, s.smallest, s.mode)?;
    }
    let mut r = from_internal(agent, &i, DAY)?;
    if since {
        r = negate(&r);
    }
    new_duration(agent, r, None)
}

fn pd_until(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pd_diff(agent, this, args, false)
}

fn pd_since(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pd_diff(agent, this, args, true)
}

fn pd_equals(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, "equals")?;
    let (o, oc) = to_date(agent, arg(args, 0), Value::Undefined)?;
    Ok(Value::Bool(d == o && c == oc))
}

fn pd_to_datetime(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, "toPlainDateTime")?;
    let t = time_or_midnight(agent, arg(args, 0))?;
    new_datetime(agent, DateTime { date: d, time: t }, c, None)
}

fn pd_to_zoned(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, "toZonedDateTime")?;
    let item = arg(args, 0);
    let (zone, time) = if let Value::Object(o) = item {
        let k = agent.heap.key("timeZone");
        let tzl = agent.get_prop(o, k)?;
        if tzl.is_undefined() {
            (to_time_zone(agent, item)?, Value::Undefined)
        } else {
            let z = to_time_zone(agent, tzl)?;
            let k = agent.heap.key("plainTime");
            (z, agent.get_prop(o, k)?)
        }
    } else {
        (to_time_zone(agent, item)?, Value::Undefined)
    };
    let ns = if time.is_undefined() {
        start_of_day(agent, &zone, &d)?
    } else {
        let t = to_time(agent, time, Value::Undefined)?;
        let dt = DateTime { date: d, time: t };
        check_datetime(agent, &dt)?;
        epoch_ns_for(agent, &zone, &dt, Disambiguation::Compatible)?
    };
    create(agent, TemporalData::Zoned(ns, zone, c), None)
}

fn pd_to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, "toString")?;
    let o = options_object(agent, arg(args, 0))?;
    let show = show_calendar_option(agent, o)?;
    str_val(agent, format!("{}{}", format_date(&d), calendar_annotation(c, &show)))
}

fn pd_to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_date(agent, this, "toJSON")?;
    str_val(agent, format!("{}{}", format_date(&d), calendar_annotation(c, "auto")))
}

fn pd_to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_date(agent, this, "toLocaleString")?;
    zoned::locale_string(agent, this, args, "date", "date")
}

// ---------------------------------------------------------------------------- PlainTime

fn this_time(agent: &mut Agent, this: Value, what: &str) -> JsResult<Time> {
    match data_of(agent, this) {
        Some(TemporalData::PlainTime(t)) => Ok(t),
        _ => Err(agent.type_error(&format!("Temporal.PlainTime.prototype.{what} called on an object that is not a PlainTime"))),
    }
}

fn pt_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    need_new(agent, nt, "PlainTime")?;
    let names = ["hour", "minute", "second", "millisecond", "microsecond", "nanosecond"];
    let mut v = [0f64; 6];
    for i in 0..6 {
        v[i] = int_arg(agent, args, i, names[i], 0.0)?;
    }
    let t = regulate_time(agent, v, true)?;
    create(agent, TemporalData::PlainTime(t), nt)
}

fn pt_from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = to_time(agent, arg(args, 0), arg(args, 1))?;
    create(agent, TemporalData::PlainTime(t), None)
}

fn pt_compare(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let a = to_time(agent, arg(args, 0), Value::Undefined)?;
    let b = to_time(agent, arg(args, 1), Value::Undefined)?;
    Ok(ordering(a.cmp(&b)))
}

fn pt_get(agent: &mut Agent, this: Value, field: &str) -> JsResult<Value> {
    let t = this_time(agent, this, field)?;
    Ok(time_prop(&t, field))
}

getters! { pt_get;
    pt_hour = "hour", pt_minute = "minute", pt_second = "second", pt_ms = "millisecond", pt_us = "microsecond", pt_ns = "nanosecond",
}

fn pt_add_sub(agent: &mut Agent, this: Value, args: &[Value], sign: i32, what: &str) -> JsResult<Value> {
    let t = this_time(agent, this, what)?;
    let mut d = to_duration(agent, arg(args, 0))?;
    if sign < 0 {
        d = negate(&d);
    }
    let i = to_internal(&d);
    let (_, r) = add_time(&t, i.time);
    create(agent, TemporalData::PlainTime(r), None)
}

fn pt_add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pt_add_sub(agent, this, args, 1, "add")
}

fn pt_subtract(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pt_add_sub(agent, this, args, -1, "subtract")
}

fn pt_with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = this_time(agent, this, "with")?;
    let o = partial_object(agent, arg(args, 0))?;
    let r = time_record(agent, o)?;
    let cur = [t.hour, t.minute, t.second, t.ms, t.us, t.ns];
    let v: [f64; 6] = std::array::from_fn(|i| r[i].unwrap_or(cur[i] as f64));
    let reject = overflow_of(agent, arg(args, 1))?;
    let n = regulate_time(agent, v, reject)?;
    create(agent, TemporalData::PlainTime(n), None)
}

fn pt_diff(agent: &mut Agent, this: Value, args: &[Value], since: bool) -> JsResult<Value> {
    let t = this_time(agent, this, if since { "since" } else { "until" })?;
    let other = to_time(agent, arg(args, 0), Value::Undefined)?;
    let o = options_object(agent, arg(args, 1))?;
    let s = difference_settings(agent, since, o, UnitGroup::Time, &[], NANOSECOND, HOUR)?;
    let d = other.total_ns() - t.total_ns();
    let d = round_time_duration(agent, d, s.inc, s.smallest, s.mode)?;
    let mut r = from_internal(agent, &Internal { date: DateDur::default(), time: d }, s.largest)?;
    if since {
        r = negate(&r);
    }
    new_duration(agent, r, None)
}

fn pt_until(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pt_diff(agent, this, args, false)
}

fn pt_since(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pt_diff(agent, this, args, true)
}

/// RoundTime: (days carried, the rounded time).
pub fn round_time(t: &Time, inc: i128, unit: Unit, mode: RoundingMode) -> (i64, Time) {
    let total = t.total_ns();
    // The part of the time at and below the unit (all of it for day and hour).
    let above: i128 = match unit {
        3 | 4 => 0,
        5 => t.hour as i128 * 3_600_000_000_000,
        6 => t.hour as i128 * 3_600_000_000_000 + t.minute as i128 * 60_000_000_000,
        _ => {
            let whole_s = (t.hour as i128 * 3600 + t.minute as i128 * 60 + t.second as i128) * 1_000_000_000;
            match unit {
                7 => whole_s,
                8 => whole_s + t.ms as i128 * 1_000_000,
                _ => whole_s + t.ms as i128 * 1_000_000 + t.us as i128 * 1000,
            }
        }
    };
    let quantity = total - above;
    let rounded = round_to_increment(quantity, inc * unit_ns(unit), mode);
    Time::from_ns(above + rounded)
}

fn pt_round(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = this_time(agent, this, "round")?;
    let o = round_to_options(agent, arg(args, 0), "smallestUnit")?;
    let inc = get_rounding_increment(agent, o)?;
    let mode = get_rounding_mode(agent, o, RoundingMode::HalfExpand)?;
    let smallest = get_unit_option(agent, o, "smallestUnit")?;
    check_unit_group(agent, "smallestUnit", smallest, UnitGroup::Time, false, false)?;
    let Some(Some(unit)) = smallest else {
        return Err(agent.range_error("smallestUnit is required"));
    };
    validate_increment(agent, inc, max_increment(unit).unwrap_or(1), false)?;
    let (_, r) = round_time(&t, inc, unit, mode);
    create(agent, TemporalData::PlainTime(r), None)
}

fn pt_equals(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = this_time(agent, this, "equals")?;
    let o = to_time(agent, arg(args, 0), Value::Undefined)?;
    Ok(Value::Bool(t == o))
}

/// The options of toString for a time: (digits, unit, increment, mode).
pub fn time_string_options(agent: &mut Agent, o: ObjRef) -> JsResult<(Option<u32>, Unit, i128, RoundingMode)> {
    let digits = get_fractional_digits(agent, o)?;
    let mode = get_rounding_mode(agent, o, RoundingMode::Trunc)?;
    let smallest = get_unit_option(agent, o, "smallestUnit")?;
    check_unit_group(agent, "smallestUnit", smallest, UnitGroup::Time, false, false)?;
    let smallest = smallest.flatten();
    if smallest == Some(HOUR) {
        return Err(agent.range_error("smallestUnit hour is not allowed here"));
    }
    let (p, u, i) = seconds_precision(agent, smallest, digits)?;
    Ok((p, u, i, mode))
}

fn pt_to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = this_time(agent, this, "toString")?;
    let o = options_object(agent, arg(args, 0))?;
    let (p, u, i, mode) = time_string_options(agent, o)?;
    let (_, r) = round_time(&t, i, u, mode);
    str_val(agent, format_time(&r, p))
}

fn pt_to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = this_time(agent, this, "toJSON")?;
    str_val(agent, format_time(&t, None))
}

fn pt_to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_time(agent, this, "toLocaleString")?;
    zoned::locale_string(agent, this, args, "time", "time")
}

// ---------------------------------------------------------------------------- PlainDateTime

fn this_datetime(agent: &mut Agent, this: Value, what: &str) -> JsResult<(DateTime, Cal)> {
    match data_of(agent, this) {
        Some(TemporalData::PlainDateTime(d, c)) => Ok((d, c)),
        _ => Err(agent.type_error(&format!(
            "Temporal.PlainDateTime.prototype.{what} called on an object that is not a PlainDateTime"
        ))),
    }
}

pub fn new_datetime(agent: &mut Agent, dt: DateTime, cal: Cal, nt: Option<ObjRef>) -> JsResult<Value> {
    check_datetime(agent, &dt)?;
    create(agent, TemporalData::PlainDateTime(dt, cal), nt)
}

fn pdt_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    need_new(agent, nt, "PlainDateTime")?;
    let y = int_arg(agent, args, 0, "year", f64::NAN)?;
    let m = int_arg(agent, args, 1, "month", f64::NAN)?;
    let d = int_arg(agent, args, 2, "day", f64::NAN)?;
    let names = ["hour", "minute", "second", "millisecond", "microsecond", "nanosecond"];
    let mut v = [0f64; 6];
    for i in 0..6 {
        v[i] = int_arg(agent, args, i + 3, names[i], 0.0)?;
    }
    let cal = ctor_calendar(agent, arg(args, 9))?;
    if !(1.0..=12.0).contains(&m) || !(1.0..=31.0).contains(&d) || !is_valid_date(clamp_i(y), m as i64, d as i64) {
        return Err(agent.range_error("The date is not valid"));
    }
    let t = regulate_time(agent, v, true)?;
    new_datetime(agent, DateTime { date: IsoDate::new(clamp_i(y), m as i64, d as i64), time: t }, cal, nt)
}

fn pdt_from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = to_datetime(agent, arg(args, 0), arg(args, 1))?;
    new_datetime(agent, d, c, None)
}

fn pdt_compare(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (a, _) = to_datetime(agent, arg(args, 0), Value::Undefined)?;
    let (b, _) = to_datetime(agent, arg(args, 1), Value::Undefined)?;
    Ok(ordering(a.cmp(&b)))
}

fn pdt_get(agent: &mut Agent, this: Value, field: &str) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, field)?;
    Ok(match field {
        "hour" | "minute" | "second" | "millisecond" | "microsecond" | "nanosecond" => time_prop(&dt.time, field),
        _ => date_prop(agent, &dt.date, c, field),
    })
}

getters! { pdt_get;
    pdt_calendar_id = "calendarId", pdt_era = "era", pdt_era_year = "eraYear", pdt_year = "year", pdt_month = "month",
    pdt_month_code = "monthCode", pdt_day = "day", pdt_hour = "hour", pdt_minute = "minute", pdt_second = "second",
    pdt_ms = "millisecond", pdt_us = "microsecond", pdt_ns = "nanosecond", pdt_day_of_week = "dayOfWeek",
    pdt_day_of_year = "dayOfYear", pdt_week_of_year = "weekOfYear", pdt_year_of_week = "yearOfWeek",
    pdt_days_in_week = "daysInWeek", pdt_days_in_month = "daysInMonth", pdt_days_in_year = "daysInYear",
    pdt_months_in_year = "monthsInYear", pdt_in_leap_year = "inLeapYear",
}

fn time_fields_of(t: &Time) -> Fields {
    Fields {
        hour: Some(t.hour as f64),
        minute: Some(t.minute as f64),
        second: Some(t.second as f64),
        millisecond: Some(t.ms as f64),
        microsecond: Some(t.us as f64),
        nanosecond: Some(t.ns as f64),
        ..Default::default()
    }
}

/// The fields of a date-time (ISODateToFields with the time).
pub fn datetime_fields(cal: Cal, dt: &DateTime) -> Fields {
    let mut f = date_to_fields(cal, &dt.date, FieldsType::Date);
    let t = time_fields_of(&dt.time);
    f.hour = t.hour;
    f.minute = t.minute;
    f.second = t.second;
    f.millisecond = t.millisecond;
    f.microsecond = t.microsecond;
    f.nanosecond = t.nanosecond;
    f
}

fn pdt_with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, "with")?;
    let o = partial_object(agent, arg(args, 0))?;
    let fields = datetime_fields(c, &dt);
    let partial = prepare_fields(agent, c, o, DATE_FIELDS, TIME_FIELDS, Required::Partial)?;
    let merged = merge_fields(c, &fields, &partial);
    let reject = overflow_of(agent, arg(args, 1))?;
    let r = datetime_from_fields(agent, c, merged, reject)?;
    new_datetime(agent, r, c, None)
}

fn pdt_with_plain_time(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, "withPlainTime")?;
    let t = time_or_midnight(agent, arg(args, 0))?;
    new_datetime(agent, DateTime { date: dt.date, time: t }, c, None)
}

fn pdt_with_calendar(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, _) = this_datetime(agent, this, "withCalendar")?;
    let c = to_calendar(agent, arg(args, 0))?;
    new_datetime(agent, dt, c, None)
}

fn pdt_add_sub(agent: &mut Agent, this: Value, args: &[Value], sign: i32, what: &str) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, what)?;
    let mut d = to_duration(agent, arg(args, 0))?;
    if sign < 0 {
        d = negate(&d);
    }
    let reject = overflow_of(agent, arg(args, 1))?;
    let i = to_internal_24h(agent, &d)?;
    let (days, time) = add_time(&dt.time, i.time);
    let dd = date_dur(agent, i.date.y, i.date.m, i.date.w, days)?;
    let date = calendar_date_add(agent, c, &dt.date, &dd, reject)?;
    new_datetime(agent, DateTime { date, time }, c, None)
}

fn pdt_add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pdt_add_sub(agent, this, args, 1, "add")
}

fn pdt_subtract(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pdt_add_sub(agent, this, args, -1, "subtract")
}

fn pdt_diff(agent: &mut Agent, this: Value, args: &[Value], since: bool) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, if since { "since" } else { "until" })?;
    let (other, oc) = to_datetime(agent, arg(args, 0), Value::Undefined)?;
    if c != oc {
        return Err(agent.range_error("The date-times are in different calendars"));
    }
    let o = options_object(agent, arg(args, 1))?;
    let s = difference_settings(agent, since, o, UnitGroup::DateTime, &[], NANOSECOND, DAY)?;
    if dt == other {
        return new_duration(agent, [0.0; 10], None);
    }
    let i = difference_plain_rounding(agent, &dt, &other, c, s.largest, s.inc, s.smallest, s.mode)?;
    let mut r = from_internal(agent, &i, s.largest)?;
    if since {
        r = negate(&r);
    }
    new_duration(agent, r, None)
}

fn pdt_until(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pdt_diff(agent, this, args, false)
}

fn pdt_since(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    pdt_diff(agent, this, args, true)
}

/// RoundISODateTime.
pub fn round_datetime(dt: &DateTime, inc: i128, unit: Unit, mode: RoundingMode) -> DateTime {
    let (days, t) = round_time(&dt.time, inc, unit, mode);
    DateTime { date: balance_date(dt.date.year, dt.date.month, dt.date.day + days), time: t }
}

/// The options of round() for date-times and zoned date-times: (unit, increment, mode).
pub fn round_day_options(agent: &mut Agent, v: Value) -> JsResult<(Unit, i128, RoundingMode)> {
    let o = round_to_options(agent, v, "smallestUnit")?;
    let inc = get_rounding_increment(agent, o)?;
    let mode = get_rounding_mode(agent, o, RoundingMode::HalfExpand)?;
    let smallest = get_unit_option(agent, o, "smallestUnit")?;
    check_unit_group(agent, "smallestUnit", smallest, UnitGroup::Time, false, true)?;
    let Some(Some(unit)) = smallest else {
        return Err(agent.range_error("smallestUnit is required"));
    };
    if unit == DAY {
        validate_increment(agent, inc, 1, true)?;
    } else {
        validate_increment(agent, inc, max_increment(unit).unwrap_or(1), false)?;
    }
    Ok((unit, inc, mode))
}

fn pdt_round(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, "round")?;
    let (unit, inc, mode) = round_day_options(agent, arg(args, 0))?;
    if unit == NANOSECOND && inc == 1 {
        return new_datetime(agent, dt, c, None);
    }
    let r = round_datetime(&dt, inc, unit, mode);
    new_datetime(agent, r, c, None)
}

fn pdt_equals(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, "equals")?;
    let (o, oc) = to_datetime(agent, arg(args, 0), Value::Undefined)?;
    Ok(Value::Bool(dt == o && c == oc))
}

pub fn datetime_string(dt: &DateTime, digits: Option<u32>) -> String {
    format!("{}T{}", format_date(&dt.date), format_time(&dt.time, digits))
}

fn pdt_to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, "toString")?;
    let o = options_object(agent, arg(args, 0))?;
    let show = show_calendar_option(agent, o)?;
    let (p, u, i, mode) = time_string_options(agent, o)?;
    let r = round_datetime(&dt, i, u, mode);
    check_datetime(agent, &r)?;
    str_val(agent, format!("{}{}", datetime_string(&r, p), calendar_annotation(c, &show)))
}

fn pdt_to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, "toJSON")?;
    str_val(agent, format!("{}{}", datetime_string(&dt, None), calendar_annotation(c, "auto")))
}

fn pdt_to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_datetime(agent, this, "toLocaleString")?;
    zoned::locale_string(agent, this, args, "any", "all")
}

fn pdt_to_zoned(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, "toZonedDateTime")?;
    let zone = to_time_zone(agent, arg(args, 0))?;
    let o = options_object(agent, arg(args, 1))?;
    let dis = get_disambiguation(agent, o)?;
    let ns = epoch_ns_for(agent, &zone, &dt, dis)?;
    create(agent, TemporalData::Zoned(ns, zone, c), None)
}

fn pdt_to_date(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, c) = this_datetime(agent, this, "toPlainDate")?;
    new_date(agent, dt.date, c, None)
}

fn pdt_to_time(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (dt, _) = this_datetime(agent, this, "toPlainTime")?;
    create(agent, TemporalData::PlainTime(dt.time), None)
}

// ---------------------------------------------------------------------------- PlainYearMonth

fn this_ym(agent: &mut Agent, this: Value, what: &str) -> JsResult<(IsoDate, Cal)> {
    match data_of(agent, this) {
        Some(TemporalData::PlainYearMonth(d, c)) => Ok((d, c)),
        _ => Err(agent.type_error(&format!(
            "Temporal.PlainYearMonth.prototype.{what} called on an object that is not a PlainYearMonth"
        ))),
    }
}

fn new_ym(agent: &mut Agent, d: IsoDate, c: Cal, nt: Option<ObjRef>) -> JsResult<Value> {
    if !year_month_within_limits(&d) {
        return Err(agent.range_error("The year and month are outside the range Temporal allows"));
    }
    create(agent, TemporalData::PlainYearMonth(d, c), nt)
}

fn ym_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    need_new(agent, nt, "PlainYearMonth")?;
    let y = int_arg(agent, args, 0, "year", f64::NAN)?;
    let m = int_arg(agent, args, 1, "month", f64::NAN)?;
    let cal = ctor_calendar(agent, arg(args, 2))?;
    let d = int_arg(agent, args, 3, "referenceISODay", 1.0)?;
    if !(1.0..=12.0).contains(&m) || !(1.0..=31.0).contains(&d) || !is_valid_date(clamp_i(y), m as i64, d as i64) {
        return Err(agent.range_error("The date is not valid"));
    }
    new_ym(agent, IsoDate::new(clamp_i(y), m as i64, d as i64), cal, nt)
}

fn ym_from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = to_year_month(agent, arg(args, 0), arg(args, 1))?;
    new_ym(agent, d, c, None)
}

fn ym_compare(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (a, _) = to_year_month(agent, arg(args, 0), Value::Undefined)?;
    let (b, _) = to_year_month(agent, arg(args, 1), Value::Undefined)?;
    Ok(ordering(a.cmp(&b)))
}

fn ym_get(agent: &mut Agent, this: Value, field: &str) -> JsResult<Value> {
    let (d, c) = this_ym(agent, this, field)?;
    Ok(date_prop(agent, &d, c, field))
}

getters! { ym_get;
    ym_calendar_id = "calendarId", ym_era = "era", ym_era_year = "eraYear", ym_year = "year", ym_month = "month",
    ym_month_code = "monthCode", ym_days_in_year = "daysInYear", ym_days_in_month = "daysInMonth",
    ym_months_in_year = "monthsInYear", ym_in_leap_year = "inLeapYear",
}

fn ym_with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_ym(agent, this, "with")?;
    let o = partial_object(agent, arg(args, 0))?;
    let fields = date_to_fields(c, &d, FieldsType::YearMonth);
    let partial = prepare_fields(agent, c, o, &[F::Year, F::Month, F::MonthCode], &[], Required::Partial)?;
    let merged = merge_fields(c, &fields, &partial);
    let reject = overflow_of(agent, arg(args, 1))?;
    let r = year_month_from_fields(agent, c, merged, reject)?;
    new_ym(agent, r, c, None)
}

fn ym_add_sub(agent: &mut Agent, this: Value, args: &[Value], sign: i32, what: &str) -> JsResult<Value> {
    let (d, c) = this_ym(agent, this, what)?;
    let mut dur = to_duration(agent, arg(args, 0))?;
    if sign < 0 {
        dur = negate(&dur);
    }
    let reject = overflow_of(agent, arg(args, 1))?;
    if dur[2..].iter().any(|v| *v != 0.0) {
        return Err(agent.range_error("A year-month adds only years and months"));
    }
    let mut fields = date_to_fields(c, &d, FieldsType::YearMonth);
    fields.day = Some(1.0);
    let start = date_from_fields(agent, c, fields, false)?;
    let dd = date_without_time(agent, &dur)?;
    let added = calendar_date_add(agent, c, &start, &dd, reject)?;
    let f = date_to_fields(c, &added, FieldsType::YearMonth);
    let r = year_month_from_fields(agent, c, f, reject)?;
    new_ym(agent, r, c, None)
}

fn ym_add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    ym_add_sub(agent, this, args, 1, "add")
}

fn ym_subtract(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    ym_add_sub(agent, this, args, -1, "subtract")
}

fn ym_diff(agent: &mut Agent, this: Value, args: &[Value], since: bool) -> JsResult<Value> {
    let (d, c) = this_ym(agent, this, if since { "since" } else { "until" })?;
    let (other, oc) = to_year_month(agent, arg(args, 0), Value::Undefined)?;
    if c != oc {
        return Err(agent.range_error("The year-months are in different calendars"));
    }
    let o = options_object(agent, arg(args, 1))?;
    let s = difference_settings(agent, since, o, UnitGroup::Date, &[WEEK, DAY], MONTH, YEAR)?;
    if d == other {
        return new_duration(agent, [0.0; 10], None);
    }
    let mut f1 = date_to_fields(c, &d, FieldsType::YearMonth);
    f1.day = Some(1.0);
    let one = date_from_fields(agent, c, f1, false)?;
    let mut f2 = date_to_fields(c, &other, FieldsType::YearMonth);
    f2.day = Some(1.0);
    let two = date_from_fields(agent, c, f2, false)?;
    let dd = calendar_date_until(c, &one, &two, s.largest);
    let mut i = Internal { date: DateDur { y: dd.y, m: dd.m, w: 0, d: 0 }, time: 0 };
    if s.smallest != MONTH || s.inc != 1 {
        let start = DateTime { date: one, time: Time::default() };
        let dest = utc_ns(&DateTime { date: two, time: Time::default() });
        i = round_relative(agent, i, utc_ns(&start), dest, &start, None, c, s.largest, s.inc, s.smallest, s.mode)?;
    }
    let mut r = from_internal(agent, &i, DAY)?;
    if since {
        r = negate(&r);
    }
    new_duration(agent, r, None)
}

fn ym_until(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    ym_diff(agent, this, args, false)
}

fn ym_since(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    ym_diff(agent, this, args, true)
}

fn ym_equals(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_ym(agent, this, "equals")?;
    let (o, oc) = to_year_month(agent, arg(args, 0), Value::Undefined)?;
    Ok(Value::Bool(d == o && c == oc))
}

fn ym_string(d: &IsoDate, c: Cal, show: &str) -> String {
    let mut s = format!("{}-{:02}", format_year(d.year), d.month);
    if show == "always" || show == "critical" || c != "iso8601" {
        s.push_str(&format!("-{:02}", d.day));
    }
    s.push_str(&calendar_annotation(c, show));
    s
}

fn ym_to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_ym(agent, this, "toString")?;
    let o = options_object(agent, arg(args, 0))?;
    let show = show_calendar_option(agent, o)?;
    str_val(agent, ym_string(&d, c, &show))
}

fn ym_to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_ym(agent, this, "toJSON")?;
    str_val(agent, ym_string(&d, c, "auto"))
}

fn ym_to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_ym(agent, this, "toLocaleString")?;
    zoned::locale_string(agent, this, args, "date", "date")
}

fn ym_to_date(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_ym(agent, this, "toPlainDate")?;
    let Value::Object(o) = arg(args, 0) else {
        return Err(agent.type_error("toPlainDate needs an object with a day"));
    };
    let fields = date_to_fields(c, &d, FieldsType::YearMonth);
    let input = prepare_fields(agent, c, o, &[F::Day], &[], Required::List(&[]))?;
    let merged = merge_fields(c, &fields, &input);
    let r = date_from_fields(agent, c, merged, false)?;
    new_date(agent, r, c, None)
}

// ---------------------------------------------------------------------------- PlainMonthDay

fn this_md(agent: &mut Agent, this: Value, what: &str) -> JsResult<(IsoDate, Cal)> {
    match data_of(agent, this) {
        Some(TemporalData::PlainMonthDay(d, c)) => Ok((d, c)),
        _ => Err(agent.type_error(&format!(
            "Temporal.PlainMonthDay.prototype.{what} called on an object that is not a PlainMonthDay"
        ))),
    }
}

fn new_md(agent: &mut Agent, d: IsoDate, c: Cal, nt: Option<ObjRef>) -> JsResult<Value> {
    check_date(agent, &d)?;
    create(agent, TemporalData::PlainMonthDay(d, c), nt)
}

fn md_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    need_new(agent, nt, "PlainMonthDay")?;
    let m = int_arg(agent, args, 0, "month", f64::NAN)?;
    let d = int_arg(agent, args, 1, "day", f64::NAN)?;
    let cal = ctor_calendar(agent, arg(args, 2))?;
    let y = int_arg(agent, args, 3, "referenceISOYear", 1972.0)?;
    if !(1.0..=12.0).contains(&m) || !(1.0..=31.0).contains(&d) || !is_valid_date(clamp_i(y), m as i64, d as i64) {
        return Err(agent.range_error("The date is not valid"));
    }
    new_md(agent, IsoDate::new(clamp_i(y), m as i64, d as i64), cal, nt)
}

fn md_from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = to_month_day(agent, arg(args, 0), arg(args, 1))?;
    new_md(agent, d, c, None)
}

fn md_get(agent: &mut Agent, this: Value, field: &str) -> JsResult<Value> {
    let (d, c) = this_md(agent, this, field)?;
    Ok(date_prop(agent, &d, c, field))
}

getters! { md_get; md_calendar_id = "calendarId", md_month_code = "monthCode", md_day = "day" }

fn md_with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_md(agent, this, "with")?;
    let o = partial_object(agent, arg(args, 0))?;
    let fields = date_to_fields(c, &d, FieldsType::MonthDay);
    let partial = prepare_fields(agent, c, o, DATE_FIELDS, &[], Required::Partial)?;
    let merged = merge_fields(c, &fields, &partial);
    let reject = overflow_of(agent, arg(args, 1))?;
    let r = month_day_from_fields(agent, c, merged, reject)?;
    new_md(agent, r, c, None)
}

fn md_equals(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_md(agent, this, "equals")?;
    let (o, oc) = to_month_day(agent, arg(args, 0), Value::Undefined)?;
    Ok(Value::Bool(d == o && c == oc))
}

fn md_string(d: &IsoDate, c: Cal, show: &str) -> String {
    let mut s = format!("{:02}-{:02}", d.month, d.day);
    if show == "always" || show == "critical" || c != "iso8601" {
        s = format!("{}-{s}", format_year(d.year));
    }
    s.push_str(&calendar_annotation(c, show));
    s
}

fn md_to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_md(agent, this, "toString")?;
    let o = options_object(agent, arg(args, 0))?;
    let show = show_calendar_option(agent, o)?;
    str_val(agent, md_string(&d, c, &show))
}

fn md_to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_md(agent, this, "toJSON")?;
    str_val(agent, md_string(&d, c, "auto"))
}

fn md_to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_md(agent, this, "toLocaleString")?;
    zoned::locale_string(agent, this, args, "date", "date")
}

fn md_to_date(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (d, c) = this_md(agent, this, "toPlainDate")?;
    let Value::Object(o) = arg(args, 0) else {
        return Err(agent.type_error("toPlainDate needs an object with a year"));
    };
    let fields = date_to_fields(c, &d, FieldsType::MonthDay);
    let input = prepare_fields(agent, c, o, &[F::Year], &[], Required::List(&[]))?;
    let merged = merge_fields(c, &fields, &input);
    let r = date_from_fields(agent, c, merged, false)?;
    new_date(agent, r, c, None)
}

// ---------------------------------------------------------------------------- install

pub(crate) fn install(agent: &mut Agent, t: ObjRef) {
    temporal_class(
        agent,
        t,
        "PlainDate",
        pd_ctor,
        3,
        &[("from", pd_from, 1), ("compare", pd_compare, 2)],
        &[
            ("toPlainYearMonth", pd_to_year_month, 0),
            ("toPlainMonthDay", pd_to_month_day, 0),
            ("add", pd_add, 1),
            ("subtract", pd_subtract, 1),
            ("with", pd_with, 1),
            ("withCalendar", pd_with_calendar, 1),
            ("until", pd_until, 1),
            ("since", pd_since, 1),
            ("equals", pd_equals, 1),
            ("toPlainDateTime", pd_to_datetime, 0),
            ("toZonedDateTime", pd_to_zoned, 1),
            ("toString", pd_to_string, 0),
            ("toLocaleString", pd_to_locale_string, 0),
            ("toJSON", pd_to_json, 0),
            ("valueOf", value_of, 0),
        ],
        &[
            ("calendarId", pd_calendar_id),
            ("era", pd_era),
            ("eraYear", pd_era_year),
            ("year", pd_year),
            ("month", pd_month),
            ("monthCode", pd_month_code),
            ("day", pd_day),
            ("dayOfWeek", pd_day_of_week),
            ("dayOfYear", pd_day_of_year),
            ("weekOfYear", pd_week_of_year),
            ("yearOfWeek", pd_year_of_week),
            ("daysInWeek", pd_days_in_week),
            ("daysInMonth", pd_days_in_month),
            ("daysInYear", pd_days_in_year),
            ("monthsInYear", pd_months_in_year),
            ("inLeapYear", pd_in_leap_year),
        ],
        P_DATE,
    );
    temporal_class(
        agent,
        t,
        "PlainDateTime",
        pdt_ctor,
        3,
        &[("from", pdt_from, 1), ("compare", pdt_compare, 2)],
        &[
            ("with", pdt_with, 1),
            ("withPlainTime", pdt_with_plain_time, 0),
            ("withCalendar", pdt_with_calendar, 1),
            ("add", pdt_add, 1),
            ("subtract", pdt_subtract, 1),
            ("until", pdt_until, 1),
            ("since", pdt_since, 1),
            ("round", pdt_round, 1),
            ("equals", pdt_equals, 1),
            ("toString", pdt_to_string, 0),
            ("toLocaleString", pdt_to_locale_string, 0),
            ("toJSON", pdt_to_json, 0),
            ("valueOf", value_of, 0),
            ("toZonedDateTime", pdt_to_zoned, 1),
            ("toPlainDate", pdt_to_date, 0),
            ("toPlainTime", pdt_to_time, 0),
        ],
        &[
            ("calendarId", pdt_calendar_id),
            ("era", pdt_era),
            ("eraYear", pdt_era_year),
            ("year", pdt_year),
            ("month", pdt_month),
            ("monthCode", pdt_month_code),
            ("day", pdt_day),
            ("hour", pdt_hour),
            ("minute", pdt_minute),
            ("second", pdt_second),
            ("millisecond", pdt_ms),
            ("microsecond", pdt_us),
            ("nanosecond", pdt_ns),
            ("dayOfWeek", pdt_day_of_week),
            ("dayOfYear", pdt_day_of_year),
            ("weekOfYear", pdt_week_of_year),
            ("yearOfWeek", pdt_year_of_week),
            ("daysInWeek", pdt_days_in_week),
            ("daysInMonth", pdt_days_in_month),
            ("daysInYear", pdt_days_in_year),
            ("monthsInYear", pdt_months_in_year),
            ("inLeapYear", pdt_in_leap_year),
        ],
        P_DATETIME,
    );
    temporal_class(
        agent,
        t,
        "PlainMonthDay",
        md_ctor,
        2,
        &[("from", md_from, 1)],
        &[
            ("with", md_with, 1),
            ("equals", md_equals, 1),
            ("toString", md_to_string, 0),
            ("toLocaleString", md_to_locale_string, 0),
            ("toJSON", md_to_json, 0),
            ("valueOf", value_of, 0),
            ("toPlainDate", md_to_date, 1),
        ],
        &[("calendarId", md_calendar_id), ("monthCode", md_month_code), ("day", md_day)],
        P_MONTHDAY,
    );
    temporal_class(
        agent,
        t,
        "PlainTime",
        pt_ctor,
        0,
        &[("from", pt_from, 1), ("compare", pt_compare, 2)],
        &[
            ("add", pt_add, 1),
            ("subtract", pt_subtract, 1),
            ("with", pt_with, 1),
            ("until", pt_until, 1),
            ("since", pt_since, 1),
            ("round", pt_round, 1),
            ("equals", pt_equals, 1),
            ("toString", pt_to_string, 0),
            ("toLocaleString", pt_to_locale_string, 0),
            ("toJSON", pt_to_json, 0),
            ("valueOf", value_of, 0),
        ],
        &[
            ("hour", pt_hour),
            ("minute", pt_minute),
            ("second", pt_second),
            ("millisecond", pt_ms),
            ("microsecond", pt_us),
            ("nanosecond", pt_ns),
        ],
        P_TIME,
    );
    temporal_class(
        agent,
        t,
        "PlainYearMonth",
        ym_ctor,
        2,
        &[("from", ym_from, 1), ("compare", ym_compare, 2)],
        &[
            ("with", ym_with, 1),
            ("add", ym_add, 1),
            ("subtract", ym_subtract, 1),
            ("until", ym_until, 1),
            ("since", ym_since, 1),
            ("equals", ym_equals, 1),
            ("toString", ym_to_string, 0),
            ("toLocaleString", ym_to_locale_string, 0),
            ("toJSON", ym_to_json, 0),
            ("valueOf", value_of, 0),
            ("toPlainDate", ym_to_date, 1),
        ],
        &[
            ("calendarId", ym_calendar_id),
            ("era", ym_era),
            ("eraYear", ym_era_year),
            ("year", ym_year),
            ("month", ym_month),
            ("monthCode", ym_month_code),
            ("daysInYear", ym_days_in_year),
            ("daysInMonth", ym_days_in_month),
            ("monthsInYear", ym_months_in_year),
            ("inLeapYear", ym_in_leap_year),
        ],
        P_YEARMONTH,
    );
}
