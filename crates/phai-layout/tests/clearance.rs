//! `clear` and clearance (CSS 2.2 §9.5.2) and how clearance stops margins collapsing
//! (§8.3.1). Numbers worked out from the rules named beside each.

mod common;
use common::*;

fn fl(float: Float, w: i32, h: i32) -> Style {
    Style { float, width: Size::px(w), height: Size::px(h), ..Style::default() }
}

fn cleared(clear: Clear, h: i32) -> Style {
    Style { clear, height: Size::px(h), ..Style::default() }
}

#[test]
fn clear_left_goes_below_a_left_float() {
    // "Requires that the top border edge of the box be below the bottom outer edge of any
    // left-floating boxes".
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    let b = t.add(t.root, cleared(Clear::Left, 10));
    let l = t.layout800();
    assert_eq!(l.r(b), (0.0, 50.0, 800.0, 10.0));
}

#[test]
fn clear_right_ignores_a_left_float() {
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    let b = t.add(t.root, cleared(Clear::Right, 10));
    let l = t.layout800();
    assert_eq!(l.r(b).1, 0.0);
}

#[test]
fn clear_both_goes_below_the_lowest_float() {
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    t.add(t.root, fl(Float::Right, 100, 70));
    let b = t.add(t.root, cleared(Clear::Both, 10));
    let l = t.layout800();
    assert_eq!(l.r(b).1, 70.0);
}

#[test]
fn clearance_example_1() {
    // §9.5.2 example 1 with M1 = 20, H = 50, M2 = 10: F at M1; B2 hypothetically at
    // max(M1, M2), above F's bottom, so B2's border edge is even with F's bottom: C1 = H - M2.
    let mut t = T::root();
    let b1 = t.add(t.root, Style { height: Size::px(10), margin: mv(0, 20), ..Style::default() });
    let f = t.add(t.root, fl(Float::Left, 100, 50));
    let b2 = t.add(t.root, Style { margin: mv(10, 0), ..cleared(Clear::Both, 10) });
    let l = t.layout800();
    assert_eq!(l.r(b1).1, 0.0);
    assert_eq!(l.r(f).1, 30.0);
    assert_eq!(l.r(b2).1, 80.0);
}

#[test]
fn negative_clearance_example_2() {
    // §9.5.2 example 2 with 1em = 10px: margin-bottom 4em, float 2em, margin-top 3em:
    // "clearance = 2em - margin-top = 2em - 3em = -1em". The paragraph's border edge is even
    // with the float's bottom.
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(10), margin: mv(0, 40), ..Style::default() });
    let f = t.add(t.root, fl(Float::Left, 100, 20));
    let p = t.add(t.root, Style { margin: mv(30, 0), ..cleared(Clear::Left, 10) });
    let l = t.layout800();
    assert_eq!(l.r(f).1, 50.0);
    assert_eq!(l.r(p).1, 70.0);
}

#[test]
fn no_clearance_when_already_past_the_float() {
    // The hypothetical position is past the float: no clearance, margins collapse as usual.
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 20));
    t.add(t.root, Style { height: Size::px(50), margin: mv(0, 10), ..Style::default() });
    let b = t.add(t.root, Style { margin: mv(5, 0), ..cleared(Clear::Left, 10) });
    let l = t.layout800();
    assert_eq!(l.r(b).1, 60.0);
}

#[test]
fn clear_with_no_floats_changes_nothing() {
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(10), margin: mv(0, 20), ..Style::default() });
    let b = t.add(t.root, Style { margin: mv(10, 0), ..cleared(Clear::Both, 10) });
    let l = t.layout800();
    assert_eq!(l.r(b).1, 30.0);
}

#[test]
fn clearance_stops_the_parent_margin_collapsing_with_the_child() {
    // §8.3.1: "The top margin of an in-flow block element collapses with its first in-flow
    // block-level child's top margin if ... the child has no clearance." The div stays at 0,
    // its child goes below the float.
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    let d = t.add(t.root, Style::default());
    let c = t.add(d, Style { margin: mv(20, 0), ..cleared(Clear::Left, 10) });
    let l = t.layout800();
    assert_eq!(l.r(d), (0.0, 0.0, 800.0, 60.0));
    assert_eq!(l.r(c).1, 50.0);
}

#[test]
fn clear_in_a_nested_block_clears_a_float_of_the_same_bfc() {
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    let d = t.add(t.root, Style { margin: m4(0, 0, 0, 30), ..Style::default() });
    let e = t.add(d, Style::default());
    let c = t.add(e, cleared(Clear::Left, 10));
    let l = t.layout800();
    assert_eq!(l.r(c), (30.0, 50.0, 770.0, 10.0));
    assert_eq!(l.r(d).3, 60.0);
}

