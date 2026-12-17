//! Alignment (css-grid-2 §10, css-align-3): justify/align-self and -items, auto margins,
//! justify/align-content on the tracks, baselines, and writing modes.

mod common;
mod grid_util;
use common::*;
use grid_util::*;

fn cell() -> Style {
    g(&[tp(200)], &[tp(100)])
}

#[test]
fn items_stretch_by_default() {
    let (t, _, k) = build(cell(), vec![Style::default()]);
    assert_eq!(t.layout800().r(k[0]), (0.0, 0.0, 200.0, 100.0));
}

#[test]
fn justify_items_center() {
    let c = Style { justify_items: SelfAlignment::new(SelfPosition::Center), ..cell() };
    let (t, _, k) = build(c, vec![sized(50, 10)]);
    assert_eq!(t.layout800().r(k[0]).0, 75.0);
}

#[test]
fn justify_self_overrides_justify_items() {
    let c = Style { justify_items: SelfAlignment::new(SelfPosition::Center), ..cell() };
    let (t, _, k) = build(c, vec![js(sized(50, 10), SelfPosition::End)]);
    assert_eq!(t.layout800().r(k[0]).0, 150.0);
}

#[test]
fn align_self_center() {
    let (t, _, k) = build(cell(), vec![als(sized(50, 20), SelfPosition::Center)]);
    assert_eq!(t.layout800().r(k[0]).1, 40.0);
}

#[test]
fn align_items_end() {
    let c = Style { align_items: SelfAlignment::new(SelfPosition::End), ..cell() };
    let (t, _, k) = build(c, vec![sized(50, 20)]);
    assert_eq!(t.layout800().r(k[0]).1, 80.0);
}

#[test]
fn non_stretch_alignment_sizes_to_content() {
    let mut t = T::root();
    let c = t.add(t.root, cell());
    let a = text_item(&mut t, c, js(als(Style::default(), SelfPosition::Start), SelfPosition::Start), 30, 80, 10);
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 80.0, 10.0));
}

#[test]
fn stretch_respects_max_size() {
    let (t, _, k) = build(cell(), vec![Style { max_width: Size::px(50), max_height: Size::px(30), ..Style::default() }]);
    assert_eq!(t.layout800().r(k[0]), (0.0, 0.0, 50.0, 30.0));
}

#[test]
fn fixed_size_does_not_stretch() {
    let (t, _, k) = build(cell(), vec![als(sized(-1, 20), SelfPosition::Stretch)]);
    assert_eq!(t.layout800().r(k[0]), (0.0, 0.0, 200.0, 20.0));
}

#[test]
fn auto_margins_center_in_the_area() {
    let (t, _, k) = build(cell(), vec![Style { margin: auto_inline(), ..sized(50, 10) }]);
    assert_eq!(t.layout800().r(k[0]).0, 75.0);
}

#[test]
fn an_auto_start_margin_pushes_to_the_end() {
    let m = PhysicalSides::new(Margin::px(0), Margin::px(0), Margin::px(0), Margin::Auto);
    let (t, _, k) = build(cell(), vec![Style { margin: m, ..sized(50, 10) }]);
    assert_eq!(t.layout800().r(k[0]).0, 150.0);
}

#[test]
fn block_auto_margins_center_vertically() {
    let m = PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::Auto, Margin::px(0));
    let (t, _, k) = build(cell(), vec![Style { margin: m, ..sized(50, 20) }]);
    assert_eq!(t.layout800().r(k[0]).1, 40.0);
}

#[test]
fn auto_margins_of_an_overflowing_item_are_zero() {
    let (t, _, k) = build(cell(), vec![Style { margin: auto_inline(), ..sized(300, 10) }]);
    assert_eq!(t.layout800().r(k[0]).0, 0.0);
}

#[test]
fn auto_margins_stop_stretching() {
    let mut t = T::root();
    let c = t.add(t.root, cell());
    let a = text_item(&mut t, c, Style { margin: auto_inline(), ..Style::default() }, 30, 80, 10);
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(a).2), (60.0, 80.0));
}

