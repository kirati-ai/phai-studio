//! Absolutely positioned boxes with both insets auto, aligned against their static-position
//! rectangle (css-position-3 §4.1): in block flow it spans the block container's content box
//! in the inline axis and is zero-thick at the static position in the block axis. The numbers
//! are those of WPT css/css-align/abspos/align-self-static-position-001 and -002.

mod common;
use common::*;

fn sa(position: SelfPosition) -> SelfAlignment {
    SelfAlignment::new(position)
}

/// The WPT layout: a relatively positioned 100 x 100 box with a 1 px border, holding a block
/// 75 x 50 with a 5 px border (its content box at 5..80, 5..55 of the containing block's
/// padding box), holding the positioned 50 x 50 box. Returns (the positioned box, the
/// containing block's padding-box origin).
fn setup(t: &mut T, block_wm: WritingMode, abs: Style) -> NodeId {
    let c = t.add(t.root, Style { position: Position::Relative, border_width: border(1), width: Size::px(100), height: Size::px(100), ..Style::default() });
    let (w, h) = if block_wm.is_horizontal() { (75, 50) } else { (50, 75) };
    let b = t.add(c, Style { writing_mode: block_wm, border_width: border(5), width: Size::px(w), height: Size::px(h), ..Style::default() });
    t.add(b, Style { position: Position::Absolute, width: Size::px(50), height: Size::px(50), ..abs })
}

fn aligned(js: SelfPosition, als: SelfPosition) -> Style {
    Style { justify_self: sa(js), align_self: sa(als), ..Style::default() }
}

/// The box's place from the containing block's padding box (the WPT refs' left and top).
fn at(t: &T, x: NodeId) -> (f64, f64) {
    let r = t.layout800().r(x);
    (r.0 - 1.0, r.1 - 1.0)
}

#[test]
fn start_is_the_static_position() {
    let mut t = T::root();
    let x = setup(&mut t, WritingMode::HORIZONTAL_TB, aligned(SelfPosition::Start, SelfPosition::Start));
    assert_eq!(at(&t, x), (5.0, 5.0));
}

#[test]
fn end_aligns_to_the_end_of_the_rectangle_and_may_overflow() {
    let mut t = T::root();
    let x = setup(&mut t, WritingMode::HORIZONTAL_TB, aligned(SelfPosition::End, SelfPosition::End));
    // Inline: the end inset is 100 - 80, so the box ends at 80. Block: the rectangle is
    // zero-thick at 5, so the box ends there, above the containing block (WPT: top -45).
    assert_eq!(at(&t, x), (30.0, -45.0));
}

#[test]
fn center_centres_on_the_rectangle() {
    let mut t = T::root();
    let x = setup(&mut t, WritingMode::HORIZONTAL_TB, aligned(SelfPosition::Center, SelfPosition::Center));
    // Inline: the centre 42.5, half distance 42.5: insets 0 and 15, centred in 85.
    // Block: the centre 5, half 5: insets 0 and 90, centred in 10.
    assert_eq!(at(&t, x), (17.5, -20.0));
}

#[test]
fn an_axis_with_insets_aligns_in_the_containing_block() {
    let mut t = T::root();
    let both_b = Style { inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::px(0), Inset::Auto), ..aligned(SelfPosition::End, SelfPosition::End) };
    let x = setup(&mut t, WritingMode::HORIZONTAL_TB, both_b);
    let mut t2 = T::root();
    let both_i = Style { inset: PhysicalSides::new(Inset::Auto, Inset::px(0), Inset::Auto, Inset::px(0)), ..aligned(SelfPosition::Center, SelfPosition::Center) };
    let y = setup(&mut t2, WritingMode::HORIZONTAL_TB, both_i);
    assert_eq!(at(&t, x), (30.0, 50.0));
    assert_eq!(at(&t2, y), (25.0, -20.0));
}

#[test]
fn safe_keeps_the_box_from_overflowing_its_inset_modified_containing_block() {
    let mut t = T::root();
    let safe_end = SelfAlignment { position: SelfPosition::End, safety: AlignSafety::Safe };
    let x = setup(&mut t, WritingMode::HORIZONTAL_TB, Style { justify_self: safe_end, align_self: safe_end, ..Style::default() });
    // Inline: 50 fits in 80, the end as before. Block: 50 does not fit in 5: start.
    assert_eq!(at(&t, x), (30.0, 0.0));
}

