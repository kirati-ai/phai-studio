//! Grid layout (css-grid-1, css-grid-2 with subgrid), written from the specification's text
//! (`css-grid-2/Overview.bs`): §7 the explicit and implicit grid, §8 placement, §8.5 the grid
//! item placement algorithm, §9 subgrids, §10 alignment, §11 the grid layout algorithm. Each
//! step quotes the line of the spec it carries out.
//!
//! How it is laid out: the container resolves its own box in its containing block (as a flex
//! container does, `flex::own_box`). Its in-flow children become grid items, in
//! order-modified document order; placement resolves each item's grid area (§8.5) with an
//! occupancy structure (per track of the auto-flow axis, the occupied spans of the other
//! axis as sorted disjoint intervals), so an item costs O(span x log) per position tried and
//! the cursor never goes back in sparse packing; dense packing restarts after the rows that
//! are already full. The tracks are sized per axis by §11.4-§11.8 (columns, then rows, then
//! the columns again once if a contribution changed), aligned by `justify-content` /
//! `align-content`, and the items laid out in their grid areas and aligned by
//! `justify-self` / `align-self`. Item contributions are computed only for items that span
//! a track whose size depends on them; spanning items are handled in order of span
//! (sorted once), so track sizing is O(n log n) in the items. An item laid out to size the
//! rows is laid out again in its area only when that layout cannot serve: a foreign item
//! whose content does not depend on its block size, stretched to the height it already had,
//! keeps it (`measured_at`), so a grid of thousands of such items asks the host once each.
//!
//! A subgrid (§9) is a grid item whose tracks in a subgridded axis are its parent's: the
//! containers of one grid and its subgrids are kept in one arena (`Grids`); when the parent
//! sizes an axis, the items of a subgrid in that axis take part as its own (with the
//! subgrid's margin, border and padding, and half the difference of the gaps, as extra
//! margin), and the subgrid is laid out with its parent's lines.
//!
//! Absolutely positioned children: their static position is that of the sole item in a grid
//! area that is the content box (§10.2, "With a Grid Container as Parent"); when the grid
//! container is positioned, their containing block is the grid area their placement names,
//! `auto` lines being its padding edges (§10.1).
//!
//! TODO(ล2): fragmentation (§12); `justify-self: baseline` (column baseline alignment: falls
//! back to self-start); the hypothetical items a subgrid contributes for empty edge tracks
//! (§9, "a hypothetical item is contributed ... for each span size"); masonry (grid-lanes).

use std::collections::HashMap;
use std::sync::Arc;

use crate::block::{layout_block_level, layout_overridden, CollapsedMargin, LayoutResult, SizeOverride};
use crate::constraint::{ConstraintSpace, InlineSizing};
use crate::flex::own_box;
use crate::fragment::{ChildFragment, Fragment};
use crate::geom::{Au, Direction, LogicalRect, LogicalSide, LogicalSides, LogicalSize, LogicalVec, PhysicalPoint, PhysicalSize, WritingMode};
use crate::positioned::{finish_box, ContainingBlock, FoundOutOfFlow, OutOfFlow};
use crate::sizing::{clamp, intrinsic_content_sizes, used_aspect_ratio, AxisContext, BoxModel, IntrinsicSizes, LogicalSizing};
use crate::style::{
    AlignSafety, AutoTracks, ContentAlignment, ContentPosition, DisplayInner, FitTolerance, GridAreas, GridLine, GridTemplate, StyleSource,
    Position, RepeatCount, SelfAlignment, SelfPosition, Size, TrackBreadth, TrackComponent, TrackSize,
};
use crate::tree::{BoxTree, NodeId, NodeKind, TextMetrics};

/// The inline axis of the grid (columns) and its block axis (rows).
pub(crate) const COL: usize = 0;
pub(crate) const ROW: usize = 1;

/// "UAs may clamp the possible size of the implicit grid to be within a UA-defined limit
/// (which should accommodate lines in the range [-10000, 10000])" (§6.2 Limiting Large Grids).
const LINE_LIMIT: i32 = 10000;
/// Tracks one `repeat()` may make (the same limit).
const MAX_TRACKS: usize = 10000;
const INF: f64 = f64::INFINITY;
/// "the UA must floor the track size to a UA-specified value to avoid division by zero. It is
/// suggested that this floor be 1px." (§7.2.3.2)
const REPEAT_FLOOR: f64 = Au::PER_PX as f64;

fn f(a: Au) -> f64 {
    a.0 as f64
}

fn au(v: f64) -> Au {
    if v.is_infinite() {
        if v > 0.0 {
            Au::MAX
        } else {
            Au::MIN
        }
    } else {
        Au::from_raw_f64(v)
    }
}

// ---------------------------------------------------------------------------------------
// §7: the explicit grid of one axis.
// ---------------------------------------------------------------------------------------

/// What a parent grid gives a subgrid in one subgridded axis (§9).
#[derive(Clone, Debug, Default)]
struct ParentAxis {
    /// "The number of explicit tracks in the subgrid ... always corresponds to the number of
    /// grid tracks that it spans in its parent grid".
    span: usize,
    /// "the subgridded lines automatically receive the explicitly-assigned line names
    /// specified on the corresponding lines of the parent grid".
    names: Vec<Vec<Arc<str>>>,
    /// The parent's named areas overlapping the subgrid, in its lines (0-based, clamped):
    /// "implicitly-assigned line names are assigned to represent the parent's named grid area
    /// within the subgrid".
    areas: Vec<(Arc<str>, usize, usize)>,
}

/// One axis of a grid container's explicit grid.
#[derive(Clone, Debug, Default)]
struct AxisDef {
    /// The explicit tracks' sizing functions.
    explicit: Vec<TrackSize>,
    /// Explicitly-assigned line names, per explicit line (one more than the tracks).
    names: Vec<Vec<Arc<str>>>,
    /// The tracks made by `repeat(auto-fill | auto-fit, ...)`: first, count, auto-fit.
    auto_repeat: Option<(usize, usize, bool)>,
    /// `grid-auto-rows` / `grid-auto-columns`.
    auto: Vec<TrackSize>,
    /// The explicit tracks sized by `grid-template-*` (the rest of the explicit ones, added by
    /// `grid-template-areas`, take `auto`'s sizes): the tracks after them take `auto`'s pattern
    /// on from where those left it (WPT grid-auto-explicit-rows-001).
    from_template: usize,
    /// Every line name (explicit and implicitly assigned by areas) to its lines, 1-based,
    /// ascending.
    index: HashMap<Arc<str>, Vec<i32>>,
    /// The axis is subgridded: its tracks are the parent's.
    subgrid: bool,
    /// Named areas (from `grid-template-areas`) along this axis, 0-based lines.
    areas: Vec<(Arc<str>, usize, usize)>,
}

/// What `repeat(auto-fill)` needs of the container in that axis (§7.2.3.2): its definite
/// preferred or maximum content size, its definite minimum, and the gap.
#[derive(Clone, Copy, Debug, Default)]
struct Fill {
    size: Option<f64>,
    min: Option<f64>,
    gap: f64,
    /// What percentages of track sizes resolve against.
    base: Option<f64>,
}

fn breadth_definite(b: TrackBreadth, base: Option<f64>) -> Option<f64> {
    match b {
        TrackBreadth::Length(lp) => lp.resolve(base.map(au)).map(f),
        _ => None,
    }
}

/// "each track is treated as its max track sizing function if that is definite or else its
/// min track sizing function if that is definite. If both are definite, floor the max track
/// sizing function by the min track sizing function." (§7.2.3.2)
fn repeat_track_size(t: &TrackSize, base: Option<f64>) -> Option<f64> {
    let (min, max) = match *t {
        TrackSize::Breadth(b) => (breadth_definite(b, base), breadth_definite(b, base)),
        TrackSize::MinMax(a, b) => (breadth_definite(a, base), breadth_definite(b, base)),
        TrackSize::FitContent(_) => (None, None),
    };
    let v = match (max, min) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };
    Some(v.max(REPEAT_FLOOR))
}

fn expand(list: &[TrackComponent], auto_count: usize, tracks: &mut Vec<TrackSize>, names: &mut Vec<Vec<Arc<str>>>, auto: &mut Option<(usize, usize, bool)>) {
    for comp in list {
        match comp {
            TrackComponent::Names(v) => names.last_mut().expect("a line").extend(v.iter().cloned()),
            TrackComponent::Track(t) => {
                if tracks.len() < MAX_TRACKS {
                    tracks.push(*t);
                    names.push(Vec::new());
                }
            }
            TrackComponent::Repeat(count, inner) => {
                let reps = match count {
                    RepeatCount::Count(k) => *k as usize,
                    RepeatCount::AutoFill | RepeatCount::AutoFit => auto_count,
                };
                let start = tracks.len();
                // "repeat(2, [a] 1fr [b]) is equivalent to [a] 1fr [b a] 1fr [b]": the
                // names of adjoining lines merge because both go to the same line here.
                for _ in 0..reps {
                    if tracks.len() >= MAX_TRACKS {
                        break;
                    }
                    expand(inner, 1, tracks, names, &mut None);
                }
                if matches!(count, RepeatCount::AutoFill | RepeatCount::AutoFit) {
                    *auto = Some((start, tracks.len() - start, *count == RepeatCount::AutoFit));
                }
            }
        }
    }
}

impl AxisDef {
    fn build(template: &GridTemplate, auto: &AutoTracks, areas: Option<(&GridAreas, usize)>, fill: Fill, parent: Option<&ParentAxis>) -> AxisDef {
        let mut def = AxisDef { auto: auto.list().to_vec(), ..AxisDef::default() };
        if let Some(p) = parent {
            def.subgrid = true;
            def.explicit = vec![TrackSize::AUTO; p.span];
            def.from_template = p.span;
            def.names = p.names.clone();
            def.names.resize(p.span + 1, Vec::new());
            // "These names are in addition to any line names specified locally on the
            // subgrid." `repeat(auto-fill, ...)` "repeats enough times for the name list to
            // match the subgrid's specified grid span (falling back to 0 if the span is
            // already fulfilled)".
            if let GridTemplate::Subgrid(list) = template {
                let mut groups: Vec<Vec<Arc<str>>> = Vec::new();
                let fixed: usize = list
                    .iter()
                    .map(|c| match c {
                        TrackComponent::Names(_) => 1,
                        TrackComponent::Repeat(RepeatCount::Count(k), inner) => *k as usize * inner.len(),
                        _ => 0,
                    })
                    .sum();
                for c in list.iter() {
                    match c {
                        TrackComponent::Names(v) => groups.push(v.clone()),
                        TrackComponent::Repeat(count, inner) => {
                            let unit: Vec<Vec<Arc<str>>> =
                                inner.iter().filter_map(|c| if let TrackComponent::Names(v) = c { Some(v.clone()) } else { None }).collect();
                            let reps = match count {
                                RepeatCount::Count(k) => *k as usize,
                                _ if unit.is_empty() => 0,
                                _ => (p.span + 1).saturating_sub(fixed) / unit.len(),
                            };
                            for _ in 0..reps.min(MAX_TRACKS) {
                                groups.extend(unit.iter().cloned());
                            }
                        }
                        TrackComponent::Track(_) => {}
                    }
                }
                for (line, g) in groups.into_iter().take(p.span + 1).enumerate() {
                    def.names[line].extend(g);
                }
            }
            def.areas = p.areas.clone();
            // Its own `grid-template-areas` name lines in a subgridded axis too ("implicitly-
            // assigned line names ... from the subgrid's own grid-template-areas", §9), those
            // past its span clamped to it (WPT subgrid/line-names-014).
            if let Some((a, axis)) = areas {
                for x in a.areas.iter() {
                    let (s, e) = if axis == ROW { (x.row_start as usize, x.row_end as usize) } else { (x.column_start as usize, x.column_end as usize) };
                    def.areas.push((x.name.clone(), s.min(p.span), e.min(p.span)));
                }
            }
        } else {
            let mut tracks = Vec::new();
            let mut names = vec![Vec::new()];
            let mut auto_pos = None;
            if let GridTemplate::Tracks(list) = template {
                expand(list, 1, &mut tracks, &mut names, &mut auto_pos);
                if let Some((start, len, _)) = auto_pos {
                    let n = Self::auto_repeat_count(&tracks, start, len, fill);
                    if n != 1 {
                        tracks.clear();
                        names = vec![Vec::new()];
                        auto_pos = None;
                        expand(list, n, &mut tracks, &mut names, &mut auto_pos);
                    }
                }
            }
            def.explicit = tracks;
            def.names = names;
            def.auto_repeat = auto_pos;
            def.from_template = def.explicit.len();
            if let Some((a, axis)) = areas {
                // "Any rows/columns defined by grid-template-areas but not sized by
                // grid-template-rows/columns take their size from the grid-auto-rows/columns
                // properties." (§7.1)
                let count = if axis == ROW { a.rows } else { a.columns } as usize;
                let have = def.explicit.len();
                for i in have..count {
                    let t = def.auto[(i - have) % def.auto.len()];
                    def.explicit.push(t);
                    def.names.push(Vec::new());
                }
                def.areas = a
                    .areas
                    .iter()
                    .map(|x| {
                        if axis == ROW {
                            (x.name.clone(), x.row_start as usize, x.row_end as usize)
                        } else {
                            (x.name.clone(), x.column_start as usize, x.column_end as usize)
                        }
                    })
                    .collect();
            }
        }
        // The index of names: explicit ones, then "Implicitly-Assigned Line Names" (§7.3.2):
        // "for each named grid area foo, four implicitly-assigned line names are created: two
        // named foo-start ... and two named foo-end".
        let mut index: HashMap<Arc<str>, Vec<i32>> = HashMap::new();
        for (i, ns) in def.names.iter().enumerate() {
            for n in ns {
                index.entry(n.clone()).or_default().push(i as i32 + 1);
            }
        }
        for (name, s, e) in &def.areas {
            index.entry(Arc::from(format!("{name}-start"))).or_default().push(*s as i32 + 1);
            index.entry(Arc::from(format!("{name}-end"))).or_default().push(*e as i32 + 1);
        }
        for v in index.values_mut() {
            v.sort_unstable();
            v.dedup();
        }
        def.index = index;
        def
    }

    /// §7.2.3.2: "the number of repetitions is the largest possible positive integer that
    /// does not cause the grid to overflow the content box of its grid container taking 'gap'
    /// into account; if any number of repetitions would overflow, then 1 repetition.
    /// Otherwise, if the grid container has a definite minimum size in the relevant axis, the
    /// number of repetitions is the smallest possible positive integer that fulfills that
    /// minimum requirement. Otherwise, the specified track list repeats only once."
    fn auto_repeat_count(tracks: &[TrackSize], start: usize, len: usize, fill: Fill) -> usize {
        if len == 0 {
            return 1;
        }
        let mut unit = 0.0;
        for t in &tracks[start..start + len] {
            match repeat_track_size(t, fill.base) {
                Some(v) => unit += v,
                // "If neither are definite, the number of repetitions is one."
                None => return 1,
            }
        }
        let others: Vec<&TrackSize> = tracks[..start].iter().chain(&tracks[start + len..]).collect();
        let other_sum: f64 = others.iter().map(|t| repeat_track_size(t, fill.base).unwrap_or(0.0)).sum();
        // total(n) = base + n * per, with every track followed by a gap but the last.
        let base = other_sum + fill.gap * (others.len() as f64 - 1.0);
        let per = unit + fill.gap * len as f64;
        let max_reps = (MAX_TRACKS / len).max(1);
        let n = if let Some(a) = fill.size {
            ((a - base) / per).floor().max(1.0)
        } else if let Some(m) = fill.min {
            ((m - base) / per).ceil().max(1.0)
        } else {
            1.0
        };
        (n as usize).clamp(1, max_reps)
    }

    /// The number of explicit lines.
    fn lines(&self) -> i32 {
        self.explicit.len() as i32 + 1
    }

    fn named(&self, name: &str) -> &[i32] {
        self.index.get(name).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// `<integer> && <custom-ident>?` (§8.3): "Contributes the Nth grid line to the grid
    /// item's placement. If a negative integer is given, it instead counts in reverse,
    /// starting from the end edge of the explicit grid. If a name is given as a
    /// <custom-ident>, only lines with that name are counted. If not enough lines with that
    /// name exist, all implicit grid lines are assumed to have that name".
    fn nth_line(&self, n: i32, name: Option<&str>) -> i32 {
        let e = self.lines();
        match name {
            None => {
                if n > 0 {
                    n
                } else {
                    e + 1 + n
                }
            }
            Some(name) => {
                let lines = self.named(name);
                let k = lines.len() as i32;
                if n > 0 {
                    if n <= k {
                        lines[n as usize - 1]
                    } else {
                        e + (n - k)
                    }
                } else {
                    let m = -n;
                    if m <= k {
                        lines[(k - m) as usize]
                    } else {
                        1 - (m - k)
                    }
                }
            }
        }
    }

    /// A line given as a line (not a span), or `None` for `auto` and spans.
    fn line(&self, g: &GridLine, start: bool) -> Option<i32> {
        match g {
            // "First attempt to match the grid area's edge to a named grid area: if there is a
            // grid line whose line name is <custom-ident>-start (for grid-*-start) /
            // <custom-ident>-end (for grid-*-end), contributes the first such line ...
            // Otherwise, treat this as if the integer 1 had been specified along with the
            // <custom-ident>."
            GridLine::Ident(name) => {
                let key = format!("{name}{}", if start { "-start" } else { "-end" });
                match self.named(&key).first() {
                    Some(&l) => Some(l),
                    None => Some(self.nth_line(1, Some(name))),
                }
            }
            GridLine::Line(n, name) => Some(self.nth_line(*n, name.as_deref())),
            _ => None,
        }
    }

    /// `span N name` searched from line `from`, forward or backward: "If not enough lines
    /// with that name exist, all implicit grid lines on the side of the explicit grid
    /// corresponding to the search direction are assumed to have that name".
    fn span_named(&self, from: i32, n: u32, name: &str, forward: bool) -> i32 {
        let lines = self.named(name);
        let n = n as i32;
        if forward {
            let first = lines.partition_point(|&l| l <= from);
            let k = (lines.len() - first) as i32;
            if k >= n {
                lines[first + n as usize - 1]
            } else {
                from.max(self.lines()) + (n - k)
            }
        } else {
            let c = lines.partition_point(|&l| l < from) as i32;
            if c >= n {
                lines[(c - n) as usize]
            } else {
                from.min(1) - (n - c)
            }
        }
    }

    /// Resolve `grid-*-start` / `grid-*-end` to a definite pair of lines or an automatic
    /// position with a span (§8.3, §8.3.1 "Grid Placement Conflict Handling").
    fn resolve(&self, s: &GridLine, e: &GridLine, default_span: u32) -> Pl {
        let sl = self.line(s, true);
        let el = self.line(e, false);
        let pl = match (sl, el) {
            (Some(a), Some(b)) => {
                // "If the start line is further end-ward than the end line, swap the two
                // lines. If the start line is equal to the end line, remove the end line."
                if a == b {
                    Pl::Def(a, a + default_span as i32)
                } else {
                    Pl::Def(a.min(b), a.max(b))
                }
            }
            (Some(a), None) => match e {
                GridLine::Span(n, None) => Pl::Def(a, a + *n as i32),
                GridLine::Span(n, Some(name)) => Pl::Def(a, self.span_named(a, *n, name, true)),
                _ => Pl::Def(a, a + default_span as i32),
            },
            (None, Some(b)) => match s {
                GridLine::Span(n, None) => Pl::Def(b - *n as i32, b),
                GridLine::Span(n, Some(name)) => Pl::Def(self.span_named(b, *n, name, false), b),
                _ => Pl::Def(b - default_span as i32, b),
            },
            (None, None) => match (s, e) {
                // "If the placement contains two spans, remove the one contributed by the end
                // grid-placement property." "If the placement contains only a span for a
                // named line, replace it with a span of 1."
                (GridLine::Span(n, None), _) => Pl::Auto(*n),
                (GridLine::Span(_, Some(_)), _) => Pl::Auto(1),
                (_, GridLine::Span(n, None)) => Pl::Auto(*n),
                (_, GridLine::Span(_, Some(_))) => Pl::Auto(1),
                _ => Pl::Auto(default_span),
            },
        };
        pl.clamped()
    }
}

/// A placement in one axis: two lines (explicit-grid numbering, 1-based), or automatic with
/// a span.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pl {
    Def(i32, i32),
    Auto(u32),
}

impl Pl {
    /// §6.2: "If the grid area would span outside the limited grid, its span is clamped to the
    /// last line of the limited grid. If the grid area would be placed completely outside the
    /// limited grid, its span must be truncated to 1 and the area repositioned into the last
    /// grid track on that side of the grid."
    fn clamped(self) -> Pl {
        match self {
            Pl::Def(a, b) => {
                let (lo, hi) = (-LINE_LIMIT, LINE_LIMIT);
                if a >= hi {
                    Pl::Def(hi - 1, hi)
                } else if b <= lo {
                    Pl::Def(lo, lo + 1)
                } else {
                    Pl::Def(a.max(lo), b.min(hi))
                }
            }
            Pl::Auto(n) => Pl::Auto(n.clamp(1, (2 * LINE_LIMIT) as u32)),
        }
    }
}

// ---------------------------------------------------------------------------------------
// §8.5: the occupancy of the grid while items are placed.
// ---------------------------------------------------------------------------------------

/// For each track of the auto-flow ("major") axis, the occupied spans of the other axis,
/// sorted and disjoint (adjoining spans merged, so a full row is one span).
#[derive(Default)]
struct Occupancy {
    rows: Vec<Vec<(u32, u32)>>,
}