#[test]
fn unsafe_center_overflows_both_sides() {
    let c = Style { justify_items: SelfAlignment::new(SelfPosition::Center), ..cell() };
    let (t, _, k) = build(c, vec![sized(300, 10)]);
    assert_eq!(t.layout800().r(k[0]).0, -50.0);
}

#[test]
fn safe_center_keeps_the_start_in_view() {
    let s = Style { justify_self: SelfAlignment { position: SelfPosition::Center, safety: AlignSafety::Safe }, ..sized(300, 10) };
    let (t, _, k) = build(cell(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).0, 0.0);
}

#[test]
fn replaced_items_align_to_start_by_default() {
    // `normal` "behaves as start" for boxes with a preferred aspect ratio.
    let mut t = T::root();
    let c = t.add(t.root, cell());
    let img = t.add_replaced(c, Style::default(), NaturalSize::px(50, 40));
    assert_eq!(t.layout800().r(img), (0.0, 0.0, 50.0, 40.0));
}

#[test]
fn self_start_follows_the_items_direction() {
    let s = Style { writing_mode: RTL, ..js(sized(50, 10), SelfPosition::SelfStart) };
    let (t, _, k) = build(cell(), vec![s]);
    assert_eq!(t.layout800().r(k[0]).0, 150.0);
}

#[test]
fn left_and_right_in_an_rtl_grid() {
    let c = Style { writing_mode: RTL, ..g(&[tp(200), tp(200)], &[]) };
    let (t, _, k) = build(c, vec![js(sized(50, 10), SelfPosition::Left), js(sized(50, 10), SelfPosition::Right)]);
    let l = t.layout800();
    // Column 1 is 600..800, column 2 is 400..600.
    assert_eq!(l.r(k[0]).0, 600.0);
    assert_eq!(l.r(k[1]).0, 550.0);
}

#[test]
fn rtl_grid_runs_right_to_left() {
    let c = Style { writing_mode: RTL, ..g(&[tp(100), tp(200)], &[]) };
    let (t, _, k) = build_n(c, 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2), (700.0, 100.0));
    assert_eq!((l.r(k[1]).0, l.r(k[1]).2), (500.0, 200.0));
}

#[test]
fn vertical_rl_grid_columns_run_down() {
    let c = Style { writing_mode: VRL, ..g(&[tp(100), tp(200)], &[]) };
    let item = Style { writing_mode: VRL, ..sized(30, -1) };
    let (t, c, k) = build(c, vec![item.clone(), item]);
    let l = t.layout800();
    assert_eq!(l.r(c), (0.0, 0.0, 30.0, 300.0));
    assert_eq!(l.r(k[0]), (0.0, 0.0, 30.0, 100.0));
    assert_eq!(l.r(k[1]), (0.0, 100.0, 30.0, 200.0));
}

#[test]
fn justify_content_center_moves_the_tracks() {
    let (t, _, k) = build_n(jc(g(&[tp(100), tp(100)], &[]), ContentPosition::Center), 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (300.0, 400.0));
}

#[test]
fn justify_content_end() {
    let (t, _, k) = build_n(jc(g(&[tp(100), tp(100)], &[]), ContentPosition::End), 2);
    assert_eq!(t.layout800().r(k[0]).0, 600.0);
}

#[test]
fn justify_content_space_between() {
    let (t, _, k) = build_n(jc(g(&[tp(100), tp(100), tp(100)], &[]), ContentPosition::SpaceBetween), 3);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0, l.r(k[2]).0), (0.0, 350.0, 700.0));
}

#[test]
fn justify_content_space_around() {
    let (t, _, k) = build_n(jc(g(&[tp(100), tp(100)], &[]), ContentPosition::SpaceAround), 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (150.0, 550.0));
}

#[test]
fn justify_content_space_evenly() {
    let (t, _, k) = build_n(jc(g(&[tp(100), tp(100)], &[]), ContentPosition::SpaceEvenly), 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (200.0, 500.0));
}

