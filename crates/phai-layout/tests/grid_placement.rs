//! Placement (css-grid-2 §7-§8): lines, spans, names, areas, the implicit grid, and the grid
//! item placement algorithm (§8.5) in sparse and dense packing, by rows and by columns.

mod common;
mod grid_util;
use common::*;
use grid_util::*;

fn g3() -> Style {
    g(&[tp(100), tp(100), tp(100)], &[tp(50), tp(50), tp(50)])
}

#[test]
fn explicit_lines() {
    let (t, _, k) = build(g3(), vec![at(Style::default(), 2, 3, 2, 3)]);
    assert_eq!(t.layout800().r(k[0]), (100.0, 50.0, 100.0, 50.0));
}

#[test]
fn negative_lines_count_from_the_end() {
    let (t, _, k) = build(g3(), vec![at(Style::default(), -2, -1, 1, 2)]);
    assert_eq!(t.layout800().r(k[0]).0, 200.0);
}

#[test]
fn span_from_a_start_line() {
    let (t, _, k) = build(g3(), vec![col_span(at(Style::default(), 1, 0, 1, 2), 2)]);
    assert_eq!(t.layout800().r(k[0]).2, 200.0);
}

#[test]
fn span_back_from_an_end_line() {
    let s = Style { grid_column_start: GridLine::span(2), grid_column_end: GridLine::line(4), ..Style::default() };
    let (t, _, k) = build(g3(), vec![s]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (100.0, 200.0));
}

#[test]
fn swapped_lines() {
    // "If the start line is further end-ward than the end line, swap the two lines."
    let (t, _, k) = build(g3(), vec![at(Style::default(), 3, 1, 1, 2)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (0.0, 200.0));
}

#[test]
fn equal_lines_drop_the_end() {
    // "If the start line is equal to the end line, remove the end line."
    let (t, _, k) = build(g3(), vec![at(Style::default(), 2, 2, 1, 2)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (100.0, 100.0));
}

#[test]
fn two_spans_keep_the_start_one() {
    let s = Style { grid_column_start: GridLine::span(2), grid_column_end: GridLine::span(3), ..Style::default() };
    let (t, _, k) = build(g3(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).2, 200.0);
}

#[test]
fn a_named_span_alone_is_a_span_of_one() {
    let s = Style { grid_column_start: GridLine::span_named(2, "x"), ..Style::default() };
    let (t, _, k) = build(g3(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).2, 100.0);
}

#[test]
fn implicit_columns_after_the_explicit_grid() {
    let c = jc(g(&[tp(100), tp(100)], &[]), ContentPosition::Start);
    let (t, _, k) = build(c, vec![at(sized(50, 10), 4, 0, 1, 0), sized(-1, 10)]);
    let l = t.layout800();
    // Column 3 is empty (auto, 0), column 4 holds the item.
    assert_eq!(l.r(k[0]).0, 200.0);
    assert_eq!(l.r(k[1]).0, 0.0);
}

#[test]
fn implicit_columns_before_the_explicit_grid() {
    // Line -4 of a two-track grid (lines -3..-1) is one before line 1: an implicit column
    // comes first.
    let c = jc(g(&[tp(100), tp(100)], &[]), ContentPosition::Start);
    let (t, _, k) = build(c, vec![at(sized(50, 10), -4, -3, 1, 0), at(sized(-1, 10), 1, 0, 1, 0)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).0, 0.0);
    assert_eq!((l.r(k[1]).0, l.r(k[1]).2), (50.0, 100.0));
}

#[test]
fn implicit_tracks_before_repeat_the_auto_pattern_backward() {
    // "grid-auto-columns: 10px 20px": the column next to the explicit grid is 20, then 10.
    let c = Style { grid_auto_columns: AutoTracks::new(&[tp(10), tp(20)]), ..g(&[tp(100)], &[]) };
    let first = Style { grid_column_start: GridLine::line(-4), grid_column_end: GridLine::line(-3), ..Style::default() };
    let (t, _, k) = build(c, vec![first, at(Style::default(), 1, 0, 1, 0)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (0.0, 10.0));
    assert_eq!(l.r(k[1]).0, 30.0);
}

#[test]
fn named_lines() {
    let c = Style {
        grid_template_columns: list(vec![names(&["a"]), tr(tp(100)), names(&["b"]), tr(tp(100)), names(&["c"])]),
        ..grid()
    };
    let s = Style { grid_column_start: GridLine::ident("b"), grid_column_end: GridLine::ident("c"), ..Style::default() };
    let (t, _, k) = build(c, vec![s]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (100.0, 100.0));
}

#[test]
fn the_nth_line_of_a_name_in_a_repeat() {
    // repeat(3, [x] 100px): x is lines 1, 2, 3.
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::Count(3), vec![names(&["x"]), tr(tp(100))])]), ..grid() };
    let s = Style { grid_column_start: GridLine::named(2, "x"), grid_column_end: GridLine::named(3, "x"), ..Style::default() };
    let (t, _, k) = build(c, vec![s]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (100.0, 100.0));
}

