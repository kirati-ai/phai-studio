//! The styles layout reads, through one narrow trait (`StyleSource`).
//!
//! Values are computed values (CSS cascade level 5 §4.4) already turned into Phai's types:
//! lengths in app units, percentages kept as percentages (to be resolved by layout against
//! the containing block), keywords as enums. Box properties are physical (`margin-top`...),
//! as computed values are after logical properties have been mapped by the cascade
//! (css-logical-1 §4); layout maps them to the logical sides of whichever writing mode it
//! works in.

use crate::geom::{Au, PhysicalSides, WritingMode};
pub use crate::style_grid::*;
pub use crate::style_table::*;
pub use crate::style_break::*;
pub use crate::style_anchor::*;
use std::sync::Arc;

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

/// An inset property, `top`, `right`, `bottom` or `left` (css-position-3 §3.1): `auto` or a
/// `<length-percentage>`. Computed values are physical; layout maps them to the containing
/// block's logical sides (`inset-inline-start` and the rest are mapped by the cascade,
/// css-logical-1 §4).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Inset {
    #[default]
    Auto,
    LengthPercentage(LengthPercentage),
}

impl Inset {
    pub const fn px(px: i32) -> Inset {
        Inset::LengthPercentage(LengthPercentage::px(px))
    }
    pub const fn percent(percent: f32) -> Inset {
        Inset::LengthPercentage(LengthPercentage::percent(percent))
    }
    /// The used value against `base`; `None` for `auto`, and for a percentage with no base.
    pub fn resolve(&self, base: Option<Au>) -> Option<Au> {
        match self {
            Inset::Auto => None,
            Inset::LengthPercentage(lp) => lp.resolve(base),
        }
    }
}

/// `flex-direction` (css-flexbox-1 §5.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum FlexDirection {
    #[default]
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

/// `flex-wrap` (css-flexbox-1 §5.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum FlexWrap {
    #[default]
    Nowrap,
    Wrap,
    WrapReverse,
}

/// `flex-basis` (css-flexbox-1 §7.3.3): `content`, or a `width` value (`Size::Auto` is
/// `auto`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FlexBasis {
    Content,
    Size(Size),
}

impl Default for FlexBasis {
    fn default() -> Self {
        FlexBasis::Size(Size::Auto)
    }
}

/// `<overflow-position>` (css-align-3 §4.4); `Default` is no keyword given.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum AlignSafety {
    #[default]
    Default,
    Safe,
    Unsafe,
}

/// A `justify-content` / `align-content` keyword (css-align-3 §5.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ContentPosition {
    #[default]
    Normal,
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Left,
    Right,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
}

/// `justify-content` / `align-content` (css-align-3 §5.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ContentAlignment {
    pub position: ContentPosition,
    pub safety: AlignSafety,
}

impl ContentAlignment {
    pub const fn new(position: ContentPosition) -> Self {
        ContentAlignment { position, safety: AlignSafety::Default }
    }
}

/// An `align-items` / `align-self` keyword (css-align-3 §6.2-6.3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum SelfPosition {
    /// `align-self: auto` (takes the parent's `align-items`).
    #[default]
    Auto,
    Normal,
    Stretch,
    Start,
    End,
    SelfStart,
    SelfEnd,
    FlexStart,
    FlexEnd,
    Center,
    /// `baseline` / `first baseline`.
    Baseline,
    LastBaseline,
    /// `left` / `right`: `justify-self` and `justify-items` only (css-align-3 §6.1).
    Left,
    Right,
}

/// `align-items` / `align-self` (css-align-3 §6).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct SelfAlignment {
    pub position: SelfPosition,
    pub safety: AlignSafety,
}

impl SelfAlignment {
    pub const fn new(position: SelfPosition) -> Self {
        SelfAlignment { position, safety: AlignSafety::Default }
    }
}

/// The ruby display types (css-ruby-1 §2.1): `display: ruby` makes an inline-level ruby
/// container, the internal ruby boxes are its bases, annotations and their containers. A box
/// with `display: block ruby` is an ordinary block holding a ruby container (the host makes
/// it so).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum RubyDisplay {
    #[default]
    None,
    Container,
    Base,
    Text,
    BaseContainer,
    TextContainer,
}

/// `visibility` (CSS 2.2 §11.2; `collapse` on flex items is css-flexbox-1 §4.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Visibility {
    #[default]
    Visible,
    Hidden,
    Collapse,
}

