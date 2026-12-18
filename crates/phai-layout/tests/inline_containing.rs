//! Inline boxes around other boxes: a positioned inline box as the containing block of
//! absolutely positioned boxes (css-position-3 §2.1), and block-level boxes inside inline
//! boxes (CSS 2.2 §9.2.1.1).

mod inline_util;
mod speed;

use inline_util::*;
use phai_layout::*;

fn ins(top: Inset, right: Inset, bottom: Inset, left: Inset) -> PhysicalSides<Inset> {
    PhysicalSides::new(top, right, bottom, left)
}

const A: Inset = Inset::Auto;

fn abs(top: Inset, right: Inset, bottom: Inset, left: Inset) -> Style {
    Style { position: Position::Absolute, inset: ins(top, right, bottom, left), width: Size::px(5), height: Size::px(5), ..Style::default() }
}

fn rel_span() -> Style {
    Style { position: Position::Relative, ..span_style(base()) }
}

fn div(h: i32) -> Style {
    Style { height: Size::px(h), ..Style::default() }
}

// --- a positioned inline box as a containing block -------------------------------------------

#[test]
fn a_relative_inline_box_holds_its_absolute_boxes() {
    // "If the ancestor is an inline box, ... the containing block is formed by forming a
    // rectangle from the start-most content edges (in both axes) of the first box fragment".
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.add(r, rel_span());
    p.text(s, "bb");
    let a = p.add(s, abs(Inset::px(0), A, A, Inset::px(0)));
    let l = p.layout();
    assert_eq!(l.r(a), (25.0, 0.0, 5.0, 5.0));
}

#[test]
fn the_containing_block_is_the_content_box() {
    // Border 2 and padding 3 around "bb": the content box from x 30 to 50 and over the line's
    // content area (0 to 20).
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.add(r, Style { border_width: PhysicalSides::all(px(2)), padding: PhysicalSides::all(LengthPercentage::px(3)), ..rel_span() });
    p.text(s, "bb");
    let a = p.add(s, abs(Inset::px(0), A, A, Inset::px(0)));
    let b = p.add(s, abs(A, Inset::px(0), Inset::px(0), A));
    let l = p.layout();
    assert_eq!(l.r(a), (30.0, 0.0, 5.0, 5.0));
    assert_eq!(l.r(b), (45.0, 15.0, 5.0, 5.0));
}

#[test]
fn a_box_over_two_lines_spans_from_its_first_fragment_to_its_end_most_edges() {
    // "and the end-most content edges of the end-most box fragment(s) of the ancestor in each
    // axis": first fragment 25-45 on line 1, the second 0-20 on line 2: the rectangle from
    // (25, 0) to (45, 40).
    let mut p = P::new(50);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.add(r, rel_span());
    p.text(s, "bb cc");
    let a = p.add(s, abs(A, Inset::px(0), Inset::px(0), A));
    let l = p.layout();
    assert_eq!(l.all(s).len(), 2);
    assert_eq!(l.r(a), (40.0, 35.0, 5.0, 5.0));
}

#[test]
fn the_static_position_stays_where_the_box_would_be() {
    // Insets auto: the static position after "bb" (an inline-level box's: where it would be on
    // the line), in the flow, so it moves with the inline box's relative offset as the
    // containing block does.
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.add(r, Style { inset: ins(Inset::px(4), A, A, Inset::px(6)), ..rel_span() });
    p.text(s, "bb");
    let a = p.add(s, Style { display_outer: DisplayOuter::Inline, ..abs(A, A, A, A) });
    let l = p.layout();
    // The relative offset moves the box's fragment, its containing block and what is in it.
    assert_eq!(l.r(s).0, 31.0);
    assert_eq!(l.r(a), (51.0, 4.0, 5.0, 5.0));
}

#[test]
fn fixed_boxes_go_past_an_inline_box() {
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.add(r, rel_span());
    p.text(s, "bb");
    let a = p.add(s, Style { position: Position::Fixed, ..abs(Inset::px(0), A, A, Inset::px(0)) });
    let l = p.layout();
    assert_eq!(l.r(a), (0.0, 0.0, 5.0, 5.0));
}

#[test]
fn an_inline_block_hands_its_absolute_boxes_to_the_inline_box() {
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.add(r, rel_span());
    p.text(s, "b");
    let ib = p.add(s, inline_block(Style { width: Size::px(30), height: Size::px(10), ..Style::default() }));
    let a = p.add(ib, abs(Inset::px(0), A, A, Inset::px(0)));
    let l = p.layout();
    assert_eq!(l.r(a), (25.0, 0.0, 5.0, 5.0));
}

#[test]
fn a_static_inline_box_is_no_containing_block() {
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.span(r, base());
    p.text(s, "bb");
    let a = p.add(s, abs(Inset::px(0), A, A, Inset::px(0)));
    let l = p.layout();
    assert_eq!(l.r(a), (0.0, 0.0, 5.0, 5.0));
}

// --- block-level boxes inside inline boxes ---------------------------------------------------

#[test]
fn a_block_inside_an_inline_box_splits_it() {
    // "the inline box ... [is] broken around the block-level box"; "The line boxes before the
    // break and after the break are enclosed in anonymous block boxes".
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa");
    let s = p.span(r, base());
    p.text(s, "bb");
    let d = p.add(s, div(10));
    p.text(s, "cc");
    p.text(r, "dd");
    let l = p.layout();
    assert_eq!(l.r(d), (0.0, 20.0, 400.0, 10.0));
    let f = l.all(s);
    assert_eq!(f.len(), 2);
    assert_eq!((f[0].x, f[0].y), (20.0, 0.0));
    assert_eq!((f[1].x, f[1].y), (0.0, 30.0));
    assert_eq!(l.lines(), vec!["aabb".to_string(), "ccdd".to_string()]);
    assert_eq!(l.height(), 50.0);
}

