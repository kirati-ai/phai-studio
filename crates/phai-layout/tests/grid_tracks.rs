//! Track sizing (css-grid-2 §7.2, §11): fixed, percentage, flexible, intrinsic, minmax(),
//! fit-content(), repeat() with auto-fill and auto-fit, gaps, and the grid container's own
//! size. Numbers from §11.4-§11.8 step by step.

mod common;
mod grid_util;
use common::*;
use grid_util::*;
use std::sync::Arc;

#[test]
fn fixed_columns_place_auto_items_side_by_side() {
    let (t, c, k) = build(g(&[tp(100), tp(200)], &[]), vec![sized(-1, 50), sized(-1, 50)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (0.0, 0.0, 100.0, 50.0));
    assert_eq!(l.r(k[1]), (100.0, 0.0, 200.0, 50.0));
    // §5.2: "the grid container's auto block size is its max-content size".
    assert_eq!(l.r(c), (0.0, 0.0, 800.0, 50.0));
}

#[test]
fn fr_columns_share_the_space() {
    let (t, _, k) = build_n(g(&[fr(1.0), fr(3.0)], &[]), 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).2, l.r(k[1]).0, l.r(k[1]).2), (200.0, 200.0, 600.0));
}

#[test]
fn fr_columns_after_a_fixed_one() {
    let (t, _, k) = build_n(g(&[tp(100), fr(1.0), fr(1.0)], &[]), 3);
    let l = t.layout800();
    assert_eq!((l.r(k[1]).0, l.r(k[1]).2, l.r(k[2]).0), (100.0, 350.0, 450.0));
}

#[test]
fn percentage_columns_resolve_against_the_content_box() {
    let c = Style { padding: pad(10), ..g(&[TrackSize::percent(25.0), TrackSize::percent(75.0)], &[]) };
    let (t, _, k) = build_n(c, 2);
    let l = t.layout800();
    // Content box 780: 195 and 585.
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2, l.r(k[1]).2), (10.0, 195.0, 585.0));
}

#[test]
fn percentage_rows_in_an_auto_height_grid_resolve_against_the_resulting_height() {
    // §7.2.1: "treated as auto, for the purpose of calculating the intrinsic sizes of the grid
    // container and then resolve against that resulting grid container size". First pass:
    // rows 40 and 40, height 80; then 25% of 80 = 20, and the auto row takes the rest.
    let c = g(&[tp(100)], &[TrackSize::percent(25.0), AUTO]);
    let (t, c, k) = build(c, vec![sized(-1, 40), sized(-1, 40)]);
    let l = t.layout800();
    assert_eq!(l.r(c).3, 80.0);
    assert_eq!(l.r(k[1]).1, 20.0);
}

#[test]
fn auto_columns_take_max_content_then_share_the_rest() {
    // §11.5 growth limits to max-content (100, 200); §11.6 maximize; §11.8 "dividing any
    // remaining positive, definite free space equally" among auto tracks: 250 each.
    let mut t = T::root();
    let c = t.add(t.root, g(&[AUTO, AUTO], &[]));
    let a = text_item(&mut t, c, Style::default(), 20, 100, 10);
    let b = text_item(&mut t, c, Style::default(), 20, 200, 10);
    let l = t.layout800();
    assert_eq!((l.r(a).2, l.r(b).0, l.r(b).2), (350.0, 350.0, 450.0));
}

#[test]
fn justify_content_start_keeps_auto_columns_at_their_content() {
    let mut t = T::root();
    let c = t.add(t.root, jc(g(&[AUTO, AUTO], &[]), ContentPosition::Start));
    let a = text_item(&mut t, c, Style::default(), 20, 100, 10);
    let b = text_item(&mut t, c, Style::default(), 20, 200, 10);
    let l = t.layout800();
    assert_eq!((l.r(a).2, l.r(b).0, l.r(b).2), (100.0, 100.0, 200.0));
}

#[test]
fn min_content_column() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[TrackSize::MIN_CONTENT, fr(1.0)], &[]));
    let a = text_item(&mut t, c, Style::default(), 50, 300, 10);
    let b = t.add(c, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(a).2, l.r(b).0, l.r(b).2), (50.0, 50.0, 750.0));
}