/// What layout reads from a box's style. The bridge implements it over Stylo's
/// `ComputedValues`; a later Phai cascade implements it over its own; tests use `Style`.
pub trait StyleSource {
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
    /// `top`, `right`, `bottom`, `left` (css-position-3 §3.1); all `auto` by default.
    fn inset(&self) -> PhysicalSides<Inset> {
        PhysicalSides::all(Inset::Auto)
    }
    /// The text properties inline layout reads (text.rs); all initial by default.
    fn inline_style(&self) -> &crate::text::InlineStyle {
        &crate::text::InlineStyle::INITIAL
    }

    // Flex and alignment (css-flexbox-1, css-align-3). Each has its initial value as the
    // default, so a style that has no flex boxes need not name them.
    fn flex_direction(&self) -> FlexDirection {
        FlexDirection::Row
    }
    fn flex_wrap(&self) -> FlexWrap {
        FlexWrap::Nowrap
    }
    fn flex_grow(&self) -> f32 {
        0.0
    }
    fn flex_shrink(&self) -> f32 {
        1.0
    }
    fn flex_basis(&self) -> FlexBasis {
        FlexBasis::Size(Size::Auto)
    }
    fn order(&self) -> i32 {
        0
    }
    fn justify_content(&self) -> ContentAlignment {
        ContentAlignment::default()
    }
    fn align_content(&self) -> ContentAlignment {
        ContentAlignment::default()
    }
    fn align_items(&self) -> SelfAlignment {
        SelfAlignment::new(SelfPosition::Normal)
    }
    fn align_self(&self) -> SelfAlignment {
        SelfAlignment::new(SelfPosition::Auto)
    }
    /// `row-gap`; `normal` is zero in a flex container (css-align-3 §8.1).
    fn row_gap(&self) -> LengthPercentage {
        LengthPercentage::ZERO
    }
    fn column_gap(&self) -> LengthPercentage {
        LengthPercentage::ZERO
    }
    fn visibility(&self) -> Visibility {
        Visibility::Visible
    }
    fn justify_items(&self) -> SelfAlignment {
        SelfAlignment::new(SelfPosition::Normal)
    }
    /// `auto` takes the parent's `justify-items`.
    fn justify_self(&self) -> SelfAlignment {
        SelfAlignment::new(SelfPosition::Auto)
    }
    fn grid_template_columns(&self) -> GridTemplate {
        GridTemplate::None
    }
    fn grid_template_rows(&self) -> GridTemplate {
        GridTemplate::None
    }
    fn grid_template_areas(&self) -> Option<Arc<GridAreas>> {
        None
    }
    fn grid_auto_columns(&self) -> AutoTracks {
        AutoTracks::default()
    }
    fn grid_auto_rows(&self) -> AutoTracks {
        AutoTracks::default()
    }
    fn grid_auto_flow(&self) -> GridAutoFlow {
        GridAutoFlow::default()
    }
    /// `display: grid-lanes` / `inline-grid-lanes` (css-grid-3 §2.2): a grid container
    /// (`display_inner` is `Grid`) laid out by the grid lanes algorithm.
    fn grid_lanes(&self) -> bool {
        false
    }
    fn fit_tolerance(&self) -> FitTolerance {
        FitTolerance::Normal
    }
    fn grid_row_start(&self) -> GridLine {
        GridLine::Auto
    }
    fn grid_row_end(&self) -> GridLine {
        GridLine::Auto
    }
    fn grid_column_start(&self) -> GridLine {
        GridLine::Auto
    }
    fn grid_column_end(&self) -> GridLine {
        GridLine::Auto
    }
    /// `column-gap: normal` (css-align-3 §8.1): zero, except in a subgrid, where it is the
    /// parent grid's gap (css-grid-2 §9). `column_gap` holds the value when this is false.
    fn column_gap_normal(&self) -> bool {
        false
    }
    fn row_gap_normal(&self) -> bool {
        false
    }

