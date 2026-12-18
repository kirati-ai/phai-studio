//! Helpers for the table tests (CSS 2.2 §17, css-tables-3). Numbers in the tests are worked
//! out from the specifications' steps (named beside each).
#![allow(dead_code)]

use super::common::*;

pub fn table() -> Style {
    Style { display_inner: DisplayInner::Table, ..Style::default() }
}

pub fn part(p: TablePart) -> Style {
    Style { table_part: p, ..Style::default() }
}

pub fn row() -> Style {
    part(TablePart::Row)
}

pub fn cell() -> Style {
    part(TablePart::Cell)
}

pub fn tbody() -> Style {
    part(TablePart::RowGroup)
}

pub fn thead() -> Style {
    part(TablePart::HeaderGroup)
}

pub fn tfoot() -> Style {
    part(TablePart::FooterGroup)
}

pub fn caption() -> Style {
    part(TablePart::Caption)
}

pub fn col() -> Style {
    part(TablePart::Column)
}

pub fn colgroup() -> Style {
    part(TablePart::ColumnGroup)
}

/// `border-spacing: h v`.
pub fn spacing(s: Style, h: i32, v: i32) -> Style {
    Style { border_spacing: BorderSpacing::px(h, v), ..s }
}

pub fn collapse(s: Style) -> Style {
    Style { border_collapse: BorderCollapse::Collapse, ..s }
}

pub fn fixed(s: Style, width: i32) -> Style {
    Style { table_layout: TableLayout::Fixed, width: Size::px(width), ..s }
}

pub fn w(s: Style, px: i32) -> Style {
    Style { width: Size::px(px), ..s }
}

pub fn wp(s: Style, pct: f32) -> Style {
    Style { width: Size::percent(pct), ..s }
}

pub fn h(s: Style, px: i32) -> Style {
    Style { height: Size::px(px), ..s }
}

pub fn colspan(s: Style, n: u32) -> Style {
    Style { col_span: n, ..s }
}

pub fn rowspan(s: Style, n: u32) -> Style {
    Style { row_span: n, ..s }
}

pub fn valign(s: Style, v: VerticalAlign) -> Style {
    let mut s = s;
    s.inline.vertical_align = v;
    s
}

pub fn bw(s: Style, px: i32) -> Style {
    Style { border_width: border(px), ..s }
}

pub fn bstyle(s: Style, st: BorderStyle) -> Style {
    Style { border_style: Some(PhysicalSides::all(st)), ..s }
}

pub fn collapse_v(s: Style) -> Style {
    Style { visibility: Visibility::Collapse, ..s }
}

/// A table being built under the root.
pub struct Tb {
    pub t: T,
    pub table: NodeId,
}

impl Tb {
    pub fn new(style: Style) -> Tb {
        let mut t = T::root();
        let table = t.add(t.root, style);
        Tb { t, table }
    }
    pub fn add(&mut self, parent: NodeId, style: Style) -> NodeId {
        self.t.add(parent, style)
    }
    pub fn row(&mut self, parent: NodeId) -> NodeId {
        self.t.add(parent, row())
    }
    /// A cell holding text of min-content `min`, max-content `max` and line height `h` (its
    /// baseline 4/5 down the line).
    pub fn cell(&mut self, row: NodeId, style: Style, min: i32, max: i32, h: i32) -> NodeId {
        let c = self.t.add(row, style);
        self.t.add_text(c, text(min, max, h));
        c
    }
    /// A cell holding a block of `w` x `h` (negative: auto).
    pub fn block_cell(&mut self, row: NodeId, style: Style, w: i32, h: i32) -> NodeId {
        let c = self.t.add(row, style);
        let st = Style {
            width: if w < 0 { Size::Auto } else { Size::px(w) },
            height: if h < 0 { Size::Auto } else { Size::px(h) },
            ..Style::default()
        };
        self.t.add(c, st);
        c
    }
    /// Rows of cells, each `(min, max, h)`.
    pub fn grid(&mut self, parent: NodeId, rows: &[&[(i32, i32, i32)]]) -> Vec<Vec<NodeId>> {
        let mut out = Vec::new();
        for r in rows {
            let rr = self.row(parent);
            out.push(r.iter().map(|&(a, b, c)| self.cell(rr, cell(), a, b, c)).collect());
        }
        out
    }
    pub fn lay(&mut self) -> Laid {
        fix_up_tables(&mut self.t.tree, self.t.root);
        self.t.layout800()
    }
}

/// The time grows with the count, not as its square: `run(n)` (its seconds) timed at a
/// quarter of `n` and at `n`: four times the work, about four times the time (the square
/// would be 16), whatever else the machine is doing; or quick at `n` anyway.
#[allow(dead_code)]
pub fn grows_linearly(n: usize, mut run: impl FnMut(usize) -> f64) {
    let small = run(n / 4);
    let big = run(n);
    assert!(big < small * 8.0 || big < 1.0, "{} items {small} s, {n} items {big} s", n / 4);
}
