//! Heights: CSS 2.2 §10.5 (percentages), §10.6.3 (auto heights of block containers), §10.7
//! (min and max), css-sizing-3/4 (keywords in the block axis, aspect-ratio), display none and
//! contents, and the hooks for floats and positioned boxes.

mod common;
use common::*;

#[test]
fn auto_height_is_the_sum_of_children() {
    let mut t = T::root();
    let a = t.add(t.root, Style::default());
    t.add(a, Style { height: Size::px(30), ..Style::default() });
    t.add(a, Style { height: Size::px(70), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a).3, 100.0);
    assert_eq!(l.r(t.root).3, 100.0);
}

#[test]
fn fixed_height() {
    let mut t = T::root();
    let a = t.add(t.root, Style { height: Size::px(100), ..Style::default() });
    t.add(a, Style { height: Size::px(300), ..Style::default() });
    // The child overflows; the box keeps its height.
    assert_eq!(t.layout800().r(a).3, 100.0);
}

#[test]
fn percentage_height_in_auto_height_parent_is_auto() {
    // §10.5: the containing block's height depends on content: the percentage computes to auto.
    let mut t = T::root();
    let a = t.add(t.root, Style::default());
    let b = t.add(a, Style { height: Size::percent(50.0), ..Style::default() });
    t.add(b, Style { height: Size::px(40), ..Style::default() });
    assert_eq!(t.layout800().r(b).3, 40.0);
}

#[test]
fn percentage_height_in_fixed_height_parent() {
    let mut t = T::root();
    let a = t.add(t.root, Style { height: Size::px(200), ..Style::default() });
    let b = t.add(a, Style { height: Size::percent(50.0), ..Style::default() });
    assert_eq!(t.layout800().r(b).3, 100.0);
}

#[test]
fn root_percentage_height_resolves_against_the_viewport() {
    // §10.1: the initial containing block has the viewport's size.
    let t = T::new(Style { height: Size::percent(100.0), ..Style::default() });
    assert_eq!(t.layout800().r(t.root), (0.0, 0.0, 800.0, 600.0));
}

#[test]
fn percentage_chain_through_definite_heights() {
    let mut t = T::new(Style { height: Size::percent(100.0), ..Style::default() });
    let a = t.add(t.root, Style { height: Size::percent(50.0), ..Style::default() });
    let b = t.add(a, Style { height: Size::percent(50.0), ..Style::default() });
    assert_eq!(t.layout800().r(b).3, 150.0);
}

#[test]
fn min_height_raises() {
    let mut t = T::root();
    let a = t.add(t.root, Style { min_height: Size::px(100), ..Style::default() });
    t.add(a, Style { height: Size::px(50), ..Style::default() });
    assert_eq!(t.layout800().r(a).3, 100.0);
}

#[test]
fn max_height_caps() {
    let mut t = T::root();
    let a = t.add(t.root, Style { max_height: Size::px(30), ..Style::default() });
    t.add(a, Style { height: Size::px(50), ..Style::default() });
    assert_eq!(t.layout800().r(a).3, 30.0);
}

#[test]
fn min_height_wins_over_max_height() {
    let mut t = T::root();
    let a = t.add(t.root, Style { min_height: Size::px(60), max_height: Size::px(30), ..Style::default() });
    assert_eq!(t.layout800().r(a).3, 60.0);
}

#[test]
fn border_box_height() {
    let mut t = T::root();
    let a = t.add(t.root, Style { height: Size::px(100), padding: pad(10), box_sizing: BoxSizing::BorderBox, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a).3, 100.0);
    assert_eq!(l.content(a).3, 80.0);
}

#[test]
fn stretch_height_in_definite_parent() {
    let mut t = T::root();
    let a = t.add(t.root, Style { height: Size::px(300), ..Style::default() });
    let b = t.add(a, Style { height: Size::Stretch, margin: mv(10, 10), ..Style::default() });
    // css-sizing-3 "Stretch-fit Sizing": the parent has no border or padding and is not an
    // independent formatting context, so both margins count as zero: 300 (Chrome 158: 300;
    // docs/chrome-check.md cause 1).
    assert_eq!(t.layout800().r(b), (0.0, 10.0, 800.0, 300.0));
}