impl Occupancy {
    fn row(&self, r: usize) -> &[(u32, u32)] {
        self.rows.get(r).map(|v| v.as_slice()).unwrap_or(&[])
    }

    fn occupy(&mut self, major: (usize, usize), minor: (u32, u32)) {
        if self.rows.len() < major.1 {
            self.rows.resize_with(major.1, Vec::new);
        }
        for r in major.0..major.1 {
            let v = &mut self.rows[r];
            // The spans that touch or overlap [s, e) are merged with it.
            let lo = v.partition_point(|&(_, e)| e < minor.0);
            let hi = v.partition_point(|&(s, _)| s <= minor.1);
            let (mut s, mut e) = minor;
            if lo < hi {
                s = s.min(v[lo].0);
                e = e.max(v[hi - 1].1);
            }
            v.splice(lo..hi, std::iter::once((s, e)));
        }
    }

    /// `Ok` when [c, c+span) is free in every row of `major`, else the column past the first
    /// span in the way.
    fn fits(&self, major: (usize, usize), c: u32, span: u32) -> Result<(), u32> {
        let mut next = None::<u32>;
        for r in major.0..major.1 {
            let v = self.row(r);
            let i = v.partition_point(|&(_, e)| e <= c);
            if let Some(&(s, e)) = v.get(i) {
                if s < c + span {
                    next = Some(next.map_or(e, |n: u32| n.max(e)));
                }
            }
        }
        match next {
            None => Ok(()),
            Some(n) => Err(n),
        }
    }

    /// The first column at or after `from` where the item fits in `major`, under `limit`.
    fn first_fit(&self, major: (usize, usize), from: u32, span: u32, limit: Option<u32>) -> Option<u32> {
        let mut c = from;
        loop {
            if let Some(l) = limit {
                if c + span > l {
                    return None;
                }
            }
            match self.fits(major, c, span) {
                Ok(()) => return Some(c),
                Err(n) => c = n,
            }
        }
    }

    fn is_full(&self, r: usize, count: u32) -> bool {
        matches!(self.row(r).first(), Some(&(0, e)) if e >= count)
    }
}

// ---------------------------------------------------------------------------------------
// The grid: its axes, its items and their areas.
// ---------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Item {
    id: NodeId,
    text: Option<TextMetrics>,
    /// The grid area: per axis, the tracks [start, end) of this grid (0-based, implicit
    /// tracks before the explicit grid included).
    area: [(usize, usize); 2],
    /// The subgrid this item is, in the arena.
    child: Option<usize>,
    /// The item's own writing mode is orthogonal to the grid's.
    orth: bool,
    /// In a grid lanes container, an item with an automatic position in the grid axis: its
    /// span there (css-grid-3 §4.4). Its `area` in that axis is known once it is placed.
    lane: Option<u32>,
}

/// One grid container of the arena.
struct Grid {
    id: NodeId,
    wm: WritingMode,
    axes: [AxisDef; 2],
    items: Vec<Item>,
    /// Tracks in each axis, and those before the explicit grid.
    count: [usize; 2],
    off: [usize; 2],
    /// Collapsed tracks (`auto-fit`, §7.2.3.2: "any empty repeated tracks are collapsed").
    collapsed: [Vec<bool>; 2],
    gap: [f64; 2],
    /// The parent grid and this grid's item there.
    parent: Option<(usize, usize)>,
    /// For a subgrid: the parent's axis for each of its own axes, and whether the lines run
    /// the other way.
    map: [usize; 2],
    rev: [bool; 2],
    /// Margin, border and padding at the start and end side of each own axis, in the
    /// orientation of the parent's axis it maps to (start = the parent's start).
    edge: [(f64, f64); 2],
    /// Where each track starts and its size, in this grid's content box, once known.
    lines: [Option<Vec<(f64, f64)>>; 2],
    /// The definite size of the content box in each own axis, if any.
    definite: [Option<f64>; 2],
    /// An own axis whose tracks `ensure_lines` is sizing now: an item measured for them that
    /// asks for them again finds them not known yet (they depend on it), not sized once more
    /// without end (an orthogonal subgrid in a subgrid: WPT column-subgrid-grid-gap-007).
    sizing: [bool; 2],
    /// A grid lanes container (css-grid-3): its grid axis. The other, the stacking axis, has
    /// one track per item, each item's own place there once the lanes are filled.
    lanes: Option<usize>,
}

impl Grid {
    fn track_size(&self, axis: usize, i: usize) -> TrackSize {
        let a = &self.axes[axis];
        let off = self.off[axis];
        if i >= off && i - off < a.explicit.len() {
            return a.explicit[i - off];
        }
        let pat = &a.auto;
        let n = pat.len();
        if i < off {
            // Implicit tracks before the explicit grid repeat the pattern backward: the one
            // next to the explicit grid is the pattern's last.
            let k = off - i;
            pat[(n - (k % n)) % n]
        } else {
            pat[(i - off - a.explicit.len().min(a.from_template)) % n]
        }
    }

    fn is_subgridded(&self, axis: usize) -> bool {
        self.axes[axis].subgrid
    }
}

/// The containers of one grid and its subgrids.
struct Grids<'t, S: StyleSource> {
    tree: &'t BoxTree<S>,
    icb: PhysicalSize,
    g: Vec<Grid>,
}

/// The sizes of a container that `repeat(auto-fill)` and percentages need, per axis.
#[derive(Clone, Copy, Debug, Default)]
struct OwnSizes {
    /// The definite content size (or the definite maximum).
    size: [Option<f64>; 2],
    min: [Option<f64>; 2],
    /// What percentages of gaps and tracks resolve against.
    base: [Option<f64>; 2],
}

/// A style's definite content sizes from its own properties only (for a container whose size
/// is not known yet: in intrinsic sizing, or a subgrid's other axis).
fn style_sizes<S: StyleSource>(style: &S, wm: WritingMode) -> OwnSizes {
    let bm = BoxModel::resolve(style, wm, None);
    let sz = LogicalSizing::from_style(style, wm);
    let bp = [f(bm.border_padding_inline()), f(bm.border_padding_block())];
    let content = |s: Size, axis: usize| -> Option<f64> {
        match s {
            Size::Length(l) => Some(if style.box_sizing() == crate::style::BoxSizing::BorderBox { (f(l) - bp[axis]).max(0.0) } else { f(l) }),
            _ => None,
        }
    };
    let mut o = OwnSizes::default();
    for (axis, (pref, min, max)) in [(sz.inline, sz.min_inline, sz.max_inline), (sz.block, sz.min_block, sz.max_block)].into_iter().enumerate() {
        o.min[axis] = content(min, axis);
        o.size[axis] = content(pref, axis).or(content(max, axis)).map(|v| v.max(o.min[axis].unwrap_or(0.0)));
        o.base[axis] = content(pref, axis);
    }
    o
}

/// Whether `style` makes a subgrid in its own axis.
fn subgrid_axes<S: StyleSource>(style: &S) -> [bool; 2] {
    if style.display_inner() != DisplayInner::Grid {
        return [false, false];
    }
    [
        matches!(style.grid_template_columns(), GridTemplate::Subgrid(_)),
        matches!(style.grid_template_rows(), GridTemplate::Subgrid(_)),
    ]
}

/// A grid lanes container's grid axis (css-grid-3 §2.3): "If grid-template-columns is none and
/// grid-template-rows is not none, the grid container's block axis is the grid axis
/// (establishing rows). Otherwise ... the inline axis".
fn lanes_axis<S: StyleSource>(style: &S) -> Option<usize> {
    if !style.grid_lanes() || style.display_inner() != DisplayInner::Grid {
        return None;
    }
    let rows = matches!(style.grid_template_columns(), GridTemplate::None) && !matches!(style.grid_template_rows(), GridTemplate::None);
    Some(if rows { ROW } else { COL })
}

/// css-grid-3 §6.3: in the stacking axis "content-distribution is applied to the content as a
/// whole ... the alignment subject is the stacking range"; "the distributed alignment values
/// behave as their fallback alignments". The offset of the range in the container.
fn stacking_shift(content: ContentAlignment, container: f64, range: f64, rtl_or_ttb_end: bool) -> f64 {
    let free = container - range;
    if free < 0.0 && content.safety == AlignSafety::Safe {
        return 0.0;
    }
    match content.position {
        ContentPosition::Center | ContentPosition::SpaceAround | ContentPosition::SpaceEvenly => free / 2.0,
        ContentPosition::End | ContentPosition::FlexEnd => free,
        ContentPosition::Right if !rtl_or_ttb_end => free,
        ContentPosition::Left if rtl_or_ttb_end => free,
        _ => 0.0,
    }
}

/// A subgrid's span when its placement gives none: "If it has an automatic grid span, then
/// its used grid span is taken from the number of explicit tracks specified for that axis by
/// its 'grid-template-*' properties, floored at one." (§9)
fn subgrid_default_span(t: &GridTemplate) -> u32 {
    match t {
        GridTemplate::Subgrid(list) => {
            let lines: usize = list
                .iter()
                .map(|c| match c {
                    TrackComponent::Names(_) => 1,
                    TrackComponent::Repeat(RepeatCount::Count(k), inner) => *k as usize * inner.len(),
                    _ => 0,
                })
                .sum();
            (lines.saturating_sub(1)).max(1) as u32
        }
        _ => 1,
    }
}

fn is_out_of_flow<S: StyleSource>(tree: &BoxTree<S>, c: NodeId) -> bool {
    !matches!(tree.kind(c), NodeKind::Text(_)) && tree.style(c).position().is_out_of_flow()
}

impl<'t, S: StyleSource> Grids<'t, S> {
    /// Build grid `id` and its subgrids: the explicit grid and placement (§7, §8).
    fn build(&mut self, id: NodeId, sizes: OwnSizes, sub: [Option<ParentAxis>; 2], parent: Option<(usize, usize)>, map: [usize; 2], rev: [bool; 2]) -> usize {
        let tree = self.tree;
        let style = tree.style(id);
        let wm = style.writing_mode();
        let areas = style.grid_template_areas();
        let gap_lp = [style.column_gap(), style.row_gap()];
        let mut gap = [0.0; 2];
        for axis in 0..2 {
            gap[axis] = f(gap_lp[axis].resolve_or_zero(sizes.base[axis].map(au)).non_negative());
        }
        // A subgrid's `normal` gap is its parent's (§9: "A value of normal indicates that the
        // subgrid has the same size gutters as its parent grid").
        if let Some((pg, _)) = parent {
            let normal = [style.column_gap_normal(), style.row_gap_normal()];
            for axis in 0..2 {
                if sub[axis].is_some() && normal[axis] {
                    gap[axis] = self.g[pg].gap[map[axis]];
                }
            }
        }
        let templates = [style.grid_template_columns(), style.grid_template_rows()];
        let autos = [style.grid_auto_columns(), style.grid_auto_rows()];
        let mut axes: [AxisDef; 2] = Default::default();
        for axis in 0..2 {
            let fill = Fill { size: sizes.size[axis], min: sizes.min[axis], gap: gap[axis], base: sizes.base[axis] };
            let a = areas.as_deref().map(|x| (x, axis));
            axes[axis] = AxisDef::build(&templates[axis], &autos[axis], a, fill, sub[axis].as_ref());
        }
        let gi = self.g.len();
        self.g.push(Grid {
            id,
            wm,
            axes,
            items: Vec::new(),
            count: [0, 0],
            off: [0, 0],
            collapsed: [Vec::new(), Vec::new()],
            gap,
            parent,
            map,
            rev,
            edge: [(0.0, 0.0); 2],
            lines: [None, None],
            definite: sizes.base,
            sizing: [false, false],
            lanes: lanes_axis(style),
        });
        self.place(gi, style.grid_auto_flow().column, style.grid_auto_flow().dense);
        // Subgrids among the items. In a grid lanes container (css-grid-3 §3.2) only the grid
        // axis can be shared, and only by an item placed there (its tracks are known before the
        // lanes fill; an automatic one finds them only as the lanes fill, so it is laid out as a
        // grid of its own); the stacking axis is not subgridded (the subgrid sizes it itself).
        // A grid lanes subgrid is laid out as a container of its own too.
        let lanes = self.g[gi].lanes;
        for i in 0..self.g[gi].items.len() {
            let it = self.g[gi].items[i].clone();
            if it.text.is_some() {
                continue;
            }
            let cs = tree.style(it.id);
            let mut own = subgrid_axes(cs);
            if !own[0] && !own[1] {
                continue;
            }
            let cwm = cs.writing_mode();
            let orth = cwm.is_orthogonal_to(wm);
            if let Some(ga) = lanes {
                if it.lane.is_some() || lanes_axis(cs).is_some() {
                    continue;
                }
                for k in 0..2 {
                    let a = if orth { 1 - k } else { k };
                    if a != ga {
                        own[k] = false;
                    }
                }
                if !own[0] && !own[1] {
                    continue;
                }
            }
            let mut cmap = [COL, ROW];
            let mut crev = [false, false];
            let mut csub: [Option<ParentAxis>; 2] = [None, None];
            for k in 0..2 {
                let a = if orth { 1 - k } else { k };
                cmap[k] = a;
                let own_side = if k == COL { LogicalSide::InlineStart } else { LogicalSide::BlockStart };
                let par_side = if a == COL { LogicalSide::InlineStart } else { LogicalSide::BlockStart };
                crev[k] = cwm.physical_side(own_side) != wm.physical_side(par_side);
                if own[k] {
                    csub[k] = Some(self.parent_axis(gi, a, it.area[a], crev[k]));
                }
            }
            let csizes = style_sizes(cs, cwm);
            let ci = self.build(it.id, csizes, csub, Some((gi, i)), cmap, crev);
            // The subgrid's margin, border and padding at each edge, in the parent's axes.
            let bm = BoxModel::resolve(cs, wm, None);
            let side = |s: LogicalSide| {
                f(bm.margin.get(s).unwrap_or_default() + bm.border.get(s) + bm.padding.get(s))
            };
            for k in 0..2 {
                let a = cmap[k];
                self.g[ci].edge[k] = if a == COL {
                    (side(LogicalSide::InlineStart), side(LogicalSide::InlineEnd))
                } else {
                    (side(LogicalSide::BlockStart), side(LogicalSide::BlockEnd))
                };
            }
            self.g[gi].items[i].child = Some(ci);
        }
        gi
    }

    /// The names and areas grid `gi` gives a subgrid spanning `range` of its axis `a`.
    fn parent_axis(&self, gi: usize, a: usize, range: (usize, usize), rev: bool) -> ParentAxis {
        let g = &self.g[gi];
        let def = &g.axes[a];
        let span = range.1 - range.0;
        let mut names: Vec<Vec<Arc<str>>> = (range.0..=range.1)
            .map(|line| {
                let explicit = line as i64 - g.off[a] as i64;
                if explicit >= 0 && (explicit as usize) < def.names.len() {
                    def.names[explicit as usize].clone()
                } else {
                    Vec::new()
                }
            })
            .collect();
        let mut areas = Vec::new();
        for (name, s, e) in &def.areas {
            let (s, e) = (s + g.off[a], e + g.off[a]);
            // Overlapping areas, clamped to the subgrid's lines.
            if s < range.1 && e > range.0 {
                let ls = s.max(range.0) - range.0;
                let le = e.min(range.1) - range.0;
                areas.push((name.clone(), ls, le));
            }
        }
        if rev {
            names.reverse();
            for x in &mut areas {
                let (s, e) = (x.1, x.2);
                x.1 = span - e;
                x.2 = span - s;
            }
        }
        ParentAxis { span, names, areas }
    }

    /// §8.5 Grid Item Placement Algorithm, for grid `gi`.
    fn place(&mut self, gi: usize, column_flow: bool, dense: bool) {
        let tree = self.tree;
        let id = self.g[gi].id;
        let wm = self.g[gi].wm;
        // "0. Generate anonymous grid items": text runs. "Grid items ... in order-modified
        // document order" (§8.5 note): a stable sort by `order`.
        let mut kids: Vec<(i32, NodeId)> = tree
            .box_children(id)
            .filter(|&c| !is_out_of_flow(tree, c))
            .map(|c| (if matches!(tree.kind(c), NodeKind::Text(_)) { 0 } else { tree.style(c).order() }, c))
            .collect();
        kids.sort_by_key(|k| k.0);
        let n = kids.len();
        let mut pls: Vec<[Pl; 2]> = Vec::with_capacity(n);
        let mut items: Vec<Item> = Vec::with_capacity(n);
        {
            let g = &self.g[gi];
            for &(_, c) in &kids {
                let (text, pl, orth) = match tree.kind(c) {
                    NodeKind::Text(m) => (Some(m), [Pl::Auto(1), Pl::Auto(1)], false),
                    _ => {
                        let st = tree.style(c);
                        let own = subgrid_axes(st);
                        let orth = st.writing_mode().is_orthogonal_to(wm);
                        let templ = [st.grid_template_columns(), st.grid_template_rows()];
                        let mut dspan = [1u32, 1u32];
                        for k in 0..2 {
                            if own[k] {
                                let a = if orth { 1 - k } else { k };
                                dspan[a] = subgrid_default_span(&templ[k]);
                            }
                        }
                        (
                            None,
                            [
                                g.axes[COL].resolve(&st.grid_column_start(), &st.grid_column_end(), dspan[COL]),
                                g.axes[ROW].resolve(&st.grid_row_start(), &st.grid_row_end(), dspan[ROW]),
                            ],
                            orth,
                        )
                    }
                };
                pls.push(pl);
                items.push(Item { id: c, text, area: [(0, 0); 2], child: None, orth, lane: None });
            }
        }
        if let Some(ga) = self.g[gi].lanes {
            self.place_lanes(gi, ga, &pls, items);
            return;
        }
        let (maj, min) = if column_flow { (COL, ROW) } else { (ROW, COL) };
        let explicit = [self.g[gi].axes[COL].explicit.len(), self.g[gi].axes[ROW].explicit.len()];
        // The implicit tracks before the explicit grid: definite positions before line 1.
        let mut off = [0usize; 2];
        for p in &pls {
            for axis in 0..2 {
                if let Pl::Def(a, _) = p[axis] {
                    if a < 1 {
                        off[axis] = off[axis].max((1 - a) as usize);
                    }
                }
            }
        }
        let idx = |line: i32, axis: usize| (line - 1 + off[axis] as i32) as usize;
        let mut occ = Occupancy::default();
        let mut placed = vec![false; n];
        let mut major_count = off[maj] + explicit[maj];
        let mut minor_count = off[min] + explicit[min];
        // "1. Position anything that's not auto-positioned."
        for (i, p) in pls.iter().enumerate() {
            if let (Pl::Def(a, b), Pl::Def(c, d)) = (p[maj], p[min]) {
                let (ma, mb, na, nb) = (idx(a, maj), idx(b, maj), idx(c, min), idx(d, min));
                items[i].area[maj] = (ma, mb);
                items[i].area[min] = (na, nb);
                occ.occupy((ma, mb), (na as u32, nb as u32));
                placed[i] = true;
                major_count = major_count.max(mb);
                minor_count = minor_count.max(nb);
            }
        }
        // "2. Process the items locked to a given row." "sparse: ... the earliest (smallest
        // positive index) line index that ensures this item's grid area will not overlap any
        // occupied grid cells and that is past any grid items previously placed in this row by
        // this step." "dense: ... will not overlap any occupied grid cells."
        let mut row_cursor: HashMap<usize, u32> = HashMap::new();
        for (i, p) in pls.iter().enumerate() {
            if placed[i] {
                continue;
            }
            if let (Pl::Def(a, b), Pl::Auto(span)) = (p[maj], p[min]) {
                let (ma, mb) = (idx(a, maj), idx(b, maj));
                // Line indices count from the implicit grid's start, the implicit tracks before
                // the explicit grid with them (WPT grid-placement-negative-integer-explicit-grid-001).
                let first = 0u32;
                let from = if dense { first } else { row_cursor.get(&ma).copied().unwrap_or(first).max(first) };
                let c = occ.first_fit((ma, mb), from, span, None).expect("no limit");
                items[i].area[maj] = (ma, mb);
                items[i].area[min] = (c as usize, (c + span) as usize);
                occ.occupy((ma, mb), (c, c + span));
                row_cursor.insert(ma, c + span);
                placed[i] = true;
                major_count = major_count.max(mb);
                minor_count = minor_count.max((c + span) as usize);
            }
        }
        // "3. Determine the columns in the implicit grid": the explicit ones, those definite
        // positions need, and "If the largest column span among all the items without a
        // definite column position is larger than the width of the implicit grid, add
        // columns to the end".
        for p in &pls {
            match p[min] {
                Pl::Def(_, b) => minor_count = minor_count.max(idx(b, min)),
                Pl::Auto(span) => minor_count = minor_count.max(span as usize),
            }
        }
        let mc = minor_count as u32;
        // "4. Position the remaining grid items."
        let mut cursor = (0usize, 0u32);
        let mut first_open = 0usize;
        for (i, p) in pls.iter().enumerate() {
            if placed[i] {
                continue;
            }
            let span_m = match p[maj] {
                Pl::Auto(s) => s as usize,
                Pl::Def(..) => unreachable!("placed in step 2"),
            };
            if dense {
                while occ.is_full(first_open, mc) {
                    first_open += 1;
                }
            }
            match p[min] {
                // "If the item has a definite column position"
                Pl::Def(a, b) => {
                    let (na, nb) = (idx(a, min), idx(b, min));
                    let mut r = if dense {
                        // "Set the row position of the cursor to the start-most row line in
                        // the implicit grid."
                        first_open
                    } else {
                        // "Set the column position of the cursor to the grid item's
                        // column-start line. If this is less than the previous column position
                        // of the cursor, increment the row position by 1."
                        if (na as u32) < cursor.1 {
                            cursor.0 + 1
                        } else {
                            cursor.0
                        }
                    };
                    // "Increment the cursor's row position until a value is found where the
                    // grid item does not overlap any occupied grid cells".
                    while occ.fits((r, r + span_m), na as u32, (nb - na) as u32).is_err() {
                        r += 1;
                    }
                    items[i].area[maj] = (r, r + span_m);
                    items[i].area[min] = (na, nb);
                    occ.occupy((r, r + span_m), (na as u32, nb as u32));
                    if !dense {
                        cursor = (r, na as u32);
                    }
                    major_count = major_count.max(r + span_m);
                }
                // "If the item has an automatic grid position in both axes"
                Pl::Auto(span) => {
                    let (mut r, mut c) = if dense { (first_open, 0) } else { cursor };
                    loop {
                        // "Increment the column position of the auto-placement cursor until
                        // either this item's grid area does not overlap any occupied grid
                        // cells, or the cursor's column position, plus the item's column span,
                        // overflow the number of columns in the implicit grid".
                        if let Some(x) = occ.first_fit((r, r + span_m), c, span, Some(mc)) {
                            c = x;
                            break;
                        }
                        // "Otherwise, increment the auto-placement cursor's row position
                        // (creating new rows in the implicit grid as necessary), set its column
                        // position to the start-most column line in the implicit grid, and
                        // return to the previous step."
                        r += 1;
                        c = 0;
                    }
                    items[i].area[maj] = (r, r + span_m);
                    items[i].area[min] = (c as usize, (c + span) as usize);
                    occ.occupy((r, r + span_m), (c, c + span));
                    if !dense {
                        cursor = (r, c + span);
                    }
                    major_count = major_count.max(r + span_m);
                }
            }
        }
        let mut count = [0usize; 2];
        count[maj] = major_count;
        count[min] = minor_count;
        // A subgrid "does not have any implicit grid tracks in the subgridded dimension(s)
        // ... each grid item's grid area is clamped to the subgrid's explicit grid".
        for axis in 0..2 {
            if self.g[gi].axes[axis].subgrid {
                let span = explicit[axis].max(1);
                for it in &mut items {
                    let (s, e) = it.area[axis];
                    let s = s as i64 - off[axis] as i64;
                    let e = e as i64 - off[axis] as i64;
                    let (s, e) = if s >= span as i64 {
                        (span - 1, span)
                    } else if e <= 0 {
                        (0, 1)
                    } else {
                        (s.max(0) as usize, (e as usize).min(span))
                    };
                    it.area[axis] = (s, e);
                }
                off[axis] = 0;
                count[axis] = explicit[axis];
            }
        }
        // auto-fit: "any empty repeated tracks are collapsed. An empty track is one with no
        // in-flow grid items placed into or spanning across it."
        let mut collapsed = [vec![false; count[0]], vec![false; count[1]]];
        for axis in 0..2 {
            if let Some((start, len, true)) = self.g[gi].axes[axis].auto_repeat {
                let mut diff = vec![0i64; count[axis] + 1];
                for it in &items {
                    let (s, e) = it.area[axis];
                    diff[s] += 1;
                    diff[e] -= 1;
                }
                let mut run = 0i64;
                for t in 0..count[axis] {
                    run += diff[t];
                    let rel = t as i64 - off[axis] as i64 - start as i64;
                    if run == 0 && rel >= 0 && (rel as usize) < len {
                        collapsed[axis][t] = true;
                    }
                }
            }
        }
        let g = &mut self.g[gi];
        g.items = items;
        g.count = count;
        g.off = off;
        g.collapsed = collapsed;
    }

