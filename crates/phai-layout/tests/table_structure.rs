//! The table's structure: the anonymous table objects (css-tables-3 §2.2.1, CSS 2.2 §17.2.1),
//! the grid of rows, columns and slots (css-tables-3 §4.3, the HTML table processing model),
//! track merging, header and footer groups, captions (§3.3, §4.9) and writing modes.

mod common;
mod table_util;
use common::*;
use table_util::*;

#[test]
fn a_plain_table_shrinks_to_its_columns() {
    // §4.1: "When their 'width' computes to auto, they behave as if they had fit-content
    // specified instead."
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let c0 = b.cell(r, cell(), 20, 50, 10);
    let c1 = b.cell(r, cell(), 30, 100, 20);
    let l = b.lay();
    assert_eq!(l.r(b.table), (0.0, 0.0, 150.0, 20.0));
    assert_eq!(l.r(r), (0.0, 0.0, 150.0, 20.0));
    assert_eq!(l.r(c0), (0.0, 0.0, 50.0, 20.0));
    assert_eq!(l.r(c1), (50.0, 0.0, 100.0, 20.0));
    // Baseline alignment: the first cell's text moves down to the row's baseline (16 - 8).
    assert_eq!(l.content(c0), (0.0, 8.0, 50.0, 10.0));
}

#[test]
fn cells_straight_in_a_table_get_an_anonymous_row() {
    let mut b = Tb::new(table());
    let c0 = b.cell(b.table, cell(), 20, 50, 10);
    let c1 = b.cell(b.table, cell(), 20, 50, 10);
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    assert_eq!(made.len(), 1);
    assert_eq!(b.t.tree.children(b.table), &[made[0]]);
    assert_eq!(b.t.tree.style(made[0]).table_part, TablePart::Row);
    let l = b.t.layout800();
    assert_eq!(l.r(c0), (0.0, 0.0, 50.0, 10.0));
    assert_eq!(l.r(c1), (50.0, 0.0, 50.0, 10.0));
    assert_eq!(l.r(made[0]), (0.0, 0.0, 100.0, 10.0));
}

#[test]
fn without_the_fixup_cells_in_a_table_still_line_up() {
    let mut b = Tb::new(table());
    let c0 = b.cell(b.table, cell(), 20, 50, 10);
    let c1 = b.cell(b.table, cell(), 20, 50, 10);
    let l = b.t.layout800();
    assert_eq!(l.r(c0), (0.0, 0.0, 50.0, 10.0));
    assert_eq!(l.r(c1), (50.0, 0.0, 50.0, 10.0));
}

#[test]
fn content_in_a_row_gets_an_anonymous_cell() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    b.cell(r, cell(), 20, 50, 10);
    b.add(r, Style { width: Size::px(40), height: Size::px(15), ..Style::default() });
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    assert_eq!(made.len(), 1);
    assert_eq!(b.t.tree.style(made[0]).table_part, TablePart::Cell);
    let l = b.t.layout800();
    // The block has no baseline: the cell's is its content's bottom, 15; the text cell's is 8,
    // so it moves down 7 and the row is 17.
    assert_eq!(l.r(made[0]), (50.0, 0.0, 40.0, 17.0));
    assert_eq!(l.r(b.table).2, 90.0);
}

fn contents(font: i32) -> Style {
    let mut s = Style { display_box: DisplayBox::Contents, ..Style::default() };
    s.inline.font = FontKey::new(0, px(font));
    s
}