#[test]
fn space_between_with_one_track_falls_back_to_start() {
    let (t, _, k) = build_n(jc(g(&[tp(100)], &[]), ContentPosition::SpaceBetween), 1);
    assert_eq!(t.layout800().r(k[0]).0, 0.0);
}

#[test]
fn align_content_end() {
    let c = ac(Style { height: Size::px(300), ..g(&[tp(100)], &[tp(50)]) }, ContentPosition::End);
    let (t, _, k) = build_n(c, 1);
    assert_eq!(t.layout800().r(k[0]).1, 250.0);
}

#[test]
fn align_content_center_with_a_gap() {
    let c = ac(Style { height: Size::px(300), row_gap: LengthPercentage::px(20), ..g(&[tp(100)], &[tp(50), tp(50)]) }, ContentPosition::Center);
    let (t, _, k) = build_n(c, 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[1]).1), (90.0, 160.0));
}

#[test]
fn distributed_space_widens_a_spanning_area() {
    // "the spanning item's grid area is increased to accommodate the extra space assigned to
    // the gutters due to alignment".
    let (t, _, k) = build(jc(g(&[tp(100), tp(100)], &[]), ContentPosition::SpaceBetween), vec![col_span(Style::default(), 2)]);
    assert_eq!(t.layout800().r(k[0]).2, 800.0);
}

#[test]
fn baseline_alignment_shifts_the_item_with_the_higher_baseline() {
    // A: baseline 16; B: padding-top 10, baseline 26. A moves down 10; the row is 30.
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    let a = text_item(&mut t, c, als(Style::default(), SelfPosition::Baseline), 10, 50, 20);
    let b = text_item(&mut t, c, als(Style { padding: PhysicalSides::new(LengthPercentage::px(10), LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO), ..Style::default() }, SelfPosition::Baseline), 10, 50, 20);
    let l = t.layout800();
    assert_eq!(l.r(a).1, 10.0);
    assert_eq!(l.r(b).1, 0.0);
    assert_eq!(l.r(c).3, 30.0);
}

#[test]
fn last_baseline_alignment_from_the_bottom() {
    let p = |top: i32, bottom: i32| PhysicalSides::new(LengthPercentage::px(top), LengthPercentage::ZERO, LengthPercentage::px(bottom), LengthPercentage::ZERO);
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    let a = text_item(&mut t, c, als(Style { padding: p(10, 0), ..Style::default() }, SelfPosition::LastBaseline), 10, 50, 20);
    let b = text_item(&mut t, c, als(Style { padding: p(0, 10), ..Style::default() }, SelfPosition::LastBaseline), 10, 50, 20);
    let l = t.layout800();
    // Baselines 4 and 14 above the bottoms: the row is 40, B moves down 10.
    assert_eq!(l.r(c).3, 40.0);
    assert_eq!(l.r(a).1, 0.0);
    assert_eq!(l.r(b).1, 10.0);
}

#[test]
fn baseline_items_in_different_rows_do_not_share() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100)], &[]));
    let a = text_item(&mut t, c, als(Style::default(), SelfPosition::Baseline), 10, 50, 20);
    let b = text_item(&mut t, c, als(Style { padding: pad(10), ..Style::default() }, SelfPosition::Baseline), 10, 50, 20);
    let l = t.layout800();
    assert_eq!((l.r(a).1, l.r(b).1), (0.0, 20.0));
}

#[test]
fn container_first_baseline_from_the_first_row() {
    let mut t = T::root();
    let c = t.add(t.root, Style { padding: pad(5), ..g(&[tp(100)], &[]) });
    text_item(&mut t, c, Style::default(), 10, 50, 20);
    text_item(&mut t, c, Style::default(), 10, 50, 30);
    let l = t.layout800();
    let f = l.child_of(t.root, c).fragment;
    assert_eq!(f.first_baseline, Some(px(21)));
    // The last row starts at 20: its item's baseline is 24 into it.
    assert_eq!(f.last_baseline, Some(px(5 + 20 + 24)));
}

#[test]
fn container_baseline_prefers_baseline_aligned_items() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    text_item(&mut t, c, Style::default(), 10, 50, 40);
    text_item(&mut t, c, als(Style::default(), SelfPosition::Baseline), 10, 50, 20);
    let l = t.layout800();
    let f = l.child_of(t.root, c).fragment;
    assert_eq!(f.first_baseline, Some(px(16)));
}

