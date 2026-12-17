//! Fragmentation in other directions, nested contexts, out-of-flow boxes, odd input, and the
//! cost of large content (no work that grows as the square of the count).

mod break_util;
mod common;
use break_util::*;
use common::*;
use std::time::Instant;

fn mono(h: i32) -> Style {
    Style { overflow_y: Overflow::Auto, ..hb(h) }
}

#[test]
fn columns_go_right_to_left_in_rtl() {
    // "column boxes are ordered in the inline base direction of the multicol container".
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), writing_mode: RTL, ..cols(2, 0) });
    let a = t.add(m, Style { writing_mode: RTL, ..mono(10) });
    let b = t.add(m, Style { writing_mode: RTL, ..mono(10) });
    let l = t.layout800();
    assert_eq!(l.r(a), (100.0, 0.0, 100.0, 10.0));
    assert_eq!(l.r(b), (0.0, 0.0, 100.0, 10.0));
}

#[test]
fn columns_in_vertical_rl() {
    // In vertical-rl the columns are rows from top to bottom, each filled right to left.
    let v = |s: Style| Style { writing_mode: VRL, ..s };
    let mut t = T::new(v(Style::default()));
    let m = t.add(t.root, v(Style { height: Size::px(200), ..cols(2, 0) }));
    let a = t.add(m, v(Style { width: Size::px(10), overflow_x: Overflow::Auto, ..Style::default() }));
    let b = t.add(m, v(Style { width: Size::px(10), overflow_x: Overflow::Auto, ..Style::default() }));
    let l = t.layout(800, 600);
    let (ra, rb) = (l.r(a), l.r(b));
    assert_eq!((ra.1, ra.2, ra.3), (0.0, 10.0, 100.0));
    assert_eq!((rb.1, rb.2, rb.3), (100.0, 10.0, 100.0));
    assert_eq!(ra.0, rb.0);
    assert_eq!(l.r(m).2, 10.0);
}

#[test]
fn clone_decorations_in_columns() {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    let b = t.add(m, Style { border_width: border(5), box_decoration_break: BoxDecorationBreak::Clone, ..Style::default() });
    t.add(b, hb(60));
    let l = t.layout800();
    // 60 of content and 10 of borders on each of two pieces: 40 a column.
    assert_eq!(l.r(m).3, 40.0);
    assert_eq!(all(&l, b), vec![(0.0, 0.0, 100.0, 40.0), (100.0, 0.0, 100.0, 40.0)]);
}

#[test]
fn slice_decorations_in_columns() {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    let b = t.add(m, Style { border_width: border(5), ..Style::default() });
    t.add(b, hb(60));
    let l = t.layout800();
    assert_eq!(l.r(m).3, 35.0);
    assert_eq!(all(&l, b), vec![(0.0, 0.0, 100.0, 35.0), (100.0, 0.0, 100.0, 35.0)]);
}

#[test]
fn a_float_breaks_on_its_own() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let wrap = t.add(t.root, Style::default());
    let f = t.add(wrap, Style { float: Float::Left, width: Size::px(30), height: Size::px(70), ..Style::default() });
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, f), vec![(0, (0.0, 60.0, 30.0, 40.0)), (1, (0.0, 0.0, 30.0, 30.0))]);
}

#[test]
fn an_absolutely_positioned_box_goes_where_its_place_went() {
    let mut t = T::root();
    let wrap = t.add(t.root, Style { position: Position::Relative, ..Style::default() });
    t.add(wrap, hb(60));
    t.add(wrap, mono(60));
    let ab = t.add(
        wrap,
        Style {
            position: Position::Absolute,
            inset: PhysicalSides::new(Inset::px(130), Inset::Auto, Inset::Auto, Inset::Auto),
            width: Size::px(10),
            height: Size::px(10),
            ..Style::default()
        },
    );
    let p = paged(&t, 100, 100);
    // 130 into the flow: the 60 block, the 40 left on page 1 that the moved image skipped, then
    // the image's 60 on page 2 begins at 100 of the flow... 130 - 60 = 70 into page 2 measured
    // from where the image went.
    assert_eq!(on_pages(&p, ab), vec![(1, (0.0, 70.0, 10.0, 10.0))]);
}

#[test]
fn a_multicol_in_a_multicol_with_forced_breaks() {
    let mut t = T::root();
    let outer = t.add(t.root, Style { width: Size::px(400), ..cols(2, 0) });
    let inner = t.add(outer, cols(2, 0));
    let a = t.add(inner, mono(10));
    let b = t.add(inner, before(mono(10), BreakBetween::Column));
    let l = t.layout800();
    assert_eq!(l.r(a).0, 0.0);
    assert_eq!(l.r(b).0, 100.0);
    assert_eq!(l.r(outer).3, 10.0);
}

