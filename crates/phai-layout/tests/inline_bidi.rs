//! Bidirectional text (UAX #9 in `bidi.rs`, css-writing-modes-4 §2 in `inline.rs`): the
//! algorithm against UAX #9's own examples, then lines with Hebrew and Arabic, `direction`,
//! `unicode-bidi` and the fragments of reordered inline boxes.
//!
//! In the algorithm tests, as in UAX #9's examples, upper case letters stand for right-to-left
//! letters (R) and lower case for left-to-right ones (L).

mod inline_util;
mod speed;

use inline_util::*;
use phai_layout::bidi::{self, reorder, reset_line_end, resolve_levels};
use phai_layout::*;

fn class(c: char) -> BidiClass {
    if c.is_ascii_uppercase() { BidiClass::R } else { default_bidi_class(c) }
}

/// The levels of `text` (one paragraph) at paragraph level `para`.
fn levels(text: &str, para: u8) -> Vec<u8> {
    let chars: Vec<char> = text.chars().collect();
    let classes: Vec<BidiClass> = chars.iter().map(|&c| class(c)).collect();
    let brackets: Vec<Option<Bracket>> = chars.iter().map(|&c| default_bidi_bracket(c)).collect();
    let mut lv = Vec::new();
    resolve_levels(&classes, &brackets, para, &mut lv);
    reset_line_end(&classes, &mut lv, para);
    lv
}

/// `text` (one paragraph, one line) in visual order, left to right, before mirroring; the
/// explicit formatting characters left out.
fn visual(text: &str, para: u8) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut lv = levels(text, para);
    // Characters removed by X9 take their neighbour's level (as layout places them).
    for i in 0..chars.len() {
        if bidi::removed_by_x9(class(chars[i])) && i > 0 {
            lv[i] = lv[i - 1];
        }
    }
    let mut order = Vec::new();
    reorder(&lv, &mut order);
    order.into_iter().map(|i| chars[i]).filter(|&c| !bidi::removed_by_x9(class(c)) && !matches!(class(c), BidiClass::LRI | BidiClass::RLI | BidiClass::FSI | BidiClass::PDI)).collect()
}

fn digits(lv: &[u8]) -> String {
    lv.iter().map(|l| char::from(b'0' + l)).collect()
}

// ---------------------------------------------------------------------------------------------
// The algorithm

#[test]
fn uax9_reordering_example_1() {
    // UAX #9 §3.4, Example 1: "car means CAR." in a left-to-right paragraph; resolved levels
    // 00000000001110; display "car means RAC."
    assert_eq!(digits(&levels("car means CAR.", 0)), "00000000001110");
    assert_eq!(visual("car means CAR.", 0), "car means RAC.");
}

#[test]
fn uax9_reordering_example_2() {
    // Example 2: "car MEANS CAR." in a right-to-left paragraph: levels 22211111111111,
    // display ".RAC SNAEM car".
    assert_eq!(digits(&levels("car MEANS CAR.", 1)), "22211111111111");
    assert_eq!(visual("car MEANS CAR.", 1), ".RAC SNAEM car");
}

#[test]
fn uax9_n0_example_1_brackets_take_the_embedding_direction() {
    // N0, Example 1: "AB(CD[&ef]!)gh", right-to-left: display "gh(![ef&]DC)BA" (after
    // mirroring; before it the brackets are as stored).
    assert_eq!(digits(&levels("AB(CD[&ef]!)gh", 1)), "11111112211122");
    assert_eq!(visual("AB(CD[&ef]!)gh", 1), "gh)!]ef&[DC(BA");
}

#[test]
fn uax9_n0_example_2_strong_inside_matching_the_embedding() {
    // N0, Example 2: "smith (fabrikam ARABIC) HEBREW", right-to-left: display "WERBEH
    // (CIBARA fabrikam) smith".
    assert_eq!(visual("smith (fabrikam ARABIC) HEBREW", 1), "WERBEH )CIBARA fabrikam( smith");
}

