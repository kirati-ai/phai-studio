//! `text-box-trim` and `text-box-edge` (css-inline-3 §4): the block-start side of a block
//! container's first formatted line and the block-end side of its last are trimmed to the root
//! inline box's `text-box-edge` metric; the trimming reaches into the first (last) in-flow
//! block-level child unless padding or borders intervene; an inline box's own content area is
//! trimmed the same way.
//!
//! The test font at 20px: ascent 16, descent 4, cap height 14, x-height 10. With
//! `line-height: 3` a line is 60px: 20px of half-leading above the text and 20 below, the
//! baseline 36px down.

mod inline_util;
mod speed;

use inline_util::*;
use phai_layout::*;

fn tall(f: impl FnOnce(&mut InlineStyle)) -> InlineStyle {
    ist(|s| {
        s.line_height = LineHeight::Number(3.0);
        f(s)
    })
}

fn trim(t: TextBoxTrim) -> InlineStyle {
    tall(|s| s.text_box_trim = t)
}

fn edge(t: TextBoxTrim, over: OverEdge, under: UnderEdge) -> InlineStyle {
    tall(|s| {
        s.text_box_trim = t;
        s.text_box_edge = TextBoxEdge { over, under };
    })
}

/// A paragraph of `text` in a block with `st`: (block height, text fragments' y).
fn one(st: InlineStyle, text: &str, width: i32) -> (f32, Vec<f32>) {
    let mut p = P::with(800, block(tall(|_| {})));
    let r = p.root;
    let b = p.add(r, Style { width: Size::Length(px(width)), ..block(st) });
    p.text_with(b, text, st);
    let l = p.layout();
    (l.r(b).3, l.texts().iter().map(|t| t.y).collect())
}

#[test]
fn nothing_trimmed_by_default() {
    assert_eq!(one(tall(|_| {}), "A", 800), (60.0, vec![20.0]));
}

#[test]
fn trim_start_takes_the_half_leading_above() {
    assert_eq!(one(trim(TextBoxTrim::TrimStart), "A", 800), (40.0, vec![0.0]));
}

#[test]
fn trim_end_takes_the_half_leading_below() {
    assert_eq!(one(trim(TextBoxTrim::TrimEnd), "A", 800), (40.0, vec![20.0]));
}

#[test]
fn trim_both() {
    assert_eq!(one(trim(TextBoxTrim::TrimBoth), "A", 800), (20.0, vec![0.0]));
}

#[test]
fn only_the_first_and_last_lines_are_trimmed() {
    // aa | bb | cc on three lines (each word 20px in 25): 180 - 20 - 20.
    let (h, y) = one(trim(TextBoxTrim::TrimBoth), "aa bb cc", 25);
    assert_eq!(h, 140.0);
    assert_eq!(y, vec![0.0, 60.0, 120.0]);
}

#[test]
fn cap_and_ex_edges() {
    // cap: the line's top moves to 14px above the baseline, 22px below where it was.
    assert_eq!(one(edge(TextBoxTrim::TrimStart, OverEdge::Cap, UnderEdge::Text), "A", 800), (38.0, vec![-2.0]));
    // ex: 10px above the baseline.
    assert_eq!(one(edge(TextBoxTrim::TrimStart, OverEdge::Ex, UnderEdge::Text), "A", 800), (34.0, vec![-6.0]));
}

#[test]
fn alphabetic_under_edge() {
    // The line ends at the baseline: 36px.
    assert_eq!(one(edge(TextBoxTrim::TrimEnd, OverEdge::Text, UnderEdge::Alphabetic), "A", 800), (36.0, vec![20.0]));
}

#[test]
fn ideographic_edges_without_font_data_are_an_em_box_on_the_central_baseline() {
    // Central is 6px above the alphabetic baseline: the em box 16px above it and 4 below, as
    // the text edges here.
    assert_eq!(one(edge(TextBoxTrim::TrimBoth, OverEdge::Ideographic, UnderEdge::Ideographic), "A", 800), (20.0, vec![0.0]));
}

