//! Temporal.Instant, Temporal.ZonedDateTime and Temporal.Now, with
//! Date.prototype.toTemporalInstant and the toLocaleString every type shares.

use super::core::*;
use super::duration::*;
use super::plain::*;
use super::*;

// ---------------------------------------------------------------------------- shared

fn to_ns_bigint(agent: &mut Agent, v: Value) -> JsResult<i128> {
    let b = agent.to_bigint(v)?;
    let s = b.to_string_radix(10);
    let n: Option<i128> = if s.len() <= 39 { s.parse().ok() } else { None };
    match n {
        Some(n) if is_valid_epoch_ns(n) => Ok(n),
        _ => Err(agent.range_error("The instant is outside the range Temporal allows")),
    }
}

/// ToTemporalInstant.
pub fn to_instant(agent: &mut Agent, v: Value) -> JsResult<i128> {
    let mut v = v;
    if let Value::Object(_) = v {
        match data_of(agent, v) {
            Some(TemporalData::Instant(ns)) | Some(TemporalData::Zoned(ns, _, _)) => return Ok(ns),
            _ => {}
        }
        v = agent.to_primitive(v, Hint::String)?;
    }
    let Some(s) = rust_string(agent, v) else {
        return Err(agent.type_error("An instant must be a string or an object"));
    };
    let p = parse_iso(&s, Kind::Instant).ok_or_else(|| agent.range_error(&format!("Invalid instant: {}", short(&s))))?;
    let off = if p.z { 0 } else { p.offset.map(|o| o.0).unwrap_or(0) };
    let dt = DateTime { date: p.date.unwrap_or_default(), time: p.time.unwrap_or_default() };
    let b = from_utc_ns(utc_ns(&dt) - off);
    check_days_range(agent, &b.date)?;
    let ns = utc_ns(&b);
    if !is_valid_epoch_ns(ns) {
        return Err(agent.range_error("The instant is outside the range Temporal allows"));
    }
    Ok(ns)
}

fn new_instant(agent: &mut Agent, ns: i128, nt: Option<ObjRef>) -> JsResult<Value> {
    if !is_valid_epoch_ns(ns) {
        return Err(agent.range_error("The instant is outside the range Temporal allows"));
    }
    create(agent, TemporalData::Instant(ns), nt)
}

fn new_zoned(agent: &mut Agent, ns: i128, z: Zone, c: Cal, nt: Option<ObjRef>) -> JsResult<Value> {
    if !is_valid_epoch_ns(ns) {
        return Err(agent.range_error("The instant is outside the range Temporal allows"));
    }
    create(agent, TemporalData::Zoned(ns, z, c), nt)
}

fn ordering(o: std::cmp::Ordering) -> Value {
    Value::Number(o as i32 as f64)
}

fn str_val(agent: &mut Agent, s: String) -> JsResult<Value> {
    Ok(agent.string(&s))
}

fn epoch_ms(ns: i128) -> f64 {
    ns.div_euclid(1_000_000) as f64
}

// ---------------------------------------------------------------------------- Instant

fn this_instant(agent: &mut Agent, this: Value, what: &str) -> JsResult<i128> {
    match data_of(agent, this) {
        Some(TemporalData::Instant(ns)) => Ok(ns),
        _ => Err(agent.type_error(&format!("Temporal.Instant.prototype.{what} called on an object that is not an Instant"))),
    }
}

fn in_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    need_new(agent, nt, "Instant")?;
    let ns = to_ns_bigint(agent, arg(args, 0))?;
    new_instant(agent, ns, nt)
}

fn in_from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = to_instant(agent, arg(args, 0))?;
    new_instant(agent, ns, None)
}

fn in_from_ms(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let n = agent.to_number(arg(args, 0))?;
    if !n.is_finite() || n.trunc() != n {
        return Err(agent.range_error("epochMilliseconds must be an integer"));
    }
    if n.abs() > 8.64e15 {
        return Err(agent.range_error("The instant is outside the range Temporal allows"));
    }
    new_instant(agent, n as i128 * 1_000_000, None)
}

fn in_from_ns(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = to_ns_bigint(agent, arg(args, 0))?;
    new_instant(agent, ns, None)
}

