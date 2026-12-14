//! Writing modes and direction: css-writing-modes-4 §6 (abstract-to-physical mapping), §7.3
//! (orthogonal flows), and block flow in vertical-rl, vertical-lr, sideways-lr and rtl.

mod common;
use common::*;

#[test]
fn vertical_rl_stacks_blocks_right_to_left() {
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(100), writing_mode: VRL, ..Style::default() });
    let b = t.add(t.root, Style { width: Size::px(100), writing_mode: VRL, ..Style::default() });
    let l = t.layout800();
    // The root's block size (its width) is its content, 200, flush with the right edge.
    assert_eq!(l.r(t.root), (600.0, 0.0, 200.0, 600.0));
    assert_eq!(l.r(a), (700.0, 0.0, 100.0, 600.0));
    assert_eq!(l.r(b), (600.0, 0.0, 100.0, 600.0));
}

#[test]
fn vertical_lr_stacks_blocks_left_to_right() {
    let mut t = T::new(Style { writing_mode: VLR, ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(100), writing_mode: VLR, ..Style::default() });
    let b = t.add(t.root, Style { width: Size::px(100), writing_mode: VLR, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 100.0, 600.0));
    assert_eq!(l.r(b), (100.0, 0.0, 100.0, 600.0));
}

#[test]
fn vertical_rl_rtl_starts_at_the_bottom() {
    let wm = WritingMode::new(BlockFlow::VerticalRl, Direction::Rtl);
    let mut t = T::new(Style { writing_mode: wm, ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(100), height: Size::px(200), writing_mode: wm, ..Style::default() });
    // Inline-start is the bottom; over-constrained: the box sits at the bottom.
    assert_eq!(t.layout800().r(a), (700.0, 400.0, 100.0, 200.0));
}

#[test]
fn vertical_rl_collapses_horizontal_margins() {
    // In vertical-rl the block axis is horizontal: margin-left of the first (block-end) and
    // margin-right of the second (block-start) collapse: max(20, 30).
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(100), margin: m4(0, 0, 0, 20), writing_mode: VRL, ..Style::default() });
    let b = t.add(t.root, Style { width: Size::px(100), margin: m4(0, 30, 0, 0), writing_mode: VRL, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(t.root).2, 230.0);
    assert_eq!(l.r(a).0, 700.0);
    assert_eq!(l.r(b).0, 570.0);
}

#[test]
fn vertical_rl_auto_margins_center_vertically() {
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let a = t.add(
        t.root,
        Style {
            width: Size::px(100),
            height: Size::px(200),
            margin: PhysicalSides::new(Margin::Auto, Margin::px(0), Margin::Auto, Margin::px(0)),
            writing_mode: VRL,
            ..Style::default()
        },
    );
    assert_eq!(t.layout800().r(a).1, 200.0);
}

