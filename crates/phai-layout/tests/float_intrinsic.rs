//! Floats in a block container's intrinsic sizes (css-sizing-3 §5.1 with CSS 2.2 §9.5.1 and
//! §9.5.2): side by side they add up in max-content until `clear` or an in-flow block; a box
//! that avoids floats sits beside them. Measured as the width of a shrink-to-fit float that
//! holds them.

mod common;
use common::*;
use std::time::Instant;

fn holder(t: &mut T) -> NodeId {
    t.add(t.root, Style { float: Float::Left, ..Style::default() })
}

fn fl(float: Float, w: i32) -> Style {
    Style { float, width: Size::px(w), height: Size::px(10), ..Style::default() }
}

#[test]
fn left_floats_add_up() {
    let mut t = T::root();
    let h = holder(&mut t);
    t.add(h, fl(Float::Left, 100));
    t.add(h, fl(Float::Left, 50));
    assert_eq!(t.layout800().r(h).2, 150.0);
}

#[test]
fn left_and_right_floats_add_up() {
    let mut t = T::root();
    let h = holder(&mut t);
    t.add(h, fl(Float::Left, 100));
    t.add(h, fl(Float::Right, 60));
    t.add(h, fl(Float::InlineEnd, 5));
    assert_eq!(t.layout800().r(h).2, 165.0);
}

#[test]
fn clear_takes_its_side_back() {
    let mut t = T::root();
    let h = holder(&mut t);
    t.add(h, fl(Float::Left, 100));
    t.add(h, fl(Float::Right, 30));
    t.add(h, Style { clear: Clear::Left, ..fl(Float::Left, 50) });
    // 100 + 30 on the first line; 50 + 30 after the left side is cleared.
    assert_eq!(t.layout800().r(h).2, 130.0);
    let mut t = T::root();
    let h = holder(&mut t);
    t.add(h, fl(Float::Left, 100));
    t.add(h, Style { clear: Clear::Both, ..fl(Float::Left, 50) });
    t.add(h, fl(Float::Right, 70));
    assert_eq!(t.layout800().r(h).2, 120.0);
}

#[test]
fn a_formatting_context_root_sits_beside_the_floats() {
    let mut t = T::root();
    let h = holder(&mut t);
    t.add(h, fl(Float::Left, 100));
    let b = t.add(h, Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, ..Style::default() });
    t.add_text(b, text(50, 200, 20));
    assert_eq!(t.layout800().r(h).2, 300.0);
}

#[test]
fn a_normal_block_does_not_add_to_the_floats_and_ends_their_line() {
    let mut t = T::root();
    let h = holder(&mut t);
    t.add(h, fl(Float::Left, 100));
    let b = t.add(h, Style::default());
    t.add_text(b, text(50, 200, 20));
    t.add(h, fl(Float::Left, 150));
    t.add(h, fl(Float::Left, 150));
    // max(100, 200) and then 150 + 150 on a new line.
    assert_eq!(t.layout800().r(h).2, 300.0);
}

#[test]
fn a_line_after_floats_sits_beside_them() {
    let mut t = T::root();
    let h = holder(&mut t);
    t.add(h, fl(Float::Left, 100));
    t.add(h, Style { display_outer: DisplayOuter::Inline, display_inner: DisplayInner::FlowRoot, width: Size::px(80), height: Size::px(10), ..Style::default() });
    assert_eq!(t.layout800().r(h).2, 180.0);
}

#[test]
fn min_content_is_the_widest_float() {
    let mut t = T::root();
    let outer = t.add(t.root, Style { width: Size::MinContent, ..Style::default() });
    t.add(outer, fl(Float::Left, 100));
    t.add(outer, fl(Float::Left, 70));
    assert_eq!(t.layout800().r(outer).2, 100.0);
}

#[test]
fn absolute_boxes_add_nothing() {
    let mut t = T::root();
    let h = holder(&mut t);
    t.add(h, fl(Float::Left, 100));
    t.add(h, Style { position: Position::Absolute, width: Size::px(500), ..Style::default() });
    t.add(h, fl(Float::Left, 20));
    assert_eq!(t.layout800().r(h).2, 120.0);
}

#[test]
fn five_thousand_floats_measure_in_linear_time() {
    let mut t = T::root();
    let h = holder(&mut t);
    for _ in 0..5000 {
        t.add(h, fl(Float::Left, 1));
    }
    let start = Instant::now();
    let l = t.layout(100_000, 600);
    let took = start.elapsed();
    assert_eq!(l.r(h).2, 5000.0);
    assert!(took.as_secs_f64() < 5.0, "{took:?}");
}