fn in_compare(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let a = to_instant(agent, arg(args, 0))?;
    let b = to_instant(agent, arg(args, 1))?;
    Ok(ordering(a.cmp(&b)))
}

fn in_epoch_ms(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = this_instant(agent, this, "epochMilliseconds")?;
    Ok(Value::Number(epoch_ms(ns)))
}

fn in_epoch_ns(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = this_instant(agent, this, "epochNanoseconds")?;
    Ok(bigint_value(agent, ns))
}

fn in_add_sub(agent: &mut Agent, this: Value, args: &[Value], sign: i32, what: &str) -> JsResult<Value> {
    let ns = this_instant(agent, this, what)?;
    let mut d = to_duration(agent, arg(args, 0))?;
    if sign < 0 {
        d = negate(&d);
    }
    if default_largest_unit(&d) <= DAY {
        return Err(agent.range_error("An instant cannot add years, months, weeks or days"));
    }
    let i = to_internal_24h(agent, &d)?;
    let r = add_instant(agent, ns, i.time)?;
    new_instant(agent, r, None)
}

fn in_add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    in_add_sub(agent, this, args, 1, "add")
}

fn in_subtract(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    in_add_sub(agent, this, args, -1, "subtract")
}

fn in_diff(agent: &mut Agent, this: Value, args: &[Value], since: bool) -> JsResult<Value> {
    let ns = this_instant(agent, this, if since { "since" } else { "until" })?;
    let other = to_instant(agent, arg(args, 0))?;
    let o = options_object(agent, arg(args, 1))?;
    let s = difference_settings(agent, since, o, UnitGroup::Time, &[], NANOSECOND, 6)?;
    let i = difference_instant(agent, ns, other, s.inc, s.smallest, s.mode)?;
    let mut r = from_internal(agent, &i, s.largest)?;
    if since {
        r = negate(&r);
    }
    new_duration(agent, r, None)
}

fn in_until(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    in_diff(agent, this, args, false)
}

fn in_since(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    in_diff(agent, this, args, true)
}

fn in_round(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = this_instant(agent, this, "round")?;
    let o = round_to_options(agent, arg(args, 0), "smallestUnit")?;
    let inc = get_rounding_increment(agent, o)?;
    let mode = get_rounding_mode(agent, o, RoundingMode::HalfExpand)?;
    let smallest = get_unit_option(agent, o, "smallestUnit")?;
    check_unit_group(agent, "smallestUnit", smallest, UnitGroup::Time, false, false)?;
    let Some(Some(unit)) = smallest else {
        return Err(agent.range_error("smallestUnit is required"));
    };
    validate_increment(agent, inc, NS_PER_DAY / unit_ns(unit), true)?;
    let r = round_as_if_positive(ns, inc * unit_ns(unit), mode);
    new_instant(agent, r, None)
}

fn in_equals(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = this_instant(agent, this, "equals")?;
    let o = to_instant(agent, arg(args, 0))?;
    Ok(Value::Bool(ns == o))
}

/// TemporalInstantToString.
pub fn instant_string(ns: i128, zone: Option<&Zone>, digits: Option<u32>) -> String {
    let utc = Zone::Named("UTC".into());
    let z = zone.unwrap_or(&utc);
    let off = z.offset_ns(ns);
    let dt = from_utc_ns(ns + off);
    let tz = match zone {
        None => "Z".to_string(),
        Some(_) => format_offset_rounded(off),
    };
    format!("{}{}", datetime_string(&dt, digits), tz)
}

fn in_to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = this_instant(agent, this, "toString")?;
    let o = options_object(agent, arg(args, 0))?;
    let digits = get_fractional_digits(agent, o)?;
    let mode = get_rounding_mode(agent, o, RoundingMode::Trunc)?;
    let smallest = get_unit_option(agent, o, "smallestUnit")?;
    let k = agent.heap.key("timeZone");
    let tzv = agent.get_prop(o, k)?;
    check_unit_group(agent, "smallestUnit", smallest, UnitGroup::Time, false, false)?;
    let smallest = smallest.flatten();
    if smallest == Some(HOUR) {
        return Err(agent.range_error("smallestUnit hour is not allowed here"));
    }
    let zone = if tzv.is_undefined() { None } else { Some(to_time_zone(agent, tzv)?) };
    let (p, u, i) = seconds_precision(agent, smallest, digits)?;
    let r = round_as_if_positive(ns, i * unit_ns(u), mode);
    if !is_valid_epoch_ns(r) {
        return Err(agent.range_error("The rounded instant is outside the range Temporal allows"));
    }
    str_val(agent, instant_string(r, zone.as_ref(), p))
}

