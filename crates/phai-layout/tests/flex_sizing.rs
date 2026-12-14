//! Flex sizing: flex base sizes (§9.2), the automatic minimum size (§4.5), resolving flexible
//! lengths with its freeze loop (§9.7), margins, gaps and `order`. Viewport 800 x 600; the
//! flex container is a block-level child of the root, so 800 px wide.

mod common;
mod flex_util;
use common::*;
use flex_util::*;

#[test]
fn row_items_take_their_widths_and_the_line_height() {
    let (t, c, k) = build(flex(), vec![sized(100, 50), sized(200, -1)]);
    let l = t.layout800();
    assert_eq!(l.r(c), (0.0, 0.0, 800.0, 50.0));
    assert_eq!(l.r(k[0]), (0.0, 0.0, 100.0, 50.0));
    // No height: stretched to the line's cross size (§9.4 step 11).
    assert_eq!(l.r(k[1]), (100.0, 0.0, 200.0, 50.0));
}

#[test]
fn grow_shares_free_space_by_factor() {
    // basis 0, grow 1 and 3: 800 split 200 / 600 (§9.7 step 4.c).
    let (t, _, k) = build(flex(), vec![fx(1.0, 1.0, 0), fx(3.0, 1.0, 0)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 200.0);
    assert_eq!(l.r(k[1]), (200.0, 0.0, 600.0, 0.0));
}

#[test]
fn grow_adds_to_flex_base_sizes() {
    let (t, _, k) = build(flex(), vec![fx(1.0, 1.0, 100), fx(1.0, 1.0, 200)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 350.0);
    assert_eq!(l.r(k[1]).2, 450.0);
}

#[test]
fn shrink_is_weighted_by_inner_base_size() {
    // 600 wide, two 400 bases, shrink 1 and 3: overflow 200, scaled factors 400 and 1200.
    let (t, _, k) = build(sized(600, -1), vec![fx(0.0, 1.0, 400), fx(0.0, 3.0, 400)]);
    let mut t = t;
    let c = t.tree.children(t.root)[0];
    t.tree.set_style(c, Style { width: Size::px(600), ..flex() });
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 350.0);
    assert_eq!(l.r(k[1]).2, 250.0);
}

#[test]
fn freeze_loop_max_violation() {
    // Three grow-1 items from 0; the first is capped at 100: it is frozen and the rest is
    // shared again (§9.7 4.d-e, total violation negative).
    let mut a = fx(1.0, 1.0, 0);
    a.max_width = Size::px(100);
    let (t, _, k) = build(flex(), vec![a, fx(1.0, 1.0, 0), fx(1.0, 1.0, 0)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 100.0);
    assert_eq!(l.r(k[1]).2, 350.0);
    assert_eq!(l.r(k[2]), (450.0, 0.0, 350.0, 0.0));
}

#[test]
fn freeze_loop_min_violation_while_shrinking() {
    // 300 wide, three 200 bases: each would lose 100; the first has min-width 150, so it is
    // frozen there and the other two lose 125 each.
    let mut a = fx(0.0, 1.0, 200);
    a.min_width = Size::px(150);
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(300), ..flex() });
    let k: Vec<NodeId> = vec![a, fx(0.0, 1.0, 200), fx(0.0, 1.0, 200)].into_iter().map(|s| t.add(c, s)).collect();
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 150.0);
    assert_eq!(l.r(k[1]).2, 75.0);
    assert_eq!(l.r(k[2]).2, 75.0);
}

#[test]
fn freeze_loop_mixed_violations_take_two_rounds() {
    // Round 1: 400 / 400, clamped to 500 (+100) and 200 (-200): total -100, so only the max
    // violation freezes. Round 2: the first gets the other 600.
    let mut a = fx(1.0, 1.0, 0);
    a.min_width = Size::px(500);
    let mut b = fx(1.0, 1.0, 0);
    b.max_width = Size::px(200);
    let (t, _, k) = build(flex(), vec![a, b]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 600.0);
    assert_eq!(l.r(k[1]).2, 200.0);
}

