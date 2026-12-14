//! The pieces on their own: app units, writing-mode mappings, rectangles, margins, intrinsic
//! sizes.

mod common;
use common::*;

#[test]
fn app_units_are_sixtieths_of_a_px() {
    assert_eq!(Au::from_px(1), Au(60));
    assert_eq!(Au::from_f32_px(0.5), Au(30));
    assert_eq!(Au::from_f32_px(1.0 / 120.0), Au(1)); // 0.5 au rounds away from zero
    assert_eq!(Au::from_f32_px(f32::NAN), Au(0));
    assert_eq!(Au(90).to_f32_px(), 1.5);
    assert_eq!(px(100).scale_by(0.333), Au(1998));
}

#[test]
fn app_unit_arithmetic_saturates() {
    assert_eq!(Au::MAX + px(1), Au::MAX);
    assert_eq!(Au::MIN - px(1), Au::MIN);
    assert_eq!(-Au::MIN, Au::MAX);
    assert_eq!(Au(7) / 2, Au(3));
    assert_eq!(Au(-7) / 2, Au(-3));
    assert_eq!([px(1), px(2)].into_iter().sum::<Au>(), px(3));
}

#[test]
fn physical_sides_of_each_writing_mode() {
    use LogicalSide::*;
    use PhysicalSide::*;
    // css-writing-modes-4 §6.4: (block-start, block-end, inline-start, inline-end).
    let cases = [
        (BlockFlow::HorizontalTb, Direction::Ltr, [Top, Bottom, Left, Right]),
        (BlockFlow::HorizontalTb, Direction::Rtl, [Top, Bottom, Right, Left]),
        (BlockFlow::VerticalRl, Direction::Ltr, [Right, Left, Top, Bottom]),
        (BlockFlow::VerticalRl, Direction::Rtl, [Right, Left, Bottom, Top]),
        (BlockFlow::VerticalLr, Direction::Ltr, [Left, Right, Top, Bottom]),
        (BlockFlow::VerticalLr, Direction::Rtl, [Left, Right, Bottom, Top]),
        (BlockFlow::SidewaysRl, Direction::Ltr, [Right, Left, Top, Bottom]),
        (BlockFlow::SidewaysRl, Direction::Rtl, [Right, Left, Bottom, Top]),
        (BlockFlow::SidewaysLr, Direction::Ltr, [Left, Right, Bottom, Top]),
        (BlockFlow::SidewaysLr, Direction::Rtl, [Left, Right, Top, Bottom]),
    ];
    for (bf, dir, want) in cases {
        let wm = WritingMode::new(bf, dir);
        let got = [wm.physical_side(BlockStart), wm.physical_side(BlockEnd), wm.physical_side(InlineStart), wm.physical_side(InlineEnd)];
        assert_eq!(got, want, "{bf:?} {dir:?}");
    }
}

#[test]
fn logical_sides_round_trip() {
    let s = LogicalSides::new(px(1), px(2), px(3), px(4));
    for bf in [BlockFlow::HorizontalTb, BlockFlow::VerticalRl, BlockFlow::VerticalLr, BlockFlow::SidewaysRl, BlockFlow::SidewaysLr] {
        for dir in [Direction::Ltr, Direction::Rtl] {
            let wm = WritingMode::new(bf, dir);
            assert_eq!(LogicalSides::from_physical(&s.to_physical(wm), wm), s);
        }
    }
    // ltr to rtl swaps the inline sides.
    let r = s.convert(WritingMode::HORIZONTAL_TB, RTL);
    assert_eq!((r.inline_start, r.inline_end), (px(2), px(1)));
}

#[test]
fn logical_rect_to_physical() {
    let c = PhysicalSize::from_px(800, 600);
    let r = LogicalRect::new(LogicalVec::new(px(10), px(20)), LogicalSize::new(px(100), px(50)));
    let p = |wm| to_px(r.to_physical(wm, c));
    assert_eq!(p(WritingMode::HORIZONTAL_TB), (10.0, 20.0, 100.0, 50.0));
    assert_eq!(p(RTL), (690.0, 20.0, 100.0, 50.0));
    assert_eq!(p(VRL), (730.0, 10.0, 50.0, 100.0));
    assert_eq!(p(VLR), (20.0, 10.0, 50.0, 100.0));
    assert_eq!(p(WritingMode::new(BlockFlow::VerticalRl, Direction::Rtl)), (730.0, 490.0, 50.0, 100.0));
    assert_eq!(p(WritingMode::new(BlockFlow::SidewaysLr, Direction::Ltr)), (20.0, 490.0, 50.0, 100.0));
}

#[test]
fn logical_rect_round_trip() {
    let c = PhysicalSize::from_px(800, 600);
    let r = LogicalRect::new(LogicalVec::new(px(13), px(-7)), LogicalSize::new(px(101), px(55)));
    for bf in [BlockFlow::HorizontalTb, BlockFlow::VerticalRl, BlockFlow::VerticalLr, BlockFlow::SidewaysRl, BlockFlow::SidewaysLr] {
        for dir in [Direction::Ltr, Direction::Rtl] {
            let wm = WritingMode::new(bf, dir);
            assert_eq!(LogicalRect::from_physical(r.to_physical(wm, c), wm, c), r, "{wm:?}");
        }
    }
}

#[test]
fn logical_size_convert_swaps_only_when_orthogonal() {
    let s = LogicalSize::new(px(1), px(2));
    assert_eq!(s.convert(VRL, VLR), s);
    assert_eq!(s.convert(WritingMode::HORIZONTAL_TB, VRL), LogicalSize::new(px(2), px(1)));
    assert_eq!(s.to_physical(VRL), PhysicalSize::new(px(2), px(1)));
}