#[test]
fn max_content_column() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[TrackSize::MAX_CONTENT, fr(1.0)], &[]));
    let a = text_item(&mut t, c, Style::default(), 50, 300, 10);
    let b = t.add(c, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(a).2, l.r(b).0), (300.0, 300.0));
}

#[test]
fn fit_content_clamps_the_growth_limit() {
    // "For fit-content() maximums, furthermore clamp this growth limit by the fit-content()
    // argument": 300 clamped to 150; maximize grows the base to 150; the fr takes 650.
    let mut t = T::root();
    let c = t.add(t.root, g(&[TrackSize::fit_content_px(150), fr(1.0)], &[]));
    let a = text_item(&mut t, c, Style::default(), 50, 300, 10);
    let b = t.add(c, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(a).2, l.r(b).0, l.r(b).2), (150.0, 150.0, 650.0));
}

#[test]
fn fit_content_smaller_content_keeps_its_size() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[TrackSize::fit_content_px(150), fr(1.0)], &[]));
    let a = text_item(&mut t, c, Style::default(), 50, 100, 10);
    let l = t.layout800();
    assert_eq!(l.r(a).2, 100.0);
}

#[test]
fn minmax_fixed_grows_to_its_max_before_fr() {
    let c = g(&[TrackSize::minmax(TrackBreadth::Length(LengthPercentage::px(100)), TrackBreadth::Length(LengthPercentage::px(200))), fr(1.0)], &[]);
    let (t, _, k) = build_n(c, 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).2, l.r(k[1]).2), (200.0, 600.0));
}

#[test]
fn minmax_zero_fr_ignores_content() {
    let zero_fr = TrackSize::minmax(TrackBreadth::Length(LengthPercentage::ZERO), TrackBreadth::Fr(1.0));
    let mut t = T::root();
    let c = t.add(t.root, g(&[zero_fr, zero_fr], &[]));
    let a = text_item(&mut t, c, Style::default(), 600, 700, 10);
    let b = t.add(c, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(a).2, l.r(b).0), (400.0, 400.0));
}

#[test]
fn fr_track_keeps_its_content_minimum() {
    // 1fr is minmax(auto, 1fr): the base is the minimum contribution 500; §11.7.1 "restart
    // this algorithm treating all such tracks as inflexible": the other gets 300.
    let mut t = T::root();
    let c = t.add(t.root, g(&[fr(1.0), fr(1.0)], &[]));
    let a = text_item(&mut t, c, Style::default(), 500, 600, 10);
    let b = t.add(c, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(a).2, l.r(b).0, l.r(b).2), (500.0, 500.0, 300.0));
}

#[test]
fn column_and_row_gaps() {
    let c = gaps(g(&[tp(100), tp(100)], &[tp(30), tp(30)]), 10, 20);
    let (t, c, k) = build_n(c, 4);
    let l = t.layout800();
    assert_eq!(l.r(k[1]).0, 110.0);
    assert_eq!(l.r(k[2]).1, 50.0);
    assert_eq!(l.r(c).3, 80.0);
}

#[test]
fn percentage_gap() {
    let c = Style { column_gap: LengthPercentage::percent(10.0), ..g(&[tp(100), tp(100)], &[]) };
    let (t, _, k) = build_n(c, 2);
    assert_eq!(t.layout800().r(k[1]).0, 180.0);
}

#[test]
fn fr_sum_below_one_leaves_space() {
    // "If this value is less than 1, set it to 1 instead": fr = 800, each 0.25 * 800.
    let (t, _, k) = build_n(g(&[fr(0.25), fr(0.25)], &[]), 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).2, l.r(k[1]).0), (200.0, 200.0));
}

#[test]
fn repeat_with_a_count() {
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::Count(4), vec![tr(tp(100))])]), ..grid() };
    let (t, _, k) = build_n(c, 5);
    let l = t.layout800();
    assert_eq!(l.r(k[3]).0, 300.0);
    assert_eq!((l.r(k[4]).0, l.r(k[4]).1), (0.0, 10.0));
}

#[test]
fn auto_fill_makes_as_many_as_fit() {
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::AutoFill, vec![tr(tp(150))])]), ..grid() };
    let (t, _, k) = build_n(c, 6);
    let l = t.layout800();
    // floor(800 / 150) = 5.
    assert_eq!(l.r(k[4]).0, 600.0);
    assert_eq!((l.r(k[5]).0, l.r(k[5]).1), (0.0, 10.0));
}

