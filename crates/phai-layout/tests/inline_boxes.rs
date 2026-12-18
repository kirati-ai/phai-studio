//! Inline layout: inline boxes, atomic inlines and `vertical-align` (CSS 2.2 §10.8),
//! `text-align` and `text-indent` (css-text-3 §7-8), lines beside floats (CSS 2.2 §9.5),
//! positioned boxes among text, writing modes, and speed. The test font at 20px: letters
//! 10px, spaces 5px; A 16, D 4, x-height 10, sub 4, super 5.

mod inline_util;
mod speed;
use inline_util::*;
use phai_layout::*;
use std::time::Instant;

fn lp(v: i32) -> LengthPercentage {
    LengthPercentage::px(v)
}

fn left(v: i32) -> PhysicalSides<LengthPercentage> {
    PhysicalSides::new(lp(0), lp(0), lp(0), lp(v))
}

fn m_all(v: i32) -> PhysicalSides<Margin> {
    PhysicalSides::all(Margin::px(v))
}

fn valign(v: VerticalAlign) -> InlineStyle {
    InlineStyle { vertical_align: v, ..base() }
}

fn big() -> InlineStyle {
    InlineStyle { font: FontKey::new(0, px(40)), ..base() }
}

/// "a" then an inline box holding "b", the box's text style `st`.
fn a_span_b(st: InlineStyle) -> (P, NodeId, NodeId, NodeId) {
    let mut p = P::new(800);
    let r = p.root;
    let a = p.text(r, "a");
    let s = p.span(r, st);
    let b = p.text_with(s, "b", InlineStyle { vertical_align: VerticalAlign::Baseline, ..st });
    (p, a, s, b)
}

/// "x" then an image of `w` x `h` with `style`.
fn x_image(w: i32, h: i32, style: Style) -> (P, NodeId, NodeId) {
    let mut p = P::new(800);
    let r = p.root;
    let x = p.text(r, "x");
    let i = p.image(r, w, h, style);
    (p, x, i)
}

// --- inline boxes ----------------------------------------------------------------------------

#[test]
fn an_inline_box_wraps_its_text() {
    let mut p = P::new(800);
    let r = p.root;
    p.text(r, "a ");
    let s = p.span(r, base());
    let b = p.text(s, "bb");
    p.text(r, " c");
    let l = p.layout();
    assert_eq!(l.r(s), (15.0, 0.0, 20.0, 20.0));
    assert_eq!(l.r(b), (15.0, 0.0, 20.0, 20.0));
    assert_eq!(l.of(b).depth, 2);
}

#[test]
fn inline_box_margin_border_and_padding() {
    let mut p = P::new(800);
    let r = p.root;
    p.text(r, "a");
    let s = p.add(
        r,
        Style {
            margin: PhysicalSides::new(Margin::px(0), Margin::px(0), Margin::px(0), Margin::px(5)),
            border_width: PhysicalSides::all(px(2)),
            padding: PhysicalSides::all(lp(3)),
            ..span_style(base())
        },
    );
    let b = p.text(s, "b");
    let l = p.layout();
    // The content area is A + D = 20 at the line's top; padding and border around it do not
    // change the line's height.
    assert_eq!(l.r(s), (15.0, -5.0, 20.0, 30.0));
    assert_eq!(l.r(b), (20.0, 0.0, 10.0, 20.0));
    assert_eq!(l.height(), 20.0);
}

#[test]
fn an_inline_box_split_over_lines_has_its_edges_at_its_ends() {
    let mut p = P::new(40);
    let r = p.root;
    let s = p.add(r, Style { border_width: PhysicalSides::all(px(2)), ..span_style(base()) });
    p.text(s, "aaa bbb");
    let l = p.layout();
    let parts = l.all(s);
    assert_eq!(parts.len(), 2);
    assert_eq!((parts[0].x, parts[0].w), (0.0, 32.0));
    assert_eq!((parts[1].x, parts[1].y, parts[1].w), (0.0, 18.0, 32.0));
    let frag = &l.doc.root.fragment.children[0].fragment;
    assert_eq!(frag.border.inline_end, Au::ZERO);
    assert_eq!(frag.border.inline_start, px(2));
}

#[test]
fn an_empty_inline_box_with_padding_makes_a_line() {
    let mut p = P::new(800);
    let r = p.root;
    p.add(r, Style { padding: left(10), ..span_style(base()) });
    assert_eq!(p.layout().height(), 20.0);
}

#[test]
fn an_empty_inline_box_without_padding_makes_no_line() {
    let mut p = P::new(800);
    let r = p.root;
    p.add(r, span_style(base()));
    assert_eq!(p.layout().height(), 0.0);
}

