//! `initial-letter` (css-inline-3 §7): an inline box at the start of a paragraph set as a
//! large initial that the following lines wrap around.
//!
//! The test font at 20px: ascent 16, descent 4, cap height 14, a letter 10px wide. With 21px
//! lines a 3-line initial has a 2 x 21 + 14 = 56px cap height: its font is 4 times the size
//! (80px: ascent 64, descent 16, a letter 40px wide). The first line's baseline is 16.5px down.

mod inline_util;
mod speed;

use inline_util::*;
use phai_layout::*;

fn root_style() -> InlineStyle {
    ist(|s| {
        s.line_height = LineHeight::Length(px(21));
        *s = s.with_white_space("pre-line");
    })
}

struct Para {
    p: P,
    block: NodeId,
    letter: NodeId,
}

/// A 300px paragraph `block_style` whose first child is a span `letter` (with `il` and
/// `edit`ed) holding `first`, then `rest` (lines broken at "\n").
fn para(il: InitialLetter, first: &str, rest: &str, edit: impl FnOnce(&mut Style), block_style: impl FnOnce(&mut Style)) -> Para {
    let st = root_style();
    let mut p = P::with(800, block(st));
    let r = p.root;
    let mut bs = Style { width: Size::Length(px(300)), ..block(st) };
    block_style(&mut bs);
    let b = p.add(r, bs);
    let mut ls = span_style(ist(|s| {
        s.initial_letter = Some(il);
        // Its own size and line height are not used.
        s.font = FontKey::new(0, px(20));
        s.line_height = LineHeight::Length(px(50));
    }));
    edit(&mut ls);
    let letter = p.add(b, ls);
    p.text_with(letter, first, root_style());
    p.text_with(b, rest, root_style());
    Para { p, block: b, letter }
}

/// (x, y) of the text fragment showing `s`.
fn at(l: &L, s: &str) -> (f32, f32) {
    let t = l.texts().into_iter().find(|t| t.text.as_deref() == Some(s)).unwrap_or_else(|| panic!("no {s:?}"));
    (t.x, t.y)
}

const REST: &str = "bc\ndef\nghi\njkl\nmno";

#[test]
fn a_drop_initial_spans_three_lines() {
    let q = para(InitialLetter::drop(3.0), "A", REST, |_| {}, |_| {});
    let l = q.p.layout();
    // The letter: 40 x 80, its baseline (64 down) on the third line's (58.5).
    let t = l.texts().into_iter().find(|t| t.text.as_deref() == Some("A")).unwrap();
    assert_eq!((t.x, t.y, t.w, t.h), (0.0, -5.5, 40.0, 80.0));
    assert_eq!(l.r(q.letter).1, -5.5);
    // Its box reaches 74.5 down: the first four lines start after it.
    assert_eq!(at(&l, "bc"), (40.0, 0.5));
    assert_eq!(at(&l, "def"), (40.0, 21.5));
    assert_eq!(at(&l, "ghi"), (40.0, 42.5));
    assert_eq!(at(&l, "jkl"), (40.0, 63.5));
    assert_eq!(at(&l, "mno"), (0.0, 84.5));
    // It is not in the line boxes' height.
    assert_eq!(l.r(q.block).3, 105.0);
}

#[test]
fn a_raised_initial_moves_the_text_down() {
    // raise: sink 1, the letter's baseline on the first line's: the lines move down 2 lines.
    let q = para(InitialLetter::raise(3.0), "A", REST, |_| {}, |_| {});
    let l = q.p.layout();
    assert_eq!(at(&l, "A"), (0.0, -5.5));
    assert_eq!(at(&l, "bc"), (40.0, 42.5));
    assert_eq!(at(&l, "def"), (40.0, 63.5));
    assert_eq!(at(&l, "ghi"), (0.0, 84.5));
    assert_eq!(l.r(q.block).3, 147.0);
}

#[test]
fn a_sunken_initial_moves_the_text_down_one_line() {
    // 3 2: line 2's baseline is the letter's.
    let q = para(InitialLetter::new(3.0, 2), "A", REST, |_| {}, |_| {});
    let l = q.p.layout();
    assert_eq!(at(&l, "A"), (0.0, -5.5));
    assert_eq!(at(&l, "bc"), (40.0, 21.5));
    assert_eq!(at(&l, "def"), (40.0, 42.5));
    assert_eq!(at(&l, "ghi"), (40.0, 63.5));
    assert_eq!(at(&l, "jkl"), (0.0, 84.5));
}