    // Tables (CSS 2.2 §17, css-tables-3). Initial values by default.
    /// The table-internal display type, or `table-caption` (style_table.rs).
    fn table_part(&self) -> TablePart {
        TablePart::None
    }
    fn table_layout(&self) -> TableLayout {
        TableLayout::Auto
    }
    fn border_collapse(&self) -> BorderCollapse {
        BorderCollapse::Separate
    }
    fn border_spacing(&self) -> BorderSpacing {
        BorderSpacing::default()
    }
    fn caption_side(&self) -> CaptionSide {
        CaptionSide::Top
    }
    fn empty_cells(&self) -> EmptyCells {
        EmptyCells::Show
    }
    /// `border-*-style`: by default `solid` where the used width is not zero, `none` where it
    /// is.
    fn border_style(&self) -> PhysicalSides<BorderStyle> {
        let w = self.border_width();
        let s = |w: Au| if w > Au::ZERO { BorderStyle::Solid } else { BorderStyle::None };
        PhysicalSides::new(s(w.top), s(w.right), s(w.bottom), s(w.left))
    }
    /// HTML's `colspan` on a cell, `span` on a column or column group (HTML §4.9.11, the
    /// table processing model); 1 when the box does not come from such an element.
    fn col_span(&self) -> u32 {
        1
    }
    /// HTML's `rowspan` on a cell; 0 is "to the end of the row group".
    fn row_span(&self) -> u32 {
        1
    }
    // Fragmentation (css-break-3) and multi-column layout (css-multicol-1). Initial values by
    // default.
    fn break_before(&self) -> BreakBetween {
        BreakBetween::Auto
    }
    fn break_after(&self) -> BreakBetween {
        BreakBetween::Auto
    }
    fn break_inside(&self) -> BreakInside {
        BreakInside::Auto
    }
    /// `orphans` and `widows`: "<integer [1,∞]>", initial 2.
    fn orphans(&self) -> u32 {
        2
    }
    fn widows(&self) -> u32 {
        2
    }
    fn box_decoration_break(&self) -> BoxDecorationBreak {
        BoxDecorationBreak::Slice
    }
    /// `column-count`; `None` is auto.
    fn column_count(&self) -> Option<u32> {
        None
    }
    /// `column-width`; `None` is auto.
    fn column_width(&self) -> ColumnWidth {
        None
    }
    fn column_fill(&self) -> ColumnFill {
        ColumnFill::Balance
    }
    fn column_span(&self) -> ColumnSpan {
        ColumnSpan::None
    }

    // Containment (css-contain-2) and what else makes a box a containing block.
    /// The containment the box asks for (`contain`, and what implies it: see [`Contain`]).
    /// None by default.
    fn contain(&self) -> Contain {
        Contain::NONE
    }
    /// `contain-intrinsic-width` (css-sizing-4 §6.2): the explicit intrinsic inner width a
    /// size-contained box is sized with; `None` for `none`. For `auto <length>` the host gives
    /// the size it remembers of the box's last layout, if any, else the length.
    fn contain_intrinsic_width(&self) -> Option<Au> {
        None
    }
    /// `contain-intrinsic-height`, as `contain_intrinsic_width`.
    fn contain_intrinsic_height(&self) -> Option<Au> {
        None
    }
    /// The box is the containing block of fixed-position descendants, and so of absolutely
    /// positioned ones, for a reason only the host knows: a `transform` other than `none`,
    /// `translate`, `rotate` or `scale`, `perspective`, `transform-style: preserve-3d`
    /// (css-transforms-1 §2, css-transforms-2 §6), `filter` or `backdrop-filter` other than
    /// `none` (filter-effects-1 §4, -2 §3), `will-change` naming any of these or `contain`
    /// (css-will-change-1 §3), each where it applies (not on non-atomic inline boxes). Layout
    /// and paint containment are phai-layout's own (`contain`). No by default.
    fn contains_fixed(&self) -> bool {
        false
    }
    /// The box's ruby display type (css-ruby-1 §2.1): none by default. Read on inline-level
    /// boxes and the children of a ruby container (inline.rs, `add_ruby`).
    fn ruby_display(&self) -> RubyDisplay {
        RubyDisplay::None
    }