#[test]
fn collapsed_margin_arithmetic() {
    let m = |v| CollapsedMargin::new(px(v));
    assert_eq!(m(20).adjoin(m(30)).resolve(), px(30));
    assert_eq!(m(20).adjoin(m(-5)).resolve(), px(15));
    assert_eq!(m(-20).adjoin(m(-5)).resolve(), px(-20));
    assert_eq!(m(10).adjoin(m(-3)).adjoin(m(7)).adjoin(m(-8)).resolve(), px(2));
    assert_eq!(CollapsedMargin::ZERO.resolve(), Au::ZERO);
}

#[test]
fn inline_margin_equation() {
    // CSS 2.2 §10.3.3, all four cases.
    assert_eq!(solve_inline_margins(px(800), px(200), None, None), (px(300), px(300)));
    assert_eq!(solve_inline_margins(px(800), px(200), None, Some(px(100))), (px(500), px(100)));
    assert_eq!(solve_inline_margins(px(800), px(200), Some(px(100)), None), (px(100), px(500)));
    assert_eq!(solve_inline_margins(px(800), px(200), Some(px(10)), Some(px(10))), (px(10), px(590)));
    // Too wide: auto margins are zero, the end gives way.
    assert_eq!(solve_inline_margins(px(100), px(200), None, None), (px(0), px(-100)));
    // An odd remainder: the start gets the smaller half.
    assert_eq!(solve_inline_margins(Au(101), Au(0), None, None), (Au(50), Au(51)));
}

#[test]
fn shrink_to_fit_formula() {
    let s = IntrinsicSizes::new(px(100), px(300));
    assert_eq!(s.shrink_to_fit(px(500)), px(300));
    assert_eq!(s.shrink_to_fit(px(200)), px(200));
    assert_eq!(s.shrink_to_fit(px(50)), px(100));
}

#[test]
fn intrinsic_sizes_of_a_container() {
    // The largest contribution: margins, border and padding count (css-sizing-3 §5.2).
    let mut t = T::root();
    let a = t.add(t.root, Style { margin: m4(0, 5, 0, 7), padding: pad(3), border_width: border(1), ..Style::default() });
    t.add_text(a, text(40, 90, 10));
    t.add_text(t.root, text(60, 70, 10));
    let s = intrinsic_content_sizes(&t.tree, t.root);
    // a: 40/90 + 6 + 2 + 12 = 60/110; the text 60/70.
    assert_eq!(s, IntrinsicSizes::new(px(60), px(110)));
}

#[test]
fn percentage_padding_contributes_zero() {
    let mut t = T::root();
    let a = t.add(t.root, Style { padding: PhysicalSides::all(LengthPercentage::percent(10.0)), margin: PhysicalSides::all(Margin::percent(10.0)), ..Style::default() });
    t.add_text(a, text(40, 90, 10));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(40), px(90)));
}

#[test]
fn fixed_width_contributes_itself() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(150), ..Style::default() });
    t.add_text(a, text(400, 900, 10));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(150), px(150)));
}

#[test]
fn max_width_clamps_the_contribution() {
    let mut t = T::root();
    let a = t.add(t.root, Style { max_width: Size::px(200), ..Style::default() });
    t.add_text(a, text(100, 900, 10));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(100), px(200)));
}

#[test]
fn percentage_width_contributes_as_auto() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::percent(50.0), ..Style::default() });
    t.add_text(a, text(100, 300, 10));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(100), px(300)));
}

#[test]
fn percentage_sized_replaced_contributes_zero_min_content() {
    // css-sizing-3 §5.2.2: compressible replaced elements.
    let mut t = T::root();
    t.add_replaced(t.root, Style { width: Size::percent(50.0), ..Style::default() }, NaturalSize::px(200, 100));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(0), px(200)));
}

#[test]
fn replaced_contribution_carries_height_through_the_ratio() {
    let mut t = T::root();
    t.add_replaced(t.root, Style { height: Size::px(50), ..Style::default() }, NaturalSize::px(200, 100));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(100), px(100)));
}

#[test]
fn positioned_boxes_do_not_contribute() {
    let mut t = T::root();
    let a = t.add(t.root, Style { position: Position::Absolute, ..Style::default() });
    t.add_text(a, text(400, 900, 10));
    t.add_text(t.root, text(10, 20, 10));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(10), px(20)));
}

#[test]
fn min_content_keyword_contribution() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::MinContent, ..Style::default() });
    t.add_text(a, text(100, 300, 10));
    assert_eq!(intrinsic_content_sizes(&t.tree, t.root), IntrinsicSizes::new(px(100), px(100)));
}

#[test]
fn constraint_space_equality_is_the_cache_key() {
    let icb = PhysicalSize::from_px(800, 600);
    let a = ConstraintSpace::new(WritingMode::HORIZONTAL_TB, px(800), None, icb);
    let mut b = a;
    assert_eq!(a, b);
    b.percentage_block = Some(px(1));
    assert_ne!(a, b);
}

#[test]
fn layout_in_a_given_space_for_the_bridge() {
    // The bridge lays out one box in a space it builds: a 300px wide containing block.
    let mut t = T::root();
    let a = t.add(t.root, Style { margin: m4(0, 10, 0, 10), ..Style::default() });
    t.add(a, Style { height: Size::px(25), margin: mv(5, 0), ..Style::default() });
    let space = ConstraintSpace::new(WritingMode::HORIZONTAL_TB, px(300), None, PhysicalSize::from_px(800, 600));
    let r = layout_block_level(&t.tree, a, &space);
    assert_eq!(r.fragment.size, LogicalSize::new(px(280), px(25)));
    assert_eq!(r.start_margin.resolve(), px(5));
    assert_eq!((r.margin.inline_start, r.margin.inline_end), (px(10), px(10)));
}
