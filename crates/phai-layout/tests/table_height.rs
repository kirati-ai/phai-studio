//! Row heights, rowspans, the table height and vertical-align in cells (css-tables-3 §4.8,
//! CSS 2.2 §17.5.3), the table's baseline, and percentage heights inside cells.

mod common;
mod table_util;
use common::*;
use table_util::*;

#[test]
fn a_row_is_as_tall_as_its_tallest_cell() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let a = b.block_cell(r, cell(), 20, 30, );
    let c = b.block_cell(r, cell(), 20, 50);
    let l = b.lay();
    assert_eq!(l.r(r).3, 50.0);
    assert_eq!(l.r(a).3, 50.0);
    assert_eq!(l.r(c).3, 50.0);
}

#[test]
fn a_row_height_is_a_minimum() {
    let mut b = Tb::new(table());
    let r = b.add(b.table, h(row(), 40));
    let a = b.block_cell(r, cell(), 20, 10);
    let l = b.lay();
    assert_eq!(l.r(a).3, 40.0);
    let mut b = Tb::new(table());
    let r = b.add(b.table, h(row(), 40));
    let a = b.block_cell(r, cell(), 20, 60);
    assert_eq!(b.lay().r(a).3, 60.0);
}

#[test]
fn a_cell_height_is_a_minimum_for_its_row() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let a = b.block_cell(r, h(cell(), 45), 20, 10);
    let c = b.block_cell(r, cell(), 20, 10);
    let l = b.lay();
    assert_eq!((l.r(a).3, l.r(c).3), (45.0, 45.0));
}

#[test]
fn a_cell_height_counts_its_padding() {
    // A content-box height of 30 with 5px padding: 40 in all.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let a = b.block_cell(r, Style { padding: pad(5), ..h(cell(), 30) }, 20, 10);
    assert_eq!(b.lay().r(a).3, 40.0);
}

#[test]
fn vertical_spacing_goes_between_rows() {
    let mut b = Tb::new(spacing(table(), 0, 7));
    let c = b.grid(b.table, &[&[(10, 10, 10)], &[(10, 10, 20)]]);
    let l = b.lay();
    assert_eq!(l.r(c[0][0]).1, 7.0);
    assert_eq!(l.r(c[1][0]).1, 24.0);
    assert_eq!(l.r(b.table).3, 51.0);
}

#[test]
fn a_rowspan_taller_than_its_rows_grows_them() {
    // 100 over rows of 20 and 30: the 50 more goes by their heights (20 and 30). Aligned at the
    // top: at the baseline, its baseline (100, its content's bottom) would set row 0's.
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    let s = b.block_cell(r0, valign(rowspan(cell(), 2), VerticalAlign::Top), 10, 100);
    b.block_cell(r0, cell(), 10, 20);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 10, 30);
    let l = b.lay();
    assert_eq!(l.r(r0).3, 40.0);
    assert_eq!(l.r(r1).3, 60.0);
    assert_eq!(l.r(s).3, 100.0);
}

#[test]
fn a_rowspan_cells_baseline_joins_its_first_row() {
    // "multi-row cells ... considered as having an height of 0px but their baseline is taken
    // into account": the 20px cell moves down to the 100px cell's baseline.
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    b.block_cell(r0, rowspan(cell(), 2), 10, 100);
    let c = b.block_cell(r0, cell(), 10, 20);
    b.row(b.table);
    let l = b.lay();
    assert_eq!(l.r(r0).3, 100.0);
    assert_eq!(l.content(c).1, 80.0);
}

#[test]
fn a_rowspan_over_empty_rows_gives_its_height_to_the_last() {
    // Every row it spans is empty: the last one takes it all (WPT css-tables/tentative/
    // rowspan-height-redistribution.html, as browsers do).
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    b.block_cell(r0, valign(rowspan(cell(), 3), VerticalAlign::Top), 10, 90);
    let r1 = b.row(b.table);
    let r2 = b.row(b.table);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3, l.r(r2).3), (0.0, 0.0, 90.0));
}

