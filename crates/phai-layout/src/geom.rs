//! Geometry: app units, logical and physical sizes, rectangles and sides, writing modes.
//!
//! Layout works in logical terms (inline and block, css-writing-modes-4 §6) and turns them
//! into physical ones (x, y, width, height) only at the end, given the size of the box they
//! sit in. All lengths are app units: 1/60 of a CSS pixel, kept in an `i32`, so sums are
//! exact and the same on every machine.

use std::fmt;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

/// An app unit: 1/60 of a CSS px. Arithmetic saturates instead of overflowing, so a huge page
/// (or `Au::MAX` used as "no limit") never wraps around to a negative size.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Au(pub i32);

impl Au {
    /// App units in one CSS px.
    pub const PER_PX: i32 = 60;
    pub const ZERO: Au = Au(0);
    /// The largest length; used for "no maximum" (`max-width: none`).
    pub const MAX: Au = Au(i32::MAX);
    pub const MIN: Au = Au(i32::MIN);

    /// Whole CSS pixels.
    pub const fn from_px(px: i32) -> Au {
        Au(px.saturating_mul(Self::PER_PX))
    }

    /// Fractional CSS pixels, rounded to the nearest app unit (NaN becomes 0).
    pub fn from_f32_px(px: f32) -> Au {
        Au::from_raw_f64(px as f64 * Self::PER_PX as f64)
    }

    /// A raw app-unit count given as a float, rounded to the nearest and clamped to the range.
    pub fn from_raw_f64(raw: f64) -> Au {
        if raw.is_nan() {
            return Au::ZERO;
        }
        // `as` saturates at the ends of the i32 range.
        Au(raw.round() as i32)
    }

    pub fn to_f32_px(self) -> f32 {
        self.0 as f32 / Self::PER_PX as f32
    }

    pub fn to_f64_px(self) -> f64 {
        self.0 as f64 / Self::PER_PX as f64
    }

    /// This length times `factor`, rounded to the nearest app unit.
    pub fn scale_by(self, factor: f32) -> Au {
        Au::from_raw_f64(self.0 as f64 * factor as f64)
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// The length, or zero when it is negative.
    pub fn non_negative(self) -> Au {
        self.max(Au::ZERO)
    }
}

impl fmt::Debug for Au {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}px", self.to_f64_px())
    }
}

impl Add for Au {
    type Output = Au;
    fn add(self, o: Au) -> Au {
        Au(self.0.saturating_add(o.0))
    }
}
impl Sub for Au {
    type Output = Au;
    fn sub(self, o: Au) -> Au {
        Au(self.0.saturating_sub(o.0))
    }
}
impl Neg for Au {
    type Output = Au;
    fn neg(self) -> Au {
        Au(self.0.saturating_neg())
    }
}
impl AddAssign for Au {
    fn add_assign(&mut self, o: Au) {
        *self = *self + o;
    }
}
impl SubAssign for Au {
    fn sub_assign(&mut self, o: Au) {
        *self = *self - o;
    }
}
impl Mul<i32> for Au {
    type Output = Au;
    fn mul(self, k: i32) -> Au {
        Au(self.0.saturating_mul(k))
    }
}
impl Div<i32> for Au {
    type Output = Au;
    /// Division truncates toward zero, as integer division does.
    fn div(self, k: i32) -> Au {
        Au(self.0 / k)
    }
}
impl std::iter::Sum for Au {
    fn sum<I: Iterator<Item = Au>>(iter: I) -> Au {
        iter.fold(Au::ZERO, |a, b| a + b)
    }
}

/// The `writing-mode` property (css-writing-modes-4 §3.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BlockFlow {
    /// Lines are horizontal, blocks go top to bottom.
    #[default]
    HorizontalTb,
    /// Lines are vertical, blocks go right to left.
    VerticalRl,
    /// Lines are vertical, blocks go left to right.
    VerticalLr,
    /// As vertical-rl, glyphs all set sideways.
    SidewaysRl,
    /// Lines are vertical, blocks go left to right, and the inline direction (for ltr) goes
    /// bottom to top (§3.1: "sideways-lr").
    SidewaysLr,
}