fn in_to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = this_instant(agent, this, "toJSON")?;
    str_val(agent, instant_string(ns, None, None))
}

fn in_to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_instant(agent, this, "toLocaleString")?;
    locale_string(agent, this, args, "any", "all")
}

fn in_to_zoned(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ns = this_instant(agent, this, "toZonedDateTimeISO")?;
    let z = to_time_zone(agent, arg(args, 0))?;
    new_zoned(agent, ns, z, "iso8601", None)
}

fn date_to_instant(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = match this {
        Value::Object(o) => match agent.heap.obj(o).kind {
            ObjectKind::Date(t) => Some(t),
            _ => None,
        },
        _ => None,
    };
    let Some(t) = t else {
        return Err(agent.type_error("this is not a Date object"));
    };
    if !t.is_finite() {
        return Err(agent.range_error("Invalid Date"));
    }
    new_instant(agent, t as i128 * 1_000_000, None)
}

pub(crate) fn install_instant(agent: &mut Agent, t: ObjRef) {
    temporal_class(
        agent,
        t,
        "Instant",
        in_ctor,
        1,
        &[
            ("from", in_from, 1),
            ("fromEpochMilliseconds", in_from_ms, 1),
            ("fromEpochNanoseconds", in_from_ns, 1),
            ("compare", in_compare, 2),
        ],
        &[
            ("add", in_add, 1),
            ("subtract", in_subtract, 1),
            ("until", in_until, 1),
            ("since", in_since, 1),
            ("round", in_round, 1),
            ("equals", in_equals, 1),
            ("toString", in_to_string, 0),
            ("toLocaleString", in_to_locale_string, 0),
            ("toJSON", in_to_json, 0),
            ("valueOf", value_of, 0),
            ("toZonedDateTimeISO", in_to_zoned, 1),
        ],
        &[("epochMilliseconds", in_epoch_ms), ("epochNanoseconds", in_epoch_ns)],
        P_INSTANT,
    );
    let dp = agent.intrinsics.date_prototype;
    agent.define_builtin(dp, "toTemporalInstant", date_to_instant, 0);
}

// ---------------------------------------------------------------------------- ZonedDateTime

fn this_zoned(agent: &mut Agent, this: Value, what: &str) -> JsResult<(i128, Zone, Cal)> {
    match data_of(agent, this) {
        Some(TemporalData::Zoned(ns, z, c)) => Ok((ns, z, c)),
        _ => Err(agent.type_error(&format!(
            "Temporal.ZonedDateTime.prototype.{what} called on an object that is not a ZonedDateTime"
        ))),
    }
}

fn zdt_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    need_new(agent, nt, "ZonedDateTime")?;
    let ns = to_ns_bigint(agent, arg(args, 0))?;
    let Some(tz) = rust_string(agent, arg(args, 1)) else {
        return Err(agent.type_error("A time zone must be a string"));
    };
    let z = zone_from_identifier(&tz).ok_or_else(|| agent.range_error(&format!("Invalid time zone: {}", short(&tz))))?;
    let cv = arg(args, 2);
    let cal = if cv.is_undefined() {
        "iso8601"
    } else {
        let Some(c) = rust_string(agent, cv) else {
            return Err(agent.type_error("A calendar must be a string"));
        };
        canonical_calendar(&c).ok_or_else(|| agent.range_error(&format!("Unknown calendar: {}", short(&c))))?
    };
    new_zoned(agent, ns, z, cal, nt)
}

