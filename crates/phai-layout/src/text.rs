//! Text for inline layout (ล5): the text properties inline layout reads (CSS 2.2 §10.8,
//! css-inline-3, css-text-3, css-text-4) and the shaper the host supplies.
//!
//! Layout never opens a font. The host gives it a `TextShaper`: font metrics, the advance of
//! each character of a run, and where a line may break (UAX #14, with a dictionary for Thai,
//! Lao, Khmer and Myanmar). So the engine has no dependency, and the same layout runs with
//! the host's fonts on Windows, on Phai OS and in tests (`SimpleShaper` here; the tests have
//! one with a small Thai word list).

use crate::bidi::{BidiClass, Bracket};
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
    /// The cap height (`text-box-edge: cap`); zero when the font has none: then the ascent is
    /// used ("In the cases where it is impossible or impractical to determine the cap-height,
    /// the font's ascent must be used", css-values-4 §6.1.1).
    pub cap_height: Au,
    /// The ideographic em box's over and under edges, above and below the alphabetic
    /// baseline (`text-box-edge: ideographic`, css-inline-3 §2.1 "ideographic-over" and
    /// "ideographic-under"); `None` when the font has no such baselines: then a 1em box
    /// centred on the central baseline (halfway between the ascent and the descent).
    pub ideographic: Option<(Au, Au)>,
    /// The ideographic character face's edges (`ideographic-ink`, "ideographic-ink-over" and
    /// "-under"), the same way round; `None`: the em box's.
    pub ideographic_ink: Option<(Au, Au)>,
}

impl FontMetrics {
    /// How far the central baseline is above the alphabetic one (css-writing-modes-4 §4.2: "If
    /// the font is missing this baseline, it is assumed to be halfway between the ascender
    /// (over) and descender (under) edges").
    pub fn central(&self) -> Au {
        self.ascent - (self.ascent + self.descent) / 2
    }

    /// The ideographic em box (over above, under below the alphabetic baseline).
    pub fn ideographic_box(&self, font: FontKey) -> (Au, Au) {
        self.ideographic.unwrap_or_else(|| {
            let c = self.central();
            let half = font.size / 2;
            (c + half, font.size - half - c)
        })
    }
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

    /// The hyphenation opportunities in `word` (letters only) in language `lang`
    /// (css-text-3 §5.4, `hyphens: auto`): push the index (in `char`s) of each character a
    /// line may break before with a hyphen, in increasing order. None by default (no
    /// hyphenation resource); Thai needs none (its words break whole).
    fn hyphenate(&self, word: &[char], lang: LangKey, out: &mut Vec<u32>) {
        let _ = (word, lang, out);
    }

    /// Shape `text` for a vertical line (css-writing-modes-4 §5.1, vertical typographic mode)
    /// with this `text-orientation`: each advance is along the line. "upright typesetting:
    /// Typographic character units are individually typeset upright in vertical lines with
    /// vertical font metrics. The UA must synthesize vertical font metrics for fonts that lack
    /// them"; sideways ones are "typeset sideways, i.e. 90° clockwise from their standard
    /// orientation in horizontal text", with their horizontal advances. The default typesets
    /// ideographs, kana and Hangul upright in `mixed` (Vertical_Orientation U, roughly: UTR
    /// #50) and everything in `upright`, each 1em long, and the rest as `shape` does.
    fn shape_vertical(&self, text: &str, font: FontKey, orientation: TextOrientation, out: &mut Vec<ShapedChar>) {
        let start = out.len();
        self.shape(text, font, out);
        if orientation == TextOrientation::Sideways {
            return;
        }
        for (sc, c) in out[start..].iter_mut().zip(text.chars()) {
            let upright = orientation == TextOrientation::Upright || is_ideographic(c);
            if upright && sc.cluster_start && !c.is_whitespace() {
                sc.advance = font.size;
            }
        }
    }

    /// The character's Bidi_Class (UAX #9 Table 4, from the Unicode Character Database), for
    /// the bidirectional algorithm (`bidi.rs`). The default knows the common scripts
    /// (`default_bidi_class`); a host with the UCD gives every character's.
    fn bidi_class(&self, c: char) -> BidiClass {
        default_bidi_class(c)
    }