#[test]
fn an_inline_box_line_height_makes_the_line_taller() {
    let (p, a, _, _) = a_span_b(InlineStyle { line_height: LineHeight::Length(px(40)), ..base() });
    let l = p.layout();
    assert_eq!(l.height(), 40.0);
    assert_eq!(l.of(a).baseline, Some(26.0));
}

#[test]
fn a_relatively_positioned_inline_box_moves_its_text() {
    let mut p = P::new(800);
    let r = p.root;
    p.text(r, "a");
    let s = p.add(
        r,
        Style {
            position: Position::Relative,
            inset: PhysicalSides::new(Inset::px(5), Inset::Auto, Inset::Auto, Inset::px(10)),
            ..span_style(base())
        },
    );
    let b = p.text(s, "b");
    assert_eq!(p.layout().r(b), (20.0, 5.0, 10.0, 20.0));
}

// --- vertical-align ----------------------------------------------------------------------

#[test]
fn vertical_align_super_raises_by_the_parents_offset() {
    let (p, a, _, b) = a_span_b(valign(VerticalAlign::Super));
    let l = p.layout();
    assert_eq!(l.height(), 25.0);
    assert_eq!(l.r(a).1, 5.0);
    assert_eq!(l.r(b).1, 0.0);
}

#[test]
fn vertical_align_sub_lowers() {
    let (p, a, _, b) = a_span_b(valign(VerticalAlign::Sub));
    let l = p.layout();
    assert_eq!(l.height(), 24.0);
    assert_eq!(l.r(a).1, 0.0);
    assert_eq!(l.r(b).1, 4.0);
}

#[test]
fn vertical_align_length_raises() {
    let (p, a, _, b) = a_span_b(valign(VerticalAlign::Length(px(10))));
    let l = p.layout();
    assert_eq!(l.height(), 30.0);
    assert_eq!((l.r(a).1, l.r(b).1), (10.0, 0.0));
}

#[test]
fn vertical_align_percentage_of_the_line_height() {
    let (p, a, _, b) = a_span_b(valign(VerticalAlign::Percent(50.0)));
    let l = p.layout();
    assert_eq!(l.height(), 30.0);
    assert_eq!((l.r(a).1, l.r(b).1), (10.0, 0.0));
}

#[test]
fn vertical_align_negative_length_lowers() {
    let (p, a, _, b) = a_span_b(valign(VerticalAlign::Length(px(-10))));
    let l = p.layout();
    assert_eq!(l.height(), 30.0);
    assert_eq!((l.r(a).1, l.r(b).1), (0.0, 10.0));
}

#[test]
fn vertical_align_middle_centres_on_half_the_x_height() {
    // The image's middle at the baseline raised by 5: it spans 15 above to 5 below.
    let (p, _, i) = x_image(20, 20, Style { inline: valign(VerticalAlign::Middle), ..Style::default() });
    let l = p.layout();
    assert_eq!(l.height(), 21.0);
    assert_eq!(l.r(i), (10.0, 1.0, 20.0, 20.0));
}

#[test]
fn vertical_align_text_top() {
    let st = InlineStyle { vertical_align: VerticalAlign::TextTop, ..big() };
    let (p, a, _, b) = a_span_b(st);
    let l = p.layout();
    assert_eq!(l.height(), 40.0);
    assert_eq!((l.r(a).1, l.r(b).1), (0.0, 0.0));
}

#[test]
fn vertical_align_text_bottom() {
    let st = InlineStyle { vertical_align: VerticalAlign::TextBottom, ..big() };
    let (p, a, _, b) = a_span_b(st);
    let l = p.layout();
    assert_eq!(l.height(), 40.0);
    assert_eq!((l.r(a).1, l.r(b).1), (20.0, 0.0));
}

#[test]
fn vertical_align_top_puts_the_box_at_the_line_top() {
    let (p, x, i) = x_image(50, 50, Style { inline: valign(VerticalAlign::Top), ..Style::default() });
    let l = p.layout();
    assert_eq!(l.height(), 50.0);
    assert_eq!(l.r(i).1, 0.0);
    assert_eq!(l.of(x).baseline, Some(16.0));
}

#[test]
fn vertical_align_bottom_puts_the_box_at_the_line_bottom() {
    let (p, x, i) = x_image(50, 50, Style { inline: valign(VerticalAlign::Bottom), ..Style::default() });
    let l = p.layout();
    assert_eq!(l.height(), 50.0);
    assert_eq!(l.r(i).1, 0.0);
    assert_eq!(l.of(x).baseline, Some(46.0));
}

#[test]
fn top_and_bottom_boxes_minimise_the_line() {
    let mut p = P::new(800);
    let r = p.root;
    p.text(r, "x");
    let t = p.image(r, 10, 30, Style { inline: valign(VerticalAlign::Top), ..Style::default() });
    let b = p.image(r, 10, 50, Style { inline: valign(VerticalAlign::Bottom), ..Style::default() });
    let l = p.layout();
    assert_eq!(l.height(), 50.0);
    assert_eq!((l.r(t).1, l.r(b).1), (0.0, 0.0));
}

