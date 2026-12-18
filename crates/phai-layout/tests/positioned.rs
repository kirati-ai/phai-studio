//! Positioned boxes: relative offsets (CSS 2.2 §9.4.3, css-position-3 §3.4) and absolutely
//! positioned and fixed boxes (§10.1, §10.3.7, §10.3.8, §10.6.4, css-position-3 §4-§5).
//! Numbers worked out from the rules named beside each.

mod common;
mod speed;
use common::*;
use std::time::Instant;

fn ins(top: Inset, right: Inset, bottom: Inset, left: Inset) -> PhysicalSides<Inset> {
    PhysicalSides::new(top, right, bottom, left)
}

const A: Inset = Inset::Auto;

fn rel(top: Inset, right: Inset, bottom: Inset, left: Inset) -> Style {
    Style { position: Position::Relative, inset: ins(top, right, bottom, left), height: Size::px(10), ..Style::default() }
}

fn abs(top: Inset, right: Inset, bottom: Inset, left: Inset) -> Style {
    Style { position: Position::Absolute, inset: ins(top, right, bottom, left), ..Style::default() }
}

/// A relatively positioned containing block, 800 x `h`, at the top of the page.
fn cb_tree(h: i32) -> (T, NodeId) {
    let mut t = T::root();
    let cb = t.add(t.root, Style { position: Position::Relative, height: Size::px(h), ..Style::default() });
    (t, cb)
}

// Relative positioning.

#[test]
fn relative_offset_moves_the_box_but_not_its_sibling() {
    // §9.4.3: "Offsetting a box (B1) in this way has no effect on the box (B2) that follows".
    let mut t = T::root();
    let a = t.add(t.root, rel(Inset::px(20), A, A, Inset::px(10)));
    let b = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (10.0, 20.0, 800.0, 10.0));
    assert_eq!(l.r(b).1, 10.0);
    assert_eq!(l.r(t.root).3, 20.0);
}

#[test]
fn relative_right_alone_is_minus_right() {
    // "If 'left' is 'auto', its used value is minus the value of 'right'".
    let mut t = T::root();
    let a = t.add(t.root, rel(A, Inset::px(15), Inset::px(5), A));
    let l = t.layout800();
    assert_eq!(l.r(a), (-15.0, -5.0, 800.0, 10.0));
}

#[test]
fn relative_over_constrained_start_wins() {
    // "If the 'direction' property of the containing block is 'ltr', the value of 'left'
    // wins ... If 'direction' of the containing block is 'rtl', 'right' wins"; "If neither is
    // auto, 'bottom' is ignored".
    let mut t = T::root();
    let a = t.add(t.root, rel(Inset::px(4), Inset::px(30), Inset::px(50), Inset::px(10)));
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(a).1), (10.0, 4.0));

    let mut t = T::new(Style { writing_mode: RTL, ..Style::default() });
    let a = t.add(t.root, rel(A, Inset::px(30), A, Inset::px(10)));
    let l = t.layout800();
    assert_eq!(l.r(a).0, -30.0);
}

#[test]
fn relative_percentages() {
    // Left against the containing block's width; top against an auto height behaves as auto.
    let mut t = T::root();
    let a = t.add(t.root, rel(Inset::percent(50.0), A, A, Inset::percent(10.0)));
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(a).1), (80.0, 0.0));

    let mut t = T::root();
    let d = t.add(t.root, Style { height: Size::px(200), ..Style::default() });
    let a = t.add(d, rel(Inset::percent(50.0), A, A, A));
    let l = t.layout800();
    assert_eq!(l.r(a).1, 100.0);
}