    /// The character's Bidi_Paired_Bracket_Type and pair (UAX #9 BD14), canonical equivalents
    /// sharing one identity, for rule N0. The default knows the common brackets.
    fn bidi_bracket(&self, c: char) -> Option<Bracket> {
        default_bidi_bracket(c)
    }
}

/// Bidi_Class for the common scripts (UAX #9 Table 4, after DerivedBidiClass.txt): Hebrew
/// and the other right-to-left scripts R, Arabic, Syriac and Thaana AL, Arabic-Indic digits
/// AN, ASCII digits EN, the separators and terminators, white space, controls, the explicit
/// formatting characters, marks NSM; other letters L and other symbols ON.
pub fn default_bidi_class(c: char) -> BidiClass {
    use BidiClass::*;
    let u = c as u32;
    match u {
        0x0A | 0x0D | 0x1C..=0x1E | 0x85 | 0x2029 => B,
        0x09 | 0x0B | 0x1F => S,
        0x0C | 0x20 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x205F | 0x3000 => WS,
        0x00..=0x08 | 0x0E..=0x1B | 0x7F..=0x84 | 0x86..=0x9F | 0xAD | 0x180E | 0x200B..=0x200D | 0x2060..=0x2064 | 0x206A..=0x206F | 0xFEFF => BN,
        0x200E => L,
        0x200F => R,
        0x061C => AL,
        0x202A => LRE,
        0x202B => RLE,
        0x202C => PDF,
        0x202D => LRO,
        0x202E => RLO,
        0x2066 => LRI,
        0x2067 => RLI,
        0x2068 => FSI,
        0x2069 => PDI,
        0x30..=0x39 | 0xB2 | 0xB3 | 0xB9 | 0x06F0..=0x06F9 | 0x2070 | 0x2074..=0x2079 | 0x2080..=0x2089 | 0xFF10..=0xFF19 => EN,
        0x2B | 0x2D | 0x207A | 0x207B | 0x208A | 0x208B | 0x2212 | 0xFB29 | 0xFE62 | 0xFE63 | 0xFF0B | 0xFF0D => ES,
        0x23..=0x25 | 0xA2..=0xA5 | 0xB0 | 0xB1 | 0x058F | 0x0609 | 0x060A | 0x066A | 0x09F2 | 0x09F3 | 0x0E3F | 0x17DB | 0x2030..=0x2034
        | 0x20A0..=0x20CF | 0x212E | 0x2213 | 0xFE5F | 0xFE69 | 0xFE6A | 0xFF03..=0xFF05 | 0xFFE0 | 0xFFE1 | 0xFFE5 | 0xFFE6 => ET,
        0x0600..=0x0605 | 0x0660..=0x0669 | 0x066B | 0x066C | 0x06DD | 0x0890 | 0x0891 | 0x08E2 | 0x10D30..=0x10D39 | 0x10E60..=0x10E7E => AN,
        0x2C | 0x2E | 0x2F | 0x3A | 0xA0 | 0x060C | 0x202F | 0x2044 | 0xFE50 | 0xFE52 | 0xFE55 | 0xFF0C | 0xFF0E | 0xFF0F | 0xFF1A => CS,
        _ if is_combining(c) && !matches!(u, 0x200C | 0x200D) => NSM,
        0x0591..=0x05C7 if !matches!(u, 0x05BE | 0x05C0 | 0x05C3 | 0x05C6) => NSM,
        0x0590..=0x05FF | 0x07C0..=0x085F | 0xFB1D..=0xFB4F | 0x10800..=0x10CFF | 0x10D40..=0x10EBF | 0x10F00..=0x10F2F | 0x1E800..=0x1EC6F => R,
        0x0600..=0x07BF | 0x0860..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFE | 0x10D00..=0x10D2F | 0x10F30..=0x10F6F | 0x1EC70..=0x1EFFF => AL,
        _ if c.is_alphanumeric() || is_south_east_asian(c) || is_ideographic(c) => L,
        _ => ON,
    }
}