/// The `direction` property (css-writing-modes-4 §2.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}

/// A writing mode: `writing-mode` plus `direction`, which together say where the inline and
/// block axes point (css-writing-modes-4 §6).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct WritingMode {
    pub block_flow: BlockFlow,
    pub direction: Direction,
}

/// A side named by its logical role.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LogicalSide {
    InlineStart,
    InlineEnd,
    BlockStart,
    BlockEnd,
}

/// A side named physically.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PhysicalSide {
    Top,
    Right,
    Bottom,
    Left,
}

impl WritingMode {
    pub const HORIZONTAL_TB: WritingMode = WritingMode::new(BlockFlow::HorizontalTb, Direction::Ltr);

    pub const fn new(block_flow: BlockFlow, direction: Direction) -> WritingMode {
        WritingMode { block_flow, direction }
    }

    /// The inline axis is vertical (every mode but horizontal-tb).
    pub fn is_vertical(self) -> bool {
        !matches!(self.block_flow, BlockFlow::HorizontalTb)
    }

    pub fn is_horizontal(self) -> bool {
        !self.is_vertical()
    }

    /// Two writing modes are orthogonal when their inline axes are perpendicular (§7.3).
    pub fn is_orthogonal_to(self, other: WritingMode) -> bool {
        self.is_vertical() != other.is_vertical()
    }

    /// The block direction goes toward smaller physical coordinates (right to left).
    pub fn is_block_reversed(self) -> bool {
        matches!(self.block_flow, BlockFlow::VerticalRl | BlockFlow::SidewaysRl)
    }

    /// The inline direction goes toward smaller physical coordinates (right to left in a
    /// horizontal mode, bottom to top in a vertical one).
    pub fn is_inline_reversed(self) -> bool {
        match self.block_flow {
            // sideways-lr turns the line so that ltr text reads bottom to top (§3.1).
            BlockFlow::SidewaysLr => self.direction == Direction::Ltr,
            _ => self.direction == Direction::Rtl,
        }
    }

    /// The physical side that plays `side` in this writing mode (css-writing-modes-4 §6.4,
    /// table of the abstract-to-physical mappings).
    pub fn physical_side(self, side: LogicalSide) -> PhysicalSide {
        use LogicalSide::*;
        use PhysicalSide::*;
        if self.is_horizontal() {
            let (is, ie) = if self.is_inline_reversed() { (Right, Left) } else { (Left, Right) };
            match side {
                BlockStart => Top,
                BlockEnd => Bottom,
                InlineStart => is,
                InlineEnd => ie,
            }
        } else {
            let (bs, be) = if self.is_block_reversed() { (Right, Left) } else { (Left, Right) };
            let (is, ie) = if self.is_inline_reversed() { (Bottom, Top) } else { (Top, Bottom) };
            match side {
                BlockStart => bs,
                BlockEnd => be,
                InlineStart => is,
                InlineEnd => ie,
            }
        }
    }
}

/// A width and a height.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct PhysicalSize {
    pub width: Au,
    pub height: Au,
}

impl PhysicalSize {
    pub const fn new(width: Au, height: Au) -> Self {
        PhysicalSize { width, height }
    }
    pub const fn from_px(width: i32, height: i32) -> Self {
        PhysicalSize { width: Au::from_px(width), height: Au::from_px(height) }
    }
}

/// A point, x to the right and y down.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct PhysicalPoint {
    pub x: Au,
    pub y: Au,
}

impl PhysicalPoint {
    pub const fn new(x: Au, y: Au) -> Self {
        PhysicalPoint { x, y }
    }
}

/// A rectangle by its top-left corner and size.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct PhysicalRect {
    pub origin: PhysicalPoint,
    pub size: PhysicalSize,
}

