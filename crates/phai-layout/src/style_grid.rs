//! The values of the grid properties (css-grid-1 §7-§8, css-grid-2 §9): track lists with line
//! names and `repeat()`, `subgrid`, named areas, line-based placement and `grid-auto-flow`.
//! Re-exported from `style`.

use std::sync::Arc;

use crate::style::LengthPercentage;

/// `<track-breadth>` (css-grid-2 §7.2.1), and `auto`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrackBreadth {
    Length(LengthPercentage),
    /// `<flex>`: "a non-negative dimension with the unit fr".
    Fr(f32),
    MinContent,
    MaxContent,
    Auto,
}

/// `<track-size>`: a breadth, `minmax(min, max)` or `fit-content(<length-percentage>)`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrackSize {
    Breadth(TrackBreadth),
    MinMax(TrackBreadth, TrackBreadth),
    FitContent(LengthPercentage),
}

impl TrackSize {
    pub const AUTO: TrackSize = TrackSize::Breadth(TrackBreadth::Auto);
    pub const MIN_CONTENT: TrackSize = TrackSize::Breadth(TrackBreadth::MinContent);
    pub const MAX_CONTENT: TrackSize = TrackSize::Breadth(TrackBreadth::MaxContent);

    pub const fn px(px: i32) -> Self {
        TrackSize::Breadth(TrackBreadth::Length(LengthPercentage::px(px)))
    }

    pub const fn fr(fr: f32) -> Self {
        TrackSize::Breadth(TrackBreadth::Fr(fr))
    }

    pub const fn percent(p: f32) -> Self {
        TrackSize::Breadth(TrackBreadth::Length(LengthPercentage::percent(p)))
    }

    pub const fn minmax(min: TrackBreadth, max: TrackBreadth) -> Self {
        TrackSize::MinMax(min, max)
    }

    pub const fn fit_content_px(px: i32) -> Self {
        TrackSize::FitContent(LengthPercentage::px(px))
    }
}

/// The first argument of `repeat()` (css-grid-2 §7.2.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RepeatCount {
    Count(u32),
    AutoFill,
    AutoFit,
}

/// One part of a track listing: line names (`[a b]`), a track size, or `repeat()` of names and
/// track sizes. In a `subgrid` line-name list only names and repeats of names appear.
#[derive(Clone, PartialEq, Debug)]
pub enum TrackComponent {
    Names(Vec<Arc<str>>),
    Track(TrackSize),
    Repeat(RepeatCount, Vec<TrackComponent>),
}

impl TrackComponent {
    /// `[a b ...]`.
    pub fn names(names: &[&str]) -> Self {
        TrackComponent::Names(names.iter().map(|n| Arc::from(*n)).collect())
    }
}

/// `grid-template-columns` / `grid-template-rows` (css-grid-2 §7.2).
#[derive(Clone, PartialEq, Debug, Default)]
pub enum GridTemplate {
    /// "Indicates that no explicit grid tracks are created by this property."
    #[default]
    None,
    Tracks(Arc<Vec<TrackComponent>>),
    /// `subgrid <line-name-list>?` (css-grid-2 §9).
    Subgrid(Arc<Vec<TrackComponent>>),
}

impl GridTemplate {
    pub fn tracks(list: Vec<TrackComponent>) -> Self {
        GridTemplate::Tracks(Arc::new(list))
    }

    /// Plain track sizes with no names.
    pub fn sizes(list: &[TrackSize]) -> Self {
        GridTemplate::Tracks(Arc::new(list.iter().map(|t| TrackComponent::Track(*t)).collect()))
    }

    pub fn subgrid(names: Vec<TrackComponent>) -> Self {
        GridTemplate::Subgrid(Arc::new(names))
    }
}

/// `grid-auto-columns` / `grid-auto-rows` (css-grid-2 §7.6): `None` is the initial `auto`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct AutoTracks(pub Option<Arc<[TrackSize]>>);

impl AutoTracks {
    pub fn new(list: &[TrackSize]) -> Self {
        if list.is_empty() {
            AutoTracks(None)
        } else {
            AutoTracks(Some(Arc::from(list)))
        }
    }