/// The paired brackets of BidiBrackets.txt that are in common use: ASCII, the CJK corner and
/// angle brackets (U+2329 and U+232A canonically equivalent to U+3008 and U+3009), the
/// full-width forms, the Tibetan and Ogham ones and the mathematical white brackets.
pub fn default_bidi_bracket(c: char) -> Option<Bracket> {
    let u = c as u32;
    let (open, opening) = match u {
        0x28 | 0x5B | 0x7B | 0x0F3A | 0x0F3C | 0x169B | 0x2045 | 0x207D | 0x208D | 0x2308 | 0x230A | 0x2768 | 0x276A | 0x276C
        | 0x276E | 0x2770 | 0x2772 | 0x2774 | 0x27C5 | 0x27E6 | 0x27E8 | 0x27EA | 0x27EC | 0x27EE | 0x2983 | 0x2985 | 0x2987
        | 0x2989 | 0x298B | 0x2991 | 0x2993 | 0x2995 | 0x2997 | 0x29D8 | 0x29DA | 0x29FC | 0x2E22 | 0x2E24
        | 0x2E26 | 0x2E28 | 0x3008 | 0x300A | 0x300C | 0x300E | 0x3010 | 0x3014 | 0x3016 | 0x3018 | 0x301A | 0xFE59 | 0xFE5B
        | 0xFE5D | 0xFF08 | 0xFF3B | 0xFF5B | 0xFF5F | 0xFF62 => (u, true),
        0x2329 => (0x3008, true),
        0x232A => (0x3008, false),
        0x29 => (0x28, false),
        0x5D => (0x5B, false),
        0x7D => (0x7B, false),
        0x0F3B | 0x0F3D | 0x169C | 0x2046 | 0x207E | 0x208E | 0x2309 | 0x230B | 0x2769 | 0x276B | 0x276D | 0x276F | 0x2771
        | 0x2773 | 0x2775 | 0x27C6 | 0x27E7 | 0x27E9 | 0x27EB | 0x27ED | 0x27EF | 0x2984 | 0x2986 | 0x2988 | 0x298A | 0x298C
        | 0x2992 | 0x2994 | 0x2996 | 0x2998 | 0x29D9 | 0x29DB | 0x29FD | 0x2E23 | 0x2E25 | 0x2E27 | 0x2E29
        | 0x3009 | 0x300B | 0x300D | 0x300F | 0x3011 | 0x3015 | 0x3017 | 0x3019 | 0x301B | 0xFE5A | 0xFE5C | 0xFE5E | 0xFF09
        | 0xFF60 | 0xFF63 => (u - 1, false),
        0xFF3D => (0xFF3B, false),
        0xFF5D => (0xFF5B, false),
        _ => return None,
    };
    Some(Bracket { id: open, opening })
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
            cap_height: s.scale_by(0.7),
            ideographic: None,
            ideographic_ink: None,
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

/// `unicode-bidi` (css-writing-modes-4 §2.2). Not inherited: a box's own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum UnicodeBidi {
    /// "The box does not open an additional level of embedding".
    #[default]
    Normal,
    /// "creates a directional embedding by opening an additional level of embedding".
    Embed,
    /// "bidi-isolates its contents".
    Isolate,
    /// "puts the box's immediate inline content in a directional override".
    BidiOverride,
    /// "combines the isolation behavior of isolate with the directional override behavior".
    IsolateOverride,
    /// As isolate, with the direction found "by following the heuristic in rules P2 and P3".
    Plaintext,
}

/// `text-orientation` (css-writing-modes-4 §5.1): glyphs in vertical typographic mode.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextOrientation {
    /// "Typographic character units from horizontal-only scripts are typeset sideways ...
    /// Typographic character units from vertical scripts are typeset with their intrinsic
    /// orientation."
    #[default]
    Mixed,
    /// "Typographic character units from horizontal-only scripts are typeset upright".
    Upright,
    /// "Causes text to be typeset as if in a horizontal layout, but rotated 90° clockwise."
    Sideways,
}