#[test]
fn auto_fill_counts_gaps() {
    // 6 x 100 + 5 x 20 = 700 <= 800; 7 would be 820.
    let c = Style { column_gap: LengthPercentage::px(20), grid_template_columns: list(vec![repeat(RepeatCount::AutoFill, vec![tr(tp(100))])]), ..grid() };
    let (t, _, k) = build_n(c, 7);
    let l = t.layout800();
    assert_eq!(l.r(k[5]).0, 600.0);
    assert_eq!(l.r(k[6]).0, 0.0);
}

#[test]
fn auto_fill_with_other_tracks() {
    // 200 + n x 100 <= 800: n = 6.
    let c = Style { grid_template_columns: list(vec![tr(tp(200)), repeat(RepeatCount::AutoFill, vec![tr(tp(100))])]), ..grid() };
    let (t, _, k) = build_n(c, 8);
    let l = t.layout800();
    assert_eq!(l.r(k[6]).0, 700.0);
    assert_eq!(l.r(k[7]).0, 0.0);
}

#[test]
fn auto_fill_overflowing_makes_one() {
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::AutoFill, vec![tr(tp(1000))])]), ..grid() };
    let (t, _, k) = build_n(c, 2);
    let l = t.layout800();
    assert_eq!((l.r(k[1]).0, l.r(k[1]).1), (0.0, 10.0));
}

#[test]
fn auto_fit_collapses_empty_tracks() {
    // 8 tracks, 6 empty and collapsed: the grid is 200 wide and centered.
    let c = jc(Style { grid_template_columns: list(vec![repeat(RepeatCount::AutoFit, vec![tr(tp(100))])]), ..grid() }, ContentPosition::Center);
    let (t, _, k) = build_n(c, 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (300.0, 400.0));
}

#[test]
fn auto_fit_with_minmax_fr_shares_the_row() {
    let t1 = TrackSize::minmax(TrackBreadth::Length(LengthPercentage::px(100)), TrackBreadth::Fr(1.0));
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::AutoFit, vec![tr(t1)])]), ..grid() };
    let (t, _, k) = build_n(c, 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).2, l.r(k[1]).0, l.r(k[1]).2), (400.0, 400.0, 400.0));
}

#[test]
fn auto_fill_with_minmax_fr_keeps_empty_tracks() {
    let t1 = TrackSize::minmax(TrackBreadth::Length(LengthPercentage::px(100)), TrackBreadth::Fr(1.0));
    let c = Style { grid_template_columns: list(vec![repeat(RepeatCount::AutoFill, vec![tr(t1)])]), ..grid() };
    let (t, _, k) = build_n(c, 2);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).2, l.r(k[1]).0), (100.0, 100.0));
}

#[test]
fn auto_fit_gutters_of_collapsed_tracks_collapse() {
    let c = jc(
        Style { column_gap: LengthPercentage::px(10), grid_template_columns: list(vec![repeat(RepeatCount::AutoFit, vec![tr(tp(100))])]), ..grid() },
        ContentPosition::End,
    );
    let (t, _, k) = build_n(c, 1);
    assert_eq!(t.layout800().r(k[0]).0, 700.0);
}

#[test]
fn auto_fill_follows_max_width() {
    let c = Style { max_width: Size::px(450), grid_template_columns: list(vec![repeat(RepeatCount::AutoFill, vec![tr(tp(100))])]), ..grid() };
    let (t, _, k) = build_n(c, 5);
    let l = t.layout800();
    assert_eq!(l.r(k[4]).0, 0.0);
}

#[test]
fn auto_fill_rows_fulfill_the_min_height() {
    // "the smallest possible positive integer that fulfills that minimum requirement": 3.
    let c = Style {
        min_height: Size::px(120),
        grid_template_columns: GridTemplate::sizes(&[tp(100)]),
        grid_template_rows: list(vec![repeat(RepeatCount::AutoFill, vec![tr(tp(50))])]),
        ..grid()
    };
    let (t, c, _) = build_n(c, 1);
    assert_eq!(t.layout800().r(c).3, 150.0);
}

