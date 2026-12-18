//! How much a grid bears: 10,000 items in a 100 x 100 grid, with fixed and with intrinsic
//! tracks, dense packing with mixed spans, and a relayout taken from the cache. The time grows
//! linearly with the items.

mod common;
mod grid_util;
mod speed;
use common::*;
use grid_util::*;
use speed::grows_linearly;
use std::time::Instant;

/// `n` items in a 100-column grid of 8 x 6 cells: the layout's time.
fn fixed_tracks(n: usize) -> f64 {
    let c = Style {
        grid_template_columns: list(vec![repeat(RepeatCount::Count(100), vec![tr(tp(8))])]),
        grid_template_rows: list(vec![repeat(RepeatCount::Count((n / 100) as u32), vec![tr(tp(6))])]),
        ..grid()
    };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let ids: Vec<NodeId> = (0..n).map(|_| t.add(c, Style::default())).collect();
    let start = Instant::now();
    let l = t.layout800();
    let took = start.elapsed().as_secs_f64();
    let last_row = (n / 100 - 1) as f64 * 6.0;
    assert_eq!(l.r(ids[0]), (0.0, 0.0, 8.0, 6.0));
    assert_eq!(l.r(ids[n - 1]), (792.0, last_row, 8.0, 6.0));
    assert_eq!(l.r(ids[150]), (400.0, 6.0, 8.0, 6.0));
    took
}

#[test]
fn ten_thousand_items_in_a_hundred_by_hundred_grid() {
    grows_linearly(10_000, fixed_tracks);
}

/// `n` text items in 100 auto columns, each 4 to 6 wide: the layout's time.
fn auto_tracks(n: usize) -> f64 {
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::Count(100), vec![tr(AUTO)])]), ..grid() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let ids: Vec<NodeId> = (0..n).map(|i| t.add_text(c, text(2, 4 + (i % 3) as i32, 5))).collect();
    let start = Instant::now();
    let l = t.layout800();
    let took = start.elapsed().as_secs_f64();
    // Every column's max-content is 6 (some item in each has 6): 600, then 200 more shared.
    assert_eq!(l.r(ids[1]).0, 8.0);
    assert_eq!(l.r(c).3, (n / 100) as f64 * 5.0);
    took
}

#[test]
fn ten_thousand_items_in_auto_tracks() {
    grows_linearly(10_000, auto_tracks);
}

/// `n` items spanning 1 to 7 of 100 columns, packed densely: the layout's time.
fn dense(n: usize) -> f64 {
    let c = Style {
        grid_auto_flow: GridAutoFlow { column: false, dense: true },
        grid_template_columns: list(vec![repeat(RepeatCount::Count(100), vec![tr(tp(8))])]),
        grid_auto_rows: AutoTracks::new(&[tp(4)]),
        ..grid()
    };
    let mut t = T::root();
    let c = t.add(t.root, c);
    let ids: Vec<NodeId> = (0..n).map(|i| t.add(c, col_span(Style::default(), 1 + (i % 7) as u32))).collect();
    let start = Instant::now();
    let l = t.layout800();
    let took = start.elapsed().as_secs_f64();
    // Spans 1..7 add up to 4 per item on average: 4n cells is 4n / 100 rows of 4px; dense
    // packing leaves no row half empty before the last few.
    let h = l.r(c).3;
    let full = (n * 4 / 100) as f64 * 4.0;
    assert!((full..=full + 100.0).contains(&h), "height {h}");
    assert!(l.has(ids[n - 1]));
    took
}

#[test]
fn ten_thousand_dense_items_with_spans() {
    grows_linearly(10_000, dense);
}

/// `n` items in 100 auto columns laid out, then again in a grid 2px narrower: the second
/// layout's time.
fn relayout(n: usize) -> f64 {
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::Count(100), vec![tr(AUTO)])]), ..grid() };
    let mut t = T::root();
    let c = t.add(t.root, c);
    for _ in 0..n {
        t.add(c, sized(-1, 3));
    }
    t.layout800();
    t.tree.set_style(t.root, Style { padding: pad(1), ..Style::default() });
    let before = t.tree.layouts_done();
    let start = Instant::now();
    t.layout800();
    let took = start.elapsed().as_secs_f64();
    let done = t.tree.layouts_done() - before;
    // The root and the grid: its items are laid out again only if their area changed (the
    // grid is 2px narrower, so its auto columns change): at most once each.
    assert!(done <= 2 + 2 * n as u64, "laid out {done}");
    took
}

#[test]
fn a_relayout_takes_the_items_from_the_cache() {
    grows_linearly(2_000, relayout);
}

#[test]
fn an_unchanged_grid_is_not_laid_out_again() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    for _ in 0..1_000 {
        t.add(c, sized(-1, 3));
    }
    let side = t.add(t.root, sized(-1, 10));
    t.layout800();
    t.tree.set_style(side, sized(-1, 20));
    let before = t.tree.layouts_done();
    t.layout800();
    assert!(t.tree.layouts_done() - before <= 3, "laid out {}", t.tree.layouts_done() - before);
}