#[test]
fn a_box_aligned_top_carries_its_children() {
    let mut p = P::new(800);
    let r = p.root;
    p.image(r, 10, 60, Style::default());
    let s = p.span(r, valign(VerticalAlign::Top));
    let b = p.text(s, "b");
    let l = p.layout();
    assert_eq!(l.height(), 64.0);
    assert_eq!(l.r(b).1, 0.0);
}

#[test]
fn an_image_sits_on_the_baseline() {
    let (p, x, i) = x_image(30, 30, Style::default());
    let l = p.layout();
    assert_eq!(l.height(), 34.0);
    assert_eq!(l.r(i), (10.0, 0.0, 30.0, 30.0));
    assert_eq!(l.of(x).baseline, Some(30.0));
}

#[test]
fn an_image_aligns_by_its_margin_box() {
    let (p, _, i) = x_image(30, 30, Style { margin: m_all(5), ..Style::default() });
    let l = p.layout();
    assert_eq!(l.height(), 44.0);
    assert_eq!(l.r(i), (15.0, 5.0, 30.0, 30.0));
}

// --- atomic inlines ---------------------------------------------------------------------

/// "x" then an inline-block 30px wide holding "aa bb" (two lines).
fn x_inline_block(extra: Style) -> (P, NodeId, NodeId) {
    let mut p = P::new(800);
    let r = p.root;
    let x = p.text(r, "x");
    let ib = p.add(r, inline_block(Style { width: Size::px(30), inline: base(), ..extra }));
    p.text(ib, "aa bb");
    (p, x, ib)
}

#[test]
fn an_inline_block_sits_on_its_last_line_baseline() {
    let (p, x, ib) = x_inline_block(Style::default());
    let l = p.layout();
    assert_eq!(l.r(ib), (10.0, 0.0, 30.0, 40.0));
    assert_eq!(l.of(x).baseline, Some(36.0));
    assert_eq!(l.height(), 40.0);
}

#[test]
fn an_inline_block_with_overflow_hidden_sits_on_its_bottom_edge() {
    let (p, x, ib) = x_inline_block(Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, ..Style::default() });
    let l = p.layout();
    assert_eq!(l.r(ib).1, 0.0);
    assert_eq!(l.of(x).baseline, Some(40.0));
    assert_eq!(l.height(), 44.0);
}

#[test]
fn an_empty_inline_block_sits_on_its_bottom_edge() {
    let mut p = P::new(800);
    let r = p.root;
    p.text(r, "x");
    let ib = p.add(r, inline_block(Style { width: Size::px(10), height: Size::px(30), ..Style::default() }));
    let l = p.layout();
    assert_eq!(l.r(ib).1, 0.0);
    assert_eq!(l.height(), 34.0);
}

#[test]
fn an_inline_block_shrinks_to_fit() {
    let mut p = P::new(800);
    let r = p.root;
    let ib = p.add(r, inline_block(Style { inline: base(), ..Style::default() }));
    p.text(ib, "aa bb");
    assert_eq!(p.layout().r(ib).2, 45.0);
}

#[test]
fn lines_break_before_and_after_atomic_inlines() {
    let mut p = P::new(50);
    let r = p.root;
    p.text(r, "aaa");
    let i = p.image(r, 30, 10, Style::default());
    let b = p.text(r, "bbb");
    let l = p.layout();
    assert_eq!(l.r(i), (0.0, 26.0, 30.0, 10.0));
    assert_eq!(l.r(b).1, 40.0);
}

#[test]
fn a_word_joiner_keeps_an_image_with_its_text() {
    let mut p = P::new(50);
    let r = p.root;
    p.text(r, "aaa\u{2060}");
    let i = p.image(r, 30, 10, Style::default());
    assert_eq!(p.layout().r(i), (40.0, 6.0, 30.0, 10.0));
}

#[test]
fn a_no_break_space_does_not_keep_an_image() {
    // "with the exception of U+00A0 NO-BREAK SPACE".
    let mut p = P::new(50);
    let r = p.root;
    p.text(r, "aaa\u{A0}");
    let i = p.image(r, 30, 10, Style::default());
    assert_eq!(p.layout().r(i), (0.0, 26.0, 30.0, 10.0));
}

#[test]
fn an_inline_flex_box_is_atomic() {
    let mut p = P::new(800);
    let r = p.root;
    p.text(r, "x");
    let f = p.add(r, Style { display_outer: DisplayOuter::Inline, display_inner: DisplayInner::Flex, inline: base(), ..Style::default() });
    p.text(f, "ab");
    let l = p.layout();
    assert_eq!(l.r(f), (10.0, 0.0, 20.0, 20.0));
}

// --- text-align ----------------------------------------------------------------------------

