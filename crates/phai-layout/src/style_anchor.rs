//! The style of anchor positioning (css-anchor-position-1): what a host gives for
//! `anchor-name`, `anchor-scope`, `position-anchor`, `anchor()` in the insets, `anchor-size()`
//! in the sizes, insets and margins (both inside calc(), min(), max() and clamp()), `position-area`, `anchor-center`, `position-try-fallbacks` with
//! `position-try-order`, and `position-visibility`. The ordinary properties hold what applies
//! where anchors do not: an inset or size given as `anchor()` / `anchor-size()` is given as
//! its fallback there (`auto` when it has none), so a box that is not anchor-positioned is
//! laid out as if the functions were not there; `anchor-center` is given as `center`.
//! Layout (anchor.rs) reads these only for absolutely positioned boxes.

use crate::geom::PhysicalSides;
use crate::style::LengthPercentage;

/// A `<dashed-ident>` naming an anchor: the host's key for it (equal names, equal keys).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AnchorName(pub u64);

/// `anchor-scope` (§2.3): the names whose lookups stay inside this box's subtree.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum AnchorScope<'a> {
    #[default]
    None,
    All,
    Names(&'a [AnchorName]),
}

/// `anchor-scope` as a `Style` keeps it.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum AnchorScopeValue {
    #[default]
    None,
    All,
    Names(Vec<AnchorName>),
}

impl AnchorScopeValue {
    pub fn as_scope(&self) -> AnchorScope<'_> {
        match self {
            AnchorScopeValue::None => AnchorScope::None,
            AnchorScopeValue::All => AnchorScope::All,
            AnchorScopeValue::Names(n) => AnchorScope::Names(n),
        }
    }
}

impl AnchorScope<'_> {
    /// Whether lookups of `name` stay inside the box with this scope.
    pub fn scopes(&self, name: AnchorName) -> bool {
        match self {
            AnchorScope::None => false,
            AnchorScope::All => true,
            AnchorScope::Names(n) => n.contains(&name),
        }
    }
}

/// `<anchor-side>` (§3.2.1).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AnchorSide {
    /// The same side as the inset property.
    Inside,
    /// The opposite side.
    Outside,
    Top,
    Right,
    Bottom,
    Left,
    /// In the containing block's writing mode.
    Start,
    End,
    /// In the positioned box's own writing mode.
    SelfStart,
    SelfEnd,
    Center,
    /// From the start side (0) to the end side (100), in the containing block's writing mode.
    Percent(f32),
}

/// `anchor(<anchor-name>? <anchor-side>, <fallback>?)` (§3.2), valid in an inset property.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AnchorFn {
    /// `None`: the box's default anchor (`position-anchor`).
    pub name: Option<AnchorName>,
    pub side: AnchorSide,
    /// Used when the anchor cannot be found or the side does not apply; `None`: the whole
    /// declaration is "invalid at computed-value time" then (the property's initial value).
    pub fallback: Option<LengthPercentage>,
}

impl AnchorFn {
    pub const fn new(name: Option<AnchorName>, side: AnchorSide) -> Self {
        AnchorFn { name, side, fallback: None }
    }
}

/// `<anchor-size>` (§3.3): which size of the anchor box; `Same` is the axis of the property
/// it is in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AnchorDim {
    #[default]
    Same,
    Width,
    Height,
    /// In the containing block's writing mode.
    Block,
    Inline,
    /// In the positioned box's own writing mode.
    SelfBlock,
    SelfInline,
}

/// `anchor-size(<anchor-name>? <anchor-size>?, <fallback>?)` (§3.3), valid in a sizing, an
/// inset or a margin property.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AnchorSizeFn {
    pub name: Option<AnchorName>,
    pub dim: AnchorDim,
    /// `None`: the whole declaration is invalid then (the property's initial value: `auto`,
    /// `none` for a maximum, 0 for a margin).
    pub fallback: Option<LengthPercentage>,
}

impl AnchorSizeFn {
    pub const fn new(name: Option<AnchorName>, dim: AnchorDim) -> Self {
        AnchorSizeFn { name, dim, fallback: None }
    }
}

/// A property's value with `anchor()` or `anchor-size()` in it: the functions inside the math
/// functions of css-values-4 §10 (calc(), min(), max(), clamp()), as the host's computed value
/// keeps them. Percentages are of what the property's own are of.
#[derive(Clone, PartialEq, Debug)]
pub enum AnchorValue {
    Anchor(AnchorFn),
    Size(AnchorSizeFn),
    Value(LengthPercentage),
    /// `a + b + ...` (a difference is a sum with a product by -1).
    Sum(Vec<AnchorValue>),
    /// `a * k` (and `a / k`, as `a * (1 / k)`).
    Product(Box<AnchorValue>, f32),
    Min(Vec<AnchorValue>),
    Max(Vec<AnchorValue>),
    /// `clamp(min, value, max)`.
    Clamp(Box<[AnchorValue; 3]>),
}