#[test]
fn a_multicol_with_spanners_is_cut_by_pages() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    t.add(m, mono(10));
    t.add(m, Style { column_span: ColumnSpan::All, ..mono(10) });
    t.add(m, mono(30));
    let p = paged(&t, 200, 100);
    // Columns of 10, the spanner, then the 30px box does not fit in the 20 left: its stretch
    // begins on the next page.
    assert_eq!(on_pages(&p, m), vec![(0, (0.0, 60.0, 200.0, 40.0)), (1, (0.0, 0.0, 200.0, 30.0))]);
}

#[test]
fn column_count_one() {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(1, 0) });
    let a = t.add(m, hb(30));
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 200.0, 30.0));
}

#[test]
fn a_huge_column_count_is_held() {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(u32::MAX, 0) });
    let a = t.add(m, hb(30));
    let l = t.layout800();
    assert_eq!(l.r(m).2, 200.0);
    assert!(l.r(a).2 >= 0.0);
}

#[test]
fn a_gap_wider_than_the_container() {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(100), ..cols(3, 200) });
    let a = t.add(m, hb(30));
    let l = t.layout800();
    assert_eq!(l.r(a).2, 0.0);
}

#[test]
fn zero_height_content_in_columns() {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    let ids: Vec<NodeId> = (0..5).map(|_| t.add(m, hb(0))).collect();
    let l = t.layout800();
    assert_eq!(l.r(m).3, 0.0);
    assert!(ids.iter().all(|&i| l.has(i)));
}

#[test]
fn pages_of_one_pixel_still_progress() {
    let mut t = T::root();
    t.add(t.root, hb(5));
    let p = paged(&t, 100, 1);
    assert_eq!(p.len(), 5);
}

#[test]
fn the_same_tree_cut_twice_gives_the_same_pages() {
    let mut t = T::root();
    for i in 0..20 {
        t.add(t.root, hb(13 + i));
    }
    let a: Vec<_> = paged(&t, 100, 97).iter().map(|d| d.boxes().len()).collect();
    let b: Vec<_> = paged(&t, 100, 97).iter().map(|d| d.boxes().len()).collect();
    assert_eq!(a, b);
}

#[test]
fn every_box_is_on_some_page() {
    // Nothing is lost: mixed blocks, images, lines and forced breaks.
    let mut t = T::root();
    let mut ids = Vec::new();
    for i in 0..60 {
        let id = match i % 4 {
            0 => t.add(t.root, hb(7 + i)),
            1 => {
                let r = t.root;
                img(&mut t, r, 20, 11 + i)
            }
            2 => {
                let p = t.add(t.root, Style { width: Size::px(40), ..Style::default() });
                lines(&mut t, p, 3 + i as usize % 5);
                p
            }
            _ => t.add(t.root, before(hb(5), if i % 8 == 3 { BreakBetween::Page } else { BreakBetween::Auto })),
        };
        ids.push(id);
    }
    let p = paged(&t, 100, 90);
    for id in ids {
        assert!(!pages_of(&p, id).is_empty());
    }
}

/// The time grows with the count, not as its square: `run(n)` (its seconds) timed at a
/// quarter of `n` and at `n`: four times the work, about four times the time (the square
/// would be 16), whatever else the machine is doing; or quick at `n` anyway.
fn grows_linearly(n: usize, mut run: impl FnMut(usize) -> f64) {
    let small = run(n / 4);
    let big = run(n);
    assert!(big < small * 8.0 || big < 1.0, "{} items {small} s, {n} items {big} s", n / 4);
}

#[test]
fn twelve_thousand_items_in_four_balanced_columns() {
    grows_linearly(12_000, |n| {
        let mut t = T::root();
        let m = t.add(t.root, Style { width: Size::px(800), ..cols(4, 0) });
        let ids: Vec<NodeId> = (0..n).map(|_| t.add(m, hb(10))).collect();
        let start = Instant::now();
        let l = t.layout(800, 600);
        let took = start.elapsed();
        eprintln!("{n} items in 4 balanced columns: {took:?}");
        let rows = (n / 4) as f64;
        assert_eq!(l.r(m).3, rows * 10.0);
        assert_eq!(l.r(ids[n / 4 - 1]), (0.0, rows * 10.0 - 10.0, 200.0, 10.0));
        assert_eq!(l.r(ids[n / 4]), (200.0, 0.0, 200.0, 10.0));
        assert_eq!(l.r(ids[n - 1]), (600.0, rows * 10.0 - 10.0, 200.0, 10.0));
        took.as_secs_f64()
    });
}

