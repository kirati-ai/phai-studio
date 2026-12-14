//! Collapsing margins: CSS 2.2 §8.3.1. Every case here is in the root, which establishes the
//! block formatting context and whose own margins do not collapse with its children's.

mod common;
use common::*;

fn boxed(h: i32, top: i32, bottom: i32) -> Style {
    Style { height: Size::px(h), margin: mv(top, bottom), ..Style::default() }
}

#[test]
fn adjoining_siblings_take_the_larger() {
    let mut t = T::root();
    let a = t.add(t.root, boxed(10, 0, 20));
    let b = t.add(t.root, boxed(10, 30, 0));
    let l = t.layout800();
    assert_eq!(l.r(a).1, 0.0);
    assert_eq!(l.r(b).1, 40.0); // 10 + max(20, 30)
    assert_eq!(l.r(t.root).3, 50.0);
}

#[test]
fn positive_and_negative_add() {
    // "the most negative is deducted from the maximum of the positive": 20 - 5.
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 20));
    let b = t.add(t.root, boxed(10, -5, 0));
    assert_eq!(t.layout800().r(b).1, 25.0);
}

#[test]
fn all_negative_take_the_most_negative() {
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, -10));
    let b = t.add(t.root, boxed(10, -20, 0));
    assert_eq!(t.layout800().r(b).1, -10.0);
}

#[test]
fn many_margins_in_one_chain() {
    // 30, -10, 20, -15 all adjoining (through an empty box): 30 - 15 = 15.
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 30));
    t.add(t.root, Style { margin: mv(-10, 20), ..Style::default() });
    let b = t.add(t.root, boxed(10, -15, 0));
    assert_eq!(t.layout800().r(b).1, 25.0);
}

#[test]
fn first_child_margin_collapses_with_parent() {
    // Parent with no border or padding: its top margin and its first child's collapse, and
    // the child's border box is at the parent's top.
    let mut t = T::root();
    let p = t.add(t.root, Style { margin: mv(10, 0), ..Style::default() });
    let c = t.add(p, boxed(20, 30, 0));
    let l = t.layout800();
    assert_eq!(l.r(p), (0.0, 30.0, 800.0, 20.0));
    assert_eq!(l.r(c).1, 30.0);
}

#[test]
fn parent_border_top_separates_margins() {
    let mut t = T::root();
    let p = t.add(t.root, Style { margin: mv(10, 0), border_width: PhysicalSides::new(px(1), px(0), px(0), px(0)), ..Style::default() });
    let c = t.add(p, boxed(20, 30, 0));
    let l = t.layout800();
    assert_eq!(l.r(p), (0.0, 10.0, 800.0, 51.0));
    assert_eq!(l.r(c).1, 41.0);
}

#[test]
fn parent_padding_top_separates_margins() {
    let mut t = T::root();
    let p = t.add(t.root, Style { padding: PhysicalSides::new(LengthPercentage::px(5), LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO), ..Style::default() });
    let c = t.add(p, boxed(20, 30, 0));
    let l = t.layout800();
    assert_eq!(l.r(p).1, 0.0);
    assert_eq!(l.r(c).1, 35.0);
}

#[test]
fn nested_first_children_all_collapse() {
    let mut t = T::root();
    let a = t.add(t.root, Style { margin: mv(10, 0), ..Style::default() });
    let b = t.add(a, Style { margin: mv(20, 0), ..Style::default() });
    let c = t.add(b, boxed(5, 30, 0));
    let l = t.layout800();
    assert_eq!(l.r(a).1, 30.0);
    assert_eq!(l.r(b).1, 30.0);
    assert_eq!(l.r(c).1, 30.0);
}

#[test]
fn last_child_margin_collapses_through_auto_height_parent() {
    let mut t = T::root();
    let p = t.add(t.root, Style::default());
    t.add(p, boxed(50, 0, 40));
    let next = t.add(t.root, boxed(10, 0, 0));
    let l = t.layout800();
    assert_eq!(l.r(p).3, 50.0);
    assert_eq!(l.r(next).1, 90.0);
}