#[test]
fn the_split_box_has_its_start_edges_before_and_its_end_edges_after() {
    let mut p = P::new(400);
    let r = p.root;
    let s = p.add(r, Style { border_width: PhysicalSides::new(px(0), px(3), px(0), px(2)), ..span_style(base()) });
    p.text(s, "bb");
    p.add(s, div(10));
    p.text(s, "cc");
    let l = p.layout();
    let f = l.all(s);
    assert_eq!((f[0].x, f[0].w), (0.0, 22.0));
    assert_eq!((f[1].x, f[1].w), (0.0, 23.0));
}

#[test]
fn margins_beside_lines_do_not_collapse_with_them() {
    let mut p = P::new(400);
    let r = p.root;
    let s = p.span(r, base());
    p.text(s, "bb");
    let d = p.add(s, Style { margin: PhysicalSides::new(Margin::px(10), Margin::Auto, Margin::px(10), Margin::Auto), ..div(10) });
    p.text(s, "cc");
    let l = p.layout();
    assert_eq!(l.r(d).1, 30.0);
    assert_eq!(l.texts()[1].y, 50.0);
}

#[test]
fn an_empty_side_lets_margins_collapse_through() {
    // "(even if either side is empty)": an empty anonymous block collapses through, so the
    // block's top margin 20 meets the 10 below the block before it: 20 apart.
    let mut p = P::new(400);
    let r = p.root;
    p.add(r, Style { margin: PhysicalSides::new(Margin::px(0), Margin::px(0), Margin::px(10), Margin::px(0)), ..div(10) });
    let s = p.span(r, base());
    let d = p.add(s, Style { margin: PhysicalSides::new(Margin::px(20), Margin::px(0), Margin::px(0), Margin::px(0)), ..div(10) });
    let l = p.layout();
    assert_eq!(l.r(d).1, 30.0);
}

#[test]
fn consecutive_blocks_in_an_inline_box_collapse_their_margins() {
    let mut p = P::new(400);
    let r = p.root;
    let s = p.span(r, base());
    let a = p.add(s, Style { margin: PhysicalSides::new(Margin::px(0), Margin::px(0), Margin::px(10), Margin::px(0)), ..div(10) });
    p.text(s, " ");
    let b = p.add(s, Style { margin: PhysicalSides::new(Margin::px(15), Margin::px(0), Margin::px(0), Margin::px(0)), ..div(10) });
    let l = p.layout();
    assert_eq!(l.r(a).1, 0.0);
    assert_eq!(l.r(b).1, 25.0);
}

#[test]
fn a_relative_inline_box_moves_its_blocks() {
    // "When such an inline box is affected by relative positioning, any resulting translation
    // also affects the block-level box contained in the inline box."
    let mut p = P::new(400);
    let r = p.root;
    let s = p.add(r, Style { inset: ins(Inset::px(5), A, A, Inset::px(7)), ..rel_span() });
    p.text(s, "bb");
    let d = p.add(s, div(10));
    let l = p.layout();
    assert_eq!((l.r(d).0, l.r(d).1), (7.0, 25.0));
}

#[test]
fn a_block_inside_an_inline_box_counts_for_intrinsic_sizes() {
    // A float shrinks to fit: "aaaa" + "b" (50) beside nothing, the block's 100 on a line of
    // its own.
    let mut p = P::new(400);
    let r = p.root;
    let fl = p.add(r, Style { float: Float::Left, ..block(base()) });
    p.text(fl, "aaaa");
    let s = p.span(fl, base());
    p.text(s, "b");
    p.add(s, Style { width: Size::px(100), ..div(10) });
    p.text(s, "c");
    let l = p.layout();
    assert_eq!(l.r(fl).2, 100.0);
    let mut p = P::new(400);
    let r = p.root;
    let fl = p.add(r, Style { float: Float::Left, ..block(base()) });
    p.text(fl, "aaaaaaaaaaaaaaa");
    let s = p.span(fl, base());
    p.add(s, Style { width: Size::px(100), ..div(10) });
    assert_eq!(p.layout().r(fl).2, 150.0);
}

#[test]
fn many_blocks_in_inline_boxes_stay_linear() {
    speed::grows_linearly(2_000, |n| {
        let mut p = P::new(400);
        let r = p.root;
        for _ in 0..n {
            let s = p.span(r, base());
            p.text(s, "ab cd ");
            p.add(s, div(1));
            p.text(s, "ef");
        }
        let start = std::time::Instant::now();
        let l = p.layout();
        let took = start.elapsed().as_secs_f64();
        assert_eq!(l.height(), n as f32 * 21.0 + 20.0);
        took
    });
}

#[test]
fn a_block_inside_a_positioned_inline_box_hands_it_its_absolute_boxes() {
    // The block is the inline box's descendant: its absolute box's nearest positioned ancestor
    // is the inline box (its first fragment "aa bb" from 25).
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.add(r, rel_span());
    p.text(s, "bb");
    let d = p.add(s, div(10));
    let a = p.add(d, abs(Inset::px(0), A, A, Inset::px(0)));
    let l = p.layout();
    assert_eq!(l.r(d).1, 20.0);
    assert_eq!(l.r(a), (25.0, 0.0, 5.0, 5.0));
}
