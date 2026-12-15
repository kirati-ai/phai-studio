//! The style that fragmentation reads (css-break-3, css-multicol-1): breaks between and inside
//! boxes, orphans and widows, `box-decoration-break`, and the multi-column properties.

use crate::geom::Au;

/// `break-before` / `break-after` (css-break-3 §3.1): "auto | avoid | avoid-page | page | left |
/// right | recto | verso | avoid-column | column | avoid-region | region".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BreakBetween {
    #[default]
    Auto,
    Avoid,
    AvoidPage,
    Page,
    Left,
    Right,
    Recto,
    Verso,
    AvoidColumn,
    Column,
    AvoidRegion,
    Region,
}

/// The kind of a fragmentation context (css-break-3 §4.2 "Types of Breaks").
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BreakKind {
    Page,
    Column,
}

impl BreakBetween {
    /// One of the "forced break values" that applies in a context of this kind: "If the forced
    /// break is not contained within a matching type of fragmentation context, then the forced
    /// break has no effect."
    pub fn forces(self, kind: BreakKind) -> bool {
        match self {
            BreakBetween::Page | BreakBetween::Left | BreakBetween::Right | BreakBetween::Recto | BreakBetween::Verso => kind == BreakKind::Page,
            BreakBetween::Column => kind == BreakKind::Column,
            _ => false,
        }
    }

    /// One of the "avoid break values" that applies in a context of this kind.
    pub fn avoids(self, kind: BreakKind) -> bool {
        match self {
            BreakBetween::Avoid => true,
            BreakBetween::AvoidPage => kind == BreakKind::Page,
            BreakBetween::AvoidColumn => kind == BreakKind::Column,
            _ => false,
        }
    }
}

/// `break-inside` (css-break-3 §3.2): "auto | avoid | avoid-page | avoid-column | avoid-region".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BreakInside {
    #[default]
    Auto,
    Avoid,
    AvoidPage,
    AvoidColumn,
    AvoidRegion,
}

impl BreakInside {
    pub fn avoids(self, kind: BreakKind) -> bool {
        match self {
            BreakInside::Avoid => true,
            BreakInside::AvoidPage => kind == BreakKind::Page,
            BreakInside::AvoidColumn => kind == BreakKind::Column,
            _ => false,
        }
    }
}

/// `box-decoration-break` (css-break-3 §5.4): "slice | clone".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BoxDecorationBreak {
    #[default]
    Slice,
    Clone,
}

/// `column-fill` (css-multicol-1 §7.1): "auto | balance | balance-all".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ColumnFill {
    Auto,
    #[default]
    Balance,
    BalanceAll,
}

/// `column-span` (css-multicol-1 §6.1): "none | all".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ColumnSpan {
    #[default]
    None,
    All,
}

/// `column-width`: "auto | <length [0,∞]>"; `None` is auto.
pub type ColumnWidth = Option<Au>;