#[test]
fn an_empty_grid_has_no_baseline() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100)], &[]));
    let l = t.layout800();
    assert_eq!(l.child_of(t.root, c).fragment.first_baseline, None);
    assert_eq!(l.r(c).3, 0.0);
}

#[test]
fn an_item_written_across_stretched_in_an_auto_column_does_not_widen_it() {
    // grid-self-alignment-stretch-013: a vertical-lr item `justify-self: stretch` in auto
    // columns of a 250 px grid: the columns share the 250 px, not the initial containing
    // block's width the stretch would take before the columns are sized.
    let vlr = WritingMode::new(BlockFlow::VerticalLr, Direction::Ltr);
    let c = Style { width: Size::px(250), height: Size::px(250), ..g(&[TrackSize::AUTO, TrackSize::AUTO], &[TrackSize::AUTO, TrackSize::AUTO]) };
    let (mut t, root, _) = build(c, vec![]);
    let a = t.add(root, Style { writing_mode: vlr, justify_self: SelfAlignment::new(SelfPosition::Stretch), align_self: SelfAlignment::new(SelfPosition::Start), ..at(Style::default(), 1, 2, 1, 2) });
    let ta = t.add_text(a, text(20, 80, 20));
    let b = t.add(root, Style { writing_mode: vlr, justify_self: SelfAlignment::new(SelfPosition::Start), ..at(Style::default(), 2, 3, 1, 2) });
    let _tb = t.add_text(b, text(20, 80, 20));
    let _ = ta;
    let l = t.layout800();
    assert!(l.r(a).2 <= 250.0, "{:?}", l.r(a));
    assert_eq!(l.r(b).0, l.r(a).2);
}

#[test]
fn an_item_written_across_with_a_percentage_width_does_not_widen_its_auto_column() {
    // grid-item-percentage-sizes-001: a vertical-rl item `width: 100%; height: 100%` holding a
    // 30 x 30 box in a 10 x 10 grid (3px auto 4px columns): its column is not the initial
    // containing block's width.
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let c = Style { width: Size::px(10), height: Size::px(10), ..g(&[tp(3), TrackSize::AUTO, tp(4)], &[tp(1), TrackSize::AUTO, tp(2)]) };
    let (mut t, root, _) = build(c, vec![]);
    let a = t.add(root, Style { writing_mode: vrl, width: Size::percent(100.0), height: Size::percent(100.0), justify_self: SelfAlignment::new(SelfPosition::Start), align_self: SelfAlignment::new(SelfPosition::Start), ..at(Style::default(), 2, 3, 2, 3) });
    let _b = t.add(a, sized(30, 30));
    let l = t.layout800();
    assert!(l.r(a).2 <= 30.0, "{:?}", l.r(a));
}

#[test]
fn a_scroll_containers_baseline_is_clamped_to_its_border_box() {
    // grid-align-baseline-overflow-001: an `overflow: hidden` item 20 px tall whose text is
    // pushed 200 px down exports a baseline at its bottom edge (20), not 216: A (baseline 16)
    // moves down 4, not 200.
    let mut t = T::root();
    let c = t.add(t.root, g(&[tp(100), tp(100)], &[]));
    let a = text_item(&mut t, c, als(Style::default(), SelfPosition::Baseline), 10, 50, 20);
    let b = t.add(c, als(Style { height: Size::px(20), overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, ..Style::default() }, SelfPosition::Baseline));
    let _inner = text_item(&mut t, b, Style { margin: PhysicalSides::new(Margin::px(200), Margin::px(0), Margin::px(0), Margin::px(0)), ..Style::default() }, 10, 50, 20);
    let l = t.layout800();
    assert_eq!(l.r(a).1, 4.0);
    assert_eq!(l.r(b).1, 0.0);
}