#[test]
fn names_of_adjoining_repeats_merge() {
    // "repeat(2, [a] 1fr [b]) is equivalent to [a] 1fr [b a] 1fr [b]": the second a is line 2.
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::Count(2), vec![names(&["a"]), tr(tp(100)), names(&["b"])])]), ..grid() };
    let s = Style { grid_column_start: GridLine::named(2, "a"), grid_column_end: GridLine::named(2, "b"), ..Style::default() };
    let (t, _, k) = build(c, vec![s]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (100.0, 100.0));
}

#[test]
fn negative_named_line_counts_from_the_end() {
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::Count(3), vec![names(&["x"]), tr(tp(100))])]), ..grid() };
    let s = Style { grid_column_start: GridLine::named(-1, "x"), ..Style::default() };
    let (t, _, k) = build(c, vec![s]);
    assert_eq!(t.layout800().r(k[0]).0, 200.0);
}

#[test]
fn a_missing_name_is_an_implicit_line() {
    // "If not enough lines with that name exist, all implicit grid lines are assumed to have
    // that name": foo is the first implicit line after the explicit grid (line 4 of a
    // two-track grid), so column 3 stays empty.
    let c = jc(g(&[tp(100), tp(100)], &[]), ContentPosition::Start);
    let s = Style { grid_column_start: GridLine::ident("foo"), ..sized(30, 10) };
    let (t, _, k) = build(c, vec![s, at(sized(40, 10), 3, 4, 2, 3)]);
    let l = t.layout800();
    assert_eq!(l.r(k[1]).0, 200.0);
    assert_eq!(l.r(k[0]).0, 240.0);
}

#[test]
fn span_to_a_named_line() {
    // [x] 100px 100px [x] 100px [x]: from line 1, span x reaches line 3.
    let c = Style {
        grid_template_columns: list(vec![names(&["x"]), tr(tp(100)), tr(tp(100)), names(&["x"]), tr(tp(100)), names(&["x"])]),
        ..grid()
    };
    let s = Style { grid_column_start: GridLine::line(1), grid_column_end: GridLine::span_named(1, "x"), ..Style::default() };
    let (t, _, k) = build(c, vec![s]);
    assert_eq!(t.layout800().r(k[0]).2, 200.0);
}

#[test]
fn named_span_back_to_a_named_line() {
    let c = Style {
        grid_template_columns: list(vec![names(&["x"]), tr(tp(100)), tr(tp(100)), names(&["x"]), tr(tp(100)), names(&["x"])]),
        ..grid()
    };
    let s = Style { grid_column_start: GridLine::span_named(2, "x"), grid_column_end: GridLine::line(4), ..Style::default() };
    let (t, _, k) = build(c, vec![s]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (0.0, 300.0));
}

#[test]
fn template_areas_place_by_name() {
    let c = Style { grid_template_areas: areas(&["a a b", "c c b"]), ..g(&[tp(100), tp(100), tp(100)], &[tp(50), tp(50)]) };
    let area = |n: &str| Style {
        grid_column_start: GridLine::ident(n),
        grid_column_end: GridLine::ident(n),
        grid_row_start: GridLine::ident(n),
        grid_row_end: GridLine::ident(n),
        ..Style::default()
    };
    let (t, _, k) = build(c, vec![area("b"), area("c"), area("a")]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (200.0, 0.0, 100.0, 100.0));
    assert_eq!(l.r(k[1]), (0.0, 50.0, 200.0, 50.0));
    assert_eq!(l.r(k[2]), (0.0, 0.0, 200.0, 50.0));
}