#[test]
fn uax9_n0_example_3_context_before_the_bracket() {
    // N0, Example 3: "ARABIC book(s)", right-to-left: display "book(s) CIBARA".
    assert_eq!(visual("ARABIC book(s)", 1), "book(s) CIBARA");
}

#[test]
fn brackets_without_strong_text_inside_are_left_to_n1() {
    // N0 d: "there are no strong types within the bracket pair. Therefore, do not set the
    // type for that bracket pair."
    assert_eq!(digits(&levels("a(!)B", 0)), "00001");
}

#[test]
fn canonically_equivalent_brackets_pair() {
    // U+2329 and U+3009 pair (BD16: "or its canonical equivalent"): the pair takes the
    // left-to-right context before it (N0 c 1), so the closing bracket is at level 2; a ')'
    // does not pair with U+2329 and is left to N1 (level 1 before eos).
    assert_eq!(digits(&levels("AB c\u{2329}d\u{3009}", 1)), "1112222");
    assert_eq!(digits(&levels("AB c\u{2329}d)", 1)), "1112221");
}

#[test]
fn european_numbers_after_right_to_left_text() {
    // W7 leaves EN after R; N1 "European and Arabic numbers act as if they were R"; I1 lifts
    // them two levels.
    assert_eq!(digits(&levels("ABC 123", 0)), "1111222");
    assert_eq!(visual("ABC 123", 0), "123 CBA");
}

#[test]
fn separators_between_numbers_join_them() {
    // W4: "A single common separator between two numbers of the same type changes to that
    // type"; W6 makes a lone one neutral.
    assert_eq!(visual("AB 1,234.5 CD", 1), "DC 1,234.5 BA");
    assert_eq!(digits(&levels("AB 1,234.5 CD", 1)), "1112222222111");
}

#[test]
fn terminators_join_european_numbers() {
    // W5: "A sequence of European terminators adjacent to European numbers changes to all
    // European numbers."
    assert_eq!(visual("PRICE $100", 0), "$100 ECIRP");
    assert_eq!(visual("PRICE 100%", 0), "100% ECIRP");
}

#[test]
fn european_numbers_after_arabic_letters_are_arabic_numbers() {
    // W2: "If an AL is found, change the type of the European number to Arabic number"; W3:
    // AL becomes R.
    let t = "\u{627}\u{628} 12";
    assert_eq!(digits(&levels(t, 0)), "11122");
    assert_eq!(visual(t, 0), "12 \u{628}\u{627}");
}

#[test]
fn nonspacing_marks_take_the_type_before_them() {
    // W1: a mark after a Hebrew letter is R; one at the start of a run takes sos.
    assert_eq!(digits(&levels("ab\u{5D0}\u{5B4}c", 0)), "00110");
}

#[test]
fn overrides_make_everything_strong() {
    // X4/X5: RLO ... PDF: "reset the current character type ... to R".
    assert_eq!(visual("x\u{202E}abc\u{202C}y", 0), "xcbay");
    assert_eq!(visual("X\u{202D}ABC\u{202C}Y", 1), "YABCX");
}

#[test]
fn embeddings_raise_the_level() {
    // RLE: "the least odd embedding level greater than the embedding level of the last entry".
    // (The RLE and PDF themselves are removed by X9; their levels do not count.)
    let lv = levels("a\u{202B}b\u{202C}c", 0);
    assert_eq!((lv[0], lv[2], lv[4]), (0, 2, 0));
}

#[test]
fn isolates_are_one_neutral_to_their_surroundings() {
    // RLI ... PDI: the content is "ordered as if inside an independent paragraph"; outside, the
    // isolate is a neutral.
    assert_eq!(visual("abc \u{2067}DEF ghi\u{2069} jkl", 0), "abc ghi FED jkl");
    // FSI: "apply rules P2 and P3 to the sequence of characters between the FSI and its
    // matching PDI".
    assert_eq!(digits(&levels("\u{2068}ABC\u{2069}x", 0)), "011100");
    assert_eq!(digits(&levels("\u{2068}abc\u{2069}x", 0)), "022200");
}

