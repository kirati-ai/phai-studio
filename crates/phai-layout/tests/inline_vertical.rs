//! Vertical text (css-writing-modes-4 §4-§5, §9): the central baseline, `text-orientation`
//! and `text-combine-upright`.

mod inline_util;

use inline_util::*;
use phai_layout::*;

fn vrl(inline: InlineStyle) -> Style {
    Style { writing_mode: WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr), ..block(inline) }
}

#[test]
fn vertical_text_aligns_on_the_central_baseline() {
    // "In vertical typographic mode, the central baseline is used as the dominant baseline
    // when 'text-orientation' is mixed or upright" (§4.2); an image's "central baseline is
    // assumed to be halfway between the under and over margin edges of the box" (§4.3). The
    // line (20 wide, its baseline 10 from its right side) holds a 10 by 10 image centred on it.
    let mut p = P::with(800, vrl(base()));
    let r = p.root;
    p.text(r, "a");
    let img = p.image(r, 10, 10, Style::default());
    let l = p.layout();
    assert_eq!(l.r(img).0, 785.0);
    let t = l.texts()[0];
    assert_eq!((t.x, t.w), (780.0, 20.0));
    assert_eq!(t.baseline, Some(790.0));
}

#[test]
fn sideways_text_aligns_on_the_alphabetic_baseline() {
    // "Otherwise the alphabetic baseline is used": the baseline 16 from the over side, the
    // image's bottom (here its left, the under side) on it.
    let mut p = P::with(800, vrl(ist(|s| s.text_orientation = TextOrientation::Sideways)));
    let r = p.root;
    p.text_with(r, "a", ist(|s| s.text_orientation = TextOrientation::Sideways));
    let img = p.image(r, 10, 10, Style::default());
    let l = p.layout();
    assert_eq!(l.r(img).0, 784.0);
    assert_eq!(l.texts()[0].baseline, Some(784.0));
}

#[test]
fn sideways_writing_modes_are_horizontal_typographic_mode() {
    // sideways-rl lays text out "as if in a horizontal layout, but rotated": alphabetic.
    let mut p = P::with(800, Style { writing_mode: WritingMode::new(BlockFlow::SidewaysRl, Direction::Ltr), ..block(base()) });
    let r = p.root;
    p.text(r, "a");
    let img = p.image(r, 10, 10, Style::default());
    let l = p.layout();
    assert_eq!(l.r(img).0, 784.0);
}

#[test]
fn the_central_baseline_of_bigger_text() {
    // Each content area is centred on the line's baseline: 40px text (content 40) and 20px
    // text (content 20) share a centre line 20 from the over side.
    let mut p = P::with(800, vrl(base()));
    let r = p.root;
    let a = p.text(r, "a");
    let b = p.text_with(r, "b", ist(|s| s.font = FontKey::new(0, px(40))));
    let l = p.layout();
    assert_eq!(l.r(b).0, 760.0);
    assert_eq!(l.r(a).0, 770.0);
}

#[test]
fn upright_letters_take_an_em_each() {
    // "Typographic character units are individually typeset upright in vertical lines with
    // vertical font metrics. The UA must synthesize vertical font metrics" (§5.1.1): an em.
    let mut p = P::with(800, vrl(ist(|s| s.text_orientation = TextOrientation::Upright)));
    let r = p.root;
    p.text_with(r, "ab", ist(|s| s.text_orientation = TextOrientation::Upright));
    assert_eq!(p.layout().texts()[0].h, 40.0);
    // mixed: Latin sideways (its horizontal advances), ideographs upright.
    let mut p = P::with(800, vrl(base()));
    let r = p.root;
    p.text(r, "ab");
    assert_eq!(p.layout().texts()[0].h, 20.0);
    let mut p = P::with(800, vrl(base()));
    let r = p.root;
    p.text(r, "漢字");
    assert_eq!(p.layout().texts()[0].h, 40.0);
}

#[test]
fn upright_text_is_left_to_right_for_bidi() {
    // upright "for the purposes of bidi reordering, causes all characters to be treated as
    // strong LTR" (§5.1): Hebrew upright is not reversed.
    let up = ist(|s| s.text_orientation = TextOrientation::Upright);
    let mut p = P::with(800, vrl(up));
    let r = p.root;
    p.text_with(r, "\u{5D0}\u{5D1} c", up);
    let l = p.layout();
    assert_eq!(l.texts().len(), 1);
    assert_eq!(l.texts()[0].level, Some(0));
    let mut p = P::with(800, vrl(base()));
    let r = p.root;
    p.text(r, "\u{5D0}\u{5D1} c");
    assert!(p.layout().texts().iter().any(|t| t.level == Some(1)), "mixed: Hebrew is right to left");
}