/// `text-combine-upright` (css-writing-modes-4 §9.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextCombineUpright {
    #[default]
    None,
    /// "Attempt to typeset horizontally all consecutive typographic character units within
    /// the box such that they take up the space of a single typographic character unit".
    All,
    /// `digits <integer>`: "sequences of consecutive ASCII digits (U+0030–U+0039) that have as
    /// many or fewer characters than the specified integer" (2 to 4).
    Digits(u8),
}

/// `text-justify` (css-text-3 §7.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextJustify {
    /// "The UA determines the justification algorithm to follow": here word separators, and
    /// between the letters of scripts written without spaces (CJK, Thai and the other South
    /// East Asian scripts) where a line has no word separator.
    #[default]
    Auto,
    /// "there are no justification opportunities within the text".
    None,
    /// "adjusts spacing at word separators only".
    InterWord,
    /// "adjusts spacing between each pair of adjacent typographic character units".
    InterCharacter,
}

/// `text-box-trim` (css-inline-3 §4.2): "trims the block-start side of the first formatted
/// line" (or of an inline box) and "the block-end side of the last formatted line" "to the
/// corresponding text-box-edge metric".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextBoxTrim {
    #[default]
    None,
    TrimStart,
    TrimEnd,
    TrimBoth,
}

impl TextBoxTrim {
    pub fn start(self) -> bool {
        matches!(self, TextBoxTrim::TrimStart | TextBoxTrim::TrimBoth)
    }
    pub fn end(self) -> bool {
        matches!(self, TextBoxTrim::TrimEnd | TextBoxTrim::TrimBoth)
    }
}

/// The over edge `text-box-edge` names (css-inline-3 §4.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum OverEdge {
    /// "Use the text-over baseline/text-under baseline": the ascent.
    #[default]
    Text,
    Ideographic,
    IdeographicInk,
    /// "Use the cap-height baseline."
    Cap,
    /// "Use the x-height baseline."
    Ex,
}

/// The under edge `text-box-edge` names.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum UnderEdge {
    /// The descent.
    #[default]
    Text,
    Ideographic,
    IdeographicInk,
    /// "Use the alphabetic baseline."
    Alphabetic,
}

/// `text-box-edge` (css-inline-3 §4.1), computed: `auto` ("Use the value of line-fit-edge;
/// interpreting leading (the initial value) as text") is `text text`; one keyword is both
/// edges where it can be, `text` the other ("If only one value is specified, both edges are
/// assigned that same keyword if possible; else text is assumed as the missing value").
/// Inherited.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct TextBoxEdge {
    pub over: OverEdge,
    pub under: UnderEdge,
}

impl TextBoxEdge {
    pub const AUTO: TextBoxEdge = TextBoxEdge { over: OverEdge::Text, under: UnderEdge::Text };

    /// The edges in a font with metrics `m`: how far the over edge is above the alphabetic
    /// baseline and the under edge below it.
    pub fn edges(&self, m: &FontMetrics, font: FontKey) -> (Au, Au) {
        let ideo = m.ideographic_box(font);
        let ink = m.ideographic_ink.unwrap_or(ideo);
        let over = match self.over {
            OverEdge::Text => m.ascent,
            OverEdge::Cap if m.cap_height > Au::ZERO => m.cap_height,
            OverEdge::Cap => m.ascent,
            // "In the cases where it is impossible or impractical to determine the x-height, a
            // value of 0.5em must be assumed" (css-values-4 §6.1.1).
            OverEdge::Ex if m.x_height > Au::ZERO => m.x_height,
            OverEdge::Ex => font.size / 2,
            OverEdge::Ideographic => ideo.0,
            OverEdge::IdeographicInk => ink.0,
        };
        let under = match self.under {
            UnderEdge::Text => m.descent,
            UnderEdge::Alphabetic => Au::ZERO,
            UnderEdge::Ideographic => ideo.1,
            UnderEdge::IdeographicInk => ink.1,
        };
        (over, under)
    }
}

