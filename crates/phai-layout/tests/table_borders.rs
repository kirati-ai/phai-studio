//! Borders: separated borders with border-spacing (css-tables-3 §3.6, CSS 2.2 §17.6.1), the
//! collapsing border model and its conflict resolution (CSS 2.2 §17.6.2), empty-cells (§17.6.1.1)
//! and visibility: collapse on rows and columns (§17.5.5).

mod common;
mod table_util;
use common::*;
use table_util::*;

#[test]
fn separate_borders_keep_each_cells_own() {
    let mut b = Tb::new(spacing(bw(table(), 1), 2, 2));
    let r = b.row(b.table);
    let a = b.block_cell(r, bw(cell(), 3), 20, 10);
    let c = b.block_cell(r, bw(cell(), 3), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(a), (3.0, 3.0, 26.0, 16.0));
    assert_eq!(l.r(c), (31.0, 3.0, 26.0, 16.0));
    assert_eq!(l.r(b.table), (0.0, 0.0, 60.0, 22.0));
}

#[test]
fn border_spacing_follows_the_tables_axes() {
    // The first value goes along the table's inline axis, the second along its block axis
    // (WPT css-writing-modes border-spacing-vlr-003: in a vertical table the first is vertical):
    // 10 above and below the cell, 2 left and right.
    let v = |s: Style| Style { writing_mode: VLR, ..s };
    let mut b = Tb::new(v(spacing(table(), 10, 2)));
    let r = b.add(b.table, v(row()));
    let c = b.add(r, v(cell()));
    b.add(c, v(Style { width: Size::px(20), height: Size::px(30), ..Style::default() }));
    let l = b.lay();
    assert_eq!(l.r(b.table), (0.0, 0.0, 24.0, 50.0));
    assert_eq!(l.r(c), (2.0, 10.0, 20.0, 30.0));
}

#[test]
fn collapsed_borders_are_shared_between_cells() {
    // Cells' 4px borders meet on each line: half of each in the cell on either side; the table's
    // border is half of the outer ones (2), the cells start inside it.
    let mut b = Tb::new(collapse(table()));
    let r = b.row(b.table);
    let a = b.block_cell(r, bw(cell(), 4), 20, 10);
    let c = b.block_cell(r, bw(cell(), 4), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(a), (2.0, 2.0, 24.0, 14.0));
    assert_eq!(l.r(c), (26.0, 2.0, 24.0, 14.0));
    assert_eq!(l.content(a), (4.0, 4.0, 20.0, 10.0));
    assert_eq!(l.r(b.table), (0.0, 0.0, 52.0, 18.0));
}

#[test]
fn the_wider_border_wins() {
    // "If none of the styles are 'hidden' and at least one of them is not 'none', then narrow
    // borders are discarded in favor of wider ones."
    let mut b = Tb::new(collapse(table()));
    let r = b.row(b.table);
    let a = b.block_cell(r, bw(cell(), 2), 20, 10);
    let c = b.block_cell(r, bw(cell(), 6), 20, 10);
    let l = b.lay();
    // Between them 6: 3 each side; a's left 2 (1 inside), c's right 6.
    assert_eq!(l.content(a).0 - l.r(a).0, 1.0);
    assert_eq!(l.r(a).2, 1.0 + 20.0 + 3.0);
    assert_eq!(l.r(c).2, 3.0 + 20.0 + 3.0);
}

#[test]
fn hidden_wins_over_everything() {
    let mut b = Tb::new(collapse(table()));
    let r = b.row(b.table);
    let a = b.block_cell(r, bstyle(bw(cell(), 2), BorderStyle::Hidden), 20, 10);
    let c = b.block_cell(r, bw(cell(), 10), 20, 10);
    let l = b.lay();
    // Every side of a is hidden: no border between them, and none outside a.
    assert_eq!(l.r(a).2, 20.0);
    // c keeps its 10px on its own three sides: 5 inside it on the right.
    assert_eq!(l.r(c).2, 25.0);
}

#[test]
fn none_has_the_lowest_priority() {
    let mut b = Tb::new(collapse(table()));
    let r = b.row(b.table);
    let a = b.block_cell(r, bstyle(bw(cell(), 20), BorderStyle::None), 20, 10);
    let c = b.block_cell(r, bw(cell(), 2), 20, 10);
    let l = b.lay();
    // Between them: c's 2 (1 each side); a's outer sides: none.
    assert_eq!(l.r(a).2, 21.0);
    assert_eq!(l.r(c).2, 2.0 + 20.0);
}