#[test]
fn fixed_height_parent_keeps_last_margin_inside() {
    // Only a parent with auto height collapses with its last child's bottom margin.
    let mut t = T::root();
    let p = t.add(t.root, Style { height: Size::px(100), ..Style::default() });
    t.add(p, boxed(50, 0, 40));
    let next = t.add(t.root, boxed(10, 0, 0));
    assert_eq!(t.layout800().r(next).1, 100.0);
}

#[test]
fn min_height_that_changes_the_height_keeps_margins_apart() {
    let mut t = T::root();
    let p = t.add(t.root, Style { min_height: Size::px(100), ..Style::default() });
    t.add(p, boxed(50, 0, 40));
    let next = t.add(t.root, boxed(10, 0, 0));
    assert_eq!(t.layout800().r(next).1, 100.0);
}

#[test]
fn min_height_that_does_not_change_the_height_lets_margins_collapse() {
    let mut t = T::root();
    let p = t.add(t.root, Style { min_height: Size::px(20), ..Style::default() });
    t.add(p, boxed(50, 0, 40));
    let next = t.add(t.root, boxed(10, 0, 0));
    assert_eq!(t.layout800().r(next).1, 90.0);
}

#[test]
fn bottom_padding_keeps_last_margin_inside() {
    let mut t = T::root();
    let p = t.add(t.root, Style { padding: PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::px(1), LengthPercentage::ZERO), ..Style::default() });
    t.add(p, boxed(50, 0, 40));
    let l = t.layout800();
    assert_eq!(l.r(p).3, 91.0);
}

#[test]
fn empty_box_margins_collapse_through_it() {
    // A mb 20, E (empty) mt 30 mb 10, B mt 5: all adjoining, 30.
    let mut t = T::root();
    let a = t.add(t.root, boxed(10, 0, 20));
    let e = t.add(t.root, Style { margin: mv(30, 10), ..Style::default() });
    let b = t.add(t.root, boxed(10, 5, 0));
    let l = t.layout800();
    assert_eq!(l.r(a).1, 0.0);
    assert_eq!(l.r(b).1, 40.0);
    // E's top border edge: as if it had a bottom border: after max(20, 30).
    assert_eq!(l.r(e), (0.0, 40.0, 800.0, 0.0));
}

#[test]
fn zero_height_box_collapses_through() {
    // "zero or 'auto' computed 'height'".
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 20));
    t.add(t.root, Style { height: Size::px(0), margin: mv(30, 10), ..Style::default() });
    let b = t.add(t.root, boxed(10, 5, 0));
    assert_eq!(t.layout800().r(b).1, 40.0);
}

#[test]
fn empty_box_with_padding_does_not_collapse_through() {
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 20));
    let e = t.add(t.root, Style { margin: mv(30, 10), padding: PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::px(1), LengthPercentage::ZERO), ..Style::default() });
    let b = t.add(t.root, boxed(10, 5, 0));
    let l = t.layout800();
    assert_eq!(l.r(e).1, 40.0);
    // E ends at 41; then max(10, 5).
    assert_eq!(l.r(b).1, 51.0);
}

#[test]
fn empty_box_with_min_height_does_not_collapse_through() {
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 20));
    t.add(t.root, Style { margin: mv(30, 10), min_height: Size::px(2), ..Style::default() });
    let b = t.add(t.root, boxed(10, 5, 0));
    assert_eq!(t.layout800().r(b).1, 52.0);
}

#[test]
fn empty_first_child_then_content_child() {
    // P (no border) holds E (empty, 10/10) then C (mt 25): E, C and P's top margins all
    // collapse; C is at P's top, P's margin is 25.
    let mut t = T::root();
    let p = t.add(t.root, Style::default());
    let e = t.add(p, Style { margin: mv(10, 10), ..Style::default() });
    let c = t.add(p, boxed(5, 25, 0));
    let l = t.layout800();
    assert_eq!(l.r(p).1, 25.0);
    assert_eq!(l.r(c).1, 25.0);
    // E collapses with P's top margin: its top border edge is P's.
    assert_eq!(l.r(e).1, 25.0);
}

