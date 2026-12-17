//! `align-content` on block containers (css-align-3 §5.4): the contents as a unit in the
//! block axis, with fallbacks (§4.3), safety (§4.4) and the independent formatting context
//! every value other than `normal` makes.

mod common;
use common::*;

fn ac(position: ContentPosition) -> ContentAlignment {
    ContentAlignment::new(position)
}

fn boxed(position: ContentPosition, h: i32) -> Style {
    Style { align_content: ac(position), height: Size::px(h), ..Style::default() }
}

fn child(h: i32) -> Style {
    Style { height: Size::px(h), ..Style::default() }
}

#[test]
fn center_end_and_start() {
    for (p, y) in [(ContentPosition::Center, 40.0), (ContentPosition::End, 80.0), (ContentPosition::FlexEnd, 80.0), (ContentPosition::Start, 0.0), (ContentPosition::Normal, 0.0)] {
        let mut t = T::root();
        let a = t.add(t.root, boxed(p, 100));
        let c = t.add(a, child(20));
        let l = t.layout800();
        assert_eq!(l.r(c).1, y, "{p:?}");
    }
}

#[test]
fn distributions_take_their_fallbacks() {
    // space-between and stretch: flex-start; space-around and space-evenly: safe center.
    for (p, y) in [(ContentPosition::SpaceBetween, 0.0), (ContentPosition::Stretch, 0.0), (ContentPosition::SpaceAround, 35.0), (ContentPosition::SpaceEvenly, 35.0)] {
        let mut t = T::root();
        let a = t.add(t.root, boxed(p, 100));
        t.add(a, child(10));
        let c = t.add(a, child(20));
        let l = t.layout800();
        assert_eq!(l.r(c).1, y + 10.0, "{p:?}");
    }
}

#[test]
fn left_and_right_are_start_in_the_block_axis() {
    for p in [ContentPosition::Left, ContentPosition::Right] {
        let mut t = T::root();
        let a = t.add(t.root, boxed(p, 100));
        let c = t.add(a, child(20));
        assert_eq!(t.layout800().r(c).1, 0.0);
    }
}

#[test]
fn padding_and_border_stay_outside_the_alignment() {
    let mut t = T::root();
    let a = t.add(t.root, Style { padding: pad(10), border_width: border(2), ..boxed(ContentPosition::End, 100) });
    let c = t.add(a, child(20));
    let l = t.layout800();
    // Content box from 12 to 112: the child ends at its end.
    assert_eq!(l.r(c).1, 92.0);
}

#[test]
fn overflowing_contents_stay_at_the_start_unless_unsafe_or_scrolling() {
    let mut t = T::root();
    let a = t.add(t.root, boxed(ContentPosition::Center, 100));
    let c = t.add(a, child(150));
    let b = t.add(t.root, Style { align_content: ContentAlignment { position: ContentPosition::Center, safety: AlignSafety::Unsafe }, ..boxed(ContentPosition::Center, 100) });
    let d = t.add(b, child(150));
    let s = t.add(t.root, Style { overflow_x: Overflow::Auto, overflow_y: Overflow::Auto, ..boxed(ContentPosition::Center, 100) });
    let e = t.add(s, child(150));
    let l = t.layout800();
    assert_eq!(l.r(c).1, 0.0);
    assert_eq!(l.r(d).1, 100.0 - 25.0);
    assert_eq!(l.r(e).1, 200.0 - 25.0);
}

#[test]
fn any_value_but_normal_makes_a_formatting_context() {
    let mut t = T::root();
    let a = t.add(t.root, Style { align_content: ac(ContentPosition::Start), ..Style::default() });
    let c = t.add(a, Style { margin: mv(10, 10), ..child(20) });
    let l = t.layout800();
    // The margins stay inside it.
    assert_eq!(l.r(a), (0.0, 0.0, 800.0, 40.0));
    assert_eq!(l.r(c).1, 10.0);
}

#[test]
fn floats_lines_and_static_positions_move_with_the_contents() {
    let mut t = T::root();
    let a = t.add(t.root, Style { position: Position::Relative, ..boxed(ContentPosition::Center, 100) });
    let f = t.add(a, Style { float: Float::Left, width: Size::px(50), height: Size::px(30), ..Style::default() });
    let x = t.add(a, Style { position: Position::Absolute, width: Size::px(5), height: Size::px(5), ..Style::default() });
    let txt = t.add_text(a, text(10, 10, 20));
    let l = t.layout800();
    // The contents are 30 tall (the float holds the box's float context open below the line):
    // 35 down.
    assert_eq!(l.r(f), (0.0, 35.0, 50.0, 30.0));
    assert_eq!(l.r(x).1, 35.0);
    assert_eq!(l.r(txt).1, 35.0);
    assert_eq!(l.child_of(t.root, a).fragment.first_baseline, Some(px(35 + 16)));
}

#[test]
fn vertical_rl_aligns_along_x() {
    let mut t = T::root();
    let a = t.add(t.root, Style { writing_mode: VRL, width: Size::px(100), height: Size::px(50), align_content: ac(ContentPosition::Center), ..Style::default() });
    let c = t.add(a, Style { writing_mode: VRL, width: Size::px(20), ..Style::default() });
    let l = t.layout800();
    // Block axis right to left: the 20 px child centred, 40 from the right edge.
    assert_eq!(l.r(c), (40.0, 0.0, 20.0, 50.0));
}
