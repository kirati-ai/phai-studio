//! The styles layout reads, through one narrow trait (`PhaiStyle`).
//!
//! Values are computed values (CSS cascade level 5 §4.4) already turned into Phai's types:
//! lengths in app units, percentages kept as percentages (to be resolved by layout against
//! the containing block), keywords as enums. Box properties are physical (`margin-top`...),
//! as computed values are after logical properties have been mapped by the cascade
//! (css-logical-1 §4); layout maps them to the logical sides of whichever writing mode it
//! works in.

use crate::geom::{Au, PhysicalSides, WritingMode};

/// `<display-outside>` (css-display-3 §2.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum DisplayOuter {
    #[default]
    Block,
    Inline,
}

/// `<display-inside>` (css-display-3 §2.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum DisplayInner {
    #[default]
    Flow,
    FlowRoot,
    Flex,
    Grid,
    Table,
}

/// `<display-box>` (css-display-3 §2.5): whether the element makes a box at all.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum DisplayBox {
    /// It makes a box, of the kind `DisplayOuter` and `DisplayInner` say.
    #[default]
    Normal,
    /// No box of its own; its children take its place.
    Contents,
    /// No box, and none for its children.
    None,
}

/// `position` (css-position-3 §2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

impl Position {
    /// Absolute and fixed boxes are out of flow (CSS 2.2 §9.3).
    pub fn is_out_of_flow(self) -> bool {
        matches!(self, Position::Absolute | Position::Fixed)
    }
}

/// `float` (CSS 2.2 §9.5.1, css-logical-1 §2.3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Float {
    #[default]
    None,
    Left,
    Right,
    InlineStart,
    InlineEnd,
}

/// `clear` (CSS 2.2 §9.5.2, css-logical-1 §2.3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Clear {
    #[default]
    None,
    Left,
    Right,
    Both,
    InlineStart,
    InlineEnd,
}

/// `box-sizing` (css-sizing-3 §4.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BoxSizing {
    #[default]
    ContentBox,
    BorderBox,
}

/// `overflow-x` / `overflow-y` (css-overflow-3 §3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Clip,
    Scroll,
    Auto,
}

impl Overflow {
    /// `hidden`, `scroll` and `auto` make a scroll container (css-overflow-3 §3); `visible`
    /// and `clip` do not.
    pub fn is_scroll_container(self) -> bool {
        matches!(self, Overflow::Hidden | Overflow::Scroll | Overflow::Auto)
    }
}

/// A length, a percentage, or a `calc()` of both (`<length-percentage>`, css-values-4 §5.6).
/// The percentage is in percent: 50.0 is 50 %.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct LengthPercentage {
    pub length: Au,
    pub percent: Option<f32>,
}

impl LengthPercentage {
    pub const ZERO: LengthPercentage = LengthPercentage { length: Au::ZERO, percent: None };

    pub const fn length(length: Au) -> Self {
        LengthPercentage { length, percent: None }
    }
    pub const fn px(px: i32) -> Self {
        Self::length(Au::from_px(px))
    }
    /// `percent` in percent (50.0 is 50 %).
    pub const fn percent(percent: f32) -> Self {
        LengthPercentage { length: Au::ZERO, percent: Some(percent) }
    }
    /// `calc(length + percent%)`.
    pub const fn calc(length: Au, percent: f32) -> Self {
        LengthPercentage { length, percent: Some(percent) }
    }

    pub fn has_percent(&self) -> bool {
        self.percent.is_some()
    }

    /// The used value against `base`; `None` when there is a percentage and no base.
    pub fn resolve(&self, base: Option<Au>) -> Option<Au> {
        match self.percent {
            None => Some(self.length),
            Some(p) => base.map(|b| self.length + b.scale_by(p / 100.0)),
        }
    }

    /// The used value, with a percentage against an unknown base taken as zero (css-sizing-3
    /// §5.2.1 for intrinsic contributions, CSS 2.2 §8.4 for padding without a base).
    pub fn resolve_or_zero(&self, base: Option<Au>) -> Au {
        match self.percent {
            None => self.length,
            Some(p) => self.length + base.map_or(Au::ZERO, |b| b.scale_by(p / 100.0)),
        }
    }
}

/// A sizing property's value: `width`, `height`, `min-*`, `max-*` (css-sizing-3 §3.1-3.2,
/// css-sizing-4 for `stretch` and `fit-content()`).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Size {
    #[default]
    Auto,
    /// `none`, for `max-*` only; anywhere else it is taken as `auto`.
    None,
    Length(Au),
    /// In percent (50.0 is 50 %).
    Percent(f32),
    /// `calc(length + percent%)`.
    Calc(Au, f32),
    MinContent,
    MaxContent,
    /// `fit-content`, or `fit-content(<length-percentage>)`.
    FitContent(Option<LengthPercentage>),
    Stretch,
}

impl Size {
    pub const fn px(px: i32) -> Size {
        Size::Length(Au::from_px(px))
    }
    pub const fn percent(percent: f32) -> Size {
        Size::Percent(percent)
    }
    /// The value as a `<length-percentage>`, when it is one.
    pub fn length_percentage(&self) -> Option<LengthPercentage> {
        match *self {
            Size::Length(l) => Some(LengthPercentage::length(l)),
            Size::Percent(p) => Some(LengthPercentage::percent(p)),
            Size::Calc(l, p) => Some(LengthPercentage::calc(l, p)),
            _ => None,
        }
    }
    /// `auto` or `none`.
    pub fn is_auto_or_none(&self) -> bool {
        matches!(self, Size::Auto | Size::None)
    }
}

