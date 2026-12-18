//! Temporal (ECMA-262's Temporal, the proposal as it stands at stage 4): the `Temporal`
//! namespace and its classes, Duration, Instant, PlainDate, PlainDateTime, PlainMonthDay,
//! PlainTime, PlainYearMonth, ZonedDateTime, and Temporal.Now.
//!
//! The math is in `core` (ISO dates, the string grammar, rounding, time zones on the crate's
//! IANA data), durations and their rounding relative to a date in `duration`, the plain types
//! in `plain`, instants, zoned date-times and Now in `zoned`. Calendars: ISO 8601, and the
//! Gregorian and Buddhist calendars (th-TH's), which share ISO's months and days.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

pub mod calendar;
pub mod core;
pub mod duration;
pub mod plain;
pub mod zoned;

use self::core::*;
use crate::builtins::intl::{class, get_string_option, getter, short, tag};
use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::convert::Hint;
use crate::runtime::gc::ObjRef;
use crate::runtime::object::ObjectKind;
use crate::runtime::shape::Attrs;
use crate::runtime::value::Value;

pub type Cal = &'static str;

/// A Temporal object's internal slots.
#[derive(Clone, Debug)]
pub enum TemporalData {
    Duration([f64; 10]),
    Instant(i128),
    PlainDate(IsoDate, Cal),
    PlainDateTime(DateTime, Cal),
    PlainMonthDay(IsoDate, Cal),
    PlainTime(Time),
    PlainYearMonth(IsoDate, Cal),
    Zoned(i128, Zone, Cal),
}

/// The prototypes' places in `intrinsics.temporal_protos`.
pub const P_DURATION: usize = 0;
pub const P_INSTANT: usize = 1;
pub const P_DATE: usize = 2;
pub const P_DATETIME: usize = 3;
pub const P_MONTHDAY: usize = 4;
pub const P_TIME: usize = 5;
pub const P_YEARMONTH: usize = 6;
pub const P_ZONED: usize = 7;

pub fn data_of(agent: &Agent, v: Value) -> Option<TemporalData> {
    let Value::Object(o) = v else { return None };
    match &agent.heap.obj(o).kind {
        ObjectKind::Temporal(d) => Some((**d).clone()),
        _ => None,
    }
}

/// A new Temporal object: its prototype from `new_target` (or the intrinsic).
pub fn create(agent: &mut Agent, data: TemporalData, new_target: Option<ObjRef>) -> JsResult<Value> {
    let idx = match &data {
        TemporalData::Duration(_) => P_DURATION,
        TemporalData::Instant(_) => P_INSTANT,
        TemporalData::PlainDate(..) => P_DATE,
        TemporalData::PlainDateTime(..) => P_DATETIME,
        TemporalData::PlainMonthDay(..) => P_MONTHDAY,
        TemporalData::PlainTime(_) => P_TIME,
        TemporalData::PlainYearMonth(..) => P_YEARMONTH,
        TemporalData::Zoned(..) => P_ZONED,
    };
    let default = agent.intrinsics.temporal_protos[idx];
    let proto = crate::builtins::array::proto_from_ctor(agent, new_target, default)?;
    Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::Temporal(Box::new(data)))))
}

pub fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

pub fn need_new(agent: &mut Agent, nt: Option<ObjRef>, name: &str) -> JsResult<()> {
    if nt.is_none() {
        return Err(agent.type_error(&format!("Constructor Temporal.{name} requires 'new'")));
    }
    Ok(())
}

