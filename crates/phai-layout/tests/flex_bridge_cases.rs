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
