//! Flex cases found by laying out Phai Browser's WPT css-flexbox pages with phai-layout
//! (`PHAI_LAYOUT=flex`), each with Chrome 158's numbers from the test's expectations.

mod common;
use common::*;

fn flex(dir: FlexDirection) -> Style {
    Style { display_inner: DisplayInner::Flex, flex_direction: dir, ..Style::default() }
}

#[test]
fn a_stretched_items_aspect_ratio_gives_the_containers_max_content() {
    // aspect-ratio-intrinsic-size-003: an inline-flex 100 px tall with one empty item of
    // aspect-ratio 1/1: the item is stretched to 100 px, a definite cross size (§9.8, 3), so its
    // contribution is 100 px through the ratio, and the container is 100 px wide.
    let mut t = T::new(Style { height: Size::px(100), ..flex(FlexDirection::Row) });
    t.add(t.root, Style { aspect_ratio: AspectRatio::ratio(1.0), ..Style::default() });
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(100), px(100)));
}

#[test]
fn a_stretched_items_ratio_counts_its_margins_border_and_padding() {
    // aspect-ratio-intrinsic-size-008: margin 10, border 7, padding 3: the border box is
    // 100 - 20 = 80 tall, its content 60, so 60 wide through the ratio: 60 + 20 + 20 = 100.
    let mut t = T::new(Style { height: Size::px(100), ..flex(FlexDirection::Row) });
    t.add(t.root, Style { aspect_ratio: AspectRatio::ratio(1.0), margin: m4(10, 10, 10, 10), border_width: border(7), padding: pad(3), ..Style::default() });
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root).max_content, px(100));
}

#[test]
fn max_height_min_content_limits_a_column_item() {
    // flex-item-max-height-min-content: basis 200 in a 200 px column, max-height: min-content
    // with 100 px of content: the item is 100 px tall.
    let mut t = T::new(Style { width: Size::px(100), height: Size::px(200), ..flex(FlexDirection::Column) });
    let item = t.add(t.root, Style { max_height: Size::MinContent, flex_basis: FlexBasis::Size(Size::px(200)), ..Style::default() });
    t.add(item, Style { height: Size::px(100), ..Style::default() });
    assert_eq!(t.layout800().r(item).3, 100.0);
}

#[test]
fn min_width_min_content_holds_a_vertical_item_in_a_row() {
    // flex-item-min-width-min-content: a vertical-rl item in a row 0 px wide, basis 0, with a
    // child 100 px wide (its block size): min-width: min-content keeps it 100 px wide.
    let mut t = T::new(Style { width: Size::px(0), height: Size::px(100), ..flex(FlexDirection::Row) });
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let item = t.add(t.root, Style { writing_mode: vrl, min_width: Size::MinContent, flex_basis: FlexBasis::Size(Size::px(0)), ..Style::default() });
    t.add(item, Style { width: Size::px(100), ..Style::default() });
    assert_eq!(t.layout800().r(item).2, 100.0);
}

#[test]
fn a_natural_ratio_relates_the_content_box_even_in_border_box_sizing() {
    // image-as-flexitem-size-007: a 16 x 16 picture with padding 1 2 3 4 and border-box
    // sizing, not stretched: 22 x 20 (css-sizing-4 §5.1, the natural ratio is the content box's).
    let mut t = T::new(Style { width: Size::px(40), height: Size::px(40), align_items: SelfAlignment::new(SelfPosition::FlexStart), ..flex(FlexDirection::Row) });
    let img = t.tree.add_replaced(Style { padding: PhysicalSides::new(LengthPercentage::px(1), LengthPercentage::px(2), LengthPercentage::px(3), LengthPercentage::px(4)), box_sizing: BoxSizing::BorderBox, ..Style::default() }, NaturalSize::px(16, 16));
    t.tree.append_child(t.root, img);
    let r = t.layout800().r(img);
    assert_eq!((r.2, r.3), (22.0, 20.0));
}