#[test]
fn freeze_loop_min_violation_while_growing() {
    // 300 to share by grow 1 / 1 / 1 from 0: 100 each; one has min-width 250, so it takes
    // 250 and the other two share 50.
    let mut a = fx(1.0, 1.0, 0);
    a.min_width = Size::px(250);
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(300), ..flex() });
    let k: Vec<NodeId> = vec![fx(1.0, 1.0, 0), a, fx(1.0, 1.0, 0)].into_iter().map(|s| t.add(c, s)).collect();
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 25.0);
    assert_eq!(l.r(k[1]).2, 250.0);
    assert_eq!(l.r(k[2]).2, 25.0);
}

#[test]
fn grow_factors_summing_below_one_take_a_fraction() {
    // "If the sum of the unfrozen flex items' flex factors is less than one, multiply the
    // initial free space by this sum": 700 x 0.5 = 350 (Chrome: 450 too).
    let (t, _, k) = build(flex(), vec![fx(0.5, 1.0, 100)]);
    assert_eq!(t.layout800().r(k[0]).2, 450.0);
}

#[test]
fn two_quarter_grow_factors_share_half() {
    let (t, _, k) = build(flex(), vec![fx(0.25, 1.0, 0), fx(0.25, 1.0, 0)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 200.0);
    assert_eq!(l.r(k[1]).2, 200.0);
}

#[test]
fn shrink_factors_summing_below_one() {
    // 300 wide, base 400 + 400 = overflow 500; shrink 0.25 each: sum 0.5, so only 250 of the
    // overflow is taken away, 125 from each.
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(300), ..flex() });
    let mut s = fx(0.0, 0.25, 400);
    s.min_width = Size::px(0);
    let a = t.add(c, s.clone());
    let b = t.add(c, s);
    let l = t.layout800();
    assert_eq!(l.r(a).2, 275.0);
    assert_eq!(l.r(b).2, 275.0);
}

#[test]
fn zero_grow_items_are_frozen_at_their_base() {
    let (t, _, k) = build(flex(), vec![fx(0.0, 1.0, 100), fx(1.0, 1.0, 100)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 100.0);
    assert_eq!(l.r(k[1]).2, 700.0);
}

#[test]
fn flex_basis_percentage_of_the_main_size() {
    let s = Style { flex_basis: FlexBasis::Size(Size::percent(25.0)), ..Style::default() };
    let (t, _, k) = build(flex(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).2, 200.0);
}

#[test]
fn flex_basis_percentage_against_indefinite_height_is_content() {
    // "if that containing block's size is indefinite, the used value for flex-basis is
    // content" (§7.3.3).
    let mut t = T::root();
    let c = t.add(t.root, flex_dir(FlexDirection::Column));
    let item = t.add(c, Style { flex_basis: FlexBasis::Size(Size::percent(50.0)), ..Style::default() });
    t.add(item, sized(-1, 40));
    assert_eq!(t.layout800().r(item).3, 40.0);
}

#[test]
fn flex_basis_auto_uses_the_width() {
    let (t, _, k) = build(flex(), vec![sized(150, 10)]);
    assert_eq!(t.layout800().r(k[0]).2, 150.0);
}

#[test]
fn flex_basis_content_ignores_the_width() {
    // basis content: max-content 80. min-width auto: min(specified 150, content 80) = 80.
    let mut t = T::root();
    let c = t.add(t.root, flex());
    let item = add_text_item(&mut t, c, Style { width: Size::px(150), flex_basis: FlexBasis::Content, ..Style::default() }, text(40, 80, 20));
    assert_eq!(t.layout800().r(item).2, 80.0);
}

#[test]
fn flex_basis_is_the_border_box_with_border_box_sizing() {
    let s = Style { box_sizing: BoxSizing::BorderBox, padding: pad(10), ..fx(0.0, 1.0, 100) };
    let (t, _, k) = build(flex(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).2, 100.0);
}

#[test]
fn flex_basis_is_the_content_box_by_default() {
    let s = Style { padding: pad(10), ..fx(0.0, 1.0, 100) };
    let (t, _, k) = build(flex(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).2, 120.0);
}

#[test]
fn automatic_minimum_keeps_the_min_content_width() {
    // max-content 300 does not fit in 100: it shrinks, but not below its min-content 150
    // (§4.5 content size suggestion). Chrome: 150.
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(100), ..flex() });
    let item = add_text_item(&mut t, c, Style::default(), text(150, 300, 20));
    assert_eq!(t.layout800().r(item).2, 150.0);
}