#[test]
fn a_sink_deeper_than_the_size_lowers_the_letter() {
    // 2 3: a 2-line letter (cap 35: font 50px, ascent 40) with its baseline on line 3's.
    let q = para(InitialLetter::new(2.0, 3), "A", REST, |_| {}, |_| {});
    let l = q.p.layout();
    let t = l.texts().into_iter().find(|t| t.text.as_deref() == Some("A")).unwrap().clone();
    assert_eq!((t.y, t.w, t.h), (18.5, 25.0, 50.0));
    assert_eq!(at(&l, "bc"), (25.0, 0.5));
    assert_eq!(at(&l, "ghi"), (25.0, 42.5));
    // The letter ends at 68.5: the fourth line (63..84) is beside it too.
    assert_eq!(at(&l, "jkl"), (25.0, 63.5));
    assert_eq!(at(&l, "mno"), (0.0, 84.5));
}

#[test]
fn margins_move_the_letter_and_widen_what_it_excludes() {
    // WPT initial-letter-block-position-margins: margin-top moves the letter down, the other
    // margins are around it.
    let q = para(
        InitialLetter::drop(3.0),
        "A",
        REST,
        |s| s.margin = PhysicalSides::new(Margin::px(10), Margin::px(45), Margin::px(30), Margin::px(15)),
        |_| {},
    );
    let l = q.p.layout();
    assert_eq!(at(&l, "A"), (15.0, 4.5));
    // 15 + 40 + 45 wide; from -5.5 down 10 + 80 + 30: to 114.5, past the fifth line.
    assert_eq!(at(&l, "bc"), (100.0, 0.5));
    assert_eq!(at(&l, "mno"), (100.0, 84.5));
}

#[test]
fn text_indent_goes_before_the_letter() {
    // WPT css-inline initial-letter-indentation: the letter twice the indent in, the lines
    // beside it right after it.
    let q = para(InitialLetter::drop(3.0), "A", REST, |_| {}, |s| s.inline.text_indent.length = LengthPercentage::px(10));
    let l = q.p.layout();
    assert_eq!(at(&l, "A"), (20.0, -5.5));
    assert_eq!(at(&l, "bc"), (60.0, 0.5));
    assert_eq!(at(&l, "def"), (60.0, 21.5));
    assert_eq!(at(&l, "mno"), (0.0, 84.5));
}

#[test]
fn text_indent_in_right_to_left_text() {
    // The same from the right: the letter 20 in from the right edge, bc after it.
    let q = para(InitialLetter::drop(3.0), "A", REST, |_| {}, |s| {
        s.writing_mode = WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl);
        s.inline.text_indent.length = LengthPercentage::px(10);
    });
    let l = q.p.layout();
    let bx = l.r(q.block).0;
    assert_eq!(at(&l, "A"), (bx + 240.0, -5.5));
    assert_eq!(at(&l, "bc"), (bx + 220.0, 0.5));
    assert_eq!(at(&l, "mno"), (bx + 270.0, 84.5));
}

#[test]
fn intrinsic_sizes_count_the_indentation_before_the_letter() {
    // A float: twice the indent (20), the letter (40), def (30).
    let st = root_style();
    let mut p = P::with(800, block(st));
    let r = p.root;
    let mut fs = Style { float: Float::Left, ..block(st) };
    fs.inline.text_indent.length = LengthPercentage::px(10);
    let f = p.add(r, fs);
    let letter = p.add(f, span_style(ist(|s| s.initial_letter = Some(InitialLetter::drop(3.0)))));
    p.text_with(letter, "A", st);
    p.text_with(f, "bc\ndef", st);
    let l = p.layout();
    assert_eq!(l.r(f).2, 90.0);
    assert_eq!(at(&l, "def"), (60.0, 21.5));
}

#[test]
fn right_to_left_puts_it_on_the_right() {
    let q = para(InitialLetter::drop(3.0), "A", REST, |_| {}, |s| s.writing_mode = WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl));
    let l = q.p.layout();
    let bx = l.r(q.block).0;
    assert_eq!(at(&l, "A"), (bx + 260.0, -5.5));
    // bc (20px) ends at the letter's left edge.
    assert_eq!(at(&l, "bc"), (bx + 240.0, 0.5));
    assert_eq!(at(&l, "mno"), (bx + 270.0, 84.5));
}

#[test]
fn it_sits_beside_a_float_before_it() {
    // WPT initial-letter-float-001: a 50 x 50 left float first; the letter goes beside it.
    let st = root_style();
    let mut p = P::with(800, block(st));
    let r = p.root;
    let b = p.add(r, Style { width: Size::Length(px(300)), ..block(st) });
    p.add(b, Style { float: Float::Left, width: Size::Length(px(50)), height: Size::Length(px(50)), ..block(st) });
    let letter = p.add(b, span_style(ist(|s| s.initial_letter = Some(InitialLetter::drop(3.0)))));
    p.text_with(letter, "A", st);
    p.text_with(b, REST, st);
    let l = p.layout();
    assert_eq!(at(&l, "A"), (50.0, -5.5));
    assert_eq!(at(&l, "bc"), (90.0, 0.5));
}