#[test]
fn a_stretched_replaced_items_minimum_comes_through_its_ratio() {
    // flex-aspect-ratio-img-row-013: a 200 x 200 picture in a row 0 wide and 100 tall: its
    // transferred size suggestion is 100 (from the stretched 100), smaller than its content's
    // 200, so it is 100 x 100.
    let mut t = T::new(Style { width: Size::px(0), height: Size::px(100), ..flex(FlexDirection::Row) });
    let img = t.tree.add_replaced(Style::default(), NaturalSize::px(200, 200));
    t.tree.append_child(t.root, img);
    let r = t.layout800().r(img);
    assert_eq!((r.2, r.3), (100.0, 100.0));
}

#[test]
fn an_item_written_across_gives_its_block_size_to_the_containers_width() {
    // intrinsic-width-orthogonal-writing-mode: an inline-flex with a vertical item whose content
    // is 20 px wide (its own block axis): the container is 20 px wide (css-writing-modes-4 §7.3,
    // the item laid out to find its block size), not the item's padding and border alone.
    let mut t = T::new(flex(FlexDirection::Row));
    let vertical = WritingMode::new(BlockFlow::VerticalLr, Direction::Ltr);
    let item = t.add(t.root, Style { writing_mode: vertical, ..Style::default() });
    t.add(item, Style { writing_mode: vertical, width: Size::px(20), height: Size::px(50), ..Style::default() });
    t.tree.set_initial_containing_block(PhysicalSize::from_px(800, 600));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(20), px(20)));
}

#[test]
fn an_svg_with_only_a_ratio_takes_the_rows_width() {
    // svg-root-as-flex-item-002/003: an <svg viewBox="0 0 200 200"> (a ratio, no natural size)
    // in a 100 px row is 100 x 100, not its 300 px default object size; with a 50 px right
    // margin and flex: 1 0 auto in a 150 px row, 100 x 100 too; in a 50 px tall row, 50 x 50
    // (its stretched height through the ratio).
    let ratio_only = NaturalSize { width: None, height: None, ratio: Some(1.0) };
    let row = |width: i32| Style { width: Size::px(width), ..flex(FlexDirection::Row) };
    let mut t = T::new(row(100));
    let a = t.add_replaced(t.root, Style::default(), ratio_only);
    assert_eq!(t.layout800().r(a), (0.0, 0.0, 100.0, 100.0));
    let mut t = T::new(row(150));
    let b = t.add_replaced(t.root, Style { margin: m4(0, 50, 0, 0), flex_grow: 1.0, flex_shrink: 0.0, ..Style::default() }, ratio_only);
    assert_eq!(t.layout800().r(b), (0.0, 0.0, 100.0, 100.0));
    let mut t = T::new(Style { height: Size::px(50), ..row(400) });
    let c = t.add_replaced(t.root, Style::default(), ratio_only);
    assert_eq!(t.layout800().r(c).2, 50.0);
}

#[test]
fn an_svg_with_only_a_ratio_keeps_within_its_max_height() {
    // flex-aspect-ratio-img-row-015: an <svg viewBox="0 0 1 1" style="max-height: 100px"> in a
    // 200 px tall row aligned flex-start: 100 x 100 (CSS 2.2 §10.4), not the row's width.
    let ratio_only = NaturalSize { width: None, height: None, ratio: Some(1.0) };
    let mut t = T::new(Style { height: Size::px(200), align_items: SelfAlignment { position: SelfPosition::FlexStart, ..SelfAlignment::default() }, ..flex(FlexDirection::Row) });
    let a = t.add_replaced(t.root, Style { max_height: Size::px(100), ..Style::default() }, ratio_only);
    assert_eq!(t.layout800().r(a), (0.0, 0.0, 100.0, 100.0));
}

#[test]
fn a_percentage_height_with_a_ratio_gives_a_rows_content_width() {
    // flex-basis-014: in a row 50 px tall, an item `height: 100%; aspect-ratio: 2 / 1` makes the
    // row's max-content width 100 px (its percentage resolves against the definite cross size).
    let mut t = T::new(Style { height: Size::px(50), ..flex(FlexDirection::Row) });
    let _ar = t.add(t.root, Style { height: Size::percent(100.0), aspect_ratio: AspectRatio::ratio(2.0), ..Style::default() });
    let sizes = intrinsic_content_sizes(&t.tree, t.root);
    assert_eq!(sizes.max_content, px(100));
}

