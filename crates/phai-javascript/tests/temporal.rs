//! Temporal: the Buddhist calendar of th-TH, time zones on the crate's tzdata (summer time,
//! gaps and repeated hours), durations rounded relative to a date, the string grammar and
//! odd input (huge years, long strings, values at the limits).

use phai_javascript::runtime::{Agent, Value};
use phai_javascript::vm::interp::ScriptError;

/// The completion value as text; a throw as "throw " and the error's name.
fn run(src: &str) -> String {
    let mut a = Agent::new();
    match a.eval_script(src) {
        Ok(Value::Object(_)) => "[object]".into(),
        Ok(v) => {
            let s = a.to_string(v).unwrap();
            a.heap.to_rust_string(s)
        }
        Err(ScriptError::Thrown(Value::Object(o))) => {
            let kn = a.names.name;
            let n = a.get_prop(o, kn).unwrap_or(Value::Undefined);
            let s = a.to_string(n).unwrap();
            format!("throw {}", a.heap.to_rust_string(s))
        }
        Err(e) => format!("{e:?}"),
    }
}

#[test]
fn buddhist_calendar() {
    assert_eq!(run("Temporal.PlainDate.from('2026-12-18[u-ca=buddhist]').year"), "2569");
    assert_eq!(run("Temporal.PlainDate.from('2026-12-18[u-ca=buddhist]').era"), "be");
    assert_eq!(run("Temporal.PlainDate.from({ year: 2569, month: 12, day: 18, calendar: 'buddhist' }).toString()"), "2026-12-18[u-ca=buddhist]");
    assert_eq!(run("Temporal.PlainDate.from({ era: 'be', eraYear: 2567, monthCode: 'M02', day: 29, calendar: 'buddhist' }).toString()"), "2024-02-29[u-ca=buddhist]");
    assert_eq!(run("new Temporal.PlainDate(2026, 12, 18).withCalendar('buddhist').toLocaleString('th-TH', { dateStyle: 'long', calendar: 'buddhist' })"), "18 ธันวาคม 2569");
    assert_eq!(run("new Temporal.PlainDate(2026, 12, 18).toLocaleString('th-TH')"), "18/12/2569");
    assert_eq!(run("Temporal.PlainDate.from({ era: 'xx', eraYear: 1, month: 1, day: 1, calendar: 'buddhist' })"), "throw RangeError");
    assert_eq!(run("Temporal.PlainDate.from({ era: 'be', month: 1, day: 1, calendar: 'buddhist' })"), "throw TypeError");
}

#[test]
fn time_zones() {
    // Los Angeles springs forward on 2026-03-08 at 02:00: the hour does not exist.
    assert_eq!(
        run("Temporal.ZonedDateTime.from('2026-03-08T02:30[America/Los_Angeles]').toString()"),
        "2026-03-08T03:30:00-07:00[America/Los_Angeles]"
    );
    assert_eq!(
        run("Temporal.ZonedDateTime.from('2026-03-08T02:30[America/Los_Angeles]', { disambiguation: 'earlier' }).toString()"),
        "2026-03-08T01:30:00-08:00[America/Los_Angeles]"
    );
    assert_eq!(run("Temporal.ZonedDateTime.from('2026-03-08T02:30[America/Los_Angeles]', { disambiguation: 'reject' })"), "throw RangeError");
    // ...and falls back on 2026-11-01: 01:30 happens twice.
    assert_eq!(
        run("Temporal.ZonedDateTime.from('2026-11-01T01:30-08:00[America/Los_Angeles]').offset"),
        "-08:00"
    );
    assert_eq!(run("Temporal.ZonedDateTime.from('2026-11-01T12:00[America/Los_Angeles]').hoursInDay"), "25");
    assert_eq!(run("Temporal.ZonedDateTime.from('2026-03-08T12:00[America/Los_Angeles]').hoursInDay"), "23");
    assert_eq!(run("Temporal.ZonedDateTime.from('2026-12-18T12:00[Asia/Bangkok]').offset"), "+07:00");
    assert_eq!(
        run("Temporal.ZonedDateTime.from('2026-06-01T00:00[Europe/London]').getTimeZoneTransition('next').toString()"),
        "2026-10-25T01:00:00+00:00[Europe/London]"
    );
    assert_eq!(run("Temporal.ZonedDateTime.from('2026-06-01T00:00[UTC]').getTimeZoneTransition('next')"), "null");
    // Links keep their names and compare equal to the zone.
    assert_eq!(run("Temporal.ZonedDateTime.from('2020-01-01T00:00[Asia/Calcutta]').timeZoneId"), "Asia/Calcutta");
    assert_eq!(
        run("Temporal.ZonedDateTime.from('2020-01-01T00:00[Asia/Calcutta]').equals('2020-01-01T00:00[Asia/Kolkata]')"),
        "true"
    );
    assert_eq!(run("Temporal.ZonedDateTime.from('2020-01-01T00:00[Mars/Olympus]')"), "throw RangeError");
}

