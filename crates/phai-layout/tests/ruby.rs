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
    let mut r = R::new(600);
    for _ in 0..5_000 {
        r.base("漢");
        r.note("かん");
    }
    let start = std::time::Instant::now();
    let l = r.p.layout();
    // 30 columns a line: 167 lines of 30px.
    assert_eq!(l.height(), 167.0 * 30.0);
    assert!(start.elapsed().as_secs_f32() < 3.0, "{:?}", start.elapsed());
}