#[test]
fn automatic_minimum_is_capped_by_the_specified_size() {
    // specified size suggestion 50 < content 150: the minimum is 50; 30 wide container.
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(30), ..flex() });
    let item = add_text_item(&mut t, c, Style { width: Size::px(50), ..Style::default() }, text(150, 300, 20));
    assert_eq!(t.layout800().r(item).2, 50.0);
}

#[test]
fn scroll_containers_have_no_automatic_minimum() {
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(100), ..flex() });
    let s = Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, ..Style::default() };
    let item = add_text_item(&mut t, c, s, text(150, 300, 20));
    assert_eq!(t.layout800().r(item).2, 100.0);
}

#[test]
fn explicit_min_width_zero_lets_items_shrink() {
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(100), ..flex() });
    let item = add_text_item(&mut t, c, Style { min_width: Size::px(0), ..Style::default() }, text(150, 300, 20));
    assert_eq!(t.layout800().r(item).2, 100.0);
}

#[test]
fn automatic_minimum_is_clamped_by_max_width() {
    // "the size is clamped by the maximum main size if it's definite": min 120.
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(100), ..flex() });
    let item = add_text_item(&mut t, c, Style { max_width: Size::px(120), ..Style::default() }, text(150, 300, 20));
    assert_eq!(t.layout800().r(item).2, 120.0);
}

#[test]
fn main_axis_margins_separate_items() {
    let m = Style { margin: m4(0, 20, 0, 10), ..sized(100, 10) };
    let (t, _, k) = build(flex(), vec![m.clone(), m]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).0, 10.0);
    assert_eq!(l.r(k[1]).0, 140.0);
}

#[test]
fn auto_margin_pushes_to_the_end() {
    let s = Style { margin: PhysicalSides::new(Margin::px(0), Margin::px(0), Margin::px(0), Margin::Auto), ..sized(100, 10) };
    let (t, _, k) = build(flex(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).0, 700.0);
}

#[test]
fn auto_margins_on_both_sides_center() {
    let (t, _, k) = build(flex(), vec![Style { margin: auto_inline(), ..sized(100, 10) }]);
    assert_eq!(t.layout800().r(k[0]).0, 350.0);
}

#[test]
fn auto_margin_between_items_splits_them() {
    let a = Style { margin: PhysicalSides::new(Margin::px(0), Margin::Auto, Margin::px(0), Margin::px(0)), ..sized(100, 10) };
    let (t, _, k) = build(flex(), vec![a, sized(100, 10)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).0, 0.0);
    assert_eq!(l.r(k[1]).0, 700.0);
}

#[test]
fn auto_margins_take_space_before_justify_content() {
    let s = Style { margin: PhysicalSides::new(Margin::px(0), Margin::px(0), Margin::px(0), Margin::Auto), ..sized(100, 10) };
    let (t, _, k) = build(Style { justify_content: jc(ContentPosition::Center), ..flex() }, vec![s, sized(100, 10)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).0, 600.0);
    assert_eq!(l.r(k[1]).0, 700.0);
}