impl PhysicalRect {
    pub const fn new(x: Au, y: Au, width: Au, height: Au) -> Self {
        PhysicalRect { origin: PhysicalPoint { x, y }, size: PhysicalSize { width, height } }
    }
    pub fn x(&self) -> Au {
        self.origin.x
    }
    pub fn y(&self) -> Au {
        self.origin.y
    }
    pub fn width(&self) -> Au {
        self.size.width
    }
    pub fn height(&self) -> Au {
        self.size.height
    }
    pub fn max_x(&self) -> Au {
        self.origin.x + self.size.width
    }
    pub fn max_y(&self) -> Au {
        self.origin.y + self.size.height
    }
    /// The rectangle moved by `by`.
    pub fn translate(&self, by: PhysicalPoint) -> PhysicalRect {
        PhysicalRect::new(self.origin.x + by.x, self.origin.y + by.y, self.size.width, self.size.height)
    }
    /// The rectangle with `sides` taken off each edge (never smaller than zero).
    pub fn deflate(&self, sides: &PhysicalSides<Au>) -> PhysicalRect {
        PhysicalRect::new(
            self.origin.x + sides.left,
            self.origin.y + sides.top,
            (self.size.width - sides.left - sides.right).non_negative(),
            (self.size.height - sides.top - sides.bottom).non_negative(),
        )
    }
}

/// Four values by physical side.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct PhysicalSides<T> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

impl<T: Copy> PhysicalSides<T> {
    pub const fn new(top: T, right: T, bottom: T, left: T) -> Self {
        PhysicalSides { top, right, bottom, left }
    }
    pub const fn all(v: T) -> Self {
        PhysicalSides { top: v, right: v, bottom: v, left: v }
    }
    pub fn get(&self, side: PhysicalSide) -> T {
        match side {
            PhysicalSide::Top => self.top,
            PhysicalSide::Right => self.right,
            PhysicalSide::Bottom => self.bottom,
            PhysicalSide::Left => self.left,
        }
    }
    pub fn set(&mut self, side: PhysicalSide, v: T) {
        match side {
            PhysicalSide::Top => self.top = v,
            PhysicalSide::Right => self.right = v,
            PhysicalSide::Bottom => self.bottom = v,
            PhysicalSide::Left => self.left = v,
        }
    }
    pub fn map<U: Copy>(&self, f: impl Fn(T) -> U) -> PhysicalSides<U> {
        PhysicalSides { top: f(self.top), right: f(self.right), bottom: f(self.bottom), left: f(self.left) }
    }
}

/// An inline size and a block size.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct LogicalSize {
    pub inline: Au,
    pub block: Au,
}

impl LogicalSize {
    pub const fn new(inline: Au, block: Au) -> Self {
        LogicalSize { inline, block }
    }
    pub fn to_physical(self, wm: WritingMode) -> PhysicalSize {
        if wm.is_vertical() {
            PhysicalSize::new(self.block, self.inline)
        } else {
            PhysicalSize::new(self.inline, self.block)
        }
    }
    pub fn from_physical(size: PhysicalSize, wm: WritingMode) -> Self {
        if wm.is_vertical() {
            LogicalSize::new(size.height, size.width)
        } else {
            LogicalSize::new(size.width, size.height)
        }
    }
    /// The same size seen from another writing mode: the axes swap when the two are
    /// orthogonal.
    pub fn convert(self, from: WritingMode, to: WritingMode) -> Self {
        if from.is_orthogonal_to(to) {
            LogicalSize::new(self.block, self.inline)
        } else {
            self
        }
    }
}

/// An offset along the inline and block axes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct LogicalVec {
    pub inline: Au,
    pub block: Au,
}

impl LogicalVec {
    pub const fn new(inline: Au, block: Au) -> Self {
        LogicalVec { inline, block }
    }
}

/// A rectangle by its start corner (inline-start, block-start) and size.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct LogicalRect {
    pub start: LogicalVec,
    pub size: LogicalSize,
}

impl LogicalRect {
    pub const fn new(start: LogicalVec, size: LogicalSize) -> Self {
        LogicalRect { start, size }
    }

