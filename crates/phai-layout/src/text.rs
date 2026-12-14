//! Text for inline layout (ล5): the text properties inline layout reads (CSS 2.2 §10.8,
//! css-inline-3, css-text-3, css-text-4) and the shaper the host supplies.
//!
//! Layout never opens a font. The host gives it a `TextShaper`: font metrics, the advance of
//! each character of a run, and where a line may break (UAX #14, with a dictionary for Thai,
//! Lao, Khmer and Myanmar). So the engine has no dependency, and the same layout runs with
//! the host's fonts on Windows, on Phai OS and in tests (`SimpleShaper` here; the tests have
//! one with a small Thai word list).

use crate::geom::Au;
use crate::style::LengthPercentage;

/// A font as the host knows it: layout hands it back to the shaper and never looks inside.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FontKey {
    /// The host's own number for the font (its family, weight and style).
    pub id: u32,
    /// The computed `font-size`.
    pub size: Au,
}

impl FontKey {
    pub const fn new(id: u32, size: Au) -> Self {
        FontKey { id, size }
    }
}

impl Default for FontKey {
    fn default() -> Self {
        FontKey { id: 0, size: Au::from_px(16) }
    }
}

/// A font's metrics at its size (CSS 2.2 §10.8.1: "A to mean that height ... and D the
/// depth"; css-inline-3 §5.3 "line gap metric").
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct FontMetrics {
    /// A: the ascent above the alphabetic baseline.
    pub ascent: Au,
    /// D: the descent below it.
    pub descent: Au,
    /// The line gap, added half above and half below for `line-height: normal`.
    pub line_gap: Au,
    /// The x-height (`vertical-align: middle`).
    pub x_height: Au,
    /// The advance of "0" (the `ch` unit: tab stops "less than 0.5ch").
    pub zero_advance: Au,
    /// How far `vertical-align: sub` lowers a box and `super` raises it ("the proper position
    /// for subscripts of the parent's box", CSS 2.2 §10.8.1).
    pub subscript_offset: Au,
    pub superscript_offset: Au,
}

/// One character of a shaped run.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ShapedChar {
    /// Its advance in the inline direction (zero for a mark that joins the one before it).
    pub advance: Au,
    /// It starts a typographic character unit (a grapheme cluster): "CSS never allows soft
    /// wrap opportunities within typographic character units" (css-text-3 §5.6).
    pub cluster_start: bool,
}

/// What the host's line breaker is asked for (css-text-3 §5.3 `line-break`, css-text-4
/// `word-break: manual`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct BreakOptions {
    pub strictness: LineBreak,
    /// Break Thai, Lao, Khmer and Myanmar words with the dictionary (css-text-3 §5.1: "a
    /// lexical resource is needed to correctly identify soft wrap opportunities in such
    /// texts").
    pub lexical: bool,
}

/// Shaping and line-break analysis, supplied by the host.
pub trait TextShaper {
    /// The metrics of `font`.
    fn metrics(&self, font: FontKey) -> FontMetrics;

    /// Shape `text` in `font`: push one `ShapedChar` per `char` of `text`, in order.
    fn shape(&self, text: &str, font: FontKey, out: &mut Vec<ShapedChar>);

    /// The soft wrap opportunities in `text` (UAX #14 with dictionary words where `lexical`):
    /// push the index (in `char`s) of each character a line may break before, in increasing
    /// order. White space is ordinary text here: a break after a space is before the next
    /// character. U+FFFC stands for an atomic inline.
    fn break_opportunities(&self, text: &[char], options: BreakOptions, out: &mut Vec<u32>);
}

/// A shaper with no fonts: every character half an em wide, spaces a quarter, marks zero;
/// breaks after spaces, around ideographs and at U+200B. For a host that has none yet;
/// Thai words are not found without a dictionary, so Thai breaks only at spaces.
#[derive(Clone, Copy, Debug, Default)]
pub struct SimpleShaper;

/// A combining mark that joins the character before it (Thai above and below vowels and tone
/// marks, combining diacritics), joiners and variation selectors.
pub fn is_combining(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x0610..=0x061A | 0x064B..=0x065F
        | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x0EB1 | 0x0EB4..=0x0EBC | 0x0EC8..=0x0ECE
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200C | 0x200D | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F)
}

/// UAX #14 class SA (South East Asian: Thai, Lao, Myanmar, Khmer, Tai scripts): words are
/// found by a dictionary, not by spaces.
pub fn is_south_east_asian(c: char) -> bool {
    matches!(c as u32, 0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x1950..=0x19DF | 0x1A20..=0x1AAF | 0xAA60..=0xAADF)
}