#[test]
fn clear_does_not_see_floats_inside_the_box_or_other_bfcs() {
    // "The 'clear' property does not consider floats inside the element itself or in other
    // block formatting contexts."
    let mut t = T::root();
    let other = t.add(t.root, Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, ..Style::default() });
    t.add(other, fl(Float::Left, 100, 50));
    let b = t.add(t.root, cleared(Clear::Left, 10));
    let inner = t.add(b, fl(Float::Left, 100, 80));
    let l = t.layout800();
    // `other` grows to 50 for its float (§10.6.7); b just follows it.
    assert_eq!(l.r(b).1, 50.0);
    assert_eq!(l.r(inner).1, 50.0);
}

#[test]
fn logical_clear_values_follow_the_direction() {
    // In rtl, inline-start is the right side (css-logical-1 §2.3).
    let mut t = T::new(Style { writing_mode: RTL, ..Style::default() });
    t.add(t.root, fl(Float::Right, 100, 50));
    let s = t.add(t.root, cleared(Clear::InlineEnd, 10));
    let e = t.add(t.root, cleared(Clear::InlineStart, 10));
    let l = t.layout800();
    assert_eq!(l.r(s).1, 0.0);
    assert_eq!(l.r(e).1, 50.0);
}

#[test]
fn clear_on_a_float_is_rule_10() {
    // "The top outer edge of the float must be below the bottom outer edge of all earlier
    // left-floating boxes (in the case of 'clear: left')".
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    t.add(t.root, fl(Float::Left, 100, 80));
    let c = t.add(t.root, Style { clear: Clear::Left, ..fl(Float::Left, 100, 10) });
    let d = t.add(t.root, Style { clear: Clear::Right, ..fl(Float::Left, 100, 10) });
    let l = t.layout800();
    assert_eq!(l.r(c), (0.0, 80.0, 100.0, 10.0));
    // Rule 5 keeps d at 80 or lower; beside c.
    assert_eq!(l.r(d), (100.0, 80.0, 100.0, 10.0));
}

#[test]
fn an_empty_box_with_clearance_and_its_bottom_margin() {
    // Its top border edge is even with the float's bottom; its bottom margin collapses with
    // the next sibling's top margin (§8.3.1: "its margins collapse with the adjoining
    // margins of following siblings"): 50 + max(20, 10).
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    let e = t.add(t.root, Style { clear: Clear::Left, margin: mv(0, 20), ..Style::default() });
    let n = t.add(t.root, Style { height: Size::px(10), margin: mv(10, 0), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(e).1, 50.0);
    assert_eq!(l.r(n).1, 70.0);
}

#[test]
fn clearance_through_a_last_child_keeps_the_parent_bottom_margin_apart() {
    // "...but that resulting margin does not collapse with the bottom margin of the parent
    // block": the parent ends at the cleared child's edge plus its margin.
    let mut t = T::root();
    let d = t.add(t.root, Style::default());
    t.add(d, fl(Float::Left, 100, 50));
    t.add(d, Style { clear: Clear::Left, margin: mv(0, 15), ..Style::default() });
    let after = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(d).3, 65.0);
    assert_eq!(l.r(after).1, 65.0);
}

#[test]
fn a_bfc_root_with_clear() {
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    let b = t.add(t.root, Style { clear: Clear::Left, overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(b), (0.0, 50.0, 800.0, 10.0));
}

#[test]
fn floats_placed_by_the_first_try_are_taken_back() {
    // The cleared box is laid out once at its hypothetical position, then again below the
    // float; the float inside it must come from the second layout only.
    let mut t = T::root();
    t.add(t.root, fl(Float::Left, 100, 50));
    let d = t.add(t.root, cleared(Clear::Left, 10));
    let inner = t.add(d, fl(Float::Left, 200, 10));
    let after = t.add(t.root, Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, height: Size::px(5), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(d).1, 50.0);
    assert_eq!(l.r(inner), (0.0, 50.0, 200.0, 10.0));
    // The only floats left are the first one and `inner`: `after` (at 60) is beside nothing.
    assert_eq!(l.r(after), (0.0, 60.0, 800.0, 5.0));
}

#[test]
fn a_waiting_float_is_placed_before_a_clearing_sibling() {
    // The float waits for the div's position; the clearing child needs it, so the position is
    // settled (0) and the child goes below the float.
    let mut t = T::root();
    let d = t.add(t.root, Style::default());
    let f = t.add(d, fl(Float::Left, 100, 40));
    let c = t.add(d, Style { margin: mv(10, 0), ..cleared(Clear::Left, 10) });
    let l = t.layout800();
    assert_eq!(l.r(d).1, 0.0);
    assert_eq!(l.r(f).1, 0.0);
    assert_eq!(l.r(c).1, 40.0);
}