    // Anchor positioning (css-anchor-position-1, style_anchor.rs): none by default. Read only
    // for absolutely positioned boxes (anchor.rs); the ordinary properties hold the fallbacks.
    /// `anchor-name` (§2.1).
    fn anchor_names(&self) -> &[AnchorName] {
        &[]
    }
    /// `anchor-scope` (§2.3).
    fn anchor_scope(&self) -> AnchorScope<'_> {
        AnchorScope::None
    }
    /// `position-anchor` (§2.4): the default anchor's name; `None` for `auto` with no implicit
    /// anchor (the host names an implicit anchor here when it has one).
    fn position_anchor(&self) -> Option<AnchorName> {
        None
    }
    /// The insets given with `anchor()` or `anchor-size()` (§3.2, §3.3), physical; `inset()`
    /// holds what they are where anchors do not apply.
    fn anchor_insets(&self) -> PhysicalSides<Option<AnchorValue>> {
        PhysicalSides::default()
    }
    /// The sizing properties given with `anchor-size()` (§3.3); `width()` and the others hold
    /// what they are where anchors do not apply.
    fn anchor_sizes(&self) -> AnchorSizes {
        AnchorSizes::default()
    }
    /// The margins given with `anchor-size()` (§3.3), physical; `margin()` holds what they are
    /// where anchors do not apply.
    fn anchor_margins(&self) -> PhysicalSides<Option<AnchorValue>> {
        PhysicalSides::default()
    }
    /// `position-area` (§3.1).
    fn position_area(&self) -> PositionArea {
        PositionArea::NONE
    }
    /// `justify-self: anchor-center`, `align-self: anchor-center` (§3.4); `justify_self()` and
    /// `align_self()` give `center` for them.
    fn anchor_center(&self) -> (bool, bool) {
        (false, false)
    }
    /// The position options of `position-try-fallbacks` (§5.1), each the box's style with the
    /// option applied (an `@position-try` rule's declarations, the try-tactics' flips), in
    /// order; the box's own style is the first option and is not in the list.
    fn position_try_options(&self) -> Vec<Self>
    where
        Self: Sized,
    {
        Vec::new()
    }
    /// `position-try-order` (§5.2).
    fn position_try_order(&self) -> PositionTryOrder {
        PositionTryOrder::Normal
    }
    /// `position-visibility` (§6).
    fn position_visibility(&self) -> PositionVisibility {
        PositionVisibility::default()
    }
}

/// The kinds of containment that change layout (css-contain-2 §3): `contain: size` (with
/// `strict`), `inline-size`, `layout` (with `content` and `strict`) and `paint` (with
/// `content` and `strict`); style containment changes nothing layout does. A host folds in
/// what implies containment: `container-type: size` gives size and layout, `inline-size`
/// gives inline-size and layout (css-contain-3 §2.1); `content-visibility: hidden`, and
/// `auto` while its contents are skipped, give size, layout and paint (css-contain-2 §4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Contain {
    pub size: bool,
    pub inline_size: bool,
    pub layout: bool,
    pub paint: bool,
}

impl Contain {
    pub const NONE: Contain = Contain { size: false, inline_size: false, layout: false, paint: false };
    /// `contain: strict` (size layout paint style).
    pub const STRICT: Contain = Contain { size: true, inline_size: false, layout: true, paint: true };
    /// `contain: content` (layout paint style).
    pub const CONTENT: Contain = Contain { size: false, inline_size: false, layout: true, paint: true };