/// A margin: `auto` or a `<length-percentage>` (CSS 2.2 §8.3).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Margin {
    Auto,
    LengthPercentage(LengthPercentage),
}

impl Default for Margin {
    fn default() -> Self {
        Margin::LengthPercentage(LengthPercentage::ZERO)
    }
}

impl Margin {
    pub const fn px(px: i32) -> Margin {
        Margin::LengthPercentage(LengthPercentage::px(px))
    }
    pub const fn percent(percent: f32) -> Margin {
        Margin::LengthPercentage(LengthPercentage::percent(percent))
    }
}

/// `aspect-ratio` (css-sizing-4 §5.1): `auto`, `<ratio>`, or `auto <ratio>`. The ratio is
/// width divided by height.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AspectRatio {
    pub auto: bool,
    pub ratio: Option<f32>,
}

impl Default for AspectRatio {
    fn default() -> Self {
        AspectRatio { auto: true, ratio: None }
    }
}

impl AspectRatio {
    pub const fn ratio(width_over_height: f32) -> Self {
        AspectRatio { auto: false, ratio: Some(width_over_height) }
    }
}

/// What layout reads from a box's style. The bridge implements it over Stylo's
/// `ComputedValues`; a later Phai cascade implements it over its own; tests use `Style`.
pub trait PhaiStyle {
    fn display_outer(&self) -> DisplayOuter;
    fn display_inner(&self) -> DisplayInner;
    fn display_box(&self) -> DisplayBox;
    fn position(&self) -> Position;
    fn float(&self) -> Float;
    fn clear(&self) -> Clear;
    fn box_sizing(&self) -> BoxSizing;
    fn width(&self) -> Size;
    fn height(&self) -> Size;
    fn min_width(&self) -> Size;
    fn min_height(&self) -> Size;
    fn max_width(&self) -> Size;
    fn max_height(&self) -> Size;
    fn margin(&self) -> PhysicalSides<Margin>;
    fn padding(&self) -> PhysicalSides<LengthPercentage>;
    /// Used border widths: zero where `border-style` is `none` or `hidden` (CSS 2.2 §8.5.1).
    fn border_width(&self) -> PhysicalSides<Au>;
    /// `writing-mode` and `direction` together.
    fn writing_mode(&self) -> WritingMode;
    fn overflow_x(&self) -> Overflow;
    fn overflow_y(&self) -> Overflow;
    fn aspect_ratio(&self) -> AspectRatio;
}

/// A plain style with every property a field, for tests and for the bridge. `Default` gives
/// each property its initial value (`display: block` here, as a block box is what most
/// tests want; the CSS initial value of `display` is `inline`).
#[derive(Clone, PartialEq, Debug)]
pub struct Style {
    pub display_outer: DisplayOuter,
    pub display_inner: DisplayInner,
    pub display_box: DisplayBox,
    pub position: Position,
    pub float: Float,
    pub clear: Clear,
    pub box_sizing: BoxSizing,
    pub width: Size,
    pub height: Size,
    pub min_width: Size,
    pub min_height: Size,
    pub max_width: Size,
    pub max_height: Size,
    pub margin: PhysicalSides<Margin>,
    pub padding: PhysicalSides<LengthPercentage>,
    pub border_width: PhysicalSides<Au>,
    pub writing_mode: WritingMode,
    pub overflow_x: Overflow,
    pub overflow_y: Overflow,
    pub aspect_ratio: AspectRatio,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            display_outer: DisplayOuter::Block,
            display_inner: DisplayInner::Flow,
            display_box: DisplayBox::Normal,
            position: Position::Static,
            float: Float::None,
            clear: Clear::None,
            box_sizing: BoxSizing::ContentBox,
            width: Size::Auto,
            height: Size::Auto,
            min_width: Size::Auto,
            min_height: Size::Auto,
            max_width: Size::None,
            max_height: Size::None,
            margin: PhysicalSides::all(Margin::default()),
            padding: PhysicalSides::all(LengthPercentage::ZERO),
            border_width: PhysicalSides::all(Au::ZERO),
            writing_mode: WritingMode::HORIZONTAL_TB,
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            aspect_ratio: AspectRatio::default(),
        }
    }
}

impl PhaiStyle for Style {
    fn display_outer(&self) -> DisplayOuter {
        self.display_outer
    }
    fn display_inner(&self) -> DisplayInner {
        self.display_inner
    }
    fn display_box(&self) -> DisplayBox {
        self.display_box
    }
    fn position(&self) -> Position {
        self.position
    }
    fn float(&self) -> Float {
        self.float
    }
    fn clear(&self) -> Clear {
        self.clear
    }
    fn box_sizing(&self) -> BoxSizing {
        self.box_sizing
    }
    fn width(&self) -> Size {
        self.width
    }
    fn height(&self) -> Size {
        self.height
    }
    fn min_width(&self) -> Size {
        self.min_width
    }
    fn min_height(&self) -> Size {
        self.min_height
    }
    fn max_width(&self) -> Size {
        self.max_width
    }
    fn max_height(&self) -> Size {
        self.max_height
    }
    fn margin(&self) -> PhysicalSides<Margin> {
        self.margin
    }
    fn padding(&self) -> PhysicalSides<LengthPercentage> {
        self.padding
    }
    fn border_width(&self) -> PhysicalSides<Au> {
        self.border_width
    }
    fn writing_mode(&self) -> WritingMode {
        self.writing_mode
    }
    fn overflow_x(&self) -> Overflow {
        self.overflow_x
    }
    fn overflow_y(&self) -> Overflow {
        self.overflow_y
    }
    fn aspect_ratio(&self) -> AspectRatio {
        self.aspect_ratio
    }
}
