//! Subgrids (css-grid-2 §9): the tracks of a subgridded axis are the parent's, its items take
//! part in the parent's track sizing (with the subgrid's margin, border and padding at its
//! edges and half the gap difference inside as extra margin), line names come from the
//! parent and from the subgrid's own list, and the subgrid has no implicit tracks there.

mod common;
mod grid_util;
use common::*;
use grid_util::*;

fn sub_cols(names: Vec<TrackComponent>) -> Style {
    Style { grid_template_columns: GridTemplate::subgrid(names), ..grid() }
}

fn sub_rows() -> Style {
    Style { grid_template_rows: GridTemplate::subgrid(vec![]), ..grid() }
}

#[test]
fn subgrid_items_size_the_parent_tracks() {
    let mut t = T::root();
    let c = t.add(t.root, jc(g(&[tp(100), AUTO, tp(100)], &[]), ContentPosition::Start));
    let s = t.add(c, at(sub_cols(vec![]), 1, 4, 0, 0));
    let a = t.add(s, sized(-1, 10));
    let b = text_item(&mut t, s, Style::default(), 200, 200, 10);
    let d = t.add(s, sized(-1, 10));
    let after = t.add(c, at(sized(-1, 10), 3, 4, 2, 3));
    let l = t.layout800();
    assert_eq!(l.r(s), (0.0, 0.0, 400.0, 10.0));
    assert_eq!((l.r(a).0, l.r(a).2), (0.0, 100.0));
    assert_eq!((l.r(b).0, l.r(b).2), (100.0, 200.0));
    assert_eq!((l.r(d).0, l.r(d).2), (300.0, 100.0));
    assert_eq!(l.r(after).0, 300.0);
}

#[test]
fn subgrid_padding_is_extra_margin_for_edge_items() {
    let mut t = T::root();
    let c = t.add(t.root, jc(g(&[AUTO, AUTO], &[]), ContentPosition::Start));
    let pl = PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::px(20));
    let s = t.add(c, at(Style { padding: pl, ..sub_cols(vec![]) }, 1, 3, 0, 0));
    let a = text_item(&mut t, s, Style::default(), 100, 100, 10);
    let b = text_item(&mut t, s, Style::default(), 50, 50, 10);
    let l = t.layout800();
    // Column 1 is 100 + 20: "acts as if it has an additional 100px of ... margin".
    assert_eq!(l.r(s).2, 170.0);
    assert_eq!((l.r(a).0, l.r(a).2), (20.0, 100.0));
    assert_eq!((l.r(b).0, l.r(b).2), (120.0, 50.0));
}

#[test]
fn subgrid_takes_the_parents_line_names() {
    let c = Style {
        grid_template_columns: list(vec![names(&["a"]), tr(tp(100)), names(&["b"]), tr(tp(100)), names(&["c"]), tr(tp(100))]),
        ..grid()
    };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let s = t.add(c, at(sub_cols(vec![]), 1, 4, 0, 0));
    let x = t.add(s, Style { grid_column_start: GridLine::ident("b"), grid_column_end: GridLine::ident("c"), ..Style::default() });
    let l = t.layout800();
    assert_eq!((l.r(x).0, l.r(x).2), (100.0, 100.0));
}

#[test]
fn subgrid_line_numbers_start_at_its_own_first_line() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100), tp(100)], &[]));
    let s = t.add(c, at(sub_cols(vec![]), 2, 4, 0, 0));
    let x = t.add(s, at(Style::default(), 2, 3, 0, 0));
    let l = t.layout800();
    assert_eq!((l.r(x).0, l.r(x).2), (200.0, 100.0));
}

#[test]
fn subgrid_own_line_names_are_added() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100), tp(100)], &[]));
    let s = t.add(c, at(sub_cols(vec![names(&["x"]), names(&["y"]), names(&["z"]), names(&["w"])]), 1, 4, 0, 0));
    let x = t.add(s, Style { grid_column_start: GridLine::ident("y"), grid_column_end: GridLine::ident("z"), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(x).0, 100.0);
}

#[test]
fn subgrid_auto_fill_names_fill_its_span() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100), tp(100)], &[]));
    let s = t.add(c, at(sub_cols(vec![repeat(RepeatCount::AutoFill, vec![names(&["n"])])]), 1, 4, 0, 0));
    let x = t.add(s, Style { grid_column_start: GridLine::named(3, "n"), ..Style::default() });
    assert_eq!(t.layout800().r(x).0, 200.0);
}

#[test]
fn subgrid_span_comes_from_its_line_names() {
    // "If it has an automatic grid span, then its used grid span is taken from the number of
    // explicit tracks specified for that axis by its 'grid-template-*' properties".
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100), tp(100)], &[]));
    let s = t.add(c, sub_cols(vec![names(&["a"]), names(&["b"]), names(&["c"])]));
    t.add(s, sized(-1, 10));
    let next = t.add(c, sized(-1, 10));
    let l = t.layout800();
    assert_eq!(l.r(s).2, 200.0);
    assert_eq!(l.r(next).0, 200.0);
}