#[test]
fn shrink_to_fit_grid_takes_its_tracks() {
    let mut t = T::root();
    let c = t.add(t.root, Style { position: Position::Absolute, ..g(&[tp(100), AUTO], &[]) });
    t.add(c, sized(-1, 10));
    text_item(&mut t, c, Style::default(), 20, 150, 10);
    assert_eq!(t.layout800().r(c).2, 250.0);
}

#[test]
fn shrink_to_fit_grid_with_fr_columns_takes_the_largest_fraction() {
    // §11.7, indefinite free space: "the result of finding the size of an fr ... of the item's
    // max-content contribution": 200 per fr; the container is 400 wide.
    let mut t = T::root();
    let c = t.add(t.root, Style { position: Position::Absolute, ..g(&[fr(1.0), fr(1.0)], &[]) });
    text_item(&mut t, c, Style::default(), 50, 200, 10);
    let b = text_item(&mut t, c, Style::default(), 50, 100, 10);
    let l = t.layout800();
    assert_eq!(l.r(c).2, 400.0);
    assert_eq!(l.r(b).0, 200.0);
}

#[test]
fn fr_rows_in_a_definite_height() {
    let c = Style { height: Size::px(300), ..g(&[tp(100)], &[fr(1.0), fr(2.0)]) };
    let (t, _, k) = build(c, vec![Style::default(), Style::default()]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).3, l.r(k[1]).1, l.r(k[1]).3), (100.0, 100.0, 200.0));
}

#[test]
fn fr_rows_in_an_auto_height_follow_the_largest_fraction() {
    // fr = max(30 / 1, 30 / 2) = 30: rows 30 and 60.
    let (t, c, k) = build(g(&[tp(100)], &[fr(1.0), fr(2.0)]), vec![sized(-1, 30), sized(-1, 30)]);
    let l = t.layout800();
    assert_eq!((l.r(k[1]).1, l.r(c).3), (30.0, 90.0));
}

#[test]
fn max_height_limits_fr_rows() {
    let c = Style { max_height: Size::px(40), ..g(&[tp(100)], &[fr(1.0), fr(1.0)]) };
    let (t, c, k) = build(c, vec![sized(-1, 30), sized(-1, 30)]);
    let l = t.layout800();
    assert_eq!((l.r(k[1]).1, l.r(c).3), (30.0, 40.0));
}

#[test]
fn min_height_grows_fr_rows() {
    let c = Style { min_height: Size::px(200), ..g(&[tp(100)], &[fr(1.0), fr(1.0)]) };
    let (t, c, k) = build(c, vec![sized(-1, 10), sized(-1, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[1]).1, l.r(c).3), (100.0, 200.0));
}

#[test]
fn auto_rows_stretch_in_a_definite_height() {
    let c = Style { height: Size::px(300), ..g(&[tp(100)], &[AUTO, AUTO]) };
    let (t, _, k) = build(c, vec![sized(-1, 50), sized(-1, 50)]);
    assert_eq!(t.layout800().r(k[1]).1, 150.0);
}

#[test]
fn align_content_start_keeps_auto_rows_at_their_content() {
    let c = ac(Style { height: Size::px(300), ..g(&[tp(100)], &[AUTO, AUTO]) }, ContentPosition::Start);
    let (t, _, k) = build(c, vec![sized(-1, 50), sized(-1, 50)]);
    assert_eq!(t.layout800().r(k[1]).1, 50.0);
}

#[test]
fn spanning_item_goes_to_the_track_with_room() {
    // Span 1 first: column 1 is 100 (limit 100); then the span-2 item's 200 extra goes to
    // column 2, whose limit is infinite (no item in it).
    let mut t = T::root();
    let c = t.add(t.root, jc(g(&[AUTO, AUTO], &[]), ContentPosition::Start));
    let b = text_item(&mut t, c, Style::default(), 100, 100, 10);
    let a = text_item(&mut t, c, at(Style::default(), 1, 3, 2, 3), 300, 300, 10);
    let l = t.layout800();
    assert_eq!(l.r(b).2, 100.0);
    assert_eq!(l.r(a).2, 300.0);
    assert_eq!(l.r(c).2, 800.0);
}