#[test]
fn the_next_initial_starts_below_this_one() {
    // WPT initial-letter-short-para-initial-letter-clears: a one-line paragraph with a
    // 3-line initial; the next paragraph's initial and first line start below it (74.5).
    let st = root_style();
    let mut p = P::with(800, block(st));
    let r = p.root;
    let mut blocks = Vec::new();
    for _ in 0..2 {
        let b = p.add(r, Style { width: Size::Length(px(300)), ..block(st) });
        let letter = p.add(b, span_style(ist(|s| s.initial_letter = Some(InitialLetter::drop(3.0)))));
        p.text_with(letter, "A", st);
        p.text_with(b, "bc", st);
        blocks.push(b);
    }
    let l = p.layout();
    assert_eq!(l.r(blocks[0]).3, 21.0);
    let second: Vec<&It> = l.texts().into_iter().filter(|t| t.y > 21.0).collect();
    // The second letter's box starts at 74.5: its text at 74.5 too.
    assert_eq!(second[0].text.as_deref(), Some("A"));
    assert_eq!(second[0].y, 74.5);
    // Its first line moved down with it: 80.5 - 74.5 is the 6px from the letter's top to the
    // first line's text top, as in the first paragraph (0.5 - -5.5).
    assert_eq!((second[1].x, second[1].y), (40.0, 80.5));
}

#[test]
fn only_a_box_at_the_start_is_an_initial() {
    let st = root_style();
    let mut p = P::with(800, block(st));
    let r = p.root;
    let b = p.add(r, Style { width: Size::Length(px(300)), ..block(st) });
    p.text_with(b, "x", st);
    let letter = p.add(b, span_style(ist(|s| s.initial_letter = Some(InitialLetter::drop(3.0)))));
    p.text_with(letter, "A", st);
    let l = p.layout();
    assert_eq!(at(&l, "A"), (10.0, 0.5));
}

#[test]
fn a_thai_initial() {
    // ก with its marks below: one letter; the rest of the word wraps beside it.
    let q = para(InitialLetter::drop(2.0), "ก", "ระบบ\nติดตั้ง\nเสร็จ", |_| {}, |_| {});
    let l = q.p.layout();
    // 2 lines: cap 21 + 14 = 35, font 50px: 25px wide.
    assert_eq!(at(&l, "ก").0, 0.0);
    assert_eq!(at(&l, "ระบบ").0, 25.0);
    assert_eq!(at(&l, "เสร็จ").0, 25.0);
}

#[test]
fn vertical_text_centres_the_letter_across_its_lines() {
    // vertical-rl on the central baseline: the letter (80px: 40 each side of it) centred
    // between the first and third lines' central baselines (10.5 and 52.5 from the right).
    let q = para(InitialLetter::drop(3.0), "A", REST, |_| {}, |s| {
        s.writing_mode = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
        s.width = Size::Auto;
        s.height = Size::Length(px(300));
    });
    let l = q.p.layout();
    let (bx, _, bw, _) = l.r(q.block);
    let t = l.texts().into_iter().find(|t| t.text.as_deref() == Some("A")).unwrap().clone();
    let right = bx + bw - (t.x + t.w);
    assert_eq!((right, t.w, t.h), (31.5 - 40.0, 80.0, 40.0));
    // bc starts after it in the inline (vertical) direction.
    let bc = l.texts().into_iter().find(|t| t.text.as_deref() == Some("bc")).unwrap().clone();
    assert_eq!(bc.y, 40.0);
}

#[test]
fn a_thousand_paragraphs_with_initials() {
    speed::grows_linearly(1_000, |n| {
        let st = root_style();
        let mut p = P::with(800, block(st));
        let r = p.root;
        for _ in 0..n {
            let b = p.add(r, Style { width: Size::Length(px(300)), ..block(st) });
            let letter = p.add(b, span_style(ist(|s| s.initial_letter = Some(InitialLetter::drop(3.0)))));
            p.text_with(letter, "A", st);
            p.text_with(b, REST, st);
        }
        let start = std::time::Instant::now();
        let l = p.layout();
        let took = start.elapsed().as_secs_f64();
        // Each paragraph is 105 tall and its letter ends at 74.5: none waits for another.
        assert_eq!(l.height(), 105.0 * n as f32);
        took
    });
}