fn aligned(width: i32, text: &str, st: InlineStyle) -> (P, NodeId) {
    let mut p = P::with(width, block(st));
    let r = p.root;
    let t = p.text_with(r, text, st);
    (p, t)
}

fn align(a: TextAlign) -> InlineStyle {
    InlineStyle { text_align: a, ..base() }
}

#[test]
fn text_align_center() {
    let (p, t) = aligned(100, "abc", align(TextAlign::Center));
    assert_eq!(p.layout().r(t).0, 35.0);
}

#[test]
fn text_align_end_and_right() {
    let (p, t) = aligned(100, "abc", align(TextAlign::End));
    assert_eq!(p.layout().r(t).0, 70.0);
    let (p, t) = aligned(100, "abc", align(TextAlign::Right));
    assert_eq!(p.layout().r(t).0, 70.0);
}

#[test]
fn start_is_the_right_in_rtl_and_left_stays_left() {
    let rtl = WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl);
    let mut p = P::with(100, Style { writing_mode: rtl, ..block(base()) });
    let r = p.root;
    let t = p.text(r, "abc");
    assert_eq!(p.layout().r(t).0, 70.0);
    let mut p = P::with(100, Style { writing_mode: rtl, ..block(align(TextAlign::Left)) });
    let r = p.root;
    let t = p.text(r, "abc");
    assert_eq!(p.layout().r(t).0, 0.0);
}

#[test]
fn justify_fills_every_line_but_the_last() {
    let (p, t) = aligned(75, "aa bb cc dd", align(TextAlign::Justify));
    let l = p.layout();
    let all = l.all(t);
    assert_eq!((all[0].x, all[0].w), (0.0, 75.0));
    assert_eq!((all[1].x, all[1].w), (0.0, 20.0));
}

#[test]
fn text_align_last_justify_fills_the_last_line() {
    let st = InlineStyle { text_align_last: TextAlignLast::Justify, ..base() };
    let (p, t) = aligned(100, "aa bb", st);
    assert_eq!(p.layout().r(t).2, 100.0);
}

#[test]
fn a_line_before_a_forced_break_is_not_justified() {
    let st = align(TextAlign::Justify).with_white_space("pre-line");
    let (p, t) = aligned(100, "aa bb\ncc", st);
    assert_eq!(p.layout().all(t)[0].w, 45.0);
}

#[test]
fn text_align_last_center() {
    let st = InlineStyle { text_align_last: TextAlignLast::Center, ..base() };
    let (p, t) = aligned(75, "aa bb cc dd", st);
    let l = p.layout();
    assert_eq!(l.all(t)[0].x, 0.0);
    assert_eq!(l.all(t)[1].x, 27.5);
}

#[test]
fn a_line_too_long_is_start_aligned() {
    let (p, t) = aligned(50, "abcdefghij", align(TextAlign::Center));
    assert_eq!(p.layout().r(t).0, 0.0);
}

#[test]
fn hanging_spaces_do_not_move_centred_text() {
    let st = align(TextAlign::Center).with_white_space("pre-wrap");
    let (p, t) = aligned(100, "abc   ", st);
    assert_eq!(p.layout().r(t).0, 35.0);
}

#[test]
fn thai_without_spaces_is_stretched_between_clusters() {
    // text-justify: auto "falls back to inter-cluster behavior for lines that don't" have word
    // separators or CJK (css-text-3 §7.4); inter-word leaves it alone.
    let (p, t) = aligned(75, "สวัสดีครับภาษาไทย", align(TextAlign::Justify));
    let l = p.layout();
    assert_eq!((l.all(t)[0].x, l.all(t)[0].w), (0.0, 75.0));
    let st = InlineStyle { text_justify: TextJustify::InterWord, ..align(TextAlign::Justify) };
    let (p, t) = aligned(75, "สวัสดีครับภาษาไทย", st);
    let l = p.layout();
    assert_eq!((l.all(t)[0].x, l.all(t)[0].w), (0.0, 70.0));
}

// --- text-indent ---------------------------------------------------------------------------

fn indent(v: LengthPercentage, hanging: bool, each_line: bool) -> InlineStyle {
    InlineStyle { text_indent: TextIndent { length: v, hanging, each_line }, ..base() }
}

#[test]
fn text_indent_moves_the_first_line() {
    let (p, t) = aligned(60, "aaa bbb", indent(lp(20), false, false));
    let l = p.layout();
    assert_eq!(l.all(t)[0].x, 20.0);
    assert_eq!(l.all(t)[1].x, 0.0);
}

#[test]
fn text_indent_percentage_of_the_block() {
    let (p, t) = aligned(200, "aaa", indent(LengthPercentage::percent(10.0), false, false));
    assert_eq!(p.layout().r(t).0, 20.0);
}