#[test]
fn a_stretch_height_with_a_ratio_gives_a_rows_content_width() {
    // flex-basis-013's idea: `height: stretch` fills the 50 px row even when aligned flex-start,
    // so a 2:1 ratio makes the row's max-content width 100 px.
    let mut t = T::new(Style { height: Size::px(50), ..flex(FlexDirection::Row) });
    let _ar = t.add(t.root, Style { height: Size::Stretch, align_self: SelfAlignment::new(SelfPosition::FlexStart), aspect_ratio: AspectRatio::ratio(2.0), ..Style::default() });
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root).max_content, px(100));
}

#[test]
fn an_item_written_across_with_a_ratio_takes_its_width_from_its_stretched_height() {
    // aspect-ratio-intrinsic-size-009: in an inline-flex 100 px tall, a vertical-rl item with
    // padding 10 px (as 3 + 7 of border), margins 10 px and aspect-ratio 1/1 is 80 x 80, and the
    // container 100 px wide.
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let mut t = T::new(Style { height: Size::px(100), ..flex(FlexDirection::Row) });
    let item = t.add(t.root, Style { writing_mode: vrl, padding: pad(10), margin: m4(10, 10, 10, 10), aspect_ratio: AspectRatio::ratio(1.0), ..Style::default() });
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root).max_content, px(100));
    let mut t2 = T::new(Style { width: Size::px(100), height: Size::px(100), ..flex(FlexDirection::Row) });
    let item2 = t2.add(t2.root, Style { writing_mode: vrl, padding: pad(10), margin: m4(10, 10, 10, 10), aspect_ratio: AspectRatio::ratio(1.0), ..Style::default() });
    let _ = item;
    assert_eq!(t2.layout800().r(item2), (10.0, 10.0, 80.0, 80.0));
}

#[test]
fn an_image_in_a_column_grows_from_its_natural_height_not_its_min_height() {
    // flex-aspect-ratio-img-column-012: a 1x1 image `min-height: 100px; flex: 1 0 auto` and a
    // `flex: 1 0 1px` box in a 100 x 200 column aligned flex-start: base sizes 1 and 1, 198 px
    // shared, the image 100 x 100.
    let mut t = T::new(Style { width: Size::px(100), height: Size::px(200), align_items: SelfAlignment::new(SelfPosition::FlexStart), ..flex(FlexDirection::Column) });
    let img = t.add_replaced(t.root, Style { min_height: Size::px(100), flex_grow: 1.0, flex_shrink: 0.0, ..Style::default() }, NaturalSize::px(1, 1));
    let _b = t.add(t.root, Style { flex_grow: 1.0, flex_shrink: 0.0, flex_basis: FlexBasis::Size(Size::px(1)), ..Style::default() });
    assert_eq!(t.layout800().r(img), (0.0, 0.0, 100.0, 100.0));
}

#[test]
fn an_image_with_a_percentage_width_adds_nothing_to_a_rows_min_content() {
    // flex-item-aspect-ratio-svg-use-symbol-001: an <svg style="width: 100%"> (300 x 150 by
    // default) in an inline-flex: min-content 0, max-content 300.
    let mut t = T::new(flex(FlexDirection::Row));
    let _svg = t.add_replaced(t.root, Style { width: Size::percent(100.0), height: Size::percent(100.0), ..Style::default() }, NaturalSize { width: None, height: None, ratio: None });
    let sizes = intrinsic_content_sizes(&t.tree, t.root);
    assert_eq!((sizes.min_content, sizes.max_content), (px(0), px(300)));
}

#[test]
fn an_svg_with_only_a_ratio_in_a_column_takes_the_columns_width() {
    // svg-root-as-flex-item-004: an <svg viewBox="0 0 200 200"> in a 100 px wide column aligned
    // flex-start is 100 x 100.
    let ratio_only = NaturalSize { width: None, height: None, ratio: Some(1.0) };
    let mut t = T::new(Style { width: Size::px(100), align_items: SelfAlignment::new(SelfPosition::FlexStart), ..flex(FlexDirection::Column) });
    let a = t.add_replaced(t.root, Style::default(), ratio_only);
    assert_eq!(t.layout800().r(a), (0.0, 0.0, 100.0, 100.0));
}