#[test]
fn relative_offset_in_vertical_rl() {
    // Insets are physical: top moves down, left moves right, in any writing mode.
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let a = t.add(t.root, Style { writing_mode: VRL, position: Position::Relative, inset: ins(Inset::px(7), A, A, Inset::px(3)), width: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (793.0, 7.0, 10.0, 600.0));
}

// Absolutely positioned boxes.

#[test]
fn no_positioned_ancestor_means_the_initial_containing_block() {
    // §10.1 rule 4: "If there is no such ancestor, the containing block is the initial
    // containing block".
    let mut t = T::root();
    let d = t.add(t.root, Style { margin: m4(50, 0, 0, 50), ..Style::default() });
    let a = t.add(d, Style { width: Size::px(100), height: Size::px(100), ..abs(Inset::px(0), A, A, Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 100.0, 100.0));
    assert!(!l.child_of(t.root, a).in_flow);
}

#[test]
fn the_padding_box_of_the_positioned_ancestor() {
    // §10.1 rule 4: "formed by the padding edge of the ancestor".
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(20), ..Style::default() });
    let p = t.add(t.root, Style { position: Position::Relative, padding: pad(10), border_width: border(5), height: Size::px(100), ..Style::default() });
    let a = t.add(p, Style { width: Size::px(10), height: Size::px(10), ..abs(Inset::px(0), A, A, Inset::px(0)) });
    let b = t.add(p, Style { width: Size::px(10), height: Size::px(10), ..abs(A, Inset::px(0), Inset::px(0), A) });
    let l = t.layout800();
    assert_eq!(l.r(a), (5.0, 25.0, 10.0, 10.0));
    // The padding box is 790 x 120 at (5, 25): b's bottom-right corner at (795, 145).
    assert_eq!(l.r(b), (785.0, 135.0, 10.0, 10.0));
    assert_eq!(l.child_of(p, a).offset, LogicalVec::new(px(-10), px(-10)));
}

#[test]
fn left_and_right_with_auto_width_stretch() {
    // §10.3.7 rule 5: "'width' is auto, 'left' and 'right' are not auto, then solve for 'width'".
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { height: Size::px(10), ..abs(Inset::px(0), Inset::px(200), A, Inset::px(100)) });
    let l = t.layout800();
    assert_eq!(l.r(a), (100.0, 0.0, 500.0, 10.0));
}

#[test]
fn auto_margins_center_between_insets() {
    // "If none of the three is auto: If both 'margin-left' and 'margin-right' are auto, solve
    // the equation under the extra constraint that the two margins get equal values".
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { width: Size::px(200), height: Size::px(10), margin: auto_inline(), ..abs(Inset::px(0), Inset::px(0), A, Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a).0, 300.0);
    assert_eq!(l.child_of(cb, a).margin.inline_start, px(300));
}

#[test]
fn negative_space_and_auto_margins_start_at_zero() {
    // "...unless this would make them negative, in which case when direction of the
    // containing block is 'ltr' ('rtl'), set 'margin-left' ('margin-right') to zero".
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { width: Size::px(1000), height: Size::px(10), margin: auto_inline(), ..abs(Inset::px(0), Inset::px(0), A, Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a).0, 0.0);

    let mut t = T::new(Style { writing_mode: RTL, position: Position::Relative, height: Size::px(300), ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(1000), height: Size::px(10), margin: auto_inline(), ..abs(Inset::px(0), Inset::px(0), A, Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a).0, -200.0);
}

#[test]
fn over_constrained_ignores_the_end_inset() {
    // "If the values are over-constrained, ignore the value for 'left' (in case the
    // 'direction' property of the containing block is 'rtl') or 'right' (in case 'direction'
    // is 'ltr')".
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { width: Size::px(100), height: Size::px(10), ..abs(Inset::px(0), Inset::px(10), A, Inset::px(10)) });
    let l = t.layout800();
    assert_eq!(l.r(a).0, 10.0);

    let mut t = T::new(Style { writing_mode: RTL, position: Position::Relative, height: Size::px(300), ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(100), height: Size::px(10), ..abs(Inset::px(0), Inset::px(10), A, Inset::px(10)) });
    let l = t.layout800();
    assert_eq!(l.r(a).0, 690.0);
}

