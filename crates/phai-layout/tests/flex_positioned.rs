//! Positioned boxes and flex containers (css-flexbox-1 §4.1, CSS 2.2 §10.1): an absolutely
//! positioned child of a flex container is not a flex item; its static position is that of
//! the sole item in the container; it is laid out in its containing block, which may be the
//! container, an item, or a box further up; fixed ones go to the viewport.

mod common;
mod flex_util;
use common::*;
use flex_util::*;

fn abs_at(top: i32, left: i32, w: i32, h: i32) -> Style {
    Style {
        position: Position::Absolute,
        inset: PhysicalSides::new(Inset::px(top), Inset::Auto, Inset::Auto, Inset::px(left)),
        ..sized(w, h)
    }
}

#[test]
fn abspos_in_a_positioned_flex_container_uses_its_padding_box() {
    let c = Style { position: Position::Relative, height: Size::px(100), padding: PhysicalSides::all(LengthPercentage::px(5)), ..flex() };
    let (t, c, k) = build(c, vec![sized(50, 50), abs_at(10, 20, 30, 30)]);
    let l = t.layout800();
    // §10.1 rule 4: the padding edge; insets from it.
    assert_eq!(l.r(k[1]), (20.0, 10.0, 30.0, 30.0));
    assert!(!l.child_of(c, k[1]).in_flow);
    // The item is alone in its line.
    assert_eq!(l.r(k[0]), (5.0, 5.0, 50.0, 50.0));
}

#[test]
fn abspos_with_auto_insets_sits_at_its_static_position_in_a_positioned_container() {
    let c = Style { position: Position::Relative, height: Size::px(200), justify_content: jc(ContentPosition::FlexEnd), align_items: ai(SelfPosition::Center), ..flex() };
    let a = Style { position: Position::Absolute, ..sized(100, 50) };
    let (t, c, k) = build(c, vec![a]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (700.0, 75.0, 100.0, 50.0));
    assert!(!l.child_of(c, k[0]).in_flow);
}

#[test]
fn abspos_in_a_flex_item_goes_to_the_positioned_item() {
    let c = Style { height: Size::px(100), justify_content: jc(ContentPosition::Center), ..flex() };
    let item = Style { position: Position::Relative, ..sized(200, 80) };
    let (mut t, _, k) = build(c, vec![item]);
    let a = t.add(k[0], abs_at(7, 9, 10, 10));
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (300.0, 0.0, 200.0, 80.0));
    assert_eq!(l.r(a), (309.0, 7.0, 10.0, 10.0));
    assert!(!l.child_of(k[0], a).in_flow);
}

#[test]
fn abspos_under_a_plain_item_goes_up_past_the_flex_container() {
    // Neither the item nor the container is positioned: the containing block is the
    // positioned box above; the static position is inside the item, as block flow puts it.
    let mut t = T::root();
    let cb = t.add(t.root, Style { position: Position::Relative, padding: PhysicalSides::all(LengthPercentage::px(10)), ..Style::default() });
    let c = t.add(cb, Style { justify_content: jc(ContentPosition::FlexEnd), ..flex() });
    let item = t.add(c, sized(100, 40));
    let a = t.add(item, Style { position: Position::Absolute, ..sized(10, 10) });
    let l = t.layout800();
    assert_eq!(l.r(item), (690.0, 10.0, 100.0, 40.0));
    assert_eq!(l.r(a), (690.0, 10.0, 10.0, 10.0));
    assert!(!l.child_of(cb, a).in_flow);
}

#[test]
fn abspos_in_a_column_flex_item_after_a_stretched_sibling() {
    let c = Style { position: Position::Relative, ..flex_dir(FlexDirection::Column) };
    let (mut t, _, k) = build(c, vec![sized(-1, 30), sized(-1, 40)]);
    let a = t.add(k[1], Style { position: Position::Absolute, ..sized(5, 5) });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 30.0, 5.0, 5.0));
}

#[test]
fn fixed_under_a_flex_container_goes_to_the_viewport() {
    let c = Style { position: Position::Relative, padding: PhysicalSides::all(LengthPercentage::px(20)), ..flex() };
    let (mut t, c, k) = build(c, vec![sized(100, 100)]);
    let f = t.add(k[0], Style { position: Position::Fixed, inset: PhysicalSides::new(Inset::Auto, Inset::px(0), Inset::px(0), Inset::Auto), ..sized(30, 20) });
    let l = t.layout800();
    // §10.1 rule 3: the viewport, 800 x 600.
    assert_eq!(l.r(f), (770.0, 580.0, 30.0, 20.0));
    assert!(!l.has(c) || l.child_of(t.root, f).fragment.node == f);
}

#[test]
fn fixed_child_of_a_flex_container_keeps_its_static_position() {
    let c = Style { height: Size::px(100), align_items: ai(SelfPosition::FlexEnd), ..flex() };
    let f = Style { position: Position::Fixed, ..sized(30, 20) };
    let (t, _, k) = build(c, vec![sized(10, 10), f]);
    let l = t.layout800();
    assert_eq!(l.r(k[1]), (0.0, 80.0, 30.0, 20.0));
    assert_eq!(l.r(k[0]), (0.0, 90.0, 10.0, 10.0));
}

#[test]
fn abspos_in_vertical_rl_flex_container() {
    let c = Style { position: Position::Relative, writing_mode: VRL, width: Size::px(300), height: Size::px(200), ..flex() };
    let a = Style { position: Position::Absolute, ..sized(40, 30) };
    let (t, _, k) = build(c, vec![a]);
    let l = t.layout800();
    // Main axis down, cross axis right to left: the sole item's place is the top right.
    assert_eq!(l.r(k[0]), (260.0, 0.0, 40.0, 30.0));
}

#[test]
fn positioned_boxes_survive_a_relayout_from_the_cache() {
    let c = Style { height: Size::px(100), ..flex() };
    let item = Style { position: Position::Relative, ..fx(1.0, 1.0, 0) };
    let (mut t, c, k) = build(c, vec![item, sized(100, 10)]);
    let a = t.add(k[0], abs_at(3, 4, 10, 10));
    let first = t.layout800();
    assert_eq!(first.r(a), (4.0, 3.0, 10.0, 10.0));
    // Change the sibling: the item is laid out at a new size, then the old size comes back.
    t.tree.set_style(k[1], sized(200, 10));
    let second = t.layout800();
    assert_eq!(second.r(k[0]).2, 600.0);
    assert_eq!(second.r(a), (4.0, 3.0, 10.0, 10.0));
    t.tree.set_style(k[1], sized(100, 10));
    let third = t.layout800();
    assert_eq!(third.r(a), (4.0, 3.0, 10.0, 10.0));
    assert!(third.child_of(k[0], a).fragment.node == a);
    let _ = c;
}

#[test]
fn a_nested_flex_item_hands_up_the_static_position_of_its_final_layout() {
    // The inner item is measured at its content size and then laid out stretched: the
    // static position of its positioned child comes from the final layout.
    let mut t = T::root();
    let cb = t.add(t.root, Style { position: Position::Relative, ..Style::default() });
    let c = t.add(cb, Style { height: Size::px(100), ..flex() });
    let item = t.add(c, Style { justify_content: jc(ContentPosition::Center), ..Style { flex_grow: 1.0, ..flex() } });
    t.add(item, sized(20, 20));
    let a = t.add(item, Style { position: Position::Absolute, ..sized(10, 10) });
    let l = t.layout800();
    assert_eq!(l.r(item).2, 800.0);
    assert_eq!(l.r(a), (395.0, 0.0, 10.0, 10.0));
}
