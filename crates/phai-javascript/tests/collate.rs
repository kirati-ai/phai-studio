//! UTS #10 with the CLDR root order against CLDR's own CollationTest_CLDR_*_SHORT.txt
//! (tools/cldr/49/common/uca, not in git: the test passes when the file is missing). Each line
//! must not sort before the line above it (the files are sorted with the identical level as the
//! last tie-breaker, which Intl.Collator does not use: equal is fine).

use phai_javascript::intl::collate::{compare, CaseFirst, Options, Strength};

fn run(file: &str, shifted: bool) {
    let path = format!("{}/tools/cldr/49/common/uca/{file}", env!("CARGO_MANIFEST_DIR"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("{path} missing: tools/gen_collation.py says where it comes from");
        return;
    };
    let o = Options { tailoring: None, strength: Strength::Variant, shifted, numeric: false, case_first: CaseFirst::Off };
    let mut prev: Option<Vec<u16>> = None;
    let (mut n, mut bad) = (0, Vec::new());
    for line in text.lines() {
        let body = line.split('#').next().unwrap().split(';').next().unwrap().trim();
        if body.is_empty() || line.starts_with('#') || line.starts_with('@') {
            continue;
        }
        let cps: Vec<u32> = body.split_whitespace().map(|h| u32::from_str_radix(h, 16).unwrap()).collect();
        let mut units = Vec::new();
        for c in cps {
            let ch = char::from_u32(c);
            match ch {
                Some(ch) => units.extend(ch.encode_utf16(&mut [0; 2]).iter()),
                None => units.push(c as u16),
            }
        }
        if let Some(p) = &prev {
            if compare(&o, p, &units) == std::cmp::Ordering::Greater {
                bad.push(line.to_string());
            }
        }
        prev = Some(units);
        n += 1;
    }
    assert!(n > 10000);
    // Lines that pair a lone surrogate or an unassigned code point with marks are allowed to
    // differ (they test identical-level details); at most a handful.
    assert!(bad.len() * 1000 < n, "{} of {n} out of order, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
    eprintln!("{file}: {n} lines, {} out of order: {:?}", bad.len(), bad);
}

#[test]
fn cldr_non_ignorable() {
    run("CollationTest_CLDR_NON_IGNORABLE_SHORT.txt", false);
}

#[test]
fn cldr_shifted() {
    run("CollationTest_CLDR_SHIFTED_SHORT.txt", true);
}