#[test]
fn the_children_of_a_contents_box_are_its_parents() {
    // WPT css-tables display-contents-001: table > contents > [X, cell, X, row, X]: the first
    // three in one anonymous row, the last X in another, both in the `contents` box and
    // inheriting from it.
    let mut b = Tb::new(table());
    let d = b.add(b.table, contents(40));
    let x0 = b.t.add_text(d, text(20, 20, 10));
    let c = b.cell(d, cell(), 20, 20, 10);
    let x1 = b.t.add_text(d, text(20, 20, 10));
    let r = b.row(d);
    let x2 = b.t.add_text(d, text(20, 20, 10));
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    let tree = &b.t.tree;
    assert_eq!(tree.children(b.table), &[d]);
    let kids = tree.children(d).to_vec();
    assert_eq!(kids.len(), 3);
    assert_eq!(kids[1], r);
    assert_eq!(tree.children(kids[0]).len(), 3);
    assert_eq!(tree.style(kids[0]).table_part, TablePart::Row);
    assert_eq!(tree.style(kids[0]).inline.font, FontKey::new(0, px(40)));
    assert_eq!(tree.style(kids[2]).table_part, TablePart::Row);
    // X, the cell, X: X in an anonymous cell of its own each; the row's X in one; the last row.
    assert!(made.len() >= 5, "{made:?}");
    let l = b.t.layout800();
    let y = |n: NodeId| l.r(n).1;
    assert_eq!(l.r(x0).1, l.r(x1).1);
    assert!(l.r(c).0 > l.r(x0).0 && l.r(x1).0 > l.r(c).0);
    assert!(y(x2) > y(x0));
}

#[test]
fn a_run_across_contents_boxes_is_one_cell() {
    // row > [X, contents > [Y, cell]]: X and Y are consecutive children of the row: one
    // anonymous cell, in the row, before the `contents` box.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let x = b.t.add_text(r, text(20, 20, 10));
    let d = b.add(r, contents(20));
    let y = b.t.add_text(d, text(20, 20, 10));
    let c = b.cell(d, cell(), 30, 30, 10);
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    assert_eq!(made.len(), 1);
    let tree = &b.t.tree;
    assert_eq!(tree.children(r), &[made[0], d]);
    assert_eq!(tree.children(made[0]), &[x, y]);
    assert_eq!(tree.children(d), &[c]);
    // The test's text items are block-level boxes: X over Y, the cell 20 wide.
    let l = b.t.layout800();
    assert_eq!(l.r(made[0]).0, 0.0);
    assert_eq!(l.r(c).0, 20.0);
}

#[test]
fn a_run_that_starts_inside_a_contents_box_goes_after_it() {
    // row > [contents > [cell, Y], Z, cell]: Y and Z in one cell between the two.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let d = b.add(r, contents(20));
    let c0 = b.cell(d, cell(), 10, 10, 10);
    let y = b.t.add_text(d, text(20, 20, 10));
    let z = b.t.add_text(r, text(20, 20, 10));
    let c1 = b.cell(r, cell(), 30, 30, 10);
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    assert_eq!(made.len(), 1);
    let tree = &b.t.tree;
    assert_eq!(tree.children(r), &[d, made[0], c1]);
    assert_eq!(tree.children(made[0]), &[y, z]);
    assert_eq!(tree.children(d), &[c0]);
    let l = b.t.layout800();
    assert_eq!((l.r(c0).0, l.r(made[0]).0, l.r(c1).0), (0.0, 10.0, 30.0));
    // Run again: nothing more to make.
    assert!(fix_up_tables(&mut b.t.tree, b.t.root).is_empty());
}

#[test]
fn nested_contents_boxes_in_a_table() {
    // table > contents > contents > cell: one anonymous row, in the inner box.
    let mut b = Tb::new(table());
    let d0 = b.add(b.table, contents(20));
    let d1 = b.add(d0, contents(30));
    let c = b.cell(d1, cell(), 10, 10, 10);
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    assert_eq!(made.len(), 1);
    assert_eq!(b.t.tree.children(d1), &[made[0]]);
    assert_eq!(b.t.tree.style(made[0]).inline.font, FontKey::new(0, px(30)));
    assert_eq!(b.t.layout800().r(c).0, 0.0);
}

#[test]
fn table_parts_in_a_block_get_an_anonymous_table() {
    let mut t = T::root();
    let div = t.add(t.root, Style::default());
    let c0 = t.add(div, cell());
    t.add_text(c0, text(20, 50, 10));
    let c1 = t.add(div, cell());
    t.add_text(c1, text(20, 50, 10));
    let made = fix_up_tables(&mut t.tree, t.root);
    assert_eq!(made.len(), 2);
    assert_eq!(t.tree.style(made[0]).display_inner, DisplayInner::Table);
    assert_eq!(t.tree.style(made[1]).table_part, TablePart::Row);
    let l = t.layout800();
    assert_eq!(l.r(made[0]), (0.0, 0.0, 100.0, 10.0));
    assert_eq!(l.r(c1), (50.0, 0.0, 50.0, 10.0));
}