#[test]
fn subgrid_items_are_clamped_to_its_tracks() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100), tp(100)], &[]));
    let s = t.add(c, at(sub_cols(vec![]), 1, 3, 0, 0));
    let x = t.add(s, at(Style::default(), 5, 6, 0, 0));
    let l = t.layout800();
    assert_eq!((l.r(x).0, l.r(x).2), (100.0, 100.0));
}

#[test]
fn subgrid_rows_share_the_parent_rows() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    let s = t.add(c, at(sub_rows(), 1, 2, 1, 3));
    let a = t.add(s, sized(-1, 30));
    let b = t.add(s, sized(-1, 50));
    let side = t.add(c, at(sized(-1, 10), 2, 3, 2, 3));
    let l = t.layout800();
    assert_eq!((l.r(a).1, l.r(b).1), (0.0, 30.0));
    assert_eq!(l.r(side).1, 30.0);
    assert_eq!(l.r(s).3, 80.0);
}

#[test]
fn subgrid_gap_zero_meets_the_parent_gap_halfway() {
    // Parent 100 | 20 | 100; the subgrid's gap 0 puts its line in the middle of the gutter:
    // "as if it had a -10px right margin".
    let mut t = T::root();
    let c = t.add(t.root, gaps(g(&[tp(100), tp(100)], &[]), 20, 0));
    let s = t.add(c, at(sub_cols(vec![]), 1, 3, 0, 0));
    let a = t.add(s, sized(-1, 10));
    let b = t.add(s, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(a).2), (0.0, 110.0));
    assert_eq!((l.r(b).0, l.r(b).2), (110.0, 110.0));
}

#[test]
fn subgrid_normal_gap_is_the_parents() {
    let mut t = T::root();
    let c = t.add(t.root, gaps(g(&[tp(100), tp(100)], &[]), 20, 0));
    let s = t.add(c, at(Style { column_gap_normal: true, ..sub_cols(vec![]) }, 1, 3, 0, 0));
    let a = t.add(s, sized(-1, 10));
    let b = t.add(s, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(a).2), (0.0, 100.0));
    assert_eq!((l.r(b).0, l.r(b).2), (120.0, 100.0));
}

#[test]
fn nested_subgrids_reach_the_top_grid() {
    let mut t = T::root();
    let c = t.add(t.root, jc(g(&[tp(100), AUTO, tp(100)], &[]), ContentPosition::Start));
    let s1 = t.add(c, at(sub_cols(vec![]), 1, 4, 0, 0));
    let s2 = t.add(s1, at(sub_cols(vec![]), 2, 4, 0, 0));
    let x = text_item(&mut t, s2, Style::default(), 150, 150, 10);
    let y = t.add(s2, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(x).0, l.r(x).2), (100.0, 150.0));
    assert_eq!(l.r(y).0, 250.0);
}

#[test]
fn subgrid_in_rows_keeps_its_own_columns() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(300)], &[]));
    let s = t.add(c, at(Style { grid_template_columns: GridTemplate::sizes(&[tp(50), fr(1.0)]), ..sub_rows() }, 1, 2, 1, 3));
    let a = t.add(s, sized(-1, 20));
    let b = t.add(s, sized(-1, 20));
    let d = t.add(s, sized(-1, 40));
    let l = t.layout800();
    assert_eq!((l.r(b).0, l.r(b).2), (50.0, 250.0));
    assert_eq!(l.r(d).1, 20.0);
    assert_eq!(l.r(a).1, 0.0);
    assert_eq!(l.r(s).3, 60.0);
}

#[test]
fn subgrid_ignores_its_own_width() {
    // "the subgrid is always stretched in its subgridded dimension(s) ... as are any specified
    // width/height constraints".
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    let s = t.add(c, at(Style { width: Size::px(30), ..sub_cols(vec![]) }, 1, 3, 0, 0));
    t.add(s, sized(-1, 10));
    assert_eq!(t.layout800().r(s).2, 200.0);
}

#[test]
fn subgrid_ignores_its_min_and_max_sizes() {
    // "... as are any specified width/height constraints" (WPT subgrid-stretch): min and max
    // sizes too, in the subgridded axis only.
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[tp(100)]));
    let s1 = t.add(c, at(Style { max_width: Size::px(50), max_height: Size::px(40), ..sub_cols(vec![]) }, 1, 3, 1, 2));
    let l = t.layout800();
    // Columns subgridded: max-width ignored; rows not: max-height holds.
    assert_eq!((l.r(s1).2, l.r(s1).3), (200.0, 40.0));
    let mut t2 = T::root();
    let c2 = t2.add(t2.root, g(&[tp(100)], &[tp(100)]));
    let s2 = t2.add(c2, Style { min_height: Size::px(150), min_width: Size::px(150), ..sub_rows() });
    let l2 = t2.layout800();
    // Rows subgridded: min-height ignored; columns not: min-width holds.
    assert_eq!((l2.r(s2).2, l2.r(s2).3), (150.0, 100.0));
}