    /// Placement in a grid lanes container (css-grid-3 §4.4), the part known before track
    /// sizing: a definite position in the grid axis is used as in grid layout ("If the item has
    /// a definite grid position in the grid axis, use that placement"); an automatic one waits
    /// for the lanes to fill (`fill_lanes`). The stacking axis has one track per item.
    fn place_lanes(&mut self, gi: usize, ga: usize, pls: &[[Pl; 2]], mut items: Vec<Item>) {
        let sa = 1 - ga;
        let explicit = self.g[gi].axes[ga].explicit.len();
        let mut off = [0usize; 2];
        for p in pls {
            if let Pl::Def(a, _) = p[ga] {
                if a < 1 {
                    off[ga] = off[ga].max((1 - a) as usize);
                }
            }
        }
        // "The explicit grid and implicit grid are formed in the same way as for a regular grid
        // container" (§3): the explicit tracks, those definite positions need, and enough for
        // the widest automatic span.
        let mut count = off[ga] + explicit;
        for (k, p) in pls.iter().enumerate() {
            match p[ga] {
                Pl::Def(a, b) => {
                    let (s, e) = ((a - 1 + off[ga] as i32) as usize, (b - 1 + off[ga] as i32) as usize);
                    items[k].area[ga] = (s, e);
                    count = count.max(e);
                }
                Pl::Auto(span) => {
                    items[k].lane = Some(span);
                    items[k].area[ga] = (0, span as usize);
                    count = count.max(span as usize);
                }
            }
            items[k].area[sa] = (k, k + 1);
        }
        let mut cnt = [0usize; 2];
        cnt[ga] = count;
        cnt[sa] = items.len();
        // auto-fit: a track is empty when no item could be placed in it: with an automatic item
        // anywhere, none is (§3.3.1).
        let mut collapsed = [vec![false; cnt[0]], vec![false; cnt[1]]];
        if let Some((start, len, true)) = self.g[gi].axes[ga].auto_repeat {
            if items.iter().all(|it| it.lane.is_none()) {
                let mut diff = vec![0i64; count + 1];
                for it in &items {
                    diff[it.area[ga].0] += 1;
                    diff[it.area[ga].1] -= 1;
                }
                let mut run = 0i64;
                for t in 0..count {
                    run += diff[t];
                    let rel = t as i64 - off[ga] as i64 - start as i64;
                    if run == 0 && rel >= 0 && (rel as usize) < len {
                        collapsed[ga][t] = true;
                    }
                }
            }
        }
        let g = &mut self.g[gi];
        g.items = items;
        g.count = cnt;
        g.off = off;
        g.collapsed = collapsed;
    }
}

// ---------------------------------------------------------------------------------------
// §11: track sizing.
// ---------------------------------------------------------------------------------------

/// A min track sizing function (§11.3 "Track Sizing Terminology").
#[derive(Clone, Copy, PartialEq, Debug)]
enum MinFn {
    Fixed(f64),
    MinContent,
    MaxContent,
    Auto,
}

/// A max track sizing function.
#[derive(Clone, Copy, PartialEq, Debug)]
enum MaxFn {
    Fixed(f64),
    MinContent,
    MaxContent,
    Auto,
    FitContent(f64),
    Fr(f64),
}

#[derive(Clone, Debug)]
struct Track {
    min: MinFn,
    max: MaxFn,
    base: f64,
    limit: f64,
    /// "infinitely growable" (§11.5).
    grow_inf: bool,
    planned: f64,
    touched: bool,
    /// A collapsed track (`auto-fit`): the gutters on either side of it collapse (§7.2.3.2).
    collapsed: bool,
}

impl Track {
    /// "min track sizing function: If the track was sized with a minmax() function, this is
    /// the first argument to that function. If the track was sized with a <flex> value or
    /// fit-content() function, auto. Otherwise, the track's sizing function." "max track
    /// sizing function: If the track was sized with a minmax() function, this is the second
    /// argument to that function. Otherwise, the track's sizing function." A percentage
    /// against an indefinite size behaves as auto (§7.2.1: "If the size of the grid container
    /// depends on the size of its tracks, then the <percentage> must be treated as auto").
    fn new(t: TrackSize, base: Option<f64>) -> Track {
        let minf = |b: TrackBreadth| match b {
            TrackBreadth::Length(lp) => lp.resolve(base.map(au)).map_or(MinFn::Auto, |v| MinFn::Fixed(f(v).max(0.0))),
            TrackBreadth::MinContent => MinFn::MinContent,
            TrackBreadth::MaxContent => MinFn::MaxContent,
            TrackBreadth::Auto | TrackBreadth::Fr(_) => MinFn::Auto,
        };
        let maxf = |b: TrackBreadth| match b {
            TrackBreadth::Length(lp) => lp.resolve(base.map(au)).map_or(MaxFn::Auto, |v| MaxFn::Fixed(f(v).max(0.0))),
            TrackBreadth::MinContent => MaxFn::MinContent,
            TrackBreadth::MaxContent => MaxFn::MaxContent,
            TrackBreadth::Auto => MaxFn::Auto,
            TrackBreadth::Fr(x) => MaxFn::Fr((x as f64).max(0.0)),
        };
        let (min, max) = match t {
            TrackSize::Breadth(b) => (minf(b), maxf(b)),
            TrackSize::MinMax(a, b) => (minf(a), maxf(b)),
            TrackSize::FitContent(lp) => (MinFn::Auto, lp.resolve(base.map(au)).map_or(MaxFn::MaxContent, |v| MaxFn::FitContent(f(v).max(0.0)))),
        };
        Track { min, max, base: 0.0, limit: INF, grow_inf: false, planned: 0.0, touched: false, collapsed: false }
    }

    fn collapsed() -> Track {
        Track { min: MinFn::Fixed(0.0), max: MaxFn::Fixed(0.0), base: 0.0, limit: 0.0, grow_inf: false, planned: 0.0, touched: false, collapsed: true }
    }

    fn min_intrinsic(&self) -> bool {
        matches!(self.min, MinFn::MinContent | MinFn::MaxContent | MinFn::Auto)
    }

    /// "treat auto and fit-content() as max-content, except where specified otherwise".
    fn max_intrinsic(&self) -> bool {
        matches!(self.max, MaxFn::MinContent | MaxFn::MaxContent | MaxFn::Auto | MaxFn::FitContent(_))
    }

    fn max_is_max_content(&self) -> bool {
        matches!(self.max, MaxFn::MaxContent | MaxFn::Auto | MaxFn::FitContent(_))
    }

    fn flex(&self) -> Option<f64> {
        if let MaxFn::Fr(x) = self.max {
            Some(x)
        } else {
            None
        }
    }

    fn fit(&self) -> Option<f64> {
        if let MaxFn::FitContent(x) = self.max {
            Some(x)
        } else {
            None
        }
    }

    fn fixed_max(&self) -> Option<f64> {
        match self.max {
            MaxFn::Fixed(v) | MaxFn::FitContent(v) => Some(v),
            _ => None,
        }
    }
}

/// The available grid space of an axis (§11.3): definite, or the container is sized under a
/// min-content or max-content constraint, or its size is indefinite (an `auto` block size,
/// which "indicate[s] content-based sizing" and is "equivalent to max-content").
#[derive(Clone, Copy, PartialEq, Debug)]
enum Avail {
    Definite(f64),
    MinContent,
    MaxContent,
    Indefinite,
}

/// An item's contributions in the axis being sized, outer (margin box).
#[derive(Clone, Copy, Default, Debug)]
struct Contrib {
    minimum: f64,
    min_content: f64,
    max_content: f64,
}

/// An item as track sizing sees it.
#[derive(Clone, Copy, Debug)]
struct SItem {
    start: usize,
    end: usize,
    c: Contrib,
}

#[derive(Clone, Copy, PartialEq)]
enum Which {
    Base,
    Limit,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Minimum,
    LimitedMin,
    MinContent,
    LimitedMax,
    MaxContent,
}

/// Equal distribution with freezing (§11.5.1 "Distribute space up to limits": "distributing
/// the space equally among these tracks, freezing a track's item-incurred increase as its
/// affected size + item-incurred increase reaches its limit"). `room[i]` is how far track i
/// may grow, `w[i]` its weight (1 for equal shares). Adds to `inc`; returns what is left.
fn water_fill(room: &[f64], w: &[f64], space: f64, inc: &mut [f64]) -> f64 {
    let n = room.len();
    if n == 0 || space <= 0.0 {
        return space;
    }
    let mut order: Vec<usize> = (0..n).filter(|&i| w[i] > 0.0).collect();
    // Tracks freeze in the order of room per weight.
    order.sort_by(|&a, &b| (room[a] / w[a]).partial_cmp(&(room[b] / w[b])).unwrap_or(std::cmp::Ordering::Equal));
    let mut left = space;
    let mut wsum: f64 = order.iter().map(|&i| w[i]).sum();
    let mut k = 0;
    while k < order.len() && left > 1e-9 {
        let i = order[k];
        let x = left / wsum;
        if room[i] / w[i] <= x {
            let r = room[i].max(0.0);
            inc[i] += r;
            left -= r;
            wsum -= w[i];
            k += 1;
        } else {
            for &j in &order[k..] {
                inc[j] += x * w[j];
            }
            return 0.0;
        }
    }
    left
}

struct Sizer<'a> {
    tracks: &'a mut [Track],
    gap: f64,
    avail: Avail,
}