#[test]
fn stretch_height_keeps_a_margin_the_parents_padding_separates() {
    // Padding on the block-start side only: that margin counts, the block-end one does not:
    // 300 - 10 = 290.
    let mut t = T::root();
    let a = t.add(
        t.root,
        Style {
            height: Size::px(300),
            padding: PhysicalSides::new(LengthPercentage::px(5), LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO),
            ..Style::default()
        },
    );
    let b = t.add(a, Style { height: Size::Stretch, margin: mv(10, 10), ..Style::default() });
    assert_eq!(t.layout800().r(b), (0.0, 15.0, 800.0, 290.0));
}

#[test]
fn stretch_height_in_an_independent_formatting_context_keeps_both_margins() {
    // A flow-root parent: its children's margins never collapse with it: 300 - 10 - 10.
    let mut t = T::root();
    let a = t.add(t.root, Style { height: Size::px(300), display_inner: DisplayInner::FlowRoot, ..Style::default() });
    let b = t.add(a, Style { height: Size::Stretch, margin: mv(10, 10), ..Style::default() });
    assert_eq!(t.layout800().r(b), (0.0, 10.0, 800.0, 280.0));
}

#[test]
fn stretch_height_in_indefinite_parent_is_auto() {
    let mut t = T::root();
    let a = t.add(t.root, Style::default());
    let b = t.add(a, Style { height: Size::Stretch, ..Style::default() });
    t.add(b, Style { height: Size::px(25), ..Style::default() });
    assert_eq!(t.layout800().r(b).3, 25.0);
}

#[test]
fn content_keywords_in_the_block_axis_are_auto() {
    // css-sizing-3 §3.1: min-content / max-content / fit-content block sizes are the content's.
    for kw in [Size::MinContent, Size::MaxContent, Size::FitContent(None)] {
        let mut t = T::root();
        let a = t.add(t.root, Style { height: kw, ..Style::default() });
        t.add(a, Style { height: Size::px(42), ..Style::default() });
        assert_eq!(t.layout800().r(a).3, 42.0, "{kw:?}");
    }
}

#[test]
fn percentage_min_height_in_indefinite_parent_is_zero() {
    // §10.7: a percentage min-height with no definite base is treated as 0.
    let mut t = T::root();
    let a = t.add(t.root, Style::default());
    let b = t.add(a, Style { min_height: Size::percent(50.0), ..Style::default() });
    t.add(b, Style { height: Size::px(10), ..Style::default() });
    assert_eq!(t.layout800().r(b).3, 10.0);
}

#[test]
fn display_none_takes_no_space() {
    let mut t = T::root();
    let a = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let hidden = t.add(t.root, Style { height: Size::px(500), display_box: DisplayBox::None, ..Style::default() });
    let inner = t.add(hidden, Style { height: Size::px(5), ..Style::default() });
    let b = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert!(!l.has(hidden) && !l.has(inner));
    assert_eq!(l.r(a).1, 0.0);
    assert_eq!(l.r(b).1, 10.0);
}

#[test]
fn display_contents_children_take_its_place() {
    // css-display-3 §2.5: the element's children are laid out as children of its parent.
    let mut t = T::root();
    let c = t.add(t.root, Style { display_box: DisplayBox::Contents, padding: pad(50), ..Style::default() });
    let c2 = t.add(c, Style { display_box: DisplayBox::Contents, ..Style::default() });
    let a = t.add(c2, Style { height: Size::px(10), ..Style::default() });
    let b = t.add(c, Style { height: Size::px(20), ..Style::default() });
    let l = t.layout800();
    assert!(!l.has(c) && !l.has(c2));
    assert_eq!(l.r(a), (0.0, 0.0, 800.0, 10.0));
    assert_eq!(l.r(b), (0.0, 10.0, 800.0, 20.0));
    assert_eq!(l.r(t.root).3, 30.0);
}