#[test]
fn trimming_more_than_the_leading_is_exact() {
    // line-height 10px (less than the 20px content area): the edges are 5px outside the line;
    // trimming to them grows the box to the text's own 20px.
    let st = ist(|s| {
        s.line_height = LineHeight::Length(px(10));
        s.text_box_trim = TextBoxTrim::TrimBoth;
    });
    let mut p = P::with(800, block(st));
    let r = p.root;
    let b = p.add(r, block(st));
    p.text_with(b, "A", st);
    let l = p.layout();
    assert_eq!(l.r(b).3, 20.0);
    assert_eq!(l.texts()[0].y, 0.0);
}

/// A trimming parent with `kids` built by `f`; (parent height, text ys).
fn nested(parent: Style, f: impl FnOnce(&mut P, NodeId)) -> (f32, Vec<f32>) {
    let mut p = P::with(800, block(tall(|_| {})));
    let r = p.root;
    let b = p.add(r, parent);
    f(&mut p, b);
    let l = p.layout();
    (l.r(b).3, l.texts().iter().map(|t| t.y).collect())
}

#[test]
fn trimming_reaches_into_the_first_and_last_child() {
    let (h, y) = nested(block(trim(TextBoxTrim::TrimBoth)), |p, b| {
        for t in ["A", "B", "C"] {
            let d = p.add(b, block(tall(|_| {})));
            p.text_with(d, t, tall(|_| {}));
        }
    });
    assert_eq!(h, 140.0);
    assert_eq!(y, vec![0.0, 60.0, 120.0]);
}

#[test]
fn an_empty_first_child_holds_no_line_so_nothing_is_trimmed() {
    // WPT text-box-trim-half-leading-block-box-001: "The first formatted line of a block
    // container [...] is the first formatted line of its first in-flow block-level child. If
    // no such line exists, it has no first formatted line."
    let (h, y) = nested(block(trim(TextBoxTrim::TrimBoth)), |p, b| {
        p.add(b, block(tall(|_| {})));
        let d = p.add(b, block(tall(|_| {})));
        p.text_with(d, "A", tall(|_| {}));
        p.add(b, block(tall(|_| {})));
    });
    assert_eq!((h, y), (60.0, vec![20.0]));
}

#[test]
fn white_space_alone_is_no_block_but_a_bordered_inline_box_is() {
    // Collapsible spaces before the child make no anonymous block: the child is first.
    let (h, _) = nested(block(trim(TextBoxTrim::TrimStart)), |p, b| {
        p.text_with(b, "  ", tall(|_| {}));
        let d = p.add(b, block(tall(|_| {})));
        p.text_with(d, "A", tall(|_| {}));
    });
    assert_eq!(h, 40.0);
    // An empty span with block borders makes an anonymous block with a (phantom) line: it is
    // the first formatted line, and trimming it does nothing (WPT ...-block-box-003).
    let (h, y) = nested(block(trim(TextBoxTrim::TrimStart)), |p, b| {
        let mut sp = span_style(tall(|_| {}));
        sp.border_width = PhysicalSides::new(px(3), Au::ZERO, px(3), Au::ZERO);
        p.add(b, sp);
        let d = p.add(b, block(tall(|_| {})));
        p.text_with(d, "A", tall(|_| {}));
    });
    assert_eq!((h, y), (60.0, vec![20.0]));
}