#[test]
fn a_baseline_rowspan_with_no_line_takes_its_first_row_to_its_bottom() {
    // Its baseline is its content's bottom (§17.5.3), and a row reaches down to its baseline:
    // the first row is 90 tall and the empty rows below it none (as Chrome).
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    b.block_cell(r0, rowspan(cell(), 3), 10, 90);
    let r1 = b.row(b.table);
    let r2 = b.row(b.table);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3, l.r(r2).3), (90.0, 0.0, 0.0));
}

#[test]
fn a_rowspan_counts_the_spacing_between_its_rows() {
    // 50 over two empty rows 10 apart: the last row takes the 40 left.
    let mut b = Tb::new(spacing(table(), 0, 10));
    let r0 = b.row(b.table);
    let s = b.block_cell(r0, valign(rowspan(cell(), 2), VerticalAlign::Top), 10, 50);
    let r1 = b.row(b.table);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3), (0.0, 40.0));
    assert_eq!(l.r(s).3, 50.0);
}

#[test]
fn a_short_rowspan_takes_its_rows_height() {
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    let s = b.block_cell(r0, rowspan(cell(), 2), 10, 5);
    b.block_cell(r0, cell(), 10, 20);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 10, 20);
    assert_eq!(b.lay().r(s).3, 40.0);
}

#[test]
fn nested_rowspans_are_taken_inner_first() {
    // The span of 2 lies within the span of 3: it goes first, its 60 to the last of its empty
    // rows; then the span of 3 needs 60 more, which goes to the only row that is not empty.
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    b.block_cell(r0, valign(rowspan(cell(), 3), VerticalAlign::Top), 10, 120);
    b.block_cell(r0, valign(rowspan(cell(), 2), VerticalAlign::Top), 10, 60);
    let r1 = b.row(b.table);
    let r2 = b.row(b.table);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3, l.r(r2).3), (0.0, 120.0, 0.0));
}

#[test]
fn a_rowspan_grows_rows_where_another_rowspan_starts() {
    // A 50 tall cell over four empty rows, a second rowspan starting in the last of them: that
    // row is likely to grow, and takes the 50; the second cell's 100 then goes to it too, the
    // only row it spans that is not empty (WPT "First row wins").
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    b.block_cell(r0, valign(rowspan(cell(), 4), VerticalAlign::Top), 10, 50);
    b.block_cell(r0, cell(), 10, 0);
    let r1 = b.row(b.table);
    let r2 = b.row(b.table);
    let r3 = b.row(b.table);
    b.block_cell(r3, cell(), 10, 0);
    b.block_cell(r3, valign(rowspan(cell(), 3), VerticalAlign::Top), 10, 100);
    let r4 = b.row(b.table);
    let r5 = b.row(b.table);
    let l = b.lay();
    let hs: Vec<f64> = [r0, r1, r2, r3, r4, r5].iter().map(|&r| l.r(r).3).collect();
    assert_eq!(hs, vec![0.0, 0.0, 0.0, 100.0, 0.0, 0.0]);
}

#[test]
fn a_rowspan_leaves_fixed_rows_while_others_can_grow() {
    // A 30px row and an auto row of 20: the auto row takes all of the 50 more.
    let mut b = Tb::new(table());
    let r0 = b.add(b.table, h(row(), 30));
    b.block_cell(r0, valign(rowspan(cell(), 2), VerticalAlign::Top), 10, 100);
    b.block_cell(r0, cell(), 10, 10);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 10, 20);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3), (30.0, 70.0));
}

#[test]
fn a_rowspan_over_fixed_rows_only_grows_them_by_their_heights() {
    // Rows of 20, 20 and 40 px: 100 makes them 25, 25 and 50.
    let mut b = Tb::new(table());
    let rows: Vec<NodeId> = [20, 20, 40].iter().map(|&px| b.add(b.table, h(row(), px))).collect();
    b.block_cell(rows[0], valign(rowspan(cell(), 3), VerticalAlign::Top), 10, 100);
    for &r in &rows {
        b.block_cell(r, cell(), 10, 5);
    }
    let l = b.lay();
    let hs: Vec<f64> = rows.iter().map(|&r| l.r(r).3).collect();
    assert_eq!(hs, vec![25.0, 25.0, 50.0]);
}