#[test]
fn right_only_is_shrink_to_fit_then_solve_for_left() {
    // Rule 1: "'left' and 'width' are auto and 'right' is not auto, then the width is
    // shrink-to-fit. Then solve for 'left'".
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, abs(Inset::px(0), Inset::px(10), A, A));
    t.add_text(a, text(50, 200, 20));
    let l = t.layout800();
    assert_eq!(l.r(a), (590.0, 0.0, 200.0, 20.0));
}

#[test]
fn shrink_to_fit_available_width_sets_the_other_inset_to_zero() {
    // "the available width: this is found by solving for 'width' after setting 'left' (in
    // case 1) ... to 0": 800 - 700 = 100, so min(200, max(50, 100)) = 100.
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, abs(Inset::px(0), Inset::px(700), A, A));
    t.add_text(a, text(50, 200, 20));
    let b = t.add(cb, abs(Inset::px(30), A, A, Inset::px(780)));
    t.add_text(b, text(50, 200, 20));
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 100.0, 20.0));
    // Case 3 with left 780: 20 px available, the min-content 50 wins and overflows.
    assert_eq!(l.r(b), (780.0, 30.0, 50.0, 20.0));
}

#[test]
fn top_and_bottom_with_auto_height_stretch() {
    // §10.6.4 rule 5: "'height' is auto, 'top' and 'bottom' are not auto, then 'auto' values
    // for 'margin-top' and 'margin-bottom' are set to 0 and solve for 'height'".
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { width: Size::px(10), margin: PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::Auto, Margin::px(0)), ..abs(Inset::px(10), A, Inset::px(20), Inset::px(0)) });
    let c = t.add(a, Style { height: Size::percent(50.0), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 10.0, 10.0, 270.0));
    // Its height is definite for its children's percentages.
    assert_eq!(l.r(c).3, 135.0);
}

#[test]
fn auto_margins_center_vertically() {
    // §10.6.4: "If both 'margin-top' and 'margin-bottom' are auto, solve the equation under the
    // extra constraint that the two margins get equal values".
    let (mut t, cb) = cb_tree(300);
    let m = PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::Auto, Margin::px(0));
    let a = t.add(cb, Style { height: Size::px(100), width: Size::px(10), margin: m, ..abs(Inset::px(0), A, Inset::px(0), Inset::px(0)) });
    // In the block axis the margins may go negative (css-position-3 §5.2 keeps the start-zero
    // rule to the inline axis).
    let b = t.add(cb, Style { height: Size::px(400), width: Size::px(10), margin: m, ..abs(Inset::px(0), A, Inset::px(0), Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a).1, 100.0);
    assert_eq!(l.r(b).1, -50.0);
}

#[test]
fn one_auto_margin_takes_the_rest() {
    // "If one of 'margin-top' or 'margin-bottom' is auto, solve the equation for that value".
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { height: Size::px(100), width: Size::px(10), margin: PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::px(20), Margin::px(0)), ..abs(Inset::px(0), A, Inset::px(0), Inset::px(0)) });
    let b = t.add(cb, Style { width: Size::px(100), height: Size::px(10), margin: PhysicalSides::new(Margin::px(0), Margin::px(30), Margin::px(0), Margin::Auto), ..abs(Inset::px(0), Inset::px(0), A, Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a).1, 180.0);
    assert_eq!(l.r(b).0, 670.0);
}

#[test]
fn over_constrained_vertically_ignores_bottom() {
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { height: Size::px(100), width: Size::px(10), ..abs(Inset::px(30), A, Inset::px(30), Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a).1, 30.0);
}

#[test]
fn bottom_only_solves_for_top() {
    // Rule 4: "'top' is auto, 'height' and 'bottom' are not auto, then ... solve for 'top'".
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { height: Size::px(50), width: Size::px(10), ..abs(A, A, Inset::px(10), Inset::px(0)) });
    // Rule 1: height from the content.
    let b = t.add(cb, abs(A, A, Inset::px(0), Inset::px(0)));
    t.add_text(b, text(10, 10, 25));
    let l = t.layout800();
    assert_eq!(l.r(a).1, 240.0);
    assert_eq!(l.r(b).1, 275.0);
}

