//! Tables among other boxes: positioned boxes inside them (css-tables-3 §3.8, CSS 2.2 §9.6),
//! relative offsets of table parts, a table's intrinsic sizes as seen by its parent
//! (css-tables-3 §4.1), and how much a table bears (1,000 rows x 10 columns under 2 s debug).

mod common;
mod speed;
mod table_util;
use common::*;
use speed::grows_linearly;
use table_util::*;
use std::time::Instant;

fn abs(l: i32, t: i32, w: i32, h: i32) -> Style {
    Style {
        position: Position::Absolute,
        inset: PhysicalSides::new(Inset::px(t), Inset::Auto, Inset::Auto, Inset::px(l)),
        width: Size::px(w),
        height: Size::px(h),
        ..Style::default()
    }
}

#[test]
fn an_abspos_box_in_a_positioned_cell() {
    let mut b = Tb::new(spacing(table(), 10, 10));
    let r = b.row(b.table);
    b.block_cell(r, cell(), 50, 20);
    let c = b.block_cell(r, Style { position: Position::Relative, padding: pad(4), ..cell() }, 30, 10);
    let a = b.add(c, abs(5, 6, 7, 8));
    let l = b.lay();
    let cr = l.r(c);
    // Its baseline (4 + 10) moves down to the other's (20): the row is 24.
    assert_eq!(cr, (70.0, 10.0, 38.0, 24.0));
    // The cell's padding box is its containing block.
    assert_eq!(l.r(a), (cr.0 + 5.0, cr.1 + 6.0, 7.0, 8.0));
}

#[test]
fn an_abspos_box_in_a_middle_aligned_cell() {
    // Its containing block is the cell's padding box, which takes the whole row.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    b.block_cell(r, cell(), 50, 100);
    let c = b.block_cell(r, Style { position: Position::Relative, ..valign(cell(), VerticalAlign::Middle) }, 30, 10);
    let a = b.add(c, Style { position: Position::Absolute, inset: PhysicalSides::new(Inset::Auto, Inset::Auto, Inset::px(0), Inset::px(0)), ..h(w(Style::default(), 5), 5) });
    let l = b.lay();
    assert_eq!(l.r(a), (50.0, 95.0, 5.0, 5.0));
}

#[test]
fn an_abspos_box_reaches_past_unpositioned_cells_to_the_table() {
    let mut b = Tb::new(Style { position: Position::Relative, border_width: border(2), ..spacing(table(), 4, 4) });
    let r = b.row(b.table);
    let c = b.block_cell(r, cell(), 30, 10);
    let a = b.add(c, abs(1, 1, 3, 3));
    let l = b.lay();
    // The table's padding box: inside its 2px border.
    assert_eq!(l.r(a), (3.0, 3.0, 3.0, 3.0));
}

#[test]
fn an_abspos_box_keeps_its_static_position_in_its_cell() {
    let mut b = Tb::new(Style { position: Position::Relative, ..table() });
    let r = b.row(b.table);
    b.block_cell(r, cell(), 40, 10);
    let c = b.add(r, Style { padding: pad(3), ..cell() });
    b.add(c, h(w(Style::default(), 20), 30));
    let a = b.add(c, Style { position: Position::Absolute, ..h(w(Style::default(), 5), 5) });
    let l = b.lay();
    // After the 30px block, inside the 3px padding: (40 + 3, 3 + 30).
    assert_eq!(l.r(a), (43.0, 33.0, 5.0, 5.0));
}

#[test]
fn an_abspos_box_in_a_positioned_row() {
    let mut b = Tb::new(spacing(table(), 2, 2));
    let r0 = b.row(b.table);
    b.block_cell(r0, cell(), 40, 10);
    let r1 = b.add(b.table, Style { position: Position::Relative, ..row() });
    let c = b.block_cell(r1, cell(), 40, 10);
    let a = b.add(c, abs(0, 0, 5, 5));
    let l = b.lay();
    assert_eq!(l.r(r1), (2.0, 14.0, 40.0, 10.0));
    assert_eq!(l.r(a), (2.0, 14.0, 5.0, 5.0));
}

