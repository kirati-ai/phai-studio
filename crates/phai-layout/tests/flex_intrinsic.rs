//! Intrinsic sizes of flex containers (css-flexbox-1 §9.9, the Web-compatible algorithm) and
//! of their items (§9.9.3), seen through shrink-to-fit `inline-flex` containers.

mod common;
mod flex_util;
use common::*;
use flex_util::*;

fn inline_flex() -> Style {
    Style { display_outer: DisplayOuter::Inline, ..flex() }
}

/// A shrink-to-fit container in a parent `w` wide.
fn in_parent(w: i32, c: Style) -> (T, NodeId) {
    let mut t = T::root();
    let p = t.add(t.root, sized(w, -1));
    let c = t.add(p, c);
    (t, c)
}

#[test]
fn row_max_content_is_the_sum_of_items() {
    let (t, c, _) = build(inline_flex(), vec![sized(100, 10), sized(50, 10)]);
    assert_eq!(t.layout800().r(c).2, 150.0);
}

#[test]
fn row_max_content_of_text_items() {
    let (mut t, c) = in_parent(800, inline_flex());
    t.add_text(c, text(30, 100, 20));
    t.add_text(c, text(40, 60, 20));
    assert_eq!(t.layout800().r(c).2, 160.0);
}

#[test]
fn row_max_content_includes_margins_and_gaps() {
    let c = Style { column_gap: LengthPercentage::px(7), ..inline_flex() };
    let (t, c, _) = build(c, vec![Style { margin: m4(0, 5, 0, 5), ..sized(100, 10) }, sized(50, 10)]);
    assert_eq!(t.layout800().r(c).2, 167.0);
}

#[test]
fn multi_line_min_content_is_the_largest_item() {
    let c = Style { flex_wrap: FlexWrap::Wrap, ..inline_flex() };
    let (mut t, c) = in_parent(50, c);
    t.add_text(c, text(30, 100, 20));
    t.add_text(c, text(40, 60, 20));
    // fit-content: min(160, max(40, 50)) = 50.
    assert_eq!(t.layout800().r(c).2, 50.0);
}

#[test]
fn single_line_min_content_is_the_sum() {
    let (mut t, c) = in_parent(50, inline_flex());
    t.add_text(c, text(30, 100, 20));
    t.add_text(c, text(40, 60, 20));
    assert_eq!(t.layout800().r(c).2, 70.0);
}

#[test]
fn column_max_content_is_the_widest_item() {
    let (mut t, c) = in_parent(800, Style { flex_direction: FlexDirection::Column, ..inline_flex() });
    t.add_text(c, text(30, 100, 20));
    t.add_text(c, text(40, 60, 20));
    assert_eq!(t.layout800().r(c).2, 100.0);
}

#[test]
fn column_min_content_is_the_widest_min() {
    let (mut t, c) = in_parent(10, Style { flex_direction: FlexDirection::Column, ..inline_flex() });
    t.add_text(c, text(30, 100, 20));
    t.add_text(c, text(40, 60, 20));
    assert_eq!(t.layout800().r(c).2, 40.0);
}

#[test]
fn multi_line_column_max_content_sums_its_lines() {
    let c = Style { flex_direction: FlexDirection::Column, flex_wrap: FlexWrap::Wrap, height: Size::px(100), ..inline_flex() };
    let (t, c, k) = build(c, vec![sized(50, 40), sized(50, 40), sized(50, 40)]);
    let l = t.layout800();
    assert_eq!(l.r(c).2, 100.0);
    assert_eq!(l.r(k[2]).0, 50.0);
}

#[test]
fn contribution_capped_by_base_when_not_growable() {
    let (mut t, c) = in_parent(800, inline_flex());
    let item = t.add(c, fx(0.0, 1.0, 50));
    t.add_text(item, text(30, 100, 20));
    assert_eq!(t.layout800().r(c).2, 50.0);
}

#[test]
fn contribution_floored_by_base_when_not_shrinkable() {
    let (mut t, c) = in_parent(800, inline_flex());
    let item = t.add(c, fx(0.0, 0.0, 200));
    t.add_text(item, text(30, 100, 20));
    assert_eq!(t.layout800().r(c).2, 200.0);
}

#[test]
fn contribution_clamped_by_max_width() {
    let (mut t, c) = in_parent(800, inline_flex());
    let item = t.add(c, Style { max_width: Size::px(70), ..Style::default() });
    t.add_text(item, text(30, 100, 20));
    assert_eq!(t.layout800().r(c).2, 70.0);
}

#[test]
fn collapsed_items_do_not_count_in_the_main_size() {
    let (t, c, _) = build(inline_flex(), vec![sized(100, 10), Style { visibility: Visibility::Collapse, ..sized(50, 10) }]);
    assert_eq!(t.layout800().r(c).2, 100.0);
}

#[test]
fn intrinsic_sizes_seen_by_block_layout() {
    let mut t = T::root();
    let c = t.add(t.root, flex());
    t.add_text(c, text(30, 100, 20));
    t.add_text(c, text(40, 60, 20));
    let s = intrinsic_content_sizes(&t.tree, c);
    assert_eq!(s, IntrinsicSizes::new(px(70), px(160)));
}
