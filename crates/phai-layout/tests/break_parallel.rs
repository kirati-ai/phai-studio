//! Flex, grid and table content across breaks: css-break-3 §2.1 "Parallel Fragmentation
//! Flows": "The contents of each table cell in a single table row", "each grid item in a
//! single grid row", "each flex item in a flex layout row" ... "are considered parallel flows";
//! each item breaks on its own, a row that must move whole moves whole, and gaps at a break
//! are left out.

mod break_util;
mod common;
use break_util::*;
use common::*;

fn flex() -> Style {
    Style { display_inner: DisplayInner::Flex, ..Style::default() }
}

fn grid2(gap: i32) -> Style {
    Style {
        display_inner: DisplayInner::Grid,
        grid_template_columns: GridTemplate::sizes(&[TrackSize::px(50), TrackSize::px(50)]),
        row_gap: LengthPercentage::px(gap),
        ..Style::default()
    }
}

fn mono(h: i32) -> Style {
    Style { overflow_y: Overflow::Auto, ..hb(h) }
}

fn sized(w: i32, h: i32) -> Style {
    Style { width: Size::px(w), height: Size::px(h), ..Style::default() }
}

#[test]
fn flex_items_in_a_row_break_on_their_own() {
    let mut t = T::root();
    let f = t.add(t.root, flex());
    let a = t.add(f, sized(50, 150));
    let b = t.add(f, Style { overflow_y: Overflow::Auto, ..sized(50, 40) });
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, a), vec![(0, (0.0, 0.0, 50.0, 100.0)), (1, (0.0, 0.0, 50.0, 50.0))]);
    assert_eq!(on_pages(&p, b), vec![(0, (50.0, 0.0, 50.0, 40.0))]);
    assert_eq!(on_pages(&p, f), vec![(0, (0.0, 0.0, 100.0, 100.0)), (1, (0.0, 0.0, 100.0, 50.0))]);
}

#[test]
fn a_flex_row_with_an_item_that_must_move_moves_whole() {
    let mut t = T::root();
    t.add(t.root, hb(70));
    let f = t.add(t.root, flex());
    let a = t.add(f, sized(50, 60));
    let b = t.add(f, Style { overflow_y: Overflow::Auto, ..sized(50, 50) });
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, f), vec![(1, (0.0, 0.0, 100.0, 60.0))]);
    assert_eq!(on_pages(&p, a), vec![(1, (0.0, 0.0, 50.0, 60.0))]);
    assert_eq!(on_pages(&p, b), vec![(1, (50.0, 0.0, 50.0, 50.0))]);
}

#[test]
fn an_avoid_item_moves_its_flex_row() {
    let mut t = T::root();
    t.add(t.root, hb(70));
    let f = t.add(t.root, flex());
    t.add(f, sized(50, 60));
    let b = t.add(f, inside(sized(50, 50), BreakInside::Avoid));
    t.add(b, hb(25));
    t.add(b, hb(25));
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, f), vec![1]);
}

#[test]
fn breakable_flex_items_both_break() {
    let mut t = T::root();
    t.add(t.root, hb(70));
    let f = t.add(t.root, flex());
    let a = t.add(f, sized(50, 60));
    let b = t.add(f, sized(50, 40));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, a), vec![(0, (0.0, 70.0, 50.0, 30.0)), (1, (0.0, 0.0, 50.0, 30.0))]);
    assert_eq!(on_pages(&p, b), vec![(0, (50.0, 70.0, 50.0, 30.0)), (1, (50.0, 0.0, 50.0, 10.0))]);
}

#[test]
fn a_stretched_flex_item_grows_with_its_row() {
    // An item as tall as its line (stretched) stays as tall as the line after the break made it
    // longer: here the other item's image moved to the next page.
    let mut t = T::root();
    t.add(t.root, hb(50));
    let f = t.add(t.root, flex());
    let a = t.add(f, Style { width: Size::px(50), ..Style::default() });
    t.add(a, hb(40));
    {
        let r = a;
        img(&mut t, r, 50, 30);
    }
    let b = t.add(f, Style { width: Size::px(50), ..Style::default() });
    let p = paged(&t, 100, 100);
    // a: 40 then the image on the next page: 50 + 30. b is stretched to a's 70 and grows too.
    assert_eq!(on_pages(&p, a), vec![(0, (0.0, 50.0, 50.0, 50.0)), (1, (0.0, 0.0, 50.0, 30.0))]);
    assert_eq!(on_pages(&p, b), vec![(0, (50.0, 50.0, 50.0, 50.0)), (1, (50.0, 0.0, 50.0, 30.0))]);
}

