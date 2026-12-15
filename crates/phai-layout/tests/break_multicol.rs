//! Multi-column layout (css-multicol-1): the number and width of columns (§3.4), gaps (§4),
//! column breaks (§5), spanners (§6), balancing and column-fill (§7), nested multicol.

mod break_util;
mod common;
use break_util::*;
use common::*;

/// A multicol container `w` px wide under the root, with this style.
fn mc(style: Style, w: i32) -> (T, NodeId) {
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(w), ..style });
    (t, m)
}

#[test]
fn column_count_gives_equal_columns() {
    // "W := max(0, (U + column-gap)/N - column-gap)": (320 + 10) / 3 - 10 = 100.
    let (mut t, m) = mc(cols(3, 10), 320);
    let ids: Vec<NodeId> = (0..6).map(|_| t.add(m, hb(30))).collect();
    let l = t.layout800();
    assert_eq!(l.r(m), (0.0, 0.0, 320.0, 60.0));
    assert_eq!(l.r(ids[0]), (0.0, 0.0, 100.0, 30.0));
    assert_eq!(l.r(ids[1]), (0.0, 30.0, 100.0, 30.0));
    assert_eq!(l.r(ids[2]), (110.0, 0.0, 100.0, 30.0));
    assert_eq!(l.r(ids[5]), (220.0, 30.0, 100.0, 30.0));
}

#[test]
fn column_width_gives_the_count() {
    // "N := max(1, floor((U + column-gap)/(column-width + column-gap)))": (330) / (110) = 3.
    let (mut t, m) = mc(Style { column_width: Some(Au::from_px(100)), column_gap: LengthPercentage::px(10), ..Style::default() }, 320);
    let ids: Vec<NodeId> = (0..3).map(|_| t.add(m, hb(30))).collect();
    let l = t.layout800();
    assert_eq!(l.r(ids[2]), (220.0, 0.0, 100.0, 30.0));
    // 350 wide: still 3 (floor(360/110)), each (360/3) - 10 = 110 wide.
    let (mut t, m) = mc(Style { column_width: Some(Au::from_px(100)), column_gap: LengthPercentage::px(10), ..Style::default() }, 350);
    let a = t.add(m, hb(30));
    assert_eq!(t.layout800().r(a).2, 110.0);
}

#[test]
fn column_count_and_width_take_the_smaller_count() {
    let (mut t, m) =
        mc(Style { column_count: Some(5), column_width: Some(Au::from_px(100)), column_gap: LengthPercentage::px(10), ..Style::default() }, 320);
    let a = t.add(m, hb(30));
    assert_eq!(t.layout800().r(a).2, 100.0);
    let (mut t, m) =
        mc(Style { column_count: Some(2), column_width: Some(Au::from_px(100)), column_gap: LengthPercentage::px(10), ..Style::default() }, 320);
    let a = t.add(m, hb(30));
    assert_eq!(t.layout800().r(a).2, 155.0);
}

#[test]
fn a_narrow_container_has_one_column() {
    let (mut t, m) = mc(Style { column_width: Some(Au::from_px(200)), ..Style::default() }, 150);
    let a = t.add(m, hb(30));
    assert_eq!(t.layout800().r(a).2, 150.0);
}

#[test]
fn column_gap_normal_is_one_em() {
    // css-multicol-1 §4.1: "normal ... 1em". The default font is 16px: (316 + 16) / 2 - 16.
    let (mut t, m) = mc(Style { column_count: Some(2), column_gap_normal: true, ..Style::default() }, 316);
    let a = t.add(m, hb(30));
    let b = t.add(m, hb(30));
    let l = t.layout800();
    assert_eq!(l.r(a).2, 150.0);
    assert_eq!(l.r(b).0, 166.0);
}

#[test]
fn a_percentage_gap() {
    let (mut t, m) = mc(Style { column_count: Some(2), column_gap: LengthPercentage::percent(10.0), ..Style::default() }, 300);
    let b = {
        t.add(m, hb(30));
        t.add(m, hb(30))
    };
    assert_eq!(t.layout800().r(b).0, 165.0);
}

#[test]
fn content_is_balanced() {
    // "Balance content equally between columns, as far as possible": 100px in 4 columns.
    let (mut t, m) = mc(cols(4, 0), 400);
    let ids: Vec<NodeId> = (0..4).map(|_| t.add(m, hb(25))).collect();
    let l = t.layout800();
    assert_eq!(l.r(m).3, 25.0);
    assert_eq!(ids.iter().map(|&i| l.r(i).0).collect::<Vec<_>>(), vec![0.0, 100.0, 200.0, 300.0]);
}