#[test]
fn an_empty_row_takes_nothing_from_a_rowspan_beside_full_ones() {
    // Rows of 20, nothing and 20: the 100 tall cell's 60 more goes to the two full rows.
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    b.block_cell(r0, valign(rowspan(cell(), 3), VerticalAlign::Top), 10, 100);
    b.block_cell(r0, cell(), 10, 20);
    let r1 = b.row(b.table);
    let r2 = b.row(b.table);
    b.block_cell(r2, cell(), 10, 20);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3, l.r(r2).3), (50.0, 0.0, 50.0));
}

#[test]
fn a_table_height_grows_auto_rows_by_their_heights() {
    // The 40 more goes to the auto rows, 10 and 30 tall, in proportion (WPT css-tables/
    // tentative/tbody-height-redistribution.html, as browsers); the 20px row keeps its height.
    let mut b = Tb::new(h(table(), 100));
    let r0 = b.add(b.table, h(row(), 20));
    b.block_cell(r0, cell(), 10, 10);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 10, 10);
    let r2 = b.row(b.table);
    b.block_cell(r2, cell(), 10, 30);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3, l.r(r2).3), (20.0, 20.0, 60.0));
}

#[test]
fn a_table_height_grows_rows_with_lengths_by_their_heights_when_none_is_auto() {
    // 20 and 40: the 40 more goes 1:2, as Chrome.
    let mut b = Tb::new(h(table(), 100));
    let r0 = b.add(b.table, h(row(), 20));
    let r1 = b.add(b.table, h(row(), 40));
    let l = b.lay();
    let (a, c) = (l.r(r0).3, l.r(r1).3);
    assert!((a - 100.0 / 3.0).abs() < 0.05 && (a + c - 100.0).abs() < 0.01, "{a} {c}");
}

#[test]
fn percentage_rows_take_their_share_of_the_table() {
    // "Its reference size is the largest of its initial base height and its new base height":
    // 50% of 200 is 100; the auto row takes the rest.
    let mut b = Tb::new(h(table(), 200));
    let r0 = b.add(b.table, Style { height: Size::percent(50.0), ..row() });
    b.block_cell(r0, cell(), 10, 10);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 10, 10);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3), (100.0, 100.0));
}

#[test]
fn percentage_rows_share_by_weighted_mean() {
    // base 10 and 10; references 150 (75% of 200) and 10: the table needs 200, past both sums:
    // the auto row takes the 40 more.
    let mut b = Tb::new(h(table(), 200));
    let r0 = b.add(b.table, Style { height: Size::percent(75.0), ..row() });
    b.block_cell(r0, cell(), 10, 10);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 10, 10);
    let l = b.lay();
    assert_eq!((l.r(r0).3, l.r(r1).3), (150.0, 50.0));
    // 100: between base (20) and references (160): t = 80 / 140.
    let mut b = Tb::new(h(table(), 100));
    let r0 = b.add(b.table, Style { height: Size::percent(75.0), ..row() });
    b.block_cell(r0, cell(), 10, 10);
    let r1 = b.row(b.table);
    b.block_cell(r1, cell(), 10, 10);
    let l = b.lay();
    // 100 * 75% = 75 as the reference: base 20, references 85; t = 80 / 65 > 1, past both.
    assert_eq!((l.r(r0).3, l.r(r1).3), (75.0, 25.0));
}

/// The heights of `nodes` in a table 100 tall, its children made by `make`.
fn heights(make: impl FnOnce(&mut Tb) -> Vec<NodeId>) -> Vec<f64> {
    let mut b = Tb::new(h(table(), 100));
    let nodes = make(&mut b);
    let l = b.lay();
    nodes.iter().map(|&n| l.r(n).3).collect()
}

fn section(b: &mut Tb, s: Style, cells: &[i32]) -> NodeId {
    let g = b.add(b.table, s);
    for &px in cells {
        let r = b.row(g);
        b.block_cell(r, cell(), 10, px);
    }
    g
}