#[test]
fn spanning_item_counts_the_gap() {
    let mut t = T::root();
    let c = t.add(t.root, jc(gaps(g(&[AUTO, AUTO], &[]), 20, 0), ContentPosition::Start));
    let a = text_item(&mut t, c, col_span(Style::default(), 2), 300, 300, 10);
    // Column 2 is 140 from this item; the spanning one needs 300 - 140 - 20 more: column 1.
    let probe = text_item(&mut t, c, at(Style::default(), 2, 3, 2, 3), 140, 140, 10);
    let l = t.layout800();
    assert_eq!(l.r(a).2, 300.0);
    assert_eq!((l.r(probe).0, l.r(probe).2), (160.0, 140.0));
}

#[test]
fn infinitely_growable_tracks_take_the_max_content_extra() {
    // The example in §11.5 ("Why does the infinitely growable flag exist?"): limits [10, 90].
    let mut t = T::root();
    let c = t.add(t.root, jc(g(&[AUTO, AUTO], &[]), ContentPosition::Start));
    let first = text_item(&mut t, c, Style::default(), 10, 10, 10);
    let a = text_item(&mut t, c, at(Style::default(), 1, 3, 2, 3), 30, 100, 10);
    let l = t.layout800();
    assert_eq!(l.r(a).2, 100.0);
    // [45, 55] would be the other way; the first track "remains sized exactly to the first
    // item".
    assert_eq!(l.r(first).2, 10.0);
}

#[test]
fn item_spanning_fr_columns_in_a_shrink_to_fit_grid() {
    let mut t = T::root();
    let c = t.add(t.root, Style { position: Position::Absolute, ..g(&[fr(1.0), fr(2.0)], &[]) });
    text_item(&mut t, c, col_span(Style::default(), 2), 100, 300, 10);
    let probe = t.add(c, at(sized(-1, 10), 2, 3, 2, 3));
    let l = t.layout800();
    assert_eq!(l.r(c).2, 300.0);
    assert_eq!((l.r(probe).0, l.r(probe).2), (100.0, 200.0));
}

#[test]
fn content_minimum_is_clamped_by_a_fixed_max() {
    // §6.6: "if ... the grid item spans only grid tracks that have a fixed max track sizing
    // function, then its ... content size suggestion ... [is] further clamped".
    let t1 = TrackSize::minmax(TrackBreadth::Auto, TrackBreadth::Length(LengthPercentage::px(100)));
    let mut t = T::root();
    let c = t.add(t.root, g(&[t1, fr(1.0)], &[]));
    text_item(&mut t, c, Style::default(), 200, 200, 10);
    let b = t.add(c, sized(-1, 10));
    let l = t.layout800();
    assert_eq!((l.r(b).0, l.r(b).2), (100.0, 700.0));
}

#[test]
fn scroll_container_item_has_no_content_minimum() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[fr(1.0), fr(1.0)], &[]));
    text_item(&mut t, c, Style { overflow_x: Overflow::Auto, overflow_y: Overflow::Auto, ..Style::default() }, 500, 600, 10);
    let b = t.add(c, sized(-1, 10));
    assert_eq!(t.layout800().r(b).0, 400.0);
}

#[test]
fn explicit_min_width_zero_drops_the_content_minimum() {
    let mut t = T::root();
    let c = t.add(t.root, g(&[fr(1.0), fr(1.0)], &[]));
    text_item(&mut t, c, Style { min_width: Size::px(0), ..Style::default() }, 500, 600, 10);
    let b = t.add(c, sized(-1, 10));
    assert_eq!(t.layout800().r(b).0, 400.0);
}

#[test]
fn implicit_rows_take_grid_auto_rows() {
    let c = Style { grid_auto_rows: AutoTracks::new(&[tp(30)]), ..g(&[tp(100)], &[]) };
    let (t, c, k) = build(c, vec![Style::default(), Style::default(), Style::default()]);
    let l = t.layout800();
    assert_eq!((l.r(k[2]).1, l.r(c).3), (60.0, 90.0));
}

#[test]
fn grid_auto_rows_pattern_repeats() {
    let c = Style { grid_auto_rows: AutoTracks::new(&[tp(10), tp(20)]), ..g(&[tp(100)], &[]) };
    let (t, c, _) = build(c, vec![Style::default(); 3]);
    assert_eq!(t.layout800().r(c).3, 40.0);
}

