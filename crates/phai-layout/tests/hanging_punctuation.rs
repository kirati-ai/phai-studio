//! `hanging-punctuation` (css-text-3 §8.2): an opening bracket or quote at the start of the
//! first formatted line, a closing one at the end of the last, stops and commas at line ends;
//! a hanging mark is not counted for fit or alignment, and borders or padding between it and
//! the line's edge keep it in.
//!
//! The test font at 20px: letters and marks 10, spaces 5.

mod inline_util;
mod speed;

use inline_util::*;
use phai_layout::*;

fn hp(first: bool, last: bool, end: HangEnd) -> InlineStyle {
    ist(|s| s.hanging_punctuation = HangingPunctuation { first, last, end })
}

fn with_align(st: InlineStyle, align: TextAlign) -> InlineStyle {
    InlineStyle { text_align: align, ..st }
}

fn para(width: i32, text: &str, st: InlineStyle) -> L {
    let mut p = P::with(width, block(st));
    let r = p.root;
    p.text_with(r, text, st);
    p.layout()
}

fn xs(l: &L) -> Vec<f32> {
    let mut t: Vec<(f32, f32)> = l.texts().iter().map(|t| (t.baseline.unwrap(), t.x)).collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t.dedup_by(|a, b| a.0 == b.0);
    t.into_iter().map(|(_, x)| x).collect()
}

#[test]
fn an_opening_bracket_hangs_before_the_first_line() {
    let l = para(100, "(abc) def", hp(true, false, HangEnd::None));
    assert_eq!(xs(&l), vec![-10.0]);
    let none = para(100, "(abc) def", base());
    assert_eq!(xs(&none), vec![0.0]);
}

#[test]
fn only_the_first_formatted_line_hangs_and_its_mark_does_not_count_for_fit() {
    // In 40, "(ab (cd": the first line has 50 for "(ab " and "(cd" does not fit; the second
    // line's bracket stays in.
    let l = para(40, "(ab (cd", hp(true, false, HangEnd::None));
    assert_eq!(l.lines(), vec!["(ab".to_string(), "(cd".to_string()]);
    assert_eq!(xs(&l), vec![-10.0, 0.0]);
    // "(abcd" is 50: it fits in 40 with its bracket hanging.
    let l = para(40, "(abcd e", hp(true, false, HangEnd::None));
    assert_eq!(l.lines(), vec!["(abcd".to_string(), "e".to_string()]);
}

#[test]
fn a_forced_end_stop_is_not_counted_for_alignment() {
    let center = |st: InlineStyle| xs(&para(100, "abc,", with_align(st, TextAlign::Center)));
    assert_eq!(center(hp(false, false, HangEnd::Force)), vec![35.0]);
    assert_eq!(center(base()), vec![30.0]);
    // allow-end: it fits, so it does not hang.
    assert_eq!(center(hp(false, false, HangEnd::Allow)), vec![30.0]);
}

#[test]
fn an_end_stop_that_does_not_fit_hangs() {
    // In 50, "ab cd," is 55: the comma hangs, so the line does not break.
    for end in [HangEnd::Force, HangEnd::Allow] {
        let l = para(50, "ab cd,", hp(false, false, end));
        assert_eq!(l.lines(), vec!["ab cd,".to_string()], "{end:?}");
    }
    let l = para(50, "ab cd,", base());
    assert_eq!(l.lines(), vec!["ab".to_string(), "cd,".to_string()]);
}

#[test]
fn only_one_mark_hangs_at_an_edge() {
    // "abc.," centred: only the comma hangs (40 counted).
    let l = para(100, "abc.,", with_align(hp(false, false, HangEnd::Force), TextAlign::Center));
    assert_eq!(xs(&l), vec![30.0]);
}

#[test]
fn a_closing_bracket_hangs_after_the_last_line_only() {
    let right = |w: i32, text: &str| xs(&para(w, text, with_align(hp(false, true, HangEnd::None), TextAlign::Right)));
    assert_eq!(right(100, "abc)"), vec![70.0]);
    // "ab) cd)" in 40: the first line's bracket does not hang, the last line's does.
    assert_eq!(right(40, "ab) cd)"), vec![10.0, 20.0]);
}

#[test]
fn padding_between_the_mark_and_the_edge_keeps_it_in() {
    let st = hp(true, false, HangEnd::None);
    let mut p = P::with(100, block(st));
    let r = p.root;
    let span = p.add(r, Style { padding: PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::px(5)), ..span_style(st) });
    p.text_with(span, "(abc", st);
    let l = p.layout();
    assert_eq!(xs(&l), vec![5.0]);
}

#[test]
fn right_to_left_marks_hang_on_the_right() {
    let st = hp(true, false, HangEnd::None);
    let mut p = P::with(100, Style { writing_mode: WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl), ..block(st) });
    let r = p.root;
    p.text_with(r, "(אבג", st);
    let l = p.layout();
    let right = l.texts().iter().map(|t| t.x + t.w).fold(f32::MIN, f32::max);
    assert_eq!(right, 110.0);
}

#[test]
fn hanging_marks_take_no_room_in_max_content() {
    let st = hp(false, false, HangEnd::Force);
    let mut p = P::new(400);
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, ..block(st) });
    p.text_with(f, "abc,", st);
    assert_eq!(p.layout().r(f).2, 30.0);
}

#[test]
fn many_lines_of_hanging_marks() {
    speed::grows_linearly(20_000, |n| {
        let text = "(ab, cd. ".repeat(n);
        let start = std::time::Instant::now();
        let l = para(60, &text, hp(true, true, HangEnd::Force));
        let took = start.elapsed().as_secs_f64();
        assert!(l.lines().len() >= n);
        took
    });
}
