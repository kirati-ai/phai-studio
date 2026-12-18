//! Inline layout: line boxes, white space processing (css-text-3 §4, css-text-4 §3) and line
//! heights (CSS 2.2 §10.8). Numbers come from the test font (inline_util): at 20px a letter
//! is 10px, a space 5px, a line 20px with its baseline 16px down.

mod inline_util;
use inline_util::*;
use phai_layout::*;

fn ws(value: &str) -> InlineStyle {
    base().with_white_space(value)
}

/// A paragraph of one run whose root and text share `st`.
fn para(width: i32, text: &str, st: InlineStyle) -> (P, NodeId) {
    let mut p = P::with(width, block(st));
    let root = p.root;
    let t = p.text_with(root, text, st);
    (p, t)
}

#[test]
fn one_line_of_text() {
    let (p, t) = para(800, "hello world", base());
    let l = p.layout();
    assert_eq!(l.lines(), vec!["hello world"]);
    assert_eq!(l.r(t), (0.0, 0.0, 105.0, 20.0));
    assert_eq!(l.height(), 20.0);
    assert_eq!(l.of(t).baseline, Some(16.0));
}

#[test]
fn wraps_at_a_space() {
    let (p, t) = para(100, "hello world", base());
    let l = p.layout();
    assert_eq!(l.lines(), vec!["hello", "world"]);
    let all = l.all(t);
    assert_eq!((all[1].x, all[1].y), (0.0, 20.0));
    assert_eq!(l.height(), 40.0);
}

#[test]
fn a_word_longer_than_the_line_overflows() {
    let (p, _) = para(30, "abcdefgh", base());
    let l = p.layout();
    assert_eq!(l.lines(), vec!["abcdefgh"]);
    assert_eq!(l.texts()[0].w, 80.0);
}

#[test]
fn spaces_collapse() {
    // "Any collapsible space immediately following another collapsible space ... is collapsed".
    let (p, t) = para(800, "a    b", base());
    let l = p.layout();
    assert_eq!(l.lines(), vec!["a b"]);
    assert_eq!(l.r(t).2, 25.0);
}

#[test]
fn spaces_at_the_ends_of_a_line_are_removed() {
    let (p, t) = para(800, "   a b   ", base());
    let l = p.layout();
    assert_eq!(l.lines(), vec!["a b"]);
    assert_eq!(l.r(t), (0.0, 0.0, 25.0, 20.0));
}

#[test]
fn a_segment_break_becomes_a_space() {
    let (p, _) = para(800, "a\nb", base());
    assert_eq!(p.layout().lines(), vec!["a b"]);
}

#[test]
fn spaces_around_a_segment_break_go() {
    let (p, t) = para(800, "a  \n   b", base());
    let l = p.layout();
    assert_eq!(l.lines(), vec!["a b"]);
    assert_eq!(l.r(t).2, 25.0);
}

#[test]
fn two_segment_breaks_make_one_space() {
    let (p, _) = para(800, "a\n\n\nb", base());
    assert_eq!(p.layout().lines(), vec!["a b"]);
}

#[test]
fn a_segment_break_between_ideographs_is_removed() {
    let (p, _) = para(800, "日本\n語", base());
    assert_eq!(p.layout().lines(), vec!["日本語"]);
}

#[test]
fn a_segment_break_beside_zero_width_space_is_removed() {
    let (p, _) = para(800, "a\u{200B}\nb", base());
    assert_eq!(p.layout().lines(), vec!["a\u{200B}b"]);
}

#[test]
fn tabs_collapse_like_spaces() {
    let (p, _) = para(800, "a\t\tb", base());
    assert_eq!(p.layout().lines(), vec!["a b"]);
}

#[test]
fn pre_keeps_every_space() {
    let (p, t) = para(800, "a   b", ws("pre"));
    let l = p.layout();
    assert_eq!(l.lines(), vec!["a   b"]);
    assert_eq!(l.r(t).2, 35.0);
}

#[test]
fn pre_breaks_at_each_newline() {
    let (p, _) = para(800, "ab\ncd\n\nef", ws("pre"));
    let l = p.layout();
    assert_eq!(l.lines(), vec!["ab", "cd", "ef"]);
    // The empty line between is a line: "do not end with a forced line break" makes it not a
    // phantom.
    assert_eq!(l.height(), 80.0);
}

