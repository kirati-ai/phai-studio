//! UAX #15 against the Unicode Consortium's own NormalizationTest.txt (tools/ucd/17.0.0, not in
//! git: the test says so and passes when the file is missing), and String.prototype.normalize.

use phai_javascript::intl::normalize::{normalize_cps, Form};

fn cps(field: &str) -> Vec<u32> {
    field.split_whitespace().map(|h| u32::from_str_radix(h, 16).unwrap()).collect()
}

#[test]
fn normalization_test_txt() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/ucd/17.0.0/NormalizationTest.txt");
    let Ok(text) = std::fs::read_to_string(path) else {
        eprintln!("{path} missing: tools/gen_normalize.py says where it comes from");
        return;
    };
    let mut part1 = std::collections::HashSet::new();
    let mut in_part1 = false;
    let mut n = 0;
    for line in text.lines() {
        if line.starts_with("@Part") {
            in_part1 = line.starts_with("@Part1");
            continue;
        }
        let body = line.split('#').next().unwrap().trim();
        if body.is_empty() {
            continue;
        }
        let f: Vec<Vec<u32>> = body.split(';').take(5).map(cps).collect();
        let (c1, c2, c3, c4, c5) = (&f[0], &f[1], &f[2], &f[3], &f[4]);
        if in_part1 && c1.len() == 1 {
            part1.insert(c1[0]);
        }
        for (x, want_nfc, want_nfd, want_nfkc, want_nfkd) in
            [(c1, c2, c3, c4, c5), (c2, c2, c3, c4, c5), (c3, c2, c3, c4, c5), (c4, c4, c5, c4, c5), (c5, c4, c5, c4, c5)]
        {
            assert_eq!(&normalize_cps(x, Form::Nfc), want_nfc, "NFC of {x:X?}");
            assert_eq!(&normalize_cps(x, Form::Nfd), want_nfd, "NFD of {x:X?}");
            assert_eq!(&normalize_cps(x, Form::Nfkc), want_nfkc, "NFKC of {x:X?}");
            assert_eq!(&normalize_cps(x, Form::Nfkd), want_nfkd, "NFKD of {x:X?}");
        }
        n += 1;
    }
    // Every code point not in part 1 is unchanged by every form.
    for c in 0..0x110000u32 {
        if (0xD800..0xE000).contains(&c) || part1.contains(&c) {
            continue;
        }
        for f in [Form::Nfc, Form::Nfd, Form::Nfkc, Form::Nfkd] {
            assert_eq!(normalize_cps(&[c], f), vec![c], "{c:X} {f:?}");
        }
    }
    assert!(n > 19000, "{n} lines");
}

#[test]
fn long_and_odd_input() {
    // A million combining marks after one base: linear-ish, no quadratic composition.
    let mut s = vec![0x61u32];
    s.extend(std::iter::repeat_n(0x301, 1_000_000));
    let t = std::time::Instant::now();
    let out = normalize_cps(&s, Form::Nfc);
    assert_eq!(out[0], 0xE1);
    assert_eq!(out.len(), 1_000_000);
    assert!(t.elapsed().as_secs() < 5);
    // Lone surrogates pass through.
    let u: Vec<u16> = vec![0xD800, 0x65, 0x301, 0xDC00];
    assert_eq!(phai_javascript::intl::normalize::normalize(&u, Form::Nfc), Some(vec![0xD800, 0xE9, 0xDC00]));
}