#[test]
fn border_and_padding_of_the_grid() {
    let c = Style { padding: pad(10), border_width: border(5), ..g(&[tp(100)], &[tp(50)]) };
    let (t, c, k) = build_n(c, 1);
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (15.0, 15.0, 100.0, 10.0));
    assert_eq!(l.r(c).3, 80.0);
}

#[test]
fn item_margins_count_in_contributions() {
    let mut t = T::root();
    let c = t.add(t.root, jc(g(&[AUTO], &[]), ContentPosition::Start));
    let a = text_item(&mut t, c, Style { margin: m4(5, 7, 5, 3), ..Style::default() }, 100, 100, 10);
    let l = t.layout800();
    assert_eq!(l.r(a), (3.0, 5.0, 100.0, 10.0));
    assert_eq!(l.r(c).3, 20.0);
}

#[test]
fn a_percentage_height_resolves_against_fixed_rows_while_columns_are_sized() {
    // grid-item-inline-contribution-001: in a 100 px tall inline-grid with a 50 px row, an image
    // 20 x 10 `height: 100%` is 50 px tall while the auto column is sized: 100 px wide.
    let c = Style { height: Size::px(100), grid_template_rows: GridTemplate::sizes(&[tp(50)]), ..grid() };
    let (mut t, root, _) = build(c, vec![]);
    let img = t.add_replaced(root, Style { height: Size::percent(100.0), ..Style::default() }, NaturalSize::px(20, 10));
    assert_eq!(intrinsic_content_sizes(&t.tree, root).max_content, px(100));
    let _ = img;
}

#[test]
fn an_aspect_ratio_carries_a_percentage_of_a_fixed_row_into_the_column() {
    // grid/aspect-ratio-001: an empty item `aspect-ratio: 1/1; height: 100%` in a 100 px row
    // makes an inline-grid 100 px wide.
    let c = Style { grid_template_rows: GridTemplate::sizes(&[tp(100)]), ..grid() };
    let (mut t, root, _) = build(c, vec![]);
    let _a = t.add(root, Style { height: Size::percent(100.0), aspect_ratio: AspectRatio::ratio(1.0), ..Style::default() });
    assert_eq!(intrinsic_content_sizes(&t.tree, root).max_content, px(100));
}

#[test]
fn collapsed_tracks_gutters_do_not_take_stretched_space() {
    // grid-content-distribution-with-collapsed-tracks-020: repeat(auto-fit, minmax(25px, auto))
    // in 200 px with 10 px gaps makes 6 tracks; items in columns 3 and 4 leave 4 collapsed, so
    // the two open ones stretch to 95 px each (one gap between them).
    let ts = TrackSize::minmax(TrackBreadth::Length(LengthPercentage::px(25)), TrackBreadth::Auto);
    let c = gaps(Style { width: Size::px(200), height: Size::px(200), grid_template_columns: list(vec![repeat(RepeatCount::AutoFit, vec![tr(ts)])]), ..grid() }, 10, 10);
    let (t, _, k) = build(c, vec![at(Style::default(), 3, 4, 1, 2), at(Style::default(), 4, 5, 1, 2)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).2, l.r(k[1]).0, l.r(k[1]).2), (0.0, 95.0, 105.0, 95.0));
}

#[test]
fn a_percentage_row_gap_resolves_against_the_final_height() {
    // grid-gutters-as-percentage-001: `row-gap: 20%` with an auto height: zero while the rows
    // are sized (two 10 px rows, 20 px tall), then 20 % of 20 px = 4 px between them.
    let c = Style { row_gap: LengthPercentage::percent(20.0), ..grid() };
    let (t, _, k) = build(c, vec![at(sized(-1, 10), 1, 2, 1, 2), at(sized(-1, 10), 1, 2, 2, 3)]);
    let l = t.layout800();
    assert_eq!(l.r(k[1]).1, 14.0);
}

#[test]
fn tracks_after_those_added_by_areas_continue_the_auto_pattern() {
    // WPT grid-auto-explicit-rows-001: areas make three rows, two sized by
    // `grid-template-rows: 11px 13px`; the third takes `grid-auto-rows: 17px 19px`'s first, and
    // the implicit fourth its second.
    let areas = GridAreas::parse(&["a b c", "d e f", "g e h"]).unwrap();
    let c = Style {
        grid_template_areas: Some(Arc::new(areas)),
        grid_auto_rows: AutoTracks::new(&[tp(17), tp(19)]),
        grid_auto_columns: AutoTracks::new(&[tp(31), tp(37)]),
        ..g(&[tp(23), tp(29)], &[tp(11), tp(13)])
    };
    let (t, _, k) = build(c, vec![at(Style::default(), 1, 5, 1, 5)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).2, l.r(k[0]).3), (120.0, 60.0));
}

