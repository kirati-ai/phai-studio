//! Alignment in flex containers: `justify-content` (§8.2), auto margins in the cross axis
//! (§8.1), `align-items`/`align-self` incl. baselines (§8.3), the container's baselines
//! (§8.5) and the static position of absolutely positioned children (§4.1).

mod common;
mod flex_util;
use common::*;
use flex_util::*;

fn justify(p: ContentPosition) -> Style {
    Style { justify_content: jc(p), ..flex() }
}

fn two() -> Vec<Style> {
    vec![sized(100, 10), sized(100, 10)]
}

fn xs(c: ContentPosition) -> (f64, f64) {
    let (t, _, k) = build(justify(c), two());
    let l = t.layout800();
    (l.r(k[0]).0, l.r(k[1]).0)
}

#[test]
fn justify_flex_end() {
    assert_eq!(xs(ContentPosition::FlexEnd), (600.0, 700.0));
}

#[test]
fn justify_center() {
    assert_eq!(xs(ContentPosition::Center), (300.0, 400.0));
}

#[test]
fn justify_space_between() {
    assert_eq!(xs(ContentPosition::SpaceBetween), (0.0, 700.0));
}

#[test]
fn justify_space_around() {
    assert_eq!(xs(ContentPosition::SpaceAround), (150.0, 550.0));
}

#[test]
fn justify_space_evenly() {
    assert_eq!(xs(ContentPosition::SpaceEvenly), (200.0, 500.0));
}

#[test]
fn justify_normal_and_stretch_are_flex_start() {
    assert_eq!(xs(ContentPosition::Normal), (0.0, 100.0));
    assert_eq!(xs(ContentPosition::Stretch), (0.0, 100.0));
}

#[test]
fn space_between_with_one_item_is_flex_start() {
    let (t, _, k) = build(justify(ContentPosition::SpaceBetween), vec![sized(100, 10)]);
    assert_eq!(t.layout800().r(k[0]).0, 0.0);
}

#[test]
fn space_around_with_one_item_is_center() {
    let (t, _, k) = build(justify(ContentPosition::SpaceAround), vec![sized(100, 10)]);
    assert_eq!(t.layout800().r(k[0]).0, 350.0);
}

#[test]
fn center_overflows_equally() {
    let c = Style { width: Size::px(100), ..justify(ContentPosition::Center) };
    let s = Style { flex_shrink: 0.0, ..sized(100, 10) };
    let (t, _, k) = build(c, vec![s.clone(), s]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (-50.0, 50.0));
}

#[test]
fn safe_center_overflow_is_start() {
    let c = Style {
        width: Size::px(100),
        justify_content: ContentAlignment { position: ContentPosition::Center, safety: AlignSafety::Safe },
        ..flex()
    };
    let s = Style { flex_shrink: 0.0, ..sized(100, 10) };
    let (t, _, k) = build(c, vec![s.clone(), s]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (0.0, 100.0));
}

#[test]
fn row_reverse_flex_start_and_start_differ() {
    let c = |p| Style { justify_content: jc(p), ..flex_dir(FlexDirection::RowReverse) };
    let (t, _, k) = build(c(ContentPosition::FlexStart), two());
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (700.0, 600.0));
    let (t, _, k) = build(c(ContentPosition::Start), two());
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (100.0, 0.0));
    let (t, _, k) = build(c(ContentPosition::End), two());
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (700.0, 600.0));
}

#[test]
fn justify_left_and_right_in_rtl() {
    let c = |p| Style { justify_content: jc(p), writing_mode: RTL, ..flex() };
    let (t, _, k) = build(c(ContentPosition::Left), two());
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (100.0, 0.0));
    let (t, _, k) = build(c(ContentPosition::Right), two());
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (700.0, 600.0));
}

#[test]
fn justify_left_in_a_column_is_start() {
    let c = Style { justify_content: jc(ContentPosition::Left), height: Size::px(100), ..flex_dir(FlexDirection::Column) };
    let (t, _, k) = build(c, vec![sized(10, 20)]);
    assert_eq!(t.layout800().r(k[0]).1, 0.0);
}

fn ys(p: SelfPosition) -> f64 {
    let c = Style { height: Size::px(100), align_items: ai(p), ..flex() };
    let (t, _, k) = build(c, vec![sized(10, 20)]);
    t.layout800().r(k[0]).1
}

#[test]
fn align_items_positions() {
    assert_eq!(ys(SelfPosition::FlexStart), 0.0);
    assert_eq!(ys(SelfPosition::FlexEnd), 80.0);
    assert_eq!(ys(SelfPosition::Center), 40.0);
    assert_eq!(ys(SelfPosition::Start), 0.0);
    assert_eq!(ys(SelfPosition::End), 80.0);
    assert_eq!(ys(SelfPosition::SelfEnd), 80.0);
    // stretch cannot apply with a set height: it sits at cross-start.
    assert_eq!(ys(SelfPosition::Stretch), 0.0);
}