#[test]
fn text_indent_hanging_indents_the_other_lines() {
    let (p, t) = aligned(60, "aaa bbb", indent(lp(20), true, false));
    let l = p.layout();
    assert_eq!(l.all(t)[0].x, 0.0);
    assert_eq!(l.all(t)[1].x, 20.0);
}

#[test]
fn text_indent_each_line_after_forced_breaks_only() {
    let st = indent(lp(20), false, true).with_white_space("pre-line");
    let (p, t) = aligned(60, "a\nbbb ccc", st);
    let l = p.layout();
    let xs: Vec<f32> = l.all(t).iter().map(|i| i.x).collect();
    assert_eq!(xs, vec![20.0, 20.0, 0.0]);
}

#[test]
fn a_negative_text_indent() {
    let (p, t) = aligned(100, "abc", indent(lp(-10), false, false));
    assert_eq!(p.layout().r(t).0, -10.0);
}

#[test]
fn text_indent_in_rtl_is_on_the_right() {
    let rtl = WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl);
    let st = indent(lp(20), false, false);
    let mut p = P::with(200, Style { writing_mode: rtl, ..block(st) });
    let r = p.root;
    let t = p.text_with(r, "abc", st);
    assert_eq!(p.layout().r(t).0, 150.0);
}

#[test]
fn no_indent_for_text_after_a_block() {
    let st = indent(lp(20), false, false);
    let mut p = P::with(200, block(st));
    let r = p.root;
    p.add(r, Style { height: Size::px(10), ..Style::default() });
    let t = p.text_with(r, "abc", st);
    assert_eq!(p.layout().r(t), (0.0, 10.0, 30.0, 20.0));
}

// --- floats ----------------------------------------------------------------------------

fn float(side: Float, w: i32, h: i32) -> Style {
    Style { float: side, width: Size::px(w), height: Size::px(h), ..Style::default() }
}

#[test]
fn lines_beside_a_left_float_are_shorter() {
    let mut p = P::new(100);
    let r = p.root;
    p.add(r, float(Float::Left, 50, 30));
    let t = p.text(r, "aaa bbb ccc");
    let l = p.layout();
    let at: Vec<(f32, f32)> = l.all(t).iter().map(|i| (i.x, i.y)).collect();
    assert_eq!(at, vec![(50.0, 0.0), (50.0, 20.0), (0.0, 40.0)]);
}

#[test]
fn lines_beside_a_right_float() {
    let mut p = P::new(100);
    let r = p.root;
    p.add(r, float(Float::Right, 50, 30));
    let t = p.text(r, "aaa bbb ccc");
    let l = p.layout();
    assert_eq!(l.lines(), vec!["aaa", "bbb", "ccc"]);
    assert_eq!(l.all(t)[0].x, 0.0);
}

#[test]
fn a_float_among_text_goes_at_the_line_top_when_it_fits() {
    let mut p = P::new(200);
    let r = p.root;
    let a = p.text(r, "aaa");
    let f = p.add(r, float(Float::Left, 50, 20));
    let b = p.text(r, "bbb");
    let l = p.layout();
    assert_eq!(l.r(f), (0.0, 0.0, 50.0, 20.0));
    // "Any content in the current line before a floated box is reflowed in the same line on
    // the other side of the float."
    assert_eq!(l.r(a).0, 50.0);
    assert_eq!(l.r(b).0, 80.0);
}

#[test]
fn a_float_that_does_not_fit_goes_below_the_line() {
    let mut p = P::new(200);
    let r = p.root;
    p.text(r, "aaaaaaaaaa");
    let f = p.add(r, float(Float::Left, 150, 20));
    let b = p.text(r, "b");
    let l = p.layout();
    assert_eq!(l.r(f), (0.0, 20.0, 150.0, 20.0));
    assert_eq!(l.r(b), (100.0, 0.0, 10.0, 20.0));
}

#[test]
fn a_right_float_among_text() {
    let mut p = P::new(200);
    let r = p.root;
    let a = p.text(r, "aaa");
    let f = p.add(r, float(Float::Right, 50, 20));
    let l = p.layout();
    assert_eq!(l.r(f).0, 150.0);
    assert_eq!(l.r(a).0, 0.0);
}

#[test]
fn a_line_too_narrow_beside_a_float_moves_down() {
    // "If a shortened line box is too small to contain any content, then the line box is
    // shifted downward".
    let mut p = P::new(200);
    let r = p.root;
    p.add(r, float(Float::Left, 180, 30));
    let t = p.text(r, "aaaaa");
    let l = p.layout();
    assert_eq!(l.r(t), (0.0, 30.0, 50.0, 20.0));
    assert_eq!(l.height(), 50.0);
}

