//! Column widths: column measures (css-tables-3 §4.6), the table width (§4.7.1) and the width
//! distribution algorithm (§4.7.3), in auto and fixed mode.

mod common;
mod table_util;
use common::*;
use table_util::*;

/// One row of text cells `(min, max)` in a table of `style`; the cells' widths.
fn widths(style: Style, cells: &[(i32, i32)]) -> Vec<f64> {
    let mut b = Tb::new(style);
    let r = b.row(b.table);
    let ids: Vec<NodeId> = cells.iter().map(|&(a, m)| b.cell(r, cell(), a, m, 10)).collect();
    let l = b.lay();
    ids.iter().map(|&c| l.r(c).2).collect()
}

/// One row of cells with these styles holding text `(min, max)`.
fn widths_styled(style: Style, cells: &[(Style, i32, i32)]) -> (Vec<f64>, f64) {
    let mut b = Tb::new(style);
    let r = b.row(b.table);
    let ids: Vec<NodeId> = cells.iter().map(|(s, a, m)| b.cell(r, s.clone(), *a, *m, 10)).collect();
    let l = b.lay();
    (ids.iter().map(|&c| l.r(c).2).collect(), l.r(b.table).2)
}

#[test]
fn auto_table_takes_its_max_content_when_it_fits() {
    assert_eq!(widths(table(), &[(10, 100), (20, 200)]), vec![100.0, 200.0]);
}

#[test]
fn auto_table_is_capped_by_its_containing_block() {
    // "the used width is the greater of min(GRIDMAX, the table's containing block width), the
    // used min-width of the table": 800. Between the min-content-specified guess (30, all
    // columns unconstrained) and max-content (1200): t = 770 / 1170.
    let ws = widths(table(), &[(10, 400), (20, 800)]);
    let t = 770.0 / 1170.0;
    assert!((ws[0] - (10.0 + t * 390.0)).abs() < 0.02, "{ws:?}");
    assert!((ws[0] + ws[1] - 800.0).abs() < 0.01);
}

#[test]
fn auto_table_is_never_below_its_min_content() {
    assert_eq!(widths(table(), &[(500, 600), (500, 600)]), vec![500.0, 500.0]);
}

#[test]
fn a_wider_table_gives_the_excess_by_max_content() {
    // Excess rule (a): "increased in proportion to max-content width".
    assert_eq!(widths(w(table(), 400), &[(10, 100), (20, 100)]), vec![200.0, 200.0]);
    assert_eq!(widths(w(table(), 600), &[(10, 100), (20, 200)]), vec![200.0, 400.0]);
}

#[test]
fn a_narrower_table_interpolates_between_min_and_max() {
    // width 200: min guess 30, max guess 300; "the linear combination ... of the two
    // consecutive sizing-guesses whose width sums bound the available width": t = 170 / 270.
    let ws = widths(w(table(), 200), &[(10, 100), (20, 200)]);
    let t = 170.0 / 270.0;
    assert!((ws[0] - (10.0 + t * 90.0)).abs() < 0.02, "{ws:?}");
    assert!((ws[0] + ws[1] - 200.0).abs() < 0.01);
}

#[test]
fn constrained_columns_keep_their_width_in_the_specified_guess() {
    // Column 0 is constrained (width 80): the min-content-specified guess gives it 80 and the
    // other its min. Table 150: between min-content-percentage (80+10... no, 80 is its min) and
    // max: sums 90 (min, as the cell's min is max(80, 10)) and 290.
    let (ws, tw) = widths_styled(w(table(), 150), &[(w(cell(), 80), 10, 100), (cell(), 10, 200)]);
    assert_eq!(tw, 150.0);
    assert_eq!(ws, vec![80.0, 70.0]);
}

#[test]
fn excess_goes_first_to_unconstrained_columns() {
    let (ws, _) = widths_styled(w(table(), 400), &[(w(cell(), 80), 10, 20), (cell(), 10, 100)]);
    assert_eq!(ws, vec![80.0, 320.0]);
}