    /// The physical rectangle, relative to the top-left of a container of physical size
    /// `container` whose logical axes are those of `wm`.
    pub fn to_physical(&self, wm: WritingMode, container: PhysicalSize) -> PhysicalRect {
        let size = self.size.to_physical(wm);
        let (x, y);
        if wm.is_horizontal() {
            x = if wm.is_inline_reversed() {
                container.width - self.start.inline - size.width
            } else {
                self.start.inline
            };
            y = self.start.block;
        } else {
            x = if wm.is_block_reversed() {
                container.width - self.start.block - size.width
            } else {
                self.start.block
            };
            y = if wm.is_inline_reversed() {
                container.height - self.start.inline - size.height
            } else {
                self.start.inline
            };
        }
        PhysicalRect { origin: PhysicalPoint::new(x, y), size }
    }

    /// The inverse of `to_physical`.
    pub fn from_physical(rect: PhysicalRect, wm: WritingMode, container: PhysicalSize) -> Self {
        let size = LogicalSize::from_physical(rect.size, wm);
        let (inline, block);
        if wm.is_horizontal() {
            inline = if wm.is_inline_reversed() {
                container.width - rect.origin.x - rect.size.width
            } else {
                rect.origin.x
            };
            block = rect.origin.y;
        } else {
            block = if wm.is_block_reversed() {
                container.width - rect.origin.x - rect.size.width
            } else {
                rect.origin.x
            };
            inline = if wm.is_inline_reversed() {
                container.height - rect.origin.y - rect.size.height
            } else {
                rect.origin.y
            };
        }
        LogicalRect { start: LogicalVec::new(inline, block), size }
    }
}

/// Four values by logical side.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct LogicalSides<T> {
    pub inline_start: T,
    pub inline_end: T,
    pub block_start: T,
    pub block_end: T,
}

impl<T: Copy> LogicalSides<T> {
    pub const fn new(inline_start: T, inline_end: T, block_start: T, block_end: T) -> Self {
        LogicalSides { inline_start, inline_end, block_start, block_end }
    }
    pub const fn all(v: T) -> Self {
        LogicalSides { inline_start: v, inline_end: v, block_start: v, block_end: v }
    }
    pub fn get(&self, side: LogicalSide) -> T {
        match side {
            LogicalSide::InlineStart => self.inline_start,
            LogicalSide::InlineEnd => self.inline_end,
            LogicalSide::BlockStart => self.block_start,
            LogicalSide::BlockEnd => self.block_end,
        }
    }
    pub fn map<U: Copy>(&self, f: impl Fn(T) -> U) -> LogicalSides<U> {
        LogicalSides {
            inline_start: f(self.inline_start),
            inline_end: f(self.inline_end),
            block_start: f(self.block_start),
            block_end: f(self.block_end),
        }
    }
    /// The physical sides these logical sides are in `wm`.
    pub fn to_physical(&self, wm: WritingMode) -> PhysicalSides<T> {
        let mut out = PhysicalSides::all(self.inline_start);
        for side in [LogicalSide::InlineStart, LogicalSide::InlineEnd, LogicalSide::BlockStart, LogicalSide::BlockEnd] {
            out.set(wm.physical_side(side), self.get(side));
        }
        out
    }
    /// The logical sides that the physical `sides` are in `wm`.
    pub fn from_physical(sides: &PhysicalSides<T>, wm: WritingMode) -> Self {
        LogicalSides {
            inline_start: sides.get(wm.physical_side(LogicalSide::InlineStart)),
            inline_end: sides.get(wm.physical_side(LogicalSide::InlineEnd)),
            block_start: sides.get(wm.physical_side(LogicalSide::BlockStart)),
            block_end: sides.get(wm.physical_side(LogicalSide::BlockEnd)),
        }
    }
    /// The same sides seen from another writing mode.
    pub fn convert(&self, from: WritingMode, to: WritingMode) -> Self {
        if from == to {
            *self
        } else {
            Self::from_physical(&self.to_physical(from), to)
        }
    }
}

impl LogicalSides<Au> {
    pub fn inline_sum(&self) -> Au {
        self.inline_start + self.inline_end
    }
    pub fn block_sum(&self) -> Au {
        self.block_start + self.block_end
    }
}