impl Sizer<'_> {
    /// The gutters between the open tracks of `range`: a collapsed track's collapse with it.
    fn gaps_in(&self, range: std::ops::Range<usize>) -> f64 {
        let open = self.tracks[range].iter().filter(|t| !t.collapsed).count();
        self.gap * (open.saturating_sub(1)) as f64
    }


    /// §11.4 Initialize Track Sizes.
    fn init(&mut self) {
        for t in self.tracks.iter_mut() {
            // "A fixed sizing function: Resolve to an absolute length and use that size as the
            // track's initial base size." "An intrinsic sizing function: Use an initial base
            // size of zero."
            t.base = if let MinFn::Fixed(v) = t.min { v } else { 0.0 };
            // "A fixed sizing function: ... initial growth limit." "An intrinsic sizing
            // function / A flexible sizing function: Use an initial growth limit of infinity."
            t.limit = if let MaxFn::Fixed(v) = t.max { v } else { INF };
            // "In all cases, if the growth limit is less than the base size, increase the
            // growth limit to match the base size."
            if t.limit < t.base {
                t.limit = t.base;
            }
        }
    }

    fn crosses_flex(&self, it: &SItem) -> bool {
        self.tracks[it.start..it.end].iter().any(|t| t.flex().is_some())
    }

    /// "The limited min-/max-content contribution of an item is ... its min-/max-content
    /// contribution (accordingly), limited by the max track sizing function (which could be
    /// the argument to a fit-content() track sizing function) if that is fixed ... and
    /// ultimately floored by its minimum contribution." "the upper limit ... is the sum of the
    /// fixed max track sizing functions of any tracks it spans, and is applied if it only
    /// spans such tracks."
    fn limited(&self, it: &SItem, v: f64) -> f64 {
        let mut sum = self.gaps_in(it.start..it.end);
        for t in &self.tracks[it.start..it.end] {
            match t.fixed_max() {
                Some(m) => sum += m,
                None => return v.max(it.c.minimum),
            }
        }
        v.min(sum).max(it.c.minimum)
    }

    fn contribution(&self, it: &SItem, kind: Kind) -> f64 {
        match kind {
            Kind::Minimum => it.c.minimum,
            Kind::LimitedMin => self.limited(it, it.c.min_content),
            Kind::MinContent => it.c.min_content,
            Kind::LimitedMax => self.limited(it, it.c.max_content),
            Kind::MaxContent => it.c.max_content,
        }
    }

    /// §11.5.1 Distributing Extra Space Across Spanned Tracks.
    fn distribute(&mut self, items: &[SItem], affected: &dyn Fn(&Track) -> bool, which: Which, kind: Kind, flex_mode: bool) {
        for t in self.tracks.iter_mut() {
            t.planned = 0.0;
            t.touched = false;
        }
        let size = |t: &Track| match which {
            Which::Base => t.base,
            // "(For infinite growth limits, substitute the track's base size.)"
            Which::Limit => {
                if t.limit.is_infinite() {
                    t.base
                } else {
                    t.limit
                }
            }
        };
        let limit = |t: &Track| match which {
            // "For base sizes, the limit is its growth limit, capped by its fit-content()
            // argument if any."
            Which::Base => t.fit().map_or(t.limit, |a| t.limit.min(a)),
            // "For growth limits, the limit is the growth limit if the growth limit is finite
            // and the track is not infinitely growable, otherwise its fit-content() argument
            // if it has a fit-content() track sizing function, and infinity otherwise."
            Which::Limit => {
                if t.limit.is_finite() && !t.grow_inf {
                    t.limit
                } else {
                    t.fit().unwrap_or(INF)
                }
            }
        };
        let mut inc: Vec<f64> = Vec::new();
        let mut room: Vec<f64> = Vec::new();
        let mut w: Vec<f64> = Vec::new();
        for it in items {
            let span = it.start..it.end;
            let aff: Vec<usize> = span.clone().filter(|&i| affected(&self.tracks[i])).collect();
            if aff.is_empty() {
                continue;
            }
            for &i in &aff {
                self.tracks[i].touched = true;
            }
            // "Subtract the affected size of every spanned track (not just the affected
            // tracks) from the item's size contribution, flooring it at zero."
            let sum: f64 = span.clone().map(|i| size(&self.tracks[i])).sum::<f64>() + self.gaps_in(it.start..it.end);
            let mut space = (self.contribution(it, kind) - sum).max(0.0);
            if space <= 0.0 {
                continue;
            }
            inc.clear();
            inc.resize(aff.len(), 0.0);
            room.clear();
            w.clear();
            for &i in &aff {
                let t = &self.tracks[i];
                room.push((limit(t) - size(t)).max(0.0));
            }
            if flex_mode {
                // "distributing space to such tracks according to the ratios of their flexible
                // sizing functions rather than distributing space equally; and if the sum is
                // less than one, distributing that proportion of space according to the ratios
                // of their flexible sizing functions and the rest equally".
                let fsum: f64 = aff.iter().map(|&i| self.tracks[i].flex().unwrap_or(0.0)).sum();
                let k = aff.len() as f64;
                for &i in &aff {
                    let fx = self.tracks[i].flex().unwrap_or(0.0);
                    w.push(if fsum >= 1.0 { fx / fsum } else { fx + (1.0 - fsum) / k });
                }
            } else {
                w.resize(aff.len(), 1.0);
            }
            // "Distribute space up to limits".
            space = water_fill(&room, &w, space, &mut inc);
            // "Distribute space to non-affected tracks: If extra space remains at this point,
            // and the item spans both affected tracks and non-affected tracks, distribute
            // space as for the previous step, but into the non-affected tracks instead." Those
            // increases are not applied (only affected tracks take planned increases): the
            // space they take is not put beyond the affected tracks' limits (WPT
            // grid-gutters-and-flex-content-001: a min-content column stays 0 beside a
            // minmax(20px, min-content) one). Browsers skip it for max-content contributions,
            // which go beyond the limits (grid-minmax-spanning-items-columns-001:
            // minmax(min-content, 50px) minmax(max-content, 140px) under max-content 170 are
            // 50 + 145).
            if space > 0.0 && aff.len() < it.end - it.start && !matches!(kind, Kind::LimitedMax | Kind::MaxContent) {
                let others: Vec<usize> = span.clone().filter(|i| !aff.contains(i)).collect();
                let oroom: Vec<f64> = others.iter().map(|&i| (limit(&self.tracks[i]) - size(&self.tracks[i])).max(0.0)).collect();
                let mut oinc = vec![0.0; others.len()];
                space = water_fill(&oroom, &vec![1.0; others.len()], space, &mut oinc);
            }
            // "Distribute space beyond limits: If extra space remains at this point, unfreeze
            // and continue to distribute space to the item-incurred increase of ... when
            // accommodating minimum contributions or accommodating min-content contributions
            // into base sizes: any affected track that happens to also have an intrinsic max
            // track sizing function; if there are no such tracks, then all affected tracks.
            // when accommodating max-content contributions into base sizes: any affected track
            // that happens to also have a max-content max track sizing function; if there are
            // no such tracks, then all affected tracks. when accommodating any contribution
            // into growth limits: any affected track that has an intrinsic max track sizing
            // function." A fit-content() track counts "until the track reaches the limit
            // specified as the fit-content() argument".
            if space > 0.0 {
                let max_content = matches!(kind, Kind::LimitedMax | Kind::MaxContent);
                let qualifies = |t: &Track| match which {
                    Which::Base if max_content => t.max_is_max_content(),
                    _ => t.max_intrinsic(),
                };
                let mut sel: Vec<usize> = Vec::new();
                let mut sroom: Vec<f64> = Vec::new();
                for (k, &i) in aff.iter().enumerate() {
                    let t = &self.tracks[i];
                    if qualifies(t) {
                        sel.push(k);
                        sroom.push(match t.fit() {
                            Some(a) => (a - size(t) - inc[k]).max(0.0),
                            None => INF,
                        });
                    }
                }
                if !sel.is_empty() {
                    let mut sinc = vec![0.0; sel.len()];
                    let sw: Vec<f64> = sel.iter().map(|&k| w[k]).collect();
                    space = water_fill(&sroom, &sw, space, &mut sinc);
                    for (j, &k) in sel.iter().enumerate() {
                        inc[k] += sinc[j];
                    }
                }
                if space > 0.0 && (which == Which::Base) {
                    // No track qualifies (or all reached their fit-content() argument): "then
                    // all affected tracks".
                    let all: Vec<f64> = vec![INF; aff.len()];
                    space = water_fill(&all, &w, space, &mut inc);
                }
                let _ = space;
            }
            // "For each affected track, if the track's item-incurred increase is larger than
            // the track's planned increase set the track's planned increase to that value."
            for (k, &i) in aff.iter().enumerate() {
                let t = &mut self.tracks[i];
                t.planned = t.planned.max(inc[k]);
            }
        }
        // "Update the tracks' affected sizes by adding in the planned increase ... (If the
        // affected size is an infinite growth limit, set it to the track's base size plus the
        // planned increase.)"
        for t in self.tracks.iter_mut() {
            if !t.touched {
                continue;
            }
            match which {
                Which::Base => t.base += t.planned,
                Which::Limit => {
                    if t.limit.is_infinite() {
                        t.limit = t.base + t.planned;
                    } else {
                        t.limit += t.planned;
                    }
                }
            }
        }
    }

    /// §11.5 Resolve Intrinsic Track Sizes, for one group of items (all of one span, or all
    /// those crossing flexible tracks).
    fn resolve_group(&mut self, items: &[SItem], flex_mode: bool) {
        let constrained = matches!(self.avail, Avail::MinContent | Avail::MaxContent);
        let fl = move |t: &Track| !flex_mode || t.flex().is_some();
        // "For intrinsic minimums: First distribute extra space to base sizes of tracks with
        // an intrinsic min track sizing function, to accommodate these items' minimum
        // contributions. If the grid container is being sized under a min- or max-content
        // constraint, use the items' limited min-content contributions in place of their
        // minimum contributions here."
        let kind = if constrained { Kind::LimitedMin } else { Kind::Minimum };
        self.distribute(items, &|t: &Track| fl(t) && t.min_intrinsic(), Which::Base, kind, flex_mode);
        // "For content-based minimums: Next continue to distribute extra space to the base
        // sizes of tracks with a min track sizing function of min-content or max-content, to
        // accommodate these items' min-content contributions."
        self.distribute(items, &|t: &Track| fl(t) && matches!(t.min, MinFn::MinContent | MinFn::MaxContent), Which::Base, Kind::MinContent, flex_mode);
        // "For max-content minimums: Next, if the grid container is being sized under a
        // max-content constraint, continue to distribute extra space to the base sizes of
        // tracks with a min track sizing function of auto or max-content, to accommodate these
        // items' limited max-content contributions."
        // Only for spanning items: a single-span item in an `auto` minimum gives the track its
        // limited min-content contribution even under a max-content constraint ("For auto
        // minimums", §11.5 step 2), so its max-content does not fill the track's base first
        // (WPT grid-intrinsic-width-minmax-tracks-001: columns auto auto under max-content, an
        // item over both and one in the second: 30 + 80, not 0 + 80).
        let spanning = flex_mode || items.iter().any(|it| it.end - it.start > 1);
        if self.avail == Avail::MaxContent && spanning {
            self.distribute(items, &|t: &Track| fl(t) && matches!(t.min, MinFn::Auto | MinFn::MaxContent), Which::Base, Kind::LimitedMax, flex_mode);
        }
        // "In all cases, continue to distribute extra space to the base sizes of tracks with a
        // min track sizing function of max-content, to accommodate these items' max-content
        // contributions."
        self.distribute(items, &|t: &Track| fl(t) && t.min == MinFn::MaxContent, Which::Base, Kind::MaxContent, flex_mode);
        // "If at this point any track's growth limit is now less than its base size, increase
        // its growth limit to match its base size."
        for t in self.tracks.iter_mut() {
            if t.limit < t.base {
                t.limit = t.base;
            }
        }
        if flex_mode {
            // Flexible tracks have no intrinsic max track sizing function: the growth-limit
            // steps affect none of them.
            return;
        }
        // "For intrinsic maximums: Next distribute extra space to the growth limits of tracks
        // with intrinsic max track sizing function, to accommodate these items' min-content
        // contributions. Mark any tracks whose growth limit changed from infinite to finite in
        // this step as infinitely growable for the next step."
        let was_inf: Vec<bool> = self.tracks.iter().map(|t| t.limit.is_infinite()).collect();
        self.distribute(items, &|t: &Track| t.max_intrinsic(), Which::Limit, Kind::MinContent, false);
        for (t, w) in self.tracks.iter_mut().zip(&was_inf) {
            t.grow_inf = *w && t.limit.is_finite();
        }
        // "For max-content maximums: Lastly continue to distribute extra space to the growth
        // limits of tracks with a max track sizing function of max-content, to accommodate
        // these items' max-content contributions."
        self.distribute(items, &|t: &Track| t.max_is_max_content(), Which::Limit, Kind::MaxContent, false);
        for t in self.tracks.iter_mut() {
            t.grow_inf = false;
        }
    }

    /// §11.5: items with a span of 1 first, then "Repeat incrementally for items with greater
    /// spans until all items have been considered", then "all items that do span a track with
    /// a flexible sizing function".
    fn resolve_intrinsic(&mut self, items: &[SItem]) {
        let mut plain: Vec<SItem> = Vec::new();
        let mut flexed: Vec<SItem> = Vec::new();
        for it in items {
            if self.crosses_flex(it) {
                flexed.push(*it);
            } else {
                plain.push(*it);
            }
        }
        plain.sort_by_key(|it| it.end - it.start);
        let mut k = 0;
        while k < plain.len() {
            let span = plain[k].end - plain[k].start;
            let mut e = k;
            while e < plain.len() && plain[e].end - plain[e].start == span {
                e += 1;
            }
            self.resolve_group(&plain[k..e], false);
            k = e;
        }
        if !flexed.is_empty() {
            self.resolve_group(&flexed, true);
        }
        // "If any track still has an infinite growth limit (because, for example, it had no
        // items placed in it or it is a flexible track), set its growth limit to its base
        // size."
        for t in self.tracks.iter_mut() {
            if t.limit.is_infinite() {
                t.limit = t.base;
            }
        }
    }

    fn sum_base(&self) -> f64 {
        let n = self.tracks.len();
        self.tracks.iter().map(|t| t.base).sum::<f64>() + self.gaps_in(0..n)
    }

    /// §11.6 Maximize Tracks: "If the free space is positive, distribute it equally to the
    /// base sizes of all tracks, freezing tracks as they reach their growth limits".
    fn maximize(&mut self, max_inner: f64) {
        let saved: Vec<f64> = self.tracks.iter().map(|t| t.base).collect();
        let free = match self.avail {
            Avail::Definite(a) => (a - self.sum_base()).max(0.0),
            // "if sizing the grid container under a max-content constraint, the free space is
            // infinite; if sizing under a min-content constraint, the free space is zero."
            Avail::MaxContent | Avail::Indefinite => INF,
            Avail::MinContent => 0.0,
        };
        self.grow_bases(free);
        // "If this would cause the grid to be larger than the grid container's inner size as
        // limited by its max-width/height, then redo this step, treating the available grid
        // space as equal to the grid container's inner size when it's sized to its
        // max-width/height."
        if !matches!(self.avail, Avail::Definite(_)) && max_inner.is_finite() && self.sum_base() > max_inner + 0.5 {
            for (t, b) in self.tracks.iter_mut().zip(saved) {
                t.base = b;
            }
            let free = (max_inner - self.sum_base()).max(0.0);
            self.grow_bases(free);
        }
    }

    fn grow_bases(&mut self, free: f64) {
        if free <= 0.0 {
            return;
        }
        if free.is_infinite() {
            for t in self.tracks.iter_mut() {
                t.base = t.limit;
            }
            return;
        }
        let room: Vec<f64> = self.tracks.iter().map(|t| (t.limit - t.base).max(0.0)).collect();
        let mut inc = vec![0.0; room.len()];
        water_fill(&room, &vec![1.0; room.len()], free, &mut inc);
        for (t, i) in self.tracks.iter_mut().zip(inc) {
            t.base += i;
        }
    }

    /// §11.7.1 Find the Size of an fr, over the tracks `range` and a space to fill.
    fn find_fr(&self, range: std::ops::Range<usize>, space: f64) -> f64 {
        // "Let leftover space be the space to fill minus the base sizes of the non-flexible
        // grid tracks." (Gutters are fixed-size tracks.)
        let mut leftover = space - self.gaps_in(range.clone());
        let mut flex: Vec<(f64, f64)> = Vec::new();
        for t in &self.tracks[range] {
            match t.flex() {
                Some(x) => flex.push((x, t.base)),
                None => leftover -= t.base,
            }
        }
        // "Let flex factor sum be the sum of the flex factors of the flexible tracks. If this
        // value is less than 1, set it to 1 instead." "If the product of the hypothetical fr
        // size and a flexible track's flex factor is less than the track's base size, restart
        // this algorithm treating all such tracks as inflexible." Tracks become inflexible in
        // the order of base / factor, largest first, so one sorted pass does it.
        flex.sort_by(|a, b| (b.1 / b.0.max(f64::MIN_POSITIVE)).partial_cmp(&(a.1 / a.0.max(f64::MIN_POSITIVE))).unwrap_or(std::cmp::Ordering::Equal));
        let mut sum: f64 = flex.iter().map(|x| x.0).sum();
        let mut k = 0;
        loop {
            let hyp = leftover / sum.max(1.0);
            match flex.get(k) {
                Some(&(x, base)) if x * hyp < base => {
                    leftover -= base;
                    sum -= x;
                    k += 1;
                }
                _ => return hyp.max(0.0),
            }
        }
    }

    /// §11.7 Expand Flexible Tracks.
    fn expand_flexible(&mut self, items: &[SItem], min_inner: f64, max_inner: f64) {
        if !self.tracks.iter().any(|t| t.flex().is_some()) {
            return;
        }
        let n = self.tracks.len();
        let fr = match self.avail {
            // "If the free space is zero or if sizing the grid container under a min-content
            // constraint: The used flex fraction is zero."
            Avail::MinContent => 0.0,
            Avail::Definite(a) => {
                if a - self.sum_base() <= 0.0 {
                    0.0
                } else {
                    // "Otherwise, if the free space is a definite length: The used flex
                    // fraction is the result of finding the size of an fr using all of the grid
                    // tracks and a space to fill of the available grid space."
                    self.find_fr(0..n, a)
                }
            }
            Avail::MaxContent | Avail::Indefinite => {
                // "the maximum of: For each flexible track, if the flexible track's flex
                // factor is greater than one, the result of dividing the track's base size by
                // its flex factor; otherwise, the track's base size. For each grid item that
                // crosses a flexible track, the result of finding the size of an fr using all
                // the grid tracks that the item crosses and a space to fill of the item's
                // max-content contribution."
                let mut fr: f64 = 0.0;
                for t in self.tracks.iter() {
                    if let Some(x) = t.flex() {
                        fr = fr.max(if x > 1.0 { t.base / x } else { t.base });
                    }
                }
                for it in items {
                    if self.crosses_flex(it) {
                        fr = fr.max(self.find_fr(it.start..it.end, it.c.max_content));
                    }
                }
                // "If using this flex fraction would cause the grid to be smaller than the grid
                // container's min-width/height (or larger than the grid container's
                // max-width/height), then redo this step, treating the free space as definite
                // and the available grid space as equal to the grid container's inner size
                // when it's sized to its min-width/height (max-width/height)."
                let total = self.total_with(fr);
                if total < min_inner - 0.5 {
                    self.find_fr(0..n, min_inner)
                } else if max_inner.is_finite() && total > max_inner + 0.5 {
                    self.find_fr(0..n, max_inner)
                } else {
                    fr
                }
            }
        };
        // "For each flexible track, if the product of the used flex fraction and the track's
        // flex factor is greater than the track's base size, set its base size to that
        // product."
        for t in self.tracks.iter_mut() {
            if let Some(x) = t.flex() {
                if fr * x > t.base {
                    t.base = fr * x;
                }
            }
        }
    }

    fn total_with(&self, fr: f64) -> f64 {
        let n = self.tracks.len();
        self.tracks.iter().map(|t| t.flex().map_or(t.base, |x| t.base.max(fr * x))).sum::<f64>() + self.gaps_in(0..n)
    }

    /// §11.8 Stretch auto Tracks: "When the content-distribution property of the grid
    /// container is normal or stretch in this axis, this step expands tracks that have an
    /// auto max track sizing function by dividing any remaining positive, definite free
    /// space equally amongst them. If the free space is indefinite, but the grid container
    /// has a definite min-width/height, use that size to calculate the free space".
    fn stretch_auto(&mut self, min_inner: f64) {
        let avail = match self.avail {
            Avail::Definite(a) => a,
            _ if min_inner > 0.0 => min_inner,
            _ => return,
        };
        let free = avail - self.sum_base();
        let autos = self.tracks.iter().filter(|t| t.max == MaxFn::Auto).count();
        if free <= 0.0 || autos == 0 {
            return;
        }
        let each = free / autos as f64;
        for t in self.tracks.iter_mut() {
            if t.max == MaxFn::Auto {
                t.base += each;
            }
        }
    }

    /// The whole track sizing algorithm (§11.4-§11.8); returns the base sizes.
    fn run(&mut self, items: &[SItem], min_inner: f64, max_inner: f64, redo_max: f64, stretch: bool) -> Vec<f64> {
        self.init();
        self.resolve_intrinsic(items);
        self.maximize(redo_max);
        self.expand_flexible(items, min_inner, max_inner);
        if stretch {
            self.stretch_auto(min_inner);
        }
        self.tracks.iter().map(|t| t.base).collect()
    }
}

// ---------------------------------------------------------------------------------------
// Items as track sizing sees them: contributions, gathered through subgrids.
// ---------------------------------------------------------------------------------------

/// An item of grid `g` (in the arena) taking part in the sizing of another grid's axis.
#[derive(Clone, Copy, Debug)]
struct Flat {
    g: usize,
    i: usize,
    /// Its own axis in grid `g` that maps to the axis being sized.
    k: usize,
    start: usize,
    end: usize,
    /// Extra margin at the start and end (§9: subgrid margin/border/padding at its edges,
    /// half the difference of gaps inside).
    ex: (f64, f64),
    /// A hypothetical empty item at a subgrid's edge track where none of its items is: it
    /// carries only the extra margin (`i` then names nothing).
    empty: bool,
}

