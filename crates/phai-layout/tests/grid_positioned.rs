//! Absolutely positioned boxes and grid containers (css-grid-2 §10.1-§10.2): a positioned grid
//! container's grid areas are containing blocks, `auto` lines are its padding edges, lines
//! that do not exist are `auto`; the static position of a child is that of the sole item in
//! the content box.

mod common;
mod grid_util;
use common::*;
use grid_util::*;

fn pg() -> Style {
    Style { position: Position::Relative, ..g(&[tp(100), tp(100), tp(100)], &[tp(50), tp(50)]) }
}

fn abs() -> Style {
    Style { position: Position::Absolute, inset: PhysicalSides::all(Inset::px(0)), ..Style::default() }
}

#[test]
fn a_grid_area_is_the_containing_block() {
    let (t, c, k) = build(pg(), vec![at(abs(), 2, 3, 0, 0)]);
    let l = t.layout800();
    // Rows auto: the padding edges, 0 to 100.
    assert_eq!(l.r(k[0]), (100.0, 0.0, 100.0, 100.0));
    assert!(!l.child_of(c, k[0]).in_flow);
}

#[test]
fn auto_lines_are_the_padding_edges() {
    let (t, _, k) = build(Style { padding: pad(10), ..pg() }, vec![abs()]);
    assert_eq!(t.layout800().r(k[0]), (0.0, 0.0, 800.0, 120.0));
}

#[test]
fn a_line_is_inside_the_padding() {
    let s = Style { inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::Auto, Inset::px(0)), ..at(sized(20, 20), 1, 2, 1, 2) };
    let (t, _, k) = build(Style { padding: pad(10), ..pg() }, vec![Style { position: Position::Absolute, ..s }]);
    assert_eq!(t.layout800().r(k[0]), (10.0, 10.0, 20.0, 20.0));
}

#[test]
fn insets_are_from_the_area_edges() {
    let s = Style { inset: PhysicalSides::new(Inset::px(5), Inset::px(10), Inset::px(5), Inset::px(10)), ..at(abs(), 2, 4, 1, 2) };
    let (t, _, k) = build(pg(), vec![s]);
    assert_eq!(t.layout800().r(k[0]), (110.0, 5.0, 180.0, 40.0));
}

#[test]
fn a_missing_line_is_auto() {
    let (t, _, k) = build(pg(), vec![at(abs(), 10, 11, 0, 0)]);
    assert_eq!(t.layout800().r(k[0]).2, 800.0);
}

#[test]
fn a_span_alone_is_two_auto_lines() {
    let (t, _, k) = build(pg(), vec![col_span(abs(), 2)]);
    assert_eq!(t.layout800().r(k[0]).2, 800.0);
}

#[test]
fn a_named_area_holds_an_absolute_box() {
    let c = Style { grid_template_areas: areas(&["a a b", "c c b"]), ..pg() };
    let s = Style { grid_column_start: GridLine::ident("b"), grid_column_end: GridLine::ident("b"), grid_row_start: GridLine::ident("b"), grid_row_end: GridLine::ident("b"), ..abs() };
    let (t, _, k) = build(c, vec![s]);
    assert_eq!(t.layout800().r(k[0]), (200.0, 0.0, 100.0, 100.0));
}

#[test]
fn absolute_children_are_not_placed() {
    let (t, _, k) = build(pg(), vec![abs(), sized(-1, 10)]);
    assert_eq!(t.layout800().r(k[1]).0, 0.0);
}

#[test]
fn static_position_in_a_positioned_grid_follows_justify_self() {
    let s = Style { position: Position::Absolute, ..js(als(sized(50, 20), SelfPosition::End), SelfPosition::End) };
    let (t, _, k) = build(pg(), vec![s]);
    // The content box is 800 x 100.
    assert_eq!(t.layout800().r(k[0]), (750.0, 80.0, 50.0, 20.0));
}

#[test]
fn static_position_in_a_plain_grid() {
    let c = g(&[tp(100)], &[tp(50)]);
    let s = Style { position: Position::Absolute, ..js(als(sized(100, 20), SelfPosition::End), SelfPosition::Center) };
    let mut t = T::root();
    let wrap = t.add(t.root, Style { position: Position::Relative, padding: pad(10), ..Style::default() });
    let gc = t.add(wrap, c);
    let a = t.add(gc, s);
    let l = t.layout800();
    // The grid's content box is 780 x 50 at (10, 10): centered 340 in, 30 down.
    assert_eq!(l.r(a), (350.0, 40.0, 100.0, 20.0));
    assert!(!l.child_of(wrap, a).in_flow);
}

#[test]
fn absolute_box_in_a_positioned_item() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[tp(50)]));
    let _ = t.add(c, sized(-1, -1));
    let item = t.add(c, Style { position: Position::Relative, ..Style::default() });
    let a = t.add(item, Style { position: Position::Absolute, inset: PhysicalSides::new(Inset::px(5), Inset::Auto, Inset::Auto, Inset::px(7)), ..sized(10, 10) });
    let l = t.layout800();
    assert_eq!(l.r(a), (107.0, 5.0, 10.0, 10.0));
    assert!(!l.child_of(item, a).in_flow);
}

#[test]
fn a_deeper_absolute_box_uses_its_grid_placement() {
    // Its containing block is the grid container, so its grid-placement properties name the
    // area there, though it is not a child.
    let mut t = T::root();
    let c = t.add(t.root, pg());
    let item = t.add(c, Style::default());
    let a = t.add(item, at(abs(), 3, 4, 2, 3));
    let l = t.layout800();
    assert_eq!(l.r(a), (200.0, 50.0, 100.0, 50.0));
    assert!(!l.child_of(c, a).in_flow);
}

#[test]
fn fixed_under_a_grid_goes_to_the_viewport() {
    let mut t = T::root();
    let c = t.add(t.root, pg());
    let item = t.add(c, Style::default());
    let f = t.add(item, Style { position: Position::Fixed, inset: PhysicalSides::new(Inset::Auto, Inset::px(0), Inset::px(0), Inset::Auto), ..sized(30, 20) });
    assert_eq!(t.layout800().r(f), (770.0, 580.0, 30.0, 20.0));
}

#[test]
fn absolute_boxes_survive_a_relayout_from_the_cache() {
    let mut t = T::root();
    let c = t.add(t.root, pg());
    let item = t.add(c, Style { position: Position::Relative, ..Style::default() });
    let a = t.add(item, Style { position: Position::Absolute, inset: PhysicalSides::new(Inset::px(3), Inset::Auto, Inset::Auto, Inset::px(4)), ..sized(10, 10) });
    let first = t.layout800();
    t.tree.set_style(t.root, Style { padding: pad(1), ..Style::default() });
    let second = t.layout800();
    assert_eq!(first.r(a), (4.0, 3.0, 10.0, 10.0));
    assert_eq!(second.r(a), (5.0, 4.0, 10.0, 10.0));
}