#[test]
fn intrinsic_sizes_keep_the_letter_beside_its_lines() {
    // A float holding the paragraph: its max-content width is the letter (40) and the widest
    // line beside it (def, 30); at that width nothing wraps or overlaps.
    let st = root_style();
    let mut p = P::with(800, block(st));
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, ..block(st) });
    let letter = p.add(f, span_style(ist(|s| s.initial_letter = Some(InitialLetter::drop(3.0)))));
    p.text_with(letter, "A", st);
    p.text_with(f, "bc\ndef", st);
    let l = p.layout();
    assert_eq!(l.r(f).2, 70.0);
    assert_eq!(at(&l, "def"), (40.0, 21.5));
    // Its min-content: the letter and the longest word beside it.
    let mut p = P::with(1, block(st));
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, ..block(st) });
    let letter = p.add(f, span_style(ist(|s| s.initial_letter = Some(InitialLetter::drop(3.0)))));
    p.text_with(letter, "A", st);
    p.text_with(f, "bc defgh", st);
    assert_eq!(p.layout().r(f).2, 90.0);
}

/// A 300px paragraph whose first child is an atomic inline `letter` (made by `make`).
fn atomic_para(make: impl FnOnce(&mut P, NodeId) -> NodeId) -> (P, NodeId, NodeId) {
    let st = root_style();
    let mut p = P::with(800, block(st));
    let r = p.root;
    let b = p.add(r, Style { width: Size::Length(px(300)), ..block(st) });
    let letter = make(&mut p, b);
    p.text_with(b, REST, root_style());
    (p, b, letter)
}

fn lettered(mut s: Style, il: InitialLetter) -> Style {
    s.inline.initial_letter = Some(il);
    s
}

#[test]
fn an_atomic_initial_keeps_its_size_and_sits_on_its_under_content_edge() {
    // css-inline-3 §7.5: an image 30px high is not scaled; its under content edge is on the
    // third line's baseline (58.5): its top at 28.5. vertical-align does not apply.
    for va in [VerticalAlign::Baseline, VerticalAlign::Top] {
        let (p, _, img) = atomic_para(|p, b| {
            let mut s = lettered(Style { height: Size::Length(px(30)), ..Style::default() }, InitialLetter::drop(3.0));
            s.inline.vertical_align = va;
            p.image(b, 30, 30, s)
        });
        let l = p.layout();
        assert_eq!(l.r(img), (0.0, 28.5, 30.0, 30.0), "{va:?}");
        // The first line is above it; the second and third are beside it.
        assert_eq!(at(&l, "bc"), (0.0, 0.5));
        assert_eq!(at(&l, "def"), (30.0, 21.5));
        assert_eq!(at(&l, "ghi"), (30.0, 42.5));
        assert_eq!(at(&l, "jkl"), (0.0, 63.5));
    }
}

#[test]
fn an_image_with_an_auto_height_spans_the_letters_lines() {
    // "If its block size is auto, its block size is determined as for an inline initial
    // letter with border-box alignment": 56, and 56 wide by its ratio.
    let (p, _, img) = atomic_para(|p, b| p.image(b, 30, 30, lettered(Style::default(), InitialLetter::drop(3.0))));
    let l = p.layout();
    assert_eq!(l.r(img), (0.0, 2.5, 56.0, 56.0));
    assert_eq!(at(&l, "bc"), (56.0, 0.5));
}

#[test]
fn an_atomic_initial_with_auto_height_spans_its_lines() {
    // An inline-block 40 wide with an auto height: its border box from the first line's cap
    // height to the third line's baseline, 2 x 21 + 14 = 56, with padding 2 inside it.
    let (p, _, ib) = atomic_para(|p, b| {
        let s = Style { width: Size::Length(px(40)), padding: PhysicalSides::all(LengthPercentage::px(2)), ..inline_block(block(root_style())) };
        p.add(b, lettered(s, InitialLetter::drop(3.0)))
    });
    let l = p.layout();
    // Its under content edge (2 above its bottom) on 58.5: the box from 4.5 to 60.5.
    assert_eq!(l.r(ib), (0.0, 4.5, 44.0, 56.0));
    assert_eq!(at(&l, "bc"), (44.0, 0.5));
    assert_eq!(at(&l, "ghi"), (44.0, 42.5));
    assert_eq!(at(&l, "mno"), (0.0, 84.5));
}

#[test]
fn a_raised_atomic_initial_moves_the_text_down() {
    // raise 3 (sink 1): the image's under content edge on the first line's baseline, the
    // first line moved down 2 lines.
    let (p, _, img) = atomic_para(|p, b| p.image(b, 30, 30, lettered(Style { height: Size::Length(px(30)), ..Style::default() }, InitialLetter::raise(3.0))));
    let l = p.layout();
    assert_eq!(at(&l, "bc"), (30.0, 42.5));
    assert_eq!(l.r(img).1, 42.5 + 16.0 - 30.0);
}