/// A vertical-rl paragraph of `parts` (text, its `text-combine-upright`), each run in a
/// span of its own; the text fragments.
fn combine(parts: &[(&str, TextCombineUpright)], font: u32) -> Vec<It> {
    let mut p = P::with(800, vrl(base()));
    let r = p.root;
    for &(t, tcu) in parts {
        let st = ist(|s| {
            s.text_combine_upright = tcu;
            s.font = FontKey::new(font, px(20));
        });
        let sp = p.span(r, st);
        p.text_with(sp, t, st);
    }
    p.layout().texts().into_iter().cloned().collect()
}

fn find<'a>(t: &'a [It], s: &str) -> &'a It {
    t.iter().find(|i| i.text.as_deref() == Some(s)).unwrap_or_else(|| panic!("no {s:?} in {t:?}"))
}

#[test]
fn combined_text_takes_one_em() {
    // "The effective size of the composition is assumed to be 1em square"; "the square is
    // centered between the text-over and text-under baselines of its parent inline box"
    // (§9.1.2). Font 1's content area is 24 (A 18 + D 6); the square 20 is centred in it.
    let t = combine(&[("年", TextCombineUpright::None), ("123", TextCombineUpright::All), ("月", TextCombineUpright::None)], 1);
    let c = find(&t, "123");
    assert_eq!((c.w, c.h), (20.0, 20.0));
    let year = find(&t, "年");
    assert_eq!(c.y, year.y + year.h);
    assert_eq!(c.x, year.x + 2.0);
    let month = find(&t, "月");
    assert_eq!(month.y, c.y + 20.0);
}

#[test]
fn combine_all_leaves_out_spaces_at_its_ends() {
    // "Any document white space included at the start/end of the combined text is processed
    // as at the start/end of such an inline block".
    let t = combine(&[("年", TextCombineUpright::None), (" 12 ", TextCombineUpright::All), ("月", TextCombineUpright::None)], 0);
    assert_eq!(find(&t, "12").h, 20.0);
}

#[test]
fn combine_digits_takes_short_digit_runs() {
    // "each maximal sequence of consecutive ASCII digits ... that has as many or fewer digits
    // than the specified integer".
    let mut p = P::with(800, vrl(base()));
    let r = p.root;
    let st = ist(|s| s.text_combine_upright = TextCombineUpright::Digits(2));
    p.text_with(r, "平成20年4月123日", st);
    let l = p.layout();
    let t: Vec<It> = l.texts().into_iter().cloned().collect();
    assert_eq!(find(&t, "20").h, 20.0);
    assert_eq!(find(&t, "4").h, 20.0);
    // Three digits are too many: laid out sideways, 10 each, with the text around them.
    assert!(t.iter().any(|i| i.text.as_deref().is_some_and(|s| s.contains("123"))));
    let total: f32 = t.iter().map(|i| i.h).sum();
    // 平成 40, 20 20, 年 20, 4 20, 月 20, 123 30, 日 20.
    assert_eq!(total, 170.0);
}

#[test]
fn a_sequence_split_by_a_box_boundary_does_not_combine() {
    // §9.1.1: "<tcy>12<span>34</span></tcy>" with digits 4: "no text would combine"; but in
    // "12<tcy>34</tcy>" the 34 combines. (Three digits here, so combining shows.)
    let d4 = TextCombineUpright::Digits(4);
    let t = combine(&[("123", d4), ("4", d4)], 0);
    assert_eq!(find(&t, "123").h, 30.0);
    assert_eq!(find(&t, "4").h, 10.0);
    let t = combine(&[("12", TextCombineUpright::None), ("345", d4)], 0);
    assert_eq!(find(&t, "345").h, 20.0);
}

#[test]
fn combining_only_works_in_vertical_text() {
    // "This property only has an effect in vertical writing modes."
    let mut p = P::new(800);
    let r = p.root;
    p.text_with(r, "123", ist(|s| s.text_combine_upright = TextCombineUpright::All));
    assert_eq!(p.layout().texts()[0].w, 30.0);
}