#[test]
fn padding_or_borders_stop_it_but_margins_do_not() {
    let child = |p: &mut P, b: NodeId, s: Style| {
        let d = p.add(b, s);
        p.text_with(d, "A", tall(|_| {}));
        d
    };
    // Padding on the child intervenes (WPT ...-block-box-004).
    let (h, _) = nested(block(trim(TextBoxTrim::TrimBoth)), |p, b| {
        child(p, b, Style { padding: PhysicalSides::new(LengthPercentage::px(10), LengthPercentage::ZERO, LengthPercentage::px(10), LengthPercentage::ZERO), ..block(tall(|_| {})) });
    });
    assert_eq!(h, 80.0);
    // Borders too (-005).
    let (h, _) = nested(block(trim(TextBoxTrim::TrimBoth)), |p, b| {
        child(p, b, Style { border_width: PhysicalSides::new(px(10), Au::ZERO, px(10), Au::ZERO), ..block(tall(|_| {})) });
    });
    assert_eq!(h, 80.0);
    // Margins do not (-006): the parent's own padding keeps the child's margins inside it.
    let pad = LengthPercentage::px(10);
    let parent = Style { padding: PhysicalSides::new(pad, LengthPercentage::ZERO, pad, LengthPercentage::ZERO), ..block(trim(TextBoxTrim::TrimBoth)) };
    let (h, y) = nested(parent, |p, b| {
        child(p, b, Style { margin: PhysicalSides::new(Margin::px(5), Margin::px(0), Margin::px(5), Margin::px(0)), ..block(tall(|_| {})) });
    });
    // 10 + 5 + (60 - 40) + 5 + 10.
    assert_eq!(h, 50.0);
    assert_eq!(y, vec![15.0]);
    // The trimming box's own padding and border do not intervene (WPT border-padding-001).
    let parent = Style { border_width: PhysicalSides::all(px(10)), ..block(trim(TextBoxTrim::TrimBoth)) };
    let (h, _) = nested(parent, |p, b| {
        p.text_with(b, "A", tall(|_| {}));
    });
    assert_eq!(h, 40.0);
}

#[test]
fn block_formatting_context_roots_are_reached_too() {
    // WPT new-fc-001: flow-root children, 40px lines of 20px text, trim-both: 120 - 10 - 10.
    let st = ist(|s| s.line_height = LineHeight::Length(px(40)));
    let mut parent = block(st);
    parent.inline.text_box_trim = TextBoxTrim::TrimBoth;
    let mut p = P::with(800, block(st));
    let r = p.root;
    let b = p.add(r, parent);
    for _ in 0..3 {
        let d = p.add(b, Style { display_inner: DisplayInner::FlowRoot, ..block(st) });
        p.text_with(d, "xxxxx", st);
    }
    let l = p.layout();
    assert_eq!(l.r(b).3, 100.0);
    let y: Vec<f32> = l.texts().iter().map(|t| t.y).collect();
    assert_eq!(y, vec![0.0, 40.0, 80.0]);
}

#[test]
fn flex_children_are_not_reached() {
    let (h, _) = nested(block(trim(TextBoxTrim::TrimBoth)), |p, b| {
        let d = p.add(b, Style { display_inner: DisplayInner::Flex, ..block(tall(|_| {})) });
        let i = p.add(d, block(tall(|_| {})));
        p.text_with(i, "A", tall(|_| {}));
    });
    assert_eq!(h, 60.0);
}

#[test]
fn a_block_inside_an_inline_box_holds_the_first_line() {
    // WPT text-box-trim-block-in-inline-start-001: <span><div>A<br>B</div></span>C with
    // trim-start: the div's first line is trimmed; the line of C is not.
    let st = tall(|_| {});
    let (h, y) = nested(block(trim(TextBoxTrim::TrimStart)), |p, b| {
        let sp = p.span(b, st);
        let d = p.add(sp, block(st));
        p.text_with(d, "A", st);
        p.text_with(b, "C", st);
    });
    // The div's line 60 - 20, then C's line 60.
    assert_eq!(h, 100.0);
    assert_eq!(y, vec![0.0, 60.0]);
}

#[test]
fn trim_end_reaches_a_block_inside_an_inline_box_that_ends_the_run() {
    let st = tall(|_| {});
    let (h, y) = nested(block(trim(TextBoxTrim::TrimEnd)), |p, b| {
        p.text_with(b, "C", st);
        let sp = p.span(b, st);
        let d = p.add(sp, block(st));
        p.text_with(d, "A", st);
    });
    assert_eq!(h, 100.0);
    assert_eq!(y, vec![20.0, 80.0]);
}

#[test]
fn trim_end_skips_a_phantom_last_line() {
    // WPT text-box-trim-end-empty-line-001: "X<br><span></span>": the empty span's line is a
    // phantom; the line of X is the last formatted line.
    let st = tall(|s| s.white_space_collapse = WhiteSpaceCollapse::PreserveBreaks);
    let mut t = st;
    t.text_box_trim = TextBoxTrim::TrimEnd;
    let (h, _) = nested(block(t), |p, b| {
        p.text_with(b, "X\n", st);
        p.span(b, st);
    });
    assert_eq!(h, 40.0);
}