#[test]
fn pre_does_not_wrap() {
    let (p, _) = para(30, "aaa bbb", ws("pre"));
    assert_eq!(p.layout().lines(), vec!["aaa bbb"]);
}

#[test]
fn nowrap_collapses_but_does_not_wrap() {
    let (p, _) = para(30, "aaa   bbb", ws("nowrap"));
    assert_eq!(p.layout().lines(), vec!["aaa bbb"]);
}

#[test]
fn pre_wrap_spaces_hang_at_the_end_of_a_line() {
    // W 35: "aa" and four spaces (40) — the spaces hang, so the break is before "bb".
    let (p, _) = para(35, "aa    bb", ws("pre-wrap"));
    assert_eq!(p.layout().lines(), vec!["aa    ", "bb"]);
}

#[test]
fn break_spaces_take_room_and_wrap_after_each_space() {
    // "Any sequence of preserved white space ... always takes up space, including at the end of
    // the line": three spaces fit beside "aa" in 35px, the fourth goes to the next line.
    let (p, _) = para(35, "aa    bb", ws("break-spaces"));
    assert_eq!(p.layout().lines(), vec!["aa   ", " bb"]);
}

#[test]
fn pre_line_keeps_newlines_and_collapses_spaces() {
    let (p, _) = para(800, "a   b\nc", ws("pre-line"));
    assert_eq!(p.layout().lines(), vec!["a b", "c"]);
}

#[test]
fn pre_line_drops_spaces_around_newlines() {
    let (p, t) = para(800, "a   \n   b", ws("pre-line"));
    let l = p.layout();
    assert_eq!(l.lines(), vec!["a", "b"]);
    assert_eq!(l.all(t)[0].w, 10.0);
}

#[test]
fn spaces_collapse_across_inline_boxes() {
    let mut p = P::new(800);
    let root = p.root;
    let a = p.text(root, "a ");
    let s = p.span(root, base());
    let b = p.text(s, "  b");
    let l = p.layout();
    assert_eq!(l.lines(), vec!["a b"]);
    assert_eq!(l.r(a).2, 15.0);
    assert_eq!(l.of(b).x, 15.0);
}

#[test]
fn only_white_space_makes_no_line() {
    let (p, _) = para(800, "   \n  \t ", base());
    let l = p.layout();
    assert_eq!(l.height(), 0.0);
    assert!(l.texts().is_empty());
}

#[test]
fn white_space_between_blocks_is_not_a_line() {
    let mut p = P::new(800);
    let root = p.root;
    let a = p.add(root, Style { height: Size::px(10), ..Style::default() });
    p.text(root, "\n    ");
    let b = p.add(root, Style { height: Size::px(10), ..Style::default() });
    let l = p.layout();
    assert_eq!(l.r(a).1, 0.0);
    assert_eq!(l.r(b).1, 10.0);
}

#[test]
fn margins_collapse_through_white_space_between_blocks() {
    let mut p = P::new(800);
    let root = p.root;
    p.add(root, Style { height: Size::px(10), margin: m(0, 20), ..Style::default() });
    p.text(root, "  ");
    let b = p.add(root, Style { height: Size::px(10), margin: m(30, 0), ..Style::default() });
    assert_eq!(p.layout().r(b).1, 40.0);
}

fn m(top: i32, bottom: i32) -> PhysicalSides<Margin> {
    PhysicalSides::new(Margin::px(top), Margin::px(0), Margin::px(bottom), Margin::px(0))
}

#[test]
fn text_between_blocks_is_an_anonymous_block() {
    let mut p = P::new(800);
    let root = p.root;
    p.add(root, Style { height: Size::px(10), margin: m(0, 20), ..Style::default() });
    let t = p.text(root, "abc");
    let b = p.add(root, Style { height: Size::px(10), margin: m(30, 0), ..Style::default() });
    let l = p.layout();
    // The anonymous block has no margins: the margins on each side are not adjoining.
    assert_eq!(l.r(t).1, 30.0);
    assert_eq!(l.r(b).1, 80.0);
}

#[test]
fn discard_drops_all_white_space() {
    let (p, _) = para(800, "a b\tc\nd", InlineStyle { white_space_collapse: WhiteSpaceCollapse::Discard, ..base() });
    assert_eq!(p.layout().lines(), vec!["abcd"]);
}