#[test]
fn excess_goes_to_constrained_columns_when_all_are() {
    // Rule (c): "constrained columns with intrinsic percentage width of 0% and with nonzero
    // max-content width ... in proportion to max-content width".
    let (ws, _) = widths_styled(w(table(), 400), &[(w(cell(), 100), 10, 20), (w(cell(), 100), 10, 20)]);
    assert_eq!(ws, vec![200.0, 200.0]);
    let (ws, _) = widths_styled(w(table(), 400), &[(w(cell(), 100), 10, 20), (w(cell(), 300), 10, 20)]);
    assert_eq!(ws, vec![100.0, 300.0]);
}

#[test]
fn a_percentage_column_takes_its_share() {
    // "each percent-column is assigned the larger of: its intrinsic percentage width times the
    // assignable width and its min-content width"
    let (ws, _) = widths_styled(w(table(), 400), &[(wp(cell(), 25.0), 10, 20), (cell(), 10, 20)]);
    assert_eq!(ws, vec![100.0, 300.0]);
}

#[test]
fn a_percentage_column_grows_an_auto_table() {
    // 50% next to a 100px column: the table grows to 200 so 50% can be met.
    let (ws, tw) = widths_styled(table(), &[(wp(cell(), 50.0), 10, 20), (cell(), 10, 100)]);
    assert_eq!(tw, 200.0);
    assert_eq!(ws, vec![100.0, 100.0]);
}

#[test]
fn a_percentage_column_keeps_its_min_content() {
    let (ws, _) = widths_styled(w(table(), 400), &[(wp(cell(), 10.0), 100, 120), (cell(), 10, 20)]);
    assert_eq!(ws, vec![100.0, 300.0]);
}

#[test]
fn percentages_past_100_are_cut() {
    // "the smaller of ... 100% minus the sum of the intrinsic percentage width of all prior
    // columns": 80% then 20% (not 50%). The min-content-percentage guess, 400 + 100 + 10, is
    // past 500: between it and the min guess (30), t = 470 / 480.
    let (ws, _) = widths_styled(
        w(table(), 500),
        &[(wp(cell(), 80.0), 10, 10), (wp(cell(), 50.0), 10, 10), (cell(), 10, 10)],
    );
    let t = 470.0 / 480.0;
    assert!((ws[0] - (10.0 + t * 390.0)).abs() < 0.02, "{ws:?}");
    assert!((ws[1] - (10.0 + t * 90.0)).abs() < 0.02, "{ws:?}");
    assert_eq!(ws[2], 10.0);
}

#[test]
fn excess_with_only_percentage_columns_follows_the_percentages() {
    // Rule (d): "in proportion to intrinsic percentage width".
    let (ws, _) = widths_styled(w(table(), 400), &[(wp(cell(), 10.0), 10, 10), (wp(cell(), 30.0), 10, 10)]);
    assert_eq!(ws, vec![100.0, 300.0]);
}

#[test]
fn empty_columns_share_the_excess_equally() {
    // Rule (b): "non-constrained columns that have originating cells with intrinsic percentage
    // width of 0% ... increased by equal amounts" (all max-content zero).
    let (ws, _) = widths_styled(w(table(), 300), &[(cell(), 0, 0), (cell(), 0, 0), (cell(), 0, 0)]);
    assert_eq!(ws, vec![100.0, 100.0, 100.0]);
}

#[test]
fn a_percentage_table_width() {
    let (ws, tw) = widths_styled(wp(table(), 50.0), &[(cell(), 10, 100), (cell(), 10, 100)]);
    assert_eq!(tw, 400.0);
    assert_eq!(ws, vec![200.0, 200.0]);
}

#[test]
fn min_width_and_max_width_of_the_table() {
    let (_, tw) = widths_styled(Style { min_width: Size::px(300), ..table() }, &[(cell(), 10, 100)]);
    assert_eq!(tw, 300.0);
    let (_, tw) = widths_styled(Style { max_width: Size::px(60), ..table() }, &[(cell(), 10, 100)]);
    assert_eq!(tw, 60.0);
    // The max-width does not win over the grid's min-content.
    let (_, tw) = widths_styled(Style { max_width: Size::px(5), ..table() }, &[(cell(), 10, 100)]);
    assert_eq!(tw, 10.0);
}