#[test]
fn auto_fill_rows_fill_a_minimum_height_above_the_maximum() {
    // WPT grid-auto-repeat-min-max-size-001: `repeat(auto-fill, 50px)` rows with
    // `max-height: 50px; min-height: 125px`: the maximum is raised to 125px, so two rows fit,
    // and an item on row -2 sits on the second.
    let c = Style {
        max_height: Size::px(50),
        min_height: Size::px(125),
        max_width: Size::px(100),
        min_width: Size::px(250),
        grid_template_rows: list(vec![repeat(RepeatCount::AutoFill, vec![tr(tp(50))])]),
        grid_template_columns: list(vec![repeat(RepeatCount::AutoFill, vec![tr(tp(100))])]),
        ..grid()
    };
    let (t, _, k) = build(c, vec![Style { grid_row_start: GridLine::line(-2), grid_column_start: GridLine::line(-2), ..Style::default() }]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[0]).1), (100.0, 50.0));
}

#[test]
fn auto_fill_fills_a_border_box_minimum_width_in_a_shrink_to_fit_grid() {
    // WPT grid-auto-repeat-min-size-001: `repeat(auto-fill, 100px)` columns, `min-width:
    // 300px`, border-box with a 10px border, the grid as wide as its content (a float):
    // the content box's minimum is 280px, so three columns (300px; 320px with the border).
    let c = Style {
        width: Size::MaxContent,
        min_width: Size::px(300),
        box_sizing: BoxSizing::BorderBox,
        border_width: PhysicalSides::all(Au::from_px(10)),
        grid_template_columns: list(vec![repeat(RepeatCount::AutoFill, vec![tr(tp(100))])]),
        ..grid()
    };
    let (t, gid, k) = build(c, vec![Style { grid_column_start: GridLine::line(-2), ..Style::default() }]);
    let l = t.layout800();
    assert_eq!(l.r(gid).2, 320.0);
    assert_eq!(l.r(k[0]).0, 210.0);
}

#[test]
fn an_auto_row_grows_to_its_content_past_the_grids_max_height() {
    // WPT grid-track-ignores-max-size-001: a 100px-wide grid of auto height and `max-height:
    // 10px`; its item (`min-height: 0`) is 100px of content: its row is 100px, the grid 10px.
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::px(100), max_height: Size::px(10), ..grid() });
    let it = t.add(gid, Style { min_height: Size::px(0), ..Style::default() });
    text_item(&mut t, it, Style::default(), 100, 100, 100);
    let l = t.layout800();
    assert_eq!((l.r(it).3, l.r(gid).3), (100.0, 10.0));
}

#[test]
fn an_orthogonal_items_min_height_holds_its_row_open() {
    // WPT grid-items-minimum-height-orthogonal-001: a row `minmax(auto, 0px)`; a vertical-lr
    // item with `min-height: 60px` (its inline axis): its minimum contribution is 60, so the row
    // is 60 and the other item, stretched, 60 high.
    let vlr = WritingMode::new(BlockFlow::VerticalLr, Direction::Ltr);
    let row = TrackSize::minmax(TrackBreadth::Auto, TrackBreadth::Length(LengthPercentage::px(0)));
    let (t, _, k) = build(
        Style { height: Size::px(100), ..g(&[tp(10), tp(10)], &[row]) },
        vec![Style { writing_mode: vlr, min_height: Size::px(60), ..Style::default() }, Style::default()],
    );
    let l = t.layout800();
    assert_eq!((l.r(k[0]).3, l.r(k[1]).3), (60.0, 60.0));
}