impl<'t, S: StyleSource> Grids<'t, S> {
    /// The items that size axis `a` of grid `gi`: its own, and those of its subgrids in that
    /// axis (recursively), "treated as direct children of the grid container".
    fn gather(&self, gi: usize, a: usize) -> Vec<Flat> {
        let mut out = Vec::new();
        self.gather_into(gi, a, gi, 0, false, self.g[gi].count[a], (0.0, 0.0), (0.0, 0.0), &mut out);
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn gather_into(&self, root: usize, a: usize, g: usize, offset: usize, rev: bool, n: usize, edge_ex: (f64, f64), inner_ex: (f64, f64), out: &mut Vec<Flat>) {
        let grid = &self.g[g];
        // The own axis of `g` that maps to the root's axis `a`.
        let k = self.own_axis(root, a, g);
        for (i, it) in grid.items.iter().enumerate() {
            let (s, e) = it.area[k];
            let (ms, me) = if rev { (n - e, n - s) } else { (s, e) };
            // "the sum of the subgrid's margin, padding, scrollbar gutter, and border at each
            // edge are applied as an extra layer of (potentially negative) margin to the items
            // at those edges"; "half the size of the difference between the subgrid's gutters
            // and its parent grid's gutters is applied as an extra layer of (potentially
            // negative) margin to the items not at those edges".
            let ex_s = if g == root { 0.0 } else if ms == 0 { edge_ex.0 } else { inner_ex.0 };
            let ex_e = if g == root { 0.0 } else if me == n { edge_ex.1 } else { inner_ex.1 };
            if let Some(c) = it.child {
                let ck = self.own_axis(root, a, c);
                if self.g[c].is_subgridded(ck) {
                    // The subgrid "acts as if it was completely empty for track sizing
                    // purposes in the subgridded dimension"; its items take part.
                    let cg = &self.g[c];
                    let crev = rev ^ cg.rev[ck];
                    let (es, ee) = cg.edge[ck];
                    let half = (cg.gap[ck] - grid.gap[k]) / 2.0;
                    let c_edge = (es + ex_s, ee + ex_e);
                    let c_inner = (half + if g == root { 0.0 } else { inner_ex.0 }, half + if g == root { 0.0 } else { inner_ex.1 });
                    let from = out.len();
                    self.gather_into(root, a, c, offset + ms, crev, me - ms, c_edge, c_inner, out);
                    // "If a subgrid has no items in its first or last track, it still carries
                    // its margin, border and padding there" (as a hypothetical empty item in
                    // that track; WPT subgrid-no-items-on-edges-001), through every level.
                    let (lo, hi) = (offset + ms, offset + me);
                    if hi > lo {
                        let at_start = out[from..].iter().any(|f| f.start == lo);
                        let at_end = out[from..].iter().any(|f| f.end == hi);
                        let blank = |start: usize, end: usize, ex: (f64, f64)| Flat { g: c, i: usize::MAX, k: ck, start, end, ex, empty: true };
                        match (at_start, at_end) {
                            (false, false) if hi - lo == 1 => out.push(blank(lo, hi, c_edge)),
                            _ => {
                                if !at_start {
                                    out.push(blank(lo, lo + 1, (c_edge.0, 0.0)));
                                }
                                if !at_end {
                                    out.push(blank(hi - 1, hi, (0.0, c_edge.1)));
                                }
                            }
                        }
                    }
                    continue;
                }
            }
            out.push(Flat { g, i, k, start: offset + ms, end: offset + me, ex: (ex_s, ex_e), empty: false });
        }
    }

    /// The own axis of grid `g` (a subgrid of `root`, or `root`) that maps to `root`'s axis
    /// `a`.
    fn own_axis(&self, root: usize, a: usize, g: usize) -> usize {
        let mut chain = Vec::new();
        let mut x = g;
        while x != root {
            chain.push(x);
            x = self.g[x].parent.expect("a subgrid of root").0;
        }
        let mut axis = a;
        for &c in chain.iter().rev() {
            let m = self.g[c].map;
            axis = if m[COL] == axis { COL } else { ROW };
        }
        axis
    }

    /// Where the tracks of grid `g`'s own axis `k` are, in its content box: its own once
    /// sized, or, subgridded, from its parent's.
    fn ensure_lines(&mut self, g: usize, k: usize) -> Option<Vec<(f64, f64)>> {
        if let Some(l) = &self.g[g].lines[k] {
            return Some(l.clone());
        }
        let (pg, pi) = self.g[g].parent?;
        let a = self.g[g].map[k];
        let plines = self.ensure_lines(pg, a)?;
        let item = self.g[pg].items[pi].clone();
        let (s, e) = item.area[a];
        let area_start = plines[s].0;
        let area_end = plines[e - 1].0 + plines[e - 1].1;
        let (es, ee) = self.g[g].edge[k];
        if self.g[g].is_subgridded(k) {
            // The subgrid is stretched in a subgridded axis: its content box is the area less
            // margin, border and padding, and "the subgrid's gutters will visually center-align
            // with the parent grid's gutters".
            let gap = self.g[g].gap[k];
            let span = e - s;
            let mut v = Vec::with_capacity(span);
            for j in 0..span {
                let (ps, pz) = plines[s + j];
                let pe = ps + pz;
                let st = if j == 0 { ps + es } else { ps - (ps - (plines[s + j - 1].0 + plines[s + j - 1].1) - gap) / 2.0 };
                let en = if j + 1 == span { pe - ee } else { pe + (plines[s + j + 1].0 - pe - gap) / 2.0 };
                // A gap wider than the track pushes its edges past each other: each keeps its own
                // place (its size then below 0), so an item in that track alone starts at its
                // start (WPT subgrid/grid-gap-011/012) and one over several tracks runs from the
                // first's start to the last's end (WPT
                // subgrid-own-column-gap-does-not-inflate-intrinsic-width); `area_of` takes no
                // less than 0 for the width.
                v.push((st - area_start - es, en - st));
            }
            if self.g[g].rev[k] {
                let total = area_end - area_start - es - ee;
                v.reverse();
                for x in &mut v {
                    x.0 = total - x.0 - x.1;
                }
            }
            self.g[g].lines[k] = Some(v.clone());
            Some(v)
        } else {
            // Its own tracks, sized in its content size along that axis.
            if self.g[g].sizing[k] {
                return None;
            }
            let inner = (area_end - area_start - es - ee).max(0.0);
            self.g[g].sizing[k] = true;
            let sizes = self.size_axis(g, k, Avail::Definite(inner), 0.0, INF);
            self.g[g].sizing[k] = false;
            let v = self.positions(g, k, &sizes, inner, ContentAlignment::default());
            self.g[g].lines[k] = Some(v.clone());
            Some(v)
        }
    }
}

// ---------------------------------------------------------------------------------------
// Contributions.
// ---------------------------------------------------------------------------------------

/// Whether a scroll container (its automatic minimum size is zero, §6.6).
fn scrolls<S: StyleSource>(st: &S) -> bool {
    st.overflow_x().is_scroll_container() || st.overflow_y().is_scroll_container()
}

impl<'t, S: StyleSource> Grids<'t, S> {
    /// The item's contributions along grid `fl.g`'s own axis `fl.k` (§11.5 and §6.6),
    /// given the tracks it spans in the grid being sized.
    fn contrib(&mut self, fl: &Flat, tracks: &[Track], gap: f64) -> Contrib {
        let tree = self.tree;
        let g = fl.g;
        let it = self.g[g].items[fl.i].clone();
        let wm = self.g[g].wm;
        let k = fl.k;
        let ex = fl.ex.0 + fl.ex.1;
        let spanned = &tracks[fl.start..fl.end];
        if let Some(m) = it.text {
            let c = if k == COL {
                Contrib { minimum: f(m.min_inline), min_content: f(m.min_inline), max_content: f(m.max_inline.max(m.min_inline)) }
            } else {
                Contrib { minimum: f(m.block), min_content: f(m.block), max_content: f(m.block) }
            };
            return Contrib { minimum: c.minimum + ex, min_content: c.min_content + ex, max_content: c.max_content + ex };
        }
        let st = tree.style(it.id);
        // Percentage margins and padding are of the area's inline size (§6.2): known when the
        // rows are sized, as the columns are sized first (§11.1); while the columns are sized
        // they resolve against zero ("cyclic percentage", css-sizing-3 §5.2.1 c).
        let basis = if k == ROW && !it.orth {
            self.ensure_lines(g, COL).and_then(|_| self.area_of(g, fl.i, COL)).map(|a| au(a.1))
        } else {
            None
        };
        let bm = BoxModel::resolve(st, wm, basis);
        let sizing = LogicalSizing::from_style(st, wm);
        let (pref, min_s, max_s) = if k == COL { (sizing.inline, sizing.min_inline, sizing.max_inline) } else { (sizing.block, sizing.min_block, sizing.max_block) };
        let (ms, me) = if k == COL { (LogicalSide::InlineStart, LogicalSide::InlineEnd) } else { (LogicalSide::BlockStart, LogicalSide::BlockEnd) };
        let margins = f(bm.margin.get(ms).unwrap_or_default() + bm.margin.get(me).unwrap_or_default());
        let bp = f(bm.border.get(ms) + bm.border.get(me) + bm.padding.get(ms) + bm.padding.get(me));
        // Is the item's size along `k` its inline (content-measured) or its block (laid out)?
        let along_inline = (k == COL) != it.orth;
        let (min_c, max_c);
        if along_inline && k == COL {
            // "If calculating the layout of a grid item in this step depends on the available
            // space in the block axis, assume the available space that it would have if any row
            // with a definite max track sizing function had that size and all other rows were
            // infinite" (§12.1): its rows' sum when all are definite, for its percentage block
            // sizes (WPT grid-item-inline-contribution-001).
            let rows = self.row_estimate(g, fl.i).or_else(|| {
                // A grid whose rows are subgridded: its area's estimate, for its orthogonal
                // items (`orth_row_space`).
                if subgrid_axes(st)[ROW] {
                    let (s, e) = self.g[g].items[fl.i].area[ROW];
                    self.rows_space(g, s, e)
                } else {
                    None
                }
            });
            let mut ic = crate::sizing::intrinsic_contribution_in(tree, it.id, wm, rows.map(au));
            // A replaced item stretched into rows of a known size, its own height auto, is
            // that high, and as wide as its ratio makes it (css-grid-2 §6.2, css-sizing-4 §5.2:
            // WPT aspect-ratio-004, replaced-alignment-with-aspect-ratio-003).
            if let (NodeKind::Replaced(natural), Some(b)) = (tree.kind(it.id), rows) {
                if matches!(LogicalSizing::from_style(st, wm).block, Size::Auto) && self.stretches(g, fl.i, ROW) {
                    let own = BoxModel::resolve(st, wm, None);
                    let mb = own.margin.block_start.unwrap_or_default() + own.margin.block_end.unwrap_or_default();
                    let ratio = used_aspect_ratio(st.aspect_ratio(), natural.effective_ratio());
                    if ratio.is_some() {
                        let mut c = crate::sizing::replaced_constraints(st, wm, None, Some(au(b)), &own, None);
                        let block = Some((au(b) - mb - own.border_padding_block()).non_negative());
                        if wm.is_vertical() {
                            c.width = block;
                        } else {
                            c.height = block;
                        }
                        let (pw, ph) = crate::sizing::replaced_used_size(&natural, ratio, &c);
                        let w = if wm.is_vertical() { ph } else { pw };
                        let mi = own.margin.inline_start.unwrap_or_default() + own.margin.inline_end.unwrap_or_default();
                        let v = w + own.border_padding_inline() + mi;
                        ic = IntrinsicSizes::new(v, v);
                    }
                }
            }
            min_c = f(ic.min_content);
            max_c = f(ic.max_content);
        } else if along_inline {
            // An orthogonal item along the rows: its own inline sizes.
            let ics = intrinsic_content_sizes(tree, it.id);
            let fixed = match pref {
                Size::Length(l) => Some(f(crate::sizing::to_border_box(l, au(bp), st.box_sizing()))),
                _ => None,
            };
            // Clamped by its own min and max in that axis (its outer size as contributed: WPT
            // grid-items-minimum-height-orthogonal-001, `min-height: 60px` on a vertical item).
            let length = |s: Size| match s {
                Size::Length(l) => Some(f(crate::sizing::to_border_box(l, au(bp), st.box_sizing()))),
                _ => None,
            };
            let (lo, hi) = (length(min_s).unwrap_or(0.0), length(max_s).unwrap_or(INF));
            let clamp_c = |v: f64| v.min(hi).max(lo);
            min_c = clamp_c(fixed.unwrap_or(f(ics.min_content) + bp)) + margins;
            max_c = clamp_c(fixed.unwrap_or(f(ics.max_content) + bp)) + margins;
        } else {
            // Its block size, laid out in the width it will have.
            let r = self.measure_block(g, fl.i, true);
            let size = r.fragment.size_in(wm);
            let v = f(if k == COL { size.inline } else { size.block }) + margins;
            min_c = v;
            max_c = v;
        }
        // §6.6: the automatic minimum size is "the content-based minimum size if all of the
        // following are true: its computed 'overflow' is not a scrollable overflow value; it
        // spans at least one track in that axis whose min track sizing function is auto; if
        // it spans more than one track in that axis, none of those tracks are flexible".
        // "the minimum contribution ... if the item's computed preferred size behaves as auto
        // or depends on the size of its containing block in the relevant axis, its minimum
        // contribution is the outer size that would result from assuming the item's used
        // minimum size as its preferred size; else the item's minimum contribution is its
        // min-content contribution."
        // A keyword minimum (`min-width: max-content`...) is that content size: "the outer size
        // that would result from assuming the item's used minimum size as its preferred size"
        // (css-grid-2 §6.6), and it clamps the item's own contributions (css-sizing-3 §5.2: WPT
        // grid-automatic-minimum-for-auto-columns-001). `fit-content` takes what the item's
        // contributions already made of it (`intrinsic_contribution_in`).
        let keyword_min = match min_s {
            Size::MinContent | Size::FitContent(_) => Some(min_c),
            Size::MaxContent => Some(max_c),
            _ => None,
        };
        let (min_c, max_c) = match keyword_min {
            Some(m) => (min_c.max(m), max_c.max(m)),
            None => (min_c, max_c),
        };
        let pref_auto = matches!(pref, Size::Auto | Size::Percent(_) | Size::Calc(..) | Size::Stretch);
        let minimum = if let Some(m) = keyword_min {
            m
        } else if !pref_auto {
            min_c
        } else {
            match min_s {
                Size::Auto => {
                    let content_based = !scrolls(st)
                        && spanned.iter().any(|t| t.min == MinFn::Auto)
                        && (spanned.len() == 1 || spanned.iter().all(|t| t.flex().is_none()));
                    if content_based {
                        // "its specified size suggestion if it exists, otherwise its
                        // transferred size suggestion if that exists and the element is
                        // replaced, else its content size suggestion" (the min-content size);
                        // "if ... the grid item spans only grid tracks that have a fixed max
                        // track sizing function, then its specified size suggestion and content
                        // size suggestion ... are further clamped to less than or equal to the
                        // stretch fit into the grid area's maximum size"; "additionally clamped
                        // by the maximum size ... if it's definite".
                        let mut s = min_c - margins;
                        if let NodeKind::Replaced(n) = tree.kind(it.id) {
                            if let Some(r) = used_aspect_ratio(st.aspect_ratio(), n.effective_ratio()) {
                                let other = if k == COL { sizing.block } else { sizing.inline };
                                if let Size::Length(l) = other {
                                    let horizontal_k = (k == COL) == wm.is_horizontal();
                                    let v = if horizontal_k { f(l) * r as f64 } else { f(l) / r as f64 };
                                    s = s.min(v + bp);
                                }
                            }
                        }
                        let fixed: Option<f64> = spanned.iter().map(|t| if let MaxFn::Fixed(v) = t.max { Some(v) } else { None }).sum();
                        if let Some(sum) = fixed {
                            s = s.min((sum + gap * (spanned.len() as f64 - 1.0) - margins - ex).max(bp));
                        }
                        if let Size::Length(l) = max_s {
                            s = s.min(f(crate::sizing::to_border_box(l, au(bp), st.box_sizing())));
                        }
                        s.max(0.0) + margins
                    } else {
                        bp + margins
                    }
                }
                Size::Length(l) => f(crate::sizing::to_border_box(l, au(bp), st.box_sizing())) + margins,
                _ => bp + margins,
            }
        };
        Contrib { minimum: minimum.min(min_c) + ex, min_content: min_c + ex, max_content: max_c + ex }
    }

    /// The item's area in grid `g` along its own axis `k`, from that grid's lines.
    fn area_of(&self, g: usize, i: usize, k: usize) -> Option<(f64, f64)> {
        let lines = self.g[g].lines[k].as_ref()?;
        let (s, e) = self.g[g].items[i].area[k];
        let start = lines[s].0;
        let end = lines[e - 1].0 + lines[e - 1].1;
        Some((start, (end - start).max(0.0)))
    }

    /// Lay item `i` of grid `g` out in the width of its area, its block size from its content
    /// (to find its contribution to the rows).
    fn measure_block(&mut self, g: usize, i: usize, contribution: bool) -> LayoutResult {
        let it = self.g[g].items[i].clone();
        let wm = self.g[g].wm;
        let width = self.ensure_lines(g, COL).map(|_| self.area_of(g, i, COL).unwrap().1);
        let w = width.unwrap_or(f(self.icb_inline(wm)));
        let mut space = self.measure_space(g, width);
        let st = self.tree.style(it.id);
        if it.child.is_some() {
            return self.layout_subgrid(g, i, au(w), None);
        }
        let stretch = self.stretches(g, i, COL);
        if it.orth && contribution {
            // Its block size (a percentage of its own column, the size being found) behaves
            // as auto in its contribution to the columns, on every pass ("cyclic percentage",
            // css-sizing-3 §5.2.1; WPT grid-self-baseline-not-applied-if-sizing-cyclic-
            // dependency-001: a vertical item `width: 200%`).
            space.percentage_inline = None;
        }
        if it.orth {
            // Its inline runs along the rows: let it size itself in the definite rows there
            // are ("assume the available space that it would have if any row with a definite
            // max track sizing function had that size and all other rows were infinite"): their
            // sum when all are definite (or the area once the rows are sized), else none, and it
            // sizes itself in the initial containing block's.
            space.available_block = self.orth_row_space(g, i).map(au);
            // Stretched only into columns already sized: while they are being sized there is no
            // area yet, and the initial containing block's width would make the column as wide
            // (WPT grid-self-alignment-stretch-013..016).
            let ov = SizeOverride { inline: match (stretch, width) { (true, Some(w)) => Some(self.stretch_target(st, wm, au(w), au(w), COL)), _ => None }, ..SizeOverride::NONE };
            return layout_overridden(self.tree, it.id, &space, &ov);
        }
        space.inline_sizing = if stretch { InlineSizing::Stretch } else { InlineSizing::ShrinkToFit };
        layout_block_level(self.tree, it.id, &space)
    }

    /// The space `measure_block` lays an item of grid `g` out in, in this width of its area
    /// (none while the columns are not sized); its inline sizing is the caller's.
    fn measure_space(&self, g: usize, width: Option<f64>) -> ConstraintSpace {
        let wm = self.g[g].wm;
        let w = width.unwrap_or(f(self.icb_inline(wm)));
        let mut space = ConstraintSpace::new(wm, au(w), None, self.icb);
        space.establishes_bfc = true;
        space.percentage_block = None;
        if width.is_none() {
            // The columns are not sized yet: a percentage of the area's width has no base
            // ("cyclic percentage", css-sizing-3 §5.2.1), not the initial containing block's
            // (WPT grid-item-percentage-sizes-*: a vertical item `width: 100%`).
            space.percentage_inline = None;
        }
        space
    }

    /// Item `i`'s layout from sizing the rows, when it serves as its layout in its area
    /// stretched to `block` (step 4): a foreign item whose layout does not change when its
    /// block size is made definite (`LayoutHost::layout_depends_on_block`), measured in its
    /// area's width, whose
    /// border box was already `block` tall. Laid out again at a definite block size equal to
    /// its content's, it would come out the same (css-align-3 §6.2 "stretch" only fixes the
    /// size the content already has), so each item is laid out once (a grid of thousands of
    /// numbers in rows of equal height).
    fn measured_at(&self, i: usize, width: f64, block: Au) -> Option<LayoutResult> {
        let it = &self.g[0].items[i];
        let tree = self.tree;
        let node = tree.node(it.id);
        if it.orth || it.child.is_some() || !node.foreign || !node.reusable.get() || crate::host::foreign_layout_depends_on_block(tree, it.id) {
            return None;
        }
        let mut space = self.measure_space(0, Some(width));
        space.inline_sizing = InlineSizing::Stretch;
        let r = node.cache.get(&space, &node.out_of_flow)?;
        (r.fragment.size_in(self.g[0].wm).block == block).then_some(r)
    }

    /// The size of item `i`'s rows when every one has a definite max track sizing function
    /// (its fixed size; a percentage counts only as indefinite here), with the gaps between
    /// them; `None` when any is not definite (§12.1, "all other rows were infinite").
    fn row_estimate(&self, g: usize, i: usize) -> Option<f64> {
        // Once the rows are sized (step 3's second pass over the columns), the area's own size.
        if let Some(a) = self.area_of(g, i, ROW) {
            return Some(a.1);
        }
        let gr = &self.g[g];
        let (s, e) = gr.items[i].area[ROW];
        let mut sum = 0.0;
        for t in s..e {
            if gr.collapsed[ROW][t] {
                continue;
            }
            match Track::new(gr.track_size(ROW, t), None).max {
                MaxFn::Fixed(v) => sum += v,
                _ => return None,
            }
        }
        Some(sum + (gr.gap[ROW] + self.distributed_row_gap(g)) * (e - s).saturating_sub(1) as f64)
    }

    /// The space `align-content`'s distribution adds to each row gutter of grid `g`, when all
    /// its rows are fixed and its block size definite: the estimate of an orthogonal item's
    /// area takes it in (css-grid-2 §11.1 note, csswg-drafts#2697: WPT
    /// grid-content-distribution-must-account-for-track-sizing-002).
    fn distributed_row_gap(&self, g: usize) -> f64 {
        let gr = &self.g[g];
        let Some(size) = gr.definite[ROW] else { return 0.0 };
        if gr.is_subgridded(ROW) {
            return 0.0;
        }
        let pos = self.tree.style(gr.id).align_content().position;
        let open: Vec<usize> = (0..gr.count[ROW]).filter(|&t| !gr.collapsed[ROW][t]).collect();
        let n = open.len();
        if n == 0 || !matches!(pos, ContentPosition::SpaceBetween | ContentPosition::SpaceAround | ContentPosition::SpaceEvenly) {
            return 0.0;
        }
        let mut used = gr.gap[ROW] * (n - 1) as f64;
        for &t in &open {
            match Track::new(gr.track_size(ROW, t), None).max {
                MaxFn::Fixed(v) => used += v,
                _ => return 0.0,
            }
        }
        let free = size - used;
        if free <= 0.0 {
            return 0.0;
        }
        match pos {
            ContentPosition::SpaceBetween if n > 1 => free / (n - 1) as f64,
            ContentPosition::SpaceAround => free / n as f64,
            ContentPosition::SpaceEvenly => free / (n + 1) as f64,
            _ => 0.0,
        }
    }

    /// The block space an orthogonal item `i` sizes itself in while the rows are not sized:
    /// its rows when all are fixed (`row_estimate`); else, when the grid's own block size is
    /// definite, that size shared out as the rows would be (fixed rows their size, the `fr`
    /// rows the rest by their factors, or all the rest to the item's rows when any is auto),
    /// as browsers do (WPT standalone-axis-size-010..013, grid-with-orthogonal-child-within-
    /// flexbox); else `None` (the initial containing block's, css-writing-modes-4 §7.3).
    fn orth_row_space(&self, g: usize, i: usize) -> Option<f64> {
        if let Some(v) = self.row_estimate(g, i) {
            return Some(v);
        }
        let (s, e) = self.g[g].items[i].area[ROW];
        self.rows_space(g, s, e)
    }

    /// `orth_row_space` for rows `s..e` of grid `g`; in a subgrid whose rows are its parent's,
    /// those rows in the parent (WPT standalone-axis-size-012, 013: a nested subgrid's item).
    fn rows_space(&self, g: usize, s: usize, e: usize) -> Option<f64> {
        let gr = &self.g[g];
        if gr.is_subgridded(ROW) && gr.parent.is_some() {
            let (pg, pi) = gr.parent?;
            if gr.map[ROW] != ROW {
                return None;
            }
            let n = gr.count[ROW];
            let (s, e) = if gr.rev[ROW] { (n - e.min(n), n - s.min(n)) } else { (s, e) };
            let ps = self.g[pg].items[pi].area[ROW].0;
            return self.rows_space(pg, ps + s, ps + e);
        }
        let mut all_fixed = Some(0.0);
        for t in (s..e).filter(|&t| !gr.collapsed[ROW][t]) {
            all_fixed = match (all_fixed, Track::new(gr.track_size(ROW, t), None).max) {
                (Some(sum), MaxFn::Fixed(v)) => Some(sum + v),
                _ => None,
            };
        }
        let spanned = (s..e).filter(|&t| !gr.collapsed[ROW][t]).count();
        if let Some(sum) = all_fixed {
            return Some(sum + gr.gap[ROW] * spanned.saturating_sub(1) as f64);
        }
        let block = gr.definite[ROW]?;
        let n = gr.count[ROW];
        let open = (0..n).filter(|&t| !gr.collapsed[ROW][t]).count();
        let mut fixed = 0.0;
        let mut fr = 0.0;
        let mut auto = false;
        for t in (0..n).filter(|&t| !gr.collapsed[ROW][t]) {
            match Track::new(gr.track_size(ROW, t), None) {
                tr if tr.flex().is_some() => fr += tr.flex().unwrap_or(0.0),
                Track { max: MaxFn::Fixed(v), .. } => fixed += v,
                _ => auto = true,
            }
        }
        let rest = (block - fixed - gr.gap[ROW] * open.saturating_sub(1) as f64).max(0.0);
        let mut sum = 0.0;
        let mut own_auto = false;
        for t in (s..e).filter(|&t| !gr.collapsed[ROW][t]) {
            match Track::new(gr.track_size(ROW, t), None) {
                tr if tr.flex().is_some() => {
                    if !auto && fr > 0.0 {
                        sum += rest * tr.flex().unwrap_or(0.0) / fr.max(1.0);
                    }
                }
                Track { max: MaxFn::Fixed(v), .. } => sum += v,
                _ => own_auto = true,
            }
        }
        if own_auto {
            sum = rest + sum;
        }
        Some(sum + gr.gap[ROW] * spanned.saturating_sub(1) as f64)
    }

    fn icb_inline(&self, wm: WritingMode) -> Au {
        if wm.is_vertical() {
            self.icb.height
        } else {
            self.icb.width
        }
    }

    /// The border-box size an item stretched in axis `k` takes in an area of size `area`:
    /// "stretch: ... the alignment subject's size is set so that its margin box fills the
    /// alignment container", clamped by its min and max. Its percentage margins and padding
    /// are of `inline`, the area's inline size: "Percentage margins and paddings on grid items,
    /// like those on block boxes, are resolved against the inline size of their containing
    /// block" (css-grid-2 §6.2), the grid area (§6.1), whichever axis is stretched.
    /// The size that fills `area` in axis `k`, less the margins, at least the border and
    /// padding, with no min or max size (a subgrid in its subgridded axis, css-grid-2 §9).
    fn stretch_fill(&self, st: &S, wm: WritingMode, area: Au, inline: Au, k: usize) -> Au {
        let bm = BoxModel::resolve(st, wm, Some(inline));
        let (ms, me, bp) = if k == COL {
            (LogicalSide::InlineStart, LogicalSide::InlineEnd, bm.border_padding_inline())
        } else {
            (LogicalSide::BlockStart, LogicalSide::BlockEnd, bm.border_padding_block())
        };
        let m = bm.margin.get(ms).unwrap_or_default() + bm.margin.get(me).unwrap_or_default();
        (area - m).max(bp)
    }

    fn stretch_target(&self, st: &S, wm: WritingMode, area: Au, inline: Au, k: usize) -> Au {
        let bm = BoxModel::resolve(st, wm, Some(inline));
        let sizing = LogicalSizing::from_style(st, wm);
        let (ms, me, bp, min_s, max_s) = if k == COL {
            (LogicalSide::InlineStart, LogicalSide::InlineEnd, bm.border_padding_inline(), sizing.min_inline, sizing.max_inline)
        } else {
            (LogicalSide::BlockStart, LogicalSide::BlockEnd, bm.border_padding_block(), sizing.min_block, sizing.max_block)
        };
        let m = bm.margin.get(ms).unwrap_or_default() + bm.margin.get(me).unwrap_or_default();
        let mut none = || IntrinsicSizes::ZERO;
        let mut ctx = AxisContext { percentage_base: Some(area), border_padding: bp, box_sizing: st.box_sizing(), stretch: None, intrinsic: &mut none };
        let (lo, hi) = (ctx.minimum(min_s), ctx.maximum(max_s));
        clamp((area - m).max(bp), lo, hi)
    }