#[test]
fn a_tall_line_is_fitted_again_beside_lower_floats() {
    // Floats: 100 wide over [0, 25), 150 wide over [25, 55). A line with a 40px image is 44
    // tall, so it is beside both: only 50px wide; the image fits, "aa" goes down.
    let mut p = P::new(200);
    let r = p.root;
    p.add(r, float(Float::Left, 100, 25));
    p.add(r, float(Float::Left, 150, 30));
    let i = p.image(r, 40, 40, Style::default());
    let t = p.text(r, "aa");
    let l = p.layout();
    assert_eq!(l.r(i), (150.0, 0.0, 40.0, 40.0));
    assert_eq!(l.r(t), (150.0, 44.0, 20.0, 20.0));
}

#[test]
fn a_block_that_clears_goes_below_the_float_beside_the_text() {
    let mut p = P::new(200);
    let r = p.root;
    p.add(r, float(Float::Left, 50, 60));
    p.text(r, "aaa");
    let d = p.add(r, Style { clear: Clear::Left, height: Size::px(10), ..Style::default() });
    assert_eq!(p.layout().r(d).1, 60.0);
}

#[test]
fn a_formatting_context_root_holds_its_floats_beside_text() {
    let mut p = P::new(200);
    let r = p.root;
    p.add(r, float(Float::Left, 50, 100));
    p.text(r, "aaa");
    assert_eq!(p.layout().height(), 100.0);
}

#[test]
fn a_float_alone_in_an_inline_box_is_placed_without_a_line() {
    let mut p = P::new(200);
    let r = p.root;
    let s = p.span(r, base());
    let f = p.add(s, float(Float::Right, 50, 20));
    let l = p.layout();
    assert_eq!(l.r(f), (150.0, 0.0, 50.0, 20.0));
}

// --- positioned boxes among text -------------------------------------------------------------

fn abs(outer: DisplayOuter) -> Style {
    Style { position: Position::Absolute, display_outer: outer, width: Size::px(10), height: Size::px(10), ..Style::default() }
}

#[test]
fn an_inline_positioned_box_starts_where_it_would_have_been() {
    let mut p = P::with(800, Style { position: Position::Relative, ..block(base()) });
    let r = p.root;
    p.text(r, "aaa");
    let a = p.add(r, abs(DisplayOuter::Inline));
    p.text(r, "bbb");
    assert_eq!(p.layout().r(a), (30.0, 0.0, 10.0, 10.0));
}

#[test]
fn a_block_level_positioned_box_after_text_starts_on_the_next_line() {
    let mut p = P::with(800, Style { position: Position::Relative, ..block(base()) });
    let r = p.root;
    p.text(r, "aaa");
    let a = p.add(r, abs(DisplayOuter::Block));
    p.text(r, "bbb");
    assert_eq!(p.layout().r(a), (0.0, 20.0, 10.0, 10.0));
}

#[test]
fn a_positioned_box_in_an_inline_box() {
    let mut p = P::with(800, Style { position: Position::Relative, ..block(base()) });
    let r = p.root;
    p.text(r, "aa");
    let s = p.span(r, base());
    p.text(s, "b");
    let a = p.add(s, abs(DisplayOuter::Inline));
    assert_eq!(p.layout().r(a), (30.0, 0.0, 10.0, 10.0));
}

#[test]
fn a_box_that_ends_right_after_a_forced_break_ends_on_its_line() {
    // `<span>aa<br></span>bb`, and a `<br>` that is an inline box holding its break: browsers
    // keep the end of the box on the line the break ends, with no empty fragment on the next.
    let pre = InlineStyle { white_space_collapse: WhiteSpaceCollapse::Preserve, ..base() };
    let mut p = P::new(800);
    let r = p.root;
    let s = p.span(r, pre);
    p.text_with(s, "aa\n", pre);
    let t = p.text(r, "bb");
    let l = p.layout();
    assert_eq!(l.all(s).len(), 1, "{:?}", l.all(s).iter().map(|i| (i.x, i.y, i.w)).collect::<Vec<_>>());
    assert_eq!(l.r(t), (0.0, 20.0, 20.0, 20.0));
    // A box with an end padding: the padding is on the first line too, in a float's
    // shrink-to-fit width (its max-content) as on the line: 20 + 25 beside "bbbb"'s 40, not
    // 25 + 40 on the second line.
    let mut p = P::new(800);
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, ..block(pre) });
    let pad_end = PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::px(25), LengthPercentage::ZERO, LengthPercentage::ZERO);
    let s = p.add(f, Style { padding: pad_end, ..span_style(pre) });
    p.text_with(s, "aa\n", pre);
    let t = p.text(f, "bbbb");
    let l = p.layout();
    assert_eq!(l.all(s).len(), 1);
    assert_eq!(l.r(s).2, 45.0);
    assert_eq!(l.r(t).0, 0.0);
    assert_eq!(l.r(f).2, 45.0);
}

