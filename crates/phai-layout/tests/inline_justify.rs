//! Justification by `text-justify` (css-text-3 §7.4): Thai and CJK lines without spaces
//! stretch between their typographic character units.

mod inline_util;

use inline_util::*;
use phai_layout::*;

fn justify(tj: TextJustify) -> InlineStyle {
    ist(|s| {
        s.text_align = TextAlign::Justify;
        s.text_justify = tj;
    })
}

fn para(width: i32, tj: TextJustify, text: &str) -> L {
    let st = justify(tj);
    let mut p = P::with(width, block(st));
    let r = p.root;
    p.text_with(r, text, st);
    p.layout()
}

const THAI: &str = "สวัสดีครับภาษาไทย";

#[test]
fn a_thai_line_without_spaces_stretches_between_clusters() {
    // auto "falls back to inter-cluster behavior for lines that don't" have word separators or
    // CJK. Line 1 is สวัสดีครับ (70 of 100: 7 clusters, 6 opportunities, 5 each); the last line
    // is not justified.
    let l = para(100, TextJustify::Auto, THAI);
    let t = l.texts();
    assert_eq!(t.len(), 2);
    assert_eq!((t[0].text.as_deref(), t[0].w), (Some("สวัสดีครับ"), 100.0));
    assert_eq!(t[1].w, 70.0);
}

#[test]
fn inter_word_leaves_thai_without_spaces_alone() {
    // inter-word "adjusts spacing at word separators only".
    let t = para(100, TextJustify::InterWord, THAI);
    assert_eq!(t.texts()[0].w, 70.0);
    let t = para(100, TextJustify::None, THAI);
    assert_eq!(t.texts()[0].w, 70.0);
}

#[test]
fn ideographs_stretch_between_each_other() {
    // auto: "between CJK typographic letter units".
    let l = para(50, TextJustify::Auto, "漢字漢字漢字");
    let w: Vec<f32> = l.texts().iter().map(|t| t.w).collect();
    assert_eq!(w, vec![50.0, 50.0, 40.0]);
}

#[test]
fn space_goes_between_clusters_never_inside_one() {
    // An image after สวัสดี (4 clusters, 3 opportunities) and before ครับ (3 clusters, 2): 20
    // to share among 5, 4 each, so the image is at 40 + 12. Marks stay on their letters.
    let st = justify(TextJustify::Auto);
    let mut p = P::with(100, block(st));
    let r = p.root;
    p.text_with(r, "สวัสดี", st);
    let img = p.image(r, 10, 10, Style::default());
    p.text_with(r, "ครับภาษาไทย", st);
    let l = p.layout();
    assert_eq!(l.r(img).0, 52.0);
}

#[test]
fn spaces_come_first_when_a_line_has_them() {
    // auto: "primarily expanding word separators": a Thai line with a space stretches at the
    // space only (15 there), the image after it moving by all of it.
    let st = justify(TextJustify::Auto);
    let mut p = P::with(100, block(st));
    let r = p.root;
    p.text_with(r, "สวัสดี ", st);
    let img = p.image(r, 10, 10, Style::default());
    p.text_with(r, "ครับ ภาษาไทยภาษา", st);
    let l = p.layout();
    assert_eq!(l.r(img).0, 60.0);
}

#[test]
fn inter_character_stretches_every_letter() {
    // inter-character: "between each pair of adjacent typographic character units": "ab",
    // an image, "cd" (40 + 10 of 60; four opportunities, 2.5 each): the image at 25.
    let st = justify(TextJustify::InterCharacter);
    let mut p = P::with(60, block(st));
    let r = p.root;
    p.text_with(r, "ab", st);
    let img = p.image(r, 10, 10, Style::default());
    p.text_with(r, "cd efgh", st);
    let l = p.layout();
    assert_eq!(l.r(img).0, 25.0);
}

#[test]
fn the_last_line_is_not_justified() {
    let l = para(400, TextJustify::Auto, THAI);
    assert_eq!(l.texts()[0].w, 140.0);
}