#[test]
fn a_column_flex_container_breaks_between_items() {
    let mut t = T::root();
    let f = t.add(t.root, Style { flex_direction: FlexDirection::Column, ..flex() });
    let ids: Vec<NodeId> = (0..3).map(|_| t.add(f, mono(40))).collect();
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, ids[2]), vec![(1, (0.0, 0.0, 100.0, 40.0))]);
}

#[test]
fn wrapped_flex_lines_are_rows() {
    let mut t = T::root();
    let f = t.add(t.root, Style { flex_wrap: FlexWrap::Wrap, ..flex() });
    let ids: Vec<NodeId> = (0..6).map(|_| t.add(f, Style { overflow_y: Overflow::Auto, ..sized(50, 40) })).collect();
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, ids[3]), vec![0]);
    assert_eq!(on_pages(&p, ids[4]), vec![(1, (0.0, 0.0, 50.0, 40.0))]);
    assert_eq!(on_pages(&p, ids[5]), vec![(1, (50.0, 0.0, 50.0, 40.0))]);
}

#[test]
fn grid_rows_move_whole_and_the_gap_at_the_break_is_left_out() {
    let mut t = T::root();
    let g = t.add(t.root, grid2(10));
    let ids: Vec<NodeId> = (0..4).map(|_| t.add(g, mono(40))).collect();
    let p = paged(&t, 100, 60);
    assert_eq!(on_pages(&p, ids[1]), vec![(0, (50.0, 0.0, 50.0, 40.0))]);
    assert_eq!(on_pages(&p, ids[2]), vec![(1, (0.0, 0.0, 50.0, 40.0))]);
    assert_eq!(on_pages(&p, ids[3]), vec![(1, (50.0, 0.0, 50.0, 40.0))]);
}

#[test]
fn grid_items_break_inside_when_they_can() {
    let mut t = T::root();
    let g = t.add(t.root, grid2(10));
    let ids: Vec<NodeId> = (0..4).map(|_| t.add(g, hb(40))).collect();
    let p = paged(&t, 100, 60);
    assert_eq!(on_pages(&p, ids[2]), vec![(0, (0.0, 50.0, 50.0, 10.0)), (1, (0.0, 0.0, 50.0, 30.0))]);
}

#[test]
fn a_grid_item_spanning_rows_keeps_them_together_in_one_unit() {
    let mut t = T::root();
    t.add(t.root, hb(30));
    let g = t.add(t.root, grid2(0));
    let tall = t.add(g, Style { grid_row_end: GridLine::span(2), overflow_y: Overflow::Auto, ..hb(80) });
    let x = t.add(g, mono(40));
    let y = t.add(g, mono(40));
    let p = paged(&t, 100, 100);
    // The spanning item cannot break and does not fit under 30: its rows go to page 2.
    assert_eq!(pages_of(&p, tall), vec![1]);
    assert_eq!(pages_of(&p, x), vec![1]);
    assert_eq!(on_pages(&p, y), vec![(1, (50.0, 40.0, 50.0, 40.0))]);
}

#[test]
fn a_stretched_grid_item_fills_its_grown_row() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let g = t.add(t.root, grid2(0));
    let a = t.add(g, Style::default());
    t.add(a, hb(20));
    {
        let r = a;
        img(&mut t, r, 10, 30);
    }
    let b = t.add(g, Style::default());
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, b), vec![(0, (50.0, 60.0, 50.0, 40.0)), (1, (50.0, 0.0, 50.0, 30.0))]);
}