    /// Whether item `i` of grid `g` stretches in its grid's axis `k`: "By default, grid items
    /// stretch to fill their grid area. However, if 'justify-self' or 'align-self' compute to
    /// a value other than stretch or margins are auto, grid items will auto-size to fit their
    /// contents." `normal` "behaves as stretch" for boxes without a preferred aspect ratio
    /// (css-align-3 §6.1), start otherwise.
    fn stretches(&self, g: usize, i: usize, k: usize) -> bool {
        let it = &self.g[g].items[i];
        if it.text.is_some() {
            return true;
        }
        let tree = self.tree;
        let st = tree.style(it.id);
        let parent = tree.style(self.g[g].id);
        let wm = self.g[g].wm;
        let a = self_alignment(st, parent, k);
        let sizing = LogicalSizing::from_style(st, wm);
        let pref = if k == COL { sizing.inline } else { sizing.block };
        let bm = BoxModel::resolve(st, wm, None);
        let auto_margin = if k == COL {
            bm.margin.inline_start.is_none() || bm.margin.inline_end.is_none()
        } else {
            bm.margin.block_start.is_none() || bm.margin.block_end.is_none()
        };
        let has_ratio = match tree.kind(it.id) {
            NodeKind::Replaced(n) => used_aspect_ratio(st.aspect_ratio(), n.effective_ratio()).is_some(),
            _ => used_aspect_ratio(st.aspect_ratio(), None).is_some(),
        };
        let stretchy = match a.position {
            SelfPosition::Stretch => true,
            // An item with a ratio stretches inline all the same when its block size is a
            // percentage of rows not all fixed: that percentage behaves as auto while the
            // columns are sized (§6.2 "sized as for align-self: stretch" when nothing fixes the
            // other axis; WPT grid-item-aspect-ratio-justify-self-001, `height: 100%` in an
            // auto row: 24 x 48 in a 24px-wide area). Not a replaced item: a canvas
            // `height: 100%` in an auto row keeps its own width (replaced-element-016,
            // grid-item-percentage-quirk-001).
            // A replaced item is sized as `start` under `normal` even without a ratio (its
            // natural or default object size: WPT grid-item-no-aspect-ratio-stretch-1, an
            // `<svg>` stays 300 x 150 in a 350 x 250 area).
            SelfPosition::Normal | SelfPosition::Auto => {
                (!has_ratio && !matches!(tree.kind(it.id), NodeKind::Replaced(_)))
                    || (k == COL
                        && !matches!(tree.kind(it.id), NodeKind::Replaced(_))
                        && matches!(sizing.block, Size::Percent(_) | Size::Calc(..))
                        && {
                        let (s, e) = it.area[ROW];
                        let gr = &self.g[g];
                        (s..e).any(|t| {
                            let tr = Track::new(gr.track_size(ROW, t), None);
                            !(matches!(tr.min, MinFn::Fixed(_)) && matches!(tr.max, MaxFn::Fixed(_)))
                        })
                    })
            }
            _ => false,
        };
        stretchy && matches!(pref, Size::Auto) && !auto_margin
    }
}

/// The self-alignment of an item in its grid's axis `k` (`justify-self` for columns,
/// `align-self` for rows), `auto` taking the container's `*-items`.
fn self_alignment<S: StyleSource>(st: &S, parent: &S, k: usize) -> SelfAlignment {
    let (own, items) = if k == COL { (st.justify_self(), parent.justify_items()) } else { (st.align_self(), parent.align_items()) };
    if own.position == SelfPosition::Auto {
        items
    } else {
        own
    }
}

// ---------------------------------------------------------------------------------------
// Sizing an axis, positions, alignment.
// ---------------------------------------------------------------------------------------

impl<'t, S: StyleSource> Grids<'t, S> {
    /// Run the track sizing algorithm for grid `gi`'s axis `a`; returns the track sizes.
    fn size_axis(&mut self, gi: usize, a: usize, avail: Avail, min_inner: f64, max_inner: f64) -> Vec<f64> {
        let n = self.g[gi].count[a];
        let base = match avail {
            Avail::Definite(v) => Some(v),
            _ => None,
        };
        let mut tracks: Vec<Track> = (0..n)
            .map(|t| if self.g[gi].collapsed[a][t] { Track::collapsed() } else { Track::new(self.g[gi].track_size(a, t), base) })
            .collect();
        let gap = self.g[gi].gap[a];
        let flats = self.gather(gi, a);
        // Contributions only for the items whose size a track depends on.
        let needs = |tr: &[Track]| tr.iter().any(|t| t.min_intrinsic() || t.max_intrinsic() || t.flex().is_some());
        let mut items: Vec<SItem> = Vec::with_capacity(flats.len());
        let shims = if a == ROW { self.baseline_shims(gi, &flats) } else { HashMap::new() };
        let lane_axis = self.g[gi].lanes == Some(a);
        for fl in &flats {
            // css-grid-3 §3.4: "All items with an automatic grid position contribute (regardless of
            // whether they are ultimately placed in that track)"; a spanning one is "assumed to be
            // placed at every possible start position, and contribute accordingly".
            let lane = if lane_axis && fl.g == gi && !fl.empty { self.g[gi].items[fl.i].lane } else { None };
            if let Some(span) = lane {
                let span = span as usize;
                if span == 0 || span > n || !needs(&tracks) {
                    continue;
                }
                let c = self.contrib(fl, &tracks, gap);
                for st in 0..=n - span {
                    if needs(&tracks[st..st + span]) {
                        items.push(SItem { start: st, end: st + span, c });
                    }
                }
                continue;
            }
            if fl.end <= fl.start || !needs(&tracks[fl.start..fl.end]) {
                continue;
            }
            if fl.empty {
                let v = fl.ex.0 + fl.ex.1;
                items.push(SItem { start: fl.start, end: fl.end, c: Contrib { minimum: v, min_content: v, max_content: v } });
                continue;
            }
            let mut c = self.contrib(fl, &tracks, gap);
            if let Some(&shim) = shims.get(&(fl.g, fl.i)) {
                c.minimum += shim;
                c.min_content += shim;
                c.max_content += shim;
            }
            items.push(SItem { start: fl.start, end: fl.end, c });
        }
        let st = self.tree.style(self.g[gi].id);
        let content = if a == COL { st.justify_content() } else { st.align_content() };
        let stretch = matches!(content.position, ContentPosition::Normal | ContentPosition::Stretch);
        let mut s = Sizer { tracks: &mut tracks, gap, avail };
        // Rows of a grid whose height is not definite grow to their limits whatever its
        // `max-height` (the grid then overflows it): browsers redo "Maximize Tracks" against
        // the maximum only for the columns (WPT grid-track-ignores-max-size-001, 002,
        // -explicit-columns).
        let redo = if a == COL { max_inner } else { INF };
        s.run(&items, min_inner, max_inner, redo, stretch)
    }

    /// "Shim baseline-aligned items so their intrinsic size contributions reflect their
    /// baseline alignment. For the items in each baseline-sharing group, add a "shim"
    /// (effectively, additional margin) on the start/end side (for first/last-baseline
    /// alignment) of each item so that, when start/end-aligned together their baselines align
    /// as specified." (§11.5) Only the grid's own items share its rows' baselines.
    fn baseline_shims(&mut self, gi: usize, flats: &[Flat]) -> HashMap<(usize, usize), f64> {
        let mut out = HashMap::new();
        let mut groups: HashMap<(usize, bool), Vec<(usize, f64)>> = HashMap::new();
        for fl in flats {
            if fl.g != gi {
                continue;
            }
            let Some(info) = self.baseline_info(gi, fl.i) else { continue };
            groups.entry((info.row, info.last)).or_default().push((fl.i, info.b));
        }
        for (_, v) in groups {
            if v.len() < 2 {
                continue;
            }
            let top = v.iter().map(|x| x.1).fold(f64::MIN, f64::max);
            for (i, b) in v {
                out.insert((gi, i), top - b);
            }
        }
        out
    }

    /// An item of grid `gi` that takes part in row baseline alignment: its row (start row for
    /// first, end row for last baseline), and its baseline from its margin box's block-start
    /// (first) or block-end (last).
    fn baseline_info(&mut self, gi: usize, i: usize) -> Option<BaselineInfo> {
        let it = self.g[gi].items[i].clone();
        if it.text.is_some() || it.child.is_some() {
            return None;
        }
        let st = self.tree.style(it.id);
        let a = self_alignment(st, self.tree.style(self.g[gi].id), ROW);
        let last = match a.position {
            SelfPosition::Baseline => false,
            SelfPosition::LastBaseline => true,
            _ => return None,
        };
        let wm = self.g[gi].wm;
        let r = self.measure_block(gi, i, false);
        // An item whose block size is a percentage of its rows hangs its size on rows that may
        // hang on its baseline (css-align-3 §9.3 "cyclic dependency"): with an intrinsic row
        // (an intrinsic minimum or maximum) it does not take part (WPT
        // grid-baseline-align-cycles-001, ...-sizing-cyclic-dependency-001); with flexible rows
        // of fixed minimums only when its baseline is its box's edge (synthesized, or a last
        // baseline), a first line's baseline not moving with its size (-003 keeps it).
        let block = LogicalSizing::from_style(st, wm).block;
        if matches!(block, Size::Percent(_) | Size::Calc(..)) {
            let (s, e) = it.area[ROW];
            let gr = &self.g[gi];
            let mut intrinsic = false;
            let mut flexible = false;
            for t in s..e {
                let tr = Track::new(gr.track_size(ROW, t), None);
                match (tr.min, tr.max) {
                    (MinFn::Fixed(_), MaxFn::Fixed(_)) => {}
                    (MinFn::Fixed(_), MaxFn::Fr(_)) => flexible = true,
                    _ => intrinsic = true,
                }
            }
            if intrinsic || (flexible && (last || r.fragment.first_baseline.is_none())) {
                return None;
            }
        }
        let bm = BoxModel::resolve(st, wm, None);
        let mbs = f(bm.margin.block_start.unwrap_or_default());
        let mbe = f(bm.margin.block_end.unwrap_or_default());
        let h = f(r.fragment.size_in(wm).block);
        let scroll = st.overflow_x().is_scroll_container() || st.overflow_y().is_scroll_container();
        let b = f(item_baseline(&r, wm, last, scroll));
        let v = if last { (h - b) + mbe } else { b + mbs };
        let row = if last { it.area[ROW].1 - 1 } else { it.area[ROW].0 };
        Some(BaselineInfo { row, last, b: v })
    }

    /// Each track's start and size in the content box, with `justify-content` /
    /// `align-content` applied (§10.5) and collapsed tracks' gutters collapsed.
    /// A grid lanes container's layout (css-grid-3): the grid axis `ga` sized as in grid layout,
    /// the lanes filled, the stacking range aligned. Returns the container's block size (border
    /// box) and its content box's.
    fn lay_lanes(&mut self, ga: usize, ob: &crate::flex::OwnBox, inner_i: f64, inner_b: Option<f64>) -> (Au, f64) {
        let style = self.tree.style(self.g[0].id);
        let wm = self.g[0].wm;
        let n = self.g[0].items.len();
        if ga == COL {
            // Waterfall: columns, items stacked in the block axis.
            let sizes = self.size_axis(0, COL, Avail::Definite(inner_i), 0.0, INF);
            let cl = self.positions(0, COL, &sizes, inner_i, style.justify_content());
            self.g[0].lines[COL] = Some(cl);
            let end = self.fill_lanes(COL, inner_i);
            let block_bb = ob.block_bb(au(end));
            let inner = f((block_bb - ob.bp_b).non_negative());
            let shift = stacking_shift(style.align_content(), inner, end, false);
            if let Some(l) = self.g[0].lines[ROW].as_mut() {
                l.iter_mut().for_each(|x| x.0 += shift);
            }
            (block_bb, inner)
        } else {
            // Brick wall: rows, items stacked in the inline axis. Each item's inline size first
            // (its max-content: nothing stretches it in the stacking axis), then the rows.
            let auto = [Track::new(TrackSize::AUTO, None)];
            let mut widths = Vec::with_capacity(n);
            for k in 0..n {
                let fl = Flat { g: 0, i: k, k: COL, start: 0, end: 1, ex: (0.0, 0.0), empty: false };
                widths.push((0.0, self.contrib(&fl, &auto, 0.0).max_content.max(0.0)));
            }
            self.g[0].lines[COL] = Some(widths);
            let (min_b, max_b) = (f(ob.min_block), if ob.max_block == Au::MAX { INF } else { f(ob.max_block) });
            let row_avail = inner_b.map_or(Avail::Indefinite, Avail::Definite);
            let rs = self.size_axis(0, ROW, row_avail, min_b, max_b);
            let open = (0..rs.len()).filter(|&t| !self.g[0].collapsed[ROW][t]).count();
            let total = rs.iter().sum::<f64>() + self.g[0].gap[ROW] * open.saturating_sub(1) as f64;
            let block_bb = ob.block_bb(au(total));
            let inner = f((block_bb - ob.bp_b).non_negative());
            let rl = self.positions(0, ROW, &rs, inner, style.align_content());
            self.g[0].lines[ROW] = Some(rl);
            let end = self.fill_lanes(ROW, inner);
            let start_right = wm.physical_side(LogicalSide::InlineStart) == crate::geom::PhysicalSide::Right;
            let shift = stacking_shift(style.justify_content(), inner_i, end, start_right);
            if let Some(l) = self.g[0].lines[COL].as_mut() {
                l.iter_mut().for_each(|x| x.0 += shift);
            }
            (block_bb, inner)
        }
    }

    /// css-grid-3 §4.4 "Grid Lanes Layout and Placement Algorithm" for the root grid, once its
    /// grid axis `ga` is sized (`lines[ga]` known): places each item with an automatic position
    /// in the lane where it sits highest, sizes it, and writes each item's place in the stacking
    /// axis as that axis's track. `inner_g` is the grid axis's content size (a percentage
    /// `fit-tolerance` is of it). Returns the end of the stacking range.
    fn fill_lanes(&mut self, ga: usize, inner_g: f64) -> f64 {
        let sa = 1 - ga;
        let n = self.g[0].items.len();
        let count = self.g[0].lines[ga].as_ref().map_or(0, |l| l.len());
        let gap_s = self.g[0].gap[sa];
        // "normal: Resolves to a used value of 1em in grid lanes layout" (the host gives 1em as
        // a length; 16px when it does not).
        let tol = match self.tree.style(self.g[0].id).fit_tolerance() {
            FitTolerance::Normal => f(Au::from_px(16)),
            FitTolerance::Length(lp) => f(lp.resolve_or_zero(Some(au(inner_g))).non_negative()),
            FitTolerance::Infinite => INF,
        };
        // "For each of the tracks in the grid axis, keep a running position initialized to zero.
        // Maintain also a auto-placement cursor, initially pointing to the first line."
        let mut running = vec![0.0f64; count];
        let mut used = vec![false; count];
        let mut cursor = 0usize;
        let mut out = vec![(0.0, 0.0); n];
        self.g[0].lines[sa] = Some(out.clone());
        let auto = [Track::new(TrackSize::AUTO, None)];
        let mut maxes: Vec<f64> = Vec::with_capacity(count);
        for k in 0..n {
            if count == 0 {
                break;
            }
            if let Some(span) = self.g[0].items[k].lane {
                let span = (span as usize).clamp(1, count);
                // "find the largest running position of the grid axis tracks that the item would
                // span if it were placed at this line, and call this position max_pos. Repeat ...
                // for each successive line number until the item would no longer fit".
                maxes.clear();
                let mut best = INF;
                for l in 0..=count - span {
                    let m = running[l..l + span].iter().copied().fold(0.0, f64::max);
                    best = best.min(m);
                    maxes.push(m);
                }
                // "Let possible lines be the line that resulted in the smallest max_pos, and all
                // lines that result in a max_pos within the tie threshold of this max_pos. Choose
                // the first line in possible lines greater than or equal to the auto-placement
                // cursor ...; or if there are none such, choose the first one. Update the
                // auto-placement cursor to point to item's last line."
                let ok = |m: f64| tol >= INF || m <= best + tol;
                let first = (0..maxes.len()).find(|&l| ok(maxes[l])).unwrap_or(0);
                let l = (cursor.min(maxes.len())..maxes.len()).find(|&l| ok(maxes[l])).unwrap_or(first);
                cursor = l + span;
                self.g[0].items[k].area[ga] = (l, l + span);
            }
            let (s0, e0) = self.g[0].items[k].area[ga];
            let e = e0.clamp(1, count);
            let s = s0.min(e - 1);
            // "Place the item in its grid axis tracks at the maximum of the running positions of
            // the tracks it spans. Calculate the size of the item's containing block and then
            // layout the item."
            let pos = running[s..e].iter().copied().fold(0.0, f64::max);
            let fl = Flat { g: 0, i: k, k: sa, start: 0, end: 1, ex: (0.0, 0.0), empty: false };
            // "the outer sizes of the box are floored at zero".
            let outer = self.contrib(&fl, &auto, 0.0).max_content.max(0.0);
            out[k] = (pos, outer);
            // "Set the running position of the spanned grid axis tracks to max_pos + outer size +
            // grid-gap."
            for t in s..e {
                running[t] = pos + outer + gap_s;
                used[t] = true;
            }
        }
        self.g[0].lines[sa] = Some(out);
        // "The stacking range is the range between the startmost outer edge among the first
        // items of each track and the endmost outer edge among the last items of each track."
        (0..count).filter(|&t| used[t]).map(|t| running[t] - gap_s).fold(0.0, f64::max)
    }