#[test]
fn a_space_before_a_positioned_box_is_before_it() {
    // White space is processed as if the box were not there (css-text-3 §4.1.1): "aaa " then
    // the box, then "bbb": the space stays before it, and the box starts after it (10px a
    // letter and 5px a space here), as a zero-width inline box there would.
    let mut p = P::with(800, Style { position: Position::Relative, ..block(base()) });
    let r = p.root;
    p.text(r, "aaa ");
    let a = p.add(r, abs(DisplayOuter::Inline));
    let t = p.text(r, "bbb");
    let l = p.layout();
    assert_eq!(l.r(a), (35.0, 0.0, 10.0, 10.0));
    assert_eq!(l.r(t).0, 35.0);
    // A space after it too: the two collapse into the first, the box still after it.
    let mut p = P::with(800, Style { position: Position::Relative, ..block(base()) });
    let r = p.root;
    p.text(r, "aaa ");
    let a = p.add(r, abs(DisplayOuter::Inline));
    let t = p.text(r, " bbb");
    let l = p.layout();
    assert_eq!(l.r(a), (35.0, 0.0, 10.0, 10.0));
    assert_eq!(l.r(t).0, 35.0);
    assert_eq!(l.lines(), vec!["aaa bbb"]);
    // A space only after it: the box is before the space.
    let mut p = P::with(800, Style { position: Position::Relative, ..block(base()) });
    let r = p.root;
    p.text(r, "aaa");
    let a = p.add(r, abs(DisplayOuter::Inline));
    p.text(r, " bbb");
    assert_eq!(p.layout().r(a), (30.0, 0.0, 10.0, 10.0));
}

#[test]
fn a_positioned_box_among_white_space_only() {
    let mut p = P::with(800, Style { position: Position::Relative, ..block(base()) });
    let r = p.root;
    p.add(r, Style { height: Size::px(15), ..Style::default() });
    p.text(r, "  ");
    let a = p.add(r, abs(DisplayOuter::Inline));
    let l = p.layout();
    assert_eq!(l.r(a), (0.0, 15.0, 10.0, 10.0));
    assert_eq!(l.height(), 15.0);
}

#[test]
fn a_positioned_box_inside_an_inline_block_in_an_inline_box() {
    // The inline-block is not positioned: the box goes up to the root through the inline
    // box's fragment.
    let mut p = P::with(800, Style { position: Position::Relative, ..block(base()) });
    let r = p.root;
    p.text(r, "aa");
    let s = p.span(r, base());
    let ib = p.add(s, inline_block(Style { width: Size::px(30), height: Size::px(10), ..Style::default() }));
    let a = p.add(ib, Style { position: Position::Absolute, width: Size::px(5), height: Size::px(5), ..Style::default() });
    let l = p.layout();
    let (ix, iy, _, _) = l.r(ib);
    assert_eq!(l.r(a), (ix, iy, 5.0, 5.0));
}

// --- writing modes -------------------------------------------------------------------------

fn wm(bf: BlockFlow) -> WritingMode {
    WritingMode::new(bf, Direction::Ltr)
}

#[test]
fn vertical_rl_lines_go_right_to_left() {
    let st = block(base());
    let mut p = P::with(800, Style { writing_mode: wm(BlockFlow::VerticalRl), ..st.clone() });
    let r = p.root;
    let d = p.add(r, Style { writing_mode: wm(BlockFlow::VerticalRl), height: Size::px(40), ..st });
    let t = p.text(d, "aaa bbb");
    let l = p.layout();
    let all = l.all(t);
    assert_eq!((all[0].x, all[0].y, all[0].w, all[0].h), (780.0, 0.0, 20.0, 30.0));
    assert_eq!((all[1].x, all[1].y), (760.0, 0.0));
}

#[test]
fn vertical_lr_puts_the_line_over_side_on_the_right() {
    // Vertical text is aligned on the central baseline (css-writing-modes-4 §4.2: "In
    // vertical typographic mode, the central baseline is used as the dominant baseline when
    // 'text-orientation' is mixed or upright"): halfway through each content area, so the big
    // text's 40 put it 20 from the line's over side, which is its right side in vertical-lr
    // ("line-over is on right"): x = 40 - 20 = 20; the small text's 20 is centred on it.
    let st = block(base());
    let mut p = P::with(800, Style { writing_mode: wm(BlockFlow::VerticalLr), ..st });
    let r = p.root;
    let a = p.text(r, "a");
    let b = p.text_with(r, "b", big());
    let l = p.layout();
    assert_eq!(l.r(b).0, 0.0);
    assert_eq!(l.r(a), (10.0, 0.0, 20.0, 10.0));
    assert_eq!(l.of(a).baseline, Some(20.0));
}