#[test]
fn balancing_cuts_a_breakable_box() {
    // One 90px box in 3 columns: 30 in each.
    let (mut t, m) = mc(cols(3, 0), 300);
    let a = t.add(m, hb(90));
    let l = t.layout800();
    assert_eq!(l.r(m).3, 30.0);
    assert_eq!(all(&l, a), vec![(0.0, 0.0, 100.0, 30.0), (100.0, 0.0, 100.0, 30.0), (200.0, 0.0, 100.0, 30.0)]);
}

#[test]
fn balancing_respects_monolithic_boxes() {
    // Images of 40, 10, 10, 40 in 2 columns: 50 each (the least with no image cut).
    let (mut t, m) = mc(cols(2, 0), 200);
    for h in [40, 10, 10, 40] {
        img(&mut t, m, 50, h);
    }
    assert_eq!(t.layout800().r(m).3, 50.0);
    // One image taller than the rest: the columns are at least as tall as it.
    let (mut t, m) = mc(cols(3, 0), 300);
    img(&mut t, m, 50, 70);
    img(&mut t, m, 50, 10);
    assert_eq!(t.layout800().r(m).3, 70.0);
}

#[test]
fn balanced_lines() {
    // The spec's example: "one short paragraph which fits on three lines. The three lines are
    // displayed in three different columns due to column balancing." (orphans and widows 1).
    let (mut t, m) = mc(ow(cols(3, 0), 1, 1), 120);
    let r = lines(&mut t, m, 3);
    let l = t.layout800();
    assert_eq!(l.r(m).3, 16.0);
    let xs: Vec<f64> = all(&l, r).iter().map(|b| b.0).collect();
    assert_eq!(xs, vec![0.0, 40.0, 80.0]);
}

#[test]
fn balanced_lines_keep_orphans_and_widows() {
    // Six lines, two columns, orphans and widows 2: 3 and 3.
    let (mut t, m) = mc(cols(2, 0), 80);
    let r = lines(&mut t, m, 6);
    let l = t.layout800();
    assert_eq!(l.r(m).3, 48.0);
    let in_second = all(&l, r).iter().filter(|b| b.0 == 40.0).count();
    assert_eq!(in_second, 3);
    // Five lines, three columns, orphans and widows 2: at most two columns can hold lines.
    let (mut t, m) = mc(cols(3, 0), 120);
    lines(&mut t, m, 5);
    assert_eq!(t.layout800().r(m).3, 48.0);
}

#[test]
fn column_fill_auto_with_a_height_fills_in_turn() {
    // "auto: fill columns sequentially".
    let (mut t, m) = mc(Style { column_fill: ColumnFill::Auto, height: Size::px(100), ..cols(3, 0) }, 300);
    let ids: Vec<NodeId> = (0..5).map(|_| t.add(m, hb(30))).collect();
    let l = t.layout800();
    assert_eq!(l.r(m).3, 100.0);
    assert_eq!(all(&l, ids[3]), vec![(0.0, 90.0, 100.0, 10.0), (100.0, 0.0, 100.0, 20.0)]);
    assert_eq!(l.r(ids[4]), (100.0, 20.0, 100.0, 30.0));
}

#[test]
fn column_fill_balance_with_a_height_still_balances() {
    let (mut t, m) = mc(Style { height: Size::px(100), ..cols(3, 0) }, 300);
    let ids: Vec<NodeId> = (0..3).map(|_| t.add(m, hb(30))).collect();
    let l = t.layout800();
    assert_eq!(l.r(m).3, 100.0);
    assert_eq!(l.r(ids[2]), (200.0, 0.0, 100.0, 30.0));
}

#[test]
fn content_too_tall_for_the_height_overflows_into_more_columns() {
    // "In continuous contexts ... overflow columns": past the third column, in the inline axis.
    let (mut t, m) = mc(Style { height: Size::px(50), ..cols(2, 0) }, 200);
    let ids: Vec<NodeId> = (0..4).map(|_| t.add(m, Style { overflow_y: Overflow::Auto, ..hb(50) })).collect();
    let l = t.layout800();
    assert_eq!(l.r(m).3, 50.0);
    assert_eq!(l.r(ids[3]), (300.0, 0.0, 100.0, 50.0));
}

#[test]
fn max_height_caps_the_balanced_height() {
    let (mut t, m) = mc(Style { max_height: Size::px(40), ..cols(2, 0) }, 200);
    for _ in 0..4 {
        t.add(m, Style { overflow_y: Overflow::Auto, ..hb(30) });
    }
    assert_eq!(t.layout800().r(m).3, 40.0);
}