#[test]
fn an_orthogonal_items_percentage_block_size_does_not_empty_its_auto_column() {
    // grid-size-with-orthogonal-child-001: an inline-grid with one 100 px row; a vertical-rl item
    // `inline-size: 100%; block-size: 50%` whose content is 100 px across: the column is 100,
    // the item 50 x 100.
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let c = Style { width: Size::MaxContent, ..g(&[], &[tp(100)]) };
    let mut t = T::root();
    let gr = t.add(t.root, c);
    let a = t.add(gr, Style { writing_mode: vrl, height: Size::percent(100.0), width: Size::percent(50.0), ..Style::default() });
    let _b = t.add(a, sized(100, 80));
    let l = t.layout800();
    assert_eq!((l.r(gr).2, l.r(a).2, l.r(a).3), (100.0, 50.0, 100.0));
}

#[test]
fn a_relative_items_percentage_offsets_resolve_against_its_grid_area() {
    // WPT grid-items-relative-offsets-002: a 600×300 grid of 200/150/100 columns and 90/60/30
    // rows; `left: 5%; top: 10%` on the first item move it by 5 % of 200 and 10 % of 90, and
    // `right: 30%; bottom: 70%` on the third by -30 % of 100 and -70 % of 30.
    let rel = |s: Style, l: Inset, t: Inset, r: Inset, b: Inset| Style { position: Position::Relative, inset: PhysicalSides::new(t, r, b, l), ..s };
    let (t, _, k) = build(
        Style { width: Size::px(600), height: Size::px(300), ..g(&[tp(200), tp(150), tp(100)], &[tp(90), tp(60), tp(30)]) },
        vec![
            rel(at(Style::default(), 1, 2, 1, 2), Inset::percent(5.0), Inset::percent(10.0), Inset::Auto, Inset::Auto),
            rel(at(Style::default(), 3, 4, 3, 4), Inset::Auto, Inset::Auto, Inset::percent(30.0), Inset::percent(70.0)),
        ],
    );
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).1), (10.0, 9.0));
    assert_eq!((l.r(k[1]).0, l.r(k[1]).1), (320.0, 129.0));
}

#[test]
fn a_replaced_item_with_a_percentage_max_width_does_not_widen_its_column_past_the_grid() {
    // WPT grid-align-baseline-single-item-001: a 400×200 canvas with `max-width: 50%` in a
    // 300px grid: its min-content contribution is zero (compressible), so its auto column is
    // the grid's 300px, and the canvas 150×75.
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::px(300), align_items: SelfAlignment::new(SelfPosition::Baseline), ..grid() });
    let c = t.add_replaced(gid, Style { max_width: Size::percent(50.0), ..Style::default() }, NaturalSize::px(400, 200));
    let l = t.layout800();
    assert_eq!((l.r(c).2, l.r(c).3), (150.0, 75.0));
    assert_eq!(l.r(gid).3, 75.0);
}

#[test]
fn an_item_sized_by_a_percentage_of_intrinsic_rows_does_not_share_a_baseline() {
    // WPT grid-self-baseline-not-applied-if-sizing-cyclic-dependency-001: columns 100px 100px,
    // `align-items: baseline`; in row 1 a 50px-high item and one `height: 200%` (of an auto
    // row: a cycle), under them an item over both columns. The percentage one does not take
    // part, so both sit at the row's top and the row is 50px.
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::MaxContent, align_items: SelfAlignment::new(SelfPosition::Baseline), ..g(&[tp(100), tp(100)], &[]) });
    let a = t.add(gid, at(Style { height: Size::px(50), ..Style::default() }, 1, 2, 1, 2));
    let b = t.add(gid, at(Style { height: Size::percent(200.0), ..Style::default() }, 2, 3, 1, 2));
    let c = t.add(gid, Style { grid_column_end: GridLine::span(2), height: Size::px(25), ..Style::default() });
    let l = t.layout800();
    assert_eq!((l.r(a).1, l.r(b).1), (0.0, 0.0));
    assert_eq!((l.r(b).3, l.r(c).1), (100.0, 50.0));
}