/// `hyphens` (css-text-3 §5.4): "none: Words are not hyphenated, even if characters inside the
/// word explicitly define hyphenation opportunities"; "manual: Words are only hyphenated where
/// there are characters inside the word that explicitly suggest hyphenation opportunities"
/// (U+00AD SOFT HYPHEN: "hyphenates the word ... when the line is broken there", otherwise
/// not rendered); "auto: Words may be broken at hyphenation opportunities determined
/// automatically by a language-appropriate hyphenation resource in addition to those
/// indicated explicitly" (`TextShaper::hyphenate`). A hyphenated line ends in U+2010 HYPHEN
/// (`hyphenate-character: auto`, css-text-4 §6.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Hyphens {
    None,
    #[default]
    Manual,
    Auto,
}

/// `hanging-punctuation` (css-text-3 §8.2): "first: An available character at the start of the
/// first formatted line of an element hangs"; "last: An available character at the end of the
/// last formatted line of an element hangs"; "force-end: A stop or comma at the end of a line
/// hangs"; "allow-end: A stop or comma at the end of a line hangs if it does not otherwise fit
/// prior to justification". "When a punctuation mark hangs, it is not considered when
/// measuring the line's contents for fit, alignment, or justification"; "at most one
/// punctuation character may hang at each edge of the line"; "non-zero inline-axis borders or
/// padding between a hangable mark and the edge of the line prevent the mark from hanging".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct HangingPunctuation {
    pub first: bool,
    pub last: bool,
    pub end: HangEnd,
}

impl HangingPunctuation {
    pub const NONE: HangingPunctuation = HangingPunctuation { first: false, last: false, end: HangEnd::None };
}

/// `force-end` or `allow-end`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum HangEnd {
    #[default]
    None,
    Force,
    Allow,
}

/// Opening brackets and quotes that hang with `first` (§8.2.1: "the Unicode categories Ps,
/// Pf, Pi" and "U+0027 APOSTROPHE (') and U+0022 QUOTATION MARK (")"), and closing ones with
/// `last` (Pe, Pf, Pi and the two quotes): (opens, closes).
pub fn hangable_bracket(c: char) -> (bool, bool) {
    let u = c as u32;
    // Pi and Pf: quotes that open in one language and close in another.
    const QUOTES: &[u32] = &[
        0x22, 0x27, 0xAB, 0xBB, 0x2018, 0x2019, 0x201B, 0x201C, 0x201D, 0x201F, 0x2039, 0x203A, 0x2E02, 0x2E03, 0x2E04,
        0x2E05, 0x2E09, 0x2E0A, 0x2E0C, 0x2E0D, 0x2E1C, 0x2E1D, 0x2E20, 0x2E21,
    ];
    if QUOTES.contains(&u) {
        return (true, true);
    }
    // Ps and Pe, one by one.
    const PS: &[u32] = &[
        0x28, 0x5B, 0x7B, 0xF3A, 0xF3C, 0x169B, 0x201A, 0x201E, 0x2045, 0x207D, 0x208D, 0x2329, 0x27C5, 0x29FC, 0x2E42,
        0x301D, 0xFD3F, 0xFE17, 0xFE47, 0xFF08, 0xFF3B, 0xFF5B, 0xFF5F, 0xFF62,
    ];
    const PE: &[u32] = &[
        0x29, 0x5D, 0x7D, 0xF3B, 0xF3D, 0x169C, 0x2046, 0x207E, 0x208E, 0x232A, 0x27C6, 0x29FD, 0x301E, 0x301F, 0xFD3E,
        0xFE18, 0xFE48, 0xFF09, 0xFF3D, 0xFF5D, 0xFF60, 0xFF63,
    ];
    if PS.contains(&u) {
        return (true, false);
    }
    if PE.contains(&u) {
        return (false, true);
    }
    // Ranges where Ps and Pe alternate, Ps first.
    const PAIRS: &[(u32, u32)] = &[
        (0x2308, 0x230B),
        (0x2768, 0x2775),
        (0x27E6, 0x27EF),
        (0x2983, 0x2998),
        (0x29D8, 0x29DB),
        (0x2E22, 0x2E29),
        (0x2E55, 0x2E5C),
        (0x3008, 0x3011),
        (0x3014, 0x301B),
        (0xFE35, 0xFE44),
        (0xFE59, 0xFE5E),
    ];
    for &(a, b) in PAIRS {
        if (a..=b).contains(&u) {
            return if (u - a) % 2 == 0 { (true, false) } else { (false, true) };
        }
    }
    (false, false)
}

