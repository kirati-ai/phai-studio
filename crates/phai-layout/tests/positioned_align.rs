//! Self-alignment of absolutely positioned boxes (css-position-3 §4.3 automatic sizes, §4.5
//! alignment in the inset-modified containing block; css-align-3 §6.1 values and safety).

mod common;
use common::*;

fn sa(position: SelfPosition) -> SelfAlignment {
    SelfAlignment::new(position)
}

/// A relatively positioned 400 x 300 containing block at the page's top.
fn cb(t: &mut T, wm: WritingMode) -> NodeId {
    t.add(t.root, Style { position: Position::Relative, writing_mode: wm, width: Size::px(400), height: Size::px(300), ..Style::default() })
}

fn inset(top: i32, right: i32, bottom: i32, left: i32) -> PhysicalSides<Inset> {
    PhysicalSides::new(Inset::px(top), Inset::px(right), Inset::px(bottom), Inset::px(left))
}

fn abs(js: SelfPosition, als: SelfPosition, w: Size, h: Size) -> Style {
    Style { position: Position::Absolute, inset: inset(10, 20, 30, 40), justify_self: sa(js), align_self: sa(als), width: w, height: h, ..Style::default() }
}

#[test]
fn normal_stretches_between_the_insets() {
    let mut t = T::root();
    let c = cb(&mut t, WritingMode::HORIZONTAL_TB);
    let x = t.add(c, abs(SelfPosition::Normal, SelfPosition::Auto, Size::Auto, Size::Auto));
    // The inset-modified containing block: x 40..380, y 10..270.
    assert_eq!(t.layout800().r(x), (40.0, 10.0, 340.0, 260.0));
}

#[test]
fn center_and_end_align_a_sized_box() {
    let mut t = T::root();
    let c = cb(&mut t, WritingMode::HORIZONTAL_TB);
    let x = t.add(c, abs(SelfPosition::Center, SelfPosition::End, Size::px(100), Size::px(60)));
    let y = t.add(c, abs(SelfPosition::FlexEnd, SelfPosition::Center, Size::px(100), Size::px(60)));
    let l = t.layout800();
    // Free space 240 across, 200 down.
    assert_eq!(l.r(x), (160.0, 210.0, 100.0, 60.0));
    assert_eq!(l.r(y), (280.0, 110.0, 100.0, 60.0));
}

#[test]
fn non_stretch_values_make_the_automatic_size_fit_content() {
    let mut t = T::root();
    let c = cb(&mut t, WritingMode::HORIZONTAL_TB);
    let x = t.add(c, abs(SelfPosition::Center, SelfPosition::Start, Size::Auto, Size::Auto));
    t.add_text(x, text(30, 120, 20));
    let l = t.layout800();
    // Fit-content 120 wide, centred in 340; its block size is its content's (20).
    assert_eq!(l.r(x), (40.0 + 110.0, 10.0, 120.0, 20.0));
}

#[test]
fn stretch_with_a_given_size_falls_back_to_start() {
    let mut t = T::root();
    let c = cb(&mut t, WritingMode::HORIZONTAL_TB);
    let x = t.add(c, abs(SelfPosition::Stretch, SelfPosition::Stretch, Size::px(50), Size::px(50)));
    assert_eq!(t.layout800().r(x), (40.0, 10.0, 50.0, 50.0));
}

#[test]
fn a_replaced_box_stretches_only_with_stretch() {
    let mut t = T::root();
    let c = cb(&mut t, WritingMode::HORIZONTAL_TB);
    let a = t.add_replaced(c, abs(SelfPosition::Normal, SelfPosition::Normal, Size::Auto, Size::Auto), NaturalSize::px(30, 20));
    let b = t.add_replaced(c, abs(SelfPosition::Stretch, SelfPosition::Stretch, Size::Auto, Size::Auto), NaturalSize::px(30, 20));
    let l = t.layout800();
    assert_eq!(l.r(a), (40.0, 10.0, 30.0, 20.0));
    assert_eq!(l.r(b), (40.0, 10.0, 340.0, 260.0));
}

#[test]
fn auto_margins_win_over_alignment() {
    let mut t = T::root();
    let c = cb(&mut t, WritingMode::HORIZONTAL_TB);
    let x = t.add(c, Style { margin: PhysicalSides::new(Margin::px(0), Margin::Auto, Margin::px(0), Margin::px(0)), ..abs(SelfPosition::Center, SelfPosition::Start, Size::px(100), Size::px(10)) });
    // margin-right auto takes the 240: the box stays at the left inset.
    assert_eq!(t.layout800().r(x), (40.0, 10.0, 100.0, 10.0));
}

#[test]
fn an_auto_inset_aligns_to_the_other_edge_whatever_the_alignment() {
    let mut t = T::root();
    let c = cb(&mut t, WritingMode::HORIZONTAL_TB);
    let x = t.add(c, Style { inset: PhysicalSides::new(Inset::px(10), Inset::px(20), Inset::Auto, Inset::Auto), ..abs(SelfPosition::Center, SelfPosition::End, Size::px(100), Size::px(10)) });
    // right: 20 (the stronger inset) puts it at 380 - 100; top: 10.
    assert_eq!(t.layout800().r(x), (280.0, 10.0, 100.0, 10.0));
}

#[test]
fn overflow_stays_at_the_start_unless_unsafe() {
    let mut t = T::root();
    let c = cb(&mut t, WritingMode::HORIZONTAL_TB);
    let x = t.add(c, abs(SelfPosition::Center, SelfPosition::Start, Size::px(440), Size::px(10)));
    let y = t.add(c, Style { justify_self: SelfAlignment { position: SelfPosition::Center, safety: AlignSafety::Unsafe }, ..abs(SelfPosition::Center, SelfPosition::Start, Size::px(440), Size::px(10)) });
    let l = t.layout800();
    assert_eq!(l.r(x).0, 40.0);
    assert_eq!(l.r(y).0, 40.0 - 50.0);
}

#[test]
fn left_right_and_self_values_in_rtl() {
    let mut t = T::root();
    let c = cb(&mut t, RTL);
    let l_ = t.add(c, abs(SelfPosition::Left, SelfPosition::Start, Size::px(100), Size::px(10)));
    let r_ = t.add(c, abs(SelfPosition::Right, SelfPosition::Start, Size::px(100), Size::px(10)));
    let st = t.add(c, abs(SelfPosition::Start, SelfPosition::Start, Size::px(100), Size::px(10)));
    // An ltr box in the rtl containing block: its self-start is the left.
    let ss = t.add(c, Style { writing_mode: WritingMode::HORIZONTAL_TB, ..abs(SelfPosition::SelfStart, SelfPosition::Start, Size::px(100), Size::px(10)) });
    let l = t.layout800();
    assert_eq!(l.r(l_).0, 40.0);
    assert_eq!(l.r(r_).0, 280.0);
    assert_eq!(l.r(st).0, 280.0);
    assert_eq!(l.r(ss).0, 40.0);
}

#[test]
fn vertical_rl_justify_self_aligns_along_y() {
    let mut t = T::root();
    let c = cb(&mut t, VRL);
    let x = t.add(c, Style { writing_mode: VRL, ..abs(SelfPosition::End, SelfPosition::End, Size::px(100), Size::px(60)) });
    let l = t.layout800();
    // Inline axis is y (10..270): end at 270 - 60. Block axis runs right to left from 380: end is
    // the left inset, 40.
    assert_eq!(l.r(x), (40.0, 210.0, 100.0, 60.0));
}
