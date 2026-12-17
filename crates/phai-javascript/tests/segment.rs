//! UAX #29 against the Unicode Consortium's GraphemeBreakTest.txt, WordBreakTest.txt and
//! SentenceBreakTest.txt (tools/ucd/17.0.0/auxiliary, not in git: a missing file is said and
//! skipped), and Thai words.

use phai_javascript::intl::segment::{breaks, Granularity};

fn check(file: &str, g: Granularity) -> (usize, Vec<String>) {
    let path = format!("{}/tools/ucd/17.0.0/auxiliary/{file}", env!("CARGO_MANIFEST_DIR"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("{path} missing: tools/gen_segment.py says where it comes from");
        return (0, Vec::new());
    };
    let mut n = 0;
    let mut bad = Vec::new();
    for line in text.lines() {
        let body = line.split('#').next().unwrap().trim();
        if body.is_empty() {
            continue;
        }
        let mut units: Vec<u16> = Vec::new();
        let mut want: Vec<usize> = Vec::new();
        for tok in body.split_whitespace() {
            match tok {
                "÷" => want.push(units.len()),
                "×" => {}
                h => {
                    let c = char::from_u32(u32::from_str_radix(h, 16).unwrap()).unwrap_or('\u{fffd}');
                    let mut b = [0u16; 2];
                    units.extend_from_slice(c.encode_utf16(&mut b));
                }
            }
        }
        n += 1;
        let got = breaks(&units, g);
        if got != want {
            bad.push(format!("{body}: got {got:?}"));
        }
    }
    (n, bad)
}

#[test]
fn grapheme_break_test() {
    let (n, bad) = check("GraphemeBreakTest.txt", Granularity::Grapheme);
    assert!(bad.is_empty(), "{} of {n} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(5)]);
}

#[test]
fn word_break_test() {
    let (n, bad) = check("WordBreakTest.txt", Granularity::Word);
    assert!(bad.is_empty(), "{} of {n} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(5)]);
}

#[test]
fn sentence_break_test() {
    let (n, bad) = check("SentenceBreakTest.txt", Granularity::Sentence);
    assert!(bad.is_empty(), "{} of {n} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(5)]);
}

#[test]
fn a_long_text_is_linear() {
    let s: String = "word, 1.5 ภาษาไทย. ".repeat(50_000);
    let u: Vec<u16> = s.encode_utf16().collect();
    let t = std::time::Instant::now();
    for g in [Granularity::Grapheme, Granularity::Word, Granularity::Sentence] {
        let b = breaks(&u, g);
        assert!(b.len() > 1);
    }
    assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
}

#[test]
fn thai_words_keep_clusters_whole() {
    for t in ["ภาษาไทยง่ายนิดเดียว", "กินข้าวแล้วหรือยัง", "สวัสดีครับ ผมชื่อสมชาย", "ประเทศไทยมีพระมหากษัตริย์", "เกม", "ไก่ขัน"] {
        let u: Vec<u16> = t.encode_utf16().collect();
        let b = breaks(&u, Granularity::Word);
        let parts: Vec<String> = b.windows(2).map(|w| String::from_utf16_lossy(&u[w[0]..w[1]])).collect();
        eprintln!("{}", parts.join("|"));
        assert_eq!(parts.concat(), t);
        for p in &parts {
            let first = p.chars().next().unwrap() as u32;
            // No piece starts with a vowel sign or tone mark that belongs to the letter before.
            assert!(!matches!(first, 0x0E31 | 0x0E33..=0x0E3A | 0x0E47..=0x0E4E), "{p:?} in {parts:?}");
        }
    }
}
