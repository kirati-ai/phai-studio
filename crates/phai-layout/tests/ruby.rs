//! Ruby (css-ruby-1): bases paired with annotations (§2.3), each pair a column as wide as
//! its widest part (§3.2), annotations over or under (§3.1), spread by `ruby-align` (§4.1),
//! the line tall enough for them, breaks only between columns.
//!
//! The test font: letters half an em, ideographs and kana an em, spaces a quarter. Bases at
//! 20px (a letter 10, an ideograph 20, 20px lines with the baseline 16 down), annotations at
//! 10px (a letter 5, kana 10, 10px lines with the baseline 8 down).

mod inline_util;

use inline_util::*;
use phai_layout::*;

fn small() -> InlineStyle {
    ist(|s| s.font = FontKey::new(0, px(10)))
}

fn part(kind: RubyDisplay, inline: InlineStyle) -> Style {
    Style { ruby: kind, ..span_style(inline) }
}

struct R {
    p: P,
    ruby: NodeId,
}

impl R {
    fn new(width: i32) -> R {
        let mut p = P::new(width);
        let r = p.root;
        let ruby = p.add(r, part(RubyDisplay::Container, base()));
        R { p, ruby }
    }
    fn base(&mut self, text: &str) -> NodeId {
        self.base_with(text, base())
    }
    fn base_with(&mut self, text: &str, st: InlineStyle) -> NodeId {
        let b = self.p.add(self.ruby, part(RubyDisplay::Base, st));
        self.p.text_with(b, text, st);
        b
    }
    fn note(&mut self, text: &str) -> NodeId {
        self.note_with(text, small())
    }
    fn note_with(&mut self, text: &str, st: InlineStyle) -> NodeId {
        let t = self.p.add(self.ruby, part(RubyDisplay::Text, st));
        self.p.text_with(t, text, st);
        t
    }
    fn space(&mut self) {
        let r = self.ruby;
        self.p.text(r, " ");
    }
}

/// (x, y, w) of the text fragment `s`.
fn text(l: &L, s: &str) -> (f32, f32, f32) {
    let t = l.texts().into_iter().find(|t| t.text.as_deref() == Some(s)).unwrap_or_else(|| panic!("no {s:?} in {:?}", l.lines()));
    (t.x, t.y, t.w)
}

#[test]
fn an_annotation_sits_over_its_base() {
    let mut r = R::new(400);
    r.base("漢");
    r.note("かん");
    let l = r.p.layout();
    assert_eq!(text(&l, "かん"), (0.0, 0.0, 20.0));
    assert_eq!(text(&l, "漢"), (0.0, 10.0, 20.0));
    // The line holds the annotation: 10 + 20.
    assert_eq!(l.height(), 30.0);
}

#[test]
fn the_column_is_as_wide_as_its_widest_part() {
    // A narrow annotation is centred over its base (one character: no justification
    // opportunity); a narrow base under a wide annotation too.
    let mut r = R::new(400);
    r.base("AB");
    r.note("x");
    r.base("C");
    r.note("abcd");
    let l = r.p.layout();
    assert_eq!(text(&l, "x"), (7.5, 0.0, 5.0));
    assert_eq!(text(&l, "AB").0, 0.0);
    // The second column starts at 20 and is 20 wide; C (10) in its middle.
    assert_eq!(text(&l, "abcd"), (20.0, 0.0, 20.0));
    assert_eq!(text(&l, "C"), (25.0, 10.0, 10.0));
}

fn aligned(align: RubyAlign) -> L {
    let mut r = R::new(400);
    r.base_with("AB", ist(|s| s.ruby_align = align));
    r.note("abcdef");
    r.p.layout()
}

fn letters(l: &L) -> Vec<f32> {
    // The base's fragments: one per justified piece or the whole.
    let mut x: Vec<f32> = l.texts().into_iter().filter(|t| t.y > 5.0).map(|t| t.x).collect();
    x.sort_by(|a, b| a.partial_cmp(b).unwrap());
    x
}

