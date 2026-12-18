//! Containment (css-contain-2 §3) and the containing blocks of positioned boxes it and the
//! host's reasons (a transform) make (css-position-3 §2.1). Numbers from the rules named
//! beside each.

mod common;
mod speed;
mod grid_util;
use common::*;
use grid_util::{g, tp};
use std::time::Instant;

fn contained(c: Contain) -> Style {
    Style { contain: c, ..Style::default() }
}

const LAYOUT: Contain = Contain { size: false, inline_size: false, layout: true, paint: false };
const PAINT: Contain = Contain { size: false, inline_size: false, layout: false, paint: true };
const SIZE: Contain = Contain { size: true, inline_size: false, layout: false, paint: false };
const INLINE_SIZE: Contain = Contain { size: false, inline_size: true, layout: false, paint: false };

// Layout and paint containment: an independent formatting context (§3.3 item 1, §3.5 item 4).

#[test]
fn layout_containment_keeps_the_childs_margin_inside() {
    let mut t = T::root();
    let a = t.add(t.root, contained(LAYOUT));
    let b = t.add(a, Style { height: Size::px(10), margin: mv(20, 0), ..Style::default() });
    let l = t.layout800();
    // No collapsing through a formatting context root: `a` at 0, `b` 20 inside it.
    assert_eq!(l.r(a), (0.0, 0.0, 800.0, 30.0));
    assert_eq!(l.r(b), (0.0, 20.0, 800.0, 10.0));
}

#[test]
fn paint_containment_holds_its_floats_and_avoids_others() {
    let mut t = T::root();
    let f = t.add(t.root, Style { float: Float::Left, width: Size::px(100), height: Size::px(50), ..Style::default() });
    let a = t.add(t.root, contained(PAINT));
    let inner = t.add(a, Style { float: Float::Left, width: Size::px(30), height: Size::px(40), ..Style::default() });
    let l = t.layout800();
    // A BFC root beside a float is narrowed by it (CSS 2.2 §9.5) and grows to hold its own
    // floats (§10.6.7).
    assert_eq!(l.r(f), (0.0, 0.0, 100.0, 50.0));
    assert_eq!(l.r(a), (100.0, 0.0, 700.0, 40.0));
    assert_eq!(l.r(inner), (100.0, 0.0, 30.0, 40.0));
}

#[test]
fn layout_containment_has_no_baseline() {
    // §3.3 item 7: "treated as having no baseline".
    let mut t = T::root();
    let a = t.add(t.root, contained(LAYOUT));
    t.add_text(a, text(10, 10, 20));
    let b = t.add(t.root, Style::default());
    t.add_text(b, text(10, 10, 20));
    let l = t.layout800();
    assert_eq!(l.child_of(t.root, a).fragment.first_baseline, None);
    assert_eq!(l.child_of(t.root, a).fragment.last_baseline, None);
    assert_eq!(l.child_of(t.root, b).fragment.first_baseline, Some(px(16)));
}

// Containing blocks of positioned boxes.

fn fixed_child(t: &mut T, parent: NodeId) -> NodeId {
    t.add(
        parent,
        Style {
            position: Position::Fixed,
            inset: PhysicalSides::new(Inset::px(5), Inset::Auto, Inset::Auto, Inset::px(7)),
            width: Size::px(10),
            height: Size::px(10),
            ..Style::default()
        },
    )
}

#[test]
fn layout_containment_is_the_containing_block_of_fixed_boxes() {
    // §3.3 item 4: "an absolute positioning containing block and a fixed positioning
    // containing block". Its padding box: the border is outside.
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(100), ..Style::default() });
    let a = t.add(t.root, Style { contain: LAYOUT, border_width: border(3), height: Size::px(50), ..Style::default() });
    let x = fixed_child(&mut t, a);
    let l = t.layout800();
    assert_eq!(l.r(x), (10.0, 108.0, 10.0, 10.0));
}

#[test]
fn a_transform_makes_the_containing_block_of_fixed_and_absolute_boxes() {
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(100), ..Style::default() });
    let a = t.add(t.root, Style { contains_fixed: true, height: Size::px(50), ..Style::default() });
    let x = fixed_child(&mut t, a);
    let y = t.add(
        a,
        Style { position: Position::Absolute, inset: PhysicalSides::new(Inset::Auto, Inset::Auto, Inset::px(0), Inset::px(0)), height: Size::px(4), width: Size::px(4), ..Style::default() },
    );
    let l = t.layout800();
    assert_eq!(l.r(x), (7.0, 105.0, 10.0, 10.0));
    // bottom: 0 in the 50 px box at 100.
    assert_eq!(l.r(y), (0.0, 146.0, 4.0, 4.0));
}