#[test]
fn the_static_position_after_a_block() {
    // §10.6.4: all of top, height, bottom auto: "set 'top' to the static position".
    let (mut t, cb) = cb_tree(300);
    t.add(cb, Style { height: Size::px(30), margin: mv(0, 10), ..Style::default() });
    let a = t.add(cb, Style { width: Size::px(10), height: Size::px(10), ..abs(A, A, A, Inset::px(20)) });
    let l = t.layout800();
    assert_eq!(l.r(a), (20.0, 40.0, 10.0, 10.0));
}

#[test]
fn the_static_position_through_static_ancestors() {
    let mut t = T::new(Style { position: Position::Relative, ..Style::default() });
    t.add(t.root, Style { height: Size::px(5), ..Style::default() });
    let d = t.add(t.root, Style { margin: m4(0, 0, 0, 40), padding: PhysicalSides::new(LengthPercentage::px(10), LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO), ..Style::default() });
    let a = t.add(d, Style { width: Size::px(10), height: Size::px(10), ..abs(A, A, A, A) });
    let l = t.layout800();
    assert_eq!(l.r(a), (40.0, 15.0, 10.0, 10.0));
    // It hangs from the root's fragment, its containing block.
    assert!(!l.child_of(t.root, a).in_flow);
}

#[test]
fn the_static_position_in_rtl_is_the_right_edge() {
    // "if the 'direction' property of the element establishing the static-position containing
    // block is 'ltr' set 'left' to the static position ...; otherwise, set 'right' to the
    // static position and apply rule number one".
    let mut t = T::new(Style { writing_mode: RTL, position: Position::Relative, ..Style::default() });
    let a = t.add(t.root, abs(A, A, A, A));
    t.add_text(a, text(10, 100, 10));
    let l = t.layout800();
    assert_eq!(l.r(a), (700.0, 0.0, 100.0, 10.0));
}

#[test]
fn an_rtl_static_parent_in_an_ltr_containing_block() {
    // The static-position containing block is rtl: 'right' gets the static position.
    let (mut t, cb) = cb_tree(300);
    let d = t.add(cb, Style { writing_mode: RTL, margin: m4(0, 100, 0, 0), ..Style::default() });
    let a = t.add(d, abs(A, A, A, A));
    t.add_text(a, text(10, 50, 10));
    let l = t.layout800();
    assert_eq!(l.r(a), (650.0, 0.0, 50.0, 10.0));
}

#[test]
fn max_width_with_auto_margins_centers() {
    // §10.4: "If the tentative used width is greater than 'max-width', the rules above are
    // applied again, but this time using the computed value of 'max-width' as the computed
    // value for 'width'": none of the three is auto, so the auto margins share the rest.
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { max_width: Size::px(300), height: Size::px(10), margin: auto_inline(), ..abs(Inset::px(0), Inset::px(0), A, Inset::px(0)) });
    let b = t.add(cb, Style { max_width: Size::px(300), height: Size::px(10), ..abs(Inset::px(20), Inset::px(0), A, Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a), (250.0, 0.0, 300.0, 10.0));
    assert_eq!(l.r(b), (0.0, 20.0, 300.0, 10.0));
}

#[test]
fn min_height_wins_over_the_insets() {
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { min_height: Size::px(400), width: Size::px(10), ..abs(Inset::px(0), A, Inset::px(0), Inset::px(0)) });
    let b = t.add(cb, Style { max_height: Size::px(100), width: Size::px(10), margin: PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::Auto, Margin::px(0)), ..abs(Inset::px(0), A, Inset::px(0), Inset::px(50)) });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 10.0, 400.0));
    // max-height 100 is "the computed value for 'height'": the auto margins center it.
    assert_eq!(l.r(b), (50.0, 100.0, 10.0, 100.0));
}