#[test]
fn ruby_align_spreads_the_base() {
    // A 20px base in a 30px column (the annotation's 6 x 5).
    let start = aligned(RubyAlign::Start);
    assert_eq!(text(&start, "AB"), (0.0, 10.0, 20.0));
    let center = aligned(RubyAlign::Center);
    assert_eq!(text(&center, "AB"), (5.0, 10.0, 20.0));
    // space-between: the 10px goes between A and B.
    let between = aligned(RubyAlign::SpaceBetween);
    let t = between.texts().into_iter().find(|t| t.y > 5.0).unwrap().clone();
    assert_eq!((t.x, t.w), (0.0, 30.0));
    assert_eq!(t.carets, vec![(0, 0.0), (1, 20.0), (2, 30.0)]);
    // space-around: one gap and two halves: 5 between, 2.5 at each end.
    let around = aligned(RubyAlign::SpaceAround);
    let t = around.texts().into_iter().find(|t| t.y > 5.0).unwrap().clone();
    assert_eq!((t.x, t.w), (2.5, 25.0));
    assert_eq!(t.carets, vec![(0, 0.0), (1, 15.0), (2, 25.0)]);
    assert_eq!(letters(&around), vec![2.5]);
}

#[test]
fn under_puts_the_annotation_below() {
    let mut r = R::new(400);
    r.base("漢");
    r.note_with("かん", ist(|s| {
        s.font = FontKey::new(0, px(10));
        s.ruby_position = RubyPosition::Under;
    }));
    let l = r.p.layout();
    assert_eq!(text(&l, "漢"), (0.0, 0.0, 20.0));
    assert_eq!(text(&l, "かん"), (0.0, 20.0, 20.0));
    assert_eq!(l.height(), 30.0);
}

#[test]
fn a_second_level_alternates_under() {
    // ruby-position: alternate: the first level over, the second (a text container) under.
    let mut r = R::new(400);
    r.base("漢");
    r.note("かん");
    let rtc = r.p.add(r.ruby, part(RubyDisplay::TextContainer, small()));
    let rt = r.p.add(rtc, part(RubyDisplay::Text, small()));
    r.p.text_with(rt, "kan", small());
    let l = r.p.layout();
    assert_eq!(text(&l, "かん").1, 0.0);
    assert_eq!(text(&l, "漢").1, 10.0);
    assert_eq!(text(&l, "kan").1, 30.0);
    assert_eq!(l.height(), 40.0);
}

#[test]
fn annotations_pair_by_index_and_spaces_between_bases_stay() {
    // WPT ruby-annotation-pairing-001: <rb>W</rb> <rb>Z</rb> <rt>A</rt>: A over W, Z alone,
    // the space between them kept.
    let mut r = R::new(400);
    r.base("W");
    r.space();
    r.base("Z");
    r.space();
    r.note("A");
    let l = r.p.layout();
    assert_eq!(text(&l, "W").0, 0.0);
    assert_eq!(text(&l, "A"), (2.5, 0.0, 5.0));
    assert_eq!(text(&l, "Z").0, 15.0);
}

#[test]
fn extra_annotations_pair_with_empty_bases() {
    let mut r = R::new(400);
    r.base("漢");
    r.note("かん");
    r.note("じ");
    let l = r.p.layout();
    assert_eq!(text(&l, "じ"), (20.0, 0.0, 10.0));
}

#[test]
fn a_text_container_with_text_spans_the_segment() {
    // <rb>漢<rb>字<rtc>かんじ: one annotation over both bases, one column 40 wide.
    let mut r = R::new(400);
    r.base("漢");
    r.base("字");
    let rtc = r.p.add(r.ruby, part(RubyDisplay::TextContainer, small()));
    r.p.text_with(rtc, "かんじ", small());
    let l = r.p.layout();
    assert_eq!(text(&l, "漢").0, 0.0);
    assert_eq!(text(&l, "字").0, 20.0);
    let a = l.texts().into_iter().find(|t| t.text.as_deref() == Some("かんじ")).unwrap().clone();
    // 30 in 40, two gaps: a share of 10 / 3, half of it at each end.
    assert!((a.x - 1.67).abs() < 0.02, "{}", a.x);
    assert_eq!(a.y, 0.0);
}

#[test]
fn base_containers_hold_the_bases() {
    let mut r = R::new(400);
    let rbc = r.p.add(r.ruby, part(RubyDisplay::BaseContainer, base()));
    for t in ["漢", "字"] {
        let rb = r.p.add(rbc, part(RubyDisplay::Base, base()));
        r.p.text(rb, t);
    }
    let rtc = r.p.add(r.ruby, part(RubyDisplay::TextContainer, small()));
    for t in ["かん", "じ"] {
        let rt = r.p.add(rtc, part(RubyDisplay::Text, small()));
        r.p.text_with(rt, t, small());
    }
    let l = r.p.layout();
    assert_eq!(text(&l, "かん").0, 0.0);
    assert_eq!(text(&l, "じ"), (25.0, 0.0, 10.0));
    assert_eq!(text(&l, "字").0, 20.0);
}