#[test]
fn break_before_column_forces_a_new_column() {
    let (mut t, m) = mc(cols(3, 0), 300);
    let a = t.add(m, hb(10));
    let b = t.add(m, before(hb(10), BreakBetween::Column));
    let c = t.add(m, before(hb(10), BreakBetween::Column));
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(b).0, l.r(c).0), (0.0, 100.0, 200.0));
    assert_eq!(l.r(m).3, 10.0);
}

#[test]
fn forced_breaks_set_the_balance() {
    // A forced break after 60px of content, then 20: the columns are as tall as the tallest
    // stretch between forced breaks.
    let (mut t, m) = mc(cols(2, 0), 200);
    t.add(m, hb(60));
    let b = t.add(m, before(hb(20), BreakBetween::Column));
    let l = t.layout800();
    assert_eq!(l.r(m).3, 60.0);
    assert_eq!(l.r(b), (100.0, 0.0, 100.0, 20.0));
}

#[test]
fn more_forced_breaks_than_columns_make_more_columns() {
    // "the actual column-count is higher than the used column-count due to explicit column
    // breaks".
    let (mut t, m) = mc(cols(2, 0), 200);
    t.add(m, hb(10));
    t.add(m, before(hb(10), BreakBetween::Column));
    let c = t.add(m, before(hb(10), BreakBetween::Column));
    let l = t.layout800();
    assert_eq!(l.r(c).0, 200.0);
}

#[test]
fn page_breaks_do_not_break_columns() {
    let (mut t, m) = mc(cols(2, 0), 200);
    t.add(m, hb(10));
    let b = t.add(m, before(hb(10), BreakBetween::Page));
    t.add(m, Style { overflow_y: Overflow::Auto, ..hb(30) });
    assert_eq!(t.layout800().r(b), (0.0, 10.0, 100.0, 10.0));
}

#[test]
fn break_inside_avoid_column() {
    let (mut t, m) = mc(cols(2, 0), 200);
    t.add(m, hb(50));
    let b = t.add(m, inside(Style::default(), BreakInside::AvoidColumn));
    t.add(b, hb(20));
    t.add(b, hb(20));
    let l = t.layout800();
    // Balanced at 45: the first box is cut at 45, its last 5 and b (moved whole) in the
    // second column.
    assert_eq!(l.r(m).3, 45.0);
    assert_eq!(all(&l, b), vec![(100.0, 5.0, 100.0, 40.0)]);
}

#[test]
fn a_spanner_splits_the_columns() {
    // "Content in the normal flow that appears before the element is automatically balanced
    // across all columns in the immediately preceding multi-column line before the element
    // appears, and any subsequent content flows into a new multi-column line after the element."
    let (mut t, m) = mc(cols(2, 0), 200);
    let a = t.add(m, hb(20));
    let b = t.add(m, hb(20));
    let s = t.add(m, Style { column_span: ColumnSpan::All, ..hb(15) });
    let c = t.add(m, hb(40));
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 100.0, 20.0));
    assert_eq!(l.r(b), (100.0, 0.0, 100.0, 20.0));
    assert_eq!(l.r(s), (0.0, 20.0, 200.0, 15.0));
    assert_eq!(all(&l, c), vec![(0.0, 35.0, 100.0, 20.0), (100.0, 35.0, 100.0, 20.0)]);
    assert_eq!(l.r(m).3, 55.0);
}

#[test]
fn a_spanners_margins_stay() {
    let (mut t, m) = mc(cols(2, 0), 200);
    t.add(m, Style { overflow_y: Overflow::Auto, ..hb(20) });
    let s = t.add(m, Style { column_span: ColumnSpan::All, margin: m4(5, 0, 7, 0), ..hb(10) });
    let c = t.add(m, Style { overflow_y: Overflow::Auto, ..hb(10) });
    let l = t.layout800();
    assert_eq!(l.r(s), (0.0, 25.0, 200.0, 10.0));
    assert_eq!(l.r(c).1, 42.0);
    assert_eq!(l.r(m).3, 52.0);
}

#[test]
fn a_spanner_first() {
    let (mut t, m) = mc(cols(2, 0), 200);
    let s = t.add(m, Style { column_span: ColumnSpan::All, ..hb(10) });
    let a = t.add(m, hb(20));
    let l = t.layout800();
    assert_eq!(l.r(s), (0.0, 0.0, 200.0, 10.0));
    assert_eq!(all(&l, a), vec![(0.0, 10.0, 100.0, 10.0), (100.0, 10.0, 100.0, 10.0)]);
}

