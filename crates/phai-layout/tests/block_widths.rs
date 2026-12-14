//! Widths of block-level boxes in normal flow: CSS 2.2 §10.3.3 (non-replaced), §10.4 (min and
//! max), css-sizing-3 §3-4 (keywords, box-sizing), §8.3-8.4 (percentage margins and padding).

mod common;
use common::*;

#[test]
fn auto_width_fills_the_containing_block() {
    // §10.3.3: width auto, margins 0: width = containing block width.
    let mut t = T::root();
    let a = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(t.root), (0.0, 0.0, 800.0, 10.0));
    assert_eq!(l.r(a), (0.0, 0.0, 800.0, 10.0));
}

#[test]
fn auto_margins_center_a_fixed_width() {
    // §10.3.3: "If both 'margin-left' and 'margin-right' are 'auto', their used values are equal."
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(200), height: Size::px(10), margin: auto_inline(), ..Style::default() });
    assert_eq!(t.layout800().r(a), (300.0, 0.0, 200.0, 10.0));
}

#[test]
fn one_auto_margin_takes_the_rest() {
    let mut t = T::root();
    let a = t.add(
        t.root,
        Style {
            width: Size::px(200),
            margin: PhysicalSides::new(Margin::px(0), Margin::px(100), Margin::px(0), Margin::Auto),
            ..Style::default()
        },
    );
    // margin-left = 800 - 200 - 100 = 500.
    assert_eq!(t.layout800().r(a).0, 500.0);
}

#[test]
fn over_constrained_ltr_ignores_margin_right() {
    // §10.3.3: over-constrained, direction ltr: margin-right's used value is recomputed.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(200), margin: m4(0, 50, 0, 50), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a).0, 50.0);
    let c = l.child_of(t.root, a);
    assert_eq!(c.margin.inline_end, px(550));
}

#[test]
fn over_constrained_rtl_ignores_margin_left() {
    // §10.3.3: in rtl the margin-left is the one recomputed: the box sits 50px from the right.
    let mut t = T::new(Style { writing_mode: RTL, ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(200), margin: m4(0, 50, 0, 50), writing_mode: RTL, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (550.0, 0.0, 200.0, 0.0));
    assert_eq!(l.child_of(t.root, a).margin.inline_end, px(550)); // the left margin
}

#[test]
fn rtl_child_of_ltr_parent_uses_the_parents_direction() {
    // The over-constrained rule follows the containing block's direction (§10.3.3), so an rtl
    // box in an ltr block still sits at the left.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(200), margin: m4(0, 50, 0, 50), writing_mode: RTL, ..Style::default() });
    assert_eq!(t.layout800().r(a).0, 50.0);
}

#[test]
fn content_box_adds_padding_and_border() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(200), padding: pad(10), border_width: border(5), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 230.0, 30.0));
    assert_eq!(l.content(a), (15.0, 15.0, 200.0, 0.0));
}

#[test]
fn border_box_includes_padding() {
    // css-sizing-3 §4.4.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(200), padding: pad(10), box_sizing: BoxSizing::BorderBox, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a).2, 200.0);
    assert_eq!(l.content(a).2, 180.0);
}

#[test]
fn border_box_never_smaller_than_padding() {
    // css-sizing-3 §4.4: the content box is floored at zero.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(10), padding: pad(20), box_sizing: BoxSizing::BorderBox, ..Style::default() });
    assert_eq!(t.layout800().r(a).2, 40.0);
}

#[test]
fn percentage_width() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::percent(50.0), ..Style::default() });
    assert_eq!(t.layout800().r(a).2, 400.0);
}

#[test]
fn calc_width() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::Calc(px(10), 50.0), ..Style::default() });
    assert_eq!(t.layout800().r(a).2, 410.0);
}

#[test]
fn max_width_caps_auto_width() {
    // §10.4: tentative 800 > max 300: width 300; margins then over-constrained (margin-right
    // takes 500).
    let mut t = T::root();
    let a = t.add(t.root, Style { max_width: Size::px(300), ..Style::default() });
    assert_eq!(t.layout800().r(a), (0.0, 0.0, 300.0, 0.0));
}

#[test]
fn max_width_with_auto_margins_centers() {
    // The common `max-width + margin: auto` page column: §10.4 reruns §10.3.3 with width 300.
    let mut t = T::root();
    let a = t.add(t.root, Style { max_width: Size::px(300), margin: auto_inline(), ..Style::default() });
    assert_eq!(t.layout800().r(a).0, 250.0);
}