    fn positions(&self, gi: usize, a: usize, sizes: &[f64], inner: f64, content: ContentAlignment) -> Vec<(f64, f64)> {
        let g = &self.g[gi];
        let n = sizes.len();
        let gap = g.gap[a];
        let open: Vec<usize> = (0..n).filter(|&t| !g.collapsed[a][t]).collect();
        let used: f64 = sizes.iter().sum::<f64>() + gap * (open.len().saturating_sub(1)) as f64;
        let free = inner - used;
        let inline_axis = a == COL;
        let ltr = g.wm.direction == Direction::Ltr;
        let (start, between) = content_distribution(content, free, open.len(), inline_axis, ltr);
        let mut out = vec![(0.0, 0.0); n];
        let mut pos = start;
        let mut seen = false;
        for t in 0..n {
            if g.collapsed[a][t] {
                continue;
            }
            if seen {
                pos += gap + between;
            }
            out[t] = (pos, sizes[t]);
            pos += sizes[t];
            seen = true;
        }
        // A collapsed track sits where the next open one starts ("the two gutters overlap so
        // that their start and end edges coincide"), or at the end.
        let mut next = pos;
        for t in (0..n).rev() {
            if g.collapsed[a][t] {
                out[t] = (next, 0.0);
            } else {
                next = out[t].0;
            }
        }
        out
    }
}

struct BaselineInfo {
    row: usize,
    last: bool,
    b: f64,
}

/// A box's first or last baseline from its border box's block-start, in `wm`; synthesized
/// from the border box's block-end ("the line-under edge") when it has none.
fn item_baseline(r: &LayoutResult, wm: WritingMode, last: bool, scroll: bool) -> Au {
    let fr = &r.fragment;
    let size = fr.size_in(wm).block;
    if fr.writing_mode.is_orthogonal_to(wm) {
        return size;
    }
    let b = if last { fr.last_baseline } else { fr.first_baseline };
    // css-align-3 §9.1, baseline export: a scroll container's baselines are found "as if it
    // were scrolled to its initial scroll position", and past its border box the baseline is
    // clamped to the border edge (as flex does: WPT grid-align-baseline-overflow-001..003).
    let b = match b {
        Some(b) if scroll => Some(b.max(Au::ZERO).min(fr.size.block)),
        b => b,
    };
    let b = b.unwrap_or(fr.size.block);
    if fr.writing_mode.physical_side(LogicalSide::BlockStart) == wm.physical_side(LogicalSide::BlockStart) {
        b
    } else {
        size - b
    }
}

/// `justify-content` / `align-content` on the tracks (css-align-3 §5.1, css-grid-2 §10.5):
/// the offset of the first track and the space added to each gap. `normal` behaves as
/// `stretch`, whose leftover goes to `auto` tracks (§11.8) and then falls back to
/// `flex-start`, which is `start` in a grid.
fn content_distribution(a: ContentAlignment, free: f64, n: usize, inline_axis: bool, ltr: bool) -> (f64, f64) {
    use ContentPosition::*;
    let safe = |pos: f64| if free < 0.0 { 0.0 } else { pos };
    let (pos, between) = match a.position {
        Normal | Stretch | Start | FlexStart => (0.0, 0.0),
        End | FlexEnd => (free, 0.0),
        Center => (free / 2.0, 0.0),
        // "left/right: ... If the property's axis is not parallel with the inline axis, this
        // value behaves as start."
        Left => (if inline_axis && !ltr { free } else { 0.0 }, 0.0),
        Right => (if inline_axis && ltr { free } else { 0.0 }, 0.0),
        // "space-between: ... The default fallback alignment for this value is flex-start."
        SpaceBetween => {
            if free < 0.0 || n <= 1 {
                (0.0, 0.0)
            } else {
                (0.0, free / (n as f64 - 1.0))
            }
        }
        // "space-around ... The default fallback alignment for this value is safe center."
        SpaceAround => {
            if free < 0.0 || n == 0 {
                (safe(free / 2.0), 0.0)
            } else {
                let b = free / n as f64;
                (b / 2.0, b)
            }
        }
        // "space-evenly ... The default fallback alignment for this value is safe center."
        SpaceEvenly => {
            if free < 0.0 {
                (safe(free / 2.0), 0.0)
            } else {
                let b = free / (n as f64 + 1.0);
                (b, b)
            }
        }
    };
    if a.safety == AlignSafety::Safe {
        (safe(pos), between)
    } else {
        (pos, between)
    }
}

/// Where an alignment subject of outer size `outer` goes in a container of size `size`
/// (css-align-3 §6.1), for an item of writing mode `own` in a grid of `wm`, axis `k`.
fn self_offset(a: SelfAlignment, free: f64, k: usize, wm: WritingMode, own: WritingMode) -> f64 {
    use SelfPosition::*;
    let own_side = if (k == COL) != own.is_orthogonal_to(wm) { LogicalSide::InlineStart } else { LogicalSide::BlockStart };
    let grid_side = if k == COL { LogicalSide::InlineStart } else { LogicalSide::BlockStart };
    let own_start = own.physical_side(own_side) == wm.physical_side(grid_side);
    let ltr = wm.direction == Direction::Ltr;
    let mut safe_forced = false;
    let pos = match a.position {
        Auto | Normal | Stretch | Start | FlexStart => 0.0,
        End | FlexEnd => free,
        Center => free / 2.0,
        SelfStart => {
            if own_start {
                0.0
            } else {
                free
            }
        }
        SelfEnd => {
            if own_start {
                free
            } else {
                0.0
            }
        }
        Left => {
            if k != COL || ltr {
                0.0
            } else {
                free
            }
        }
        Right => {
            if k != COL {
                0.0
            } else if ltr {
                free
            } else {
                0.0
            }
        }
        // Not sharing a baseline: "The fallback alignment for first baseline is safe
        // self-start ... for last baseline is safe self-end."
        Baseline => {
            safe_forced = true;
            if own_start {
                0.0
            } else {
                free
            }
        }
        LastBaseline => {
            safe_forced = true;
            if own_start {
                free
            } else {
                0.0
            }
        }
    };
    if (a.safety == AlignSafety::Safe || safe_forced) && free < 0.0 {
        0.0
    } else {
        pos
    }
}

// ---------------------------------------------------------------------------------------
// Layout.
// ---------------------------------------------------------------------------------------

/// Lay out a grid container (§11.1 Grid Layout Algorithm).
pub(crate) fn layout_grid<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> LayoutResult {
    layout_grid_in(tree, id, space, ov, None)
}

/// What a parent grid gives a subgrid it lays out: for each of the subgrid's own subgridded
/// axes, the parent's names and the lines (track start and size in the subgrid's content
/// box).
#[derive(Clone)]
struct SubgridIn {
    axes: [Option<ParentAxis>; 2],
    lines: [Option<Vec<(f64, f64)>>; 2],
}

fn layout_grid_in<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride, sub: Option<&SubgridIn>) -> LayoutResult {
    let style = tree.style(id);
    let ob = own_box(tree, id, space, ov);
    let wm = ob.wm;
    let inner_i = f(ob.inner_inline);
    let inner_b = ob.inner_block.map(f);
    let mut sizes = style_sizes(style, wm);
    sizes.size[COL] = Some(inner_i);
    sizes.base[COL] = Some(inner_i);
    // A maximum below the minimum is raised to it (CSS 2 §10.7): `max-height: 50px;
    // min-height: 125px` fills 125px with `repeat(auto-fill, ...)` (WPT
    // grid-auto-repeat-min-max-size-001).
    sizes.size[ROW] = inner_b.or(if ob.max_block != Au::MAX { Some(f(ob.max_block.max(ob.min_block))) } else { None });
    sizes.min[ROW] = if ob.min_block > Au::ZERO { Some(f(ob.min_block)) } else { None };
    sizes.base[ROW] = inner_b;
    let mut grids = Grids { tree, icb: space.initial_containing_block, g: Vec::new() };
    let subaxes = sub.map(|s| s.axes.clone()).unwrap_or_default();
    grids.build(id, sizes, subaxes, None, [COL, ROW], [false, false]);
    let given: [Option<Vec<(f64, f64)>>; 2] = sub.map(|s| s.lines.clone()).unwrap_or_default();

    let lanes = grids.g[0].lanes.filter(|_| sub.is_none());
    let (block_bb, inner_block_final) = if let Some(ga) = lanes {
        grids.lay_lanes(ga, &ob, inner_i, inner_b)
    } else {
        // "1. Run the Grid Item Placement Algorithm" (done in build). "2. Find the size of the
        // grid container" (its inline size is known; its block size comes from the rows). "3.
        // Given the resulting grid container size, run the Grid Sizing Algorithm to size the
        // grid."
        // "First, the track sizing algorithm is used to resolve the sizes of the grid columns."
        let jc = style.justify_content();
        let ac = style.align_content();
        let col_lines = match &given[COL] {
            Some(l) => l.clone(),
            None => {
                let sizes = grids.size_axis(0, COL, Avail::Definite(inner_i), 0.0, INF);
                grids.positions(0, COL, &sizes, inner_i, jc)
            }
        };
        grids.g[0].lines[COL] = Some(col_lines.clone());
        // "Next, the track sizing algorithm resolves the sizes of the grid rows."
        let (min_b, max_b) = (f(ob.min_block), if ob.max_block == Au::MAX { INF } else { f(ob.max_block) });
        let row_avail = match inner_b {
            Some(b) => Avail::Definite(b),
            None => Avail::Indefinite,
        };
        let (row_sizes, content_block) = match &given[ROW] {
            Some(l) => (l.iter().map(|x| x.1).collect::<Vec<f64>>(), l.last().map_or(0.0, |x| x.0 + x.1)),
            None => {
                let mut rs = grids.size_axis(0, ROW, row_avail, min_b, max_b);
                let open = (0..rs.len()).filter(|&t| !grids.g[0].collapsed[ROW][t]).count();
                let mut total = rs.iter().sum::<f64>() + grids.g[0].gap[ROW] * open.saturating_sub(1) as f64;
                // "Then, if the min-content contribution of any grid item has changed based on the
                // row sizes and alignment calculated in step 2, re-resolve the sizes of the grid
                // columns with the new min-content and max-content contributions (once only)."
                // Only items whose inline size depends on the rows can change: orthogonal flows, and
                // items whose block size is a percentage of the row (carried into the inline axis by
                // an aspect ratio inside: WPT grid-item-inline-contribution-002..005).
                let pct = |s: Size| matches!(s, Size::Percent(_) | Size::Calc(..));
                // A foreign item answers for its content: a percentage height inside it (WPT
                // grid-item-inline-contribution-003/005: a canvas `height: 100%` in a stretched div).
                let depends_on_rows = |it: &Item| {
                    it.orth || (it.text.is_none() && {
                        let sz = LogicalSizing::from_style(tree.style(it.id), grids.g[0].wm);
                        pct(sz.block) || pct(sz.min_block) || pct(sz.max_block)
                            || (tree.node(it.id).foreign && crate::host::foreign_sizes_depend_on_block(tree, it.id))
                    })
                };
                if given[COL].is_none() && grids.g[0].items.iter().any(depends_on_rows) {
                    let rl = grids.positions(0, ROW, &rs, inner_b.unwrap_or(total), ac);
                    grids.g[0].lines[ROW] = Some(rl);
                    // The columns are being sized again: an orthogonal item is not stretched into
                    // their old widths, it sizes itself in its rows (WPT
                    // grid-change-fit-content-argument-001).
                    grids.g[0].lines[COL] = None;
                    let sizes = grids.size_axis(0, COL, Avail::Definite(inner_i), 0.0, INF);
                    let cl = grids.positions(0, COL, &sizes, inner_i, jc);
                    let changed = cl != col_lines;
                    grids.g[0].lines[COL] = Some(cl);
                    if changed {
                        rs = grids.size_axis(0, ROW, row_avail, min_b, max_b);
                        total = rs.iter().sum::<f64>() + grids.g[0].gap[ROW] * open.saturating_sub(1) as f64;
                    }
                }
                // Percentage rows were treated as auto while the block size was not known; "then
                // resolve against that resulting grid container size for the purpose of laying out
                // the grid and its items".
                if inner_b.is_none() && has_percent_tracks(&grids.g[0], ROW) {
                    let b = (total).clamp(min_b, max_b.max(min_b));
                    rs = grids.size_axis(0, ROW, Avail::Definite(b), min_b, max_b);
                }
                (rs, total)
            }
        };
        let block_bb = ob.block_bb(au(content_block));
        let inner_block_final = f((block_bb - ob.bp_b).non_negative());
        // "Finally, align the tracks within the grid container according to the 'align-content'
        // and 'justify-content' properties."
        // A percentage row gap with no definite block size to resolve against counted as zero while
        // the rows were sized; "then resolve against the content box when laying out" (css-align-3
        // §8.1; WPT grid-gutters-as-percentage-001).
        if inner_b.is_none() && given[ROW].is_none() && sub.is_none() {
            let lp = style.row_gap();
            if lp.percent.is_some() {
                grids.g[0].gap[ROW] = f(lp.resolve_or_zero(Some(au(inner_block_final))).non_negative());
            }
        }
        let row_lines = match &given[ROW] {
            Some(l) => l.clone(),
            None => grids.positions(0, ROW, &row_sizes, inner_block_final, ac),
        };
        grids.g[0].lines[ROW] = Some(row_lines.clone());
        if sub.is_none() && crate::host::wants_grid_tracks(tree, id) {
            crate::host::give_grid_tracks(tree, id, grids.tracks_of(0));
        }
        (block_bb, inner_block_final)
    };

    // "4. Lay out the grid items into their respective containing blocks. Each grid area's
    // width and height are considered definite for this purpose."
    let mut children: Vec<ChildFragment> = Vec::with_capacity(grids.g[0].items.len());
    let mut found = FoundOutOfFlow::default();
    let shared = grids.shared_baselines();
    for i in 0..grids.g[0].items.len() {
        let cf = grids.layout_item(i, &shared);
        let it = &grids.g[0].items[i];
        if it.text.is_none() && !tree.node(it.id).out_of_flow.borrow().is_empty() {
            found.from_children.push((children.len(), it.id));
        }
        children.push(cf);
    }
    let (first_baseline, last_baseline) = grids.container_baselines(&children, &shared);

    let size = LogicalSize::new(ob.inline_bb, block_bb);
    let border = ob.bm.border.convert(ob.cb_wm, wm);
    let padding = ob.bm.padding.convert(ob.cb_wm, wm);
    // Absolutely positioned children.
    let content = LogicalSize::new(au(inner_i), au(inner_block_final));
    let abspos: Vec<NodeId> = tree.box_children(id).filter(|&c| is_out_of_flow(tree, c)).collect();
    for &c in &abspos {
        found.own.push((c, grids.static_position(c, content)));
    }
    if crate::contain::contains_absolute(tree, id) {
        let lines_now = [grids.g[0].lines[COL].clone().unwrap_or_default(), grids.g[0].lines[ROW].clone().unwrap_or_default()];
        // css-grid-3 §8: in the stacking axis "there exist only two lines": the stacking range's
        // start and end edges.
        let mut lines_now = lines_now;
        if let Some(ga) = lanes {
            let l = &lines_now[1 - ga];
            let st = l.iter().map(|x| x.0).fold(INF, f64::min);
            let en = l.iter().map(|x| x.0 + x.1).fold(0.0, f64::max);
            lines_now[1 - ga] = if l.is_empty() { Vec::new() } else { vec![(st, (en - st).max(0.0))] };
        }
        grids.finish_positioned(id, border, padding, &mut children, found, [&lines_now[COL], &lines_now[ROW]], content);
    } else {
        finish_box(tree, id, wm, size, border, padding, &mut children, found, space.initial_containing_block);
    }

    let bp_own = ob.bm.border_padding().convert(ob.cb_wm, wm);
    let (ms, me) = ob.inline_margins(space, ov, block_bb);
    let fragment = Fragment {
        node: id,
        writing_mode: wm,
        size,
        border,
        padding,
        children,
        first_baseline: first_baseline.map(|b| b + bp_own.block_start),
        last_baseline: last_baseline.map(|b| b + bp_own.block_start),
    };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin: LogicalSides::new(ms, me, ob.margin_bs, ob.margin_be),
        // "A grid container establishes a new grid formatting context ... the margins of the
        // grid container do not collapse with the margins of its contents" (§5.1).
        start_margin: CollapsedMargin::new(ob.margin_bs),
        end_margin: CollapsedMargin::new(ob.margin_be),
        collapses_through: false,
    }
}

impl<S: StyleSource> Grids<'_, S> {
    /// Grid `gi`'s tracks and its items' areas, once both axes are laid out (host.rs).
    fn tracks_of(&self, gi: usize) -> crate::host::GridTracks {
        let g = &self.g[gi];
        let axis = |a: usize| {
            let explicit = g.axes[a].explicit.len();
            crate::host::GridAxisTracks {
                negative_implicit: g.off[a],
                explicit,
                positive_implicit: g.count[a].saturating_sub(g.off[a] + explicit),
                // A subgrid track a wide gap closed has a size below 0 (`ensure_lines`): none for the host.
                tracks: g.lines[a].as_deref().unwrap_or_default().iter().map(|&(s, z)| (au(s), au(z.max(0.0)))).collect(),
                collapsed: g.collapsed[a].clone(),
                names: g.axes[a].names.clone(),
            }
        };
        crate::host::GridTracks {
            columns: axis(COL),
            rows: axis(ROW),
            items: g.items.iter().filter(|it| it.text.is_none()).map(|it| (it.id, it.area)).collect(),
        }
    }
}

fn has_percent_tracks(g: &Grid, a: usize) -> bool {
    let pct = |b: TrackBreadth| matches!(b, TrackBreadth::Length(lp) if lp.has_percent());
    (0..g.count[a]).any(|t| match g.track_size(a, t) {
        TrackSize::Breadth(b) => pct(b),
        TrackSize::MinMax(x, y) => pct(x) || pct(y),
        TrackSize::FitContent(lp) => lp.has_percent(),
    })
}

/// The shared baseline of each row's baseline-sharing groups: (row, last) to the baseline
/// from the row's start (first) or end (last), and each item's own.
#[derive(Default)]
struct Shared {
    group: HashMap<(usize, bool), f64>,
    item: HashMap<usize, BaselineInfo>,
}

impl<'t, S: StyleSource> Grids<'t, S> {
    fn shared_baselines(&mut self) -> Shared {
        let mut sh = Shared::default();
        for i in 0..self.g[0].items.len() {
            if let Some(info) = self.baseline_info(0, i) {
                let e = sh.group.entry((info.row, info.last)).or_insert(f64::MIN);
                *e = e.max(info.b);
                sh.item.insert(i, info);
            }
        }
        sh
    }

    /// Lay out item `i` of the top grid in its area and align it (§10).
    fn layout_item(&mut self, i: usize, shared: &Shared) -> ChildFragment {
        let tree = self.tree;
        let it = self.g[0].items[i].clone();
        let wm = self.g[0].wm;
        let (ci, cw) = self.area_of(0, i, COL).unwrap_or((0.0, 0.0));
        let (bi, bh) = self.area_of(0, i, ROW).unwrap_or((0.0, 0.0));
        let (area_i, area_b) = (au(cw), au(bh));
        if let Some(m) = it.text {
            let frag = Fragment {
                node: it.id,
                writing_mode: wm,
                // An anonymous item stretches in both axes.
                size: LogicalSize::new(area_i, area_b),
                border: LogicalSides::all(Au::ZERO),
                padding: LogicalSides::all(Au::ZERO),
                children: Vec::new(),
                first_baseline: Some(m.baseline),
                last_baseline: Some(m.baseline),
            };
            return ChildFragment { offset: LogicalVec::new(au(ci), au(bi)), fragment: Arc::new(frag), margin: LogicalSides::all(Au::ZERO), in_flow: true };
        }
        let st = tree.style(it.id);
        let parent = tree.style(self.g[0].id);
        let stretch_i = self.stretches(0, i, COL);
        let stretch_b = self.stretches(0, i, ROW);
        let r = if it.child.is_some() {
            self.layout_subgrid(0, i, area_i, Some(area_b))
        } else {
            let mut space = ConstraintSpace::new(wm, area_i, Some(area_b), self.icb);
            space.establishes_bfc = true;
            let mut ov = SizeOverride::NONE;
            // A replaced item stretched inline takes the area's width as its own (its ratio does
            // not narrow it when it is stretched in the block axis too: WPT
            // replaced-alignment-with-aspect-ratio-003).
            if it.orth || (stretch_i && matches!(tree.kind(it.id), NodeKind::Replaced(_))) {
                if stretch_i {
                    ov.inline = Some(self.stretch_target(st, wm, area_i, area_i, COL));
                }
            } else {
                space.inline_sizing = if stretch_i { InlineSizing::Stretch } else { InlineSizing::ShrinkToFit };
            }
            if stretch_b {
                ov.block = Some(self.stretch_target(st, wm, area_b, area_i, ROW));
            }
            let kept = match ov {
                SizeOverride { inline: None, block: Some(b), .. } if stretch_i => self.measured_at(i, cw, b),
                _ => None,
            };
            match kept {
                Some(r) => r,
                None => layout_overridden(tree, it.id, &space, &ov),
            }
        };
        let size = r.fragment.size_in(wm);
        let bm = BoxModel::resolve(st, wm, Some(area_i));
        let own = st.writing_mode();
        let mut margin = LogicalSides::all(Au::ZERO);
        let mut offset = LogicalVec::new(Au::ZERO, Au::ZERO);
        for k in 0..2 {
            let (s_side, e_side, sz, area, start) = if k == COL {
                (LogicalSide::InlineStart, LogicalSide::InlineEnd, size.inline, cw, ci)
            } else {
                (LogicalSide::BlockStart, LogicalSide::BlockEnd, size.block, bh, bi)
            };
            let (m_s, m_e) = (bm.margin.get(s_side), bm.margin.get(e_side));
            let outer = f(sz) + f(m_s.unwrap_or_default()) + f(m_e.unwrap_or_default());
            let free = area - outer;
            // "auto margins in either axis absorb positive free space prior to alignment via
            // the box alignment properties"; "Overflowing grid items resolve their auto margins
            // to zero and overflow as specified by their box alignment properties."
            let (us, ue, pos) = if (m_s.is_none() || m_e.is_none()) && free > 0.0 {
                match (m_s, m_e) {
                    (None, None) => (free / 2.0, free - free / 2.0, free / 2.0),
                    (None, Some(e)) => (free, f(e), free),
                    (Some(s), None) => (f(s), free, f(s)),
                    _ => unreachable!(),
                }
            } else {
                let (s, e) = (f(m_s.unwrap_or_default()), f(m_e.unwrap_or_default()));
                let a = self_alignment(st, parent, k);
                let p = if k == ROW && matches!(a.position, SelfPosition::Baseline | SelfPosition::LastBaseline) {
                    match shared.item.get(&i) {
                        Some(info) => {
                            let top = shared.group[&(info.row, info.last)];
                            if info.last {
                                free - (top - info.b)
                            } else {
                                top - info.b
                            }
                        }
                        None => self_offset(a, free, k, wm, own),
                    }
                } else {
                    self_offset(a, free, k, wm, own)
                };
                (s, e, p + s)
            };
            let (s_au, e_au) = (au(us), au(ue));
            if k == COL {
                margin.inline_start = s_au;
                margin.inline_end = e_au;
                offset.inline = au(start + pos);
            } else {
                margin.block_start = s_au;
                margin.block_end = e_au;
                offset.block = au(start + pos);
            }
        }
        // Relative positioning "takes place after alignment" (§9), its percentages against the
        // grid area, the item's containing block (§9: "the grid area ... acts as the containing
        // block").
        let rel = crate::positioned::relative_offset(st, wm, area_i, Some(area_b));
        offset.inline += rel.inline;
        offset.block += rel.block;
        ChildFragment { offset, fragment: r.fragment, margin, in_flow: true }
    }

    /// Lay out subgrid item `i` of grid `g`, its subgridded axes on this grid's lines.
    fn layout_subgrid(&mut self, g: usize, i: usize, area_i: Au, area_b: Option<Au>) -> LayoutResult {
        let tree = self.tree;
        let it = self.g[g].items[i].clone();
        let c = it.child.expect("a subgrid");
        let wm = self.g[g].wm;
        let mut sub = SubgridIn { axes: [None, None], lines: [None, None] };
        for k in 0..2 {
            if self.g[c].is_subgridded(k) {
                let a = self.g[c].map[k];
                sub.axes[k] = Some(self.parent_axis(g, a, it.area[a], self.g[c].rev[k]));
                if self.g[g].lines[a].is_some() {
                    self.g[c].lines[k] = None;
                    sub.lines[k] = self.ensure_lines(c, k);
                }
            }
        }
        let st = tree.style(it.id);
        let mut space = ConstraintSpace::new(wm, area_i, area_b, self.icb);
        space.establishes_bfc = true;
        // "The subgrid is always stretched in its subgridded dimension(s): the
        // 'align-self'/'justify-self' properties on it are ignored, as are any specified
        // width/height constraints."
        let mut ov = SizeOverride::NONE;
        for k in 0..2 {
            let a = self.g[c].map[k];
            let stretched = self.g[c].is_subgridded(k) || self.stretches(g, i, a);
            if !stretched {
                if a == COL && !it.orth {
                    space.inline_sizing = InlineSizing::ShrinkToFit;
                }
                continue;
            }
            // In a subgridded axis min and max sizes are ignored too ("any specified
            // width/height constraints"; WPT subgrid-stretch: max-height, min-width...).
            let fill = |area: Au| {
                if self.g[c].is_subgridded(k) {
                    self.stretch_fill(st, wm, area, area_i, a)
                } else {
                    self.stretch_target(st, wm, area, area_i, a)
                }
            };
            match (a, area_b) {
                (COL, _) => ov.inline = Some(fill(area_i)),
                (_, Some(b)) => ov.block = Some(fill(b)),
                _ => {}
            }
        }
        tree.layouts_done.set(tree.layouts_done.get() + 1);
        layout_grid_in(tree, it.id, &space, &ov, Some(&sub))
    }