#[test]
fn durations() {
    assert_eq!(run("Temporal.Duration.from('P1Y2M3W4DT5H6M7.008009010S').toString()"), "P1Y2M3W4DT5H6M7.00800901S");
    assert_eq!(run("Temporal.Duration.from({ hours: 25 }).round({ largestUnit: 'day' }).toString()"), "P1DT1H");
    assert_eq!(run("Temporal.Duration.from({ months: 1 }).total({ unit: 'day', relativeTo: '2026-02-01' })"), "28");
    assert_eq!(run("Temporal.Duration.from({ days: 45 }).round({ largestUnit: 'month', relativeTo: '2026-01-31' }).toString()"), "P1M17D");
    assert_eq!(run("Temporal.PlainDate.from('2026-01-31').until('2026-03-01', { largestUnit: 'month' }).toString()"), "P1M1D");
    assert_eq!(run("Temporal.PlainDate.from('2024-02-29').add({ years: 1 }).toString()"), "2025-02-28");
    assert_eq!(run("Temporal.PlainDate.from('2024-02-29').add({ years: 1 }, { overflow: 'reject' })"), "throw RangeError");
    assert_eq!(run("Temporal.Duration.from({ years: 1 }).add({ days: 1 })"), "throw RangeError");
    assert_eq!(run("Temporal.Duration.compare({ hours: 24 }, { days: 1 })"), "0");
    assert_eq!(run("new Temporal.Duration(1, -1)"), "throw RangeError");
    assert_eq!(run("new Temporal.Duration(2 ** 32)"), "throw RangeError");
    assert_eq!(run("Temporal.Duration.from({ seconds: Number.MAX_SAFE_INTEGER }).toString()"), "PT9007199254740991S");
    assert_eq!(run("Temporal.Duration.from({ seconds: Number.MAX_SAFE_INTEGER + 1 })"), "throw RangeError");
}