#[test]
fn style_order_breaks_a_tie() {
    // "double, solid, dashed, dotted, ridge, outset, groove, and the lowest: inset"
    assert!(BorderStyle::Double.rank() > BorderStyle::Solid.rank());
    assert!(BorderStyle::Solid.rank() > BorderStyle::Dashed.rank());
    assert!(BorderStyle::Dashed.rank() > BorderStyle::Dotted.rank());
    assert!(BorderStyle::Dotted.rank() > BorderStyle::Ridge.rank());
    assert!(BorderStyle::Ridge.rank() > BorderStyle::Outset.rank());
    assert!(BorderStyle::Outset.rank() > BorderStyle::Groove.rank());
    assert!(BorderStyle::Groove.rank() > BorderStyle::Inset.rank());
}

#[test]
fn the_tables_border_takes_part() {
    let mut b = Tb::new(collapse(bw(table(), 8)));
    let r = b.row(b.table);
    let a = b.block_cell(r, bw(cell(), 2), 20, 10);
    let l = b.lay();
    // The table's 8 wins on every outer line: 4 in the table's border, 4 in the cell.
    assert_eq!(l.r(b.table), (0.0, 0.0, 36.0, 26.0));
    assert_eq!(l.r(a), (4.0, 4.0, 28.0, 18.0));
    assert_eq!(l.content(a), (8.0, 8.0, 20.0, 10.0));
}

#[test]
fn a_rows_border_takes_part() {
    let mut b = Tb::new(collapse(table()));
    let r0 = b.add(b.table, bw(row(), 6));
    let a = b.block_cell(r0, cell(), 20, 10);
    let r1 = b.row(b.table);
    let c = b.block_cell(r1, cell(), 20, 10);
    let l = b.lay();
    // The row's 6 on its four sides: 3 in each cell, 3 in the table.
    assert_eq!(l.r(a), (3.0, 3.0, 26.0, 16.0));
    assert_eq!(l.content(c).1 - l.r(c).1, 3.0);
}

#[test]
fn a_columns_border_takes_part() {
    let mut b = Tb::new(collapse(table()));
    b.add(b.table, bw(col(), 4));
    b.add(b.table, col());
    let r0 = b.row(b.table);
    let a = b.block_cell(r0, cell(), 20, 10);
    let c = b.block_cell(r0, cell(), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(a).2, 24.0);
    assert_eq!(l.r(c).2, 22.0);
    // The column's top and bottom borders are the table's edges there; the row is as tall as
    // a, so c is too; c's baseline (its content's bottom, 10) moves down to a's (12).
    assert_eq!(l.r(a).3, 14.0);
    assert_eq!(l.r(c).3, 14.0);
    assert_eq!(l.content(c).1 - l.r(c).1, 2.0);
}

#[test]
fn a_spanning_cell_takes_the_widest_segment() {
    let mut b = Tb::new(collapse(table()));
    let r0 = b.row(b.table);
    let s = b.block_cell(r0, colspan(cell(), 2), 40, 10);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 20, 10);
    b.block_cell(r1, Style { border_width: PhysicalSides::new(Au::from_px(8), Au::ZERO, Au::ZERO, Au::ZERO), ..cell() }, 20, 10);
    let l = b.lay();
    // The line under s: 0 over the first column, 8 over the second: s takes half of 8.
    assert_eq!(l.r(s).3, 14.0);
}

#[test]
fn collapsed_mode_ignores_table_padding_and_spacing() {
    let mut b = Tb::new(collapse(spacing(Style { padding: pad(20), ..table() }, 10, 10)));
    let r0 = b.row(b.table);
    let a = b.block_cell(r0, cell(), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(a), (0.0, 0.0, 20.0, 10.0));
    assert_eq!(l.r(b.table), (0.0, 0.0, 20.0, 10.0));
}

#[test]
fn collapsed_table_side_borders_are_the_widest_on_their_edge() {
    // css-tables-3 §3.7.1.1: "half the maximum width found during the harmonization processes
    // for that border": 5, from the second row's 10 (CSS 2.2 took the first row's 1). The
    // column is 30 wide (5 + 20 + 5); the table 5 + 30 + 5.
    let mut b = Tb::new(collapse(table()));
    let r0 = b.row(b.table);
    b.block_cell(r0, bw(cell(), 2), 20, 10);
    let r1 = b.row(b.table);
    let c = b.block_cell(r1, bw(cell(), 10), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(b.table).2, 40.0);
    // Row 0: 1 + 10 + 5 (half of the 10 between the rows) = 16, under the table's 1.
    assert_eq!(l.r(c), (5.0, 17.0, 30.0, 20.0));
}