#[test]
fn align_self_overrides_align_items() {
    let c = Style { height: Size::px(100), align_items: ai(SelfPosition::FlexEnd), ..flex() };
    let (t, _, k) = build(c, vec![sized(10, 20), Style { align_self: ai(SelfPosition::Center), ..sized(10, 20) }]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[1]).1), (80.0, 40.0));
}

#[test]
fn center_in_a_short_line_overflows_both_ways_and_safe_does_not() {
    let c = Style { height: Size::px(10), ..flex() };
    let a = Style { align_self: ai(SelfPosition::Center), ..sized(10, 30) };
    let b = Style { align_self: SelfAlignment { position: SelfPosition::Center, safety: AlignSafety::Safe }, ..sized(10, 30) };
    let (t, _, k) = build(c, vec![a, b]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[1]).1), (-10.0, 0.0));
}

#[test]
fn wrap_reverse_flips_flex_start_but_not_start() {
    let c = Style { height: Size::px(100), flex_wrap: FlexWrap::WrapReverse, ..flex() };
    let s = |p| Style { align_self: ai(p), ..sized(10, 20) };
    let (t, _, k) = build(c, vec![s(SelfPosition::FlexStart), s(SelfPosition::Start), s(SelfPosition::End), s(SelfPosition::FlexEnd)]);
    let l = t.layout800();
    // One line, stretched to 100 by align-content normal.
    assert_eq!((l.r(k[0]).1, l.r(k[1]).1, l.r(k[2]).1, l.r(k[3]).1), (80.0, 0.0, 80.0, 0.0));
}

#[test]
fn self_start_uses_the_items_own_direction() {
    // Column: the cross axis is the inline axis; an rtl item's self-start is the right.
    let c = flex_dir(FlexDirection::Column);
    let a = Style { align_self: ai(SelfPosition::SelfStart), writing_mode: RTL, ..sized(100, 10) };
    let b = Style { align_self: ai(SelfPosition::SelfEnd), writing_mode: RTL, ..sized(100, 10) };
    let (t, _, k) = build(c, vec![a, b]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (700.0, 0.0));
}