#[test]
fn an_inline_block_on_the_line_is_not_trimmed_inside() {
    // WPT text-box-trim-atomic-inline-001: the line is trimmed by the root inline box's
    // metrics; the inline-block keeps its own 60px line.
    let st = tall(|_| {});
    let mut p = P::with(800, block(st));
    let r = p.root;
    let b = p.add(r, block(trim(TextBoxTrim::TrimBoth)));
    let ib = p.add(b, inline_block(block(st)));
    p.text_with(ib, "A", st);
    let l = p.layout();
    assert_eq!(l.r(ib).3, 60.0);
    // The inline-block's baseline (36 down) sits on the root's baseline (16 below the trimmed
    // top): it starts 20px above the box.
    assert_eq!(l.r(ib).1, -20.0);
    assert_eq!(l.r(b).3, 20.0);
}

#[test]
fn an_inline_box_trims_its_own_content_area() {
    // A span's content area is A + D (20px) from 16px above the baseline; trimmed at the start
    // to the cap height it is 18px from 14px above; at the end to the alphabetic baseline it
    // stops there.
    let st = tall(|_| {});
    let mut p = P::with(800, block(st));
    let r = p.root;
    let plain = p.span(r, st);
    p.text_with(plain, "a", st);
    let cap = p.span(r, edge(TextBoxTrim::TrimStart, OverEdge::Cap, UnderEdge::Text));
    p.text_with(cap, "b", st);
    let alpha = p.span(r, edge(TextBoxTrim::TrimEnd, OverEdge::Text, UnderEdge::Alphabetic));
    p.text_with(alpha, "c", st);
    let l = p.layout();
    assert_eq!((l.r(plain).1, l.r(plain).3), (20.0, 20.0));
    assert_eq!((l.r(cap).1, l.r(cap).3), (22.0, 18.0));
    assert_eq!((l.r(alpha).1, l.r(alpha).3), (20.0, 16.0));
    // The line itself is not changed by its inline boxes.
    assert_eq!(l.height(), 60.0);
}

fn vertical(bf: BlockFlow, st: InlineStyle) -> Style {
    Style { writing_mode: WritingMode::new(bf, Direction::Ltr), ..block(st) }
}

#[test]
fn vertical_lines_trim_their_block_start_side() {
    // WPT text-box-trim-half-leading-block-box-002: "trims the block-start (not over) side of
    // a line box". On the central baseline the text is 10px each side; 20px of half-leading
    // each side of a 60px line.
    for bf in [BlockFlow::VerticalRl, BlockFlow::VerticalLr] {
        let st = trim(TextBoxTrim::TrimStart);
        let mut p = P::with(800, vertical(bf, tall(|_| {})));
        let r = p.root;
        let b = p.add(r, vertical(bf, st));
        p.text_with(b, "A", st);
        let l = p.layout();
        assert_eq!(l.r(b).2, 40.0, "{bf:?}");
        let t = l.texts()[0];
        // The text sits at the block-start edge: the right edge in vertical-rl, the left in -lr.
        let x = if bf == BlockFlow::VerticalRl { l.r(b).0 + 40.0 - (t.x + t.w) } else { t.x - l.r(b).0 };
        assert_eq!(x, 0.0, "{bf:?}");
    }
}

#[test]
fn trimming_through_deep_nesting_is_linear() {
    // 2,000 nested blocks, the innermost with the text: the trim reaches all the way in.
    speed::grows_linearly(2_000, |n| {
        let st = tall(|_| {});
        let mut p = P::with(800, block(st));
        let r = p.root;
        let mut b = p.add(r, block(trim(TextBoxTrim::TrimBoth)));
        let outer = b;
        for _ in 0..n {
            b = p.add(b, block(st));
        }
        p.text_with(b, "A", st);
        let start = std::time::Instant::now();
        let l = p.layout();
        let took = start.elapsed().as_secs_f64();
        assert_eq!(l.r(outer).3, 20.0);
        took
    });
}