    /// Containment in the box's inline axis (size or inline-size containment).
    pub fn inline_axis(self) -> bool {
        self.size || self.inline_size
    }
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
    pub inset: PhysicalSides<Inset>,
    pub inline: crate::text::InlineStyle,
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: FlexBasis,
    pub order: i32,
    pub justify_content: ContentAlignment,
    pub align_content: ContentAlignment,
    pub align_items: SelfAlignment,
    pub align_self: SelfAlignment,
    pub row_gap: LengthPercentage,
    pub column_gap: LengthPercentage,
    pub visibility: Visibility,
    pub justify_items: SelfAlignment,
    pub justify_self: SelfAlignment,
    pub grid_template_columns: GridTemplate,
    pub grid_template_rows: GridTemplate,
    pub grid_template_areas: Option<Arc<GridAreas>>,
    pub grid_auto_columns: AutoTracks,
    pub grid_auto_rows: AutoTracks,
    pub grid_auto_flow: GridAutoFlow,
    pub grid_lanes: bool,
    pub fit_tolerance: FitTolerance,
    pub grid_row_start: GridLine,
    pub grid_row_end: GridLine,
    pub grid_column_start: GridLine,
    pub grid_column_end: GridLine,
    pub column_gap_normal: bool,
    pub row_gap_normal: bool,
    pub table_part: TablePart,
    pub table_layout: TableLayout,
    pub border_collapse: BorderCollapse,
    pub border_spacing: BorderSpacing,
    pub caption_side: CaptionSide,
    pub empty_cells: EmptyCells,
    /// `None`: from the widths (`StyleSource::border_style`'s default).
    pub border_style: Option<PhysicalSides<BorderStyle>>,
    pub col_span: u32,
    pub row_span: u32,
    pub break_before: BreakBetween,
    pub break_after: BreakBetween,
    pub break_inside: BreakInside,
    pub orphans: u32,
    pub widows: u32,
    pub box_decoration_break: BoxDecorationBreak,
    pub column_count: Option<u32>,
    pub column_width: ColumnWidth,
    pub column_fill: ColumnFill,
    pub column_span: ColumnSpan,
    pub contain: Contain,
    pub contain_intrinsic_width: Option<Au>,
    pub contain_intrinsic_height: Option<Au>,
    pub contains_fixed: bool,
    pub ruby: RubyDisplay,
    /// Anchor positioning (style_anchor.rs).
    pub anchor: AnchorStyle,
    /// `position-try-fallbacks`: the options, each a whole style.
    pub position_try: Vec<Style>,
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
            inset: PhysicalSides::all(Inset::Auto),
            inline: crate::text::InlineStyle::INITIAL,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Nowrap,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: FlexBasis::default(),
            order: 0,
            justify_content: ContentAlignment::default(),
            align_content: ContentAlignment::default(),
            align_items: SelfAlignment::new(SelfPosition::Normal),
            align_self: SelfAlignment::new(SelfPosition::Auto),
            row_gap: LengthPercentage::ZERO,
            column_gap: LengthPercentage::ZERO,
            visibility: Visibility::Visible,
            justify_items: SelfAlignment::new(SelfPosition::Normal),
            justify_self: SelfAlignment::new(SelfPosition::Auto),
            grid_template_columns: GridTemplate::None,
            grid_template_rows: GridTemplate::None,
            grid_template_areas: None,
            grid_auto_columns: AutoTracks::default(),
            grid_auto_rows: AutoTracks::default(),
            grid_auto_flow: GridAutoFlow::default(),
            grid_lanes: false,
            fit_tolerance: FitTolerance::Normal,
            grid_row_start: GridLine::Auto,
            grid_row_end: GridLine::Auto,
            grid_column_start: GridLine::Auto,
            grid_column_end: GridLine::Auto,
            column_gap_normal: false,
            row_gap_normal: false,
            table_part: TablePart::None,
            table_layout: TableLayout::Auto,
            border_collapse: BorderCollapse::Separate,
            border_spacing: BorderSpacing::default(),
            caption_side: CaptionSide::Top,
            empty_cells: EmptyCells::Show,
            border_style: None,
            col_span: 1,
            row_span: 1,
            break_before: BreakBetween::Auto,
            break_after: BreakBetween::Auto,
            break_inside: BreakInside::Auto,
            orphans: 2,
            widows: 2,
            box_decoration_break: BoxDecorationBreak::Slice,
            column_count: None,
            column_width: None,
            column_fill: ColumnFill::Balance,
            column_span: ColumnSpan::None,
            contain: Contain::NONE,
            contain_intrinsic_width: None,
            contain_intrinsic_height: None,
            contains_fixed: false,
            ruby: RubyDisplay::None,
            anchor: AnchorStyle::default(),
            position_try: Vec::new(),
        }
    }
}