#[test]
fn a_fixed_box_inside_a_positioned_box_without_containment_still_goes_to_the_viewport() {
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(100), ..Style::default() });
    let a = t.add(t.root, Style { position: Position::Relative, height: Size::px(50), ..Style::default() });
    let x = fixed_child(&mut t, a);
    let l = t.layout800();
    assert_eq!(l.r(x), (7.0, 5.0, 10.0, 10.0));
}

#[test]
fn a_grid_with_a_transform_places_a_fixed_child_in_its_area() {
    // css-grid-2 §10.1: the grid is its containing block, so its grid area is.
    let mut t = T::root();
    let gr = t.add(t.root, Style { contains_fixed: true, ..g(&[tp(100), tp(200)], &[tp(30)]) });
    let x = t.add(
        gr,
        Style {
            position: Position::Fixed,
            grid_column_start: GridLine::Line(2, None),
            inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::Auto, Inset::px(0)),
            width: Size::px(10),
            height: Size::px(10),
            ..Style::default()
        },
    );
    let l = t.layout800();
    assert_eq!(l.r(x), (100.0, 0.0, 10.0, 10.0));
}

#[test]
fn layout_containment_on_a_table_row_does_nothing() {
    // §3.3: no effect on "an internal table box other than table-cell": the row is no
    // containing block, so a fixed box in its cell goes to the viewport; on the cell it is one.
    for (on_row, expect) in [(true, (7.0, 5.0, 10.0, 10.0)), (false, (7.0, 105.0, 10.0, 10.0))] {
        let mut t = T::root();
        t.add(t.root, Style { height: Size::px(100), ..Style::default() });
        let tb = t.add(t.root, Style { display_inner: DisplayInner::Table, ..Style::default() });
        let row = t.add(tb, Style { table_part: TablePart::Row, contain: if on_row { LAYOUT } else { Contain::NONE }, ..Style::default() });
        let cell = t.add(row, Style { table_part: TablePart::Cell, contain: if on_row { Contain::NONE } else { LAYOUT }, ..Style::default() });
        t.add(cell, Style { height: Size::px(30), width: Size::px(40), ..Style::default() });
        let x = fixed_child(&mut t, cell);
        fix_up_tables(&mut t.tree, t.root);
        let l = t.layout800();
        assert_eq!(l.r(x), expect, "contain on the row: {on_row}");
    }
}

// Size containment (§3.1) and contain-intrinsic-size (css-sizing-4 §6.2).

#[test]
fn size_containment_sizes_the_box_as_if_empty() {
    let mut t = T::root();
    let a = t.add(t.root, contained(SIZE));
    let b = t.add(a, Style { height: Size::px(50), ..Style::default() });
    let after = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 800.0, 0.0));
    // Its content is still laid out, overflowing it.
    assert_eq!(l.r(b), (0.0, 0.0, 800.0, 50.0));
    assert_eq!(l.r(after), (0.0, 0.0, 800.0, 10.0));
}

#[test]
fn size_containment_with_an_explicit_intrinsic_size_padding_and_min_height() {
    let mut t = T::root();
    let a = t.add(t.root, Style { contain: SIZE, contain_intrinsic_height: Some(px(30)), padding: pad(5), ..Style::default() });
    t.add(a, Style { height: Size::px(500), ..Style::default() });
    let c = t.add(t.root, Style { contain: SIZE, contain_intrinsic_height: Some(px(30)), min_height: Size::px(60), ..Style::default() });
    let d = t.add(t.root, Style { contain: SIZE, contain_intrinsic_height: Some(px(30)), max_height: Size::px(20), ..Style::default() });
    let e = t.add(t.root, Style { contain: SIZE, contain_intrinsic_height: Some(px(30)), height: Size::px(7), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a).3, 40.0);
    assert_eq!(l.r(c).3, 60.0);
    assert_eq!(l.r(d).3, 20.0);
    // A definite height wins: the explicit size is only what the content would give.
    assert_eq!(l.r(e).3, 7.0);
}

#[test]
fn a_size_contained_float_shrinks_to_its_explicit_width() {
    let mut t = T::root();
    let f = t.add(t.root, Style { float: Float::Left, contain: SIZE, ..Style::default() });
    t.add_text(f, text(100, 300, 20));
    let g2 = t.add(t.root, Style { float: Float::Left, contain: SIZE, contain_intrinsic_width: Some(px(50)), ..Style::default() });
    t.add_text(g2, text(100, 300, 20));
    let l = t.layout800();
    assert_eq!(l.r(f), (0.0, 0.0, 0.0, 0.0));
    assert_eq!(l.r(g2), (0.0, 0.0, 50.0, 0.0));
}