#[test]
fn collapsed_borders_widen_the_columns_measures() {
    let mut b = Tb::new(collapse(table()));
    let r = b.row(b.table);
    let a = b.cell(r, bw(cell(), 10), 10, 30, 10);
    let l = b.lay();
    // Half of 10 on each side of the cell, the other half the table's.
    assert_eq!(l.r(a).2, 40.0);
    assert_eq!(l.r(b.table).2, 50.0);
}

#[test]
fn empty_cells_hide_is_for_painting() {
    let mut b = Tb::new(Style { empty_cells: EmptyCells::Hide, ..table() });
    let r = b.row(b.table);
    let e = b.add(r, Style { empty_cells: EmptyCells::Hide, ..w(cell(), 30) });
    let ws = b.t.tree.add_text_run(Style::default(), "  ");
    b.t.tree.append_child(e, ws);
    let f = b.cell(r, Style { empty_cells: EmptyCells::Hide, ..cell() }, 10, 10, 10);
    let l = b.lay();
    assert!(hides_empty_cell(&b.t.tree, e));
    assert!(!hides_empty_cell(&b.t.tree, f));
    // Layout is the same.
    assert_eq!(l.r(e).2, 30.0);
}

#[test]
fn empty_cells_show_in_collapsed_mode() {
    let mut b = Tb::new(collapse(table()));
    let r = b.row(b.table);
    let e = b.add(r, Style { empty_cells: EmptyCells::Hide, border_collapse: BorderCollapse::Collapse, ..cell() });
    b.lay();
    assert!(!hides_empty_cell(&b.t.tree, e));
}

#[test]
fn white_space_kept_by_white_space_is_content() {
    // "other than white space that has been collapsed away by the white-space property
    // handling" (css-tables-3 §6.2): kept spaces, or a kept segment break, make a cell not empty.
    let keep = |c: WhiteSpaceCollapse| {
        let mut st = Style::default();
        st.inline.white_space_collapse = c;
        st
    };
    for (collapse, text, empty) in [
        (WhiteSpaceCollapse::Collapse, " \n ", true),
        (WhiteSpaceCollapse::Discard, "   ", true),
        (WhiteSpaceCollapse::Preserve, " ", false),
        (WhiteSpaceCollapse::BreakSpaces, " ", false),
        (WhiteSpaceCollapse::PreserveSpaces, "\t", false),
        (WhiteSpaceCollapse::PreserveBreaks, "  ", true),
        (WhiteSpaceCollapse::PreserveBreaks, " \n", false),
    ] {
        let mut b = Tb::new(table());
        let r = b.row(b.table);
        let e = b.add(r, Style { empty_cells: EmptyCells::Hide, ..cell() });
        let ws = b.t.tree.add_text_run(keep(collapse), text);
        b.t.tree.append_child(e, ws);
        b.lay();
        assert_eq!(hides_empty_cell(&b.t.tree, e), empty, "{collapse:?} {text:?}");
    }
}

#[test]
fn a_cell_holding_only_a_positioned_box_is_empty() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let e = b.add(r, Style { empty_cells: EmptyCells::Hide, ..cell() });
    b.add(e, Style { position: Position::Absolute, ..h(Style::default(), 10) });
    b.lay();
    assert!(hides_empty_cell(&b.t.tree, e));
}

#[test]
fn a_collapsed_row_takes_no_room() {
    let mut b = Tb::new(spacing(table(), 0, 5));
    let r0 = b.row(b.table);
    b.block_cell(r0, cell(), 20, 10);
    let r1 = b.add(b.table, collapse_v(row()));
    b.block_cell(r1, cell(), 80, 10);
    let r2 = b.row(b.table);
    let c = b.block_cell(r2, cell(), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(c).1, 20.0);
    assert_eq!(l.r(b.table).3, 35.0);
    // Its cells still count for the columns' widths (§17.5.5: "do not affect the table's
    // column widths" only for columns).
    assert_eq!(l.r(c).2, 80.0);
}

#[test]
fn a_collapsed_column_takes_no_room() {
    let mut b = Tb::new(spacing(table(), 5, 0));
    b.add(b.table, col());
    b.add(b.table, collapse_v(col()));
    let r0 = b.row(b.table);
    b.block_cell(r0, cell(), 20, 10);
    b.block_cell(r0, cell(), 30, 10);
    let c = b.block_cell(r0, cell(), 40, 10);
    let l = b.lay();
    assert_eq!(l.r(c).0, 30.0);
    assert_eq!(l.r(b.table).2, 75.0);
}