#[test]
fn preserve_spaces_turns_tabs_and_newlines_into_spaces() {
    let (p, t) = para(800, "a\tb\nc", InlineStyle { white_space_collapse: WhiteSpaceCollapse::PreserveSpaces, ..base() });
    let l = p.layout();
    assert_eq!(l.lines(), vec!["a b c"]);
    assert_eq!(l.r(t).2, 40.0);
}

#[test]
fn line_separator_is_a_forced_break_in_any_white_space() {
    let (p, _) = para(800, "a\u{2028}b", base());
    assert_eq!(p.layout().lines(), vec!["a", "b"]);
}

#[test]
fn cr_lf_is_one_break() {
    let (p, _) = para(800, "a\r\nb", ws("pre"));
    assert_eq!(p.layout().lines(), vec!["a", "b"]);
    let (p, _) = para(800, "a\rb", ws("pre"));
    assert_eq!(p.layout().lines(), vec!["a", "b"]);
}

#[test]
fn lines_stack_one_under_another() {
    let (p, _) = para(50, "aaaa bbbb cccc dddd", base());
    let l = p.layout();
    assert_eq!(l.lines(), vec!["aaaa", "bbbb", "cccc", "dddd"]);
    assert_eq!(l.baselines(), vec![16.0, 36.0, 56.0, 76.0]);
    assert_eq!(l.height(), 80.0);
}

#[test]
fn line_height_number() {
    // L = 40 - 20, half above A: the baseline 16 + 10 down.
    let st = InlineStyle { line_height: LineHeight::Number(2.0), ..base() };
    let (p, t) = para(800, "abc", st);
    let l = p.layout();
    assert_eq!(l.height(), 40.0);
    assert_eq!(l.of(t).baseline, Some(26.0));
    assert_eq!(l.r(t).1, 10.0);
}

#[test]
fn line_height_length() {
    let st = InlineStyle { line_height: LineHeight::Length(px(30)), ..base() };
    let (p, t) = para(800, "abc", st);
    let l = p.layout();
    assert_eq!(l.height(), 30.0);
    assert_eq!(l.of(t).baseline, Some(21.0));
}

#[test]
fn line_height_normal_takes_the_line_gap() {
    // Font 1 at 20px: A 18, D 6, gap 2: normal is 26, half the gap above A.
    let st = InlineStyle { font: FontKey::new(1, px(20)), ..base() };
    let (p, t) = para(800, "abc", st);
    let l = p.layout();
    assert_eq!(l.height(), 26.0);
    assert_eq!(l.of(t).baseline, Some(19.0));
    assert_eq!(l.r(t).3, 24.0);
}

#[test]
fn line_height_smaller_than_the_font_lets_glyphs_out() {
    // "Note. L may be negative."
    let st = InlineStyle { line_height: LineHeight::Length(px(10)), ..base() };
    let (p, t) = para(800, "abc", st);
    let l = p.layout();
    assert_eq!(l.height(), 10.0);
    assert_eq!(l.r(t).1, -5.0);
}

#[test]
fn the_strut_keeps_the_line_tall() {
    // The block's line-height 40 is the line's minimum even when its text asks for 10.
    let root = InlineStyle { line_height: LineHeight::Number(2.0), ..base() };
    let text = InlineStyle { line_height: LineHeight::Length(px(10)), ..base() };
    let mut p = P::with(800, block(root));
    let r = p.root;
    p.text_with(r, "abc", text);
    assert_eq!(p.layout().height(), 40.0);
}

#[test]
fn a_bigger_font_makes_the_line_taller() {
    let mut p = P::new(800);
    let r = p.root;
    let a = p.text(r, "a");
    let b = p.text_with(r, "b", InlineStyle { font: FontKey::new(0, px(40)), ..base() });
    let l = p.layout();
    assert_eq!(l.height(), 40.0);
    // Both on one baseline, 32 down.
    assert_eq!(l.of(a).baseline, Some(32.0));
    assert_eq!(l.of(b).baseline, Some(32.0));
    assert_eq!(l.r(a), (0.0, 16.0, 10.0, 20.0));
    assert_eq!(l.r(b), (10.0, 0.0, 20.0, 40.0));
}

#[test]
fn text_in_a_nested_block_follows_its_margins() {
    let mut p = P::new(800);
    let r = p.root;
    let d = p.add(r, Style { margin: m(10, 0), inline: base(), ..Style::default() });
    let t = p.text(d, "abc");
    let l = p.layout();
    assert_eq!(l.r(t).1, 10.0);
    assert_eq!(l.r(d), (0.0, 10.0, 800.0, 20.0));
}

