//! Multi-line flex containers: collecting lines (§9.3 step 5), line cross sizes (§9.4 step
//! 8), `align-content` (§8.4, §9.4 step 9, §9.6 step 16), `wrap-reverse` and gaps between
//! lines.

mod common;
mod flex_util;
use common::*;
use flex_util::*;

fn wrap(w: i32, h: i32) -> Style {
    Style {
        flex_wrap: FlexWrap::Wrap,
        width: Size::px(w),
        height: if h < 0 { Size::Auto } else { Size::px(h) },
        ..flex()
    }
}

fn boxes(n: usize, w: i32, h: i32) -> Vec<Style> {
    (0..n).map(|_| sized(w, h)).collect()
}

#[test]
fn items_wrap_onto_new_lines() {
    let (t, c, k) = build(wrap(300, -1), boxes(5, 100, 20));
    let l = t.layout800();
    let pos: Vec<(f64, f64)> = k.iter().map(|&i| (l.r(i).0, l.r(i).1)).collect();
    assert_eq!(pos, vec![(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (0.0, 20.0), (100.0, 20.0)]);
    assert_eq!(l.r(c).3, 40.0);
}

#[test]
fn an_item_too_wide_takes_a_line_alone() {
    let (t, _, k) = build(wrap(300, -1), vec![sized(100, 20), sized(400, 20), sized(100, 20)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[1]).1, l.r(k[2]).1), (0.0, 20.0, 40.0));
}

#[test]
fn gaps_count_when_lines_are_collected() {
    let c = Style { column_gap: LengthPercentage::px(10), row_gap: LengthPercentage::px(5), ..wrap(320, -1) };
    let (t, c, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!(l.r(k[2]).0, 220.0);
    assert_eq!((l.r(k[3]).0, l.r(k[3]).1), (0.0, 25.0));
    assert_eq!(l.r(c).3, 45.0);
}

#[test]
fn a_gap_that_does_not_fit_breaks_the_line() {
    let c = Style { column_gap: LengthPercentage::px(11), ..wrap(320, -1) };
    let (t, _, k) = build(c, boxes(3, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[2]).0, l.r(k[2]).1), (0.0, 20.0));
}

#[test]
fn line_cross_size_is_its_tallest_item() {
    let s = |h: i32| Style { align_self: ai(SelfPosition::FlexStart), ..sized(100, h) };
    let (t, _, k) = build(wrap(200, -1), vec![s(10), s(30), s(20)]);
    assert_eq!(t.layout800().r(k[2]).1, 30.0);
}

#[test]
fn grow_works_per_line() {
    let g = |b: i32| Style { height: Size::px(10), ..fx(1.0, 1.0, b) };
    let (t, _, k) = build(wrap(300, -1), vec![g(100), g(100), g(250)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 150.0);
    assert_eq!(l.r(k[1]).2, 150.0);
    assert_eq!(l.r(k[2]), (0.0, 10.0, 300.0, 10.0));
}

#[test]
fn wrap_reverse_stacks_lines_upward() {
    let (t, c, k) = build(Style { flex_wrap: FlexWrap::WrapReverse, ..wrap(300, -1) }, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!(l.r(c).3, 40.0);
    assert_eq!(l.r(k[0]).1, 20.0);
    assert_eq!(l.r(k[3]).1, 0.0);
}

#[test]
fn align_content_center() {
    let c = Style { align_content: jc(ContentPosition::Center), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (80.0, 100.0));
}

#[test]
fn align_content_flex_end() {
    let c = Style { align_content: jc(ContentPosition::FlexEnd), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (160.0, 180.0));
}

#[test]
fn align_content_space_between() {
    let c = Style { align_content: jc(ContentPosition::SpaceBetween), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (0.0, 180.0));
}

#[test]
fn align_content_space_around() {
    let c = Style { align_content: jc(ContentPosition::SpaceAround), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (40.0, 140.0));
}

#[test]
fn align_content_space_evenly() {
    let c = Style { align_content: jc(ContentPosition::SpaceEvenly), ..wrap(300, 190) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (50.0, 120.0));
}

#[test]
fn align_content_normal_stretches_lines() {
    // Two lines of cross size 0 share the 200: 100 each; the items stretch with them.
    let (t, _, k) = build(wrap(300, 200), boxes(4, 100, -1));
    let l = t.layout800();
    assert_eq!(l.r(k[0]).3, 100.0);
    assert_eq!((l.r(k[3]).1, l.r(k[3]).3), (100.0, 100.0));
}

#[test]
fn align_content_stretch_adds_to_unequal_lines() {
    let s = |h: i32| sized(100, h);
    let c = Style { align_content: jc(ContentPosition::Stretch), align_items: ai(SelfPosition::FlexStart), ..wrap(300, 100) };
    let (t, _, k) = build(c, vec![s(20), s(20), s(20), s(40)]);
    let l = t.layout800();
    // 100 - 60 = 40 shared: lines of 40 and 60.
    assert_eq!(l.r(k[3]).1, 40.0);
}

#[test]
fn wrap_reverse_with_align_content_flex_start_packs_at_the_bottom() {
    let c = Style { flex_wrap: FlexWrap::WrapReverse, align_content: jc(ContentPosition::FlexStart), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (180.0, 160.0));
}

#[test]
fn wrap_reverse_with_align_content_start_packs_at_the_top() {
    // start is the container's own block-start, whatever the cross-start is.
    let c = Style { flex_wrap: FlexWrap::WrapReverse, align_content: jc(ContentPosition::Start), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (20.0, 0.0));
}

#[test]
fn wrap_reverse_with_align_content_center() {
    let c = Style { flex_wrap: FlexWrap::WrapReverse, align_content: jc(ContentPosition::Center), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (100.0, 80.0));
}

#[test]
fn wrap_reverse_with_align_content_space_between() {
    let c = Style { flex_wrap: FlexWrap::WrapReverse, align_content: jc(ContentPosition::SpaceBetween), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (180.0, 0.0));
}

#[test]
fn align_content_center_overflows_both_ways() {
    let c = Style { align_content: jc(ContentPosition::Center), ..wrap(300, 30) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (-5.0, 15.0));
}

#[test]
fn safe_align_content_center_falls_back_to_start() {
    let c = Style {
        align_content: ContentAlignment { position: ContentPosition::Center, safety: AlignSafety::Safe },
        ..wrap(300, 30)
    };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (0.0, 20.0));
}

#[test]
fn space_between_with_negative_free_space_is_flex_start() {
    let c = Style { align_content: jc(ContentPosition::SpaceBetween), ..wrap(300, 30) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    assert_eq!(t.layout800().r(k[3]).1, 20.0);
}

#[test]
fn single_line_ignores_align_content() {
    let c = Style { align_content: jc(ContentPosition::Center), align_items: ai(SelfPosition::FlexStart), height: Size::px(200), ..flex() };
    let (t, _, k) = build(c, vec![sized(100, 20)]);
    assert_eq!(t.layout800().r(k[0]).1, 0.0);
}

#[test]
fn row_gap_between_lines_with_align_content() {
    let c = Style { row_gap: LengthPercentage::px(10), align_content: jc(ContentPosition::FlexEnd), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[3]).1), (150.0, 180.0));
}