#[test]
fn an_unmatched_pdi_does_nothing() {
    // X6a: "if the valid isolate count is zero, do nothing".
    assert_eq!(digits(&levels("a\u{2069}B", 0)), "001");
}

#[test]
fn embeddings_past_the_maximum_depth_overflow() {
    // X2-X5: an overflow embedding raises nothing; levels stay within max_depth + 1.
    let mut t = String::new();
    for _ in 0..200 {
        t.push('\u{202B}');
    }
    t.push('a');
    for _ in 0..200 {
        t.push('\u{202C}');
    }
    t.push('b');
    let lv = levels(&t, 0);
    assert!(lv.iter().all(|&l| l <= bidi::MAX_DEPTH + 1));
    assert_eq!(lv[200], 126, "a: L at the deepest odd level 125 goes up one");
    assert_eq!(*lv.last().unwrap(), 0, "every PDF closed again");
}

#[test]
fn segment_separators_and_line_ends_are_reset() {
    // L1: "Segment separators" and "any sequence of whitespace ... preceding a segment
    // separator" go to the paragraph level.
    assert_eq!(digits(&levels("ABC\tDEF", 0)), "1110111");
    assert_eq!(visual("ABC\tDEF", 0), "CBA\tFED");
    assert_eq!(digits(&levels("abc  ", 1)), "22211");
}

#[test]
fn paragraph_level_by_p2_and_p3() {
    assert_eq!(bidi::paragraph_level(&[BidiClass::WS, BidiClass::L]), 0);
    assert_eq!(bidi::paragraph_level(&[BidiClass::EN, BidiClass::WS, BidiClass::R]), 1);
    // "while skipping over any characters between an isolate initiator and its matching PDI".
    assert_eq!(bidi::paragraph_level(&[BidiClass::LRI, BidiClass::L, BidiClass::PDI, BidiClass::AL]), 1);
    assert_eq!(bidi::paragraph_level(&[BidiClass::ON]), 0);
}

#[test]
fn reorder_reverses_from_the_highest_level_to_the_lowest_odd() {
    let mut out = Vec::new();
    reorder(&[0, 1, 1, 2, 2, 1, 0], &mut out);
    assert_eq!(out, vec![0, 5, 3, 4, 2, 1, 6]);
    reorder(&[], &mut out);
    assert!(out.is_empty());
}

#[test]
fn a_long_paragraph_resolves_in_linear_time() {
    speed::grows_linearly(20_000, |n| {
        let mut t = String::new();
        for i in 0..n {
            t.push_str(if i % 3 == 0 { "ABC (def) 12, " } else { "ghi [JKL] " });
        }
        let start = std::time::Instant::now();
        let lv = levels(&t, 1);
        let took = start.elapsed().as_secs_f64();
        assert_eq!(lv.len(), t.chars().count());
        took
    });
}

// ---------------------------------------------------------------------------------------------
// Lines

const ALEF: &str = "\u{5D0}\u{5D1}\u{5D2}"; // אבג
const DALET: &str = "\u{5D3}\u{5D4}"; // דה

fn rtl_block() -> Style {
    Style { writing_mode: WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl), ..block(base()) }
}

fn span_dir(ub: UnicodeBidi, rtl: bool) -> Style {
    let mut s = span_style(ist(|s| s.unicode_bidi = ub));
    if rtl {
        s.writing_mode = WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl);
    }
    s
}

#[test]
fn hebrew_in_a_left_to_right_line_is_reversed() {
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, &format!("ab {ALEF} cd"));
    let l = p.layout();
    assert_eq!(l.visual(), vec![format!("ab \u{5D2}\u{5D1}\u{5D0} cd")]);
    let t = l.texts();
    // "ab " at 0, the Hebrew (level 1) at 25, " cd" at 55.
    let hebrew = t.iter().find(|i| i.level == Some(1)).unwrap();
    assert_eq!((hebrew.x, hebrew.w), (25.0, 30.0));
    assert_eq!(hebrew.text.as_deref(), Some(ALEF));
    assert_eq!(hebrew.source, Some(3..9), "its bytes in the run");
}