#[test]
fn baseline_aligns_text_items() {
    // Baselines 16 and 32: the second is flush at the top, the first 16 lower; the line is
    // 32 + max(4, 8) = 40 (§9.4 step 8).
    let c = Style { align_items: ai(SelfPosition::Baseline), ..flex() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let a = t.add_text(c, text_b(10, 50, 20, 16));
    let b = t.add_text(c, text_b(10, 50, 40, 32));
    let l = t.layout800();
    assert_eq!((l.r(a).1, l.r(b).1), (16.0, 0.0));
    assert_eq!(l.r(c).3, 40.0);
}

#[test]
fn baseline_counts_margins() {
    let c = Style { align_items: ai(SelfPosition::Baseline), ..flex() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let a = add_text_item(&mut t, c, Style { margin: mv(10, 0), ..Style::default() }, text_b(10, 50, 20, 16));
    let b = add_text_item(&mut t, c, Style::default(), text_b(10, 50, 40, 32));
    let l = t.layout800();
    assert_eq!((l.r(a).1, l.r(b).1), (16.0, 0.0));
}

#[test]
fn last_baseline_aligns_at_the_bottom() {
    // Descents 4 and 8 in a 100 high line: the second is flush at the bottom (60), the first
    // ends 4 above it.
    let c = Style { height: Size::px(100), align_items: ai(SelfPosition::LastBaseline), ..flex() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let a = t.add_text(c, text_b(10, 50, 20, 16));
    let b = t.add_text(c, text_b(10, 50, 40, 32));
    let l = t.layout800();
    assert_eq!((l.r(a).1, l.r(b).1), (76.0, 60.0));
}

#[test]
fn an_item_without_a_baseline_synthesizes_one_from_its_border_box() {
    let c = Style { align_items: ai(SelfPosition::Baseline), ..flex() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let empty = t.add(c, sized(10, 30));
    let b = t.add_text(c, text_b(10, 50, 40, 32));
    let l = t.layout800();
    assert_eq!((l.r(empty).1, l.r(b).1), (2.0, 0.0));
}

#[test]
fn baseline_in_a_column_falls_back_to_self_start() {
    let c = Style { align_items: ai(SelfPosition::Baseline), ..flex_dir(FlexDirection::Column) };
    let (t, _, k) = build(c, vec![sized(100, 10)]);
    assert_eq!(t.layout800().r(k[0]).0, 0.0);
}

#[test]
fn last_baseline_in_a_column_falls_back_to_self_end() {
    let c = Style { align_items: ai(SelfPosition::LastBaseline), ..flex_dir(FlexDirection::Column) };
    let (t, _, k) = build(c, vec![sized(100, 10)]);
    assert_eq!(t.layout800().r(k[0]).0, 700.0);
}

#[test]
fn container_first_baseline_from_its_first_item() {
    // §8.5 3: the first item with a baseline; padding 10 moves it to 26 from the border box.
    let c = Style { padding: pad(10), align_items: ai(SelfPosition::FlexStart), ..flex() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    t.add_text(c, text_b(10, 50, 20, 16));
    t.add_text(c, text_b(10, 50, 40, 30));
    let l = t.layout800();
    let f = &l.doc.root.fragment.children[0].fragment;
    assert_eq!(f.first_baseline, Some(px(26)));
    assert_eq!(f.last_baseline, Some(px(40)));
}

#[test]
fn container_baseline_from_its_baseline_group() {
    // §8.5 1: the shared baseline of the items aligned by baseline.
    let c = Style { align_items: ai(SelfPosition::FlexStart), ..flex() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    t.add_text(c, text_b(10, 50, 20, 16));
    let b = add_text_item(&mut t, c, Style { align_self: ai(SelfPosition::Baseline), margin: mv(5, 0), ..Style::default() }, text_b(10, 50, 40, 30));
    let l = t.layout800();
    assert_eq!(l.r(b).1, 5.0);
    assert_eq!(l.doc.root.fragment.children[0].fragment.first_baseline, Some(px(35)));
}

#[test]
fn column_container_baselines_from_first_and_last_items() {
    let mut t = T::root();
    let c = t.add(t.root, flex_dir(FlexDirection::Column));
    t.add_text(c, text_b(10, 50, 20, 16));
    t.add_text(c, text_b(10, 50, 30, 24));
    let l = t.layout800();
    let f = &l.doc.root.fragment.children[0].fragment;
    assert_eq!(f.first_baseline, Some(px(16)));
    assert_eq!(f.last_baseline, Some(px(44)));
}

#[test]
fn empty_container_has_no_baseline() {
    let mut t = T::root();
    t.add(t.root, flex());
    let l = t.layout800();
    assert_eq!(l.doc.root.fragment.children[0].fragment.first_baseline, None);
}

#[test]
fn cross_auto_margins_push_and_center() {
    let c = Style { height: Size::px(100), ..flex() };
    let a = Style { margin: PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::px(0), Margin::px(0)), ..sized(10, 20) };
    let b = Style { margin: PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::Auto, Margin::px(0)), ..sized(10, 20) };
    let (t, _, k) = build(c, vec![a, b]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[1]).1), (80.0, 40.0));
}

#[test]
fn cross_auto_margin_that_overflows_is_zero_at_the_start() {
    let c = Style { height: Size::px(100), ..flex() };
    let a = Style { margin: PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::Auto, Margin::px(0)), ..sized(10, 150) };
    let (t, _, k) = build(c, vec![a]);
    assert_eq!(t.layout800().r(k[0]).1, 0.0);
}

#[test]
fn cross_auto_margins_stop_stretching() {
    let c = Style { height: Size::px(100), ..flex() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let a = add_text_item(&mut t, c, Style { margin: PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::Auto, Margin::px(0)), ..Style::default() }, text(10, 50, 20));
    let l = t.layout800();
    assert_eq!((l.r(a).1, l.r(a).3), (40.0, 20.0));
}

#[test]
fn abspos_child_static_position_follows_justify_and_align() {
    let c = Style { height: Size::px(200), justify_content: jc(ContentPosition::Center), align_items: ai(SelfPosition::Center), ..flex() };
    let a = Style { position: Position::Absolute, ..sized(100, 50) };
    let (t, c, k) = build(c, vec![a, sized(10, 10)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (350.0, 75.0, 100.0, 50.0));
    // The container is not positioned: the box goes up to the document's containing block.
    assert!(!l.child_of(t.root, k[0]).in_flow);
    assert!(l.child_of(c, k[1]).in_flow);
    // The positioned child is not an item: the other one is alone and centered.
    assert_eq!(l.r(k[1]).0, 395.0);
}

#[test]
fn abspos_child_in_row_reverse_starts_at_the_right() {
    let a = Style { position: Position::Absolute, ..sized(100, 50) };
    let (t, _, k) = build(flex_dir(FlexDirection::RowReverse), vec![a]);
    assert_eq!(t.layout800().r(k[0]).0, 700.0);
}

#[test]
fn abspos_child_space_between_is_flex_start_and_stretch_is_start() {
    let c = Style { height: Size::px(100), justify_content: jc(ContentPosition::SpaceBetween), ..flex() };
    let a = Style { position: Position::Absolute, ..sized(100, 50) };
    let (t, _, k) = build(c, vec![a]);
    assert_eq!(t.layout800().r(k[0]), (0.0, 0.0, 100.0, 50.0));
}