#[test]
fn percentages_against_the_padding_box() {
    // css-position-3 §4.1: "Percentages, however, are resolved against the absolute-position
    // containing block size": the padding box, 500 x 300.
    let mut t = T::root();
    let p = t.add(t.root, Style { position: Position::Relative, width: Size::px(400), height: Size::px(200), padding: pad(50), ..Style::default() });
    let a = t.add(p, Style { width: Size::percent(50.0), height: Size::percent(10.0), ..abs(Inset::percent(10.0), A, A, Inset::percent(10.0)) });
    let l = t.layout800();
    assert_eq!(l.r(a), (50.0, 30.0, 250.0, 30.0));
}

#[test]
fn fixed_boxes_use_the_viewport() {
    // §10.1 rule 3: "the containing block is established by the viewport".
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(100), ..Style::default() });
    let p = t.add(t.root, Style { position: Position::Relative, height: Size::px(50), ..Style::default() });
    let f = t.add(p, Style { position: Position::Fixed, inset: ins(Inset::px(10), A, A, Inset::px(10)), width: Size::px(20), height: Size::px(20), ..Style::default() });
    let g = t.add(p, Style { position: Position::Fixed, inset: ins(A, A, Inset::px(0), A), width: Size::px(20), height: Size::px(20), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(f), (10.0, 10.0, 20.0, 20.0));
    // Its static position (left) is p's content edge, x 0; bottom 0 of the 600 px viewport.
    assert_eq!(l.r(g), (0.0, 580.0, 20.0, 20.0));
}

#[test]
fn fixed_static_position_includes_the_ancestors_place() {
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(100), ..Style::default() });
    let p = t.add(t.root, Style { margin: m4(0, 0, 0, 30), ..Style::default() });
    let f = t.add(p, Style { position: Position::Fixed, width: Size::px(20), height: Size::px(20), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(f), (30.0, 100.0, 20.0, 20.0));
}

#[test]
fn absolute_in_a_vertical_rl_containing_block() {
    // The insets are physical; the solving happens in the containing block's axes.
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(100), height: Size::px(50), ..abs(Inset::px(10), A, A, Inset::px(20)) });
    let b = t.add(t.root, Style { width: Size::px(100), height: Size::px(50), ..abs(A, Inset::px(0), Inset::px(5), A) });
    let l = t.layout800();
    assert_eq!(l.r(a), (20.0, 10.0, 100.0, 50.0));
    assert_eq!(l.r(b), (700.0, 545.0, 100.0, 50.0));
}

#[test]
fn the_static_position_in_vertical_rl() {
    // Block flow runs from the right: after a 30 px wide block, the static position is x 770
    // (its right margin edge); 'top' is the line's start.
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    t.add(t.root, Style { width: Size::px(30), ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(40), height: Size::px(20), ..abs(A, A, A, A) });
    let l = t.layout800();
    assert_eq!(l.r(a), (730.0, 0.0, 40.0, 20.0));
}

#[test]
fn nested_absolute_boxes() {
    // An absolutely positioned box is the containing block of the ones in it.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(200), height: Size::px(200), ..abs(Inset::px(100), A, A, Inset::px(100)) });
    let b = t.add(a, Style { width: Size::px(10), height: Size::px(10), ..abs(A, Inset::px(0), Inset::px(0), A) });
    let l = t.layout800();
    assert_eq!(l.r(b), (290.0, 290.0, 10.0, 10.0));
    assert!(!l.child_of(a, b).in_flow);
}