    /// §10.7 Grid Container Baselines, from the content box's block-start.
    fn container_baselines(&self, children: &[ChildFragment], shared: &Shared) -> (Option<Au>, Option<Au>) {
        let g = &self.g[0];
        let wm = g.wm;
        if g.items.is_empty() {
            return (None, None);
        }
        // "Grid-modified document order (grid order) is the order in which grid items are
        // encountered when traversing the grid's grid cells."
        let mut order: Vec<usize> = (0..g.items.len()).collect();
        order.sort_by_key(|&i| (g.items[i].area[ROW].0, g.items[i].area[COL].0, i));
        let baseline_of = |i: usize, last: bool| -> Au {
            let c = &children[i];
            let b = c.fragment.size_in(wm).block;
            let fr = &c.fragment;
            let own = if fr.writing_mode.is_orthogonal_to(wm) {
                None
            } else if last {
                fr.last_baseline
            } else {
                fr.first_baseline
            };
            let v = match own {
                Some(x) if fr.writing_mode.physical_side(LogicalSide::BlockStart) == wm.physical_side(LogicalSide::BlockStart) => x,
                Some(x) => b - x,
                None => b,
            };
            c.offset.block + v
        };
        let pick = |last: bool| -> Option<Au> {
            // "the first (block-start-most) non-empty track"; "any grid item that spans
            // multiple tracks is ignored if it's span does not start in the indicated track".
            let row = if last { g.items.iter().map(|it| it.area[ROW].1).max()? - 1 } else { g.items.iter().map(|it| it.area[ROW].0).min()? };
            let in_row: Vec<usize> = order.iter().copied().filter(|&i| if last { g.items[i].area[ROW].1 - 1 == row } else { g.items[i].area[ROW].0 == row }).collect();
            // "1. If any grid items intersecting the first ... non-empty track participate in
            // first baseline alignment ... generate a baseline set from their shared alignment
            // baseline". "2. Otherwise, if any ... participate in last baseline alignment".
            for want_last in [last, !last] {
                if let Some(&i) = in_row.iter().find(|&&i| shared.item.get(&i).is_some_and(|x| x.last == want_last)) {
                    return Some(baseline_of(i, want_last));
                }
            }
            // "3. Otherwise, if any grid items intersecting that track have a baseline set in
            // the relevant axis at all, take the baseline set from the first such grid item in
            // grid order." "4. Otherwise, if there are any grid items at all, synthesize a
            // baseline set from the first grid item in grid order."
            let has = |i: usize| {
                let fr = &children[i].fragment;
                !fr.writing_mode.is_orthogonal_to(wm) && if last { fr.last_baseline.is_some() } else { fr.first_baseline.is_some() }
            };
            let pool: Vec<usize> = if last { in_row.iter().rev().copied().collect() } else { in_row.clone() };
            if let Some(&i) = pool.iter().find(|&&i| has(i)) {
                return Some(baseline_of(i, last));
            }
            let first = if last { *order.last()? } else { order[0] };
            Some(baseline_of(first, last))
        };
        (pick(false), pick(true))
    }

    /// The static position of an absolutely positioned child (§10.2): "as if it were the
    /// sole grid item in a grid area whose edges coincide with the content edges of the grid
    /// container", aligned by its `justify-self` / `align-self`. The corner of its margin box
    /// at the inline-start and block-start sides, from the content box.
    fn static_position(&self, c: NodeId, content: LogicalSize) -> LogicalVec {
        let tree = self.tree;
        let wm = self.g[0].wm;
        let st = tree.style(c);
        let parent = tree.style(self.g[0].id);
        let mut space = ConstraintSpace::new(wm, content.inline, Some(content.block), self.icb);
        space.inline_sizing = InlineSizing::ShrinkToFit;
        space.establishes_bfc = true;
        let r = layout_block_level(tree, c, &space);
        let size = r.fragment.size_in(wm);
        let bm = BoxModel::resolve(st, wm, Some(content.inline));
        let own = st.writing_mode();
        let mut v = [0.0; 2];
        for k in 0..2 {
            let (sz, area, s, e) = if k == COL {
                (size.inline, content.inline, bm.margin.inline_start, bm.margin.inline_end)
            } else {
                (size.block, content.block, bm.margin.block_start, bm.margin.block_end)
            };
            let outer = f(sz) + f(s.unwrap_or_default()) + f(e.unwrap_or_default());
            v[k] = self_offset(self_alignment(st, parent, k), f(area) - outer, k, wm, own);
        }
        LogicalVec::new(au(v[0]), au(v[1]))
    }

    /// A positioned grid container: the absolutely positioned boxes found here go to "the
    /// grid area determined by its grid-placement properties" (§10.1); the fixed ones go on up.
    #[allow(clippy::too_many_arguments)]
    fn finish_positioned(
        &self,
        id: NodeId,
        border: LogicalSides<Au>,
        padding: LogicalSides<Au>,
        children: &mut Vec<ChildFragment>,
        found: FoundOutOfFlow,
        lines: [&Vec<(f64, f64)>; 2],
        content: LogicalSize,
    ) {
        let tree = self.tree;
        let wm = self.g[0].wm;
        let node = tree.node(id);
        // The entries as positioned.rs keeps them: points from the border box's top-left.
        let bp = LogicalSides::new(
            border.inline_start + padding.inline_start,
            border.inline_end + padding.inline_end,
            border.block_start + padding.block_start,
            border.block_end + padding.block_end,
        );
        let bp_phys = bp.to_physical(wm);
        let content_origin = PhysicalPoint::new(bp_phys.left, bp_phys.top);
        let content_phys = content.to_physical(wm);
        let mut entries: Vec<OutOfFlow> = Vec::new();
        for (n, v) in found.own {
            let fixed = tree.style(n).position() == Position::Fixed;
            let p = LogicalRect::new(v, LogicalSize::new(Au::ZERO, Au::ZERO)).to_physical(wm, content_phys).origin;
            entries.push(OutOfFlow { node: n, fixed, point: PhysicalPoint::new(content_origin.x + p.x, content_origin.y + p.y), static_wm: wm });
        }
        for (i, child) in found.from_children {
            let c = &children[i];
            let at = LogicalRect::new(c.offset, c.fragment.size_in(wm)).to_physical(wm, content_phys).origin;
            let at = PhysicalPoint::new(content_origin.x + at.x, content_origin.y + at.y);
            for o in tree.node(child).out_of_flow.borrow().iter() {
                entries.push(OutOfFlow { point: PhysicalPoint::new(o.point.x + at.x, o.point.y + at.y), ..*o });
            }
        }
        let mut up = Vec::new();
        // A grid that contains fixed boxes too (a transform, layout containment: contain.rs)
        // places them in their areas as it does absolute ones (css-grid-2 §10.1: "an absolutely
        // positioned element's containing block is generated by a grid container"), and those
        // its children hand back come round again.
        let take_fixed = crate::contain::contains_fixed(tree, id);
        // The anchors (anchor.rs): the grid's fragments and the positioned boxes placed so far,
        // from its padding box, gathered once when a box first uses them; each area's
        // containing block finds them moved into its own frame.
        let border_phys = border.to_physical(wm);
        let grid_frame = crate::anchor::Frame {
            wm,
            start: LogicalVec::new(padding.inline_start, padding.block_start),
            padding: LogicalSize::new(content.inline + padding.inline_sum(), content.block + padding.block_sum()).to_physical(wm),
        };
        let mut anchor_cell = std::cell::OnceCell::new();
        let mut work = entries;
        work.reverse();
        while let Some(e) = work.pop() {
            if e.fixed && !take_fixed {
                up.push(e);
                continue;
            }
            // The area in the content box's logical coordinates; `auto` lines are the padding
            // edges: "an auto value for a grid-placement property contributes a special line to
            // the placement whose position is that of the corresponding padding edge of the
            // grid container".
            let st = tree.style(e.node);
            let mut start = [0.0; 2];
            let mut end = [0.0; 2];
            for k in 0..2 {
                let (s, en) = if k == COL { (st.grid_column_start(), st.grid_column_end()) } else { (st.grid_row_start(), st.grid_row_end()) };
                let (ps, pe) = if k == COL { (padding.inline_start, padding.inline_end) } else { (padding.block_start, padding.block_end) };
                let csz = f(if k == COL { content.inline } else { content.block });
                let (a, b) = self.abspos_lines(k, &s, &en);
                let l = lines[k];
                start[k] = match a {
                    Some(t) if t < l.len() => l[t].0,
                    Some(_) => l.last().map_or(0.0, |x| x.0 + x.1),
                    None => -f(ps),
                };
                end[k] = match b {
                    Some(0) => l.first().map_or(0.0, |x| x.0),
                    Some(t) if t <= l.len() => l[t - 1].0 + l[t - 1].1,
                    _ => csz + f(pe),
                };
                if end[k] < start[k] {
                    end[k] = start[k];
                }
            }
            let area = LogicalRect::new(
                LogicalVec::new(au(start[COL]), au(start[ROW])),
                LogicalSize::new(au(end[COL] - start[COL]), au(end[ROW] - start[ROW])),
            );
            let area_phys = area.to_physical(wm, content_phys);
            let cb = ContainingBlock {
                wm,
                padding_size: area.size,
                origin: PhysicalPoint::new(content_origin.x + area_phys.origin.x, content_origin.y + area_phys.origin.y),
                content_start: LogicalVec::new(-area.start.inline, -area.start.block),
                icb: self.icb,
            };
            // A fixed box taken here is laid out as an absolute one in its area; the fixed
            // boxes under it come back in `more`.
            let kids: &[ChildFragment] = children;
            let anchors = || crate::anchor::AnchorMap::build(tree, kids, grid_frame, None);
            let at = PhysicalPoint::new(border_phys.left - cb.origin.x, border_phys.top - cb.origin.y);
            let base: crate::anchor::AnchorBase = (&anchor_cell, &anchors, at);
            let (placed, more) = crate::positioned::place_in_containing_block_with(tree, vec![OutOfFlow { fixed: false, ..e }], &cb, false, Some(base));
            if let Some(m) = anchor_cell.get_mut() {
                for p in &placed {
                    m.add_child(tree, p, grid_frame, true);
                }
            }
            children.extend(placed);
            for m in more.into_iter().rev() {
                if take_fixed {
                    work.push(m);
                } else {
                    up.push(m);
                }
            }
        }
        *node.out_of_flow.borrow_mut() = up;
    }

    /// An absolutely positioned box's lines in the top grid's axis `k` (0-based line
    /// indices of the implicit grid), `None` for an `auto` line (§10.1): "If a grid-placement
    /// property refers to a non-existent line either by explicitly specifying such a line or
    /// by spanning outside of the existing implicit grid, it is instead treated as specifying
    /// auto". "If the placement only contains a grid span, replace it with the two auto lines
    /// in that axis."
    fn abspos_lines(&self, k: usize, s: &GridLine, e: &GridLine) -> (Option<usize>, Option<usize>) {
        let g = &self.g[0];
        let def = &g.axes[k];
        let to_idx = |line: i32| -> Option<usize> {
            let v = line - 1 + g.off[k] as i32;
            if v < 0 || v as usize > g.count[k] {
                None
            } else {
                Some(v as usize)
            }
        };
        let a = def.line(s, true);
        let b = def.line(e, false);
        match (a, b) {
            (Some(a), Some(b)) => {
                let (a, b) = if a > b { (b, a) } else { (a, b) };
                if a == b {
                    (to_idx(a), None)
                } else {
                    (to_idx(a), to_idx(b))
                }
            }
            (Some(a), None) => match e {
                GridLine::Span(n, None) => (to_idx(a), to_idx(a + *n as i32)),
                GridLine::Span(n, Some(name)) => (to_idx(a), to_idx(def.span_named(a, *n, name, true))),
                _ => (to_idx(a), None),
            },
            (None, Some(b)) => match s {
                GridLine::Span(n, None) => (to_idx(b - *n as i32), to_idx(b)),
                GridLine::Span(n, Some(name)) => (to_idx(def.span_named(b, *n, name, false)), to_idx(b)),
                _ => (None, to_idx(b)),
            },
            (None, None) => (None, None),
        }
    }
}

// ---------------------------------------------------------------------------------------
// Intrinsic sizes.
// ---------------------------------------------------------------------------------------

/// The min-content and max-content inline sizes of a grid container's content box: "the sum
/// of the grid container's track sizes (including gutters) in the appropriate axis, when the
/// grid is sized under a max-content constraint (min-content constraint)" (§5.2).
pub(crate) fn intrinsic_grid_sizes<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> IntrinsicSizes {
    intrinsic_grid_sizes_in(tree, id, None)
}

/// Whether a grid's rows are its parent's (`grid-template-rows: subgrid`).
pub(crate) fn rows_subgridded<S: StyleSource>(style: &S) -> bool {
    matches!(style.grid_template_rows(), GridTemplate::Subgrid(_))
}

/// The same for a grid whose rows are its parent's and whose area there is `rows` tall (an
/// estimate, §12.1), when it is sized as an item of the parent's other axis: its rows' space
/// is that area, which its orthogonal items size themselves in (WPT standalone-axis-size-012).
pub(crate) fn intrinsic_grid_sizes_in<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, rows: Option<f64>) -> IntrinsicSizes {
    let style = tree.style(id);
    let wm = style.writing_mode();
    let mut sizes = style_sizes(style, wm);
    if let Some(r) = rows.filter(|_| subgrid_axes(style)[ROW]) {
        sizes.base[ROW] = Some(r);
    }
    // The initial containing block the tree was last laid out in: an orthogonal item sizes
    // itself in it when its rows are not definite (css-writing-modes-4 §7.3), never in 0 x 0
    // (WPT grid-size-with-orthogonal-child-001: each word on a line of its own).
    let mut grids = Grids { tree, icb: tree.initial_containing_block(), g: Vec::new() };
    grids.build(id, sizes, [None, None], None, [COL, ROW], [false, false]);
    let mut out = [0.0; 2];
    let width = |grids: &Grids<S>, s: &[f64]| {
        let open = (0..s.len()).filter(|&t| !grids.g[0].collapsed[COL][t]).count();
        s.iter().sum::<f64>() + grids.g[0].gap[COL] * open.saturating_sub(1) as f64
    };
    let block = grids.g[0].definite[ROW];
    // A brick-wall grid lanes container (rows in its grid axis): its inline size is its stacking
    // range (css-grid-3 §5), its items at their max-content inline sizes.
    if grids.g[0].lanes == Some(ROW) {
        let n = grids.g[0].items.len();
        let auto = [Track::new(TrackSize::AUTO, None)];
        let mut widths = Vec::with_capacity(n);
        for k in 0..n {
            let fl = Flat { g: 0, i: k, k: COL, start: 0, end: 1, ex: (0.0, 0.0), empty: false };
            widths.push((0.0, grids.contrib(&fl, &auto, 0.0).max_content.max(0.0)));
        }
        grids.g[0].lines[COL] = Some(widths);
        let rs = grids.size_axis(0, ROW, block.map_or(Avail::Indefinite, Avail::Definite), 0.0, INF);
        let open = (0..rs.len()).filter(|&t| !grids.g[0].collapsed[ROW][t]).count();
        let total = rs.iter().sum::<f64>() + grids.g[0].gap[ROW] * open.saturating_sub(1) as f64;
        let inner = block.unwrap_or(total);
        grids.g[0].lines[ROW] = Some(grids.positions(0, ROW, &rs, inner, style.align_content()));
        let end = grids.fill_lanes(ROW, inner);
        return IntrinsicSizes::new(au(end), au(end));
    }
    for (j, avail) in [Avail::MinContent, Avail::MaxContent].into_iter().enumerate() {
        let mut s = grids.size_axis(0, COL, avail, 0.0, INF);
        // §12.1: "the track sizing algorithm resolves the sizes of the grid rows", then "if the
        // min-content contribution of any grid item has changed based on the row sizes ...
        // the track sizing algorithm resizes the grid columns": an orthogonal item sizes itself
        // in the rows it is given (WPT grid-change-fit-content-argument-001: a vertical item
        // in a `fit-content(100px)` row of a `width: fit-content` grid).
        if grids.g[0].items.iter().any(|it| it.orth) && !subgrid_axes(style)[ROW] && grids.g[0].lanes.is_none() {
            let w = width(&grids, &s);
            grids.g[0].lines[COL] = Some(grids.positions(0, COL, &s, w, ContentAlignment::default()));
            let row_avail = block.map_or(Avail::Indefinite, Avail::Definite);
            let rs = grids.size_axis(0, ROW, row_avail, 0.0, INF);
            let open = (0..rs.len()).filter(|&t| !grids.g[0].collapsed[ROW][t]).count();
            let total = rs.iter().sum::<f64>() + grids.g[0].gap[ROW] * open.saturating_sub(1) as f64;
            // With its own `align-content`: a definite height's free space spreads the rows apart
            // (WPT grid-content-distribution-must-account-for-track-sizing-002).
            grids.g[0].lines[ROW] = Some(grids.positions(0, ROW, &rs, block.unwrap_or(total), style.align_content()));
            // The columns are being sized again: no item is stretched into their old widths.
            grids.g[0].lines[COL] = None;
            s = grids.size_axis(0, COL, avail, 0.0, INF);
            grids.g[0].lines = [None, None];
        }
        out[j] = width(&grids, &s);
    }
    IntrinsicSizes::new(au(out[0]), au(out[1].max(out[0])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(min: MinFn, max: MaxFn) -> Track {
        Track { min, max, base: 0.0, limit: INF, grow_inf: false, planned: 0.0, touched: false, collapsed: false }
    }

    #[test]
    fn water_fill_freezes_tracks_at_their_limits() {
        let mut inc = vec![0.0; 3];
        let left = water_fill(&[10.0, 100.0, 100.0], &[1.0; 3], 90.0, &mut inc);
        assert_eq!(left, 0.0);
        assert_eq!(inc, vec![10.0, 40.0, 40.0]);
        let mut inc = vec![0.0; 2];
        let left = water_fill(&[10.0, 20.0], &[1.0; 2], 50.0, &mut inc);
        assert_eq!((left, inc), (20.0, vec![10.0, 20.0]));
    }

    #[test]
    fn peter_salas_example_grows_only_the_second_track() {
        // §11.5 "Why does the infinitely growable flag exist?": two auto tracks; item 1 in
        // track 1 (min = max = 10), item 2 spans both (min 30, max 100): "we get the second
        // result" - growth limits [10, 90].
        let mut tracks = vec![t(MinFn::MinContent, MaxFn::MaxContent), t(MinFn::MinContent, MaxFn::MaxContent)];
        let items = [
            SItem { start: 0, end: 1, c: Contrib { minimum: 10.0, min_content: 10.0, max_content: 10.0 } },
            SItem { start: 0, end: 2, c: Contrib { minimum: 30.0, min_content: 30.0, max_content: 100.0 } },
        ];
        let mut s = Sizer { tracks: &mut tracks, gap: 0.0, avail: Avail::Indefinite };
        s.init();
        s.resolve_intrinsic(&items);
        assert_eq!((s.tracks[0].base, s.tracks[1].base), (10.0, 20.0));
        assert_eq!((s.tracks[0].limit, s.tracks[1].limit), (10.0, 90.0));
    }

    #[test]
    fn find_fr_treats_tracks_whose_base_is_larger_as_inflexible() {
        let mut tracks = vec![t(MinFn::Auto, MaxFn::Fr(1.0)), t(MinFn::Auto, MaxFn::Fr(1.0)), t(MinFn::Fixed(50.0), MaxFn::Fixed(50.0))];
        tracks[0].base = 200.0;
        tracks[2].base = 50.0;
        let s = Sizer { tracks: &mut tracks, gap: 0.0, avail: Avail::Definite(300.0) };
        // 300 - 50 = 250 over 2 fr is 125 < 200: track 0 is inflexible, then 50 for one fr.
        assert_eq!(s.find_fr(0..3, 300.0), 50.0);
    }

    #[test]
    fn occupancy_merges_and_skips() {
        let mut o = Occupancy::default();
        o.occupy((0, 1), (0, 2));
        o.occupy((0, 1), (2, 4));
        assert_eq!(o.row(0), &[(0, 4)]);
        o.occupy((0, 1), (6, 7));
        assert_eq!(o.first_fit((0, 1), 0, 2, Some(10)), Some(4));
        assert_eq!(o.first_fit((0, 1), 0, 3, Some(10)), Some(7));
        assert_eq!(o.first_fit((0, 1), 0, 4, Some(10)), None);
        assert!(!o.is_full(0, 7));
        o.occupy((0, 1), (4, 6));
        assert!(o.is_full(0, 7));
    }

    #[test]
    fn areas_parse_and_reject_non_rectangles() {
        let a = GridAreas::parse(&["a a b", "c c b", ". . b"]).unwrap();
        assert_eq!((a.rows, a.columns, a.areas.len()), (3, 3, 3));
        assert!(GridAreas::parse(&["a b a"]).is_none());
        assert!(GridAreas::parse(&["a a", "a"]).is_none());
        assert!(GridAreas::parse(&["a a", "b a"]).is_none());
    }
}