#[test]
fn vertical_percentages() {
    // In vertical-rl a percentage height is of the containing block's inline size (600),
    // a percentage width of its block size when definite.
    let mut t = T::new(Style { writing_mode: VRL, width: Size::px(400), ..Style::default() });
    let a = t.add(t.root, Style { height: Size::percent(50.0), width: Size::percent(50.0), writing_mode: VRL, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (600.0, 0.0, 200.0, 300.0));
}

#[test]
fn vertical_percentage_padding_uses_the_inline_size() {
    // css-writing-modes-4 §7.2: percentages of padding are of the inline size (600 here).
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let a = t.add(t.root, Style { padding: PhysicalSides::all(LengthPercentage::percent(10.0)), writing_mode: VRL, ..Style::default() });
    assert_eq!(t.layout800().r(a), (680.0, 0.0, 120.0, 600.0));
}

#[test]
fn sideways_lr_inline_goes_up() {
    let wm = WritingMode::new(BlockFlow::SidewaysLr, Direction::Ltr);
    let mut t = T::new(Style { writing_mode: wm, ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(100), height: Size::px(200), writing_mode: wm, ..Style::default() });
    let b = t.add(t.root, Style { width: Size::px(50), height: Size::px(200), writing_mode: wm, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 400.0, 100.0, 200.0));
    assert_eq!(l.r(b), (100.0, 400.0, 50.0, 200.0));
}

#[test]
fn rtl_block_sits_at_the_right() {
    let mut t = T::new(Style { writing_mode: RTL, ..Style::default() });
    let a = t.add(t.root, Style { width: Size::px(200), height: Size::px(10), writing_mode: RTL, ..Style::default() });
    let b = t.add(a, Style { width: Size::px(50), height: Size::px(10), writing_mode: RTL, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (600.0, 0.0, 200.0, 10.0));
    assert_eq!(l.r(b), (750.0, 0.0, 50.0, 10.0));
}

#[test]
fn rtl_box_lays_its_children_out_from_its_right() {
    // An rtl box in an ltr parent: the box sits at the left (the parent's direction), its own
    // children start at its right.
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::px(300), writing_mode: RTL, padding: PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::px(10), LengthPercentage::ZERO, LengthPercentage::ZERO), ..Style::default() });
    let b = t.add(a, Style { width: Size::px(100), height: Size::px(10), writing_mode: RTL, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(a), (0.0, 0.0, 310.0, 10.0));
    assert_eq!(l.r(b).0, 200.0);
}

#[test]
fn orthogonal_child_shrinks_to_fit_its_text() {
    // A vertical-rl box in a horizontal page (§7.3): its inline size (height) is fit-content in
    // the initial containing block's height, 600: text of 300 gives 300; its width is its
    // content, the line's 20.
    let mut t = T::root();
    let v = t.add(t.root, Style { writing_mode: VRL, ..Style::default() });
    t.add_text(v, text(100, 300, 20));
    let after = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(v), (0.0, 0.0, 20.0, 300.0));
    assert_eq!(l.r(after).1, 300.0);
}

#[test]
fn orthogonal_child_text_runs_top_down_from_the_right() {
    let mut t = T::root();
    let v = t.add(t.root, Style { writing_mode: VRL, width: Size::px(100), ..Style::default() });
    let line = t.add_text(v, text(100, 300, 20));
    let l = t.layout800();
    // The first line sits at the right edge of the 100px wide box.
    assert_eq!(l.r(line), (80.0, 0.0, 20.0, 300.0));
}

#[test]
fn orthogonal_child_centers_with_auto_margins() {
    let mut t = T::root();
    let v = t.add(t.root, Style { writing_mode: VRL, width: Size::px(100), margin: auto_inline(), ..Style::default() });
    t.add_text(v, text(100, 300, 20));
    assert_eq!(t.layout800().r(v).0, 350.0);
}

#[test]
fn orthogonal_child_in_definite_height_uses_it() {
    let mut t = T::new(Style { height: Size::px(200), ..Style::default() });
    let v = t.add(t.root, Style { writing_mode: VRL, ..Style::default() });
    t.add_text(v, text(100, 300, 20));
    assert_eq!(t.layout800().r(v).3, 200.0);
}

#[test]
fn horizontal_child_in_vertical_parent() {
    // A horizontal-tb box in vertical-rl: its width (inline) is fit-content in the
    // initial containing block's width (800); its height is its content.
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let h = t.add(t.root, Style::default());
    t.add_text(h, text(50, 150, 30));
    let l = t.layout800();
    assert_eq!(l.r(h), (650.0, 0.0, 150.0, 30.0));
}

#[test]
fn vertical_lr_inside_vertical_rl_makes_a_bfc() {
    // Different writing-mode: a new formatting context, so the child's margin stays inside.
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let p = t.add(t.root, Style { writing_mode: VLR, ..Style::default() });
    let c = t.add(p, Style { width: Size::px(50), margin: m4(0, 0, 0, 10), writing_mode: VLR, ..Style::default() });
    let l = t.layout800();
    assert_eq!(l.r(p), (740.0, 0.0, 60.0, 600.0));
    assert_eq!(l.r(c).0, 750.0);
}