#[test]
fn a_right_to_left_block_lays_out_from_the_right() {
    let mut p = P::with(400, rtl_block());
    let r = p.root;
    p.text(r, &format!("{ALEF} def"));
    let l = p.layout();
    // Visual "def גבא": the Hebrew and its space at the right edge, "def" to its left.
    assert_eq!(l.visual(), vec![format!("def \u{5D2}\u{5D1}\u{5D0}")]);
    let t = l.texts();
    let heb = t.iter().find(|i| i.level == Some(1)).unwrap();
    let lat = t.iter().find(|i| i.level == Some(2)).unwrap();
    assert_eq!((heb.x, heb.w), (365.0, 35.0));
    assert_eq!((lat.x, lat.w), (335.0, 30.0));
    assert_eq!(lat.text.as_deref(), Some("def"));
}

#[test]
fn right_to_left_text_alone_keeps_one_piece_per_run() {
    // Nothing is reordered from the line's start: one fragment, level 1, at the right.
    let mut p = P::with(400, rtl_block());
    let r = p.root;
    p.text(r, &format!("{ALEF} {DALET}"));
    let l = p.layout();
    assert_eq!(l.texts().len(), 1);
    let t = l.texts()[0];
    assert_eq!((t.x, t.w, t.level), (345.0, 55.0, Some(1)));
}

#[test]
fn numbers_in_right_to_left_text() {
    let mut p = P::with(400, rtl_block());
    let r = p.root;
    p.text(r, &format!("{ALEF} 123 {DALET}"));
    let l = p.layout();
    assert_eq!(l.visual(), vec![format!("\u{5D4}\u{5D3} 123 \u{5D2}\u{5D1}\u{5D0}")]);
}

#[test]
fn an_inline_box_is_split_by_text_outside_it() {
    // css-writing-modes-4 §2.4.5.1's example: "here is <em>some MIXED</em> TEXT." gives
    // "here is [some ]TXET [DEXIM]." with the em's left border on its first fragment and its
    // right border on its last.
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "ab ");
    let em = p.add(r, Style { border_width: PhysicalSides::new(px(0), px(1), px(0), px(1)), ..span_style(base()) });
    p.text(em, &format!("cd {}", "\u{5D0}\u{5D1}"));
    p.text(r, &format!(" {}.", "\u{5D2}\u{5D3}"));
    let l = p.layout();
    assert_eq!(l.visual(), vec![format!("ab cd \u{5D3}\u{5D2} \u{5D1}\u{5D0}.")]);
    let ems = l.all(em);
    assert_eq!(ems.len(), 2, "two box fragments");
    // [border 1]"cd " from 25 to 51; " גד" 51-76; "אב"[border 1] 76-97; "." at 97.
    assert_eq!((ems[0].x, ems[0].w), (25.0, 26.0));
    assert_eq!((ems[1].x, ems[1].w), (76.0, 21.0));
    let dot = l.texts().into_iter().find(|t| t.text.as_deref() == Some(".")).unwrap();
    assert_eq!(dot.x, 97.0);
}

#[test]
fn an_isolated_box_stays_whole() {
    // §2.4.5.1's second example: with the em isolated it is one fragment; inside it the text
    // is ordered right to left.
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "ab ");
    let em = p.add(r, span_dir(UnicodeBidi::Isolate, true));
    p.text(em, &format!("cd {}", "\u{5D0}\u{5D1}"));
    p.text(r, &format!(" {}.", "\u{5D2}\u{5D3}"));
    let l = p.layout();
    assert_eq!(l.all(em).len(), 1);
    assert_eq!(l.visual(), vec![format!("ab \u{5D1}\u{5D0} cd \u{5D3}\u{5D2}.")]);
    assert_eq!(l.r(em).0, 25.0);
    assert_eq!(l.r(em).2, 45.0);
}

