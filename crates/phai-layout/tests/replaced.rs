//! Block-level replaced elements: CSS 2.2 §10.3.2/§10.3.4 (widths), §10.6.2 (heights), §10.4's
//! table (min/max with both sizes auto), css-sizing-4 aspect-ratio.

mod common;
use common::*;

fn img(style: Style, natural: NaturalSize) -> Rect {
    let mut t = T::root();
    let i = t.add_replaced(t.root, style, natural);
    t.layout800().r(i)
}

#[test]
fn natural_size() {
    assert_eq!(img(Style::default(), NaturalSize::px(100, 50)), (0.0, 0.0, 100.0, 50.0));
}

#[test]
fn width_given_height_from_ratio() {
    assert_eq!(img(Style { width: Size::px(200), ..Style::default() }, NaturalSize::px(100, 50)).3, 100.0);
}

#[test]
fn height_given_width_from_ratio() {
    assert_eq!(img(Style { height: Size::px(100), ..Style::default() }, NaturalSize::px(100, 50)).2, 200.0);
}

#[test]
fn no_natural_size_is_300_by_150() {
    assert_eq!(img(Style::default(), NaturalSize::default()), (0.0, 0.0, 300.0, 150.0));
}

#[test]
fn max_width_keeps_the_ratio() {
    // §10.4 table, w > max-width: (max-width, max(max-width * h/w, min-height)) = (50, 25).
    assert_eq!(img(Style { max_width: Size::px(50), ..Style::default() }, NaturalSize::px(100, 50)), (0.0, 0.0, 50.0, 25.0));
}

#[test]
fn min_width_keeps_the_ratio() {
    assert_eq!(img(Style { min_width: Size::px(200), ..Style::default() }, NaturalSize::px(100, 50)), (0.0, 0.0, 200.0, 100.0));
}

#[test]
fn both_maxima_exceeded() {
    // 400 x 100, max 200 x 80: 200/400 = 0.5 <= 80/100: (200, max(0, 200 * 100/400)) = 200 x 50.
    let s = Style { max_width: Size::px(200), max_height: Size::px(80), ..Style::default() };
    assert_eq!(img(s, NaturalSize::px(400, 100)), (0.0, 0.0, 200.0, 50.0));
}

#[test]
fn max_height_keeps_the_ratio() {
    let s = Style { max_height: Size::px(25), ..Style::default() };
    assert_eq!(img(s, NaturalSize::px(100, 50)), (0.0, 0.0, 50.0, 25.0));
}

#[test]
fn width_below_min_and_height_above_max() {
    // (w < min-width) and (h > max-height): (min-width, max-height).
    let s = Style { min_width: Size::px(200), max_height: Size::px(40), ..Style::default() };
    assert_eq!(img(s, NaturalSize::px(100, 50)), (0.0, 0.0, 200.0, 40.0));
}

#[test]
fn auto_margins_center_a_replaced_box() {
    assert_eq!(img(Style { margin: auto_inline(), ..Style::default() }, NaturalSize::px(100, 50)).0, 350.0);
}

#[test]
fn aspect_ratio_overrides_the_natural_ratio() {
    let s = Style { width: Size::px(80), aspect_ratio: AspectRatio::ratio(1.0), ..Style::default() };
    assert_eq!(img(s, NaturalSize::px(100, 50)).3, 80.0);
}

#[test]
fn ratio_only_fills_the_width() {
    // §10.3.2: a ratio and no natural size: the width from the block-level equation (800),
    // the height from the ratio (400).
    let n = NaturalSize { width: None, height: None, ratio: Some(2.0) };
    assert_eq!(img(Style::default(), n), (0.0, 0.0, 800.0, 400.0));
}

#[test]
fn percentage_width_of_replaced() {
    assert_eq!(img(Style { width: Size::percent(25.0), ..Style::default() }, NaturalSize::px(100, 50)), (0.0, 0.0, 200.0, 100.0));
}

#[test]
fn replaced_with_padding_and_border() {
    let s = Style { padding: pad(5), border_width: border(2), ..Style::default() };
    assert_eq!(img(s, NaturalSize::px(100, 50)), (0.0, 0.0, 114.0, 64.0));
}

#[test]
fn replaced_margins_do_not_collapse_through() {
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(10), margin: mv(0, 20), ..Style::default() });
    let i = t.add_replaced(t.root, Style { height: Size::px(0), margin: mv(30, 0), ..Style::default() }, NaturalSize::px(100, 50));
    let b = t.add(t.root, Style { height: Size::px(10), margin: mv(5, 0), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(i).1, 40.0);
    assert_eq!(l.r(b).1, 45.0);
}