#[test]
fn rows_in_an_inline_box_get_an_inline_table() {
    let mut t = T::root();
    let span = t.add(t.root, Style { display_outer: DisplayOuter::Inline, ..Style::default() });
    t.add(span, row());
    let made = fix_up_tables(&mut t.tree, t.root);
    assert_eq!(t.tree.style(made[0]).display_outer, DisplayOuter::Inline);
    assert_eq!(t.tree.style(made[0]).display_inner, DisplayInner::Table);
}

#[test]
fn white_space_between_cells_is_left_out() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let c0 = b.cell(r, cell(), 20, 50, 10);
    let ws = b.t.tree.add_text_run(Style::default(), " \n ");
    b.t.tree.append_child(r, ws);
    let c1 = b.cell(r, cell(), 20, 50, 10);
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    assert!(made.is_empty());
    let l = b.t.layout800();
    assert_eq!(l.r(c0).0, 0.0);
    assert_eq!(l.r(c1).0, 50.0);
}

#[test]
fn white_space_next_to_content_goes_into_its_cell() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    b.cell(r, cell(), 20, 50, 10);
    let ws = b.t.tree.add_text_run(Style::default(), " ");
    b.t.tree.append_child(r, ws);
    b.add(r, Style { height: Size::px(5), ..Style::default() });
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    assert_eq!(made.len(), 1);
    assert_eq!(b.t.tree.children(made[0]).len(), 2);
}

#[test]
fn white_space_around_a_table_in_a_block_stays_outside() {
    let mut t = T::root();
    let div = t.add(t.root, Style::default());
    let a = t.tree.add_text_run(Style::default(), " ");
    t.tree.append_child(div, a);
    let c = t.add(div, cell());
    let bb = t.tree.add_text_run(Style::default(), " ");
    t.tree.append_child(div, bb);
    let made = fix_up_tables(&mut t.tree, t.root);
    assert_eq!(t.tree.children(div), &[a, made[0], bb]);
    assert_eq!(t.tree.parent(c), Some(made[1]));
}

#[test]
fn the_fixup_runs_again_without_change() {
    let mut b = Tb::new(table());
    b.cell(b.table, cell(), 20, 50, 10);
    b.add(b.table, Style::default());
    let first = fix_up_tables(&mut b.t.tree, b.t.root);
    assert_eq!(first.len(), 2);
    assert!(fix_up_tables(&mut b.t.tree, b.t.root).is_empty());
}

#[test]
fn header_group_comes_first_and_footer_last() {
    let mut b = Tb::new(table());
    let body = b.add(b.table, tbody());
    let foot = b.add(b.table, tfoot());
    let head = b.add(b.table, thead());
    for (g, hh) in [(body, 10), (foot, 20), (head, 30)] {
        let r = b.row(g);
        b.block_cell(r, cell(), -1, hh);
    }
    let l = b.lay();
    assert_eq!(l.r(head).1, 0.0);
    assert_eq!(l.r(body).1, 30.0);
    assert_eq!(l.r(foot).1, 40.0);
    assert_eq!(l.r(b.table).3, 60.0);
}

#[test]
fn only_the_first_header_group_is_a_header() {
    let mut b = Tb::new(table());
    let body = b.add(b.table, tbody());
    let h1 = b.add(b.table, thead());
    let h2 = b.add(b.table, thead());
    for (g, hh) in [(body, 10), (h1, 20), (h2, 30)] {
        let r = b.row(g);
        b.block_cell(r, cell(), -1, hh);
    }
    let l = b.lay();
    assert_eq!((l.r(h1).1, l.r(body).1, l.r(h2).1), (0.0, 20.0, 30.0));
}