#[test]
fn absolute_replaced_with_auto_margins() {
    // §10.3.8: width "as for inline replaced elements"; "If at this point both 'margin-left'
    // and 'margin-right' are still 'auto', solve the equation under the extra constraint that
    // the two margins must get equal values".
    let (mut t, cb) = cb_tree(300);
    let img = t.add_replaced(cb, Style { margin: PhysicalSides::all(Margin::Auto), ..abs(Inset::px(0), Inset::px(0), Inset::px(0), Inset::px(0)) }, NaturalSize::px(120, 60));
    let l = t.layout800();
    assert_eq!(l.r(img), (340.0, 120.0, 120.0, 60.0));
}

#[test]
fn absolute_boxes_take_no_space() {
    let mut t = T::root();
    let p = t.add(t.root, Style { position: Position::Relative, ..Style::default() });
    t.add(p, Style { height: Size::px(500), width: Size::px(10), ..abs(A, A, A, A) });
    let next = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(p).3, 0.0);
    assert_eq!(l.r(next).1, 0.0);
}

#[test]
fn a_relative_containing_block_carries_its_absolute_boxes() {
    let mut t = T::root();
    let p = t.add(t.root, rel(Inset::px(50), A, A, Inset::px(5)));
    let a = t.add(p, Style { width: Size::px(10), height: Size::px(10), ..abs(Inset::px(0), A, A, Inset::px(0)) });
    let l = t.layout800();
    assert_eq!(l.r(a), (5.0, 50.0, 10.0, 10.0));
}

#[test]
fn an_orthogonal_absolute_box_shrinks_in_its_own_inline_axis() {
    // Its inline axis is vertical: shrink-to-fit there in the available 600 - 10.
    let mut t = T::root();
    let a = t.add(t.root, Style { writing_mode: VRL, ..abs(Inset::px(10), A, A, Inset::px(10)) });
    t.add_text(a, text(50, 100, 20));
    let l = t.layout800();
    assert_eq!(l.r(a), (10.0, 10.0, 20.0, 100.0));
}

#[test]
fn a_cached_containing_block_keeps_its_absolute_boxes() {
    let (mut t, cb) = cb_tree(300);
    let a = t.add(cb, Style { width: Size::px(10), height: Size::px(10), ..abs(Inset::px(7), A, A, Inset::px(9)) });
    let inner = t.add(t.root, Style::default());
    let f = t.add(inner, Style { position: Position::Fixed, width: Size::px(10), height: Size::px(10), ..Style::default() });
    let first = t.layout800();
    // The root alone changes (a bottom border: its children's spaces stay equal), so its
    // children come from the cache, with the positioned boxes they hand up.
    t.tree.set_style(t.root, Style { border_width: PhysicalSides::new(px(0), px(0), px(1), px(0)), ..Style::default() });
    let done = t.tree.layouts_done();
    let l = t.layout800();
    assert_eq!(first.r(a), (9.0, 7.0, 10.0, 10.0));
    assert_eq!(l.r(a), first.r(a));
    assert_eq!(l.r(f), (0.0, 300.0, 10.0, 10.0));
    assert!(t.tree.layouts_done() - done <= 2, "laid out {}", t.tree.layouts_done() - done);
}

#[test]
fn five_thousand_absolute_boxes_stay_linear() {
    speed::grows_linearly(5_000, |n| {
        let (mut t, cb) = cb_tree(600);
        let mut last = cb;
        for i in 0..n as i32 {
            last = t.add(cb, Style { width: Size::px(10), height: Size::px(10), ..abs(Inset::px(i % 590), A, A, Inset::px(i % 790)) });
        }
        // And as many more at their static positions, under a static box.
        let s = t.add(cb, Style::default());
        let mut last_static = s;
        for _ in 0..n {
            last_static = t.add(s, Style { width: Size::px(10), height: Size::px(10), ..abs(A, A, A, A) });
        }
        let start = Instant::now();
        let l = t.layout800();
        let took = start.elapsed().as_secs_f64();
        let k = (n - 1) as f64;
        assert_eq!(l.r(last), (k % 790.0, k % 590.0, 10.0, 10.0));
        assert_eq!(l.r(last_static), (0.0, 0.0, 10.0, 10.0));
        took
    });
}