#[test]
fn a_specified_width_below_the_min_content_is_raised() {
    let (ws, tw) = widths_styled(w(table(), 50), &[(cell(), 40, 100), (cell(), 40, 100)]);
    assert_eq!(tw, 80.0);
    assert_eq!(ws, vec![40.0, 40.0]);
}

#[test]
fn border_spacing_is_undistributable() {
    // "the horizontal component of the computed value of the border-spacing property times one
    // plus the number of columns in the table"
    let mut b = Tb::new(spacing(w(table(), 230), 10, 0));
    let r = b.row(b.table);
    let a = b.cell(r, cell(), 10, 50, 10);
    let c = b.cell(r, cell(), 10, 50, 10);
    let l = b.lay();
    assert_eq!(l.r(a), (10.0, 0.0, 100.0, 10.0));
    assert_eq!(l.r(c), (120.0, 0.0, 100.0, 10.0));
}

#[test]
fn the_tables_border_and_padding_are_outside_the_columns() {
    let mut b = Tb::new(Style { border_width: border(5), padding: pad(10), ..w(table(), 230) });
    let r = b.row(b.table);
    let a = b.cell(r, cell(), 10, 50, 10);
    let l = b.lay();
    // `width` is the content box here: the column takes all of it.
    assert_eq!(l.r(a), (15.0, 15.0, 230.0, 10.0));
    assert_eq!(l.r(b.table), (0.0, 0.0, 260.0, 40.0));
}

#[test]
fn box_sizing_content_box_table_width() {
    let mut b = Tb::new(Style { padding: pad(10), ..w(table(), 200) });
    let r = b.row(b.table);
    let a = b.cell(r, cell(), 10, 50, 10);
    let l = b.lay();
    assert_eq!(l.r(b.table).2, 220.0);
    assert_eq!(l.r(a).2, 200.0);
}

#[test]
fn cell_padding_and_border_add_to_the_measures() {
    // "cell intrinsic offsets"
    let (ws, _) = widths_styled(table(), &[(Style { padding: pad(5), border_width: border(2), ..cell() }, 10, 50)]);
    assert_eq!(ws, vec![64.0]);
}

#[test]
fn a_cell_width_is_a_floor_for_its_column() {
    let (ws, _) = widths_styled(table(), &[(w(cell(), 120), 10, 50), (cell(), 10, 50)]);
    assert_eq!(ws, vec![120.0, 50.0]);
}

#[test]
fn a_cell_width_never_hides_its_min_content() {
    let (ws, _) = widths_styled(table(), &[(w(cell(), 20), 80, 90)]);
    assert_eq!(ws, vec![80.0]);
}

#[test]
fn a_border_box_cell_width_holds_its_padding() {
    let (ws, _) = widths_styled(table(), &[(Style { box_sizing: BoxSizing::BorderBox, padding: pad(10), ..w(cell(), 100) }, 10, 20)]);
    assert_eq!(ws, vec![100.0]);
    let (ws, _) = widths_styled(table(), &[(Style { padding: pad(10), ..w(cell(), 100) }, 10, 20)]);
    assert_eq!(ws, vec![120.0]);
}

#[test]
fn max_width_of_a_cell_caps_its_max_content() {
    // "min('max-width', max-content width)"
    let (ws, _) = widths_styled(table(), &[(Style { max_width: Size::px(60), ..cell() }, 10, 200)]);
    assert_eq!(ws, vec![60.0]);
}

#[test]
fn min_width_of_a_cell_raises_its_min() {
    let (ws, _) = widths_styled(table(), &[(Style { min_width: Size::px(90), ..cell() }, 10, 20)]);
    assert_eq!(ws, vec![90.0]);
}

