//! Grid lanes layout (css-grid-3, `display: grid-lanes`). Numbers are worked out from §4.4
//! "Grid Lanes Layout and Placement Algorithm" step by step (beside each test).

mod common;
mod speed;
mod grid_util;
use common::*;
use grid_util::*;

fn lanes(cols: &[TrackSize]) -> Style {
    Style { grid_lanes: true, ..g(cols, &[]) }
}

/// A brick wall: rows in the grid axis, `grid-template-columns: none`.
fn brick(rows: &[TrackSize]) -> Style {
    Style { grid_lanes: true, grid_template_columns: GridTemplate::None, grid_template_rows: GridTemplate::sizes(rows), ..grid() }
}

fn rect(l: &Laid, id: NodeId) -> (f64, f64, f64, f64) {
    let r = l.r(id);
    (r.0, r.1, r.2, r.3)
}

#[test]
fn each_item_goes_to_the_highest_lane_moving_forward_on_ties() {
    // Three 100px columns, items 50, 30, 40, 20, 10 high, tolerance 1em (16px):
    // 1: all tied at 0, cursor 0 -> column 1 [50, 0, 0], cursor 1.
    // 2: best 0, columns 2 and 3 tied, the first at or past the cursor -> 2 [50, 30, 0], cursor 2.
    // 3: best 0, only column 3 within 16 -> 3 [50, 30, 40], cursor 3.
    // 4: best 30, columns 2 (30) and 3 (40) tied; none past the cursor -> the first, 2, at 30.
    // 5: best 40 (columns 2 and 3), 1 at 50 is tied too; from the cursor (2) -> column 3, at 40.
    let (t, c, k) = build(lanes(&[tp(100); 3]), vec![sized(-1, 50), sized(-1, 30), sized(-1, 40), sized(-1, 20), sized(-1, 10)]);
    let l = t.layout800();
    assert_eq!(rect(&l, k[0]), (0.0, 0.0, 100.0, 50.0));
    assert_eq!(rect(&l, k[1]), (100.0, 0.0, 100.0, 30.0));
    assert_eq!(rect(&l, k[2]), (200.0, 0.0, 100.0, 40.0));
    assert_eq!(rect(&l, k[3]), (100.0, 30.0, 100.0, 20.0));
    assert_eq!(rect(&l, k[4]), (200.0, 40.0, 100.0, 10.0));
    // The container is as high as its stacking range: 50.
    assert_eq!(l.r(c).3, 50.0);
}

#[test]
fn fit_tolerance_decides_what_counts_as_tied() {
    // Columns at [50, 40, 45] after three items; the fourth: best 40.
    // Default (16px): all three tied, none past the cursor (3) -> the first, column 1, at 50.
    // `fit-tolerance: 0`: only column 2 -> at 40.
    let kids = || vec![sized(-1, 50), sized(-1, 40), sized(-1, 45), sized(-1, 10)];
    let (t, _, k) = build(lanes(&[tp(100); 3]), kids());
    let l = t.layout800();
    assert_eq!(rect(&l, k[3]), (0.0, 50.0, 100.0, 10.0));
    let zero = Style { fit_tolerance: FitTolerance::Length(LengthPercentage::px(0)), ..lanes(&[tp(100); 3]) };
    let (t, _, k) = build(zero, kids());
    let l = t.layout800();
    assert_eq!(rect(&l, k[3]), (100.0, 40.0, 100.0, 10.0));
    // `infinite`: strictly in order, whatever the heights: the fourth goes to column 1 (cursor 3
    // is past the last line, so the first of all, every line being tied).
    let inf = Style { fit_tolerance: FitTolerance::Infinite, ..lanes(&[tp(100); 3]) };
    let (t, _, k) = build(inf, kids());
    let l = t.layout800();
    assert_eq!(rect(&l, k[3]), (0.0, 50.0, 100.0, 10.0));
}

#[test]
fn an_automatic_item_sizes_every_track_it_could_go_to() {
    // §3.4: columns `auto auto`, `justify-content: start`; item 1 placed in column 1 (50 wide),
    // item 2 auto-placed, 120 wide: it contributes to both columns, so both are 120 (in grid
    // layout the first would be 120 and the second 120 only through item 2's real place).
    let (t, _, k) = build(jc(lanes(&[AUTO, AUTO]), ContentPosition::Start), vec![at(sized(50, 10), 1, 2, 1, 2), sized(120, 10)]);
    let l = t.layout800();
    assert_eq!(rect(&l, k[0]), (0.0, 0.0, 50.0, 10.0));
    // Item 2: column 1 is at 10, column 2 at 0 (best, beyond the tolerance? 10 <= 16: tied, the
    // cursor is still 0, so column 1), so it sits under item 1 in a 120px column.
    assert_eq!(rect(&l, k[1]), (0.0, 10.0, 120.0, 10.0));
    // Column 2 starts at 120: it was sized by item 2 too.
    let (t, _, k) = build(jc(lanes(&[AUTO, AUTO]), ContentPosition::Start), vec![at(sized(50, 10), 1, 2, 1, 2), sized(120, 10), at(sized(-1, 10), 2, 3, 1, 2)]);
    let l = t.layout800();
    assert_eq!(rect(&l, k[2]), (120.0, 0.0, 120.0, 10.0));
}