#[test]
fn an_orthogonal_items_percentage_width_does_not_widen_its_column() {
    // WPT grid-self-baseline-not-applied-if-sizing-cyclic-dependency-001 (columns): rows
    // 100px 100px, vertical-rl items; in column 1 one 50px wide and one `width: 200%` (of that
    // auto column: a cycle, auto in its contribution), an item `width: 25px` over both rows in
    // column 2. Column 1 is 50px, the percentage item 100px in it.
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::MaxContent, justify_items: SelfAlignment::new(SelfPosition::Baseline), ..g(&[], &[tp(100), tp(100)]) });
    let a = t.add(gid, at(Style { writing_mode: vrl, width: Size::px(50), ..Style::default() }, 1, 2, 1, 2));
    let b = t.add(gid, at(Style { writing_mode: vrl, width: Size::percent(200.0), ..Style::default() }, 1, 2, 2, 3));
    let c = t.add(gid, Style { writing_mode: vrl, width: Size::px(25), grid_row_start: GridLine::line(1), grid_row_end: GridLine::span(2), ..Style::default() });
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(b).2, l.r(c).0), (0.0, 100.0, 50.0));
}

#[test]
fn a_percentage_item_in_a_flexible_row_with_a_fixed_minimum_still_shares_the_baseline() {
    // WPT grid-self-baseline-not-applied-if-sizing-cyclic-dependency-003: a `minmax(0px, 1fr)`
    // row is not intrinsic: an item `height: 50%` there takes part in baseline alignment.
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::MaxContent, align_items: SelfAlignment::new(SelfPosition::Baseline), ..g(&[tp(50), tp(50)], &[TrackSize::minmax(TrackBreadth::Length(LengthPercentage::px(0)), TrackBreadth::Fr(1.0))]) });
    let a = text_item(&mut t, gid, Style { height: Size::percent(50.0), ..Style::default() }, 30, 30, 30);
    let b = text_item(&mut t, gid, Style::default(), 80, 80, 80);
    let l = t.layout800();
    assert!(l.r(a).1 > 0.0, "the percentage item moved to the shared baseline: {:?}", (l.r(a), l.r(b)));
}

#[test]
fn a_stretched_replaced_item_widens_its_auto_column_through_its_ratio() {
    // WPT aspect-ratio-004: a 50×50 image `align-self: stretch` in a 100px row of a max-content
    // grid: it is 100 high, so 100 wide, and its auto column 100.
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::MaxContent, ..g(&[], &[tp(100)]) });
    let im = t.add_replaced(gid, Style { align_self: SelfAlignment::new(SelfPosition::Stretch), ..Style::default() }, NaturalSize::px(50, 50));
    let l = t.layout800();
    assert_eq!((l.r(gid).2, l.r(im).2, l.r(im).3), (100.0, 100.0, 100.0));
}

#[test]
fn a_replaced_item_stretched_in_both_axes_fills_its_area() {
    // WPT replaced-alignment-with-aspect-ratio-003: a 10×20 canvas `justify-self: stretch;
    // align-self: stretch` in a 100px × 100px area is 100×100 (both stretches win over the
    // ratio).
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::px(100), height: Size::px(100), ..g(&[tp(100)], &[tp(100)]) });
    let c = t.add_replaced(gid, Style { align_self: SelfAlignment::new(SelfPosition::Stretch), justify_self: SelfAlignment::new(SelfPosition::Stretch), ..Style::default() }, NaturalSize::px(10, 20));
    let l = t.layout800();
    assert_eq!((l.r(c).2, l.r(c).3), (100.0, 100.0));
}

#[test]
fn a_percentage_item_with_text_in_an_auto_row_leaves_the_baseline() {
    // WPT grid-baseline-align-cycles-001: `height: 20%` with a line of text, in an auto row:
    // excluded all the same (only flexible rows with fixed minimums keep such an item).
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::MaxContent, height: Size::px(100), align_items: SelfAlignment::new(SelfPosition::Baseline), ..g(&[tp(50), tp(50)], &[TrackSize::AUTO]) });
    let a = text_item(&mut t, gid, Style { height: Size::percent(20.0), ..Style::default() }, 20, 20, 20);
    text_item(&mut t, gid, Style::default(), 80, 80, 80);
    let l = t.layout800();
    assert_eq!(l.r(a).1, 0.0);
}