impl From<AnchorFn> for AnchorValue {
    fn from(f: AnchorFn) -> Self {
        AnchorValue::Anchor(f)
    }
}

impl From<AnchorSizeFn> for AnchorValue {
    fn from(f: AnchorSizeFn) -> Self {
        AnchorValue::Size(f)
    }
}

impl From<LengthPercentage> for AnchorValue {
    fn from(v: LengthPercentage) -> Self {
        AnchorValue::Value(v)
    }
}

impl AnchorValue {
    /// `self + v`.
    pub fn plus(self, v: impl Into<AnchorValue>) -> AnchorValue {
        AnchorValue::Sum(vec![self, v.into()])
    }
}

/// The sizing properties given with `anchor-size()`, physical.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct AnchorSizes {
    pub width: Option<AnchorValue>,
    pub height: Option<AnchorValue>,
    pub min_width: Option<AnchorValue>,
    pub min_height: Option<AnchorValue>,
    pub max_width: Option<AnchorValue>,
    pub max_height: Option<AnchorValue>,
}

impl AnchorSizes {
    pub fn is_empty(&self) -> bool {
        *self == AnchorSizes::default()
    }
}

/// The axis a `position-area` keyword names (§3.1.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AreaAxis {
    /// `left`, `right`, `span-left`... : start is the left.
    Left,
    /// `top`, `bottom`, `span-top`... : start is the top.
    Top,
    /// `x-start`, `x-end`...: the horizontal axis, its start as the containing block's
    /// writing mode has it.
    X,
    Y,
    /// `self-x-start`...: the same in the box's own writing mode.
    SelfX,
    SelfY,
    Block,
    Inline,
    SelfBlock,
    SelfInline,
    /// `start`, `end`, `center`, `span-start`, `span-end`, `span-all`: the axis comes from
    /// the other keyword, or the first is the block axis and the second the inline axis.
    Either,
    /// `self-start`, `self-end`, `span-self-start`, `span-self-end`: as `Either`, in the
    /// box's own writing mode.
    SelfEither,
}

/// Which of the three tracks a `position-area` keyword takes in its axis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AreaRegion {
    Start,
    Center,
    End,
    /// Start and center.
    SpanStart,
    /// Center and end.
    SpanEnd,
    SpanAll,
}

/// `position-area` (§3.1): `none` when both are `None`; one keyword is in `first`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PositionArea {
    pub first: Option<(AreaAxis, AreaRegion)>,
    pub second: Option<(AreaAxis, AreaRegion)>,
}

impl PositionArea {
    pub const NONE: PositionArea = PositionArea { first: None, second: None };

    pub const fn new(first: (AreaAxis, AreaRegion), second: Option<(AreaAxis, AreaRegion)>) -> Self {
        PositionArea { first: Some(first), second }
    }

    pub fn is_none(&self) -> bool {
        self.first.is_none() && self.second.is_none()
    }
}

/// `position-try-order` (§5.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PositionTryOrder {
    #[default]
    Normal,
    MostWidth,
    MostHeight,
    MostBlockSize,
    MostInlineSize,
}

/// `position-visibility` (§6): `always` when none is set.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PositionVisibility {
    pub anchors_valid: bool,
    pub anchors_visible: bool,
    pub no_overflow: bool,
}

/// What a `Style` keeps of anchor positioning (`StyleSource`'s anchor methods read it).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct AnchorStyle {
    pub names: Vec<AnchorName>,
    pub scope: AnchorScopeValue,
    pub position_anchor: Option<AnchorName>,
    pub insets: PhysicalSides<Option<AnchorValue>>,
    pub sizes: AnchorSizes,
    pub margins: PhysicalSides<Option<AnchorValue>>,
    pub area: PositionArea,
    /// `justify-self: anchor-center`, `align-self: anchor-center`.
    pub center: (bool, bool),
    pub try_order: PositionTryOrder,
    pub visibility: PositionVisibility,
}

impl AnchorStyle {
    /// Whether the box uses its anchors (or position fallback) at all.
    pub fn is_used(&self) -> bool {
        self.position_anchor.is_some()
            || self.insets.top.is_some()
            || self.insets.right.is_some()
            || self.insets.bottom.is_some()
            || self.insets.left.is_some()
            || !self.sizes.is_empty()
            || self.margins != PhysicalSides::default()
            || !self.area.is_none()
            || self.center != (false, false)
    }
}