fn pct(s: Style, v: f32) -> Style {
    Style { height: Size::percent(v), ..s }
}

#[test]
fn the_tables_extra_height_goes_to_its_bodies_not_its_header_or_footer() {
    // WPT css-tables/tentative/table-height-redistribution.html "thead with td", "tfoot with td".
    let hs = heights(|b| vec![section(b, thead(), &[20]), section(b, tbody(), &[0]), section(b, tfoot(), &[10])]);
    assert_eq!(hs, vec![20.0, 70.0, 10.0]);
}

#[test]
fn a_header_and_footer_alone_share_the_extra_height() {
    // With no other section they take it, in proportion to their heights (as Chrome).
    let hs = heights(|b| vec![section(b, thead(), &[20]), section(b, tfoot(), &[20])]);
    assert_eq!(hs, vec![50.0, 50.0]);
}

#[test]
fn two_bodies_share_the_extra_height() {
    // "2 tbody": 50 and 50.
    // "single empty tbody": a body with no rows takes it too.
    assert_eq!(heights(|b| vec![section(b, tbody(), &[])]), vec![100.0]);
    let hs = heights(|b| {
        let g0 = b.add(b.table, tbody());
        b.row(g0);
        let g1 = b.add(b.table, tbody());
        b.row(g1);
        vec![g0, g1]
    });
    assert_eq!(hs, vec![50.0, 50.0]);
}

#[test]
fn an_auto_body_takes_the_extra_before_one_with_a_height() {
    // "2 tbody, 40px, auto" and "40%, auto": 40 and 60; "40%, 40px": 40 and 60.
    assert_eq!(heights(|b| vec![section(b, h(tbody(), 40), &[10]), section(b, tbody(), &[10])]), vec![40.0, 60.0]);
    assert_eq!(heights(|b| vec![section(b, pct(tbody(), 40.0), &[10]), section(b, tbody(), &[10])]), vec![40.0, 60.0]);
    assert_eq!(heights(|b| vec![section(b, pct(tbody(), 40.0), &[10]), section(b, h(tbody(), 40), &[10])]), vec![40.0, 60.0]);
}

#[test]
fn percentage_bodies_reach_their_share_then_grow_by_it() {
    // 50% and 30% of 100, the 20 left in proportion: 62.5 and 37.5 (as Chrome).
    assert_eq!(heights(|b| vec![section(b, pct(tbody(), 50.0), &[5]), section(b, pct(tbody(), 30.0), &[5])]), vec![62.5, 37.5]);
}

#[test]
fn a_percentage_never_makes_the_table_taller() {
    // "tbody has percentage height > table", "tr has percentage height > table": 100.
    let mut b = Tb::new(h(table(), 100));
    let g = section(&mut b, pct(tbody(), 200.0), &[5]);
    let l = b.lay();
    assert_eq!((l.r(b.table).3, l.r(g).3), (100.0, 100.0));
    let mut b = Tb::new(h(table(), 100));
    let g = b.add(b.table, tbody());
    let r = b.add(g, pct(row(), 200.0));
    b.block_cell(r, cell(), 10, 5);
    let l = b.lay();
    assert_eq!((l.r(b.table).3, l.r(g).3, l.r(r).3), (100.0, 100.0, 100.0));
}

#[test]
fn a_body_height_can_make_the_table_taller() {
    // "tbody has fixed height > table": 200.
    let mut b = Tb::new(h(table(), 100));
    let g = section(&mut b, h(tbody(), 200), &[5]);
    let l = b.lay();
    assert_eq!((l.r(b.table).3, l.r(g).3), (200.0, 200.0));
}