#[test]
fn lines_break_between_columns_only() {
    // Five 20px columns in 50px: two a line, never a base apart from its annotation.
    let mut r = R::new(50);
    for _ in 0..5 {
        r.base("漢");
        r.note("かん");
    }
    let l = r.p.layout();
    let bases: Vec<(f32, f32)> = l.texts().into_iter().filter(|t| t.text.as_deref() == Some("漢")).map(|t| (t.x, t.y)).collect();
    assert_eq!(bases, vec![(0.0, 10.0), (20.0, 10.0), (0.0, 40.0), (20.0, 40.0), (0.0, 70.0)]);
    let notes: Vec<(f32, f32)> = l.texts().into_iter().filter(|t| t.text.as_deref() == Some("かん")).map(|t| (t.x, t.y)).collect();
    assert_eq!(notes, vec![(0.0, 0.0), (20.0, 0.0), (0.0, 30.0), (20.0, 30.0), (0.0, 60.0)]);
}

#[test]
fn intrinsic_sizes_are_the_columns() {
    // A float holding "x" and a ruby of two columns (20 and 30): 10 + 20 + 30.
    let mut p = P::new(400);
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, ..block(base()) });
    p.text(f, "x");
    let ruby = p.add(f, part(RubyDisplay::Container, base()));
    for (b, t) in [("漢", "かん"), ("字", "abcdef")] {
        let rb = p.add(ruby, part(RubyDisplay::Base, base()));
        p.text(rb, b);
        let rt = p.add(ruby, part(RubyDisplay::Text, small()));
        p.text_with(rt, t, small());
    }
    assert_eq!(p.layout().r(f).2, 60.0);
}

#[test]
fn vertical_annotations_go_to_the_right() {
    // vertical-rl: over is the right side; the line's block axis runs right to left.
    let mut p = P::with(400, Style { writing_mode: WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr), height: Size::Length(px(400)), ..block(base()) });
    let r = p.root;
    let ruby = p.add(r, part(RubyDisplay::Container, base()));
    let rb = p.add(ruby, part(RubyDisplay::Base, base()));
    p.text(rb, "漢");
    let rt = p.add(ruby, part(RubyDisplay::Text, small()));
    p.text_with(rt, "かん", small());
    let l = p.layout();
    let b = text(&l, "漢");
    let a = l.texts().into_iter().find(|t| t.text.as_deref() == Some("かん")).unwrap().clone();
    assert!(a.x > b.0, "annotation {} right of base {}", a.x, b.0);
    assert_eq!(a.x, b.0 + 20.0);
}

#[test]
fn ruby_beside_text_shares_the_baseline() {
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "ab");
    let ruby = p.add(r, part(RubyDisplay::Container, base()));
    let rb = p.add(ruby, part(RubyDisplay::Base, base()));
    p.text(rb, "漢");
    let rt = p.add(ruby, part(RubyDisplay::Text, small()));
    p.text_with(rt, "かん", small());
    let l = p.layout();
    let ab = l.texts().into_iter().find(|t| t.text.as_deref() == Some("ab")).unwrap().clone();
    let kan = l.texts().into_iter().find(|t| t.text.as_deref() == Some("漢")).unwrap().clone();
    assert_eq!(ab.baseline, kan.baseline);
    assert_eq!(kan.x, 20.0);
}

#[test]
fn thousands_of_columns() {
    let time = |n: usize| {
        let mut r = R::new(600);
        for _ in 0..n {
            r.base("漢");
            r.note("かん");
        }
        let start = std::time::Instant::now();
        let l = r.p.layout();
        (start.elapsed().as_secs_f64(), l.height())
    };
    let (small, _) = time(1_250);
    let (big, h) = time(5_000);
    // 30 columns a line: 167 lines of 30px.
    assert_eq!(h, 167.0 * 30.0);
    // Four times the columns, about four times the time (the square would be 16), whatever
    // else the machine is doing.
    assert!(big < small * 8.0, "{small} s, {big} s");
}


// ---------------------------------------------------------------------------------------------
// Bases' and annotations' own boxes, floats and positioned boxes, ruby-merge, overhang