/// Ideographs and kana, between which lines may break (UAX #14 class ID, roughly).
pub fn is_ideographic(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x2FFF | 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF)
}

impl TextShaper for SimpleShaper {
    fn metrics(&self, font: FontKey) -> FontMetrics {
        let s = font.size;
        FontMetrics {
            ascent: s.scale_by(0.8),
            descent: s.scale_by(0.2),
            line_gap: Au::ZERO,
            x_height: s / 2,
            zero_advance: s / 2,
            subscript_offset: s / 5,
            superscript_offset: s / 3,
        }
    }

    fn shape(&self, text: &str, font: FontKey, out: &mut Vec<ShapedChar>) {
        for c in text.chars() {
            let combining = is_combining(c);
            let advance = if combining || c == '\u{200B}' {
                Au::ZERO
            } else if c == ' ' || c == '\u{A0}' {
                font.size / 4
            } else if is_ideographic(c) {
                font.size
            } else {
                font.size / 2
            };
            out.push(ShapedChar { advance, cluster_start: !combining });
        }
    }

    fn break_opportunities(&self, text: &[char], _options: BreakOptions, out: &mut Vec<u32>) {
        for i in 1..text.len() {
            let (a, b) = (text[i - 1], text[i]);
            let after_space = (a == ' ' || a == '\t' || a == '\u{200B}') && b != ' ' && b != '\t';
            let ideo = (is_ideographic(a) || is_ideographic(b)) && !is_combining(b);
            let object = (a == '\u{FFFC}' || b == '\u{FFFC}') && b != ' ';
            if after_space || ideo || object || (a == '-' && b.is_alphanumeric()) {
                out.push(i as u32);
            }
        }
    }
}

/// `line-height` (CSS 2.2 §10.8.1), computed: a percentage is already a length.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum LineHeight {
    /// "a 'reasonable' value based on the font of the element": A + D and the line gap.
    #[default]
    Normal,
    /// "The used value of the property is this number multiplied by the element's font size."
    Number(f32),
    /// "The specified length is used in the calculation of the line box height."
    Length(Au),
}

impl LineHeight {
    /// The used line height of text in `font` with metrics `m`.
    pub fn resolve(self, font: FontKey, m: &FontMetrics) -> Au {
        match self {
            LineHeight::Normal => m.ascent + m.descent + m.line_gap,
            LineHeight::Number(n) => font.size.scale_by(n),
            LineHeight::Length(l) => l,
        }
    }
}

/// `vertical-align` (CSS 2.2 §10.8.1), computed.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum VerticalAlign {
    #[default]
    Baseline,
    Sub,
    Super,
    TextTop,
    TextBottom,
    Middle,
    Top,
    Bottom,
    /// "Raise (positive value) or lower (negative value) the box by this distance".
    Length(Au),
    /// The same, "a percentage of the 'line-height' value" (in percent).
    Percent(f32),
}

/// `white-space-collapse` (css-text-4 §3.1); `white-space` is its shorthand with
/// `text-wrap-mode`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum WhiteSpaceCollapse {
    #[default]
    Collapse,
    /// "discard all white space in the element".
    Discard,
    Preserve,
    /// "collapses consecutive white space characters, but preserves segment breaks".
    PreserveBreaks,
    /// "prevents user agents from collapsing sequences of white space, and converts tabs and
    /// segment breaks to spaces".
    PreserveSpaces,
    /// As `preserve`, but "Any sequence of preserved white space ... always takes up space,
    /// including at the end of the line", with a soft wrap opportunity after each.
    BreakSpaces,
}

/// `text-wrap-mode` (css-text-4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextWrapMode {
    #[default]
    Wrap,
    NoWrap,
}

/// `text-align-all` (css-text-3 §7.1; `text-align` sets it). `match-parent` is computed away
/// by the host (to the parent's value with start and end made left or right).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextAlign {
    #[default]
    Start,
    End,
    Left,
    Right,
    Center,
    Justify,
}

/// `text-align-last` (css-text-3 §7.3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextAlignLast {
    #[default]
    Auto,
    Start,
    End,
    Left,
    Right,
    Center,
    Justify,
}

/// `text-indent` (css-text-3 §8.1).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct TextIndent {
    pub length: LengthPercentage,
    /// "Inverts which lines are affected."
    pub hanging: bool,
    /// "Indentation affects the first line of each block container and each line after a
    /// forced line break (but not lines after a soft wrap break)."
    pub each_line: bool,
}