/// The heights of the rows of a tbody `size` tall in an auto table; each row is (its height:
/// None auto, Some(px) or a negative percentage; its cell's content height).
fn rows_in_body(size: i32, rows: &[(Option<i32>, i32)]) -> Vec<f64> {
    let mut b = Tb::new(table());
    let g = b.add(b.table, h(tbody(), size));
    let ids: Vec<NodeId> = rows
        .iter()
        .map(|&(hh, px)| {
            let s = match hh {
                None => row(),
                Some(v) if v < 0 => pct(row(), -v as f32),
                Some(v) => h(row(), v),
            };
            let r = b.add(g, s);
            b.block_cell(r, cell(), 10, px);
            r
        })
        .collect();
    let l = b.lay();
    ids.iter().map(|&r| l.r(r).3).collect()
}

#[test]
fn a_body_height_goes_to_its_rows() {
    // WPT css-tables/tentative/tbody-height-redistribution.html.
    // "three": auto rows of 10 and 30 in 100: 25 and 75.
    assert_eq!(rows_in_body(100, &[(None, 10), (None, 30)]), vec![25.0, 75.0]);
    // "four": a 10px row and an auto one: 10 and 90.
    assert_eq!(rows_in_body(100, &[(Some(10), 0), (None, 5)]), vec![10.0, 90.0]);
    // "five": 25 %, 50 % and auto: 25, 50, 25.
    assert_eq!(rows_in_body(100, &[(Some(-25), 5), (Some(-50), 5), (None, 5)]), vec![25.0, 50.0, 25.0]);
    // "seven": 20px, 30px and two auto rows: 20, 30, 25, 25.
    assert_eq!(rows_in_body(100, &[(Some(20), 5), (Some(30), 5), (None, 5), (None, 5)]), vec![20.0, 30.0, 25.0, 25.0]);
    // "eight", "eightplus": an empty auto row still takes it all from the rows with lengths.
    assert_eq!(rows_in_body(100, &[(Some(20), 5), (Some(30), 5), (None, 0)]), vec![20.0, 30.0, 50.0]);
    assert_eq!(rows_in_body(100, &[(None, 0), (Some(20), 5), (Some(30), 5)]), vec![50.0, 20.0, 30.0]);
    // "ten": a 0px row stays 0; the two empty auto rows share 50.
    assert_eq!(rows_in_body(50, &[(Some(0), 0), (None, 0), (None, 0)]), vec![0.0, 25.0, 25.0]);
    // "six": a row taller than its body makes the body taller.
    assert_eq!(rows_in_body(100, &[(Some(125), 5)]), vec![125.0]);
}

#[test]
fn a_table_height_smaller_than_its_rows_is_ignored() {
    let mut b = Tb::new(h(table(), 10));
    let r0 = b.row(b.table);
    b.block_cell(r0, cell(), 10, 50);
    assert_eq!(b.lay().r(b.table).3, 50.0);
}

#[test]
fn a_border_box_table_height() {
    let mut b = Tb::new(Style { box_sizing: BoxSizing::BorderBox, border_width: border(10), ..h(table(), 100) });
    let r0 = b.row(b.table);
    b.block_cell(r0, cell(), 10, 10);
    let l = b.lay();
    assert_eq!(l.r(b.table).3, 100.0);
    assert_eq!(l.r(r0).3, 80.0);
}

#[test]
fn min_height_and_max_height_of_the_table() {
    let mut b = Tb::new(Style { min_height: Size::px(70), ..table() });
    let r0 = b.row(b.table);
    b.block_cell(r0, cell(), 10, 10);
    assert_eq!(b.lay().r(r0).3, 70.0);
    let mut b = Tb::new(Style { max_height: Size::px(5), ..table() });
    let r0 = b.row(b.table);
    b.block_cell(r0, cell(), 10, 10);
    assert_eq!(b.lay().r(r0).3, 10.0);
}

// vertical-align.

fn align_row(v: VerticalAlign) -> (Rect, Rect) {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    b.block_cell(r, cell(), 10, 60);
    let c = b.block_cell(r, valign(cell(), v), 10, 20);
    let l = b.lay();
    (l.r(c), l.content(c))
}

#[test]
fn vertical_align_top() {
    let (bx, ct) = align_row(VerticalAlign::Top);
    assert_eq!(bx.3, 60.0);
    assert_eq!(ct.1, 0.0);
}