#[test]
fn a_bases_padding_and_an_annotations_border_count() {
    // css-ruby-1 §3.3: ruby bases and annotations take margins, borders and padding as inline
    // boxes do. The base 漢 with 5px padding each side: 30 wide, its text 5 in; the
    // annotation かん with a 1px border: 22 wide, centred over the 30.
    let mut r = R::new(400);
    let rb = r.p.add(r.ruby, Style { padding: PhysicalSides::all(LengthPercentage::px(5)), ..part(RubyDisplay::Base, base()) });
    r.p.text(rb, "漢");
    let centred = ist(|s| {
        s.font = FontKey::new(0, px(10));
        s.ruby_align = RubyAlign::Center;
    });
    let rt = r.p.add(r.ruby, Style { border_width: PhysicalSides::all(px(1)), ..part(RubyDisplay::Text, centred) });
    r.p.text_with(rt, "かん", centred);
    let l = r.p.layout();
    assert_eq!(text(&l, "漢").0, 5.0);
    assert_eq!(l.r(rb).2, 30.0);
    assert_eq!(l.r(rt).2, 22.0);
    assert_eq!(l.r(rt).0, 4.0);
    assert_eq!(text(&l, "かん").0, 5.0);
}

#[test]
fn floats_in_a_ruby_container_go_to_its_containing_block() {
    // §2.1.1: "floats ... are trapped by the ruby container's containing block": a float in
    // the container and one in a base, both beside the line, the column after them.
    let mut r = R::new(400);
    let f1 = r.p.add(r.ruby, Style { float: Float::Left, width: Size::px(30), height: Size::px(10), ..Style::default() });
    let rb = r.base("漢");
    let f2 = r.p.add(rb, Style { float: Float::Left, width: Size::px(15), height: Size::px(10), ..Style::default() });
    r.note("かん");
    let l = r.p.layout();
    assert_eq!(l.r(f1), (0.0, 0.0, 30.0, 10.0));
    assert_eq!(l.r(f2), (30.0, 0.0, 15.0, 10.0));
    assert_eq!(text(&l, "漢"), (45.0, 10.0, 20.0));
    assert_eq!(text(&l, "かん").0, 45.0);
}

#[test]
fn a_positioned_box_in_a_ruby_container_is_laid_out() {
    // An inline-level absolutely positioned box in an annotation: out of flow, its static
    // position at the ruby's start.
    let mut r = R::new(400);
    r.p.text(r.p.root, "ab");
    let ruby = r.p.add(r.p.root, part(RubyDisplay::Container, base()));
    r.ruby = ruby;
    r.base("漢");
    let rt = r.note("かん");
    let a = r.p.add(rt, Style { position: Position::Absolute, display_outer: DisplayOuter::Inline, width: Size::px(7), height: Size::px(7), ..Style::default() });
    let l = r.p.layout();
    let (x, _, w, h) = l.r(a);
    assert_eq!((w, h), (7.0, 7.0));
    assert_eq!(x, 20.0);
    assert_eq!(text(&l, "漢").0, 20.0);
}

fn merged(merge: RubyMerge, first: &str) -> L {
    let mut r = R::new(400);
    let st = ist(|s| {
        s.font = FontKey::new(0, px(10));
        s.ruby_merge = merge;
    });
    r.base("漢");
    r.base("字");
    r.note_with(first, st);
    r.note_with("じ", st);
    r.p.layout()
}

#[test]
fn ruby_merge_separate_keeps_each_annotation_over_its_base() {
    let l = merged(RubyMerge::Separate, "かんかん");
    assert_eq!(text(&l, "かんかん").0, 0.0);
    assert_eq!(text(&l, "漢").0, 10.0);
    assert_eq!(text(&l, "字").0, 40.0);
    assert_eq!(text(&l, "じ").0, 45.0);
}

#[test]
fn ruby_merge_merge_lays_the_annotations_out_across_the_bases() {
    // §4.2 merge: the annotations (40 + 10) in one box over both bases (40): the extra 10
    // shared by the two columns, each base centred in its 25.
    let l = merged(RubyMerge::Merge, "かんかん");
    assert_eq!(text(&l, "かんかん").0, 0.0);
    assert_eq!(text(&l, "じ").0, 40.0);
    assert_eq!(text(&l, "漢").0, 2.5);
    assert_eq!(text(&l, "字").0, 27.5);
}

#[test]
fn ruby_merge_auto_merges_only_when_an_annotation_is_too_wide() {
    // "かんかん" (40) is wider than 漢 (20): merged.
    let l = merged(RubyMerge::Auto, "かんかん");
    assert_eq!(text(&l, "字").0, 27.5);
    // "かん" (20) and "じ" (10) fit: separate, じ centred over 字.
    let l = merged(RubyMerge::Auto, "かん");
    assert_eq!(text(&l, "字").0, 20.0);
    assert_eq!(text(&l, "じ").0, 25.0);
}