#[test]
fn subgrid_without_a_parent_grid_is_a_plain_grid() {
    let mut t = T::root();
    let s = t.add(t.root, sub_cols(vec![]));
    let a = t.add(s, sized(-1, 10));
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 800.0, 10.0));
}

#[test]
fn a_subgrids_own_areas_name_lines_in_its_subgridded_axis() {
    // WPT subgrid/line-names-014: a 2×2 grid of 50px; a subgrid of its columns spanning both,
    // its own rows 50px 50px and areas "item item" / "item item", holding the same again; the
    // item at `grid-area: item` fills the inner one: 100×100.
    let areas = || Some(std::sync::Arc::new(GridAreas::parse(&["item item", "item item"]).unwrap()));
    let mut t = T::root();
    let root = t.add(t.root, Style { width: Size::px(100), height: Size::px(100), ..g(&[tp(50), tp(50)], &[tp(50), tp(50)]) });
    let sub = |t: &mut T, p| {
        t.add(p, Style {
            grid_template_columns: GridTemplate::subgrid(vec![]),
            grid_template_rows: GridTemplate::sizes(&[tp(50), tp(50)]),
            grid_column_end: GridLine::span(2),
            grid_row_end: GridLine::span(2),
            grid_template_areas: areas(),
            ..grid()
        })
    };
    let s1 = sub(&mut t, root);
    let s2 = sub(&mut t, s1);
    let it = t.add(s2, Style { grid_row_start: GridLine::ident("item"), grid_column_start: GridLine::ident("item"), grid_row_end: GridLine::ident("item"), grid_column_end: GridLine::ident("item"), ..Style::default() });
    let l = t.layout800();
    assert_eq!((l.r(it).2, l.r(it).3), (100.0, 100.0));
}

#[test]
fn an_empty_subgrids_padding_still_widens_its_edge_tracks() {
    // WPT subgrid-no-items-on-edges-001: "This extra layer of margin accumulates through
    // multiple levels of subgrids", and a subgrid with no item at an edge still carries it
    // (as if a hypothetical empty item were there): an empty subgrid with padding 20 / 30 over
    // columns auto auto, in a shrink-to-fit grid, is 50 wide; nested in another, 100.
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::MaxContent, ..g(&[AUTO, AUTO], &[]) });
    let p = PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::px(30), LengthPercentage::ZERO, LengthPercentage::px(20));
    let s = t.add(c, at(Style { padding: p, ..sub_cols(vec![]) }, 1, 3, 0, 0));
    let inner = t.add(s, at(Style { padding: p, ..sub_cols(vec![]) }, 1, 3, 0, 0));
    let l = t.layout800();
    assert_eq!((l.r(c).2, l.r(s).2, l.r(inner).2), (100.0, 100.0, 50.0));
}

#[test]
fn a_subgrid_gap_wider_than_its_tracks_keeps_its_lines_inside_the_area() {
    // WPT subgrid-own-column-gap-does-not-inflate-intrinsic-width: parent 30 | 30 | 30 (no gap),
    // a subgrid over all three with a 100px gap. Each inner track would lose 50 on each gapped
    // side, past its own other edge: it keeps its start and is 0 wide, and no line passes the
    // subgrid's edge: an item over the whole subgrid is the area's 90, one in the middle track
    // 0 wide at 30 + 50.
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(30), tp(30), tp(30)], &[]));
    let s = t.add(c, at(gaps(sub_cols(vec![]), 100, 0), 1, 4, 0, 0));
    let all = t.add(s, at(sized(-1, 10), 1, 4, 0, 0));
    let mid = t.add(s, at(sized(-1, 10), 2, 3, 0, 0));
    let l = t.layout800();
    assert_eq!((l.r(all).0, l.r(all).2), (0.0, 90.0));
    assert_eq!((l.r(mid).0, l.r(mid).2), (80.0, 0.0));
}

#[test]
fn a_track_a_wide_gap_closes_keeps_its_start_even_past_the_subgrid() {
    // WPT subgrid/grid-gap-012: parent 100 | 100 | 100, a subgrid over all three with a 250px
    // gap. Tracks 2 and 3 start at 100 + 125 and 200 + 125, the last past the subgrid's own
    // 300: 100px items there sit at 225 and 325.
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(300), ..g(&[tp(100), tp(100), tp(100)], &[]) });
    let s = t.add(c, at(gaps(sub_cols(vec![]), 250, 0), 1, 4, 0, 0));
    let b = t.add(s, at(sized(100, 10), 2, 3, 0, 0));
    let d = t.add(s, at(sized(100, 10), 3, 4, 0, 0));
    let l = t.layout800();
    assert_eq!((l.r(b).0, l.r(d).0), (225.0, 325.0));
}
