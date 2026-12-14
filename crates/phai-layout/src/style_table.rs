//! The values of the table properties (CSS 2.2 §17, css-tables-3 §2-§3): the table-internal
//! display types, `table-layout`, `border-collapse`, `border-spacing`, `caption-side`,
//! `empty-cells`, `border-style` (for collapsed borders), and the spans HTML gives cells and
//! columns. Re-exported from `style`.

use crate::geom::Au;

/// The table-internal `display` values and `table-caption` (css-display-3 §2.4, css-tables-3
/// §2.1). A box with one of these is a part of a table; its `display_inner` and
/// `display_outer` are not read. `table` and `inline-table` themselves are
/// `DisplayInner::Table` with `DisplayOuter::Block` or `Inline`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TablePart {
    /// Not a table part.
    #[default]
    None,
    RowGroup,
    /// "the first such row group is always displayed before all other rows and row groups".
    HeaderGroup,
    /// "the first such row group is always displayed after all other rows and row groups".
    FooterGroup,
    Row,
    Column,
    ColumnGroup,
    Cell,
    Caption,
}

impl TablePart {
    /// "table-internal box: A table-cell, table-track or table-track-group box".
    pub fn is_internal(self) -> bool {
        !matches!(self, TablePart::None | TablePart::Caption)
    }
    /// "proper table child box: A table-track-group, table-track, or table-caption box".
    pub fn is_proper_table_child(self) -> bool {
        !matches!(self, TablePart::None | TablePart::Cell)
    }
    /// A table-row-group, table-header-group or table-footer-group.
    pub fn is_row_group(self) -> bool {
        matches!(self, TablePart::RowGroup | TablePart::HeaderGroup | TablePart::FooterGroup)
    }
}

/// `table-layout` (css-tables-3 §3.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TableLayout {
    #[default]
    Auto,
    Fixed,
}

/// `border-collapse` (css-tables-3 §3.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BorderCollapse {
    #[default]
    Separate,
    Collapse,
}

/// `border-spacing` (css-tables-3 §3.2.1): "the first gives the horizontal spacing and the
/// second the vertical spacing". Physical; non-negative.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct BorderSpacing {
    pub horizontal: Au,
    pub vertical: Au,
}

impl BorderSpacing {
    pub const fn px(horizontal: i32, vertical: i32) -> Self {
        BorderSpacing { horizontal: Au::from_px(horizontal), vertical: Au::from_px(vertical) }
    }
}

/// `caption-side` (css-tables-3 §3.3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum CaptionSide {
    #[default]
    Top,
    Bottom,
}

/// `empty-cells` (css-tables-3 §6.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum EmptyCells {
    #[default]
    Show,
    Hide,
}

/// `border-style` (css-backgrounds-3 §3.2). Layout reads it only to resolve collapsed borders
/// (CSS 2.2 §17.6.2.1); the used widths come from `border_width`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BorderStyle {
    #[default]
    None,
    Hidden,
    Dotted,
    Dashed,
    Solid,
    Double,
    Groove,
    Ridge,
    Inset,
    Outset,
}

impl BorderStyle {
    /// The order of §17.6.2.1 rule 3: "styles are preferred in this order: 'double', 'solid',
    /// 'dashed', 'dotted', 'ridge', 'outset', 'groove', and the lowest: 'inset'". Higher wins;
    /// `none` lowest of all and `hidden` above all (rules 1 and 2).
    pub fn rank(self) -> u8 {
        match self {
            BorderStyle::None => 0,
            BorderStyle::Inset => 1,
            BorderStyle::Groove => 2,
            BorderStyle::Outset => 3,
            BorderStyle::Ridge => 4,
            BorderStyle::Dotted => 5,
            BorderStyle::Dashed => 6,
            BorderStyle::Solid => 7,
            BorderStyle::Double => 8,
            BorderStyle::Hidden => 9,
        }
    }
}