/// ToTemporalZonedDateTime.
pub fn to_zoned(agent: &mut Agent, v: Value, options: Value) -> JsResult<(i128, Zone, Cal)> {
    let mut beh = OffsetBehaviour::Option;
    let mut match_minutes = false;
    let (date, time, zone, offset, cal, dis, opt);
    if let Value::Object(o) = v {
        if let Some(TemporalData::Zoned(ns, z, c)) = data_of(agent, v) {
            let oo = options_object(agent, options)?;
            get_disambiguation(agent, oo)?;
            get_offset_option(agent, oo, "reject")?;
            get_overflow(agent, oo)?;
            return Ok((ns, z, c));
        }
        let c = calendar_with_iso_default(agent, o)?;
        let f = prepare_fields(
            agent,
            c,
            o,
            DATE_FIELDS,
            &[TIME_FIELDS, &[F::Offset, F::TimeZone]].concat(),
            Required::List(&[F::TimeZone]),
        )?;
        zone = f.time_zone.clone().unwrap_or(Zone::Offset(0));
        offset = f.offset.clone();
        let oo = options_object(agent, options)?;
        dis = get_disambiguation(agent, oo)?;
        opt = get_offset_option(agent, oo, "reject")?;
        let reject = get_overflow(agent, oo)?;
        let dt = datetime_from_fields(agent, c, f, reject)?;
        date = dt.date;
        time = Some(dt.time);
        cal = c;
        if offset.is_none() {
            beh = OffsetBehaviour::Wall;
        }
    } else {
        let Some(s) = rust_string(agent, v) else {
            return Err(agent.type_error("A zoned date-time must be a string or an object"));
        };
        let p = parse_iso(&s, Kind::Zoned).ok_or_else(|| agent.range_error(&format!("Invalid zoned date-time: {}", short(&s))))?;
        let tz = p.tz.clone().unwrap_or_default();
        zone = zone_from_identifier(&tz).ok_or_else(|| agent.range_error(&format!("Invalid time zone: {}", short(&tz))))?;
        offset = p.offset.map(|(ns, _)| format_offset_ns(ns));
        if p.z {
            beh = OffsetBehaviour::Exact;
        } else if p.offset.is_none() {
            beh = OffsetBehaviour::Wall;
        }
        cal = parsed_calendar(agent, &p)?;
        match_minutes = !p.offset.is_some_and(|(_, sub)| sub);
        let oo = options_object(agent, options)?;
        dis = get_disambiguation(agent, oo)?;
        opt = get_offset_option(agent, oo, "reject")?;
        get_overflow(agent, oo)?;
        date = p.date.unwrap_or_default();
        time = p.time;
    }
    let off_ns = if beh == OffsetBehaviour::Option { offset.as_deref().and_then(parse_offset_string).unwrap_or(0) } else { 0 };
    let ns = interpret_offset(agent, &date, time, beh, off_ns, &zone, dis, opt, match_minutes)?;
    Ok((ns, zone, cal))
}

fn zdt_from(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = to_zoned(agent, arg(args, 0), arg(args, 1))?;
    new_zoned(agent, ns, z, c, None)
}

fn zdt_compare(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (a, _, _) = to_zoned(agent, arg(args, 0), Value::Undefined)?;
    let (b, _, _) = to_zoned(agent, arg(args, 1), Value::Undefined)?;
    Ok(ordering(a.cmp(&b)))
}

fn zdt_get(agent: &mut Agent, this: Value, field: &str) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, field)?;
    let dt = datetime_in_zone(&z, ns);
    Ok(match field {
        "timeZoneId" => {
            let id = z.id();
            agent.string(&id)
        }
        "hour" | "minute" | "second" | "millisecond" | "microsecond" | "nanosecond" => time_prop(&dt.time, field),
        "epochMilliseconds" => Value::Number(epoch_ms(ns)),
        "epochNanoseconds" => bigint_value(agent, ns),
        "offsetNanoseconds" => Value::Number(z.offset_ns(ns) as f64),
        "offset" => {
            let s = format_offset_ns(z.offset_ns(ns));
            agent.string(&s)
        }
        "hoursInDay" => {
            let today = dt.date;
            let tomorrow = balance_date(today.year, today.month, today.day + 1);
            let a = start_of_day(agent, &z, &today)?;
            let b = start_of_day(agent, &z, &tomorrow)?;
            Value::Number(total_time(b - a, HOUR))
        }
        _ => date_prop(agent, &dt.date, c, field),
    })
}