#[test]
fn inline_size_containment_keeps_the_content_height() {
    let mut t = T::root();
    let f = t.add(t.root, Style { float: Float::Left, contain: INLINE_SIZE, ..Style::default() });
    t.add_text(f, text(100, 300, 20));
    let l = t.layout800();
    // Width as if empty (0); the text still sets the height (one line box of 20).
    assert_eq!(l.r(f).2, 0.0);
    assert_eq!(l.r(f).3, 20.0);
}

#[test]
fn a_size_contained_grid_keeps_its_fixed_tracks() {
    let mut t = T::root();
    let gr = t.add(t.root, Style { float: Float::Left, contain: SIZE, ..g(&[tp(100), tp(100)], &[tp(30)]) });
    t.add(gr, Style { width: Size::px(400), height: Size::px(400), ..Style::default() });
    let l = t.layout800();
    // As if empty: two 100 px columns and one 30 px row.
    assert_eq!(l.r(gr), (0.0, 0.0, 200.0, 30.0));
}

#[test]
fn a_size_contained_flex_container_is_empty_sized() {
    let mut t = T::root();
    let fx = t.add(t.root, Style { display_inner: DisplayInner::Flex, contain: SIZE, float: Float::Left, ..Style::default() });
    t.add(fx, Style { width: Size::px(80), height: Size::px(40), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(fx), (0.0, 0.0, 0.0, 0.0));
}

#[test]
fn a_size_contained_image_has_no_natural_size_or_ratio() {
    let mut t = T::root();
    let a = t.add_replaced(t.root, contained(SIZE), NaturalSize::px(100, 50));
    let b = t.add_replaced(
        t.root,
        Style { contain: SIZE, contain_intrinsic_width: Some(px(40)), contain_intrinsic_height: Some(px(20)), ..Style::default() },
        NaturalSize::px(100, 50),
    );
    let c = t.add_replaced(
        t.root,
        Style { contain: SIZE, contain_intrinsic_width: Some(px(40)), contain_intrinsic_height: Some(px(20)), width: Size::px(80), ..Style::default() },
        NaturalSize::px(100, 50),
    );
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 0.0, 0.0));
    assert_eq!(l.r(b), (0.0, 0.0, 40.0, 20.0));
    // No ratio: the height stays the explicit 20, not 80 / 2.
    assert_eq!(l.r(c), (0.0, 20.0, 80.0, 20.0));
}

#[test]
fn size_containment_on_a_table_does_nothing() {
    // §3.1: no effect "if its inner display type is table".
    let mut t = T::root();
    let tb = t.add(t.root, Style { display_inner: DisplayInner::Table, contain: SIZE, ..Style::default() });
    let row = t.add(tb, Style { table_part: TablePart::Row, ..Style::default() });
    let cell = t.add(row, Style { table_part: TablePart::Cell, ..Style::default() });
    t.add(cell, Style { height: Size::px(30), width: Size::px(40), ..Style::default() });
    fix_up_tables(&mut t.tree, t.root);
    let l = t.layout800();
    assert_eq!(l.r(tb).3, 30.0);
}

#[test]
fn size_contained_boxes_beside_a_float_and_relaid_out_stay_the_same() {
    // The phases leave nothing behind: a second layout after a change gives the same.
    let mut t = T::root();
    t.add(t.root, Style { float: Float::Left, width: Size::px(100), height: Size::px(50), ..Style::default() });
    let a = t.add(t.root, Style { contain: SIZE, contain_intrinsic_height: Some(px(25)), ..Style::default() });
    let b = t.add(a, Style { height: Size::px(70), ..Style::default() });
    let first = t.layout800();
    let (ra, rb) = (first.r(a), first.r(b));
    assert_eq!(ra, (0.0, 0.0, 800.0, 25.0));
    t.tree.set_style(b, Style { height: Size::px(90), ..Style::default() });
    let second = t.layout800();
    assert_eq!(second.r(a), ra);
    assert_eq!(second.r(b), (rb.0, rb.1, rb.2, 90.0));
}

#[test]
fn five_thousand_size_contained_boxes_stay_linear() {
    speed::grows_linearly(5_000, |n| {
        let mut t = T::root();
        for _ in 0..n {
            let a = t.add(t.root, Style { contain: Contain::STRICT, contain_intrinsic_height: Some(px(2)), ..Style::default() });
            t.add_text(a, text(10, 10, 20));
        }
        let start = Instant::now();
        let l = t.layout800();
        let took = start.elapsed().as_secs_f64();
        assert_eq!(l.r(t.root).3, 2.0 * n as f64);
        took
    });
}