#[test]
fn normal_keeps_the_css2_static_position() {
    let mut t = T::root();
    let x = setup(&mut t, WritingMode::HORIZONTAL_TB, aligned(SelfPosition::Normal, SelfPosition::Normal));
    assert_eq!(at(&t, x), (5.0, 5.0));
}

#[test]
fn in_a_right_to_left_block_the_rectangle_is_the_same() {
    let mut t = T::root();
    let x = setup(&mut t, RTL, aligned(SelfPosition::Start, SelfPosition::Center));
    let mut t2 = T::root();
    let y = setup(&mut t2, RTL, aligned(SelfPosition::Normal, SelfPosition::Normal));
    // `start` is the containing block's start (left); `normal` keeps CSS 2.2's right edge at
    // the static position (80).
    assert_eq!(at(&t, x), (5.0, -20.0));
    assert_eq!(at(&t2, y), (30.0, 5.0));
}

#[test]
fn a_vertical_block_puts_the_rectangle_across() {
    let mut t = T::root();
    let x = setup(&mut t, VLR, aligned(SelfPosition::End, SelfPosition::End));
    // The vertical-lr block's content box spans 5..80 down (its inline axis): `align-self:
    // end` ends the box at 80; across, the rectangle is zero-thick at 5: it ends there.
    assert_eq!(at(&t, x), (-45.0, 30.0));
}

#[test]
fn an_inline_level_box_is_not_aligned() {
    // WPT align-self-static-position-005: an inline-level positioned box among text stays at
    // its static position, whatever its alignment.
    let place = |js: SelfPosition| {
        let mut t = T::root();
        let c = t.add(t.root, Style { position: Position::Relative, width: Size::px(200), ..Style::default() });
        let r = t.tree.add_text_run(Style { display_outer: DisplayOuter::Inline, ..Style::default() }, "hello ");
        t.tree.append_child(c, r);
        let st = Style { display_outer: DisplayOuter::Inline, position: Position::Absolute, width: Size::px(10), height: Size::px(10), ..aligned(js, js) };
        let x = t.add(c, st);
        t.layout800().r(x)
    };
    let normal = place(SelfPosition::Normal);
    assert!(normal.0 > 0.0, "after the text: {normal:?}");
    assert_eq!(place(SelfPosition::End), normal);
    assert_eq!(place(SelfPosition::Center), normal);
}

#[test]
fn a_flex_parent_places_it_itself() {
    // Block flow wrote a rectangle; the parent then became a flex container: flex's static
    // position (aligned there) is used alone.
    let mut t = T::root();
    let x = setup(&mut t, WritingMode::HORIZONTAL_TB, aligned(SelfPosition::End, SelfPosition::End));
    let before = at(&t, x);
    let b = t.tree.parent(x).unwrap();
    let mut s = t.tree.style(b).clone();
    s.display_inner = DisplayInner::Flex;
    t.tree.set_style(b, s);
    let after = at(&t, x);
    assert_eq!(before, (30.0, -45.0));
    // css-flexbox-1 §4.1: the sole item, aligned by align-self: end in the cross axis (y
    // 5..55 → 5); the main axis by justify-content (start): x 5.
    assert_eq!(after, (5.0, 5.0));
}

#[test]
fn a_block_level_box_among_inline_content_is_aligned() {
    // WPT align-self-static-position-003: a block-level positioned box among text (its static
    // position is the start of the next line) has the container's content box across.
    let place = |js: SelfPosition| {
        let mut t = T::root();
        let c = t.add(t.root, Style { position: Position::Relative, width: Size::px(200), ..Style::default() });
        let r = t.tree.add_text_run(Style { display_outer: DisplayOuter::Inline, ..Style::default() }, "hello ");
        t.tree.append_child(c, r);
        let x = t.add(c, Style { position: Position::Absolute, width: Size::px(10), height: Size::px(10), ..aligned(js, js) });
        t.layout800().r(x)
    };
    let normal = place(SelfPosition::Normal);
    assert_eq!(normal.0, 0.0);
    assert!(normal.1 > 0.0, "below the line: {normal:?}");
    assert_eq!(place(SelfPosition::End), (190.0, normal.1 - 10.0, 10.0, 10.0));
    assert_eq!(place(SelfPosition::Center), (95.0, normal.1 - 5.0, 10.0, 10.0));
}