#[test]
fn an_abspos_child_of_a_table_is_not_a_cell() {
    let mut b = Tb::new(Style { position: Position::Relative, ..table() });
    let a = b.add(b.table, abs(10, 10, 5, 5));
    let r = b.row(b.table);
    let c = b.block_cell(r, cell(), 40, 10);
    let made = fix_up_tables(&mut b.t.tree, b.t.root);
    // The positioned box is a child of the table like any non-table box: it goes into an
    // anonymous row and cell.
    assert_eq!(made.len(), 2);
    let l = b.t.layout800();
    assert_eq!(l.r(a), (10.0, 10.0, 5.0, 5.0));
    assert_eq!(l.r(c).1, 0.0);
}

#[test]
fn a_relatively_positioned_cell_moves_alone() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let a = b.block_cell(r, Style { position: Position::Relative, inset: PhysicalSides::new(Inset::px(5), Inset::Auto, Inset::Auto, Inset::px(7)), ..cell() }, 40, 10);
    let c = b.block_cell(r, cell(), 40, 10);
    let l = b.lay();
    assert_eq!(l.r(a), (7.0, 5.0, 40.0, 10.0));
    assert_eq!(l.r(c), (40.0, 0.0, 40.0, 10.0));
}

#[test]
fn a_relatively_positioned_row_moves_its_cells() {
    let mut b = Tb::new(table());
    let r = b.add(b.table, Style { position: Position::Relative, inset: PhysicalSides::new(Inset::px(3), Inset::Auto, Inset::Auto, Inset::Auto), ..row() });
    let a = b.block_cell(r, cell(), 40, 10);
    let l = b.lay();
    assert_eq!(l.r(a), (0.0, 3.0, 40.0, 10.0));
}

#[test]
fn a_fixed_box_in_a_cell_is_in_the_viewport() {
    let mut b = Tb::new(Style { margin: m4(50, 50, 50, 50), ..table() });
    let r = b.row(b.table);
    let c = b.block_cell(r, Style { position: Position::Relative, ..cell() }, 40, 10);
    let a = b.add(c, Style { position: Position::Fixed, ..abs(1, 2, 3, 4) });
    let l = b.lay();
    assert_eq!(l.r(a), (1.0, 2.0, 3.0, 4.0));
}

// Intrinsic sizes.

#[test]
fn a_table_in_a_float_shrinks_to_its_columns() {
    let mut t = T::root();
    let f = t.add(t.root, Style { float: Float::Left, ..Style::default() });
    let tb = t.add(f, table());
    let r = t.add(tb, row());
    let c = t.add(r, cell());
    t.add_text(c, text(30, 120, 10));
    let c2 = t.add(r, Style { padding: pad(5), ..cell() });
    t.add_text(c2, text(10, 40, 10));
    fix_up_tables(&mut t.tree, t.root);
    let l = t.layout800();
    assert_eq!(l.r(f).2, 170.0);
}

#[test]
fn a_table_in_a_narrow_float_takes_its_min_content() {
    let mut t = T::root();
    let p = t.add(t.root, Style { width: Size::px(20), ..Style::default() });
    let f = t.add(p, Style { float: Float::Left, ..Style::default() });
    let tb = t.add(f, spacing(table(), 3, 0));
    let r = t.add(tb, row());
    let c = t.add(r, cell());
    t.add_text(c, text(30, 120, 10));
    let c2 = t.add(r, cell());
    t.add_text(c2, text(10, 40, 10));
    let l = t.layout800();
    assert_eq!(l.r(f).2, 49.0);
}

