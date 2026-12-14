//! Helpers for the grid tests (css-grid-2). Numbers in the tests are worked out from the
//! specification's steps (named beside each).
#![allow(dead_code)]

use super::common::*;

pub const AUTO: TrackSize = TrackSize::AUTO;

pub fn grid() -> Style {
    Style { display_inner: DisplayInner::Grid, ..Style::default() }
}

pub fn tp(v: i32) -> TrackSize {
    TrackSize::px(v)
}

pub fn fr(x: f32) -> TrackSize {
    TrackSize::fr(x)
}

/// A grid with these column and row tracks (no rows: `none`).
pub fn g(cols: &[TrackSize], rows: &[TrackSize]) -> Style {
    Style {
        grid_template_columns: GridTemplate::sizes(cols),
        grid_template_rows: if rows.is_empty() { GridTemplate::None } else { GridTemplate::sizes(rows) },
        ..grid()
    }
}

/// A box of `w` x `h` px; a negative number leaves that size `auto`.
pub fn sized(w: i32, h: i32) -> Style {
    Style {
        width: if w < 0 { Size::Auto } else { Size::px(w) },
        height: if h < 0 { Size::Auto } else { Size::px(h) },
        ..Style::default()
    }
}

fn line(v: i32) -> GridLine {
    if v == 0 {
        GridLine::Auto
    } else {
        GridLine::line(v)
    }
}

/// Placed at column lines `cs`/`ce` and row lines `rs`/`re` (0 is `auto`).
pub fn at(s: Style, cs: i32, ce: i32, rs: i32, re: i32) -> Style {
    Style { grid_column_start: line(cs), grid_column_end: line(ce), grid_row_start: line(rs), grid_row_end: line(re), ..s }
}

pub fn col_span(s: Style, n: u32) -> Style {
    Style { grid_column_end: GridLine::span(n), ..s }
}

pub fn row_span(s: Style, n: u32) -> Style {
    Style { grid_row_end: GridLine::span(n), ..s }
}

pub fn gaps(s: Style, col: i32, row: i32) -> Style {
    Style { column_gap: LengthPercentage::px(col), row_gap: LengthPercentage::px(row), ..s }
}

pub fn jc(s: Style, p: ContentPosition) -> Style {
    Style { justify_content: ContentAlignment::new(p), ..s }
}

pub fn ac(s: Style, p: ContentPosition) -> Style {
    Style { align_content: ContentAlignment::new(p), ..s }
}

pub fn js(s: Style, p: SelfPosition) -> Style {
    Style { justify_self: SelfAlignment::new(p), ..s }
}

pub fn als(s: Style, p: SelfPosition) -> Style {
    Style { align_self: SelfAlignment::new(p), ..s }
}

/// A container under the root with children of the given styles.
pub fn build(container: Style, kids: Vec<Style>) -> (T, NodeId, Vec<NodeId>) {
    let mut t = T::root();
    let c = t.add(t.root, container);
    let ids = kids.into_iter().map(|k| t.add(c, k)).collect();
    (t, c, ids)
}

/// `n` children of 10px height under a grid.
pub fn build_n(container: Style, n: usize) -> (T, NodeId, Vec<NodeId>) {
    build(container, (0..n).map(|_| sized(-1, 10)).collect())
}

/// An item holding a text run of the given min-content / max-content widths and height.
pub fn text_item(t: &mut T, parent: NodeId, style: Style, min: i32, max: i32, h: i32) -> NodeId {
    let id = t.add(parent, style);
    t.add_text(id, text(min, max, h));
    id
}

pub fn names(v: &[&str]) -> TrackComponent {
    TrackComponent::names(v)
}

pub fn tr(t: TrackSize) -> TrackComponent {
    TrackComponent::Track(t)
}

pub fn list(v: Vec<TrackComponent>) -> GridTemplate {
    GridTemplate::tracks(v)
}

pub fn repeat(count: RepeatCount, v: Vec<TrackComponent>) -> TrackComponent {
    TrackComponent::Repeat(count, v)
}

pub fn areas(rows: &[&str]) -> Option<std::sync::Arc<GridAreas>> {
    Some(std::sync::Arc::new(GridAreas::parse(rows).expect("valid areas")))
}