#[test]
fn template_areas_make_explicit_tracks() {
    // Three columns from the areas, sized by grid-auto-columns: auto, which stretch.
    let c = Style { grid_template_areas: areas(&["a b c"]), ..grid() };
    let (t, _, k) = build_n(c, 4);
    let l = t.layout800();
    assert!((l.r(k[2]).0 - 1600.0 / 3.0).abs() < 0.02);
    assert_eq!(l.r(k[3]).0, 0.0);
    assert!(l.r(k[3]).1 > 0.0);
}

#[test]
fn area_names_are_line_names() {
    // "four implicitly-assigned line names are created: two named foo-start ... two named
    // foo-end"
    let c = Style { grid_template_areas: areas(&[". foo foo"]), ..g(&[tp(100), tp(100), tp(100)], &[]) };
    let s = Style { grid_column_start: GridLine::named(1, "foo-start"), grid_column_end: GridLine::named(1, "foo-end"), ..Style::default() };
    let (t, _, k) = build(c, vec![s]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (100.0, 200.0));
}

#[test]
fn explicit_start_name_wins_over_the_area() {
    // A line explicitly named foo-start is found first by grid-column-start: foo.
    let c = Style {
        grid_template_areas: areas(&[". . foo"]),
        grid_template_columns: list(vec![tr(tp(100)), names(&["foo-start"]), tr(tp(100)), tr(tp(100))]),
        ..grid()
    };
    let s = Style { grid_column_start: GridLine::ident("foo"), ..Style::default() };
    let (t, _, k) = build(c, vec![s]);
    assert_eq!(t.layout800().r(k[0]).0, 100.0);
}

#[test]
fn sparse_auto_placement_never_goes_back() {
    let c = g(&[tp(100), tp(100), tp(100)], &[]);
    let (t, _, k) = build(c, vec![col_span(sized(-1, 10), 2), col_span(sized(-1, 10), 2), sized(-1, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[1]).0, l.r(k[1]).1), (0.0, 10.0));
    assert_eq!((l.r(k[2]).0, l.r(k[2]).1), (200.0, 10.0));
}

#[test]
fn dense_auto_placement_fills_holes() {
    let c = Style { grid_auto_flow: GridAutoFlow { column: false, dense: true }, ..g(&[tp(100), tp(100), tp(100)], &[]) };
    let (t, _, k) = build(c, vec![col_span(sized(-1, 10), 2), col_span(sized(-1, 10), 2), sized(-1, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[2]).0, l.r(k[2]).1), (200.0, 0.0));
}

#[test]
fn column_flow_fills_columns_first() {
    let c = Style { grid_auto_flow: GridAutoFlow { column: true, dense: false }, ..g(&[], &[tp(50), tp(50)]) };
    let c = jc(Style { grid_auto_columns: AutoTracks::new(&[tp(100)]), ..c }, ContentPosition::Start);
    let (t, _, k) = build(c, vec![Style::default(), Style::default(), Style::default()]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).1), (0.0, 0.0));
    assert_eq!((l.r(k[1]).0, l.r(k[1]).1), (0.0, 50.0));
    assert_eq!((l.r(k[2]).0, l.r(k[2]).1), (100.0, 0.0));
}

#[test]
fn items_locked_to_a_row_are_placed_before_auto_ones() {
    // Step 2 places the row-1 item in column 1; the auto item then goes after it.
    let c = g(&[tp(100), tp(100), tp(100)], &[]);
    let (t, _, k) = build(c, vec![sized(-1, 10), at(sized(-1, 10), 0, 0, 1, 2)]);
    let l = t.layout800();
    assert_eq!(l.r(k[1]).0, 0.0);
    assert_eq!((l.r(k[0]).0, l.r(k[0]).1), (100.0, 0.0));
}

#[test]
fn items_locked_to_a_row_in_sparse_go_past_earlier_ones() {
    let c = g(&[tp(100), tp(100), tp(100)], &[]);
    let (t, _, k) = build(c, vec![at(sized(-1, 10), 3, 4, 1, 2), at(sized(-1, 10), 0, 0, 1, 2)]);
    // "past any grid items previously placed in this row by this step": column 1 is free but
    // the first item here took column 3 in step 1, not step 2, so column 1 it is.
    assert_eq!(t.layout800().r(k[1]).0, 0.0);
}