#[test]
fn a_tables_padding_and_border_count_in_its_intrinsic_size() {
    let mut t = T::root();
    let f = t.add(t.root, Style { float: Float::Left, ..Style::default() });
    let tb = t.add(f, Style { padding: pad(4), border_width: border(1), ..table() });
    let r = t.add(tb, row());
    let c = t.add(r, cell());
    t.add_text(c, text(30, 120, 10));
    let l = t.layout800();
    assert_eq!(l.r(f).2, 130.0);
    assert_eq!(l.r(tb).2, 130.0);
}

#[test]
fn a_collapsed_tables_intrinsic_size_has_its_half_borders() {
    let mut t = T::root();
    let f = t.add(t.root, Style { float: Float::Left, ..Style::default() });
    let tb = t.add(f, collapse(table()));
    let r = t.add(tb, row());
    let c = t.add(r, bw(cell(), 6));
    t.add_text(c, text(30, 120, 10));
    let l = t.layout800();
    assert_eq!(l.r(tb).2, 132.0);
    assert_eq!(l.r(f).2, 132.0);
}

#[test]
fn a_table_as_a_flex_item() {
    let mut t = T::root();
    let fl = t.add(t.root, Style { display_inner: DisplayInner::Flex, width: Size::px(500), ..Style::default() });
    let tb = t.add(fl, table());
    let r = t.add(tb, row());
    let c = t.add(r, cell());
    t.add_text(c, text(30, 120, 10));
    let other = t.add(fl, Style { flex_grow: 1.0, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(tb).2, 120.0);
    assert_eq!(l.r(other).0, 120.0);
}

#[test]
fn a_stretched_flex_item_table_takes_the_lines_height() {
    let mut t = T::root();
    let fl = t.add(t.root, Style { display_inner: DisplayInner::Flex, height: Size::px(80), ..Style::default() });
    let tb = t.add(fl, table());
    let r = t.add(tb, row());
    let c = t.add(r, cell());
    t.add_text(c, text(30, 120, 10));
    let l = t.layout800();
    assert_eq!(l.r(tb).3, 80.0);
    assert_eq!(l.r(c).3, 80.0);
}

#[test]
fn a_table_as_a_grid_item() {
    let mut t = T::root();
    let g = t.add(t.root, Style {
        display_inner: DisplayInner::Grid,
        grid_template_columns: GridTemplate::sizes(&[TrackSize::AUTO, TrackSize::AUTO]),
        justify_items: SelfAlignment::new(SelfPosition::Start),
        ..w(Style::default(), 400)
    });
    let tb = t.add(g, table());
    let r = t.add(tb, row());
    let c = t.add(r, cell());
    t.add_text(c, text(30, 120, 10));
    t.add(g, Style::default());
    let l = t.layout800();
    assert_eq!(l.r(tb).2, 120.0);
}

#[test]
fn a_table_in_a_block_does_not_stretch() {
    let mut t = T::root();
    let d = t.add(t.root, Style { width: Size::px(500), ..Style::default() });
    let tb = t.add(d, table());
    let r = t.add(tb, row());
    let c = t.add(r, cell());
    t.add_text(c, text(30, 120, 10));
    let l = t.layout800();
    assert_eq!(l.r(tb), (0.0, 0.0, 120.0, 10.0));
}

#[test]
fn a_tables_margins_do_not_collapse_with_its_cells() {
    let mut t = T::root();
    let tb = t.add(t.root, Style { margin: mv(10, 10), ..table() });
    let r = t.add(tb, row());
    let c = t.add(r, cell());
    let inner = t.add(c, Style { margin: mv(20, 20), ..h(Style::default(), 5) });
    let after = t.add(t.root, h(Style::default(), 5));
    let l = t.layout800();
    assert_eq!(l.r(tb), (0.0, 10.0, 0.0, 45.0));
    assert_eq!(l.r(inner).1, 30.0);
    assert_eq!(l.r(after).1, 65.0);
}

#[test]
fn an_orthogonal_cell_is_measured_by_its_block_size() {
    // A vertical cell in a horizontal table: its width is its content's block size (20).
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let c = b.add(r, Style { writing_mode: VRL, ..cell() });
    b.add(c, Style { writing_mode: VRL, width: Size::px(20), height: Size::px(50), ..Style::default() });
    let l = b.lay();
    assert_eq!(l.r(c).2, 20.0);
    assert_eq!(l.r(c).3, 50.0);
}

#[test]
fn a_changed_cell_is_laid_out_again() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let c = b.cell(r, cell(), 10, 50, 10);
    b.cell(r, cell(), 10, 50, 10);
    let l = b.lay();
    assert_eq!(l.r(b.table).2, 100.0);
    let k = b.t.tree.children(c)[0];
    b.t.tree.set_kind(k, NodeKind::Text(text(10, 150, 10)));
    let l = b.t.layout800();
    assert_eq!(l.r(b.table).2, 200.0);
    assert_eq!(l.r(c).2, 150.0);
}