#[test]
fn row_gap_percentage_of_a_definite_height() {
    let c = Style { row_gap: LengthPercentage::percent(10.0), align_content: jc(ContentPosition::FlexStart), ..wrap(300, 200) };
    let (t, _, k) = build(c, boxes(4, 100, 20));
    assert_eq!(t.layout800().r(k[3]).1, 40.0);
}

#[test]
fn column_wrap_in_a_definite_height() {
    // 100 high: two 40-high items per column; lines of cross 50 stretched to 150 each
    // (align-content normal in a 300 wide container).
    let c = Style { flex_direction: FlexDirection::Column, ..wrap(300, 100) };
    let (t, _, k) = build(c, boxes(3, 50, 40));
    let l = t.layout800();
    assert_eq!((l.r(k[1]).0, l.r(k[1]).1), (0.0, 40.0));
    assert_eq!((l.r(k[2]).0, l.r(k[2]).1), (150.0, 0.0));
}

#[test]
fn column_wrap_breaks_at_max_height() {
    let c = Style { flex_direction: FlexDirection::Column, max_height: Size::px(100), align_content: jc(ContentPosition::FlexStart), ..wrap(300, -1) };
    let (t, c, k) = build(c, boxes(3, 50, 40));
    let l = t.layout800();
    assert_eq!(l.r(c).3, 80.0);
    assert_eq!((l.r(k[2]).0, l.r(k[2]).1), (50.0, 0.0));
}

#[test]
fn min_height_gives_lines_room_to_stretch() {
    let c = Style { min_height: Size::px(100), ..wrap(300, -1) };
    let (t, c, k) = build(c, boxes(4, 100, -1));
    let l = t.layout800();
    assert_eq!(l.r(c).3, 100.0);
    assert_eq!(l.r(k[3]).1, 50.0);
}

#[test]
fn visibility_collapse_leaves_a_strut() {
    // The collapsed item's line was 50 high; on the second round it is gone from the line,
    // which keeps its 50 (§4.4, §9.4 step 10).
    let c = Style { align_items: ai(SelfPosition::Stretch), ..flex() };
    let a = Style { visibility: Visibility::Collapse, ..sized(100, 50) };
    let (t, c, k) = build(c, vec![a, sized(100, -1)]);
    let l = t.layout800();
    assert!(!l.has(k[0]));
    assert_eq!(l.r(k[1]), (0.0, 0.0, 100.0, 50.0));
    assert_eq!(l.r(c).3, 50.0);
}

#[test]
fn visibility_collapse_rewraps_lines() {
    // 250 wide: with the 100-wide item collapsed the other two fit on one line.
    let a = Style { visibility: Visibility::Collapse, ..sized(100, 30) };
    let (t, _, k) = build(wrap(250, -1), vec![sized(100, 10), a, sized(100, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[2]).0, l.r(k[2]).1), (100.0, 0.0));
    // The line holds the strut of the first round's first line (30).
    assert_eq!(l.r(k[0]).3, 10.0);
}