#[test]
fn a_col_width_sets_its_column() {
    let mut b = Tb::new(table());
    b.add(b.table, w(col(), 150));
    b.add(b.table, col());
    let r = b.row(b.table);
    let a = b.cell(r, cell(), 10, 50, 10);
    let c = b.cell(r, cell(), 10, 50, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (150.0, 50.0));
}

#[test]
fn a_colgroup_width_reaches_its_columns() {
    let mut b = Tb::new(table());
    b.add(b.table, colspan(w(colgroup(), 120), 2));
    let r = b.row(b.table);
    let a = b.cell(r, cell(), 10, 50, 10);
    let c = b.cell(r, cell(), 10, 50, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (120.0, 120.0));
}

#[test]
fn a_col_span_covers_several_columns() {
    let mut b = Tb::new(table());
    b.add(b.table, colspan(w(col(), 70), 2));
    let r = b.row(b.table);
    let ids: Vec<NodeId> = (0..3).map(|_| b.cell(r, cell(), 10, 20, 10)).collect();
    let l = b.lay();
    assert_eq!(ids.iter().map(|&c| l.r(c).2).collect::<Vec<_>>(), vec![70.0, 70.0, 20.0]);
}

#[test]
fn a_spanning_cell_grows_its_columns_by_their_max_content() {
    // Span 2, min 10+10 max 50+150; the cell's max 400: "ratio of the max-content width ... to
    // the baseline max-content width" (50/200 and 150/200 of the 200 extra).
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    b.cell(r0, colspan(cell(), 2), 10, 400, 10);
    let r1 = b.row(b.table);
    let a = b.cell(r1, cell(), 10, 50, 10);
    let c = b.cell(r1, cell(), 10, 150, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (100.0, 300.0));
}

#[test]
fn a_spanning_cell_min_content_spreads_over_its_columns() {
    // Span 2, columns min 10/10 max 50/150; the cell's min-content 300: t1 = min(300-20, 200-20)
    // = 180 shared (40/180, 140/180) to reach the max-contents 50/150, then t2 = 100 by the max
    // ratios (1/4, 3/4): mins 75 and 225, the max raised to them. The table: 300.
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    b.cell(r0, colspan(cell(), 2), 300, 300, 10);
    let r1 = b.row(b.table);
    let a = b.cell(r1, cell(), 10, 50, 10);
    let c = b.cell(r1, cell(), 10, 150, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (75.0, 225.0));
}

#[test]
fn a_spanning_cell_over_empty_columns_splits_equally() {
    let mut b = Tb::new(table());
    let r0 = b.row(b.table);
    let s = b.cell(r0, colspan(cell(), 2), 100, 100, 10);
    let r1 = b.row(b.table);
    let a = b.cell(r1, cell(), 0, 0, 10);
    let c = b.cell(r1, cell(), 0, 0, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2, l.r(s).2), (50.0, 50.0, 100.0));
}

#[test]
fn spacing_counts_inside_a_spanning_cell() {
    // "the baseline border spacing": the 10px between the columns is part of the cell.
    let mut b = Tb::new(spacing(table(), 10, 0));
    let r0 = b.row(b.table);
    let s = b.cell(r0, colspan(cell(), 2), 110, 110, 10);
    let r1 = b.row(b.table);
    let a = b.cell(r1, cell(), 0, 0, 10);
    b.cell(r1, cell(), 0, 0, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(s).2), (50.0, 110.0));
}

#[test]
fn a_spanning_percentage_goes_to_its_columns_by_max_content() {
    // "Multiply by the ratio of the column's non-spanning max-content width to the sum": 40% over
    // columns of max 100 and 300: 10% and 30%. Table 1000: assignable 1000, 100 and 300, excess
    // 600 by rule (d), in proportion to the percentages: 250 and 750.
    let mut b = Tb::new(w(table(), 1000));
    let r0 = b.row(b.table);
    b.cell(r0, colspan(wp(cell(), 40.0), 2), 10, 10, 10);
    let r1 = b.row(b.table);
    let a = b.cell(r1, cell(), 10, 100, 10);
    let c = b.cell(r1, cell(), 10, 300, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (250.0, 750.0));
}