    /// The pattern: `[auto]` for the initial value.
    pub fn list(&self) -> &[TrackSize] {
        match &self.0 {
            Some(l) => l,
            None => &[TrackSize::AUTO],
        }
    }
}

/// A named grid area: lines are numbered from 0 here (line 1 of the grid is 0).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NamedArea {
    pub name: Arc<str>,
    pub row_start: u32,
    pub row_end: u32,
    pub column_start: u32,
    pub column_end: u32,
}

/// `grid-template-areas` (css-grid-2 §7.3), parsed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GridAreas {
    pub rows: u32,
    pub columns: u32,
    pub areas: Vec<NamedArea>,
}

impl GridAreas {
    /// Parse the strings: "All strings must define the same number of cell tokens", and "if a
    /// named grid area spans multiple grid cells, but those cells do not form a single
    /// filled-in rectangle, the declaration is invalid" (`None`). A token of one or more `.` is
    /// a null cell token.
    pub fn parse(rows: &[&str]) -> Option<GridAreas> {
        let grid: Vec<Vec<&str>> = rows.iter().map(|r| r.split_whitespace().collect()).collect();
        if grid.is_empty() {
            return None;
        }
        let columns = grid[0].len();
        if columns == 0 || grid.iter().any(|r| r.len() != columns) {
            return None;
        }
        let mut areas: Vec<NamedArea> = Vec::new();
        let mut index: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        let mut cells = 0usize;
        let mut counts: Vec<usize> = Vec::new();
        for (r, row) in grid.iter().enumerate() {
            for (c, tok) in row.iter().enumerate() {
                if tok.chars().all(|ch| ch == '.') {
                    continue;
                }
                cells += 1;
                let (r, c) = (r as u32, c as u32);
                match index.get(tok) {
                    Some(&i) => {
                        let a = &mut areas[i];
                        a.row_start = a.row_start.min(r);
                        a.row_end = a.row_end.max(r + 1);
                        a.column_start = a.column_start.min(c);
                        a.column_end = a.column_end.max(c + 1);
                        counts[i] += 1;
                    }
                    None => {
                        index.insert(tok, areas.len());
                        areas.push(NamedArea { name: Arc::from(*tok), row_start: r, row_end: r + 1, column_start: c, column_end: c + 1 });
                        counts.push(1);
                    }
                }
            }
        }
        let _ = cells;
        // A rectangle holds exactly (rows x columns) cells of its name.
        for (a, &n) in areas.iter().zip(&counts) {
            if ((a.row_end - a.row_start) * (a.column_end - a.column_start)) as usize != n {
                return None;
            }
        }
        Some(GridAreas { rows: grid.len() as u32, columns: columns as u32, areas })
    }
}

/// `<grid-line>` (css-grid-2 §8.3): a line, a span, a name, or `auto`.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum GridLine {
    #[default]
    Auto,
    /// `<integer> && <custom-ident>?` (the integer is never 0).
    Line(i32, Option<Arc<str>>),
    /// `span && [ <integer [1,∞]> || <custom-ident> ]`.
    Span(u32, Option<Arc<str>>),
    /// `<custom-ident>` alone.
    Ident(Arc<str>),
}

impl GridLine {
    pub fn line(n: i32) -> Self {
        GridLine::Line(n, None)
    }

    pub fn span(n: u32) -> Self {
        GridLine::Span(n.max(1), None)
    }

    pub fn ident(name: &str) -> Self {
        GridLine::Ident(Arc::from(name))
    }

    pub fn named(n: i32, name: &str) -> Self {
        GridLine::Line(n, Some(Arc::from(name)))
    }

    pub fn span_named(n: u32, name: &str) -> Self {
        GridLine::Span(n.max(1), Some(Arc::from(name)))
    }
}

/// `grid-auto-flow` (css-grid-2 §7.7).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct GridAutoFlow {
    /// `column` (else `row`).
    pub column: bool,
    pub dense: bool,
}

/// `fit-tolerance` (css-grid-3 §4.2): how close two placements in a grid lanes container
/// must be to count as tied.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum FitTolerance {
    /// "Resolves to a used value of 1em in grid lanes layout".
    #[default]
    Normal,
    /// A length, its percentage "relative to the grid-axis content box size".
    Length(LengthPercentage),
    /// "an infinite tie threshold": items go strictly in order.
    Infinite,
}