getters! { zdt_get;
    zdt_calendar_id = "calendarId", zdt_time_zone_id = "timeZoneId", zdt_era = "era", zdt_era_year = "eraYear",
    zdt_year = "year", zdt_month = "month", zdt_month_code = "monthCode", zdt_day = "day", zdt_hour = "hour",
    zdt_minute = "minute", zdt_second = "second", zdt_ms = "millisecond", zdt_us = "microsecond",
    zdt_ns = "nanosecond", zdt_epoch_ms = "epochMilliseconds", zdt_epoch_ns = "epochNanoseconds",
    zdt_day_of_week = "dayOfWeek", zdt_day_of_year = "dayOfYear", zdt_week_of_year = "weekOfYear",
    zdt_year_of_week = "yearOfWeek", zdt_hours_in_day = "hoursInDay", zdt_days_in_week = "daysInWeek",
    zdt_days_in_month = "daysInMonth", zdt_days_in_year = "daysInYear", zdt_months_in_year = "monthsInYear",
    zdt_in_leap_year = "inLeapYear", zdt_offset_ns = "offsetNanoseconds", zdt_offset = "offset",
}

fn zdt_with(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "with")?;
    let o = partial_object(agent, arg(args, 0))?;
    let off = z.offset_ns(ns);
    let dt = datetime_in_zone(&z, ns);
    let mut fields = datetime_fields(c, &dt);
    fields.offset = Some(format_offset_ns(off));
    let partial = prepare_fields(agent, c, o, DATE_FIELDS, &[TIME_FIELDS, &[F::Offset]].concat(), Required::Partial)?;
    let merged = merge_fields(c, &fields, &partial);
    let oo = options_object(agent, arg(args, 1))?;
    let dis = get_disambiguation(agent, oo)?;
    let opt = get_offset_option(agent, oo, "prefer")?;
    let reject = get_overflow(agent, oo)?;
    let offset = merged.offset.clone();
    let r = datetime_from_fields(agent, c, merged, reject)?;
    let new_off = offset.as_deref().and_then(parse_offset_string).unwrap_or(0);
    let ns = interpret_offset(agent, &r.date, Some(r.time), OffsetBehaviour::Option, new_off, &z, dis, opt, false)?;
    new_zoned(agent, ns, z, c, None)
}

fn zdt_with_plain_time(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "withPlainTime")?;
    let dt = datetime_in_zone(&z, ns);
    let v = arg(args, 0);
    let r = if v.is_undefined() {
        start_of_day(agent, &z, &dt.date)?
    } else {
        let t = to_time(agent, v, Value::Undefined)?;
        epoch_ns_for(agent, &z, &DateTime { date: dt.date, time: t }, Disambiguation::Compatible)?
    };
    new_zoned(agent, r, z, c, None)
}

fn zdt_with_time_zone(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, _, c) = this_zoned(agent, this, "withTimeZone")?;
    let z = to_time_zone(agent, arg(args, 0))?;
    new_zoned(agent, ns, z, c, None)
}

fn zdt_with_calendar(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, _) = this_zoned(agent, this, "withCalendar")?;
    let c = to_calendar(agent, arg(args, 0))?;
    new_zoned(agent, ns, z, c, None)
}

fn zdt_add_sub(agent: &mut Agent, this: Value, args: &[Value], sign: i32, what: &str) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, what)?;
    let mut d = to_duration(agent, arg(args, 0))?;
    if sign < 0 {
        d = negate(&d);
    }
    let oo = options_object(agent, arg(args, 1))?;
    let reject = get_overflow(agent, oo)?;
    let i = to_internal(&d);
    let r = add_zoned(agent, ns, &z, c, &i, reject)?;
    new_zoned(agent, r, z, c, None)
}

fn zdt_add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    zdt_add_sub(agent, this, args, 1, "add")
}

fn zdt_subtract(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    zdt_add_sub(agent, this, args, -1, "subtract")
}