impl StyleSource for Style {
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
    fn inset(&self) -> PhysicalSides<Inset> {
        self.inset
    }
    fn inline_style(&self) -> &crate::text::InlineStyle {
        &self.inline
    }
    fn flex_direction(&self) -> FlexDirection {
        self.flex_direction
    }
    fn flex_wrap(&self) -> FlexWrap {
        self.flex_wrap
    }
    fn flex_grow(&self) -> f32 {
        self.flex_grow
    }
    fn flex_shrink(&self) -> f32 {
        self.flex_shrink
    }
    fn flex_basis(&self) -> FlexBasis {
        self.flex_basis
    }
    fn order(&self) -> i32 {
        self.order
    }
    fn justify_content(&self) -> ContentAlignment {
        self.justify_content
    }
    fn align_content(&self) -> ContentAlignment {
        self.align_content
    }
    fn align_items(&self) -> SelfAlignment {
        self.align_items
    }
    fn align_self(&self) -> SelfAlignment {
        self.align_self
    }
    fn row_gap(&self) -> LengthPercentage {
        self.row_gap
    }
    fn column_gap(&self) -> LengthPercentage {
        self.column_gap
    }
    fn visibility(&self) -> Visibility {
        self.visibility
    }
    fn justify_items(&self) -> SelfAlignment {
        self.justify_items
    }
    fn justify_self(&self) -> SelfAlignment {
        self.justify_self
    }
    fn grid_template_columns(&self) -> GridTemplate {
        self.grid_template_columns.clone()
    }
    fn grid_template_rows(&self) -> GridTemplate {
        self.grid_template_rows.clone()
    }
    fn grid_template_areas(&self) -> Option<Arc<GridAreas>> {
        self.grid_template_areas.clone()
    }
    fn grid_auto_columns(&self) -> AutoTracks {
        self.grid_auto_columns.clone()
    }
    fn grid_auto_rows(&self) -> AutoTracks {
        self.grid_auto_rows.clone()
    }
    fn grid_auto_flow(&self) -> GridAutoFlow {
        self.grid_auto_flow
    }
    fn grid_lanes(&self) -> bool {
        self.grid_lanes
    }
    fn fit_tolerance(&self) -> FitTolerance {
        self.fit_tolerance
    }
    fn grid_row_start(&self) -> GridLine {
        self.grid_row_start.clone()
    }
    fn grid_row_end(&self) -> GridLine {
        self.grid_row_end.clone()
    }
    fn grid_column_start(&self) -> GridLine {
        self.grid_column_start.clone()
    }
    fn grid_column_end(&self) -> GridLine {
        self.grid_column_end.clone()
    }
    fn column_gap_normal(&self) -> bool {
        self.column_gap_normal
    }
    fn row_gap_normal(&self) -> bool {
        self.row_gap_normal
    }
    fn table_part(&self) -> TablePart {
        self.table_part
    }
    fn table_layout(&self) -> TableLayout {
        self.table_layout
    }
    fn border_collapse(&self) -> BorderCollapse {
        self.border_collapse
    }
    fn border_spacing(&self) -> BorderSpacing {
        self.border_spacing
    }
    fn caption_side(&self) -> CaptionSide {
        self.caption_side
    }
    fn empty_cells(&self) -> EmptyCells {
        self.empty_cells
    }
    fn border_style(&self) -> PhysicalSides<BorderStyle> {
        match self.border_style {
            Some(s) => s,
            None => {
                let w = self.border_width;
                let s = |w: Au| if w > Au::ZERO { BorderStyle::Solid } else { BorderStyle::None };
                PhysicalSides::new(s(w.top), s(w.right), s(w.bottom), s(w.left))
            }
        }
    }
    fn col_span(&self) -> u32 {
        self.col_span
    }
    fn row_span(&self) -> u32 {
        self.row_span
    }
    fn break_before(&self) -> BreakBetween {
        self.break_before
    }
    fn break_after(&self) -> BreakBetween {
        self.break_after
    }
    fn break_inside(&self) -> BreakInside {
        self.break_inside
    }
    fn orphans(&self) -> u32 {
        self.orphans
    }
    fn widows(&self) -> u32 {
        self.widows
    }
    fn box_decoration_break(&self) -> BoxDecorationBreak {
        self.box_decoration_break
    }
    fn column_count(&self) -> Option<u32> {
        self.column_count
    }
    fn column_width(&self) -> ColumnWidth {
        self.column_width
    }
    fn column_fill(&self) -> ColumnFill {
        self.column_fill
    }
    fn column_span(&self) -> ColumnSpan {
        self.column_span
    }
    fn contain(&self) -> Contain {
        self.contain
    }
    fn contain_intrinsic_width(&self) -> Option<Au> {
        self.contain_intrinsic_width
    }
    fn contain_intrinsic_height(&self) -> Option<Au> {
        self.contain_intrinsic_height
    }
    fn contains_fixed(&self) -> bool {
        self.contains_fixed
    }
    fn ruby_display(&self) -> RubyDisplay {
        self.ruby
    }
    fn anchor_names(&self) -> &[AnchorName] {
        &self.anchor.names
    }
    fn anchor_scope(&self) -> AnchorScope<'_> {
        self.anchor.scope.as_scope()
    }
    fn position_anchor(&self) -> Option<AnchorName> {
        self.anchor.position_anchor
    }
    fn anchor_insets(&self) -> PhysicalSides<Option<AnchorValue>> {
        self.anchor.insets.clone()
    }
    fn anchor_sizes(&self) -> AnchorSizes {
        self.anchor.sizes.clone()
    }
    fn anchor_margins(&self) -> PhysicalSides<Option<AnchorValue>> {
        self.anchor.margins.clone()
    }
    fn position_area(&self) -> PositionArea {
        self.anchor.area
    }
    fn anchor_center(&self) -> (bool, bool) {
        self.anchor.center
    }
    fn position_try_options(&self) -> Vec<Self> {
        self.position_try.clone()
    }
    fn position_try_order(&self) -> PositionTryOrder {
        self.anchor.try_order
    }
    fn position_visibility(&self) -> PositionVisibility {
        self.anchor.visibility
    }
}
