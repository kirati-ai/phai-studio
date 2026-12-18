//! Caret stops of text fragments (`TextPiece::carets`): a caret stands between typographic
//! character units, never between a Thai letter and its vowels and tone marks (css-text-3
//! §5.6 "typographic character units"; the shaper's `cluster_start`), at inline offsets that
//! include letter spacing and justification, falling in right-to-left text. The test font at
//! 20px: letters 10px, spaces 5px, Thai marks 0.

mod inline_util;
mod speed;

use inline_util::*;
use phai_layout::*;

fn para(width: i32, text: &str, st: InlineStyle, block_style: Style) -> L {
    let mut p = P::with(width, block_style);
    let r = p.root;
    p.text_with(r, text, st);
    p.layout()
}

fn line(text: &str) -> L {
    para(800, text, base(), block(base()))
}

#[test]
fn thai_carets_skip_marks() {
    // ที่ is ท with ี and ่ above it: one unit. ดี is ด with ี. A caret stands at 0, after ที่
    // (byte 9) and after ดี (byte 15), never between a letter and its marks.
    let l = line("ที่ดี");
    let t = l.texts();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].carets, vec![(0, 0.0), (9, 10.0), (15, 20.0)]);
}

#[test]
fn a_thai_word_with_tone_marks_has_one_stop_per_letter() {
    // ไผ่: ไ, ผ with ่ (one unit). น้ำ: น with ้, then ำ (a unit of its own in the test font).
    let t = line("ไผ่น้ำ").texts().into_iter().cloned().collect::<Vec<_>>();
    let offsets: Vec<u32> = t[0].carets.iter().map(|c| c.0).collect();
    assert_eq!(offsets, vec![0, 3, 9, 15, 18]);
    let x: Vec<f32> = t[0].carets.iter().map(|c| c.1).collect();
    assert_eq!(x, vec![0.0, 10.0, 20.0, 30.0, 40.0]);
}

#[test]
fn latin_carets_with_letter_spacing() {
    // "Letter-spacing is applied to each typographic character unit", not at the line's end.
    let st = ist(|s| s.letter_spacing = px(2));
    let l = para(800, "abc", st, block(st));
    assert_eq!(l.texts()[0].carets, vec![(0, 0.0), (1, 12.0), (2, 24.0), (3, 34.0)]);
}

#[test]
fn right_to_left_carets_fall() {
    // Hebrew in an rtl block: the piece is drawn from its last letter; the caret before the
    // first letter is at the fragment's right edge.
    let rtl = Style { writing_mode: WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl), ..block(base()) };
    let l = para(800, "אבג", base(), rtl);
    let t = l.texts();
    assert_eq!(t[0].level, Some(1));
    assert_eq!(t[0].carets, vec![(0, 30.0), (2, 20.0), (4, 10.0), (6, 0.0)]);
    let piece = t[0].piece.as_ref().unwrap();
    // A click near the right edge is before the first letter; near the left, after the last.
    assert_eq!(piece.offset_at(px(28)), 0);
    assert_eq!(piece.offset_at(px(14)), 4);
    assert_eq!(piece.offset_at(px(-5)), 6);
    assert_eq!(piece.offset_at(px(500)), 0);
}

#[test]
fn hebrew_inside_latin_keeps_its_own_order() {
    // An ltr line "ab אב cd": the Hebrew piece is right to left inside it.
    let l = line("ab אב cd");
    let heb = l.texts().into_iter().find(|t| t.level == Some(1)).cloned().unwrap();
    assert_eq!(heb.text.as_deref(), Some("אב"));
    assert_eq!(heb.carets, vec![(0, 20.0), (2, 10.0), (4, 0.0)]);
}

#[test]
fn offset_at_finds_the_nearest_stop() {
    let l = line("ที่ดี");
    let piece = l.texts()[0].piece.clone().unwrap();
    assert_eq!(piece.offset_at(px(0)), 0);
    assert_eq!(piece.offset_at(px(4)), 0);
    assert_eq!(piece.offset_at(px(6)), 9);
    assert_eq!(piece.offset_at(px(14)), 9);
    assert_eq!(piece.offset_at(px(16)), 15);
    assert_eq!(piece.offset_at(px(99)), 15);
    assert_eq!(piece.offset_at(px(-3)), 0);
}

#[test]
fn caret_inline_and_arrows_step_over_marks() {
    let l = line("ที่ดี");
    let piece = l.texts()[0].piece.clone().unwrap();
    // Inside ที่ (after ท, byte 3) the caret is drawn at the stop before it.
    assert_eq!(piece.caret_inline(3), px(0));
    assert_eq!(piece.caret_inline(9), px(10));
    assert_eq!(piece.caret_inline(15), px(20));
    assert_eq!(piece.next_caret(0, true), Some(9));
    assert_eq!(piece.next_caret(9, true), Some(15));
    assert_eq!(piece.next_caret(15, true), None);
    assert_eq!(piece.next_caret(15, false), Some(9));
    assert_eq!(piece.next_caret(9, false), Some(0));
    assert_eq!(piece.next_caret(0, false), None);
    // From inside a unit, back goes to its start and forward to its end.
    assert_eq!(piece.next_caret(3, false), Some(0));
    assert_eq!(piece.next_caret(3, true), Some(9));
}

#[test]
fn justified_thai_carets_include_the_stretch() {
    // สวัสดีครับ is 7 units (70px) in 100: 6 opportunities of 5px each.
    let st = ist(|s| {
        s.text_align = TextAlign::Justify;
        s.text_justify = TextJustify::Auto;
    });
    let l = para(100, "สวัสดีครับภาษาไทย", st, block(st));
    let t = l.texts();
    let x: Vec<f32> = t[0].carets.iter().map(|c| c.1).collect();
    assert_eq!(x, vec![0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0, 100.0]);
}

#[test]
fn each_line_has_its_own_stops() {
    // สวัสดี | ครับ on two lines: the second piece starts again at 0.
    let l = para(45, "สวัสดีครับ", base(), block(base()));
    let t = l.texts();
    assert_eq!(t.len(), 2);
    assert_eq!(t[1].text.as_deref(), Some("ครับ"));
    // ค, รั (ร with ั above), บ.
    assert_eq!(t[1].carets, vec![(0, 0.0), (3, 10.0), (9, 20.0), (12, 30.0)]);
}

#[test]
fn a_long_paragraph_keeps_stops_linear() {
    // 50,000 letters on lines of 80: every letter has its stop, and the work stays linear.
    speed::grows_linearly(5_000, |n| {
        let text: String = "ภาษาไทยง่าย ".repeat(n);
        let start = std::time::Instant::now();
        let l = para(800, &text, base(), block(base()));
        let took = start.elapsed().as_secs_f64();
        let stops: usize = l.texts().iter().map(|t| t.carets.len()).sum();
        let pieces = l.texts().len();
        // ภาษาไทยง่าย is 10 units and a space: 11 stops a word but one shared at each piece's end.
        assert!(stops >= n * 10, "{stops}");
        assert!(stops <= n * 11 + pieces, "{stops}");
        took
    });
}