fn zdt_diff(agent: &mut Agent, this: Value, args: &[Value], since: bool) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, if since { "since" } else { "until" })?;
    let (ons, oz, oc) = to_zoned(agent, arg(args, 0), Value::Undefined)?;
    if c != oc {
        return Err(agent.range_error("The zoned date-times are in different calendars"));
    }
    let o = options_object(agent, arg(args, 1))?;
    let s = difference_settings(agent, since, o, UnitGroup::DateTime, &[], NANOSECOND, HOUR)?;
    let mut r = if s.largest >= HOUR {
        let i = difference_instant(agent, ns, ons, s.inc, s.smallest, s.mode)?;
        from_internal(agent, &i, s.largest)?
    } else {
        if z.canonical() != oz.canonical() {
            return Err(agent.range_error("Differences in days or larger units need the same time zone"));
        }
        if ns == ons {
            [0.0; 10]
        } else {
            let i = difference_zoned_rounding(agent, ns, ons, &z, c, s.largest, s.inc, s.smallest, s.mode)?;
            from_internal(agent, &i, HOUR)?
        }
    };
    if since {
        r = negate(&r);
    }
    new_duration(agent, r, None)
}

fn zdt_until(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    zdt_diff(agent, this, args, false)
}

fn zdt_since(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    zdt_diff(agent, this, args, true)
}

fn zdt_round(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "round")?;
    let (unit, inc, mode) = round_day_options(agent, arg(args, 0))?;
    if unit == NANOSECOND && inc == 1 {
        return new_zoned(agent, ns, z, c, None);
    }
    let dt = datetime_in_zone(&z, ns);
    let r = if unit == DAY {
        let start = start_of_day(agent, &z, &dt.date)?;
        let next = balance_date(dt.date.year, dt.date.month, dt.date.day + 1);
        let end = start_of_day(agent, &z, &next)?;
        let len = end - start;
        // A date that starts twice (Antarctica/Casey, 2010-03-05): past the next day's first
        // start the day still rounds to its own start or the next (proposal-temporal #3312).
        let progress = (ns - start).min(len - 1);
        let rounded = round_time_to_increment(agent, progress, len, mode)?;
        start + rounded
    } else {
        let rd = round_datetime(&dt, inc, unit, mode);
        let off = z.offset_ns(ns);
        interpret_offset(
            agent,
            &rd.date,
            Some(rd.time),
            OffsetBehaviour::Option,
            off,
            &z,
            Disambiguation::Compatible,
            OffsetOption::Prefer,
            false,
        )?
    };
    new_zoned(agent, r, z, c, None)
}

fn zdt_equals(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "equals")?;
    let (ons, oz, oc) = to_zoned(agent, arg(args, 0), Value::Undefined)?;
    Ok(Value::Bool(ns == ons && z.canonical() == oz.canonical() && c == oc))
}

/// TemporalZonedDateTimeToString.
#[allow(clippy::too_many_arguments)]
pub fn zoned_string(
    ns: i128,
    z: &Zone,
    c: Cal,
    digits: Option<u32>,
    show_cal: &str,
    show_tz: &str,
    show_offset: bool,
    inc: i128,
    unit: Unit,
    mode: RoundingMode,
) -> String {
    let ns = round_as_if_positive(ns, inc * unit_ns(unit), mode);
    let off = z.offset_ns(ns);
    let dt = from_utc_ns(ns + off);
    let mut s = datetime_string(&dt, digits);
    if show_offset {
        s.push_str(&format_offset_rounded(off));
    }
    match show_tz {
        "never" => {}
        "critical" => s.push_str(&format!("[!{}]", z.id())),
        _ => s.push_str(&format!("[{}]", z.id())),
    }
    s.push_str(&calendar_annotation(c, show_cal));
    s
}

