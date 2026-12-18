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

/// The calendars of calendar.rs against dates known from outside: new years, eras, a
/// Chinese leap month, Hebrew Adar I, month arithmetic that constrains, and odd input.
#[test]
fn other_calendars() {
    let day = |iso: &str, cal: &str, prop: &str| run(&format!("Temporal.PlainDate.from('{iso}[u-ca={cal}]').{prop}"));
    // New years of 2026.
    assert_eq!(day("2026-02-17", "chinese", "monthCode"), "M01");
    assert_eq!(day("2026-02-17", "chinese", "day"), "1");
    assert_eq!(day("2026-02-16", "chinese", "monthCode"), "M12");
    assert_eq!(day("2026-02-17", "dangi", "day"), "1");
    assert_eq!(day("2026-09-12", "hebrew", "year"), "5787");
    assert_eq!(day("2026-09-12", "hebrew", "monthCode"), "M01");
    assert_eq!(day("2026-09-12", "hebrew", "day"), "1");
    assert_eq!(day("2026-09-11", "ethiopic", "year"), "2019");
    assert_eq!(day("2026-09-11", "ethiopic", "day"), "1");
    assert_eq!(day("2026-09-11", "coptic", "year"), "1743");
    assert_eq!(day("2026-03-22", "indian", "year"), "1948");
    assert_eq!(day("2026-03-22", "indian", "dayOfYear"), "1");
    assert_eq!(day("2026-12-18", "roc", "year"), "115");
    assert_eq!(day("2026-12-18", "japanese", "era"), "reiwa");
    assert_eq!(day("2026-12-18", "japanese", "eraYear"), "8");
    assert_eq!(day("1989-01-07", "japanese", "era"), "showa");
    assert_eq!(day("1989-01-08", "japanese", "era"), "heisei");
    // The leap sixth month of 2025, and Adar I of 5784.
    assert_eq!(day("2025-07-25", "chinese", "monthCode"), "M06L");
    assert_eq!(day("2025-07-25", "chinese", "month"), "7");
    assert_eq!(day("2025-07-25", "chinese", "monthsInYear"), "13");
    assert_eq!(day("2024-02-24", "hebrew", "monthCode"), "M05L");
    assert_eq!(day("2024-02-24", "hebrew", "inLeapYear"), "true");
    // A year on from Adar I goes to Adar (constrain) or throws (reject).
    let adar = "Temporal.PlainDate.from({ calendar: 'hebrew', year: 5784, monthCode: 'M05L', day: 15 })";
    assert_eq!(run(&format!("{adar}.add({{ years: 1 }}).monthCode")), "M06");
    assert_eq!(run(&format!("{adar}.add({{ years: 1 }}, {{ overflow: 'reject' }})")), "throw RangeError");
    assert_eq!(run(&format!("{adar}.until({adar}.add({{ months: 14 }}), {{ largestUnit: 'years' }}).toString()")), "P1Y1M");
    // Islamic months alternate 30 and 29 days; the civil and tabular epochs are a day apart.
    assert_eq!(day("2024-03-11", "islamic-civil", "monthCode"), "M09");
    assert_eq!(day("2024-03-11", "islamic-civil", "daysInMonth"), "30");
    assert_eq!(day("2024-03-10", "islamic-tbla", "day"), "1");
    assert_eq!(run("Temporal.PlainDate.from('2024-03-11[u-ca=islamic]')"), "throw RangeError");
    // Month days keep a reference year at or before 1972.
    assert_eq!(run("Temporal.PlainMonthDay.from({ calendar: 'hebrew', monthCode: 'M05L', day: 1 }).toString()"), "1970-02-07[u-ca=hebrew]");
    assert_eq!(run("Temporal.PlainMonthDay.from({ calendar: 'chinese', monthCode: 'M09', day: 1 }).monthCode"), "M09");
    assert_eq!(run("Temporal.PlainMonthDay.from({ calendar: 'chinese', month: 9, day: 1 })"), "throw TypeError");
    // Huge years throw at once rather than counting months.
    assert_eq!(run("Temporal.PlainDate.from({ calendar: 'chinese', year: 999999, month: 1, day: 1 })"), "throw RangeError");
    assert_eq!(run("Temporal.PlainDate.from('2026-12-18[u-ca=hebrew]').add({ years: 400000 })"), "throw RangeError");
    assert_eq!(run("Temporal.PlainDate.from('1900-01-01[u-ca=chinese]').until('2100-01-01[u-ca=chinese]', { largestUnit: 'months' }).months > 2400"), "true");
    // DateTimeFormat in these calendars, with CLDR's names.
    let fmt = |loc: &str, opts: &str, utc: &str| run(&format!("new Intl.DateTimeFormat('{loc}', {{ timeZone: 'UTC', {opts} }}).format(Date.UTC({utc}))"));
    assert_eq!(fmt("zh-u-ca-chinese", "year: 'numeric'", "2019, 5, 1"), "2019己亥年");
    assert_eq!(
        run("new Intl.DateTimeFormat('zh-u-ca-chinese', { year: 'numeric', timeZone: 'UTC' }).formatToParts(Date.UTC(2019, 5, 1)).map(p => p.type).join()"),
        "relatedYear,yearName,literal"
    );
    assert_eq!(fmt("en-u-ca-chinese", "month: 'numeric'", "2025, 6, 25"), "6bis");
    assert_eq!(run("new Intl.DateTimeFormat('en-u-ca-hebrew', { dateStyle: 'long', timeZone: 'UTC' }).format(Date.UTC(2024, 1, 24)).includes('Adar I 5784') || 'no'"), "true");
    assert_eq!(run("new Intl.DateTimeFormat('en-u-ca-islamic-civil', { dateStyle: 'long', timeZone: 'UTC' }).format(Date.UTC(2024, 2, 11)).includes('Ramadan')"), "true");
    assert_eq!(fmt("en-u-ca-japanese", "era: 'long', year: 'numeric'", "2026, 11, 18"), "8 Reiwa");
    assert_eq!(run("new Intl.DateTimeFormat('en', { calendar: 'islamicc' }).resolvedOptions().calendar"), "islamic-civil");
    assert_eq!(run("Intl.supportedValuesOf('calendar').length"), "16");
}