#[test]
fn table_rows_move_whole_when_a_cell_cannot_break() {
    let mut t = T::root();
    let tb = t.add(t.root, Style { display_inner: DisplayInner::Table, width: Size::px(100), ..Style::default() });
    let rows: Vec<NodeId> = (0..5)
        .map(|_| {
            let r = t.add(tb, Style { table_part: TablePart::Row, ..Style::default() });
            let c = t.add(r, Style { table_part: TablePart::Cell, ..Style::default() });
            img(&mut t, c, 20, 30);
            r
        })
        .collect();
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, rows[2]), vec![0]);
    assert_eq!(on_pages(&p, rows[3]).into_iter().map(|(k, r)| (k, r.1, r.3)).collect::<Vec<_>>(), vec![(1, 0.0, 30.0)]);
    assert_eq!(pages_of(&p, rows[4]), vec![1]);
}

#[test]
fn table_cells_in_a_row_break_on_their_own() {
    let mut t = T::root();
    let tb = t.add(t.root, Style { display_inner: DisplayInner::Table, width: Size::px(100), ..Style::default() });
    let r = t.add(tb, Style { table_part: TablePart::Row, ..Style::default() });
    let c1 = t.add(r, Style { table_part: TablePart::Cell, width: Size::px(40), ..Style::default() });
    let lines1 = lines(&mut t, c1, 8);
    let c2 = t.add(r, Style { table_part: TablePart::Cell, ..Style::default() });
    t.add(c2, hb(10));
    let p = paged(&t, 100, 100);
    let mut per = [0; 2];
    for (k, _) in on_pages(&p, lines1) {
        per[k] += 1;
    }
    assert_eq!(per, [6, 2]);
    assert_eq!(pages_of(&p, c2), vec![0, 1]);
}

#[test]
fn a_table_row_with_break_inside_avoid_moves_whole() {
    let mut t = T::root();
    t.add(t.root, hb(50));
    let tb = t.add(t.root, Style { display_inner: DisplayInner::Table, width: Size::px(100), ..Style::default() });
    let r = t.add(tb, inside(Style { table_part: TablePart::Row, ..Style::default() }, BreakInside::Avoid));
    let c = t.add(r, Style { table_part: TablePart::Cell, ..Style::default() });
    t.add(c, hb(80));
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, r), vec![1]);
}

#[test]
fn break_before_a_table_row() {
    let mut t = T::root();
    let tb = t.add(t.root, Style { display_inner: DisplayInner::Table, width: Size::px(100), ..Style::default() });
    let mk = |t: &mut T, s: Style| {
        let r = t.add(tb, Style { table_part: TablePart::Row, ..s });
        let c = t.add(r, Style { table_part: TablePart::Cell, ..Style::default() });
        t.add(c, hb(10));
        r
    };
    mk(&mut t, Style::default());
    let r2 = mk(&mut t, before(Style::default(), BreakBetween::Page));
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, r2), vec![1]);
}

#[test]
fn grid_items_in_columns() {
    // In a multicol container a grid's rows go to the next column the same way.
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), height: Size::px(60), column_fill: ColumnFill::Auto, ..cols(2, 0) });
    let g = t.add(m, grid2(10));
    let ids: Vec<NodeId> = (0..4).map(|_| t.add(g, mono(40))).collect();
    let l = t.layout800();
    assert_eq!(l.r(ids[2]), (100.0, 0.0, 50.0, 40.0));
    assert_eq!(l.r(ids[3]), (150.0, 0.0, 50.0, 40.0));
}