#[test]
fn bidi_override_reverses_letters_and_atomics() {
    // "reordering within it is strictly in sequence according to the 'direction' property":
    // an image after "ab" in an rtl override comes first.
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "x ");
    let s = p.add(r, span_dir(UnicodeBidi::BidiOverride, true));
    p.text(s, "ab");
    let img = p.image(s, 7, 10, Style::default());
    p.text(r, " y");
    let l = p.layout();
    assert_eq!(l.r(s).0, 15.0);
    assert_eq!(l.r(img).0, 15.0, "the image at the box's left");
    let ab = l.texts().into_iter().find(|t| t.text.as_deref() == Some("ab")).unwrap();
    assert_eq!((ab.x, ab.level), (22.0, Some(1)));
    assert_eq!(l.visual(), vec!["x ba y".to_string()]);
}

#[test]
fn a_block_with_bidi_override_overrides_its_lines() {
    // "For a block container, the override is applied to an anonymous inline box that
    // surrounds all of its content."
    let mut p = P::with(400, block(ist(|s| s.unicode_bidi = UnicodeBidi::BidiOverride)));
    let r = p.root;
    p.text(r, &format!("ab{ALEF}"));
    let l = p.layout();
    assert_eq!(l.visual(), vec![format!("ab{ALEF}")], "left to right, Hebrew too");
    let mut p = P::with(400, Style { inline: ist(|s| s.unicode_bidi = UnicodeBidi::BidiOverride), ..rtl_block() });
    let r = p.root;
    p.text(r, "abc");
    assert_eq!(p.layout().visual(), vec!["cba".to_string()]);
}

#[test]
fn plaintext_finds_each_paragraphs_direction() {
    // "the Unicode heuristics in P2 and P3 are used": the first strong letter is Hebrew, so
    // the paragraph is right to left, though the box's direction is ltr (and the line still
    // starts at the left).
    let mut p = P::with(400, block(ist(|s| s.unicode_bidi = UnicodeBidi::Plaintext)));
    let r = p.root;
    p.text(r, &format!("{ALEF} def"));
    let l = p.layout();
    assert_eq!(l.visual(), vec![format!("def \u{5D2}\u{5D1}\u{5D0}")]);
    let def = l.texts().into_iter().find(|t| t.text.as_deref() == Some("def")).unwrap();
    assert_eq!(def.x, 0.0);
}

#[test]
fn each_line_is_reordered_on_its_own() {
    // Lines are broken in logical order, then each is reordered (§2.4.2: "the same
    // line-breaks as the styled text").
    let mut p = P::new(60);
    let r = p.root;
    p.text(r, &format!("{ALEF} {DALET} {ALEF}"));
    let l = p.layout();
    // אבג (30) + space + דה (20) = 55 fits; the second אבג on line 2. In an ltr paragraph
    // each line's Hebrew reads from the right: "הד גבא" then "גבא".
    assert_eq!(
        l.visual(),
        vec![format!("\u{5D4}\u{5D3} \u{5D2}\u{5D1}\u{5D0}"), "\u{5D2}\u{5D1}\u{5D0}".to_string()]
    );
}

#[test]
fn trailing_spaces_go_to_the_line_end() {
    // L1: white space at the end of a line takes the paragraph level, so preserved spaces
    // between two Hebrew words (R on both sides, so R by N1) hang at the right of the line
    // they end, the Hebrew at its left.
    let mut p = P::new(35);
    let r = p.root;
    p.text_with(r, &format!("{ALEF}  {DALET}"), base().with_white_space("pre-wrap"));
    let l = p.layout();
    let t = l.texts();
    let heb = t.iter().find(|i| i.level == Some(1)).unwrap();
    assert_eq!(heb.x, 0.0);
}