pub fn rust_string(agent: &mut Agent, v: Value) -> Option<String> {
    match v {
        Value::String(s) => Some(agent.heap.to_rust_string(s)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------- calendars

/// ToTemporalCalendarIdentifier.
pub fn to_calendar(agent: &mut Agent, v: Value) -> JsResult<Cal> {
    if let Some(d) = data_of(agent, v) {
        match d {
            TemporalData::PlainDate(_, c)
            | TemporalData::PlainDateTime(_, c)
            | TemporalData::PlainMonthDay(_, c)
            | TemporalData::PlainYearMonth(_, c)
            | TemporalData::Zoned(_, _, c) => return Ok(c),
            _ => {}
        }
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("A calendar must be a string"));
    };
    let id = parse_calendar_string(&s).ok_or_else(|| agent.range_error(&format!("Invalid calendar: {}", short(&s))))?;
    canonical_calendar(&id).ok_or_else(|| agent.range_error(&format!("Unknown calendar: {}", short(&s))))
}

/// ParseTemporalCalendarString: an ISO string's calendar (ISO 8601 when it names none), or a
/// bare identifier.
fn parse_calendar_string(s: &str) -> Option<String> {
    if let Some(p) = parse_any(s) {
        return Some(p.calendar.unwrap_or_else(|| "iso8601".into()));
    }
    let ok = !s.is_empty()
        && s.split('-').all(|part| (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric()));
    ok.then(|| s.to_string())
}

/// ParseISODateTime with every goal (a calendar or a time zone read out of any string).
pub fn parse_any(s: &str) -> Option<Parsed> {
    for k in [Kind::Zoned, Kind::DateTime, Kind::Instant, Kind::Time, Kind::MonthDay, Kind::YearMonth] {
        if let Some(p) = parse_iso(s, k) {
            if matches!(k, Kind::MonthDay | Kind::YearMonth) && !iso_calendar_ok(&p) {
                continue;
            }
            return Some(p);
        }
    }
    None
}

/// A year-month or month-day written without its day or year must be in the ISO calendar.
fn iso_calendar_ok(p: &Parsed) -> bool {
    if !(p.no_day || p.no_year) {
        return true;
    }
    p.calendar.as_deref().is_none_or(|c| c.eq_ignore_ascii_case("iso8601"))
}

/// The calendar a parsed string names, canonical (RangeError for one this engine lacks).
pub fn parsed_calendar(agent: &mut Agent, p: &Parsed) -> JsResult<Cal> {
    match &p.calendar {
        None => Ok("iso8601"),
        Some(c) => canonical_calendar(c).ok_or_else(|| agent.range_error(&format!("Unknown calendar: {}", short(c)))),
    }
}

/// GetTemporalCalendarIdentifierWithISODefault.
pub fn calendar_with_iso_default(agent: &mut Agent, o: ObjRef) -> JsResult<Cal> {
    if let Some(c) = to_calendar_slot(agent, Value::Object(o)) {
        return Ok(c);
    }
    let k = agent.heap.key("calendar");
    let v = agent.get_prop(o, k)?;
    if v.is_undefined() {
        return Ok("iso8601");
    }
    to_calendar(agent, v)
}

fn to_calendar_slot(agent: &Agent, v: Value) -> Option<Cal> {
    match data_of(agent, v)? {
        TemporalData::PlainDate(_, c)
        | TemporalData::PlainDateTime(_, c)
        | TemporalData::PlainMonthDay(_, c)
        | TemporalData::PlainYearMonth(_, c)
        | TemporalData::Zoned(_, _, c) => Some(c),
        _ => None,
    }
}

pub fn has_eras(cal: Cal) -> bool {
    calendar::has_eras(cal)
}

// ---------------------------------------------------------------------------- fields

/// A Calendar Fields Record (unset fields are None).
#[derive(Clone, Debug, Default)]
pub struct Fields {
    pub day: Option<f64>,
    pub era: Option<String>,
    pub era_year: Option<f64>,
    pub hour: Option<f64>,
    pub microsecond: Option<f64>,
    pub millisecond: Option<f64>,
    pub minute: Option<f64>,
    pub month: Option<f64>,
    pub month_code: Option<String>,
    pub nanosecond: Option<f64>,
    pub offset: Option<String>,
    pub second: Option<f64>,
    pub time_zone: Option<Zone>,
    pub year: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum F {
    Day,
    Era,
    EraYear,
    Hour,
    Microsecond,
    Millisecond,
    Minute,
    Month,
    MonthCode,
    Nanosecond,
    Offset,
    Second,
    TimeZone,
    Year,
}

/// The property names in code-unit order, as PrepareCalendarFields reads them.
const FIELD_ORDER: [(F, &str); 14] = [
    (F::Day, "day"),
    (F::Era, "era"),
    (F::EraYear, "eraYear"),
    (F::Hour, "hour"),
    (F::Microsecond, "microsecond"),
    (F::Millisecond, "millisecond"),
    (F::Minute, "minute"),
    (F::Month, "month"),
    (F::MonthCode, "monthCode"),
    (F::Nanosecond, "nanosecond"),
    (F::Offset, "offset"),
    (F::Second, "second"),
    (F::TimeZone, "timeZone"),
    (F::Year, "year"),
];

pub const DATE_FIELDS: &[F] = &[F::Year, F::Month, F::MonthCode, F::Day];
pub const TIME_FIELDS: &[F] = &[F::Hour, F::Minute, F::Second, F::Millisecond, F::Microsecond, F::Nanosecond];

pub enum Required<'a> {
    /// A list of names that must be present (the rest take their defaults).
    List(&'a [F]),
    /// A partial record: at least one field.
    Partial,
}

/// PrepareCalendarFields.
pub fn prepare_fields(agent: &mut Agent, cal: Cal, o: ObjRef, names: &[F], extra: &[F], required: Required) -> JsResult<Fields> {
    let mut all: Vec<F> = names.iter().chain(extra.iter()).copied().collect();
    if has_eras(cal) && names.contains(&F::Year) {
        all.push(F::Era);
        all.push(F::EraYear);
    }
    let mut f = Fields::default();
    let mut any = false;
    for (id, name) in FIELD_ORDER {
        if !all.contains(&id) {
            continue;
        }
        let k = agent.heap.key(name);
        let v = agent.get_prop(o, k)?;
        if !v.is_undefined() {
            any = true;
            match id {
                F::Day => f.day = Some(to_positive_integer(agent, v, name)?),
                F::Month => f.month = Some(to_positive_integer(agent, v, name)?),
                F::MonthCode => {
                    let p = agent.to_primitive(v, Hint::String)?;
                    let Some(s) = rust_string(agent, p) else {
                        return Err(agent.type_error("monthCode must be a string"));
                    };
                    if !month_code_form_ok(&s) {
                        return Err(agent.range_error(&format!("Invalid monthCode: {}", short(&s))));
                    }
                    f.month_code = Some(s);
                }
                F::Era => {
                    let s = agent.to_string(v)?;
                    f.era = Some(agent.heap.to_rust_string(s));
                }
                F::Offset => {
                    let p = agent.to_primitive(v, Hint::String)?;
                    let Some(s) = rust_string(agent, p) else {
                        return Err(agent.type_error("offset must be a string"));
                    };
                    if parse_offset_string(&s).is_none() {
                        return Err(agent.range_error(&format!("Invalid offset: {}", short(&s))));
                    }
                    f.offset = Some(s);
                }
                F::TimeZone => f.time_zone = Some(to_time_zone(agent, v)?),
                _ => {
                    let n = to_integer_with_truncation(agent, v, name)?;
                    match id {
                        F::EraYear => f.era_year = Some(n),
                        F::Hour => f.hour = Some(n),
                        F::Microsecond => f.microsecond = Some(n),
                        F::Millisecond => f.millisecond = Some(n),
                        F::Minute => f.minute = Some(n),
                        F::Nanosecond => f.nanosecond = Some(n),
                        F::Second => f.second = Some(n),
                        _ => f.year = Some(n),
                    }
                }
            }
        } else if let Required::List(req) = required {
            if req.contains(&id) {
                return Err(agent.type_error(&format!("Missing required property {name}")));
            }
            if TIME_FIELDS.contains(&id) {
                match id {
                    F::Hour => f.hour = Some(0.0),
                    F::Minute => f.minute = Some(0.0),
                    F::Second => f.second = Some(0.0),
                    F::Millisecond => f.millisecond = Some(0.0),
                    F::Microsecond => f.microsecond = Some(0.0),
                    _ => f.nanosecond = Some(0.0),
                }
            }
        }
    }
    if matches!(required, Required::Partial) && !any {
        return Err(agent.type_error("The object has none of the expected properties"));
    }
    Ok(f)
}

/// The fields' time, with 0 for each unset one.
pub fn fields_time(f: &Fields) -> [f64; 6] {
    [
        f.hour.unwrap_or(0.0),
        f.minute.unwrap_or(0.0),
        f.second.unwrap_or(0.0),
        f.millisecond.unwrap_or(0.0),
        f.microsecond.unwrap_or(0.0),
        f.nanosecond.unwrap_or(0.0),
    ]
}

/// ISODateToFields: the calendar's year, month code and day of an ISO date.
pub fn date_to_fields(cal: Cal, d: &IsoDate, ty: FieldsType) -> Fields {
    let cd = calendar::from_iso(cal, d);
    let mut f = Fields { month_code: Some(cd.code.text()), ..Default::default() };
    if ty != FieldsType::MonthDay {
        f.year = Some(cd.year as f64);
    }
    if ty != FieldsType::YearMonth {
        f.day = Some(cd.day as f64);
    }
    f
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldsType {
    Date,
    YearMonth,
    MonthDay,
}

/// CalendarMergeFields.
pub fn merge_fields(cal: Cal, fields: &Fields, add: &Fields) -> Fields {
    let mut m = fields.clone();
    if add.month.is_some() || add.month_code.is_some() {
        m.month = None;
        m.month_code = None;
    }
    if has_eras(cal) && (add.year.is_some() || add.era.is_some() || add.era_year.is_some()) {
        m.year = None;
        m.era = None;
        m.era_year = None;
    }
    // A Japanese era may begin within a month: a new month or day leaves the era to be found
    // again from the year.
    if cal == "japanese" && (add.month.is_some() || add.month_code.is_some() || add.day.is_some()) {
        m.era = None;
        m.era_year = None;
    }
    macro_rules! over {
        ($($f:ident),*) => { $( if add.$f.is_some() { m.$f = add.$f.clone(); } )* };
    }
    over!(day, era, era_year, hour, microsecond, millisecond, minute, month, month_code, nanosecond, offset, second, time_zone, year);
    m
}


/// CalendarResolveFields: the year (an ISO year) and month the fields name.
pub fn resolve_fields(agent: &mut Agent, cal: Cal, f: &mut Fields, ty: FieldsType) -> JsResult<()> {
    let needs_year = ty != FieldsType::MonthDay;
    let needs_day = ty != FieldsType::YearMonth;
    if has_eras(cal) {
        if f.era.is_some() != f.era_year.is_some() {
            return Err(agent.type_error("era and eraYear must be given together"));
        }
        if needs_year && f.year.is_none() && f.era.is_none() {
            return Err(agent.type_error("Missing required property year"));
        }
    } else if needs_year && f.year.is_none() {
        return Err(agent.type_error("Missing required property year"));
    }
    if needs_day && f.day.is_none() {
        return Err(agent.type_error("Missing required property day"));
    }
    if f.month_code.is_none() && f.month.is_none() {
        return Err(agent.type_error("Missing required property month or monthCode"));
    }
    if ty == FieldsType::MonthDay
        && cal != "iso8601"
        && (f.month_code.is_none() || f.month.is_some())
        && f.year.is_none()
        && f.era_year.is_none()
    {
        return Err(agent.type_error("A month needs a year in this calendar"));
    }
    if let (Some(era), Some(ey)) = (f.era.clone(), f.era_year) {
        let Some(e) = calendar::canonical_era(cal, &era) else {
            return Err(agent.range_error(&format!("Invalid era {} for calendar {cal}", short(&era))));
        };
        let y = calendar::era_year_to_year(cal, e, ey);
        if let Some(year) = f.year {
            if year != y {
                return Err(agent.range_error("year does not match era and eraYear"));
            }
        }
        f.year = Some(y);
    }
    if let Some(mc) = f.month_code.clone() {
        let Some(code) = calendar::MonthCode::parse(&mc).filter(|c| calendar::code_valid(cal, *c)) else {
            return Err(agent.range_error(&format!("Invalid monthCode {} for calendar {cal}", short(&mc))));
        };
        if !calendar::is_lunisolar(cal) {
            if let Some(month) = f.month {
                if month != code.n as f64 {
                    return Err(agent.range_error("month and monthCode do not agree"));
                }
            }
            f.month = Some(code.n as f64);
        }
    }
    Ok(())
}

/// The ISO date of resolved fields in a calendar, the month and day regulated (constrained
/// or, with `reject`, a RangeError when the calendar has no such month or day that year).
fn calendar_date(agent: &mut Agent, cal: Cal, f: &Fields, day: f64, reject: bool) -> JsResult<IsoDate> {
    let yf = f.year.unwrap_or(0.0);
    if let Some(off) = calendar::iso_year_offset(cal) {
        return regulate_date(agent, yf - off as f64, f.month.unwrap_or(1.0), day, reject);
    }
    if !yf.is_finite() || !calendar::year_in_range(cal, clamp_i(yf)) {
        return Err(agent.range_error("The date is outside the range Temporal allows"));
    }
    let y = yf as i64;
    let miy = calendar::months_in_year(cal, y);
    let m = match &f.month_code {
        Some(mc) => {
            let code = calendar::MonthCode::parse(mc).unwrap_or(calendar::MonthCode::plain(1));
            let m = match calendar::code_month(cal, y, code) {
                Some(m) => m,
                None if reject => return Err(agent.range_error(&format!("The year {y} has no month {mc}"))),
                None => calendar::code_month_constrained(cal, y, code).unwrap_or(miy),
            };
            if let Some(month) = f.month {
                if month != m as f64 {
                    return Err(agent.range_error("month and monthCode do not agree"));
                }
            }
            m
        }
        None => {
            let month = f.month.unwrap_or(1.0);
            if reject && month > miy as f64 {
                return Err(agent.range_error("The month is not valid"));
            }
            month.min(miy as f64) as i64
        }
    };
    let dim = calendar::days_in_month(cal, y, m);
    if reject && day > dim as f64 {
        return Err(agent.range_error("The day is not valid"));
    }
    Ok(calendar::to_iso(cal, y, m, day.min(dim as f64) as i64))
}

/// A count clamped to what i64 date arithmetic bears (anything this far fails the limits).
pub fn clamp_i(x: f64) -> i64 {
    x.clamp(-4e15, 4e15) as i64
}

/// RegulateISODate.
pub fn regulate_date(agent: &mut Agent, y: f64, m: f64, d: f64, reject: bool) -> JsResult<IsoDate> {
    let y = clamp_i(y);
    if reject {
        if !(1.0..=12.0).contains(&m) || d < 1.0 || d > 31.0 || !is_valid_date(y, m as i64, d as i64) {
            return Err(agent.range_error("The date is not valid"));
        }
        return Ok(IsoDate::new(y, m as i64, d as i64));
    }
    let m = m.clamp(1.0, 12.0) as i64;
    let d = d.clamp(1.0, days_in_month(y, m) as f64) as i64;
    Ok(IsoDate::new(y, m, d))
}

/// RegulateTime.
pub fn regulate_time(agent: &mut Agent, t: [f64; 6], reject: bool) -> JsResult<Time> {
    let lim = [23.0, 59.0, 59.0, 999.0, 999.0, 999.0];
    let mut v = [0i64; 6];
    for i in 0..6 {
        if reject && !(0.0..=lim[i]).contains(&t[i]) {
            return Err(agent.range_error("The time is not valid"));
        }
        v[i] = t[i].clamp(0.0, lim[i]) as i64;
    }
    Ok(Time { hour: v[0], minute: v[1], second: v[2], ms: v[3], us: v[4], ns: v[5] })
}

/// CalendarDateFromFields.
pub fn date_from_fields(agent: &mut Agent, cal: Cal, mut f: Fields, reject: bool) -> JsResult<IsoDate> {
    resolve_fields(agent, cal, &mut f, FieldsType::Date)?;
    let d = calendar_date(agent, cal, &f, f.day.unwrap_or(1.0), reject)?;
    if !date_within_limits(&d) {
        return Err(agent.range_error("The date is outside the range Temporal allows"));
    }
    Ok(d)
}


/// ISOYearMonthWithinLimits.
pub fn year_month_within_limits(d: &IsoDate) -> bool {
    !(d.year < -271_821 || d.year > 275_760 || (d.year == -271_821 && d.month < 4) || (d.year == 275_760 && d.month > 9))
}

/// CalendarYearMonthFromFields.
pub fn year_month_from_fields(agent: &mut Agent, cal: Cal, mut f: Fields, reject: bool) -> JsResult<IsoDate> {
    resolve_fields(agent, cal, &mut f, FieldsType::YearMonth)?;
    let d = calendar_date(agent, cal, &f, 1.0, reject)?;
    if !year_month_within_limits(&d) {
        return Err(agent.range_error("The year and month are outside the range Temporal allows"));
    }
    Ok(d)
}

/// CalendarMonthDayFromFields: the month and day in the reference year 1972.
pub fn month_day_from_fields(agent: &mut Agent, cal: Cal, mut f: Fields, reject: bool) -> JsResult<IsoDate> {
    resolve_fields(agent, cal, &mut f, FieldsType::MonthDay)?;
    if cal == "iso8601" {
        let y = f.year.unwrap_or(1972.0);
        let d = regulate_date(agent, y, f.month.unwrap_or(1.0), f.day.unwrap_or(1.0), reject)?;
        return Ok(IsoDate::new(1972, d.month, d.day));
    }
    // With a year, the date of that year (regulated) gives the month code and day.
    let (mut code, day) = if f.year.is_some() {
        let d = calendar_date(agent, cal, &f, f.day.unwrap_or(1.0), reject)?;
        if !date_within_limits(&d) {
            return Err(agent.range_error("The date is outside the range Temporal allows"));
        }
        let cd = calendar::from_iso(cal, &d);
        (cd.code, cd.day as f64)
    } else {
        let mc = f.month_code.clone().unwrap_or_default();
        (calendar::MonthCode::parse(&mc).unwrap_or(calendar::MonthCode::plain(1)), f.day.unwrap_or(1.0))
    };
    // The reference year: the latest ISO year up to 1972 with that month code and day;
    // constraining a month code no year has to its common month, then the day down.
    let max = calendar::max_days(cal, code);
    if reject && day > max as f64 {
        return Err(agent.range_error("The day is not valid"));
    }
    let mut day = day.clamp(1.0, max as f64) as i64;
    loop {
        if let Some(r) = calendar::month_day_reference(cal, code, day) {
            return Ok(r);
        }
        if reject {
            return Err(agent.range_error(&format!("No year has {} {day} in the {cal} calendar", code.text())));
        }
        if code.leap {
            code = calendar::leap_fallback(cal, code);
            day = day.min(calendar::max_days(cal, code));
        } else if day > 1 {
            day -= 1;
        } else {
            return Err(agent.range_error("No year has this month and day"));
        }
    }
}

/// InterpretTemporalDateTimeFields.
pub fn datetime_from_fields(agent: &mut Agent, cal: Cal, f: Fields, reject: bool) -> JsResult<DateTime> {
    let t = fields_time(&f);
    let date = date_from_fields(agent, cal, f, reject)?;
    let time = regulate_time(agent, t, reject)?;
    Ok(DateTime { date, time })
}

/// IsPartialTemporalObject.
pub fn is_partial(agent: &mut Agent, v: Value) -> JsResult<bool> {
    let Value::Object(o) = v else { return Ok(false) };
    if let Some(d) = data_of(agent, v) {
        if !matches!(d, TemporalData::Duration(_) | TemporalData::Instant(_)) {
            return Ok(false);
        }
    }
    for k in ["calendar", "timeZone"] {
        let key = agent.heap.key(k);
        if !agent.get_prop(o, key)?.is_undefined() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The partial object of `with()`, or TypeError.
pub fn partial_object(agent: &mut Agent, v: Value) -> JsResult<ObjRef> {
    if !is_partial(agent, v)? {
        return Err(agent.type_error("The argument must be a partial Temporal-like object"));
    }
    match v {
        Value::Object(o) => Ok(o),
        _ => unreachable!(),
    }
}

// ---------------------------------------------------------------------------- time zones

/// ToTemporalTimeZoneIdentifier.
pub fn to_time_zone(agent: &mut Agent, v: Value) -> JsResult<Zone> {
    if let Some(TemporalData::Zoned(_, z, _)) = data_of(agent, v) {
        return Ok(z);
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("A time zone must be a string"));
    };
    if let Some(z) = zone_from_identifier(&s) {
        return Ok(z);
    }
    let bad = || format!("Invalid time zone: {}", short(&s));
    // A name that looks like one but is not known; or an ISO string carrying a zone.
    let p = [Kind::Zoned, Kind::DateTime, Kind::Instant, Kind::Time, Kind::MonthDay, Kind::YearMonth]
        .into_iter()
        .find_map(|k| parse_iso(&s, k));
    let Some(p) = p else { return Err(agent.range_error(&bad())) };
    if let Some(tz) = &p.tz {
        return zone_from_identifier(tz).ok_or_else(|| agent.range_error(&bad()));
    }
    if p.z {
        return Ok(Zone::Named("UTC".into()));
    }
    if let Some((ns, sub)) = p.offset {
        if sub {
            return Err(agent.range_error(&bad()));
        }
        return Ok(Zone::Offset((ns / 60_000_000_000) as i64));
    }
    Err(agent.range_error(&bad()))
}

// ---------------------------------------------------------------------------- shared options

/// GetTemporalShowCalendarNameOption.
pub fn show_calendar_option(agent: &mut Agent, o: ObjRef) -> JsResult<String> {
    Ok(get_string_option(agent, o, "calendarName", &["auto", "always", "never", "critical"], Some("auto"))?.unwrap_or_default())
}

/// FormatCalendarAnnotation.
pub fn calendar_annotation(cal: Cal, show: &str) -> String {
    match show {
        "never" => String::new(),
        "auto" if cal == "iso8601" => String::new(),
        "critical" => format!("[!u-ca={cal}]"),
        _ => format!("[u-ca={cal}]"),
    }
}

/// A rounding options argument: a string becomes { smallestUnit }, undefined is TypeError.
pub fn round_to_options(agent: &mut Agent, v: Value, key: &str) -> JsResult<ObjRef> {
    match v {
        Value::Undefined => Err(agent.type_error("Options are required")),
        Value::String(_) => {
            let o = agent.new_object(None);
            let k = agent.heap.key(key);
            agent.create_data_property_or_throw(o, k, v)?;
            Ok(o)
        }
        _ => options_object(agent, v),
    }
}

/// The numbers as JS sees them: a count in a Number.
pub fn num(x: i64) -> Value {
    Value::Number(x as f64)
}

// ---------------------------------------------------------------------------- date getters

/// What a getter reads.
pub fn date_prop(agent: &mut Agent, d: &IsoDate, cal: Cal, field: &str) -> Value {
    if cal != "iso8601" && !matches!(field, "calendarId" | "dayOfWeek" | "daysInWeek" | "weekOfYear" | "yearOfWeek") {
        let cd = calendar::from_iso(cal, d);
        return match field {
            "era" => match calendar::era(cal, &cd, d) {
                Some((e, _)) => agent.string(e),
                None => Value::Undefined,
            },
            "eraYear" => match calendar::era(cal, &cd, d) {
                Some((_, y)) => num(y),
                None => Value::Undefined,
            },
            "year" => num(cd.year),
            "month" => num(cd.month),
            "monthCode" => {
                let s = cd.code.text();
                agent.string(&s)
            }
            "day" => num(cd.day),
            "dayOfYear" => num(calendar::day_of_year(cal, &cd)),
            "daysInMonth" => num(calendar::days_in_month(cal, cd.year, cd.month)),
            "daysInYear" => num(calendar::days_in_year(cal, cd.year)),
            "monthsInYear" => num(calendar::months_in_year(cal, cd.year)),
            "inLeapYear" => Value::Bool(calendar::in_leap_year(cal, cd.year)),
            _ => Value::Undefined,
        };
    }
    match field {
        "calendarId" => agent.string(cal),
        "era" | "eraYear" => Value::Undefined,
        "year" => num(d.year),
        "month" => num(d.month),
        "monthCode" => {
            let s = calendar::MonthCode::plain(d.month).text();
            agent.string(&s)
        }
        "day" => num(d.day),
        "dayOfWeek" => num(d.day_of_week()),
        "dayOfYear" => num(d.day_of_year()),
        "weekOfYear" => {
            if cal == "iso8601" {
                num(d.week_of_year().0)
            } else {
                Value::Undefined
            }
        }
        "yearOfWeek" => {
            if cal == "iso8601" {
                num(d.week_of_year().1)
            } else {
                Value::Undefined
            }
        }
        "daysInWeek" => num(7),
        "daysInMonth" => num(days_in_month(d.year, d.month)),
        "daysInYear" => num(days_in_year(d.year)),
        "monthsInYear" => num(12),
        "inLeapYear" => Value::Bool(is_leap(d.year)),
        _ => Value::Undefined,
    }
}

pub fn time_prop(t: &Time, field: &str) -> Value {
    num(match field {
        "hour" => t.hour,
        "minute" => t.minute,
        "second" => t.second,
        "millisecond" => t.ms,
        "microsecond" => t.us,
        _ => t.ns,
    })
}

// ---------------------------------------------------------------------------- install

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let op = agent.intrinsics.object_prototype;
    let t = agent.new_object(Some(op));
    tag(agent, t, "Temporal");
    agent.define_value(g, "Temporal", Value::Object(t), Attrs::data(true, false, true));
    duration::install(agent, t);
    zoned::install_instant(agent, t);
    plain::install(agent, t);
    zoned::install_zoned(agent, t);
    zoned::install_now(agent, t);
}

/// A class under Temporal: its constructor and prototype, with getters.
pub(crate) fn temporal_class(
    agent: &mut Agent,
    t: ObjRef,
    name: &str,
    ctor: NativeFn,
    len: u32,
    statics: &[(&str, NativeFn, u32)],
    methods: &[(&str, NativeFn, u32)],
    getters: &[(&str, NativeFn)],
    slot: usize,
) -> ObjRef {
    let (_, p) = class(agent, t, name, ctor, len, statics, methods, Some(&format!("Temporal.{name}")));
    for (n, f) in getters {
        getter(agent, p, n, *f);
    }
    agent.intrinsics.temporal_protos[slot] = p;
    p
}

/// valueOf: Temporal objects do not compare with < and >.
pub fn value_of(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Err(agent.type_error("Temporal objects cannot be converted to a primitive with valueOf; use compare()"))
}