#[test]
fn a_column_before_the_cursor_moves_to_the_next_row() {
    // "If this is less than the previous column position of the cursor, increment the row
    // position by 1."
    let c = g(&[tp(100), tp(100), tp(100)], &[]);
    let (t, _, k) = build(c, vec![at(sized(-1, 10), 2, 3, 0, 0), at(sized(-1, 10), 1, 2, 0, 0)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).1), (100.0, 0.0));
    assert_eq!((l.r(k[1]).0, l.r(k[1]).1), (0.0, 10.0));
}

#[test]
fn a_column_before_the_cursor_in_dense_starts_over() {
    let c = Style { grid_auto_flow: GridAutoFlow { column: false, dense: true }, ..g(&[tp(100), tp(100), tp(100)], &[]) };
    let (t, _, k) = build(c, vec![at(sized(-1, 10), 2, 3, 0, 0), at(sized(-1, 10), 1, 2, 0, 0)]);
    assert_eq!(t.layout800().r(k[1]).1, 0.0);
}

#[test]
fn order_changes_placement() {
    let c = g(&[tp(100), tp(100)], &[]);
    let (t, _, k) = build(c, vec![Style { order: 1, ..sized(-1, 10) }, sized(-1, 10)]);
    let l = t.layout800();
    assert_eq!(l.r(k[1]).0, 0.0);
    assert_eq!(l.r(k[0]).0, 100.0);
}

#[test]
fn a_wide_span_adds_columns() {
    // "If the largest column span among all the items without a definite column position is
    // larger than the width of the implicit grid, add columns to the end".
    let c = jc(g(&[tp(100), tp(100)], &[]), ContentPosition::Start);
    let (t, _, k) = build(c, vec![col_span(sized(-1, 10), 3), sized(-1, 10)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).2, 200.0);
    assert_eq!((l.r(k[1]).0, l.r(k[1]).1), (0.0, 10.0));
}

#[test]
fn far_lines_are_clamped() {
    let c = jc(g(&[tp(100)], &[]), ContentPosition::Start);
    let (t, _, k) = build(c, vec![at(sized(10, 10), 20000, 20001, 1, 2)]);
    let l = t.layout800();
    // Placed in the last track of the limited grid, after 9 998 empty auto columns.
    assert_eq!(l.r(k[0]).0, 100.0);
}

#[test]
fn text_runs_become_items() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    let a = t.add_text(c, text(20, 50, 15));
    let b = t.add(c, sized(-1, 10));
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 100.0, 15.0));
    assert_eq!(l.r(b).0, 100.0);
}

#[test]
fn positioned_and_hidden_children_are_not_items() {
    let c = g(&[tp(100), tp(100)], &[]);
    let (t, _, k) = build(c, vec![Style { position: Position::Absolute, ..sized(10, 10) }, Style { display_box: DisplayBox::None, ..Style::default() }, sized(-1, 10)]);
    assert_eq!(t.layout800().r(k[2]).0, 0.0);
}

#[test]
fn display_contents_children_are_items() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    let wrap = t.add(c, Style { display_box: DisplayBox::Contents, ..Style::default() });
    let a = t.add(wrap, sized(-1, 10));
    let b = t.add(wrap, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(b).0), (0.0, 100.0));
}

#[test]
fn rows_grow_as_items_are_placed() {
    let (t, c, _) = build_n(g(&[tp(100), tp(100)], &[]), 7);
    assert_eq!(t.layout800().r(c).3, 40.0);
}

#[test]
fn an_item_locked_to_a_row_may_take_an_implicit_column_before_the_explicit_grid() {
    // WPT grid-placement-negative-integer-explicit-grid-001: no explicit columns; an item at
    // `grid-column: auto / -1` makes a column before line 1, and an item locked to row 3 with
    // an auto column takes that column (the implicit grid's first), not one after it.
    let (t, _, k) = build(
        Style { width: Size::MaxContent, ..g(&[], &[tp(50), tp(100)]) },
        vec![
            Style { grid_row_start: GridLine::line(3), ..sized(60, 30) },
            Style { grid_row_end: GridLine::line(-1), grid_column_end: GridLine::line(-1), ..sized(-1, -1) },
        ],
    );
    let l = t.layout800();
    assert_eq!(l.r(k[0]).0, l.r(k[1]).0);
    assert_eq!(l.r(k[1]).2, 60.0);
}