/// Umm al-Qura's table (ICU's month lengths, src/intl/data/umalqura.txt) against what
/// Test262's islamic-umalqura tests state: the leap years of 1390-1469 (daysInYear/
/// basic-islamic-umalqura), the months of 1390 and 1391 (daysInMonth), dates read from strings
/// (roundtrip-from-string), the last day of 1500 (extreme-dates); islamic-civil outside it.
#[test]
fn umm_al_qura() {
    let leap = [
        1390, 1392, 1397, 1399, 1403, 1405, 1406, 1411, 1412, 1414, 1418, 1420, 1425, 1426, 1428, 1433, 1435, 1439, 1441, 1443, 1447, 1448,
        1451, 1454, 1455, 1457, 1462, 1463, 1467, 1469,
    ];
    let got = run("let a = []; for (let y = 1390; y < 1470; y++) { const d = Temporal.PlainDate.from({ calendar: 'islamic-umalqura', year: y, month: 1, day: 1 }); if (d.inLeapYear) { if (d.daysInYear !== 355) throw 1; a.push(y) } else if (d.daysInYear !== 354) throw 2 } a.join()");
    assert_eq!(got, leap.map(|y| y.to_string()).join(","));
    let months = |y: i64| run(&format!("let a = []; for (let m = 1; m <= 12; m++) a.push(Temporal.PlainDate.from({{ calendar: 'islamic-umalqura', year: {y}, month: m, day: 1 }}).daysInMonth); a.join()"));
    assert_eq!(months(1390), "29,30,29,30,30,30,29,30,29,30,29,30");
    assert_eq!(months(1391), "29,29,30,29,30,30,29,30,30,29,30,29");
    let ymd = |iso: &str| run(&format!("const d = Temporal.PlainDate.from('{iso}[u-ca=islamic-umalqura]'); `${{d.era}} ${{d.eraYear}} ${{d.monthCode}} ${{d.day}}`"));
    assert_eq!(ymd("2000-01-01"), "ah 1420 M09 24");
    assert_eq!(ymd("2006-07-25"), "ah 1427 M06 29");
    assert_eq!(ymd("1970-03-09").split(' ').nth(2), Some("M01"));
    assert_eq!(run("Temporal.PlainDate.from('1970-03-09[u-ca=islamic-umalqura]').daysInMonth"), "29");
    assert_eq!(
        run("Temporal.PlainDate.from({ calendar: 'islamic-umalqura', year: 1500, monthCode: 'M12', day: 30 }, { overflow: 'reject' }).toString()").ends_with("[u-ca=islamic-umalqura]"),
        true
    );
    // The table's first day, and outside it islamic-civil's days.
    assert_eq!(run("Temporal.PlainDate.from({ calendar: 'islamic-umalqura', year: 1300, month: 1, day: 1 }).toString()"), "1882-11-12[u-ca=islamic-umalqura]");
    assert_eq!(
        run("const a = Temporal.PlainDate.from('1700-01-01[u-ca=islamic-umalqura]'), b = a.withCalendar('islamic-civil'); `${a.year} ${a.monthCode} ${a.day}` === `${b.year} ${b.monthCode} ${b.day}`"),
        "true"
    );
}