#[test]
fn edges_follow_the_parents_direction() {
    // "When the parent's 'direction' property is rtl, the right-most fragment of the first
    // line box in which the box appears has the right padding, right border and right margin,
    // and the left-most fragment of the last line box ... the left": a span with borders 2
    // (left) and 3 (right) inside an rtl span (unicode-bidi normal) in an ltr block, broken
    // over two lines.
    let mut p = P::new(40);
    let r = p.root;
    let outer = p.add(r, span_dir(UnicodeBidi::Normal, true));
    let inner = p.add(outer, Style { border_width: PhysicalSides::new(px(0), px(3), px(0), px(2)), ..span_style(base()) });
    p.text(inner, "abc def");
    let l = p.layout();
    let f = l.all(inner);
    assert_eq!(f.len(), 2);
    // Line 1: "abc" (30) with the right border (3); line 2: the left border (2) then "def".
    assert_eq!((f[0].x, f[0].w), (0.0, 33.0));
    assert_eq!((f[1].x, f[1].w), (0.0, 32.0));
    let def = l.texts().into_iter().find(|t| t.text.as_deref() == Some("def")).unwrap();
    assert_eq!(def.x, 2.0);
}

#[test]
fn an_rtl_embedding_spanning_lines() {
    // Inside an rtl embedding, Latin runs are at level 2 and the Hebrew and the spaces at 1:
    // "ab אב cd" reads "cd בא ab" on a long line; broken after "אב", each line on its own.
    let mut p = P::new(400);
    let r = p.root;
    let s = p.add(r, span_dir(UnicodeBidi::Embed, true));
    p.text(s, "ab \u{5D0}\u{5D1} cd");
    assert_eq!(p.layout().visual(), vec!["cd \u{5D1}\u{5D0} ab".to_string()]);
    let mut p = P::new(50);
    let r = p.root;
    let s = p.add(r, span_dir(UnicodeBidi::Embed, true));
    p.text(s, "ab \u{5D0}\u{5D1} cd");
    assert_eq!(p.layout().visual(), vec!["\u{5D1}\u{5D0} ab".to_string(), "cd".to_string()]);
}

#[test]
fn a_forced_break_starts_a_new_paragraph() {
    // A preserved newline is bidi type B: "every sequence of inline-level boxes uninterrupted
    // by any block boundary or ... forced paragraph break" is a paragraph; with plaintext each
    // finds its own direction.
    let mut p = P::with(400, block(ist(|s| {
        s.unicode_bidi = UnicodeBidi::Plaintext;
        *s = s.with_white_space("pre");
    })));
    let r = p.root;
    p.text_with(r, &format!("{ALEF} ab\nab {ALEF}"), ist(|s| *s = s.with_white_space("pre")));
    let l = p.layout();
    assert_eq!(l.visual(), vec![format!("ab \u{5D2}\u{5D1}\u{5D0}"), format!("ab \u{5D2}\u{5D1}\u{5D0}")]);
    // The first paragraph is rtl: "ab" left of the Hebrew; the second ltr.
}

#[test]
fn joiners_inside_hebrew_do_not_split_it() {
    // U+200D is BN, removed by X9; it stays with the letter before it.
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "\u{5D0}\u{5D1}\u{200D}\u{5D2} x");
    let l = p.layout();
    assert_eq!(l.texts().iter().filter(|t| t.level == Some(1)).count(), 1);
}

#[test]
fn bidi_text_in_spans_takes_linear_time() {
    // 4,000 spans, each with Hebrew and Latin, wrapped over many lines.
    speed::grows_linearly(4_000, |n| {
        let mut p = P::new(300);
        let r = p.root;
        for i in 0..n {
            let s = p.span(r, base());
            p.text(s, if i % 2 == 0 { "ab \u{5D0}\u{5D1} " } else { "\u{5D2}\u{5D3} cd 12 " });
        }
        let start = std::time::Instant::now();
        let l = p.layout();
        let took = start.elapsed().as_secs_f64();
        assert!(l.lines().len() > n / 40);
        took
    });
}

#[test]
fn sos_compares_explicit_levels_not_resolved_ones() {
    // X10: sos is from "the level of the character preceding it in the paragraph" - its
    // embedding level, before I1 lifts the "1" (EN after R, W2) to 2: "!" starts an RLE
    // sequence at level 1 after a level-0 character, so sos is R and "!" (between R and L)
    // takes the embedding direction, R: level 1.
    let lv = levels("\u{5D0}1\u{202B}!a\u{202C}", 0);
    assert_eq!((lv[0], lv[1], lv[3], lv[4]), (1, 2, 1, 2));
}