fn zdt_to_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "toString")?;
    let o = options_object(agent, arg(args, 0))?;
    let show_cal = show_calendar_option(agent, o)?;
    let digits = get_fractional_digits(agent, o)?;
    let show_offset = get_string_option(agent, o, "offset", &["auto", "never"], Some("auto"))?;
    let mode = get_rounding_mode(agent, o, RoundingMode::Trunc)?;
    let smallest = get_unit_option(agent, o, "smallestUnit")?;
    let show_tz = get_string_option(agent, o, "timeZoneName", &["auto", "never", "critical"], Some("auto"))?;
    check_unit_group(agent, "smallestUnit", smallest, UnitGroup::Time, false, false)?;
    let smallest = smallest.flatten();
    if smallest == Some(HOUR) {
        return Err(agent.range_error("smallestUnit hour is not allowed here"));
    }
    let (p, u, i) = seconds_precision(agent, smallest, digits)?;
    let r = round_as_if_positive(ns, i * unit_ns(u), mode);
    if !is_valid_epoch_ns(r) {
        return Err(agent.range_error("The rounded instant is outside the range Temporal allows"));
    }
    let s = zoned_string(
        ns,
        &z,
        c,
        p,
        &show_cal,
        show_tz.as_deref().unwrap_or("auto"),
        show_offset.as_deref() != Some("never"),
        i,
        u,
        mode,
    );
    str_val(agent, s)
}

fn zdt_to_json(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "toJSON")?;
    str_val(agent, zoned_string(ns, &z, c, None, "auto", "auto", true, 1, NANOSECOND, RoundingMode::Trunc))
}

fn zdt_to_locale_string(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    this_zoned(agent, this, "toLocaleString")?;
    locale_string(agent, this, args, "any", "all")
}

fn zdt_start_of_day(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "startOfDay")?;
    let dt = datetime_in_zone(&z, ns);
    let r = start_of_day(agent, &z, &dt.date)?;
    new_zoned(agent, r, z, c, None)
}

fn zdt_transition(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "getTimeZoneTransition")?;
    let o = round_to_options(agent, arg(args, 0), "direction")?;
    let dir = get_string_option(agent, o, "direction", &["next", "previous"], None)?;
    let Some(dir) = dir else {
        return Err(agent.range_error("direction is required"));
    };
    let Zone::Named(name) = &z else { return Ok(Value::Null) };
    let t = if dir == "next" {
        crate::intl::tz::next_transition(name, ns)
    } else {
        crate::intl::tz::previous_transition(name, ns)
    };
    match t {
        Some(t) if is_valid_epoch_ns(t) => new_zoned(agent, t, z, c, None),
        _ => Ok(Value::Null),
    }
}

fn zdt_to_instant(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, _, _) = this_zoned(agent, this, "toInstant")?;
    new_instant(agent, ns, None)
}

fn zdt_to_date(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "toPlainDate")?;
    let dt = datetime_in_zone(&z, ns);
    new_date(agent, dt.date, c, None)
}

fn zdt_to_time(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, _) = this_zoned(agent, this, "toPlainTime")?;
    let dt = datetime_in_zone(&z, ns);
    create(agent, TemporalData::PlainTime(dt.time), None)
}

fn zdt_to_datetime(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (ns, z, c) = this_zoned(agent, this, "toPlainDateTime")?;
    let dt = datetime_in_zone(&z, ns);
    new_datetime(agent, dt, c, None)
}