#[test]
fn the_container_has_its_border_and_padding_around_the_columns() {
    let (mut t, m) = mc(Style { padding: pad(10), border_width: border(2), ..cols(2, 0) }, 200);
    let a = t.add(m, hb(20));
    let b = t.add(m, hb(20));
    let l = t.layout800();
    assert_eq!(l.r(m), (0.0, 0.0, 224.0, 44.0));
    assert_eq!(l.r(a), (12.0, 12.0, 100.0, 20.0));
    assert_eq!(l.r(b), (112.0, 12.0, 100.0, 20.0));
}

#[test]
fn a_first_childs_margin_does_not_collapse_through_the_container() {
    // "a top margin set on the first child element of a multicol container will not collapse
    // with the margins of the multicol container".
    let mut t = T::root();
    let m = t.add(t.root, Style { width: Size::px(200), margin: m4(10, 0, 0, 0), ..cols(2, 0) });
    let a = t.add(m, with_margin(Style { overflow_y: Overflow::Auto, ..hb(20) }, 5, 0));
    let l = t.layout800();
    assert_eq!(l.r(m), (0.0, 10.0, 200.0, 25.0));
    assert_eq!(l.r(a), (0.0, 15.0, 100.0, 20.0));
}

#[test]
fn percentages_are_of_the_column() {
    // "Given that the column box creates a new block formatting context, the 'width' is
    // calculated relative to the column box."
    let (mut t, m) = mc(cols(2, 20), 220);
    let a = t.add(m, Style { width: Size::percent(50.0), ..hb(10) });
    assert_eq!(t.layout800().r(a).2, 50.0);
}

#[test]
fn a_multicol_inside_a_column() {
    let (mut t, m) = mc(cols(2, 0), 400);
    let inner = t.add(m, cols(2, 0));
    let ids: Vec<NodeId> = (0..4).map(|_| t.add(inner, hb(10))).collect();
    let l = t.layout800();
    // The inner container (a column of 200, its own columns 100) is 20 tall; the outer
    // balances it to 10 a column, so the inner is cut into a row of columns in each outer
    // column (css-break-3 §2.2, "a new row of columns").
    let xs: Vec<f64> = ids.iter().map(|&i| l.r(i).0).collect();
    assert_eq!(xs, vec![0.0, 100.0, 200.0, 300.0]);
    assert_eq!(l.r(m).3, 10.0);
    assert_eq!(all(&l, inner).len(), 2);
}

#[test]
fn a_multicol_across_pages_makes_a_row_of_columns_on_each() {
    // css-break-3 §2.2: "when a multi-column container breaks across pages, it generates a new
    // row of columns on the next page for the rest of its content".
    let mut t = T::root();
    t.add(t.root, hb(60));
    let m = t.add(t.root, Style { width: Size::px(200), ..cols(2, 0) });
    let ids: Vec<NodeId> = (0..12).map(|_| t.add(m, Style { overflow_y: Overflow::Auto, ..hb(10) })).collect();
    let pg = paged(&t, 200, 100);
    // Page 1: 40 left, two columns of 40: eight boxes; page 2 the four left, balanced (2 + 2).
    assert_eq!(pages_of(&pg, m), vec![0, 1]);
    assert_eq!(on_pages(&pg, ids[7]), vec![(0, (100.0, 90.0, 100.0, 10.0))]);
    assert_eq!(on_pages(&pg, ids[8]), vec![(1, (0.0, 0.0, 100.0, 10.0))]);
    assert_eq!(on_pages(&pg, ids[10]), vec![(1, (100.0, 0.0, 100.0, 10.0))]);
    assert_eq!(on_pages(&pg, m)[1], (1, (0.0, 0.0, 200.0, 20.0)));
}

#[test]
fn the_intrinsic_width_of_a_multicol_is_its_columns() {
    let mut t = T::root();
    let f = t.add(t.root, Style { float: Float::Left, ..Style::default() });
    let m = t.add(f, cols(3, 10));
    t.add_text(m, text(20, 50, 10));
    let l = t.layout800();
    // 3 columns of 50 and 2 gaps.
    assert_eq!(l.r(f).2, 170.0);
}

#[test]
fn an_empty_multicol() {
    let (t, m) = mc(cols(3, 0), 300);
    assert_eq!(t.layout800().r(m), (0.0, 0.0, 300.0, 0.0));
}

#[test]
fn floats_go_into_their_column() {
    let (mut t, m) = mc(cols(2, 0), 200);
    t.add(m, hb(30));
    let f = t.add(m, Style { float: Float::Left, width: Size::px(20), height: Size::px(10), ..Style::default() });
    t.add(m, hb(30));
    let l = t.layout800();
    // 60 tall content balances to 30: the float (at 30 in the flow) opens the second column.
    assert_eq!(l.r(f), (100.0, 0.0, 20.0, 10.0));
}