#[test]
fn vertical_align_middle() {
    let (_, ct) = align_row(VerticalAlign::Middle);
    assert_eq!(ct.1, 20.0);
}

#[test]
fn vertical_align_bottom() {
    let (_, ct) = align_row(VerticalAlign::Bottom);
    assert_eq!(ct.1, 40.0);
}

#[test]
fn other_vertical_align_values_are_baseline() {
    // "Other values do not apply to cells; the cell is aligned at the baseline instead."
    let (_, a) = align_row(VerticalAlign::Super);
    let (_, b) = align_row(VerticalAlign::Baseline);
    assert_eq!(a, b);
}

// align-content in cells (css-align-3 §5.4): other than `normal`, it aligns the content in
// place of vertical-align.

fn align_content_row(v: VerticalAlign, a: ContentPosition) -> Rect {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    b.block_cell(r, cell(), 10, 60);
    let c = b.block_cell(r, Style { align_content: ContentAlignment::new(a), ..valign(cell(), v) }, 10, 20);
    b.lay().content(c)
}

#[test]
fn align_content_aligns_a_cells_content() {
    assert_eq!(align_content_row(VerticalAlign::Baseline, ContentPosition::Center).1, 20.0);
    assert_eq!(align_content_row(VerticalAlign::Baseline, ContentPosition::End).1, 40.0);
    assert_eq!(align_content_row(VerticalAlign::Baseline, ContentPosition::FlexEnd).1, 40.0);
}

#[test]
fn align_content_wins_over_vertical_align() {
    assert_eq!(align_content_row(VerticalAlign::Bottom, ContentPosition::Start).1, 0.0);
    assert_eq!(align_content_row(VerticalAlign::Top, ContentPosition::End).1, 40.0);
    // `normal` leaves it to vertical-align.
    assert_eq!(align_content_row(VerticalAlign::Bottom, ContentPosition::Normal).1, 40.0);
}

#[test]
fn align_content_distributions_fall_back() {
    // css-align-3 §4.3: space-between is start, space-around and space-evenly are safe center.
    assert_eq!(align_content_row(VerticalAlign::Baseline, ContentPosition::SpaceBetween).1, 0.0);
    assert_eq!(align_content_row(VerticalAlign::Baseline, ContentPosition::SpaceAround).1, 20.0);
    assert_eq!(align_content_row(VerticalAlign::Baseline, ContentPosition::SpaceEvenly).1, 20.0);
}

#[test]
fn an_align_content_cell_takes_no_part_in_the_rows_baseline() {
    // Text of line height 10 and 30 on baseline: the short one moves down 16 (as below). A
    // third cell, aligned by align-content: end, does not change the row's baseline.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let a = b.cell(r, cell(), 10, 10, 10);
    b.cell(r, cell(), 10, 10, 30);
    let e = b.cell(r, Style { align_content: ContentAlignment::new(ContentPosition::End), ..cell() }, 10, 10, 50);
    let l = b.lay();
    assert_eq!(l.content(a).1, 16.0);
    assert_eq!(l.content(e).1, 0.0);
}

#[test]
fn baseline_cells_line_up_their_first_lines() {
    // Text of line height 10 (baseline 8) and 30 (baseline 24): the short one moves down 16.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let a = b.cell(r, cell(), 10, 10, 10);
    let c = b.cell(r, cell(), 10, 10, 30);
    let l = b.lay();
    assert_eq!(l.content(a).1, 16.0);
    assert_eq!(l.content(c).1, 0.0);
    assert_eq!(l.r(r).3, 30.0);
}

#[test]
fn baseline_alignment_can_make_a_row_taller() {
    // Cell A: text 30 (baseline 24) then a 40px block: 70 tall. Cell B: text 10 (baseline 8),
    // then a block of 60: 70 tall. B moves down 16: the row is 86.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let a = b.t.add(r, cell());
    b.t.add_text(a, text(10, 10, 30));
    b.t.add(a, h(Style::default(), 40));
    let c = b.t.add(r, cell());
    b.t.add_text(c, text(10, 10, 10));
    b.t.add(c, h(Style::default(), 60));
    let l = b.lay();
    assert_eq!(l.r(r).3, 86.0);
    assert_eq!(l.content(c).1, 16.0);
}