#[test]
fn rows_and_row_groups_have_boxes_inside_the_spacing() {
    let mut b = Tb::new(spacing(table(), 5, 5));
    let g = b.add(b.table, tbody());
    let rows = b.grid(g, &[&[(50, 50, 10), (50, 50, 10)], &[(50, 50, 10), (50, 50, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(b.table), (0.0, 0.0, 115.0, 35.0));
    assert_eq!(l.r(g), (5.0, 5.0, 105.0, 25.0));
    let r1 = b.t.tree.parent(rows[1][0]).unwrap();
    assert_eq!(l.r(r1), (5.0, 20.0, 105.0, 10.0));
    assert_eq!(l.r(rows[1][1]), (60.0, 20.0, 50.0, 10.0));
}

#[test]
fn a_colspan_takes_several_columns() {
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    let wide = b.cell(r0, colspan(cell(), 2), 20, 50, 10);
    b.grid(b.table, &[&[(30, 30, 10), (30, 30, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(wide), (0.0, 0.0, 60.0, 10.0));
}

#[test]
fn a_rowspan_takes_the_slot_below() {
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    let a = b.cell(r0, rowspan(cell(), 2), 20, 50, 10);
    b.cell(r0, cell(), 20, 50, 10);
    let r1 = b.row(b.table);
    let c = b.cell(r1, cell(), 20, 50, 10);
    let l = b.lay();
    assert_eq!(l.r(c), (50.0, 10.0, 50.0, 10.0));
    assert_eq!(l.r(a), (0.0, 0.0, 50.0, 20.0));
}

#[test]
fn rowspan_zero_spans_the_rest_of_its_group() {
    let mut b = Tb::new(table());
    let g = b.add(b.table, tbody());
    let r0 = b.row(g);
    let a = b.cell(r0, rowspan(cell(), 0), 20, 50, 10);
    b.cell(r0, cell(), 20, 50, 10);
    let r1 = b.row(g);
    let c = b.cell(r1, cell(), 20, 50, 10);
    let r2 = b.row(g);
    let d = b.cell(r2, cell(), 20, 50, 10);
    let l = b.lay();
    assert_eq!((l.r(c).0, l.r(d).0), (50.0, 50.0));
    assert_eq!(l.r(a).3, 30.0);
}

#[test]
fn a_rowspan_stops_at_the_end_of_its_group() {
    let mut b = Tb::new(table());
    let g1 = b.add(b.table, tbody());
    let r0 = b.row(g1);
    let a = b.cell(r0, rowspan(cell(), 5), 20, 50, 10);
    b.cell(r0, cell(), 20, 50, 10);
    let g2 = b.add(b.table, tbody());
    let r1 = b.row(g2);
    let c = b.cell(r1, cell(), 20, 50, 10);
    let l = b.lay();
    assert_eq!(l.r(a).3, 10.0);
    assert_eq!(l.r(c), (0.0, 10.0, 50.0, 10.0));
}

#[test]
fn a_long_colspan_merges_its_columns() {
    // WPT css-tables/column-track-merging.html, "Auto table, and TD.colspan=10": 180 with a
    // 10px border, so 160 here.
    let mut b = Tb::new(spacing(table(), 20, 20));
    let mut first = None;
    for _ in 0..2 {
        let r = b.row(b.table);
        let c = b.block_cell(r, colspan(w(cell(), 50), 10), -1, 10);
        first.get_or_insert(c);
        b.block_cell(r, w(cell(), 50), -1, 10);
    }
    let l = b.lay();
    assert_eq!(l.r(b.table).2, 160.0);
    assert_eq!(l.r(first.unwrap()).2, 50.0);
}

#[test]
fn columns_past_the_cells_without_a_width_are_left_out() {
    // column-track-merging.html, "COL merging ... Auto table": 180 with the border.
    let mut b = Tb::new(spacing(table(), 20, 20));
    b.add(b.table, colspan(col(), 10));
    for _ in 0..2 {
        let r = b.row(b.table);
        b.block_cell(r, w(cell(), 50), -1, 10);
        b.block_cell(r, w(cell(), 50), -1, 10);
    }
    assert_eq!(b.lay().r(b.table).2, 160.0);
}

#[test]
fn columns_past_the_cells_with_a_width_stay() {
    // column-track-merging.html, "Auto table, COL width 30px": 580 with the border.
    let mut b = Tb::new(spacing(table(), 20, 20));
    b.add(b.table, colspan(w(col(), 30), 10));
    for _ in 0..2 {
        let r = b.row(b.table);
        b.block_cell(r, w(cell(), 50), -1, 10);
        b.block_cell(r, w(cell(), 50), -1, 10);
    }
    assert_eq!(b.lay().r(b.table).2, 560.0);
}

#[test]
fn missing_cells_leave_empty_slots() {
    let mut b = Tb::new(table());
    let c = b.grid(b.table, &[&[(20, 50, 10), (20, 50, 10), (20, 50, 10)], &[(20, 50, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(b.table).2, 150.0);
    assert_eq!(l.r(c[1][0]), (0.0, 10.0, 50.0, 10.0));
    let r1 = b.t.tree.parent(c[1][0]).unwrap();
    assert_eq!(l.r(r1).2, 150.0);
}

#[test]
fn a_top_caption_sits_above_the_grid() {
    let mut b = Tb::new(table());
    let cap = b.add(b.table, caption());
    b.t.add_text(cap, text(20, 300, 15));
    let c = b.grid(b.table, &[&[(20, 50, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(b.table), (0.0, 0.0, 50.0, 25.0));
    assert_eq!(l.r(cap), (0.0, 0.0, 50.0, 15.0));
    assert_eq!(l.r(c[0][0]), (0.0, 15.0, 50.0, 10.0));
}

#[test]
fn a_bottom_caption_sits_below_the_grid() {
    let mut b = Tb::new(table());
    let cap = b.add(b.table, Style { caption_side: CaptionSide::Bottom, ..caption() });
    b.t.add_text(cap, text(20, 300, 15));
    let c = b.grid(b.table, &[&[(20, 50, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(cap), (0.0, 10.0, 50.0, 15.0));
    assert_eq!(l.r(c[0][0]).1, 0.0);
}

#[test]
fn a_caption_is_outside_the_tables_border() {
    let mut b = Tb::new(Style { border_width: border(3), padding: pad(2), ..table() });
    let cap = b.add(b.table, h(caption(), 15));
    let c = b.grid(b.table, &[&[(20, 50, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(b.table), (0.0, 0.0, 60.0, 35.0));
    assert_eq!(l.r(cap), (0.0, 0.0, 60.0, 15.0));
    assert_eq!(l.r(c[0][0]), (5.0, 20.0, 50.0, 10.0));
}

#[test]
fn a_wide_caption_widens_the_table() {
    // "The used min-width of a table is the greater of the resolved 'min-width', CAPMIN, and
    // GRIDMIN."
    let mut b = Tb::new(table());
    let cap = b.add(b.table, caption());
    b.add(cap, Style { width: Size::px(200), height: Size::px(5), ..Style::default() });
    let c = b.grid(b.table, &[&[(20, 50, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(b.table).2, 200.0);
    assert_eq!(l.r(c[0][0]).2, 200.0);
}

#[test]
fn margins_of_captions_add_up() {
    // Each caption keeps its margins (WPT css-tables/tentative/caption.html, as browsers): 5
    // above the first, its 10 below and the second's 20 above, the grid after it.
    let mut b = Tb::new(table());
    let c1 = b.add(b.table, Style { margin: mv(5, 10), ..h(caption(), 10) });
    let c2 = b.add(b.table, Style { margin: mv(20, 0), ..h(caption(), 10) });
    let c = b.grid(b.table, &[&[(20, 50, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(c1).1, 5.0);
    assert_eq!(l.r(c2).1, 45.0);
    assert_eq!(l.r(c[0][0]).1, 55.0);
    assert_eq!(l.r(b.table).3, 65.0);
}

#[test]
fn margins_of_bottom_captions_add_up() {
    // Two bottom captions with 20px margins under a 10px grid: at 30 and 80 (20 after the grid,
    // 20 below the first and 20 above the second), and their last margin counted.
    let mut b = Tb::new(table());
    let c = b.grid(b.table, &[&[(20, 50, 10)]]);
    let side = |s: Style| Style { caption_side: CaptionSide::Bottom, ..s };
    let c1 = b.add(b.table, side(Style { margin: mv(20, 20), ..h(caption(), 10) }));
    let c2 = b.add(b.table, side(Style { margin: mv(20, 20), ..h(caption(), 10) }));
    let l = b.lay();
    assert_eq!(l.r(c[0][0]).1, 0.0);
    assert_eq!(l.r(c1).1, 30.0);
    assert_eq!(l.r(c2).1, 80.0);
    assert_eq!(l.r(b.table).3, 110.0);
}

#[test]
fn an_empty_table_has_its_own_size() {
    // §4.2 [B]: "Compute the width of the table. This is done by returning the largest value of
    // CAPMIN and the computed width of the table grid box (including borders and paddings) if it
    // is definite (use zero otherwise)."
    let b = Tb::new(h(w(table(), 100), 50));
    let mut b = b;
    let l = b.lay();
    assert_eq!(l.r(b.table), (0.0, 0.0, 100.0, 50.0));
}

#[test]
fn auto_margins_center_a_table() {
    let mut b = Tb::new(Style { margin: auto_inline(), ..table() });
    b.grid(b.table, &[&[(20, 50, 10), (30, 100, 10)]]);
    assert_eq!(b.lay().r(b.table).0, 325.0);
}

#[test]
fn a_right_to_left_table_runs_from_the_right() {
    let mut b = Tb::new(Style { writing_mode: RTL, ..table() });
    let r = b.add(b.table, Style { writing_mode: RTL, ..row() });
    let c0 = b.cell(r, Style { writing_mode: RTL, ..cell() }, 20, 50, 10);
    let c1 = b.cell(r, Style { writing_mode: RTL, ..cell() }, 20, 100, 10);
    let l = b.lay();
    assert_eq!(l.r(b.table), (0.0, 0.0, 150.0, 10.0));
    assert_eq!(l.r(c0).0, 100.0);
    assert_eq!(l.r(c1).0, 0.0);
}

#[test]
fn a_vertical_table_puts_rows_right_to_left() {
    let v = |s: Style| Style { writing_mode: VRL, ..s };
    let mut b = Tb::new(v(table()));
    let mut cells = Vec::new();
    for _ in 0..2 {
        let r = b.add(b.table, v(row()));
        let c = b.add(r, v(cell()));
        b.add(c, v(Style { width: Size::px(30), height: Size::px(40), ..Style::default() }));
        cells.push(c);
    }
    let l = b.lay();
    assert_eq!(l.r(b.table), (0.0, 0.0, 60.0, 40.0));
    assert_eq!(l.r(cells[0]), (30.0, 0.0, 30.0, 40.0));
    assert_eq!(l.r(cells[1]), (0.0, 0.0, 30.0, 40.0));
}

#[test]
fn columns_and_column_groups_have_boxes() {
    let mut b = Tb::new(spacing(table(), 4, 4));
    let cg = b.add(b.table, colgroup());
    let c0 = b.add(cg, col());
    let c1 = b.add(cg, col());
    b.grid(b.table, &[&[(20, 50, 10), (20, 30, 10)], &[(20, 50, 10), (20, 30, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(cg), (4.0, 4.0, 84.0, 24.0));
    assert_eq!(l.r(c0), (4.0, 4.0, 50.0, 24.0));
    assert_eq!(l.r(c1), (58.0, 4.0, 30.0, 24.0));
}

#[test]
fn children_of_columns_are_left_out() {
    let mut b = Tb::new(table());
    let c = b.add(b.table, col());
    let inside = b.add(c, Style { width: Size::px(500), ..Style::default() });
    b.grid(b.table, &[&[(20, 50, 10)]]);
    let l = b.lay();
    assert_eq!(l.r(b.table).2, 50.0);
    assert!(!l.has(inside));
}

#[test]
fn a_floated_cell_is_a_block() {
    // "When those properties are used on what should have been table internal boxes, they
    // switch to block instead." The fixup puts it in an anonymous cell.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let f = b.add(r, Style { float: Float::Left, width: Size::px(30), height: Size::px(10), ..cell() });
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    assert_eq!(made.len(), 1);
    assert_eq!(b.t.tree.parent(f), Some(made[0]));
}