#[test]
fn a_thousand_rows_of_ten_columns() {
    grows_linearly(1000, thousand_rows_of_ten_columns);
}

fn thousand_rows_of_ten_columns(n: usize) -> f64 {
    let mut b = Tb::new(spacing(table(), 2, 2));
    let mut last = None;
    for i in 0..n as i32 {
        let r = b.row(b.table);
        let mut spanned = false;
        for j in 0..10 {
            // Now and then a cell spans two columns, and the row gives up its last cell.
            let span = (i + j) % 97 == 0 && j < 9;
            if spanned && j == 9 {
                continue;
            }
            spanned |= span;
            let s = if span { colspan(cell(), 2) } else { cell() };
            last = Some(b.cell(r, s, 10 + j, 30 + (i % 7) as i32 + j, 10 + (i % 3) as i32));
        }
    }
    let start = Instant::now();
    let l = b.lay();
    let took = start.elapsed();
    let tr = l.r(b.table);
    // Max-content of column j: 36 + j; ten columns and eleven spacings.
    assert_eq!(tr.2, (0..10).map(|j| 36.0 + j as f64).sum::<f64>() + 22.0);
    // Rows of 10, 11, 12 in turn and 2 between.
    let rows: f64 = (0..n).map(|i| 10.0 + (i % 3) as f64).sum::<f64>();
    assert_eq!(tr.3, rows + 2.0 * (n as f64 + 1.0));
    assert!(l.has(last.unwrap()));
    // Again, with nothing changed: from the cache, quicker than the first time.
    let start = Instant::now();
    b.t.layout800();
    let again = start.elapsed();
    assert!(again <= took, "{again:?} again, {took:?} the first time");
    took.as_secs_f64()
}

#[test]
fn a_thousand_columns_in_one_row_with_spans() {
    grows_linearly(1000, |n| {
        let mut b = Tb::new(table());
        let r0 = b.row(b.table);
        for _ in 0..n / 2 {
            b.cell(r0, colspan(cell(), 2), 10, 40, 10);
        }
        let r1 = b.row(b.table);
        for _ in 0..n {
            b.cell(r1, cell(), 5, 10, 10);
        }
        let start = Instant::now();
        let l = b.lay();
        let took = start.elapsed().as_secs_f64();
        // A spanning cell's min-content (10) goes half to each column: the min-content sum
        // (5,000 for a thousand) is past the 800 available.
        assert_eq!(l.r(b.table).2, 5.0 * n as f64);
        took
    });
}

#[test]
fn a_thousand_rows_aligned_at_the_top() {
    // Rows without baseline cells take their lowest cell's content bottom: one pass over the
    // cells, not one per row.
    grows_linearly(1000, |n| {
        let mut b = Tb::new(table());
        for _ in 0..n {
            let r = b.row(b.table);
            for _ in 0..10 {
                b.cell(r, valign(cell(), VerticalAlign::Top), 5, 10, 10);
            }
        }
        let start = Instant::now();
        let l = b.lay();
        let took = start.elapsed().as_secs_f64();
        assert_eq!(l.r(b.table), (0.0, 0.0, 100.0, 10.0 * n as f64));
        took
    });
}