#[test]
fn absolute_box_takes_no_space_and_sits_at_its_static_position() {
    let mut t = T::root();
    t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let abs = t.add(t.root, Style { position: Position::Absolute, ..Style::default() });
    t.add_text(abs, text(50, 90, 18));
    let b = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    // Shrink-to-fit: 90 wide (§10.3.7), at y 10 where b also starts.
    assert_eq!(l.r(abs), (0.0, 10.0, 90.0, 18.0));
    assert_eq!(l.r(b).1, 10.0);
    assert!(!l.child_of(t.root, abs).in_flow);
}

#[test]
fn float_right_sits_at_the_inline_end() {
    let mut t = T::root();
    let f = t.add(t.root, Style { float: Float::Right, width: Size::px(100), height: Size::px(20), ..Style::default() });
    let b = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(f), (700.0, 0.0, 100.0, 20.0));
    assert_eq!(l.r(b).1, 0.0);
}

#[test]
fn aspect_ratio_gives_the_height() {
    // css-sizing-4 §5.1: width 200, ratio 2/1: height 100.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(200), aspect_ratio: AspectRatio::ratio(2.0), ..Style::default() });
    assert_eq!(t.layout800().r(a).3, 100.0);
}

#[test]
fn aspect_ratio_grows_with_content() {
    // Ratio 4: 800 wide gives 200; content of 300 is taller and min-height auto lets it grow.
    let mut t = T::root();
    let a = t.add(t.root, Style { aspect_ratio: AspectRatio::ratio(4.0), ..Style::default() });
    t.add(a, Style { height: Size::px(100), ..Style::default() });
    assert_eq!(t.layout800().r(a).3, 200.0);
    t.add(a, Style { height: Size::px(200), ..Style::default() });
    assert_eq!(t.layout800().r(a).3, 300.0);
}

#[test]
fn aspect_ratio_of_a_scroll_container_does_not_grow() {
    let mut t = T::root();
    let a = t.add(t.root, Style { aspect_ratio: AspectRatio::ratio(4.0), overflow_y: Overflow::Auto, overflow_x: Overflow::Auto, ..Style::default() });
    t.add(a, Style { height: Size::px(300), ..Style::default() });
    assert_eq!(t.layout800().r(a).3, 200.0);
}

#[test]
fn aspect_ratio_with_border_box() {
    // box-sizing: border-box: the ratio is of the border box: 200 wide, 100 tall.
    let mut t = T::root();
    let a = t.add(
        t.root,
        Style { width: Size::px(200), padding: pad(10), box_sizing: BoxSizing::BorderBox, aspect_ratio: AspectRatio::ratio(2.0), ..Style::default() },
    );
    assert_eq!(t.layout800().r(a), (0.0, 0.0, 200.0, 100.0));
    // content-box: the content box 200 x 100, the border box 220 x 120.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(200), padding: pad(10), aspect_ratio: AspectRatio::ratio(2.0), ..Style::default() });
    assert_eq!(t.layout800().r(a), (0.0, 0.0, 220.0, 120.0));
}

#[test]
fn baselines_come_from_the_first_and_last_lines() {
    let mut t = T::root();
    let a = t.add(t.root, Style { padding: pad(5), ..Style::default() });
    t.add(a, Style { height: Size::px(10), ..Style::default() });
    t.add_text(a, text(10, 10, 20)); // baseline 16 from its top
    t.add_text(a, text(10, 10, 20));
    let l = t.layout800();
    let f = &l.child_of(t.root, a).fragment;
    // first line top at 5 + 10 = 15, baseline 31; last line top 35, baseline 51.
    assert_eq!(f.first_baseline, Some(px(31)));
    assert_eq!(f.last_baseline, Some(px(51)));
}