#[test]
fn parent_with_only_empty_children_collapses_through() {
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 5));
    let p = t.add(t.root, Style { margin: mv(8, 3), ..Style::default() });
    t.add(p, Style { margin: mv(12, 2), ..Style::default() });
    let b = t.add(t.root, boxed(10, 1, 0));
    // 5, 8, 12, 2, 3, 1 are all adjoining: 12.
    assert_eq!(t.layout800().r(b).1, 22.0);
}

#[test]
fn bfc_root_does_not_collapse_with_its_children() {
    // §8.3.1: "Margins of elements that establish new block formatting contexts... do not
    // collapse with their in-flow children."
    let mut t = T::root();
    let p = t.add(t.root, Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, ..Style::default() });
    let c = t.add(p, boxed(20, 30, 10));
    let l = t.layout800();
    assert_eq!(l.r(p), (0.0, 0.0, 800.0, 60.0));
    assert_eq!(l.r(c).1, 30.0);
}

#[test]
fn flow_root_does_not_collapse_with_its_children() {
    let mut t = T::root();
    let p = t.add(t.root, Style { display_inner: DisplayInner::FlowRoot, ..Style::default() });
    let c = t.add(p, boxed(20, 30, 0));
    let l = t.layout800();
    assert_eq!(l.r(p).1, 0.0);
    assert_eq!(l.r(c).1, 30.0);
}

#[test]
fn overflow_clip_does_not_make_a_bfc() {
    // css-overflow-3: clip is not a scroll container and makes no formatting context.
    let mut t = T::root();
    let p = t.add(t.root, Style { overflow_x: Overflow::Clip, overflow_y: Overflow::Clip, ..Style::default() });
    let c = t.add(p, boxed(20, 30, 0));
    let l = t.layout800();
    assert_eq!(l.r(p).1, 30.0);
    assert_eq!(l.r(c).1, 30.0);
}

#[test]
fn bfc_root_margins_still_collapse_with_siblings() {
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 20));
    let b = t.add(t.root, Style { margin: mv(30, 0), height: Size::px(5), overflow_y: Overflow::Hidden, ..Style::default() });
    assert_eq!(t.layout800().r(b).1, 40.0);
}

#[test]
fn root_margins_do_not_collapse_with_children() {
    let mut t = T::new(Style { margin: m4(10, 10, 10, 10), ..Style::default() });
    let c = t.add(t.root, boxed(5, 20, 0));
    let l = t.layout800();
    assert_eq!(l.r(t.root), (10.0, 10.0, 780.0, 25.0));
    assert_eq!(l.r(c), (10.0, 30.0, 780.0, 5.0));
}

#[test]
fn a_line_of_text_separates_margins() {
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 20));
    let line = t.add_text(t.root, text(10, 100, 18));
    let b = t.add(t.root, boxed(10, 30, 0));
    let l = t.layout800();
    assert_eq!(l.r(line), (0.0, 30.0, 100.0, 18.0));
    assert_eq!(l.r(b).1, 78.0);
}

#[test]
fn empty_text_lets_margins_collapse() {
    let mut t = T::root();
    t.add(t.root, boxed(10, 0, 20));
    t.add_text(t.root, text(0, 0, 0));
    let b = t.add(t.root, boxed(10, 30, 0));
    assert_eq!(t.layout800().r(b).1, 40.0);
}

#[test]
fn last_child_margin_collapses_up_through_two_levels() {
    let mut t = T::root();
    let a = t.add(t.root, Style { margin: mv(0, 5), ..Style::default() });
    let b = t.add(a, Style { margin: mv(0, 15), ..Style::default() });
    t.add(b, boxed(10, 0, 25));
    let next = t.add(t.root, boxed(10, 0, 0));
    let l = t.layout800();
    assert_eq!(l.r(a).3, 10.0);
    assert_eq!(l.r(next).1, 35.0);
}

#[test]
fn negative_first_child_margin_pulls_the_parent_up() {
    let mut t = T::root();
    t.add(t.root, boxed(50, 0, 0));
    let p = t.add(t.root, Style::default());
    let c = t.add(p, boxed(10, -20, 0));
    let l = t.layout800();
    assert_eq!(l.r(p).1, 30.0);
    assert_eq!(l.r(c).1, 30.0);
}
