//! Sticky positioning (css-position-3 §3.4): `sticky_offset` against the scrollport, the
//! containing block and the box's margins; and a sticky box in layout (in flow, a containing
//! block of absolute boxes).

mod common;
use common::*;

fn r(x: i32, y: i32, w: i32, h: i32) -> PhysicalRect {
    PhysicalRect::new(px(x), px(y), px(w), px(h))
}

fn input(border_box: PhysicalRect, cb: PhysicalRect, port: PhysicalRect, inset: PhysicalSides<Option<Au>>) -> StickyInput {
    StickyInput {
        border_box,
        margin: PhysicalSides::all(Au::ZERO),
        containing_block: cb,
        scrollport: port,
        inset,
        cb_writing_mode: WritingMode::HORIZONTAL_TB,
    }
}

fn top(v: i32) -> PhysicalSides<Option<Au>> {
    PhysicalSides::new(Some(px(v)), None, None, None)
}

fn bottom(v: i32) -> PhysicalSides<Option<Au>> {
    PhysicalSides::new(None, None, Some(px(v)), None)
}

#[test]
fn top_pushes_the_box_down_to_the_view_rectangle() {
    // Scrolled by 100: the scrollport is 100..400 in the content.
    let o = sticky_offset(&input(r(0, 50, 100, 20), r(0, 0, 800, 1000), r(0, 100, 800, 300), top(10)));
    assert_eq!(o, PhysicalPoint::new(Au::ZERO, px(60)));
    // Below the view's top edge: not moved, never pulled up by `top`.
    let o = sticky_offset(&input(r(0, 150, 100, 20), r(0, 0, 800, 1000), r(0, 100, 800, 300), top(10)));
    assert_eq!(o, PhysicalPoint::new(Au::ZERO, Au::ZERO));
}

#[test]
fn the_containing_block_holds_the_position_box() {
    let o = sticky_offset(&input(r(0, 50, 100, 20), r(0, 0, 800, 100), r(0, 100, 800, 300), top(10)));
    assert_eq!(o.y, px(30));
    // A bottom margin of 10 stays inside the containing block too.
    let mut i = input(r(0, 50, 100, 20), r(0, 0, 800, 100), r(0, 100, 800, 300), top(10));
    i.margin.bottom = px(10);
    assert_eq!(sticky_offset(&i).y, px(20));
    // A margin larger than the room to the containing block's edge counts only as that room
    // (30 of 50): the box cannot move.
    let mut i = input(r(0, 50, 100, 20), r(0, 0, 800, 100), r(0, 100, 800, 300), top(10));
    i.margin.bottom = px(50);
    assert_eq!(sticky_offset(&i).y, px(0));
}

#[test]
fn bottom_pulls_the_box_up() {
    let o = sticky_offset(&input(r(0, 350, 100, 20), r(0, 0, 800, 1000), r(0, 0, 800, 300), bottom(10)));
    assert_eq!(o.y, px(-80));
}

#[test]
fn both_auto_is_no_offset() {
    let o = sticky_offset(&input(r(0, 50, 100, 20), r(0, 0, 800, 1000), r(0, 100, 800, 300), PhysicalSides::all(None)));
    assert_eq!(o, PhysicalPoint::new(Au::ZERO, Au::ZERO));
}

#[test]
fn a_view_smaller_than_the_box_grows_at_its_end() {
    // §3.4's example: a 200 px box, top 20, a 100 px scrollport: the view rectangle is 200 tall
    // from 20, so the box stops at 20.
    let o = sticky_offset(&input(r(0, -50, 100, 200), r(0, -1000, 800, 3000), r(0, 0, 800, 100), PhysicalSides::new(Some(px(20)), None, Some(px(0)), None)));
    assert_eq!(o.y, px(70));
}

#[test]
fn top_wins_over_bottom() {
    // A view 50 tall for a box 20 tall at 0, scrolled so both edges push: top wins.
    let o = sticky_offset(&input(r(0, 0, 100, 20), r(0, -1000, 800, 3000), r(0, 100, 800, 50), PhysicalSides::new(Some(px(0)), None, Some(px(0)), None)));
    assert_eq!(o.y, px(100));
}

#[test]
fn left_and_right_with_an_rtl_containing_block() {
    // The view is narrower than the box: in rtl the end edge is the left one, moved out.
    let mut i = input(r(-30, 0, 100, 20), r(-1000, 0, 3000, 100), r(0, 0, 60, 100), PhysicalSides::new(None, Some(px(0)), None, Some(px(0))));
    i.cb_writing_mode = RTL;
    // view: right edge 60, left edge 60 - 100 = -40; `right` pulls the box left by 10 (its right
    // edge 70 to 60), and its left edge, -40, does not pass the view's.
    assert_eq!(sticky_offset(&i).x, px(-10));
}

#[test]
fn a_sticky_box_is_laid_out_in_flow_and_holds_absolute_boxes() {
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(30), ..Style::default() });
    let s = t.add(t.root, Style { position: Position::Sticky, inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::Auto, Inset::Auto), height: Size::px(20), ..Style::default() });
    let a = t.add(s, Style { position: Position::Absolute, inset: PhysicalSides::new(Inset::px(5), Inset::Auto, Inset::Auto, Inset::px(5)), width: Size::px(4), height: Size::px(4), ..Style::default() });
    let l = t.layout800();
    // Not offset by layout (its offset is the scroller's business): where a static box would be.
    assert_eq!(l.r(s), (0.0, 30.0, 800.0, 20.0));
    assert_eq!(l.r(a), (5.0, 35.0, 4.0, 4.0));
}
