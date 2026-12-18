//! `hyphens` (css-text-3 §5.4): soft hyphens break a word with a hyphen at the line's end,
//! `none` takes them away, `auto` asks the host's hyphenation resource; the hyphen counts in
//! whether a break fits and in min-content.
//!
//! The test font at 20px: letters 10, spaces 5, the hyphen (U+2010) 10.

mod inline_util;
mod speed;

use inline_util::*;
use phai_layout::*;

const SHY: char = '\u{AD}';
const HY: char = '\u{2010}';

/// The test shaper, with "hyphenation" hyphenated as hy-phen-ation in language 1.
struct Hyph;

impl TextShaper for Hyph {
    fn metrics(&self, font: FontKey) -> FontMetrics {
        TestShaper.metrics(font)
    }
    fn shape(&self, text: &str, font: FontKey, out: &mut Vec<ShapedChar>) {
        TestShaper.shape(text, font, out)
    }
    fn break_opportunities(&self, text: &[char], options: BreakOptions, out: &mut Vec<u32>) {
        TestShaper.break_opportunities(text, options, out)
    }
    fn hyphenate(&self, word: &[char], lang: LangKey, out: &mut Vec<u32>) {
        let w: String = word.iter().collect();
        if lang == LangKey(1) && w == "hyphenation" {
            out.extend([2, 6]);
        }
    }
}

fn para(width: i32, text: &str, st: InlineStyle) -> L {
    let mut p = P::new(width);
    p.tree.set_text_shaper(Box::new(Hyph));
    let r = p.root;
    p.text_with(r, text, st);
    p.layout()
}

fn s(parts: &[&str]) -> String {
    parts.concat()
}

#[test]
fn a_soft_hyphen_breaks_the_word_with_a_hyphen() {
    let l = para(60, &format!("abc{SHY}defgh"), base());
    assert_eq!(l.lines(), vec![format!("abc{SHY}{HY}"), "defgh".to_string()]);
    let t = l.texts()[0].clone();
    assert_eq!(t.w, 40.0);
    let piece = t.piece.unwrap();
    assert!(piece.hyphen);
    // No caret stop after the hyphen: the end is before it.
    assert_eq!(t.carets.last(), Some(&(5, 30.0)));
    assert_eq!(l.texts()[1].x, 0.0);
}

#[test]
fn an_unbroken_soft_hyphen_is_not_drawn() {
    let l = para(200, &format!("abc{SHY}defgh"), base());
    assert_eq!(l.lines(), vec![format!("abc{SHY}defgh")]);
    assert_eq!(l.texts()[0].w, 80.0);
    assert!(!l.texts()[0].piece.as_ref().unwrap().hyphen);
}

#[test]
fn hyphens_none_does_not_break_at_a_soft_hyphen() {
    let l = para(60, &format!("abc{SHY}defgh"), ist(|s| s.hyphens = Hyphens::None));
    assert_eq!(l.lines(), vec![format!("abc{SHY}defgh")]);
}

#[test]
fn the_hyphen_must_fit() {
    // In 45: "ab-" (30) fits, "abcd-" (50) would not: the line breaks after "ab".
    let l = para(45, &format!("ab{SHY}cd{SHY}ef gh"), base());
    assert_eq!(l.lines(), vec![format!("ab{SHY}{HY}"), format!("cd{SHY}ef"), "gh".to_string()]);
}

#[test]
fn a_space_is_preferred_where_it_comes_later() {
    // In 70: "abc def" (65) fits; the soft hyphen in "ghi" is not needed.
    let l = para(70, &format!("abc def gh{SHY}ij"), base());
    assert_eq!(l.lines(), vec!["abc def".to_string(), format!("gh{SHY}ij")]);
}

#[test]
fn hyphens_auto_asks_the_hosts_resource() {
    let auto = ist(|s| {
        s.hyphens = Hyphens::Auto;
        s.lang = Some(LangKey(1));
    });
    let l = para(75, "hyphenation", auto);
    assert_eq!(l.lines(), vec![s(&["hyphen", "\u{2010}"]), "ation".to_string()]);
    assert_eq!(l.texts()[0].w, 70.0);
    // The text keeps its source: the first piece is bytes 0..6.
    assert_eq!(l.texts()[0].source, Some(0..6));
}

#[test]
fn hyphens_auto_needs_a_known_language() {
    let no_lang = ist(|s| s.hyphens = Hyphens::Auto);
    assert_eq!(para(75, "hyphenation", no_lang).lines(), vec!["hyphenation".to_string()]);
    let other = ist(|s| {
        s.hyphens = Hyphens::Auto;
        s.lang = Some(LangKey(2));
    });
    assert_eq!(para(75, "hyphenation", other).lines(), vec!["hyphenation".to_string()]);
    // manual does not ask.
    let manual = ist(|s| s.lang = Some(LangKey(1)));
    assert_eq!(para(75, "hyphenation", manual).lines(), vec!["hyphenation".to_string()]);
}

#[test]
fn min_content_counts_the_hyphen() {
    // A float of "abcdef-gh": its widest piece is "abcdef" and the hyphen, 70.
    let mut p = P::new(10);
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, ..block(base()) });
    p.text(f, &format!("abcdef{SHY}gh"));
    let l = p.layout();
    assert_eq!(l.r(f).2, 70.0);
    assert_eq!(l.lines(), vec![format!("abcdef{SHY}{HY}"), "gh".to_string()]);
}

#[test]
fn the_hyphen_takes_the_place_of_end_letter_spacing() {
    // letter-spacing 2: "abc" is 36 with spacing after each letter; at the end of a line the
    // last one is taken back, but a hyphenated line ends in the hyphen instead: 36 + 10.
    let l = para(60, &format!("abc{SHY}defgh"), ist(|s| s.letter_spacing = px(2)));
    assert_eq!(l.texts()[0].w, 46.0);
}

#[test]
fn right_to_left_hyphenated_text() {
    let l = para(60, &format!("אבג{SHY}דהוזח"), base());
    let t = l.texts()[0].clone();
    assert_eq!(t.text.as_deref(), Some(format!("אבג{SHY}{HY}").as_str()));
    // One piece in the word's direction: the hyphen on its left, after the soft hyphen; the
    // paragraph is ltr, so the piece is at the line's start; its end caret 10 from its left
    // edge.
    assert_eq!((t.x, t.w), (0.0, 40.0));
    assert_eq!(t.carets.last().map(|c| c.1), Some(10.0));
}

#[test]
fn many_soft_hyphens_in_linear_time() {
    speed::grows_linearly(20_000, |n| {
        let word = format!("ab{SHY}cd{SHY}ef ");
        let text = word.repeat(n);
        let start = std::time::Instant::now();
        let l = para(45, &text, base());
        let took = start.elapsed().as_secs_f64();
        assert_eq!(l.lines().len(), 2 * n);
        took
    });
}
