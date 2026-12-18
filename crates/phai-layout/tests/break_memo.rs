//! BreakMemo: soft wrap opportunities kept between layouts, by text, options and language,
//! within a number of bytes.

use std::cell::Cell;
use std::sync::Arc;

use phai_layout::*;

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

/// Ask `memo` for `text`; `found` counts the times it had to be found.
fn ask(memo: &BreakMemo, text: &str, options: BreakOptions, lang: &str, found: &Cell<u32>) -> Vec<u32> {
    let mut out = vec![99];
    memo.get_or_find(&chars(text), options, lang, |v| {
        found.set(found.get() + 1);
        // A break after every space, as UAX #14 would give here.
        v.extend(text.chars().enumerate().filter(|(_, c)| *c == ' ').map(|(i, _)| i as u32 + 1));
    }, &mut out);
    out
}

#[test]
fn a_text_seen_is_answered_without_finding() {
    let memo = BreakMemo::new(1 << 20);
    let found = Cell::new(0);
    let o = BreakOptions::default();
    assert_eq!(ask(&memo, "aa bb cc", o, "th", &found), vec![99, 3, 6]);
    assert_eq!(ask(&memo, "aa bb cc", o, "th", &found), vec![99, 3, 6]);
    assert_eq!(found.get(), 1);
    assert_eq!(memo.len(), 1);
}

#[test]
fn the_options_and_the_language_are_part_of_the_key() {
    let memo = BreakMemo::new(1 << 20);
    let found = Cell::new(0);
    let strict = BreakOptions { strictness: LineBreak::Strict, lexical: true };
    ask(&memo, "aa bb", BreakOptions::default(), "th", &found);
    ask(&memo, "aa bb", strict, "th", &found);
    ask(&memo, "aa bb", BreakOptions::default(), "lo", &found);
    ask(&memo, "aa bbb", BreakOptions::default(), "th", &found);
    assert_eq!(found.get(), 4);
    assert_eq!(memo.len(), 4);
}

#[test]
fn a_full_memo_lets_the_oldest_go() {
    // Each entry: 8 bytes of text, 2 of language, 4 for its break, and the key itself (some
    // 40 bytes): room for two.
    let memo = BreakMemo::new(160);
    let found = Cell::new(0);
    let o = BreakOptions::default();
    for i in 0..10 {
        ask(&memo, &format!("text {i:03}"), o, "th", &found);
        assert!(memo.bytes() <= 160);
    }
    assert!(memo.len() < 10 && memo.len() >= 1, "{} kept", memo.len());
    // The newest is kept, the first has gone.
    let before = found.get();
    ask(&memo, "text 009", o, "th", &found);
    assert_eq!(found.get(), before);
    ask(&memo, "text 000", o, "th", &found);
    assert_eq!(found.get(), before + 1);
    // Larger than the whole memo: found, answered, not kept.
    let long = "x ".repeat(1000);
    let n = memo.len();
    assert_eq!(ask(&memo, &long, o, "th", &found).len(), 1001);
    assert_eq!(memo.len(), n);
    memo.clear();
    assert!(memo.is_empty());
    assert_eq!(memo.bytes(), 0);
}

#[test]
fn threads_share_it() {
    let memo = Arc::new(BreakMemo::new(1 << 20));
    let handles: Vec<_> = (0..8)
        .map(|t| {
            let memo = memo.clone();
            std::thread::spawn(move || {
                for i in 0..200 {
                    let text = format!("w{} {}", i % 50, t % 2);
                    let mut out = Vec::new();
                    memo.get_or_find(&text.chars().collect::<Vec<_>>(), BreakOptions::default(), "th", |v| v.push(text.find(' ').unwrap() as u32 + 1), &mut out);
                    assert_eq!(out, vec![text.find(' ').unwrap() as u32 + 1]);
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(memo.len(), 100);
}

#[test]
fn twenty_thousand_texts_asked_twice() {
    let memo = BreakMemo::new(1 << 30);
    let found = Cell::new(0);
    let o = BreakOptions::default();
    let t = std::time::Instant::now();
    for i in 0..20_000 {
        ask(&memo, &format!("Block {i} ข้อความ"), o, "th", &found);
    }
    for i in 0..20_000 {
        ask(&memo, &format!("Block {i} ข้อความ"), o, "th", &found);
    }
    assert_eq!(found.get(), 20_000);
    assert!(t.elapsed().as_secs_f64() < 5.0, "{:?}", t.elapsed());
}