#[test]
fn vertical_rl_puts_the_line_over_side_on_the_right_too() {
    let st = block(base());
    let mut p = P::with(800, Style { writing_mode: wm(BlockFlow::VerticalRl), ..st });
    let r = p.root;
    let a = p.text(r, "a");
    let b = p.text_with(r, "b", big());
    let l = p.layout();
    assert_eq!(l.r(b).0, 760.0);
    assert_eq!(l.r(a).0, 770.0);
    assert_eq!(l.of(a).baseline, Some(780.0));
}

#[test]
fn rtl_lines_start_on_the_right() {
    let rtl = WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl);
    let mut p = P::with(100, Style { writing_mode: rtl, ..block(base()) });
    let r = p.root;
    let t = p.text(r, "aaa bbb ccc");
    let l = p.layout();
    assert_eq!(l.all(t)[0].x, 0.0);
    let mut p = P::with(100, Style { writing_mode: rtl, ..block(base()) });
    let r = p.root;
    let t = p.text(r, "aaa bbbbbbbb");
    let l = p.layout();
    assert_eq!((l.all(t)[0].x, l.all(t)[1].x), (70.0, 20.0));
}

// --- size and speed --------------------------------------------------------------------------

/// A paragraph of `bytes` of Thai and English in a box 600 wide: the layout's time. Every line
/// fits and every character is shown once.
fn thai_and_english(bytes: usize) -> f64 {
    let english = ["Phai", "browser", "layout", "engine", "written", "from", "specifications"];
    let mut text = String::new();
    let mut i = 0usize;
    while text.len() < bytes {
        if i % 3 == 0 {
            text.push_str(english[i % english.len()]);
            text.push(' ');
        } else {
            text.push_str(WORDS[i % WORDS.len()]);
            if i % 7 == 0 {
                text.push(' ');
            }
        }
        i += 1;
    }
    let mut p = P::new(600);
    let r = p.root;
    let t = p.text(r, &text);
    let start = Instant::now();
    let l = p.layout();
    let took = start.elapsed();
    let lines = l.all(t);
    assert!(lines.len() > bytes / 400, "{} lines", lines.len());
    for line in &lines {
        assert!(line.w <= 600.0, "a line {} wide", line.w);
        assert!(!line.text.as_ref().unwrap().is_empty());
    }
    // Every character is shown once, white space aside.
    let shown: String = lines.iter().map(|i| i.text.clone().unwrap()).collect::<Vec<_>>().join(" ");
    let squeeze = |s: &str| s.split_whitespace().collect::<String>();
    assert_eq!(squeeze(&shown), squeeze(&text));
    println!("{bytes} bytes: {} lines in {took:?}", lines.len());
    took.as_secs_f64()
}

#[test]
fn a_200_kb_paragraph_of_thai_and_english_grows_linearly() {
    speed::grows_linearly(200_000, thai_and_english);
}

#[test]
fn ten_thousand_inline_boxes_in_one_paragraph() {
    speed::grows_linearly(10_000, |n| {
        let mut p = P::new(500);
        let r = p.root;
        for _ in 0..n {
            let s = p.span(r, base());
            p.text(s, "ab ");
        }
        let start = Instant::now();
        let l = p.layout();
        let took = start.elapsed();
        // 20 boxes of "ab" a line: 20 x 20 + 19 x 5 = 495.
        assert_eq!(l.height(), (n / 20) as f32 * 20.0);
        println!("{n} inline boxes: {took:?}");
        took.as_secs_f64()
    });
}

#[test]
fn a_paragraph_laid_out_again_unchanged_comes_from_the_cache() {
    let mut p = P::new(300);
    let r = p.root;
    for _ in 0..100 {
        p.text(r, "some words to lay out ");
    }
    let _ = p.layout();
    let before = p.tree.layouts_done();
    let _ = p.layout();
    assert_eq!(p.tree.layouts_done(), before);
}

#[test]
fn text_indent_in_a_block_whose_margins_collapse_with_its_parent() {
    let st = indent(lp(20), false, false);
    let mut p = P::new(200);
    let r = p.root;
    let d = p.add(r, Style { margin: PhysicalSides::new(Margin::px(10), Margin::px(0), Margin::px(0), Margin::px(0)), ..block(st) });
    let t = p.text_with(d, "abc", st);
    assert_eq!(p.layout().r(t), (20.0, 10.0, 30.0, 20.0));
}

#[test]
fn a_float_in_a_paragraph_nested_in_a_block() {
    // Lines in a child block see the floats of the formatting context they share.
    let mut p = P::new(100);
    let r = p.root;
    p.add(r, float(Float::Left, 40, 30));
    let d = p.add(r, block(base()));
    let t = p.text(d, "aaa bbb ccc");
    let l = p.layout();
    let at: Vec<(f32, f32)> = l.all(t).iter().map(|i| (i.x, i.y)).collect();
    assert_eq!(at, vec![(40.0, 0.0), (40.0, 20.0), (0.0, 40.0)]);
}