/// The stops and commas that hang with `force-end` and `allow-end` (§8.2.2).
pub fn is_stop_or_comma(c: char) -> bool {
    matches!(
        c,
        '\u{2C}' | '\u{2E}' | '\u{60C}' | '\u{6D4}' | '\u{3001}' | '\u{3002}' | '\u{FF0C}' | '\u{FF0E}' | '\u{FE50}' | '\u{FE51}'
            | '\u{FE52}' | '\u{FF61}' | '\u{FF64}'
    )
}

/// A content language, as the host names it (`TextShaper::hyphenate` gets it back).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LangKey(pub u32);

/// `ruby-position` (css-ruby-1 §3.1): where an annotation level goes. "alternate: If
/// multiple levels of annotation are present, alternate over and under"; alone, `over` or
/// `under` says where the first level goes. `inter-character` is laid out as `over` here.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum RubyPosition {
    #[default]
    AlternateOver,
    AlternateUnder,
    Over,
    Under,
    InterCharacter,
}

/// `ruby-merge` (css-ruby-1 §4.2): "separate: Each ruby annotation box is rendered within the
/// same column(s) as its corresponding base box(es)"; "merge: ... laid out in a single
/// anonymous ruby annotation box spanning all their associated ruby base boxes"; "auto": here
/// separate when every annotation fits its base, merged otherwise.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum RubyMerge {
    #[default]
    Separate,
    Merge,
    Auto,
}

/// `ruby-align` (css-ruby-1 §4.1): how a base or an annotation is spread in its column when
/// it is narrower than it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum RubyAlign {
    Start,
    Center,
    /// "The extra space is distributed between justification opportunities"; with none, as
    /// `center`.
    SpaceBetween,
    /// The same, "with half-sized spaces at the start and end"; with none, as `center`.
    #[default]
    SpaceAround,
}

/// `initial-letter` (css-inline-3 §7.2), computed: an inline box at the start of a block
/// container's first line set as a large initial ("drop cap") that the following lines wrap
/// around.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct InitialLetter {
    /// "the size of the initial letter in terms of how many lines it occupies": its cap height
    /// spans `size` lines.
    pub size: f32,
    /// "the number of lines the initial letter should sink": its baseline is on the baseline
    /// of this line.
    pub sink: u32,
}