// Fixed mode.

#[test]
fn fixed_mode_uses_the_first_row_only() {
    let mut b = Tb::new(fixed(table(), 300));
    let r0 = b.row(b.table);
    let a = b.cell(r0, w(cell(), 100), 10, 10, 10);
    let c = b.cell(r0, cell(), 10, 10, 10);
    let r1 = b.row(b.table);
    b.cell(r1, w(cell(), 250), 500, 500, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (100.0, 200.0));
    assert_eq!(l.r(b.table).2, 300.0);
}

#[test]
fn fixed_mode_ignores_content() {
    let mut b = Tb::new(fixed(table(), 200));
    let r0 = b.row(b.table);
    let a = b.cell(r0, cell(), 500, 600, 10);
    let c = b.cell(r0, cell(), 10, 10, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (100.0, 100.0));
}

#[test]
fn fixed_mode_columns_come_from_cols() {
    let mut b = Tb::new(fixed(table(), 300));
    b.add(b.table, w(col(), 50));
    b.add(b.table, col());
    b.add(b.table, col());
    let r0 = b.row(b.table);
    let a = b.cell(r0, w(cell(), 200), 10, 10, 10);
    let c = b.cell(r0, cell(), 10, 10, 10);
    let l = b.lay();
    // The col's width wins over the first row's cell (CSS 2.2 §17.5.2.1, as browsers).
    assert_eq!(l.r(a).2, 50.0);
    // Three columns: 250 left for two auto columns.
    assert_eq!(l.r(c).2, 125.0);
}

#[test]
fn fixed_mode_percentages() {
    let mut b = Tb::new(fixed(table(), 400));
    let r0 = b.row(b.table);
    let a = b.cell(r0, wp(cell(), 25.0), 10, 10, 10);
    let c = b.cell(r0, w(cell(), 100), 10, 10, 10);
    let d = b.cell(r0, cell(), 10, 10, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2, l.r(d).2), (100.0, 100.0, 200.0));
}

#[test]
fn fixed_mode_scales_percentages_that_do_not_fit() {
    // "they are instead to be resolved relative to their percentage value such that the sum of
    // columns width meets the assignable table width exactly": 300 goes 60:60, the
    // percentages as they are (WPT css-tables/tentative/table-width-redistribution-fixed.html).
    let mut b = Tb::new(fixed(table(), 400));
    let r0 = b.row(b.table);
    let a = b.cell(r0, w(cell(), 100), 10, 10, 10);
    let c = b.cell(r0, wp(cell(), 60.0), 10, 10, 10);
    let d = b.cell(r0, wp(cell(), 60.0), 10, 10, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2, l.r(d).2), (100.0, 150.0, 150.0));
}

#[test]
fn fixed_mode_percentages_over_a_hundred_are_scaled() {
    // 200 %, 300 % and 500 % in 100px: 20, 30 and 50 (WPT table-width-redistribution-fixed).
    let mut b = Tb::new(fixed(table(), 100));
    let r0 = b.row(b.table);
    let cs: Vec<NodeId> = [200.0, 300.0, 500.0].iter().map(|&p| b.cell(r0, wp(cell(), p), 1, 1, 10)).collect();
    let l = b.lay();
    let ws: Vec<f64> = cs.iter().map(|&c| l.r(c).2).collect();
    assert_eq!(ws, vec![20.0, 30.0, 50.0]);
}

#[test]
fn fixed_mode_a_col_percentage_wins_over_the_cell() {
    // A 25 % col and a 300px first-row cell: the col sets the column (100 of 400).
    let mut b = Tb::new(fixed(table(), 400));
    b.add(b.table, wp(col(), 25.0));
    let r0 = b.row(b.table);
    let a = b.cell(r0, w(cell(), 300), 10, 10, 10);
    let c = b.cell(r0, cell(), 10, 10, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (100.0, 300.0));
}

