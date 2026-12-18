//! Intl's locale data: Intl.Locale's info getters from CLDR (week data, script direction,
//! numbering systems, hour cycles by language and region, likely subtags), the numbering
//! systems a locale uses by default (ar-EG), the lists Intl.supportedValuesOf gives, ranges of
//! one day, root's collation types, Lithuanian upper case, and Annex B's escape and unescape.

use phai_javascript::runtime::{Agent, Value};
use phai_javascript::vm::interp::ScriptError;

/// The completion value as text; a throw as "throw " and the error's name.
fn run(src: &str) -> String {
    let mut a = Agent::new();
    match a.eval_script(src) {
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
fn week_info_from_cldr() {
    let w = |tag: &str| run(&format!("var w = new Intl.Locale('{tag}').getWeekInfo(); w.firstDay + ':' + w.weekend"));
    assert_eq!(w("th-TH"), "7:6,7");
    assert_eq!(w("fa-IR"), "6:5");
    assert_eq!(w("fa-AF"), "6:4,5");
    assert_eq!(w("en-IN"), "7:7");
    assert_eq!(w("de"), "1:6,7");
    assert_eq!(w("eo"), "1:6,7");
    // The region override first, then the region, the subdivision, the likely region.
    assert_eq!(w("fa-JP-u-sd-inka-rg-afzzzz"), "6:4,5");
    assert_eq!(w("fa-JP-u-sd-inka"), "7:6,7");
    assert_eq!(w("fa-u-sd-inka"), "7:7");
    assert_eq!(w("en-US-u-fw-mon"), "1:6,7");
}

#[test]
fn text_direction_from_script_metadata() {
    let d = |tag: &str| run(&format!("String(new Intl.Locale('{tag}').getTextInfo().direction)"));
    assert_eq!(d("ar"), "rtl");
    assert_eq!(d("he"), "rtl");
    assert_eq!(d("th"), "ltr");
    assert_eq!(d("pa"), "ltr");
    assert_eq!(d("pa-PK"), "rtl");
    // No direction where CLDR has none: no likely script, Zyyy, Zxxx, private use.
    assert_eq!(d("tlh"), "undefined");
    assert_eq!(d("abcdefgh"), "undefined");
    assert_eq!(d("und-Zyyy"), "undefined");
    assert_eq!(d("ar-Zxxx"), "undefined");
    assert_eq!(d("und-Qaaa"), "undefined");
}

#[test]
fn numbering_systems_and_hour_cycles() {
    assert_eq!(run("new Intl.Locale('ar').getNumberingSystems().join()"), "latn,arab");
    assert_eq!(run("new Intl.Locale('ar-SA').getNumberingSystems().join()"), "arab");
    assert_eq!(run("new Intl.Locale('th').getNumberingSystems().join()"), "latn,thai");
    assert_eq!(run("new Intl.Locale('en').getNumberingSystems().join()"), "latn");
    // ar-EG writes Arabic-Indic digits by default, and its decimal separator.
    assert_eq!(run("new Intl.NumberFormat('ar-EG').format(1234.5)"), "١٬٢٣٤٫٥");
    assert_eq!(run("new Intl.DateTimeFormat('ar-EG', {day: 'numeric', timeZone: 'UTC'}).format(0)"), "١");
    assert_eq!(run("new Intl.DateTimeFormat('en-US-u-nu-arab', {second: 'numeric', fractionalSecondDigits: 2, timeZone: 'UTC'}).format(1234)"), "١٫٢٣");
    // fr-CA prefers 24 hours, en-CA 12, by CLDR's time data for the language in the region.
    assert_eq!(run("new Intl.Locale('fr-CA').getHourCycles().join()"), "h23");
    assert_eq!(run("new Intl.Locale('en-CA').getHourCycles().join()"), "h12");
    assert_eq!(run("new Intl.DateTimeFormat('fr-CA', {hour: 'numeric'}).resolvedOptions().hourCycle"), "h23");
}

#[test]
fn likely_subtags_in_order() {
    assert_eq!(run("new Intl.Locale('und-Latn-AQ').minimize().toString()"), "en-AQ");
    assert_eq!(run("new Intl.Locale('und-AQ').maximize().toString()"), "en-Latn-AQ");
    assert_eq!(run("new Intl.Locale('und').maximize().toString()"), "en-Latn-US");
    assert_eq!(run("new Intl.Locale('th').maximize().toString()"), "th-Thai-TH");
    assert_eq!(run("new Intl.Locale('th-Thai-TH').minimize().toString()"), "th");
}

#[test]
fn supported_values() {
    // Every zone and link name to its primary, Etc/GMT+1 and UTC among them, each once.
    let z = "Intl.supportedValuesOf('timeZone')";
    assert_eq!(run(&format!("{z}.includes('Etc/GMT+1') && {z}.includes('UTC') && {z}.includes('Asia/Bangkok')")), "true");
    assert_eq!(run(&format!("{z}.includes('Asia/Chongqing') || {z}.includes('Etc/UTC')")), "false");
    assert_eq!(run(&format!("new Set({z}).size === {z}.length")), "true");
    // The currencies are exactly those DisplayNames names.
    assert_eq!(
        run("var dn = new Intl.DisplayNames('en', {type: 'currency', fallback: 'none'}); \
             Intl.supportedValuesOf('currency').every(c => typeof dn.of(c) === 'string')"),
        "true"
    );
    assert_eq!(run("Intl.supportedValuesOf('currency').includes('THB')"), "true");
    assert_eq!(run("Intl.supportedValuesOf('collation').join()"), "emoji,eor,phonebk");
}

#[test]
fn one_day_ranges() {
    // A range within a day writes the date once.
    assert_eq!(
        run("new Intl.DateTimeFormat('en-US').formatRange(new Temporal.PlainDateTime(2021, 8, 4, 0, 30, 45), \
             new Temporal.PlainDateTime(2021, 8, 4, 23, 30, 45))"),
        "8/4/2021, 12:30:45 AM\u{2009}–\u{2009}11:30:45 PM"
    );
    assert_eq!(
        run("new Intl.DateTimeFormat('en-US', {dateStyle: 'short', timeStyle: 'short', timeZone: 'UTC'}).formatRangeToParts(0, 3600000)\
             .map(p => p.source + ':' + p.value).join('|')"),
        "shared:1|shared:/|shared:1|shared:/|shared:70|shared:, |startRange:12|startRange::|startRange:00\
         |shared:\u{2009}–\u{2009}|endRange:1|endRange::|endRange:00|shared: |shared:AM"
    );
    // Mixed kinds: the plain value is made a Number first, then the TypeError.
    assert_eq!(
        run("var n = 0; var v = {valueOf() { n++; return 0; }}; \
             try { new Intl.DateTimeFormat().formatRange(v, Temporal.PlainDate.from('2021-01-01')); } catch (e) { n + e.name }"),
        "1TypeError"
    );
    // The time-only range takes hm's pattern (h:mm – h:mm a), not Bhm's.
    assert_eq!(run("new Intl.DateTimeFormat('en-US', {timeStyle: 'short', timeZone: 'UTC'}).formatRange(0, 60000)"), "12:00\u{2009}–\u{2009}12:01 AM");
}

#[test]
fn collations_and_fallback_symbol() {
    assert_eq!(run("new Intl.Locale('und').getCollations().join()"), "emoji,eor");
    assert_eq!(run("new Intl.Locale('de').getCollations().join()"), "emoji,eor,phonebk");
    assert_eq!(run("new Intl.Collator('de-u-co-phonebk', {collation: 'eor'}).resolvedOptions().locale"), "de");
    assert_eq!(run("new Intl.Collator('en', {collation: 'emoji'}).compare('😀', '😃')"), "-1");
    assert_eq!(
        run("Object.getOwnPropertySymbols(Intl.DateTimeFormat.call(Object.create(Intl.DateTimeFormat.prototype)))[0].description"),
        "IntlLegacyConstructedSymbol"
    );
}

#[test]
fn lithuanian_upper_case() {
    // U+0307 after a Soft_Dotted letter goes in Lithuanian, also after one beyond the BMP.
    assert_eq!(run("'i\\u0307'.toLocaleUpperCase('lt')"), "I");
    assert_eq!(run("'\\u{1D422}\\u0307'.toLocaleUpperCase('lt')"), "\u{1D422}");
    assert_eq!(run("'i\\u0307'.toLocaleUpperCase('en')"), "I\u{307}");
}

#[test]
fn escape_and_unescape() {
    // Annex B.2.1 (they are global functions every web browser has).
    assert_eq!(run("escape('a b+ü€@*_-./')"), "a%20b+%FC%u20AC@*_-./");
    assert_eq!(run("unescape('a%20b%FC%u20AC%zz%u12%')"), "a bü€%zz%u12%");
    assert_eq!(run("unescape(escape('ไผ่ \\uD800!')) === 'ไผ่ \\uD800!'"), "true");
}