#[test]
fn a_spanning_items_max_content_spreads_over_both_auto_columns() {
    // WPT grid-intrinsic-width-minmax-tracks-001: `width: max-content`, columns auto auto; an
    // item over both (min 20, max 80) and one in column 2 (min 20, max 80): column 2 is 20..80
    // after the single spans, the spanning item's max-content raises both bases by 30 (column 1
    // 30, column 2 50), column 2 then grows to 80: 110.
    let mut t = T::root();
    let gid = t.add(t.root, Style { width: Size::MaxContent, ..g(&[AUTO, AUTO], &[tp(10)]) });
    text_item(&mut t, gid, at(Style::default(), 1, 3, 1, 2), 20, 80, 10);
    text_item(&mut t, gid, at(Style::default(), 2, 3, 1, 2), 20, 80, 10);
    let l = t.layout800();
    assert_eq!(l.r(gid).2, 110.0);
}

#[test]
fn a_spanning_items_max_content_goes_past_a_fixed_maximum() {
    // WPT grid-minmax-spanning-items-columns-001: columns minmax(min-content, 50px)
    // minmax(max-content, 140px), an item over both (min 50, max 170): the max-content minimums
    // step takes column 2 past its 140 ("if there are no such tracks, then all affected
    // tracks"): 50 + 145.
    let mut t = T::root();
    let c1 = TrackSize::minmax(TrackBreadth::MinContent, TrackBreadth::Length(LengthPercentage::px(50)));
    let c2 = TrackSize::minmax(TrackBreadth::MaxContent, TrackBreadth::Length(LengthPercentage::px(140)));
    let gid = t.add(t.root, jc(g(&[c1, c2], &[tp(50)]), ContentPosition::Start));
    text_item(&mut t, gid, at(Style::default(), 1, 3, 1, 2), 50, 170, 10);
    let a = t.add(gid, at(Style::default(), 1, 2, 1, 2));
    let b = t.add(gid, at(Style::default(), 2, 3, 1, 2));
    let l = t.layout800();
    assert_eq!((l.r(a).2, l.r(b).2), (50.0, 145.0));
}

#[test]
fn space_past_a_min_content_columns_limit_goes_to_its_unaffected_neighbour() {
    // WPT grid-gutters-and-flex-content-001 (grid 7): columns min-content minmax(20px,
    // min-content) 2fr, gap 19, 100 wide; "XXXX XXXX" (min 40) over columns 1-2: the 1px left
    // after the gap and column 2's 20 is taken by column 2, not put into column 1.
    let mut t = T::root();
    let c2 = TrackSize::minmax(TrackBreadth::Length(LengthPercentage::px(20)), TrackBreadth::MinContent);
    let gid = t.add(t.root, Style { width: Size::px(100), column_gap: LengthPercentage::px(19), ..g(&[TrackSize::MIN_CONTENT, c2, fr(2.0)], &[]) });
    text_item(&mut t, gid, at(Style::default(), 2, 4, 1, 2), 50, 50, 10);
    text_item(&mut t, gid, at(Style::default(), 1, 4, 2, 3), 30, 110, 10);
    let c = text_item(&mut t, gid, at(Style::default(), 1, 3, 3, 4), 40, 90, 10);
    let d = t.add(gid, at(Style::default(), 1, 2, 4, 5));
    let l = t.layout800();
    assert_eq!((l.r(d).2, l.r(c).2), (0.0, 40.0));
}

#[test]
fn a_keyword_min_width_is_the_items_minimum_contribution() {
    // WPT grid-automatic-minimum-for-auto-columns-001: a 10px grid, one `auto` column, an item
    // with a 5px border (min-content 30, max-content 80). css-grid-2 §6.6: the minimum
    // contribution is "the outer size that would result from assuming the item's used minimum
    // size as its preferred size": `min-width: max-content` 80 + 10, `min-content` 30 + 10.
    for (min, want) in [(Size::MaxContent, 90.0), (Size::MinContent, 40.0)] {
        let mut t = T::root();
        let gid = t.add(t.root, Style { width: Size::px(10), ..g(&[AUTO], &[tp(10), tp(10)]) });
        text_item(&mut t, gid, at(Style { min_width: min, border_width: border(5), ..Style::default() }, 1, 2, 1, 2), 30, 80, 10);
        // An empty item in the second row, stretched: the column's width.
        let probe = t.add(gid, at(Style::default(), 1, 2, 2, 3));
        let l = t.layout800();
        assert_eq!(l.r(probe).2, want, "{min:?}");
    }
}