#[test]
fn twelve_thousand_lines_in_four_balanced_columns() {
    grows_linearly(12_000, |n| {
        let mut t = T::root();
        let m = t.add(t.root, Style { width: Size::px(200), ..cols(4, 0) });
        let r = lines(&mut t, m, n);
        let start = Instant::now();
        let l = t.layout(800, 600);
        let took = start.elapsed();
        eprintln!("{n} lines in 4 balanced columns: {took:?}");
        assert_eq!(l.r(m).3, n as f64 * 4.0);
        assert_eq!(all(&l, r).len(), n);
        took.as_secs_f64()
    });
}

#[test]
fn twelve_thousand_items_in_pages() {
    grows_linearly(12_000, |n| {
        let mut t = T::root();
        let ids: Vec<NodeId> = (0..n).map(|_| t.add(t.root, mono(30))).collect();
        let start = Instant::now();
        let p = paged(&t, 100, 100);
        let took = start.elapsed();
        eprintln!("{n} items in pages: {took:?}");
        assert_eq!(p.len(), n / 3);
        assert_eq!(on_pages(&p[n / 3 - 1..], ids[n - 1]), vec![(0, (0.0, 60.0, 100.0, 30.0))]);
        took.as_secs_f64()
    });
}

#[test]
fn a_grid_of_twelve_thousand_items_in_columns() {
    grows_linearly(12_000, |n| {
        let mut t = T::root();
        let m = t.add(t.root, Style { width: Size::px(800), ..cols(4, 0) });
        let g = t.add(
            m,
            Style {
                display_inner: DisplayInner::Grid,
                grid_template_columns: GridTemplate::sizes(&[TrackSize::px(50), TrackSize::px(50)]),
                ..Style::default()
            },
        );
        for _ in 0..n {
            t.add(g, mono(10));
        }
        let start = Instant::now();
        let l = t.layout(800, 600);
        let took = start.elapsed();
        eprintln!("a grid of {n} items in columns: {took:?}");
        // Two to a row, the rows in 4 columns.
        assert_eq!(l.r(m).3, (n / 2) as f64 * 10.0 / 4.0);
        took.as_secs_f64()
    });
}

#[test]
fn a_page_break_inside_a_multicol_that_fits() {
    // A forced page break in columns: the columns before it are on this page, the rest begin a
    // new row of columns on the next (the container would fit on one page).
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    let a = t.add(m, mono(10));
    let b = t.add(m, before(mono(10), BreakBetween::Page));
    let c = t.add(m, mono(10));
    let p = paged(&t, 200, 100);
    assert_eq!(pages_of(&p, a), vec![0]);
    assert_eq!(on_pages(&p, b), vec![(1, (0.0, 0.0, 100.0, 10.0))]);
    assert_eq!(on_pages(&p, c), vec![(1, (100.0, 0.0, 100.0, 10.0))]);
    assert_eq!(pages_of(&p, m), vec![0, 1]);
}

#[test]
fn a_page_break_deep_inside_a_multicol() {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    let d = t.add(m, Style::default());
    t.add(d, mono(10));
    let b = t.add(d, before(mono(10), BreakBetween::Page));
    let p = paged(&t, 200, 100);
    assert_eq!(pages_of(&p, b), vec![1]);
}

#[test]
fn a_column_break_inside_a_multicol_in_pages_stays_in_the_row() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    let a = t.add(m, mono(10));
    let b = t.add(m, before(mono(10), BreakBetween::Column));
    let p = paged(&t, 200, 100);
    assert_eq!(on_pages(&p, a), vec![(0, (0.0, 60.0, 100.0, 10.0))]);
    assert_eq!(on_pages(&p, b), vec![(0, (100.0, 60.0, 100.0, 10.0))]);
}

#[test]
fn a_forced_page_break_before_a_spanner() {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    t.add(m, mono(10));
    let s = t.add(m, before(Style { column_span: ColumnSpan::All, ..mono(10) }, BreakBetween::Page));
    let c = t.add(m, mono(10));
    let p = paged(&t, 200, 100);
    assert_eq!(on_pages(&p, s), vec![(1, (0.0, 0.0, 200.0, 10.0))]);
    assert_eq!(on_pages(&p, c), vec![(1, (0.0, 10.0, 100.0, 10.0))]);
}

#[test]
fn a_spanner_that_does_not_fit_breaks_inside() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    t.add(m, mono(10));
    let s = t.add(m, Style { column_span: ColumnSpan::All, ..hb(60) });
    let p = paged(&t, 200, 100);
    assert_eq!(on_pages(&p, s), vec![(0, (0.0, 70.0, 200.0, 30.0)), (1, (0.0, 0.0, 200.0, 30.0))]);
}