pub(crate) fn install_zoned(agent: &mut Agent, t: ObjRef) {
    temporal_class(
        agent,
        t,
        "ZonedDateTime",
        zdt_ctor,
        2,
        &[("from", zdt_from, 1), ("compare", zdt_compare, 2)],
        &[
            ("with", zdt_with, 1),
            ("withPlainTime", zdt_with_plain_time, 0),
            ("withTimeZone", zdt_with_time_zone, 1),
            ("withCalendar", zdt_with_calendar, 1),
            ("add", zdt_add, 1),
            ("subtract", zdt_subtract, 1),
            ("until", zdt_until, 1),
            ("since", zdt_since, 1),
            ("round", zdt_round, 1),
            ("equals", zdt_equals, 1),
            ("toString", zdt_to_string, 0),
            ("toLocaleString", zdt_to_locale_string, 0),
            ("toJSON", zdt_to_json, 0),
            ("valueOf", value_of, 0),
            ("startOfDay", zdt_start_of_day, 0),
            ("getTimeZoneTransition", zdt_transition, 1),
            ("toInstant", zdt_to_instant, 0),
            ("toPlainDate", zdt_to_date, 0),
            ("toPlainTime", zdt_to_time, 0),
            ("toPlainDateTime", zdt_to_datetime, 0),
        ],
        &[
            ("calendarId", zdt_calendar_id),
            ("timeZoneId", zdt_time_zone_id),
            ("era", zdt_era),
            ("eraYear", zdt_era_year),
            ("year", zdt_year),
            ("month", zdt_month),
            ("monthCode", zdt_month_code),
            ("day", zdt_day),
            ("hour", zdt_hour),
            ("minute", zdt_minute),
            ("second", zdt_second),
            ("millisecond", zdt_ms),
            ("microsecond", zdt_us),
            ("nanosecond", zdt_ns),
            ("epochMilliseconds", zdt_epoch_ms),
            ("epochNanoseconds", zdt_epoch_ns),
            ("dayOfWeek", zdt_day_of_week),
            ("dayOfYear", zdt_day_of_year),
            ("weekOfYear", zdt_week_of_year),
            ("yearOfWeek", zdt_year_of_week),
            ("hoursInDay", zdt_hours_in_day),
            ("daysInWeek", zdt_days_in_week),
            ("daysInMonth", zdt_days_in_month),
            ("daysInYear", zdt_days_in_year),
            ("monthsInYear", zdt_months_in_year),
            ("inLeapYear", zdt_in_leap_year),
            ("offsetNanoseconds", zdt_offset_ns),
            ("offset", zdt_offset),
        ],
        P_ZONED,
    );
}

// ---------------------------------------------------------------------------- Temporal.Now

fn now_ns() -> i128 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_nanos() as i128,
        Err(e) => -(e.duration().as_nanos() as i128),
    }
}

/// SystemTimeZoneIdentifier: the host's zone (UTC until the host gives one).
fn system_zone() -> Zone {
    Zone::Named("UTC".into())
}

fn now_zone(agent: &mut Agent, v: Value) -> JsResult<Zone> {
    if v.is_undefined() {
        Ok(system_zone())
    } else {
        to_time_zone(agent, v)
    }
}

fn now_instant(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    new_instant(agent, now_ns(), None)
}

fn now_tz(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let id = system_zone().id();
    Ok(agent.string(&id))
}

fn now_zoned(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let z = now_zone(agent, arg(args, 0))?;
    new_zoned(agent, now_ns(), z, "iso8601", None)
}

fn now_datetime(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let z = now_zone(agent, arg(args, 0))?;
    let dt = datetime_in_zone(&z, now_ns());
    new_datetime(agent, dt, "iso8601", None)
}

fn now_date(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let z = now_zone(agent, arg(args, 0))?;
    let dt = datetime_in_zone(&z, now_ns());
    new_date(agent, dt.date, "iso8601", None)
}

fn now_time(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let z = now_zone(agent, arg(args, 0))?;
    let dt = datetime_in_zone(&z, now_ns());
    create(agent, TemporalData::PlainTime(dt.time), None)
}

pub(crate) fn install_now(agent: &mut Agent, t: ObjRef) {
    let op = agent.intrinsics.object_prototype;
    let now = agent.new_object(Some(op));
    tag(agent, now, "Temporal.Now");
    for (n, f, l) in [
        ("instant", now_instant as NativeFn, 0),
        ("timeZoneId", now_tz, 0),
        ("zonedDateTimeISO", now_zoned, 0),
        ("plainDateTimeISO", now_datetime, 0),
        ("plainDateISO", now_date, 0),
        ("plainTimeISO", now_time, 0),
    ] {
        agent.define_builtin(now, n, f, l);
    }
    agent.define_value(t, "Now", Value::Object(now), Attrs::data(true, false, true));
}

// ---------------------------------------------------------------------------- toLocaleString

/// toLocaleString for a Temporal object: an Intl.DateTimeFormat of the locales and options
/// (required and default fields as the type asks), formatting the object.
pub fn locale_string(agent: &mut Agent, this: Value, args: &[Value], required: &str, defaults: &str) -> JsResult<Value> {
    crate::builtins::intl::datetime::temporal_to_locale(agent, this, arg(args, 0), arg(args, 1), required, defaults)
}