#[test]
fn a_wide_annotation_overhangs_the_text_beside_it() {
    // §5.1: 漢 (20) under かんかんかん (60): the column may reach half the annotation's em
    // (5) over "ab" and "cd" on each side.
    let mut p = P::new(400);
    let root = p.root;
    p.text(root, "ab");
    let ruby = p.add(root, part(RubyDisplay::Container, base()));
    let rb = p.add(ruby, part(RubyDisplay::Base, base()));
    p.text(rb, "漢");
    let rt = p.add(ruby, part(RubyDisplay::Text, small()));
    p.text_with(rt, "かんかんかん", small());
    p.text(root, "cd");
    let l = p.layout();
    assert_eq!(text(&l, "かんかんかん").0, 15.0);
    assert_eq!(text(&l, "漢").0, 35.0);
    assert_eq!(text(&l, "cd").0, 70.0);
}

#[test]
fn no_overhang_at_the_start_of_a_line_or_beside_a_space() {
    let mut p = P::new(400);
    let root = p.root;
    let ruby = p.add(root, part(RubyDisplay::Container, base()));
    let rb = p.add(ruby, part(RubyDisplay::Base, base()));
    p.text(rb, "漢");
    let rt = p.add(ruby, part(RubyDisplay::Text, small()));
    p.text_with(rt, "かんかんかん", small());
    p.text(root, " cd");
    let l = p.layout();
    assert_eq!(text(&l, "かんかんかん").0, 0.0);
    assert_eq!(text(&l, "漢").0, 20.0);
    // 60 + a 5px space.
    assert_eq!(text(&l, " cd").0, 60.0);
}

fn centred_small() -> InlineStyle {
    ist(|s| {
        s.font = FontKey::new(0, px(10));
        s.ruby_align = RubyAlign::Center;
    })
}

/// The texts as (text, x, y).
fn placed(l: &L) -> Vec<(String, f32, f32)> {
    l.texts().into_iter().map(|t| (t.text.clone().unwrap_or_default(), t.x, t.y)).collect()
}

#[test]
fn a_column_wider_than_the_line_breaks_inside_its_base() {
    // §3.4.2: the base (130) breaks as on a 100px line, "aaaa bbbb" (85) and "cccc" (40); the
    // annotation (35) in as many pieces, "xx yy" and "zz", each piece over its base's piece,
    // aligned on its own; the second column on the next line.
    let mut r = R::new(100);
    r.base("aaaa bbbb cccc");
    r.note_with("xx yy zz", centred_small());
    let l = r.p.layout();
    assert_eq!(
        placed(&l),
        vec![
            ("xx yy".into(), 31.25, 0.0),
            ("aaaa bbbb".into(), 0.0, 10.0),
            ("zz".into(), 15.0, 30.0),
            ("cccc".into(), 0.0, 40.0),
        ]
    );
    assert_eq!(l.height(), 60.0);
}

#[test]
fn a_column_does_not_break_where_a_part_cannot() {
    // An annotation with no opportunity inside it: the column stays whole (and overflows).
    let mut r = R::new(100);
    r.base("aaaa bbbb cccc");
    r.note_with("xxxxxxxx", centred_small());
    let l = r.p.layout();
    assert_eq!(text(&l, "aaaa bbbb cccc"), (0.0, 10.0, 130.0));
    // white-space: nowrap in the base: the same.
    let mut r = R::new(100);
    let nowrap = base().with_white_space("nowrap");
    r.base_with("aaaa bbbb cccc", nowrap);
    r.note_with("xx yy zz", centred_small());
    let l = r.p.layout();
    assert_eq!(text(&l, "aaaa bbbb cccc"), (0.0, 10.0, 130.0));
}

#[test]
fn a_breakable_column_is_as_narrow_as_its_widest_word() {
    // Its min-content: the widest of its parts' min-content ("aaaa", 40), so a min-content
    // float holds it broken in three.
    let mut p = P::new(400);
    let root = p.root;
    let f = p.add(root, Style { float: Float::Left, width: Size::MinContent, ..block(base()) });
    let ruby = p.add(f, part(RubyDisplay::Container, base()));
    let rb = p.add(ruby, part(RubyDisplay::Base, base()));
    p.text(rb, "aaaa bbbb cccc");
    let rt = p.add(ruby, part(RubyDisplay::Text, centred_small()));
    p.text_with(rt, "xx yy zz", centred_small());
    let l = p.layout();
    assert_eq!(l.r(f).2, 40.0);
    assert_eq!(l.r(f).3, 90.0);
}