#[test]
fn strings_and_limits() {
    assert_eq!(run("Temporal.Instant.from('1970-01-01T00:00Z').epochNanoseconds"), "0");
    assert_eq!(run("Temporal.Instant.from('2026-12-18T07:00+07:00').toString()"), "2026-12-18T00:00:00Z");
    assert_eq!(run("Temporal.PlainDate.from('+275760-09-13').toString()"), "+275760-09-13");
    assert_eq!(run("Temporal.PlainDate.from('+275760-09-14')"), "throw RangeError");
    assert_eq!(run("Temporal.PlainDate.from('-000000-01-01')"), "throw RangeError");
    assert_eq!(run("Temporal.PlainTime.from('T1214').toString()"), "12:14:00");
    assert_eq!(run("Temporal.PlainTime.from('1214')"), "throw RangeError");
    assert_eq!(run("Temporal.PlainDate.from('2026-12-18' + 'x'.repeat(100000))"), "throw RangeError");
    assert_eq!(run("Temporal.PlainDate.from('2026-12-18[!foo=bar]')"), "throw RangeError");
    assert_eq!(run("Temporal.PlainDate.from('2026-12-18[foo=bar]').toString()"), "2026-12-18");
    assert_eq!(run("Temporal.PlainDate.from({ year: 1e300, month: 1, day: 1 })"), "throw RangeError");
    assert_eq!(run("new Temporal.Instant(8640000000000000000001n)"), "throw RangeError");
    assert_eq!(run("Temporal.Instant.fromEpochMilliseconds(8.64e15).toString()"), "+275760-09-13T00:00:00Z");
    assert_eq!(run("new Date(0).toTemporalInstant().toString()"), "1970-01-01T00:00:00Z");
    assert_eq!(run("Temporal.PlainDate.from('2026-12-18') < Temporal.PlainDate.from('2026-12-19')"), "throw TypeError");
}

#[test]
fn formatting() {
    // DateTimeFormat takes each Temporal type with the fields it has.
    assert_eq!(run("new Intl.DateTimeFormat('en', { calendar: 'iso8601' }).format(Temporal.PlainDate.from('2026-12-18'))"), "12/18/2026");
    assert_eq!(run("new Intl.DateTimeFormat('en').format(Temporal.PlainTime.from('13:05:09'))"), "1:05:09\u{202f}PM");
    assert_eq!(run("new Intl.DateTimeFormat('en', { year: 'numeric', calendar: 'iso8601' }).format(Temporal.PlainMonthDay.from('12-18'))"), "throw TypeError");
    assert_eq!(run("new Intl.DateTimeFormat('en', { dateStyle: 'short' }).format(Temporal.PlainTime.from('13:05'))"), "throw TypeError");
    assert_eq!(run("new Intl.DateTimeFormat('en').format(Temporal.PlainYearMonth.from('2026-12'))"), "throw RangeError");
    assert_eq!(run("new Intl.DateTimeFormat('en').format(Temporal.ZonedDateTime.from('2026-12-18T00:00[UTC]'))"), "throw TypeError");
    // Plain values keep their wall clock whatever the format's zone.
    assert_eq!(
        run("new Intl.DateTimeFormat('en', { timeZone: 'Pacific/Kiritimati', timeStyle: 'short' }).format(Temporal.PlainTime.from('09:30'))"),
        "9:30\u{202f}AM"
    );
    // A ZonedDateTime formats in its own zone and names it.
    assert_eq!(run("Temporal.ZonedDateTime.from('2026-12-18T09:30[Asia/Bangkok]').toLocaleString('en')"), "12/18/2026, 9:30:00\u{202f}AM GMT+7");
    assert_eq!(run("Temporal.ZonedDateTime.from('2026-12-18T09:30[Asia/Bangkok]').toLocaleString('en', { timeZone: 'UTC' })"), "throw TypeError");
    assert_eq!(run("Temporal.ZonedDateTime.from('2026-07-01T09:30[America/Los_Angeles]').toLocaleString('en-US')"), "7/1/2026, 9:30:00\u{202f}AM PDT");
    // A Duration's own fields, even with its getters replaced; a duration string.
    assert_eq!(
        run("const d = Temporal.Duration.from('PT1H30M'); Object.defineProperty(Temporal.Duration.prototype, 'hours', { get() { throw 1 } }); d.toLocaleString('en')"),
        "1 hr, 30 min"
    );
    assert_eq!(run("new Intl.DurationFormat('en').format('P2D')"), "2 days");
    // Links that zone.tab does not list follow their target, history included.
    assert_eq!(
        run("Temporal.ZonedDateTime.from('1950-01-01T00:00[Asia/Chongqing]').offset === Temporal.ZonedDateTime.from('1950-01-01T00:00[Asia/Shanghai]').offset"),
        "true"
    );
}