#[test]
fn column_gap_between_items() {
    let c = Style { column_gap: LengthPercentage::px(10), ..flex() };
    let (t, _, k) = build(c, vec![sized(100, 10), sized(100, 10), sized(100, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0, l.r(k[2]).0), (0.0, 110.0, 220.0));
}

#[test]
fn gap_percentage_of_the_inline_size() {
    let c = Style { column_gap: LengthPercentage::percent(10.0), ..flex() };
    let (t, _, k) = build(c, vec![sized(100, 10), sized(100, 10)]);
    assert_eq!(t.layout800().r(k[1]).0, 180.0);
}

#[test]
fn gap_is_taken_before_growing() {
    let c = Style { column_gap: LengthPercentage::px(20), ..flex() };
    let (t, _, k) = build(c, vec![fx(1.0, 1.0, 0), fx(1.0, 1.0, 0)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 390.0);
    assert_eq!(l.r(k[1]).0, 410.0);
}

#[test]
fn order_reorders_items() {
    let a = Style { order: 2, ..sized(100, 10) };
    let b = Style { order: -1, ..sized(100, 10) };
    let (t, _, k) = build(flex(), vec![a, b, sized(100, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0, l.r(k[2]).0), (200.0, 0.0, 100.0));
}

#[test]
fn order_sort_is_stable() {
    let s = |o: i32, w: i32| Style { order: o, ..sized(w, 10) };
    let (t, _, k) = build(flex(), vec![s(1, 10), s(0, 20), s(1, 30), s(0, 40)]);
    let l = t.layout800();
    assert_eq!((l.r(k[1]).0, l.r(k[3]).0, l.r(k[0]).0, l.r(k[2]).0), (0.0, 20.0, 60.0, 70.0));
}

#[test]
fn display_none_and_contents_children() {
    let mut t = T::root();
    let c = t.add(t.root, flex());
    let none = t.add(c, Style { display_box: DisplayBox::None, ..sized(100, 10) });
    let contents = t.add(c, Style { display_box: DisplayBox::Contents, ..Style::default() });
    let a = t.add(contents, sized(100, 10));
    let b = t.add(c, sized(100, 10));
    let l = t.layout800();
    assert!(!l.has(none));
    assert_eq!(l.r(a).0, 0.0);
    assert_eq!(l.r(b).0, 100.0);
}

#[test]
fn text_run_is_an_anonymous_item() {
    let mut t = T::root();
    let c = t.add(t.root, flex());
    let x = t.add_text(c, text(50, 120, 20));
    let l = t.layout800();
    assert_eq!(l.r(x), (0.0, 0.0, 120.0, 20.0));
    assert_eq!(l.r(c).3, 20.0);
}

#[test]
fn auto_height_is_the_tallest_item() {
    let (t, c, _) = build(Style { align_items: ai(SelfPosition::FlexStart), ..flex() }, vec![sized(10, 30), sized(10, 70)]);
    assert_eq!(t.layout800().r(c).3, 70.0);
}

#[test]
fn items_stretch_to_a_definite_height() {
    let (t, _, k) = build(Style { height: Size::px(200), ..flex() }, vec![sized(10, -1)]);
    assert_eq!(t.layout800().r(k[0]).3, 200.0);
}

#[test]
fn stretch_respects_max_height() {
    let (t, _, k) = build(Style { height: Size::px(200), ..flex() }, vec![Style { max_height: Size::px(50), ..sized(10, -1) }]);
    assert_eq!(t.layout800().r(k[0]).3, 50.0);
}

#[test]
fn stretch_respects_min_height() {
    let (t, _, k) = build(Style { height: Size::px(20), ..flex() }, vec![Style { min_height: Size::px(50), ..sized(10, -1) }]);
    assert_eq!(t.layout800().r(k[0]).3, 50.0);
}

#[test]
fn a_set_height_is_not_stretched() {
    let (t, _, k) = build(Style { height: Size::px(200), ..flex() }, vec![sized(10, 30)]);
    assert_eq!(t.layout800().r(k[0]), (0.0, 0.0, 10.0, 30.0));
}

#[test]
fn percent_heights_resolve_in_a_stretched_item() {
    // §9.8 3: a stretched item of a single-line container with a definite cross size is
    // definite, so its child's 50 % is 100.
    let mut t = T::root();
    let c = t.add(t.root, Style { height: Size::px(200), ..flex() });
    let item = t.add(c, sized(100, -1));
    let child = t.add(item, Style { height: Size::percent(50.0), ..Style::default() });
    assert_eq!(t.layout800().r(child).3, 100.0);
}

#[test]
fn container_border_and_padding_offset_the_items() {
    let c = Style { padding: pad(10), border_width: border(5), ..flex() };
    let (t, c, k) = build(c, vec![sized(100, 20)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (15.0, 15.0, 100.0, 20.0));
    assert_eq!(l.r(c), (0.0, 0.0, 800.0, 50.0));
}

#[test]
fn min_height_container_stretches_its_single_line() {
    // "If the flex container is single-line, then clamp the line's cross-size to be within
    // the container's computed min and max cross sizes."
    let (t, c, k) = build(Style { min_height: Size::px(100), ..flex() }, vec![sized(10, -1)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).3, 100.0);
    assert_eq!(l.r(c).3, 100.0);
}

#[test]
fn max_height_container_clamps_its_line() {
    let (t, c, k) = build(Style { max_height: Size::px(40), ..flex() }, vec![sized(10, 100), sized(10, -1)]);
    let l = t.layout800();
    assert_eq!(l.r(c).3, 40.0);
    assert_eq!(l.r(k[1]).3, 40.0);
}

#[test]
fn aspect_ratio_item_height_from_its_width() {
    let s = Style { aspect_ratio: AspectRatio::ratio(2.0), align_self: ai(SelfPosition::FlexStart), ..sized(100, -1) };
    let (t, _, k) = build(flex(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).3, 50.0);
}

#[test]
fn aspect_ratio_flex_base_size_from_a_definite_cross_size() {
    // §9.2 3.B: stretched in a single-line container 100 high, cross size definite (§9.8 3):
    // base = 100 x 2.
    let s = Style { aspect_ratio: AspectRatio::ratio(2.0), ..Style::default() };
    let (t, _, k) = build(Style { height: Size::px(100), ..flex() }, vec![s]);
    assert_eq!(t.layout800().r(k[0]), (0.0, 0.0, 200.0, 100.0));
}

#[test]
fn stretched_image_takes_its_width_from_the_line() {
    // Stretched in a single-line container 300 high: a definite cross size (§9.8 3), so the
    // flex base size comes through its 2:1 ratio (§9.2 3.B): 600 wide.
    let mut t = T::root();
    let c = t.add(t.root, Style { height: Size::px(300), ..flex() });
    let img = t.add_replaced(c, Style::default(), NaturalSize::px(200, 100));
    assert_eq!(t.layout800().r(img), (0.0, 0.0, 600.0, 300.0));
}

#[test]
fn image_does_not_shrink_below_its_min_content() {
    // Replaced: the content size suggestion is 200, no transferred suggestion (no definite
    // cross size): minimum 200 in a 100 wide container (Chrome: 200).
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(100), align_items: ai(SelfPosition::FlexStart), ..flex() });
    let img = t.add_replaced(c, Style::default(), NaturalSize::px(200, 100));
    assert_eq!(t.layout800().r(img), (0.0, 0.0, 200.0, 100.0));
}

#[test]
fn image_minimum_is_the_transferred_size_when_smaller() {
    // height 50 is a definite cross size: transferred size suggestion 100; replaced: the
    // smaller of 200 and 100.
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(60), ..flex() });
    let img = t.add_replaced(c, Style { height: Size::px(50), ..Style::default() }, NaturalSize::px(200, 100));
    assert_eq!(t.layout800().r(img), (0.0, 0.0, 100.0, 50.0));
}

#[test]
fn nested_flex_containers() {
    let mut t = T::root();
    let outer = t.add(t.root, flex());
    let a = t.add(outer, Style { display_inner: DisplayInner::Flex, ..fx(1.0, 1.0, 0) });
    let b = t.add(outer, fx(1.0, 1.0, 0));
    let a1 = t.add(a, fx(1.0, 1.0, 0));
    let a2 = t.add(a, Style { height: Size::px(40), ..fx(3.0, 1.0, 0) });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 400.0, 40.0));
    assert_eq!(l.r(b), (400.0, 0.0, 400.0, 40.0));
    assert_eq!(l.r(a1), (0.0, 0.0, 100.0, 40.0));
    assert_eq!(l.r(a2), (100.0, 0.0, 300.0, 40.0));
}

#[test]
fn laying_out_again_gives_the_same_result() {
    let (t, _, k) = build(flex(), vec![fx(1.0, 1.0, 0), fx(2.0, 1.0, 50)]);
    let first = t.layout800();
    let second = t.layout800();
    assert_eq!(first.r(k[0]), second.r(k[0]));
    assert_eq!(first.r(k[1]), second.r(k[1]));
}