/// A table 100 wide with a header of `hh`, `n` body rows of 30 (cells holding an image, so
/// rows move whole) and a footer of `fh` (0: none).
fn table_hf(hh: i32, n: usize, fh: i32) -> (T, NodeId, NodeId, Vec<NodeId>) {
    let mut t = T::root();
    let tb = t.add(t.root, Style { display_inner: DisplayInner::Table, width: Size::px(100), ..Style::default() });
    let group = |t: &mut T, part: TablePart, h: i32| {
        let g = t.add(tb, Style { table_part: part, ..Style::default() });
        let r = t.add(g, Style { table_part: TablePart::Row, ..Style::default() });
        let c = t.add(r, Style { table_part: TablePart::Cell, ..Style::default() });
        img(t, c, 20, h);
        g
    };
    let head = group(&mut t, TablePart::HeaderGroup, hh);
    let body = t.add(tb, Style { table_part: TablePart::RowGroup, ..Style::default() });
    let rows = (0..n)
        .map(|_| {
            let r = t.add(body, Style { table_part: TablePart::Row, ..Style::default() });
            let c = t.add(r, Style { table_part: TablePart::Cell, ..Style::default() });
            img(&mut t, c, 20, 30);
            r
        })
        .collect();
    let foot = if fh > 0 { group(&mut t, TablePart::FooterGroup, fh) } else { head };
    (t, head, foot, rows)
}

#[test]
fn a_table_header_is_repeated_on_each_page() {
    // css-tables-3 §11.2: "user agents must repeat header rows and footer rows on each page
    // spanned by a table".
    let (t, head, _, rows) = table_hf(20, 6, 0);
    let p = paged(&t, 100, 100);
    // Header 20 + rows of 30: two rows on page 1 (80), then header + two rows on each page.
    assert_eq!(on_pages(&p, head).into_iter().map(|(k, r)| (k, r.1)).collect::<Vec<_>>(), vec![(0, 0.0), (1, 0.0), (2, 0.0)]);
    assert_eq!(on_pages(&p, rows[2]).into_iter().map(|(k, r)| (k, r.1)).collect::<Vec<_>>(), vec![(1, 20.0)]);
    assert_eq!(pages_of(&p, rows[5]), vec![2]);
}

#[test]
fn a_table_footer_is_repeated_after_the_last_row_of_each_page() {
    // "the footer must come directly after the last row in the fragmentainer".
    let (t, head, foot, rows) = table_hf(10, 5, 10);
    let p = paged(&t, 100, 100);
    // Header 10, rows 30 + 30 (70), 10 kept for the footer: a third row would reach 100.
    assert_eq!(pages_of(&p, rows[1]), vec![0]);
    assert_eq!(pages_of(&p, rows[2]), vec![1]);
    let feet: Vec<(usize, f64)> = on_pages(&p, foot).into_iter().map(|(k, r)| (k, r.1)).collect();
    assert_eq!(feet, vec![(0, 70.0), (1, 100.0 - 30.0), (2, 40.0)]);
    assert_eq!(pages_of(&p, head), vec![0, 1, 2]);
}

#[test]
fn a_tall_header_is_not_repeated() {
    // "if the height required to do so is inferior to ... one quarter for header rows".
    let (t, head, _, _) = table_hf(30, 6, 0);
    assert_eq!(pages_of(&paged(&t, 100, 100), head), vec![0]);
}

#[test]
fn headers_are_repeated_in_columns() {
    // css-tables-3 §11.2 requires it on pages and allows it in other fragmentainers; browsers
    // repeat in columns too. A 10px header and four 30px rows in two columns balance at 70:
    // the header and two rows in each.
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    let tb = t.add(m, Style { display_inner: DisplayInner::Table, width: Size::px(100), ..Style::default() });
    let g = t.add(tb, Style { table_part: TablePart::HeaderGroup, ..Style::default() });
    let r = t.add(g, Style { table_part: TablePart::Row, ..Style::default() });
    let c = t.add(r, Style { table_part: TablePart::Cell, ..Style::default() });
    img(&mut t, c, 20, 10);
    let mut rows = Vec::new();
    for _ in 0..4 {
        let r = t.add(tb, Style { table_part: TablePart::Row, ..Style::default() });
        let c = t.add(r, Style { table_part: TablePart::Cell, ..Style::default() });
        img(&mut t, c, 20, 30);
        rows.push(r);
    }
    let l = t.layout800();
    assert_eq!(l.r(m).3, 70.0);
    let heads: Vec<(f64, f64)> = all(&l, g).into_iter().map(|r| (r.0, r.1)).collect();
    assert_eq!(heads, vec![(0.0, 0.0), (100.0, 0.0)]);
    assert_eq!(all(&l, rows[2]).into_iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), vec![(100.0, 10.0)]);
}