#[test]
fn a_cell_without_lines_has_its_baseline_at_its_content_bottom() {
    // Block cell of 30 (baseline 30) beside text of line height 10 (baseline 8): the text moves
    // down 22.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    b.block_cell(r, cell(), 10, 30);
    let c = b.cell(r, cell(), 10, 10, 10);
    let l = b.lay();
    assert_eq!(l.content(c).1, 22.0);
    assert_eq!(l.r(r).3, 32.0);
}

#[test]
fn padding_moves_the_cell_baseline() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let a = b.cell(r, Style { padding: pad(10), ..cell() }, 10, 10, 10);
    let c = b.cell(r, cell(), 10, 10, 10);
    let l = b.lay();
    assert_eq!(l.content(a).1, 10.0);
    assert_eq!(l.content(c).1, 10.0);
    assert_eq!(l.r(r).3, 30.0);
}

#[test]
fn the_tables_baseline_is_its_first_rows() {
    // An inline-table on a line of text: its first row's baseline (8, the text's) meets the
    // line's.
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let c = b.cell(r, Style { padding: pad(6), ..cell() }, 10, 10, 10);
    b.cell(r, cell(), 10, 10, 30);
    let _ = c;
    let l = b.lay();
    let frag = l.child_of(b.t.root, b.table);
    // The second cell's baseline is 24, the first's 14: the row's is 24.
    assert_eq!(frag.fragment.first_baseline, Some(Au::from_px(24)));
}

#[test]
fn an_empty_tables_baseline_is_its_content_bottom() {
    let mut b = Tb::new(Style { padding: pad(4), ..h(w(table(), 50), 20) });
    let l = b.lay();
    let frag = l.child_of(b.t.root, b.table);
    assert_eq!(frag.fragment.first_baseline, Some(Au::from_px(24)));
}

#[test]
fn a_caption_moves_the_baseline_down() {
    let mut b = Tb::new(table());
    b.add(b.table, h(caption(), 20));
    let r = b.row(b.table);
    b.cell(r, cell(), 10, 10, 10);
    let l = b.lay();
    assert_eq!(l.child_of(b.t.root, b.table).fragment.first_baseline, Some(Au::from_px(28)));
}

#[test]
fn a_row_without_baseline_cells_takes_its_lowest_cells_bottom() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    b.block_cell(r, valign(cell(), VerticalAlign::Top), 10, 20);
    b.block_cell(r, valign(cell(), VerticalAlign::Top), 10, 35);
    let l = b.lay();
    assert_eq!(l.child_of(b.table, r).fragment.first_baseline, Some(Au::from_px(35)));
}

#[test]
fn percentage_heights_in_a_cell_of_a_sized_table() {
    // "if the computed height of its table-root ancestor is a length or percentage": a second
    // layout of the cell's content, its percentages against the cell's height.
    let mut b = Tb::new(h(table(), 100));
    let r = b.row(b.table);
    let c = b.t.add(r, cell());
    let inner = b.t.add(c, Style { height: Size::percent(50.0), ..Style::default() });
    let l = b.lay();
    assert_eq!(l.r(c).3, 100.0);
    assert_eq!(l.r(inner).3, 50.0);
}

#[test]
fn percentage_heights_in_a_cell_of_an_auto_table_are_auto() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    b.block_cell(r, cell(), 10, 80);
    let c = b.t.add(r, cell());
    let inner = b.t.add(c, Style { height: Size::percent(50.0), ..Style::default() });
    let l = b.lay();
    assert_eq!(l.r(inner).3, 0.0);
}

#[test]
fn a_cell_with_a_height_resolves_percentages() {
    let mut b = Tb::new(table());
    let r = b.row(b.table);
    let c = b.t.add(r, h(cell(), 60));
    let inner = b.t.add(c, Style { height: Size::percent(50.0), ..Style::default() });
    let l = b.lay();
    assert_eq!(l.r(inner).3, 30.0);
}