#[test]
fn min_width_wins_over_max_width() {
    // §10.4: max is applied, then min.
    let mut t = T::root();
    let a = t.add(t.root, Style { min_width: Size::px(400), max_width: Size::px(300), ..Style::default() });
    assert_eq!(t.layout800().r(a).2, 400.0);
}

#[test]
fn percentage_min_width() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(100), min_width: Size::percent(75.0), ..Style::default() });
    assert_eq!(t.layout800().r(a).2, 600.0);
}

#[test]
fn margins_wider_than_the_block_leave_zero_width() {
    // §10.3.3: width auto, margins 500 + 500 in 800: width cannot go below zero, and the
    // over-constrained rule makes margin-right 800 - 0 - 500 = 300.
    let mut t = T::root();
    let a = t.add(t.root, Style { margin: m4(0, 500, 0, 500), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (500.0, 0.0, 0.0, 0.0));
    assert_eq!(l.child_of(t.root, a).margin.inline_end, px(300));
}

fn with_texts(width: Size, cb: i32) -> f64 {
    let mut t = T::new(Style { width: Size::px(cb), ..Style::default() });
    let a = t.add(t.root, Style { width, ..Style::default() });
    t.add_text(a, text(120, 300, 20));
    t.add_text(a, text(80, 250, 20));
    t.layout800().r(a).2
}

#[test]
fn min_content_width() {
    // css-sizing-3 §2: the largest min-content contribution: 120.
    assert_eq!(with_texts(Size::MinContent, 800), 120.0);
}

#[test]
fn max_content_width() {
    assert_eq!(with_texts(Size::MaxContent, 800), 300.0);
}

#[test]
fn fit_content_width() {
    // min(max-content, max(min-content, available)).
    assert_eq!(with_texts(Size::FitContent(None), 800), 300.0);
    assert_eq!(with_texts(Size::FitContent(None), 200), 200.0);
    assert_eq!(with_texts(Size::FitContent(None), 100), 120.0);
}

#[test]
fn fit_content_function_width() {
    // css-sizing-4 fit-content(250px): min(300, max(120, 250)) = 250.
    assert_eq!(with_texts(Size::FitContent(Some(LengthPercentage::px(250))), 800), 250.0);
    assert_eq!(with_texts(Size::FitContent(Some(LengthPercentage::px(50))), 800), 120.0);
}

#[test]
fn stretch_width_fills_less_margins() {
    // css-sizing-4 stretch: 800 - 10 - 10.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::Stretch, margin: m4(0, 10, 0, 10), ..Style::default() });
    assert_eq!(t.layout800().r(a), (10.0, 0.0, 780.0, 0.0));
}

#[test]
fn percentage_padding_resolves_against_inline_size_on_every_side() {
    // §8.4: percentages of padding refer to the containing block's width, top and bottom too.
    let mut t = T::root();
    let a = t.add(t.root, Style { padding: PhysicalSides::all(LengthPercentage::percent(10.0)), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 800.0, 160.0));
    assert_eq!(l.content(a), (80.0, 80.0, 640.0, 0.0));
}

#[test]
fn percentage_margin_top_resolves_against_width() {
    // §8.3: margin-top: 10% of an 800px wide block is 80px.
    let mut t = T::root();
    let a = t.add(
        t.root,
        Style {
            height: Size::px(10),
            margin: PhysicalSides::new(Margin::percent(10.0), Margin::px(0), Margin::px(0), Margin::px(0)),
            ..Style::default()
        },
    );
    assert_eq!(t.layout800().r(a).1, 80.0);
}

#[test]
fn nested_widths_subtract_padding_and_border() {
    let mut t = T::root();
    let a = t.add(t.root, Style { padding: pad(20), border_width: border(5), ..Style::default() });
    let b = t.add(a, Style { margin: m4(0, 10, 0, 30), height: Size::px(5), ..Style::default() });
    // a's content box: 800 - 50 = 750, starting at x 25; b: 750 - 40 = 710 at 25 + 30.
    assert_eq!(t.layout800().r(b), (55.0, 25.0, 710.0, 5.0));
}

#[test]
fn a_text_run_is_never_narrower_than_its_min_content() {
    // An unbreakable piece 150 wide in a 50 wide box overflows it (css-sizing-3 §2,
    // css-overflow-3): the run is 150 wide, as Chrome 158 draws it (docs/chrome-check.md cause 4).
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(50), ..Style::default() });
    let x = t.add_text(a, text(150, 300, 20));
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 50.0, 20.0));
    assert_eq!(l.r(x), (0.0, 0.0, 150.0, 20.0));
}