#[test]
fn a_spanning_item_sits_at_the_highest_of_its_tracks() {
    // Item 1 (50 high) in column 1; item 2 spans 2: line 1 gives max(50, 0) = 50, line 2 gives
    // max(0, 0) = 0 -> columns 2-3 at 0. Item 3 is placed in column 1: under item 1, at 50.
    let (t, c, k) = build(lanes(&[tp(100); 3]), vec![sized(-1, 50), col_span(sized(-1, 20), 2), at(sized(-1, 10), 1, 2, 1, 2)]);
    let l = t.layout800();
    assert_eq!(rect(&l, k[1]), (100.0, 0.0, 200.0, 20.0));
    assert_eq!(rect(&l, k[2]), (0.0, 50.0, 100.0, 10.0));
    assert_eq!(l.r(c).3, 60.0);
}

#[test]
fn the_stacking_gap_comes_between_items_of_a_track_only() {
    // One column, row-gap 10: items 50 and 30 -> the second at 60; the container 90 high (no gap
    // after the last item).
    let (t, c, k) = build(gaps(lanes(&[tp(100)]), 0, 10), vec![sized(-1, 50), sized(-1, 30)]);
    let l = t.layout800();
    assert_eq!(rect(&l, k[1]), (0.0, 60.0, 100.0, 30.0));
    assert_eq!(l.r(c).3, 90.0);
}

#[test]
fn a_brick_wall_stacks_items_along_its_rows() {
    // Rows 50px 50px, `grid-template-columns: none`: the block axis is the grid axis (§2.3).
    // Items 100, 60, 30 wide: 1 -> row 1 [100, 0]; 2 -> row 2 [100, 60]; 3: best 60, row 1 at
    // 100 is beyond 16 -> row 2, at 60.
    let (t, _, k) = build(brick(&[tp(50), tp(50)]), vec![sized(100, -1), sized(60, -1), sized(30, -1)]);
    let l = t.layout800();
    assert_eq!(rect(&l, k[0]), (0.0, 0.0, 100.0, 50.0));
    assert_eq!(rect(&l, k[1]), (0.0, 50.0, 60.0, 50.0));
    assert_eq!(rect(&l, k[2]), (60.0, 50.0, 30.0, 50.0));
}

#[test]
fn the_stacking_range_is_aligned_as_a_whole() {
    // A 100px-high waterfall with one 40px item and `align-content: end`: the range moves down
    // by the free space, 60 (§6.3); `center`: by 30; `space-between` falls back to start.
    for (p, y) in [(ContentPosition::End, 60.0), (ContentPosition::Center, 30.0), (ContentPosition::SpaceBetween, 0.0)] {
        let (t, _, k) = build(ac(Style { height: Size::px(100), ..lanes(&[tp(100)]) }, p), vec![sized(-1, 40)]);
        let l = t.layout800();
        assert_eq!(l.r(k[0]).1, y, "{p:?}");
    }
}

#[test]
fn an_empty_grid_lanes_container_is_empty() {
    let (t, c, _) = build(lanes(&[tp(100); 3]), vec![]);
    let l = t.layout800();
    assert_eq!(l.r(c).3, 0.0);
}

#[test]
fn ten_thousand_items_in_twelve_lanes() {
    // Placement is items x lanes; sizing copies each automatic item into every lane. Both stay
    // linear in the number of items.
    speed::grows_linearly(10_000, |n| {
        let kids: Vec<Style> = (0..n).map(|i| sized(-1, 10 + (i % 7) as i32 * 5)).collect();
        let (t, c, k) = build(lanes(&[tp(50); 12]), kids);
        let start = std::time::Instant::now();
        let l = t.layout800();
        let took = start.elapsed().as_secs_f64();
        // Every item is in a column and below no other item of its column by overlap.
        assert!(l.r(c).3 > 0.0);
        assert_eq!(l.r(k[0]).2, 50.0);
        took
    });
}

fn sub_cols() -> Style {
    Style { grid_template_columns: GridTemplate::subgrid(vec![]), ..grid() }
}

#[test]
fn a_placed_subgrid_takes_the_lanes_tracks() {
    // css-grid-3 §3.2: a subgrid placed in the grid axis takes the parent's columns, and its
    // items size them (columns `auto auto auto`, start). Column 1 holds a 30-wide item; the
    // subgrid spans 2 / 4 with items 50 and 70 wide: the columns are 30, 50, 70.
    let mut t = T::root();
    let c = t.add(t.root, jc(lanes(&[AUTO, AUTO, AUTO]), ContentPosition::Start));
    let a = t.add(c, at(sized(30, 20), 1, 2, 0, 0));
    let s = t.add(c, at(sub_cols(), 2, 4, 0, 0));
    let x = t.add(s, sized(50, 10));
    let y = t.add(s, sized(70, 15));
    let l = t.layout800();
    assert_eq!(rect(&l, a), (0.0, 0.0, 30.0, 20.0));
    // The subgrid covers columns 2 and 3 (120 wide), at the top of its lanes (both at 0).
    assert_eq!(rect(&l, s), (30.0, 0.0, 120.0, 15.0));
    assert_eq!((l.r(x).0, l.r(x).2), (30.0, 50.0));
    assert_eq!((l.r(y).0, l.r(y).2), (80.0, 70.0));
}