#[test]
fn a_ratio_item_with_a_percentage_height_in_an_auto_row_stretches_inline() {
    // WPT grid-item-aspect-ratio-justify-self-001: a 24 x 32 grid, one auto row; an item
    // `height: 100%; aspect-ratio: 1/2; justify-self: normal` is 24 x 48 (stretched, its height
    // from the ratio, the row then 48).
    let ratio = AspectRatio { auto: false, ratio: Some(0.5) };
    for (js, want) in [(SelfPosition::Normal, (24.0, 48.0))] {
        let mut t = T::root();
        let gid = t.add(t.root, Style { width: Size::px(24), height: Size::px(32), ..g(&[AUTO], &[AUTO]) });
        let c = t.add(gid, Style { height: Size::percent(100.0), aspect_ratio: ratio, justify_self: SelfAlignment::new(js), ..Style::default() });
        let l = t.layout800();
        assert_eq!((l.r(c).2, l.r(c).3), want, "{js:?}");
    }
}

#[test]
fn a_replaced_item_without_a_ratio_is_not_stretched_by_normal() {
    // WPT grid-item-no-aspect-ratio-stretch-1: an `<svg>` with no size and no ratio in a
    // 350 x 250 area: 300 x 150 (the default object size) under `normal`, stretched only in the
    // axes whose self-alignment says `stretch`.
    let none = NaturalSize { width: None, height: None, ratio: None };
    let st = SelfAlignment::new(SelfPosition::Stretch);
    let cases = [(st, st, (350.0, 250.0)), (SelfAlignment::new(SelfPosition::Normal), st, (300.0, 250.0)), (st, SelfAlignment::new(SelfPosition::Normal), (350.0, 150.0)), (SelfAlignment::new(SelfPosition::Normal), SelfAlignment::new(SelfPosition::Normal), (300.0, 150.0))];
    for (js, al, want) in cases {
        let mut t = T::root();
        let gid = t.add(t.root, Style { width: Size::px(350), height: Size::px(250), ..g(&[AUTO], &[AUTO]) });
        let c = t.add_replaced(gid, Style { justify_self: js, align_self: al, ..Style::default() }, none);
        let l = t.layout800();
        assert_eq!((l.r(c).2, l.r(c).3), want, "{js:?} {al:?}");
    }
}

#[test]
fn a_replaced_item_with_a_percentage_height_in_an_intrinsic_row_keeps_its_width() {
    // WPT replaced-element-016: rows min-content; a 100 x 100 canvas `block-size: 100%` is
    // 100 x 100 (not stretched to the grid's width).
    let mut t = T::root();
    let gid = t.add(t.root, g(&[], &[TrackSize::MIN_CONTENT]));
    let c = t.add_replaced(gid, Style { height: Size::percent(100.0), ..Style::default() }, NaturalSize::px(100, 100));
    let l = t.layout800();
    assert_eq!((l.r(c).2, l.r(c).3), (100.0, 100.0));
}

#[test]
fn a_percentage_high_replaced_item_does_not_widen_its_fr_row_from_the_grids_height() {
    // WPT replaced-element-percentage-height-in-grid-nested-in-flex-001: a 100 x 200 grid, rows
    // 1fr 1fr; a 100 x 100 image `height: 100%`. While the rows are sized its percentage has no
    // base (its row is not known: it behaves as auto, its natural 100), so the rows are 100 and
    // 100 and the image, 100% of its row, 100 x 100.
    let mut t = T::root();
    let fr = TrackSize::fr(1.0);
    let gid = t.add(t.root, Style { width: Size::px(100), height: Size::px(200), ..g(&[], &[fr.clone(), fr]) });
    let c = t.add_replaced(gid, Style { height: Size::percent(100.0), ..Style::default() }, NaturalSize::px(100, 100));
    let l = t.layout800();
    assert_eq!((l.r(c).1, l.r(c).2, l.r(c).3), (0.0, 100.0, 100.0));
}