impl InitialLetter {
    /// `initial-letter: <size> <sink>`.
    pub fn new(size: f32, sink: u32) -> Self {
        InitialLetter { size: size.max(1.0), sink: sink.max(1) }
    }
    /// `drop`, or no sink given: "Use the size value, rounded down to the nearest integer".
    pub fn drop(size: f32) -> Self {
        Self::new(size, size.max(1.0).floor() as u32)
    }
    /// `raise`: "Effectively computes to an <integer> of 1".
    pub fn raise(size: f32) -> Self {
        Self::new(size, 1)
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
    /// Not inherited (the direction is the box's `WritingMode`).
    pub unicode_bidi: UnicodeBidi,
    pub text_orientation: TextOrientation,
    /// Not inherited.
    pub text_combine_upright: TextCombineUpright,
    pub text_justify: TextJustify,
    /// Not inherited: a block container's or inline box's own (css-inline-3 §4.2).
    pub text_box_trim: TextBoxTrim,
    pub text_box_edge: TextBoxEdge,
    /// Not inherited: `initial-letter` on an inline box (the host's `::first-letter`).
    pub initial_letter: Option<InitialLetter>,
    /// Inherited (css-text-3 §5.4).
    pub hyphens: Hyphens,
    /// Inherited (css-text-3 §8.2).
    pub hanging_punctuation: HangingPunctuation,
    /// The content language (the host's key for it), for `hyphens: auto`: "The UA must
    /// therefore only automatically hyphenate text for which the content language is known".
    pub lang: Option<LangKey>,
    /// Inherited, read on ruby annotations (css-ruby-1 §3.1).
    pub ruby_position: RubyPosition,
    /// Inherited, read on ruby bases and annotations (§4.1).
    pub ruby_align: RubyAlign,
    /// Inherited, read on ruby annotation containers (§4.2).
    pub ruby_merge: RubyMerge,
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
        unicode_bidi: UnicodeBidi::Normal,
        text_orientation: TextOrientation::Mixed,
        text_combine_upright: TextCombineUpright::None,
        text_justify: TextJustify::Auto,
        text_box_trim: TextBoxTrim::None,
        text_box_edge: TextBoxEdge::AUTO,
        initial_letter: None,
        hyphens: Hyphens::Manual,
        hanging_punctuation: HangingPunctuation::NONE,
        lang: None,
        ruby_position: RubyPosition::AlternateOver,
        ruby_align: RubyAlign::SpaceAround,
        ruby_merge: RubyMerge::Separate,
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
    /// Its bidi embedding level (UAX #9): odd is right to left, for the renderer's shaping
    /// and mirroring (L4).
    pub level: u8,
    /// A `text-combine-upright` composition: its text is set horizontally in a 1em square
    /// (the fragment), compressed to fit (css-writing-modes-4 §9.1.3).
    pub combined: bool,
    /// Where a caret may stand, in the order of `text`: before each typographic character unit
    /// (the shaper's `cluster_start`: never between a Thai letter and its vowels and tone
    /// marks) and at the end. A composition has its two ends only.
    pub carets: Vec<Caret>,
    /// The line is hyphenated after this piece: `text` ends in the hyphen (U+2010), which is
    /// not in the source and has no caret stop of its own; the fragment's width includes it.
    pub hyphen: bool,
}

/// A caret stop of a text fragment.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Caret {
    /// The byte offset in the piece's `text`.
    pub offset: u32,
    /// Its inline offset from the fragment's inline-start edge (letter and word spacing and
    /// justification included); in a right-to-left piece offsets fall as text goes on.
    pub inline: Au,
}

impl TextPiece {
    /// The caret stop nearest to `inline` (an offset from the fragment's start edge, as a
    /// click gives it): its byte offset in `text`. Binary search: the stops are in order of
    /// position, rising or (right to left) falling.
    pub fn offset_at(&self, inline: Au) -> u32 {
        let c = &self.carets;
        if c.is_empty() {
            return 0;
        }
        let rtl = c.len() > 1 && c[0].inline > c[c.len() - 1].inline;
        let i = c.partition_point(|k| if rtl { k.inline > inline } else { k.inline < inline });
        let near = |a: usize, b: usize| if (c[a].inline.0 - inline.0).abs() <= (c[b].inline.0 - inline.0).abs() { a } else { b };
        let best = if i == 0 { 0 } else if i >= c.len() { c.len() - 1 } else { near(i - 1, i) };
        c[best].offset
    }

    /// The inline offset of the caret at byte `offset` of `text`, or of the stop before it
    /// when `offset` is inside a typographic character unit.
    pub fn caret_inline(&self, offset: u32) -> Au {
        let i = self.carets.partition_point(|k| k.offset <= offset);
        self.carets.get(i.saturating_sub(1)).map_or(Au::ZERO, |k| k.inline)
    }

    /// The caret stop after (`forward`) or before the one at `offset`: the arrow keys in
    /// logical order. `None` past either end.
    pub fn next_caret(&self, offset: u32, forward: bool) -> Option<u32> {
        let i = self.carets.partition_point(|k| k.offset <= offset);
        if forward {
            self.carets.get(i).map(|k| k.offset)
        } else {
            let at = i.checked_sub(1)?;
            let back = if self.carets[at].offset == offset { at.checked_sub(1)? } else { at };
            Some(self.carets[back].offset)
        }
    }
}