#[test]
fn fixed_mode_lengths_that_do_not_fill_grow_by_width() {
    let mut b = Tb::new(fixed(table(), 400));
    let r0 = b.row(b.table);
    let a = b.cell(r0, w(cell(), 100), 10, 10, 10);
    let c = b.cell(r0, w(cell(), 100), 10, 10, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2), (200.0, 200.0));
}

#[test]
fn fixed_mode_columns_wider_than_the_table_widen_it() {
    let mut b = Tb::new(spacing(fixed(table(), 100), 10, 0));
    let r0 = b.row(b.table);
    b.cell(r0, w(cell(), 100), 10, 10, 10);
    b.cell(r0, w(cell(), 100), 10, 10, 10);
    assert_eq!(b.lay().r(b.table).2, 230.0);
}

#[test]
fn table_layout_fixed_with_auto_width_is_auto_mode() {
    // "the specified width of the table root is not auto or max-content"
    let mut b = Tb::new(Style { table_layout: TableLayout::Fixed, ..table() });
    let r0 = b.row(b.table);
    let a = b.cell(r0, cell(), 10, 70, 10);
    assert_eq!(b.lay().r(a).2, 70.0);
}

#[test]
fn fixed_mode_colspan_in_the_first_row() {
    let mut b = Tb::new(fixed(table(), 300));
    let r0 = b.row(b.table);
    let a = b.cell(r0, colspan(w(cell(), 200), 2), 10, 10, 10);
    let c = b.cell(r0, cell(), 10, 10, 10);
    let r1 = b.row(b.table);
    let d = b.cell(r1, cell(), 10, 10, 10);
    let l = b.lay();
    assert_eq!(l.r(a).2, 200.0);
    assert_eq!(l.r(d).2, 100.0);
    assert_eq!(l.r(c).2, 100.0);
}

fn calc(s: Style, px_part: i32, pct: f32) -> Style {
    Style { width: Size::Calc(Au::from_px(px_part), pct), ..s }
}

#[test]
fn a_col_with_a_calc_of_length_and_percentage_is_auto() {
    // WPT css-tables fixed-layout-calc-width-001 and auto-layout-calc-width-001: a col of
    // calc(20% + 80px) in a 200px table, fixed or auto: two columns of 100.
    for fixed_mode in [true, false] {
        let mut b = Tb::new(if fixed_mode { fixed(table(), 200) } else { w(table(), 200) });
        b.add(b.table, calc(col(), 80, 20.0));
        let r0 = b.row(b.table);
        let a = b.cell(r0, cell(), 0, 0, 10);
        let c = b.cell(r0, cell(), 0, 0, 10);
        let l = b.lay();
        assert_eq!((l.r(a).2, l.r(c).2), (100.0, 100.0), "fixed: {fixed_mode}");
    }
}

#[test]
fn a_cell_with_a_calc_of_length_and_percentage_is_auto() {
    // As browsers: calc(50px + 10%) beside a 100px cell and a 20 % one in 400: the rest, 220.
    let mut b = Tb::new(fixed(table(), 400));
    let r0 = b.row(b.table);
    let a = b.cell(r0, calc(cell(), 50, 10.0), 0, 0, 10);
    let c = b.cell(r0, w(cell(), 100), 0, 0, 10);
    let d = b.cell(r0, wp(cell(), 20.0), 0, 0, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2, l.r(d).2), (220.0, 100.0, 80.0));
}

#[test]
fn a_calc_of_a_percentage_alone_is_that_percentage() {
    // WPT css-tables calc-percent-plus-0px-fixed: calc(50% + 0px) is 50 %: 100 of 200, the two
    // auto columns 50 each.
    let mut b = Tb::new(fixed(table(), 200));
    let r0 = b.row(b.table);
    let a = b.cell(r0, calc(cell(), 0, 50.0), 0, 0, 10);
    let c = b.cell(r0, cell(), 0, 0, 10);
    let d = b.cell(r0, cell(), 0, 0, 10);
    let l = b.lay();
    assert_eq!((l.r(a).2, l.r(c).2, l.r(d).2), (100.0, 50.0, 50.0));
}
