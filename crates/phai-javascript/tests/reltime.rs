//! Intl.RelativeTimeFormat on CLDR's date fields (tools/gen_fields.py): Thai and English words
//! and patterns, numeric "auto", the plural category, and odd input.

use phai_javascript::runtime::{Agent, Value};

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

fn rtf(locale: &str, opts: &str, v: &str, unit: &str) -> String {
    run(&format!("new Intl.RelativeTimeFormat('{locale}', {{{opts}}}).format({v}, '{unit}')"))
}

#[test]
fn thai_and_english() {
    assert_eq!(rtf("th", "", "1", "day"), "ในอีก 1 วัน");
    assert_eq!(rtf("th", "", "-3", "month"), "3 เดือนที่ผ่านมา");
    assert_eq!(rtf("th", "numeric: 'auto'", "1", "day"), "พรุ่งนี้");
    assert_eq!(rtf("th", "numeric: 'auto'", "-1", "day"), "เมื่อวาน");
    assert_eq!(rtf("en", "", "1", "day"), "in 1 day");
    assert_eq!(rtf("en", "", "2", "days"), "in 2 days");
    assert_eq!(rtf("en", "", "-1", "year"), "1 year ago");
    assert_eq!(rtf("en", "numeric: 'auto'", "0", "day"), "today");
    assert_eq!(rtf("en", "numeric: 'auto'", "-0", "day"), "today");
    assert_eq!(rtf("en", "", "-0", "second"), "0 seconds ago");
    assert_eq!(rtf("en", "style: 'narrow'", "5", "minute"), "in 5m");
    assert_eq!(rtf("en", "", "1234.5", "hour"), "in 1,234.5 hours");
    assert_eq!(rtf("pl", "", "1000", "second"), "za 1000 sekund");
}

#[test]
fn odd_input() {
    assert_eq!(rtf("en", "", "Infinity", "day"), "throw");
    assert_eq!(rtf("en", "", "NaN", "day"), "throw");
    assert_eq!(rtf("en", "", "1", "fortnight"), "throw");
    assert_eq!(rtf("x-bad-", "", "1", "day"), "throw");
    // An unknown language falls back to the default locale's words.
    assert_eq!(rtf("qaa", "", "1", "day"), run("new Intl.RelativeTimeFormat().format(1, 'day')"));
    assert_eq!(
        run("new Intl.RelativeTimeFormat('th').formatToParts(-10, 'days').map(p => p.type + ':' + p.value + ':' + (p.unit || '')).join('|')"),
        "integer:10:day|literal: วันที่ผ่านมา:"
    );
}

fn dn(locale: &str, opts: &str, code: &str) -> String {
    run(&format!("String(new Intl.DisplayNames('{locale}', {{{opts}}}).of('{code}'))"))
}

#[test]
fn display_names() {
    assert_eq!(dn("en", "type: 'language'", "th"), "Thai");
    assert_eq!(dn("th", "type: 'language'", "th"), "ไทย");
    assert_eq!(dn("en", "type: 'language'", "en-US"), "American English");
    assert_eq!(dn("en", "type: 'language', languageDisplay: 'standard'", "en-US"), "English (United States)");
    assert_eq!(dn("en", "type: 'language'", "th-Thai-TH"), "Thai (Thai, Thailand)");
    assert_eq!(dn("en", "type: 'region'", "th"), "Thailand");
    assert_eq!(dn("th", "type: 'region'", "TH"), "ไทย");
    assert_eq!(dn("en", "type: 'script'", "thai"), "Thai");
    assert_eq!(dn("en", "type: 'currency'", "thb"), "Thai Baht");
    assert_eq!(dn("th", "type: 'currency'", "THB"), "บาท");
    assert_eq!(dn("th", "type: 'currency', style: 'short'", "THB"), "฿");
    assert_eq!(dn("th", "type: 'calendar'", "buddhist"), "ปฏิทินพุทธ");
    assert_eq!(dn("en", "type: 'calendar'", "gregory"), "Gregorian Calendar");
    assert_eq!(dn("en", "type: 'dateTimeField'", "weekOfYear"), "week");
    assert_eq!(dn("th", "type: 'dateTimeField'", "day"), "วัน");
    // Codes no data names: the code itself, or undefined with fallback "none".
    assert_eq!(dn("en", "type: 'region'", "XZ"), "XZ");
    assert_eq!(dn("en", "type: 'region', fallback: 'none'", "XZ"), "undefined");
    assert_eq!(dn("en", "type: 'language'", "en-u-ca-gregory"), "throw");
    assert_eq!(dn("en", "type: 'language'", "root"), "throw");
    assert_eq!(dn("en", "type: 'dateTimeField'", "week"), "throw");
    assert_eq!(dn("en", "", "th"), "throw");
}

#[test]
fn duration_format() {
    let df = |loc: &str, opts: &str, d: &str| run(&format!("new Intl.DurationFormat('{loc}', {{{opts}}}).format({d})"));
    assert_eq!(df("en", "", "{ hours: 1, minutes: 2, seconds: 3 }"), "1 hr, 2 min, 3 sec");
    assert_eq!(df("en", "style: 'long'", "{ years: 1, days: 2 }"), "1 year, 2 days");
    assert_eq!(df("en", "style: 'digital'", "{ hours: 1, minutes: 2, seconds: 3, milliseconds: 500 }"), "1:02:03.5");
    assert_eq!(df("en", "style: 'digital'", "{ hours: -1, minutes: -2 }"), "-1:02:00");
    assert_eq!(df("th", "style: 'long'", "{ hours: 2, minutes: 30 }"), "2 ชั่วโมง และ 30 นาที");
    assert_eq!(df("en", "", "{}"), "throw");
    assert_eq!(df("en", "", "{ hours: 1.5 }"), "throw");
    assert_eq!(df("en", "", "{ hours: 1, minutes: -1 }"), "throw");
    // A string is a Temporal duration string.
    assert_eq!(df("en", "", "'PT1H'"), "1 hr");
    assert_eq!(df("en", "", "'1 hour'"), "throw");
    assert_eq!(df("en", "", "{ seconds: 2 ** 53 }"), "throw");
    assert_eq!(df("en", "", "{ nanoseconds: 1e25 }"), "throw");
}