/// `word-break` (css-text-3 §5.2, css-text-4 `manual`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum WordBreak {
    #[default]
    Normal,
    BreakAll,
    KeepAll,
    /// "the same effect as 'word-break: normal' and 'overflow-wrap: anywhere'".
    BreakWord,
    /// "Behaves the same as 'word-break/normal', except that lexical breaking must not be
    /// performed".
    Manual,
}

/// `line-break` (css-text-3 §5.3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum LineBreak {
    #[default]
    Auto,
    Loose,
    Normal,
    Strict,
    /// "There is a soft wrap opportunity around every typographic character unit".
    Anywhere,
}

/// `overflow-wrap` (css-text-3 §5.5).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum OverflowWrap {
    #[default]
    Normal,
    Anywhere,
    BreakWord,
}

/// `tab-size` (css-text-3 §4.2).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TabSize {
    /// "the measure as a multiple of the advance width of the space character (U+0020)".
    Spaces(f32),
    Length(Au),
}

impl Default for TabSize {
    fn default() -> Self {
        TabSize::Spaces(8.0)
    }
}

/// The text properties inline layout reads from a box. Most are inherited: the host gives
/// each box its computed values.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct InlineStyle {
    pub font: FontKey,
    pub line_height: LineHeight,
    /// Not inherited: an inline-level box's own.
    pub vertical_align: VerticalAlign,
    pub white_space_collapse: WhiteSpaceCollapse,
    pub text_wrap_mode: TextWrapMode,
    pub text_align: TextAlign,
    pub text_align_last: TextAlignLast,
    pub text_indent: TextIndent,
    /// Additional spacing at each word separator (css-text-3 §9.1), computed to a length.
    pub word_spacing: Au,
    /// Additional spacing at each typographic character unit (css-text-3 §9.2).
    pub letter_spacing: Au,
    pub word_break: WordBreak,
    pub line_break: LineBreak,
    pub overflow_wrap: OverflowWrap,
    pub tab_size: TabSize,
}

impl InlineStyle {
    /// Every property at its initial value (`font` the host's font 0 at 16px).
    pub const INITIAL: InlineStyle = InlineStyle {
        font: FontKey::new(0, Au::from_px(16)),
        line_height: LineHeight::Normal,
        vertical_align: VerticalAlign::Baseline,
        white_space_collapse: WhiteSpaceCollapse::Collapse,
        text_wrap_mode: TextWrapMode::Wrap,
        text_align: TextAlign::Start,
        text_align_last: TextAlignLast::Auto,
        text_indent: TextIndent { length: LengthPercentage::ZERO, hanging: false, each_line: false },
        word_spacing: Au::ZERO,
        letter_spacing: Au::ZERO,
        word_break: WordBreak::Normal,
        line_break: LineBreak::Auto,
        overflow_wrap: OverflowWrap::Normal,
        tab_size: TabSize::Spaces(8.0),
    };

    /// `white-space: normal | pre | nowrap | pre-wrap | pre-line | break-spaces` (css-text-4
    /// §3.4's table), as this style with those two longhands set.
    pub fn with_white_space(mut self, value: &str) -> Self {
        let (c, w) = match value {
            "pre" => (WhiteSpaceCollapse::Preserve, TextWrapMode::NoWrap),
            "nowrap" => (WhiteSpaceCollapse::Collapse, TextWrapMode::NoWrap),
            "pre-wrap" => (WhiteSpaceCollapse::Preserve, TextWrapMode::Wrap),
            "pre-line" => (WhiteSpaceCollapse::PreserveBreaks, TextWrapMode::Wrap),
            "break-spaces" => (WhiteSpaceCollapse::BreakSpaces, TextWrapMode::Wrap),
            _ => (WhiteSpaceCollapse::Collapse, TextWrapMode::Wrap),
        };
        self.white_space_collapse = c;
        self.text_wrap_mode = w;
        self
    }

    /// Lines may wrap (css-text-3 §3: wrapping "as specified by the 'white-space' property").
    pub fn wraps(&self) -> bool {
        self.text_wrap_mode == TextWrapMode::Wrap
    }
}

impl Default for InlineStyle {
    fn default() -> Self {
        InlineStyle::INITIAL
    }
}

/// What a text fragment shows (`BoxTree::text_piece`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TextPiece {
    /// The bytes of the run's own text it comes from.
    pub source: std::ops::Range<usize>,
    /// The text to draw, after white space processing (collapsed spaces gone, a collapsed
    /// segment break made a space, spaces trimmed at the line's ends left out).
    pub text: String,
}