#[test]
fn a_block_box_has_its_first_and_last_line_baselines() {
    let mut p = P::new(800);
    let r = p.root;
    let d = p.add(r, Style { width: Size::px(50), padding: PhysicalSides::all(LengthPercentage::px(5)), inline: base(), ..Style::default() });
    p.text(d, "aaaa bbbb cccc");
    let l = p.layout();
    let frag = &l.doc.root.fragment.children[0].fragment;
    assert_eq!(frag.first_baseline, Some(px(21)));
    assert_eq!(frag.last_baseline, Some(px(61)));
}

#[test]
fn text_runs_are_the_fragments_nodes_with_their_text() {
    let (p, t) = para(50, "  aaaa   bbbb ", base());
    let l = p.layout();
    let all = l.all(t);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].text.as_deref(), Some("aaaa"));
    assert_eq!(all[0].source, Some(2..6));
    assert_eq!(all[1].text.as_deref(), Some("bbbb"));
    assert_eq!(all[1].source, Some(9..13));
}

#[test]
fn changing_the_text_lays_it_out_again() {
    let (mut p, t) = para(50, "aaaa bbbb", base());
    assert_eq!(p.layout().lines().len(), 2);
    p.tree.set_text(t, "aaaa");
    assert_eq!(p.layout().lines(), vec!["aaaa"]);
}

/// A paragraph in font 0 at 20px under `line_height`, its text "abc" in font 0 and "xyz" in
/// `fallback` (the font a host draws glyphs the first font lacks in).
fn two_fonts(line_height: LineHeight, fallback: FontKey) -> (P, NodeId, NodeId) {
    let block_style = InlineStyle { line_height, ..base() };
    let mut p = P::with(800, block(block_style));
    let r = p.root;
    let a = p.text_with(r, "abc ", block_style);
    let b = p.text_with(r, "xyz", InlineStyle { font: fallback, ..block_style });
    (p, a, b)
}

#[test]
fn a_fallback_font_does_not_make_a_fixed_line_taller() {
    // The run in font 0 at 14px (small capitals): alone its A 11.2 and D 2.8 under 30px would
    // put 19.2 above the baseline and 10.8 below, against the strut's 21 and 9: a line of 31.8.
    // A run is an anonymous inline box with its parent's font (CSS 2.2 §9.2.2.1): 30.
    let (p, a, b) = two_fonts(LineHeight::Length(px(30)), FontKey::new(0, px(14)));
    let l = p.layout();
    assert_eq!(l.height(), 30.0);
    assert_eq!(l.of(a).baseline, Some(21.0));
    assert_eq!(l.of(b).baseline, Some(21.0));
    // Its content area is its own font's: 14px tall, from A 11.2 above the baseline.
    let (_, y, _, h) = l.r(b);
    assert!((y - 9.8).abs() < 0.02 && (h - 14.0).abs() < 0.02, "{y} {h}");
    // A number: font 1 at 26px alone would be 39 tall, 27.3 above the baseline; the line is
    // 1.5 times its parent's 20px.
    let (p, _, _) = two_fonts(LineHeight::Number(1.5), FontKey::new(1, px(26)));
    assert_eq!(p.layout().height(), 30.0);
}

#[test]
fn under_line_height_normal_each_font_counts() {
    // Font 0 normal: 16 + 4 = 20; font 1: 18 + 1 above, 6 + 1 below the baseline: 19 over 16,
    // 7 under 4: the line is 26.
    let (p, _, b) = two_fonts(LineHeight::Normal, FontKey::new(1, px(20)));
    let l = p.layout();
    assert_eq!(l.height(), 26.0);
    assert_eq!(l.of(b).baseline, Some(19.0));
}

#[test]
fn a_fallback_font_in_an_inline_box_takes_the_boxs_font() {
    // The box is font 0 at 20px under 30px; its text is drawn in font 0 at 14px (31.8 alone,
    // as above).
    let block_style = InlineStyle { line_height: LineHeight::Length(px(30)), ..base() };
    let mut p = P::with(800, block(block_style));
    let r = p.root;
    p.text_with(r, "abc ", block_style);
    let span = p.span(r, block_style);
    p.text_with(span, "xyz", InlineStyle { font: FontKey::new(0, px(14)), ..block_style });
    assert_eq!(p.layout().height(), 30.0);
}