#[test]
fn a_cell_spanning_a_collapsed_column_is_narrower() {
    let mut b = Tb::new(table());
    b.add(b.table, col());
    b.add(b.table, collapse_v(col()));
    let r0 = b.row(b.table);
    let s = b.block_cell(r0, colspan(cell(), 2), -1, 10);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 20, 10);
    b.block_cell(r1, cell(), 30, 10);
    let l = b.lay();
    assert_eq!(l.r(s).2, 20.0);
}

#[test]
fn a_collapsed_tracks_box_sits_where_the_track_before_it_ends() {
    // Its place is not specified (css-tables-3 issue #478); browsers put it at the end of the
    // visible track before it, before the spacing, and a column box there is 0 tall.
    let mut b = Tb::new(spacing(table(), 5, 5));
    b.add(b.table, col());
    let cc = b.add(b.table, collapse_v(col()));
    let r0 = b.row(b.table);
    b.block_cell(r0, cell(), 20, 10);
    b.block_cell(r0, cell(), 30, 10);
    let r1 = b.add(b.table, collapse_v(row()));
    b.block_cell(r1, cell(), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(cc), (25.0, 5.0, 0.0, 0.0));
    assert_eq!(l.r(r1).1, 15.0);
    assert_eq!(l.r(b.table), (0.0, 0.0, 30.0, 20.0));
}

#[test]
fn a_collapsed_first_track_sits_where_the_next_starts() {
    let mut b = Tb::new(spacing(table(), 5, 5));
    let cc = b.add(b.table, collapse_v(col()));
    b.add(b.table, col());
    let r0 = b.add(b.table, collapse_v(row()));
    b.block_cell(r0, cell(), 20, 10);
    b.block_cell(r0, cell(), 30, 10);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 20, 10);
    let c = b.block_cell(r1, cell(), 30, 10);
    let l = b.lay();
    assert_eq!(l.r(cc), (5.0, 5.0, 0.0, 0.0));
    assert_eq!(l.r(r0), (5.0, 5.0, 30.0, 0.0));
    assert_eq!(l.r(c), (5.0, 5.0, 30.0, 10.0));
    assert_eq!(l.r(b.table), (0.0, 0.0, 40.0, 20.0));
}

#[test]
fn rows_of_a_collapsed_group_keep_their_spacing() {
    // As browsers: a collapsed row takes no spacing (WPT visibility-collapse-border-spacing-001),
    // a row in a collapsed group keeps it.
    let mut b = Tb::new(spacing(table(), 5, 5));
    let g = b.add(b.table, collapse_v(tbody()));
    let r0 = b.row(g);
    b.block_cell(r0, cell(), 20, 10);
    let g2 = b.add(b.table, tbody());
    let r1 = b.row(g2);
    b.block_cell(r1, cell(), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(g), (5.0, 5.0, 20.0, 0.0));
    assert_eq!(l.r(g2), (5.0, 10.0, 20.0, 10.0));
    assert_eq!(l.r(b.table).3, 25.0);
}

#[test]
fn a_collapsed_row_takes_its_share_of_the_tables_height_away() {
    // WPT css-tables/visibility-collapse-row-004: three rows in a 150px table, the middle one
    // collapsed: the table is 100 tall (and as wide as the collapsed row's cell needs).
    let mut b = Tb::new(h(table(), 150));
    let rows: Vec<NodeId> = (0..3)
        .map(|i| {
            let r = b.add(b.table, if i == 1 { collapse_v(row()) } else { row() });
            b.block_cell(r, cell(), if i == 1 { 100 } else { 50 }, 10);
            r
        })
        .collect();
    let l = b.lay();
    assert_eq!((l.r(rows[0]).3, l.r(rows[1]).3, l.r(rows[2]).3), (50.0, 0.0, 50.0));
    assert_eq!((l.r(b.table).2, l.r(b.table).3), (100.0, 100.0));
}

#[test]
fn a_collapsed_row_group_takes_no_room() {
    let mut b = Tb::new(table());
    let g = b.add(b.table, collapse_v(tbody()));
    let r0 = b.row(g);
    b.block_cell(r0, cell(), 20, 50);
    let g2 = b.add(b.table, tbody());
    let r1 = b.row(g2);
    let c = b.block_cell(r1, cell(), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(c).1, 0.0);
    assert_eq!(l.r(b.table).3, 10.0);
}
