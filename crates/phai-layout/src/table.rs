//! Table layout (CSS 2.2 §17, css-tables-3), written from the specifications' text; each step
//! quotes the line it follows.
//!
//! The box tree: `fix_up_tables` makes the anonymous table objects (css-tables-3 §2.2.1, CSS
//! 2.2 §17.2.1: missing tables, rows and cells, white space between table parts left out) as
//! real boxes, once the host has built its tree. Layout also takes a tree that was not fixed
//! up: cells straight in a table or a row group sit in an anonymous row of their own, and a
//! box that should have been wrapped in an anonymous cell is laid out as the cell itself.
//!
//! A table is one box here: its fragment is the table wrapper box (captions and the table grid
//! box; css-tables-3 §2.1.1 "table wrapper box"), with the grid's border and padding as its own.
//! So with top captions the content box the children are placed from starts above the grid: a
//! top caption sits at a negative block offset, the grid below it. Row groups, rows, columns and
//! column groups get fragments (css-tables-3 §4.7 gives each "the rectangle"); a cell's fragment
//! is a child of its row's (of its row group's or the table's when those are anonymous).
//!
//! The steps (css-tables-3 §4.2, "Table layout algorithm"): the grid (`build`, the HTML table
//! processing model with rowspans kept in their row group, then track merging), collapsed
//! borders (`collapse_borders`, CSS 2.2 §17.6.2.1), column measures (`measure`, css-tables-3
//! §4.6.3), the table width (§4.7.1), width distribution (§4.7.3, and the fixed-mode rules), row
//! layout with baselines and rowspans (§4.8.2), height distribution (§4.8.5), then the boxes'
//! places (§4.9), with `visibility: collapse` tracks taking no room.
//!
//! What browsers do beyond the text, done the same here: columns past the last cell that no
//! `col` gives a width are left out (WPT css-tables column-track-merging.html); a percentage
//! column grows the table's max-content width so that the percentage can be met; rowspans stop
//! at the end of their row group. Where the draft and WPT's tests (css-tables/tentative, which
//! the browsers meet) differ, WPT is followed, and where neither decides, the browsers: a
//! rowspan's height and the table's extra height (by sections), `border-spacing` along the
//! table's own axes, margins between captions, a fixed table's `col` width and percentages,
//! `calc()` widths of a length and a percentage, collapsed tracks' spacing and boxes. Each is
//! written where it is done; docs/chrome-check.md lists them with the draft's text.
//!
//! Fragmentation (css-tables-3 §8: rows as parallel flows, repeated headers and footers) is in
//! fragment_break.rs. A positioned cell is laid out again at its final size, the containing
//! block of its absolutely positioned boxes.
//!
//! `border-image` takes no part here: it changes no size (it paints over the border area, its
//! outset is ink overflow), and css-backgrounds-3 §6.1 has `border-image-source` apply to "All
//! elements, except internal table elements when border-collapse is collapse", a rule for the
//! host that paints.

use std::sync::Arc;

use crate::block::{layout_block_level, layout_overridden, solve_inline_margins, CollapsedMargin, LayoutResult, SizeOverride};
use crate::constraint::{ConstraintSpace, InlineSizing};
use crate::fragment::{ChildFragment, Fragment};
use crate::geom::{Au, LogicalSides, LogicalSize, LogicalVec, PhysicalPoint, PhysicalSize, WritingMode};
use crate::positioned::{finish_box, relative_offset, FoundOutOfFlow};
use crate::sizing::{clamp, intrinsic_content_sizes, intrinsic_contribution, to_border_box, AxisContext, BoxModel, IntrinsicSizes, LogicalSizing};
use crate::style::{
    BorderCollapse, BorderStyle, DisplayInner, DisplayOuter, EmptyCells, Float, StyleSource, Size, Style, TableLayout,
    TablePart, Visibility,
};
use crate::text::{VerticalAlign, WhiteSpaceCollapse};
use crate::tree::{BoxTree, NodeId, NodeKind};

/// "If colspan ... is greater than 1000, let it be 1000 instead" (HTML, the table processing
/// model).
const MAX_COLSPAN: u32 = 1000;
/// "If rowspan ... is greater than 65534, let it be 65534 instead".
const MAX_ROWSPAN: u32 = 65534;

fn f(a: Au) -> f64 {
    a.0 as f64
}

fn au(v: f64) -> Au {
    if v >= i32::MAX as f64 {
        Au::MAX
    } else if v <= 0.0 {
        Au::ZERO
    } else {
        Au::from_raw_f64(v)
    }
}

/// Values in app units (as f64) to `Au`, rounding the running total so that the parts add up
/// to the rounded whole.
fn to_au(v: &[f64]) -> Vec<Au> {
    let mut acc: f64 = 0.0;
    let mut prev: i64 = 0;
    v.iter()
        .map(|x| {
            acc += x.max(0.0);
            let r = acc.round() as i64;
            let out = (r - prev).clamp(0, i32::MAX as i64);
            prev = r;
            Au(out as i32)
        })
        .collect()
}

/// The table part a box is. "Please note that the 'float' and 'position' properties sometimes
/// affect the computed value of 'display'. When those properties are used on what should have
/// been table internal boxes, they switch to block instead." (css-tables-3 §2.2.1)
pub(crate) fn part_of<S: StyleSource>(style: &S) -> TablePart {
    let p = style.table_part();
    if p != TablePart::None && (style.position().is_out_of_flow() || style.float() != Float::None) {
        TablePart::None
    } else {
        p
    }
}

fn is_table_root<S: StyleSource>(style: &S) -> bool {
    part_of(style) == TablePart::None && style.display_inner() == DisplayInner::Table
}

/// A run of text that holds only white space (css-text-3 §4.1's space, tab, segment breaks
/// and form feed).
fn is_white_space<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    matches!(tree.kind(id), NodeKind::Run) && tree.text(id).chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}'))
}

/// "table-non-root box or element: A proper table child, or a table-cell box."
fn is_table_non_root<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    part_of(tree.style(id)) != TablePart::None
}

// ---------------------------------------------------------------------------------------
// Fixup (css-tables-3 §2.2.1)
// ---------------------------------------------------------------------------------------

/// The anonymous boxes the fixup makes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnonymousTableBox {
    Table,
    InlineTable,
    Row,
    Cell,
}

/// A style that can make the style of an anonymous table box: "the anonymous boxes created for
/// fixup purposes do not receive any specific or default styling, except where otherwise
/// mentioned" (css-tables-3 §2.2.2): they inherit what is inherited from their parent and take
/// the initial value of everything else.
pub trait TableFixupStyle: StyleSource + Sized {
    fn anonymous_table_box(parent: &Self, kind: AnonymousTableBox) -> Self;
}

impl TableFixupStyle for Style {
    fn anonymous_table_box(parent: &Style, kind: AnonymousTableBox) -> Style {
        let mut inline = parent.inline.clone();
        // `vertical-align` is not inherited.
        inline.vertical_align = VerticalAlign::Baseline;
        let mut s = Style {
            writing_mode: parent.writing_mode,
            visibility: parent.visibility,
            inline,
            border_collapse: parent.border_collapse,
            border_spacing: parent.border_spacing,
            caption_side: parent.caption_side,
            empty_cells: parent.empty_cells,
            orphans: parent.orphans,
            widows: parent.widows,
            ..Style::default()
        };
        match kind {
            AnonymousTableBox::Table => s.display_inner = DisplayInner::Table,
            AnonymousTableBox::InlineTable => {
                s.display_inner = DisplayInner::Table;
                s.display_outer = DisplayOuter::Inline;
            }
            AnonymousTableBox::Row => s.table_part = TablePart::Row,
            AnonymousTableBox::Cell => s.table_part = TablePart::Cell,
        }
        s
    }
}

/// What a parent's children must be.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Holder {
    TableRoot,
    RowGroup,
    Row,
    /// Columns and column groups: their children are discarded (left to layout to skip).
    Track,
    Other,
}

fn holder<S: StyleSource>(style: &S) -> Holder {
    if is_table_root(style) {
        return Holder::TableRoot;
    }
    match part_of(style) {
        p if p.is_row_group() => Holder::RowGroup,
        TablePart::Row => Holder::Row,
        TablePart::Column | TablePart::ColumnGroup => Holder::Track,
        _ => Holder::Other,
    }
}

/// Make the anonymous table objects of css-tables-3 §2.2.1 under `root` (the whole subtree),
/// as boxes in the tree; returns the boxes made. Run it after building or changing the tree:
/// a tree already fixed up is left as it is, so it may run again. Linear in the boxes.
///
/// "Remove irrelevant boxes": white space between table parts stays in the tree and layout
/// skips it; the children of columns and column groups too. "Generate missing child wrappers"
/// and "Generate missing parents" make rows, cells and tables. The table wrapper box is the
/// table's own box (module docs).
///
/// The children of a `display: contents` box are its parent's ("the element's children ...
/// as if they replaced the element", css-display-3 §2.5): a run that holds them is wrapped
/// where they are, in the `contents` box when they all are in it (and the wrapper inherits
/// from it, WPT css-tables display-contents-001), else in the nearest box holding them all,
/// after what of the first `contents` box is not in the run.
pub fn fix_up_tables<S: TableFixupStyle>(tree: &mut BoxTree<S>, root: NodeId) -> Vec<NodeId> {
    let mut made = Vec::new();
    let mut stack = vec![root];
    while let Some(p) = stack.pop() {
        if !matches!(tree.kind(p), NodeKind::Container) {
            continue;
        }
        let h = holder(tree.style(p));
        let kids = logical_children(tree, p);
        let runs = wrap_runs(tree, h, tree.style(p), &kids);
        if !runs.is_empty() && tree.children(p).iter().any(|&c| is_contents(tree, c)) {
            for (s, e, kind) in runs {
                made.push(wrap_logical(tree, p, &kids[s..e], kind));
            }
        } else if !runs.is_empty() {
            let mut regroup = Vec::with_capacity(runs.len());
            for (s, e, kind) in runs {
                let style = S::anonymous_table_box(tree.style(p), kind);
                let w = tree.add_container(style);
                made.push(w);
                regroup.push((s, e, w));
            }
            tree.regroup_children(p, &regroup);
        }
        if h == Holder::Track {
            continue;
        }
        for &c in logical_children(tree, p).iter().rev() {
            if tree.style(c).display_box() != crate::style::DisplayBox::None {
                stack.push(c);
            }
        }
    }
    made
}

fn is_contents<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    matches!(tree.kind(id), NodeKind::Container) && tree.style(id).display_box() == crate::style::DisplayBox::Contents
}

/// `p`'s children with every `display: contents` box replaced by its own, in order.
fn logical_children<S: StyleSource>(tree: &BoxTree<S>, p: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![(p, 0usize)];
    while let Some((n, i)) = stack.pop() {
        let ch = tree.children(n);
        if i < ch.len() {
            stack.push((n, i + 1));
            if is_contents(tree, ch[i]) {
                stack.push((ch[i], 0));
            } else {
                out.push(ch[i]);
            }
        }
    }
    out
}

/// Wrap `run`, consecutive among `p`'s logical children, in an anonymous box of `kind`: in
/// the nearest box holding all of it (`p` or a `contents` box inside), at the place of its
/// first box (after the `contents` box that holds it, when that keeps boxes before it).
fn wrap_logical<S: TableFixupStyle>(tree: &mut BoxTree<S>, p: NodeId, run: &[NodeId], kind: AnonymousTableBox) -> NodeId {
    let up = |tree: &BoxTree<S>, mut n: NodeId| {
        let mut chain = Vec::new();
        while n != p {
            let q = tree.parent(n).expect("inside p");
            chain.push((q, n));
            n = q;
        }
        chain
    };
    let first = up(tree, run[0]);
    let last = up(tree, *run.last().expect("a run"));
    // The nearest holder of both ends (the chains are as deep as `contents` boxes nest).
    let (holder, top) = *first.iter().find(|(q, _)| last.iter().any(|(l, _)| l == q)).expect("p holds both");
    let at = tree.children(holder).iter().position(|&c| c == top).expect("a child");
    let w = tree.add_container(S::anonymous_table_box(tree.style(holder), kind));
    tree.gather(run, w);
    let at = if tree.parent(top) == Some(holder) { at + 1 } else { at };
    tree.insert_child(holder, at, w);
    w
}

/// The runs of `kids` to wrap, with the kind of their wrapper.
fn wrap_runs<S: StyleSource>(tree: &BoxTree<S>, h: Holder, ps: &S, kids: &[NodeId]) -> Vec<(usize, usize, AnonymousTableBox)> {
    use crate::style::DisplayBox;
    let live = |i: usize| tree.style(kids[i]).display_box() != DisplayBox::None;
    let mut runs = Vec::new();
    match h {
        Holder::Track => {}
        Holder::TableRoot | Holder::RowGroup | Holder::Row => {
            // "An anonymous table-row box must be generated around each sequence of consecutive
            // children of a table-root box which are not proper table child boxes." / "... of a
            // table-row-group box which are not table-row boxes." / "An anonymous table-cell
            // box must be generated around each sequence of consecutive children of a
            // table-row box which are not table-cell boxes."
            let fits = |c: NodeId| {
                let p = part_of(tree.style(c));
                match h {
                    Holder::TableRoot => p.is_proper_table_child(),
                    Holder::RowGroup => p == TablePart::Row,
                    _ => p == TablePart::Cell,
                }
            };
            let kind = if h == Holder::Row { AnonymousTableBox::Cell } else { AnonymousTableBox::Row };
            // Live siblings, white space skipped, for the white-space rules.
            let n = kids.len();
            let mut prev_solid: Vec<Option<usize>> = vec![None; n];
            let mut last = None;
            for i in 0..n {
                prev_solid[i] = last;
                if live(i) && !is_white_space(tree, kids[i]) {
                    last = Some(i);
                }
            }
            let mut next_solid: Vec<Option<usize>> = vec![None; n];
            let mut last = None;
            for i in (0..n).rev() {
                next_solid[i] = last;
                if live(i) && !is_white_space(tree, kids[i]) {
                    last = Some(i);
                }
            }
            // "Anonymous inline boxes which contain only white space and are between two
            // immediate siblings each of which is a table-non-root box", and those that "are
            // the first and/or last child of a tabular container whose immediate sibling, if
            // any, is a table-non-root box": discarded.
            let discarded = |i: usize| {
                let ok = |s: Option<usize>| s.is_none_or(|j| is_table_non_root(tree, kids[j]));
                ok(prev_solid[i]) && ok(next_solid[i])
            };
            let mut start: Option<usize> = None;
            let mut end = 0;
            for i in 0..n {
                if !live(i) {
                    continue;
                }
                let c = kids[i];
                let content = if is_white_space(tree, c) { !discarded(i) } else { !fits(c) };
                if content {
                    if start.is_none() {
                        start = Some(i);
                    }
                    end = i + 1;
                } else if let Some(s) = start.take() {
                    runs.push((s, end, kind));
                }
            }
            if let Some(s) = start {
                runs.push((s, end, kind));
            }
        }
        Holder::Other => {
            // "An anonymous table-row box must be generated around each sequence of consecutive
            // table-cell boxes whose parent is not a table-row." "An anonymous table or
            // inline-table box must be generated around each sequence of consecutive proper
            // table child boxes which are misparented. If the box's parent is an inline ...
            // box ..., then an inline-table box must be generated; otherwise it must be a table
            // box." Both at once: the table made here gets its rows when its turn comes.
            let inline_parent = ps.display_outer() == DisplayOuter::Inline
                && ps.display_inner() == DisplayInner::Flow
                && part_of(ps) == TablePart::None;
            let kind = if inline_parent { AnonymousTableBox::InlineTable } else { AnonymousTableBox::Table };
            let mut start: Option<usize> = None;
            let mut end = 0;
            for i in 0..kids.len() {
                if !live(i) {
                    continue;
                }
                let c = kids[i];
                if is_table_non_root(tree, c) {
                    if start.is_none() {
                        start = Some(i);
                    }
                    end = i + 1;
                } else if is_white_space(tree, c) && start.is_some() {
                    // "Two sibling boxes are consecutive if they have no intervening siblings
                    // other than, optionally, an anonymous inline containing only white spaces."
                    continue;
                } else if let Some(s) = start.take() {
                    runs.push((s, end, kind));
                }
            }
            if let Some(s) = start {
                runs.push((s, end, kind));
            }
        }
    }
    runs
}

/// Whether a cell's borders and background are not drawn: "In separated-borders mode, when
/// this property has the value hide, no borders or backgrounds are drawn around/behind empty
/// cells. An empty cell is a table-cell containing neither: floating content, nor in-flow
/// content (other than white space that has been collapsed away ...)" (css-tables-3 §6.2).
/// For painters; layout is the same either way.
pub fn hides_empty_cell<S: StyleSource>(tree: &BoxTree<S>, cell: NodeId) -> bool {
    let s = tree.style(cell);
    if s.empty_cells() != EmptyCells::Hide || s.border_collapse() == BorderCollapse::Collapse {
        return false;
    }
    if !matches!(tree.kind(cell), NodeKind::Container) {
        return false;
    }
    tree.box_children(cell).all(|c| tree.style(c).position().is_out_of_flow() || collapsed_away(tree, c))
}

/// White space that "has been collapsed away by the white-space property handling" (css-text-3
/// §4.1.1): spaces and tabs where `white-space-collapse` collapses or discards them, segment
/// breaks too unless it preserves them; white space that it keeps is content.
fn collapsed_away<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    if !is_white_space(tree, id) {
        return false;
    }
    match tree.style(id).inline_style().white_space_collapse {
        WhiteSpaceCollapse::Collapse | WhiteSpaceCollapse::Discard => true,
        WhiteSpaceCollapse::PreserveBreaks => !tree.text(id).contains(['\n', '\r', '\u{c}']),
        WhiteSpaceCollapse::Preserve | WhiteSpaceCollapse::PreserveSpaces | WhiteSpaceCollapse::BreakSpaces => false,
    }
}

// ---------------------------------------------------------------------------------------
// The grid (css-tables-3 §4.3)
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct ColDef {
    col: Option<NodeId>,
    group: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
struct ColGroupDef {
    node: NodeId,
    start: usize,
    end: usize,
}

#[derive(Clone, Copy, Debug)]
struct RowDef {
    node: Option<NodeId>,
    group: usize,
}

#[derive(Clone, Copy, Debug)]
struct GroupDef {
    node: Option<NodeId>,
    start: usize,
    end: usize,
    /// A table-row-group (or the rows outside any group), not the table's header or footer:
    /// the sections a table's extra height goes to.
    body: bool,
}

#[derive(Clone, Copy, Debug)]
struct CellDef {
    node: NodeId,
    row: usize,
    col: usize,
    rows: usize,
    cols: usize,
}

struct Model {
    captions: Vec<NodeId>,
    cols: Vec<ColDef>,
    col_groups: Vec<ColGroupDef>,
    rows: Vec<RowDef>,
    groups: Vec<GroupDef>,
    cells: Vec<CellDef>,
    ncols: usize,
    /// Absolutely positioned children of the table, its row groups and rows (a tree that was
    /// not fixed up), with the row before which they sit.
    loose: Vec<(NodeId, usize)>,
}

enum Source {
    Group(NodeId),
    Loose(Vec<NodeId>),
}

fn span_of(v: u32) -> usize {
    v.clamp(1, MAX_COLSPAN) as usize
}

fn has_width<S: StyleSource>(style: &S, wm: WritingMode) -> bool {
    !matches!(track_sizing(style, wm).inline, Size::Auto)
}

/// A cell's, column's or column group's sizes as table layout takes their widths: a `calc()` of
/// a length and a percentage is `auto` (WPT css-tables fixed-layout-calc-width-001 and
/// auto-layout-calc-width-001, "Calc width on col is treated as auto", in fixed and auto
/// tables; browsers do the same for cells), one with no length its percentage
/// (calc-percent-plus-0px-fixed and -auto), one with no percentage its length. The draft
/// does not say how such a width is measured.
fn track_sizing<S: StyleSource>(style: &S, wm: WritingMode) -> LogicalSizing {
    let one = |z: Size| match z {
        Size::Calc(l, p) if l == Au::ZERO => Size::Percent(p),
        Size::Calc(l, p) if p == 0.0 => Size::Length(l),
        Size::Calc(..) => Size::Auto,
        z => z,
    };
    let mut s = LogicalSizing::from_style(style, wm);
    s.inline = one(s.inline);
    s.min_inline = one(s.min_inline);
    s.max_inline = one(s.max_inline);
    s
}

/// The grid of a table: its captions, columns, row groups (in the order they are shown), rows
/// and cells with their slots.
fn build<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, wm: WritingMode, fixed: bool) -> Model {
    let mut m = Model {
        captions: Vec::new(),
        cols: Vec::new(),
        col_groups: Vec::new(),
        rows: Vec::new(),
        groups: Vec::new(),
        cells: Vec::new(),
        ncols: 0,
        loose: Vec::new(),
    };
    let mut col_defs: Vec<ColDef> = Vec::new();
    let mut header: Option<NodeId> = None;
    let mut footer: Option<NodeId> = None;
    let mut body: Vec<Source> = Vec::new();
    let mut loose: Vec<NodeId> = Vec::new();
    for c in tree.box_children(id) {
        let cs = tree.style(c);
        if is_white_space(tree, c) {
            continue;
        }
        let part = part_of(cs);
        // A table-header-group: "If a table owns multiple display: table-header-group boxes,
        // only the first is treated as a header; the others are treated as if they had
        // display: table-row-group." The same for footers.
        let lone_kind = match part {
            TablePart::HeaderGroup if header.is_none() => Some(0),
            TablePart::FooterGroup if footer.is_none() => Some(1),
            p if p.is_row_group() => Some(2),
            _ => None,
        };
        if lone_kind.is_some() && !loose.is_empty() {
            body.push(Source::Loose(std::mem::take(&mut loose)));
        }
        match (part, lone_kind) {
            (_, Some(0)) => header = Some(c),
            (_, Some(1)) => footer = Some(c),
            (_, Some(_)) => body.push(Source::Group(c)),
            (TablePart::Caption, _) => m.captions.push(c),
            (TablePart::ColumnGroup, _) => {
                let g = m.col_groups.len();
                let start = col_defs.len();
                let mut any = false;
                for k in tree.box_children(c) {
                    // "Children of a table-column-group which are not a table-column" are
                    // discarded.
                    if part_of(tree.style(k)) == TablePart::Column {
                        any = true;
                        for _ in 0..span_of(tree.style(k).col_span()) {
                            col_defs.push(ColDef { col: Some(k), group: Some(g) });
                        }
                    }
                }
                if !any {
                    for _ in 0..span_of(cs.col_span()) {
                        col_defs.push(ColDef { col: None, group: Some(g) });
                    }
                }
                m.col_groups.push(ColGroupDef { node: c, start, end: col_defs.len() });
            }
            (TablePart::Column, _) => {
                for _ in 0..span_of(cs.col_span()) {
                    col_defs.push(ColDef { col: Some(c), group: None });
                }
            }
            _ => loose.push(c),
        }
    }
    if !loose.is_empty() {
        body.push(Source::Loose(loose));
    }
    let mut order: Vec<Source> = Vec::with_capacity(body.len() + 2);
    if let Some(h) = header {
        order.push(Source::Group(h));
    }
    order.extend(body);
    if let Some(ft) = footer {
        order.push(Source::Group(ft));
    }

    // Rows and the cells of each, in order.
    let mut row_cells: Vec<Vec<NodeId>> = Vec::new();
    for src in order {
        let gi = m.groups.len();
        let start = m.rows.len();
        let (node, kids): (Option<NodeId>, Vec<NodeId>) = match src {
            Source::Group(g) => (Some(g), tree.box_children(g).collect()),
            Source::Loose(v) => (None, v),
        };
        let mut anon_open = false;
        for c in kids {
            if is_white_space(tree, c) {
                continue;
            }
            let cs = tree.style(c);
            if cs.position().is_out_of_flow() {
                m.loose.push((c, m.rows.len()));
                continue;
            }
            match part_of(cs) {
                TablePart::Row => {
                    anon_open = false;
                    m.rows.push(RowDef { node: Some(c), group: gi });
                    let mut cells = Vec::new();
                    for k in tree.box_children(c) {
                        if is_white_space(tree, k) {
                            continue;
                        }
                        if tree.style(k).position().is_out_of_flow() {
                            m.loose.push((k, m.rows.len() - 1));
                            continue;
                        }
                        cells.push(k);
                    }
                    row_cells.push(cells);
                }
                p if p.is_row_group() || p == TablePart::Caption || p == TablePart::Column || p == TablePart::ColumnGroup => {
                    // Misparented inside a row group (a tree not fixed up): left out.
                }
                _ => {
                    // A cell, or content that a fixed-up tree would have in an anonymous cell:
                    // in an anonymous row with the ones next to it.
                    if !anon_open {
                        m.rows.push(RowDef { node: None, group: gi });
                        row_cells.push(Vec::new());
                        anon_open = true;
                    }
                    row_cells.last_mut().unwrap().push(c);
                }
            }
        }
        let body = node.is_none() || (node != header && node != footer);
        m.groups.push(GroupDef { node, start, end: m.rows.len(), body });
    }

    // The HTML table processing model, rows of each group in turn: "the cells of the following
    // rows each belong to the next available column for that row (taking rowspan into
    // account) and as many other columns as spanning requires (creating those if needed)"
    // (css-tables-3 §2.1). `busy[x]` is the first row whose slot in column x is free.
    let mut busy: Vec<usize> = Vec::new();
    for g in &m.groups {
        for r in g.start..g.end {
            let mut x = 0;
            for &c in &row_cells[r] {
                while x < busy.len() && busy[x] > r {
                    x += 1;
                }
                let cs = tree.style(c);
                let colspan = span_of(cs.col_span());
                // "rowspan ... 0 ... the cell is to span all the remaining rows in the row
                // group"; and a rowspan reaching past its row group stops at its end.
                let left = g.end - r;
                let rowspan = match cs.row_span() {
                    0 => left,
                    v => (v.min(MAX_ROWSPAN) as usize).min(left),
                };
                if busy.len() < x + colspan {
                    busy.resize(x + colspan, 0);
                }
                for b in &mut busy[x..x + colspan] {
                    *b = (*b).max(r + rowspan);
                }
                m.cells.push(CellDef { node: c, row: r, col: x, rows: rowspan, cols: colspan });
                x += colspan;
            }
        }
    }
    let cell_cols = m.cells.iter().map(|c| c.col + c.cols).max().unwrap_or(0);

    // Columns: as many as the cells need; past them, those a column or column group gives a
    // width (auto mode), or every column defined (fixed mode: "every column is preserved").
    let explicit = |d: &ColDef| {
        d.col.is_some_and(|n| has_width(tree.style(n), wm)) || d.group.is_some_and(|g| has_width(tree.style(m.col_groups[g].node), wm))
    };
    let ncols = if fixed {
        cell_cols.max(col_defs.len())
    } else {
        let last = col_defs.iter().rposition(explicit).map_or(0, |i| i + 1);
        cell_cols.max(last)
    };

    // Track merging (css-tables-3 §4.3.2): "As long as there exists an eligible track ... such
    // that there is no table-column/table-row box defining the said track explicitly, and both
    // the said track and the previous one are spanned by the exact same set of cells, those two
    // tracks must be merged into one single track". "For tables in fixed mode, only rows are
    // eligible": rows here all come from row boxes.
    let mut map: Vec<usize> = (0..ncols).collect();
    if !fixed && ncols > 1 {
        let mut starts = vec![false; ncols + 1];
        let mut ends = vec![false; ncols + 1];
        for c in &m.cells {
            starts[c.col] = true;
            ends[c.col + c.cols] = true;
        }
        let mut k = 0;
        for c in 0..ncols {
            if c > 0 {
                let defined = col_defs.get(c).is_some_and(explicit);
                if defined || starts[c] || ends[c] {
                    k += 1;
                }
            }
            map[c] = k;
        }
        let merged = k + 1;
        if merged < ncols {
            for cell in &mut m.cells {
                let s = map[cell.col];
                let e = map[cell.col + cell.cols - 1] + 1;
                cell.col = s;
                cell.cols = e - s;
            }
        }
    }
    let new_ncols = if ncols == 0 { 0 } else { map[ncols - 1] + 1 };
    let mut cols = vec![ColDef { col: None, group: None }; new_ncols];
    for c in (0..ncols).rev() {
        // The first of merged columns keeps its definition.
        cols[map[c]] = col_defs.get(c).copied().unwrap_or(ColDef { col: None, group: None });
    }
    for g in &mut m.col_groups {
        let s = if g.start < ncols { map[g.start] } else { new_ncols };
        let e = if g.end == 0 { 0 } else if g.end - 1 < ncols { map[g.end - 1] + 1 } else { new_ncols };
        g.start = s;
        g.end = e.max(s);
    }
    m.cols = cols;
    m.ncols = new_ncols;
    m
}

// ---------------------------------------------------------------------------------------
// Collapsed borders (CSS 2.2 §17.6.2)
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
struct Edge {
    width: Au,
    style: BorderStyle,
    /// "a style set on a cell wins over one on a row, which wins over a row group, column,
    /// column group and, lastly, table": 5 to 0.
    origin: u8,
}

const NO_EDGE: Edge = Edge { width: Au::ZERO, style: BorderStyle::None, origin: 0 };

impl Edge {
    fn used(self) -> Au {
        match self.style {
            BorderStyle::None | BorderStyle::Hidden => Au::ZERO,
            _ => self.width,
        }
    }
}

/// Whether `a` wins over `cur`, the border chosen so far (CSS 2.2 §17.6.2.1). Candidates come
/// left (start) and top first, so a tie keeps `cur`: "When two elements of the same type
/// conflict, then the one further to the left ... and further to the top wins."
fn better(a: Edge, cur: Edge) -> bool {
    // "Borders with the 'border-style' of 'hidden' take precedence over all other conflicting
    // borders."
    if cur.style == BorderStyle::Hidden {
        return false;
    }
    if a.style == BorderStyle::Hidden {
        return true;
    }
    // "Borders with a style of 'none' have the lowest priority."
    if a.style == BorderStyle::None {
        return false;
    }
    if cur.style == BorderStyle::None {
        return true;
    }
    // "narrow borders are discarded in favor of wider ones. If several have the same
    // 'border-width' then styles are preferred in this order ..."
    if a.width != cur.width {
        return a.width > cur.width;
    }
    if a.style.rank() != cur.style.rank() {
        return a.style.rank() > cur.style.rank();
    }
    a.origin > cur.origin
}

fn edges_of<S: StyleSource>(style: &S, wm: WritingMode, origin: u8) -> LogicalSides<Edge> {
    let w = LogicalSides::from_physical(&style.border_width().map(Au::non_negative), wm);
    let s = LogicalSides::from_physical(&style.border_style(), wm);
    LogicalSides::new(
        Edge { width: w.inline_start, style: s.inline_start, origin },
        Edge { width: w.inline_end, style: s.inline_end, origin },
        Edge { width: w.block_start, style: s.block_start, origin },
        Edge { width: w.block_end, style: s.block_end, origin },
    )
}

/// The used borders of the cells (half of each winning border, CSS 2.2 §17.6.2: "Borders are
/// centered on the grid lines between the cells") and of the table: css-tables-3 §3.7.1.1,
/// "set the table-root border-{…}-width to half the maximum width found during the
/// harmonization processes for that border", on each side (CSS 2.2 took the left and right
/// from the first row only; css-tables-3 changes it, as browsers do). Of a border's width,
/// the box before the line takes the larger half.
fn collapse_borders<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, m: &Model, wm: WritingMode) -> (Vec<LogicalSides<Au>>, LogicalSides<Au>) {
    let (nr, nc) = (m.rows.len(), m.ncols);
    let table_e = edges_of(tree.style(id), wm, 0);
    if nr == 0 || nc == 0 {
        let b = LogicalSides::from_physical(&tree.style(id).border_width().map(Au::non_negative), wm);
        return (vec![LogicalSides::all(Au::ZERO); m.cells.len()], b);
    }
    const NONE: u32 = u32::MAX;
    let mut slot = vec![NONE; nr * nc];
    for (i, c) in m.cells.iter().enumerate() {
        for r in c.row..c.row + c.rows {
            for x in c.col..c.col + c.cols {
                slot[r * nc + x] = i as u32;
            }
        }
    }
    let cell_e: Vec<LogicalSides<Edge>> = m.cells.iter().map(|c| edges_of(tree.style(c.node), wm, 5)).collect();
    let row_e: Vec<Option<LogicalSides<Edge>>> = m.rows.iter().map(|r| r.node.map(|n| edges_of(tree.style(n), wm, 4))).collect();
    let group_e: Vec<Option<LogicalSides<Edge>>> = m.groups.iter().map(|g| g.node.map(|n| edges_of(tree.style(n), wm, 3))).collect();
    let col_e: Vec<Option<LogicalSides<Edge>>> = m.cols.iter().map(|c| c.col.map(|n| edges_of(tree.style(n), wm, 2))).collect();
    let cg_e: Vec<LogicalSides<Edge>> = m.col_groups.iter().map(|g| edges_of(tree.style(g.node), wm, 1)).collect();
    let consider = |cur: &mut Edge, e: Edge| {
        if better(e, *cur) {
            *cur = e;
        }
    };
    // Lines between columns: v[x * nr + r]; between rows: h[y * nc + c].
    let mut v = vec![NO_EDGE; (nc + 1) * nr];
    for x in 0..=nc {
        for r in 0..nr {
            let l = if x > 0 { slot[r * nc + x - 1] } else { NONE };
            let rr = if x < nc { slot[r * nc + x] } else { NONE };
            if l == rr && l != NONE {
                continue;
            }
            let mut e = NO_EDGE;
            if l != NONE {
                consider(&mut e, cell_e[l as usize].inline_end);
            }
            if rr != NONE {
                consider(&mut e, cell_e[rr as usize].inline_start);
            }
            if x == 0 || x == nc {
                let side = |s: &LogicalSides<Edge>| if x == 0 { s.inline_start } else { s.inline_end };
                if let Some(re) = &row_e[r] {
                    consider(&mut e, side(re));
                }
                if let Some(ge) = &group_e[m.rows[r].group] {
                    consider(&mut e, side(ge));
                }
            }
            if x > 0 {
                if let Some(ce) = &col_e[x - 1] {
                    consider(&mut e, ce.inline_end);
                }
            }
            if x < nc {
                if let Some(ce) = &col_e[x] {
                    consider(&mut e, ce.inline_start);
                }
            }
            let ga = if x > 0 { m.cols[x - 1].group } else { None };
            let gb = if x < nc { m.cols[x].group } else { None };
            if ga != gb {
                if let Some(g) = ga {
                    consider(&mut e, cg_e[g].inline_end);
                }
                if let Some(g) = gb {
                    consider(&mut e, cg_e[g].inline_start);
                }
            }
            if x == 0 {
                consider(&mut e, table_e.inline_start);
            }
            if x == nc {
                consider(&mut e, table_e.inline_end);
            }
            v[x * nr + r] = e;
        }
    }
    let mut h = vec![NO_EDGE; (nr + 1) * nc];
    for y in 0..=nr {
        for c in 0..nc {
            let u = if y > 0 { slot[(y - 1) * nc + c] } else { NONE };
            let d = if y < nr { slot[y * nc + c] } else { NONE };
            if u == d && u != NONE {
                continue;
            }
            let mut e = NO_EDGE;
            if u != NONE {
                consider(&mut e, cell_e[u as usize].block_end);
            }
            if d != NONE {
                consider(&mut e, cell_e[d as usize].block_start);
            }
            if y > 0 {
                if let Some(re) = &row_e[y - 1] {
                    consider(&mut e, re.block_end);
                }
            }
            if y < nr {
                if let Some(re) = &row_e[y] {
                    consider(&mut e, re.block_start);
                }
            }
            let ga = if y > 0 { Some(m.rows[y - 1].group) } else { None };
            let gb = if y < nr { Some(m.rows[y].group) } else { None };
            if ga != gb {
                if let Some(Some(ge)) = ga.map(|g| &group_e[g]) {
                    consider(&mut e, ge.block_end);
                }
                if let Some(Some(ge)) = gb.map(|g| &group_e[g]) {
                    consider(&mut e, ge.block_start);
                }
            }
            if y == 0 || y == nr {
                let side = |s: &LogicalSides<Edge>| if y == 0 { s.block_start } else { s.block_end };
                if let Some(ce) = &col_e[c] {
                    consider(&mut e, side(ce));
                }
                if let Some(g) = m.cols[c].group {
                    consider(&mut e, side(&cg_e[g]));
                }
                consider(&mut e, side(&table_e));
            }
            h[y * nc + c] = e;
        }
    }
    let lower = |w: Au| Au(w.0 / 2);
    let upper = |w: Au| w - Au(w.0 / 2);
    let cells = m
        .cells
        .iter()
        .map(|c| {
            let vmax = |x: usize| (c.row..c.row + c.rows).map(|r| v[x * nr + r].used()).max().unwrap_or(Au::ZERO);
            let hmax = |y: usize| (c.col..c.col + c.cols).map(|x| h[y * nc + x].used()).max().unwrap_or(Au::ZERO);
            LogicalSides::new(lower(vmax(c.col)), upper(vmax(c.col + c.cols)), lower(hmax(c.row)), upper(hmax(c.row + c.rows)))
        })
        .collect();
    let top = (0..nc).map(|x| h[x].used()).max().unwrap_or(Au::ZERO);
    let bottom = (0..nc).map(|x| h[nr * nc + x].used()).max().unwrap_or(Au::ZERO);
    let start = (0..nr).map(|r| v[r].used()).max().unwrap_or(Au::ZERO);
    let end = (0..nr).map(|r| v[nc * nr + r].used()).max().unwrap_or(Au::ZERO);
    let table = LogicalSides::new(upper(start), lower(end), upper(top), lower(bottom));
    (cells, table)
}

// ---------------------------------------------------------------------------------------
// Column measures (css-tables-3 §4.6)
// ---------------------------------------------------------------------------------------

struct Measures {
    min: Vec<f64>,
    max: Vec<f64>,
    /// Intrinsic percentage widths, in percent.
    pct: Vec<f64>,
    constrained: Vec<bool>,
    /// A cell originates in the column.
    origin: Vec<bool>,
}

/// "The outer min-content width of a table-column or table-column-group is max('min-width',
/// 'width')." "The outer max-content width of a table-column or table-column-group is
/// max('min-width', min('max-width', 'width'))." With their percentage contribution, and
/// whether a length 'width' makes the column constrained.
fn track_measure<S: StyleSource>(style: &S, wm: WritingMode) -> (f64, f64, f64, bool) {
    let s = track_sizing(style, wm);
    let len = |z: Size| match z {
        Size::Length(l) => Some(l.non_negative()),
        _ => None,
    };
    let w = len(s.inline);
    let wz = w.unwrap_or(Au::ZERO);
    let min_w = len(s.min_inline).unwrap_or(Au::ZERO);
    let max_w = len(s.max_inline);
    let min = min_w.max(wz);
    let max = min_w.max(max_w.map_or(wz, |m| m.min(wz)));
    (f(min), f(max), percentage_contribution(&s), w.is_some())
}

/// "The percentage contribution of a table cell, column, or column group is ... min(percentage
/// 'width', percentage 'max-width'). If the computed values are not percentages, then 0% is
/// used for 'width', and an infinite percentage is used for 'max-width'."
fn percentage_contribution(s: &LogicalSizing) -> f64 {
    let pc = |z: Size| match z {
        Size::Percent(p) => Some((p as f64).max(0.0)),
        _ => None,
    };
    pc(s.inline).unwrap_or(0.0).min(pc(s.max_inline).unwrap_or(f64::INFINITY))
}

#[derive(Clone, Copy, Debug, Default)]
struct CellOuter {
    min: f64,
    /// The outer max-content width in a non-constrained column, and in a constrained one.
    max_free: f64,
    max_constrained: f64,
    pct: f64,
    /// A length 'width'.
    len: bool,
}

fn cell_outer<S: StyleSource>(tree: &BoxTree<S>, c: NodeId, wm: WritingMode, border: LogicalSides<Au>, fixed: bool, icb: PhysicalSize) -> CellOuter {
    let cs = tree.style(c);
    let pad = BoxModel::resolve(cs, wm, None).padding;
    // "cell intrinsic offsets": the cell's padding and its border (half the winning one in
    // collapsed-borders mode).
    let off = border.inline_sum() + pad.inline_sum();
    let s = track_sizing(cs, wm);
    let bs = cs.box_sizing();
    let outer = |l: Au| to_border_box(l, off, bs);
    let w = match s.inline {
        Size::Length(l) => Some(outer(l)),
        _ => None,
    };
    let pct = percentage_contribution(&s);
    if fixed {
        // "the min-content and max-content width of cells is considered zero unless they are
        // directly specified as a length-percentage"; a percentage is the column's
        // percentage.
        let v = f(w.unwrap_or(Au::ZERO));
        return CellOuter { min: v, max_free: v, max_constrained: v, pct, len: w.is_some() };
    }
    let content = if cs.writing_mode().is_orthogonal_to(wm) {
        // Its inline axis runs along the table's block axis: its measure is its block size.
        let mut sp = ConstraintSpace::new(wm, Au::ZERO, None, icb);
        sp.establishes_bfc = true;
        let r = layout_block_level(tree, c, &sp);
        let b = r.fragment.size_in(wm).inline - BoxModel::resolve(cs, wm, None).border_padding_inline();
        IntrinsicSizes::new(b.non_negative(), b.non_negative())
    } else {
        intrinsic_content_sizes(tree, c)
    };
    let min_c = content.min_content + off;
    let max_c = content.max_content.max(content.min_content) + off;
    let min_w = match s.min_inline {
        Size::Length(l) => outer(l),
        _ => Au::ZERO,
    };
    let max_w = match s.max_inline {
        Size::Length(l) => outer(l),
        _ => Au::MAX,
    };
    let wz = w.unwrap_or(Au::ZERO);
    // "The outer min-content width of a table-cell is max('min-width', min-content width)
    // adjusted by the cell intrinsic offsets."
    let min = min_w.max(min_c);
    // "... in a non-constrained column is max('min-width', 'width', min-content width,
    // min('max-width', max-content width))"; "... in a constrained column is max('min-width',
    // 'width', min-content width, min('max-width', 'width'))".
    let max_free = min_w.max(wz).max(min_c).max(max_w.min(max_c));
    let max_constrained = min_w.max(wz).max(min_c).max(max_w.min(wz));
    CellOuter { min: f(min), max_free: f(max_free), max_constrained: f(max_constrained), pct, len: w.is_some() }
}

/// css-tables-3 §4.6.3, "Computing Column Measures": "First, these values are computed
/// ignoring any cell spanning more than one column. Then, these values are updated by taking
/// into account cells spanning incrementally more columns."
#[allow(clippy::too_many_arguments)]
fn measure<S: StyleSource>(
    tree: &BoxTree<S>,
    m: &Model,
    wm: WritingMode,
    fixed: bool,
    hs: Au,
    cell_border: &[LogicalSides<Au>],
    icb: PhysicalSize,
) -> Measures {
    let n = m.ncols;
    let mut ms = Measures {
        min: vec![0.0; n],
        max: vec![0.0; n],
        pct: vec![0.0; n],
        constrained: vec![false; n],
        origin: vec![false; n],
    };
    // "the width specified for the column: the outer min-content width of its corresponding
    // table-column, if any (and not auto); the outer min-content width of its corresponding
    // table-column-group, if any"
    // Columns whose table-column or table-column-group gives a width (a length or a
    // percentage).
    let mut given = vec![false; n];
    for (c, d) in m.cols.iter().enumerate() {
        for node in [d.col, d.group.map(|g| m.col_groups[g].node)].into_iter().flatten() {
            let (a, b, p, len) = track_measure(tree.style(node), wm);
            ms.min[c] = ms.min[c].max(a);
            ms.max[c] = ms.max[c].max(b);
            ms.pct[c] = ms.pct[c].max(p);
            ms.constrained[c] |= len;
            given[c] |= len || p > 0.0;
        }
    }
    for c in &m.cells {
        ms.origin[c.col] = true;
    }
    // "For the purpose of measuring a column when laid out in fixed mode, only cells which
    // originate in the first row of the table (after reordering the header and footer) will be
    // considered, if any."
    // In fixed mode a column whose table-column or table-column-group gives a width takes that
    // width, whatever the first row's cells say: the draft takes the largest of the two
    // (§3.8.3); CSS 2.2 §17.5.2.1 ("A column element with a value other than 'auto' for the
    // 'width' property sets the width for that column. Otherwise, a cell in the first row ...")
    // and the browsers let the column win, and so does this (no WPT test decides it).
    let considered: Vec<usize> =
        (0..m.cells.len()).filter(|&i| !fixed || (m.cells[i].row == 0 && !(m.cells[i].cols == 1 && given[m.cells[i].col]))).collect();
    let mut outs = vec![CellOuter::default(); m.cells.len()];
    for &i in &considered {
        outs[i] = cell_outer(tree, m.cells[i].node, wm, cell_border[i], fixed, icb);
    }
    // "A column is constrained if its corresponding table-column-group (if any), its
    // corresponding table-column (if any), or any of the cells spanning only that column has a
    // computed 'width' that is not "auto", and is not a percentage."
    for &i in &considered {
        if m.cells[i].cols == 1 && outs[i].len {
            ms.constrained[m.cells[i].col] = true;
        }
    }
    for &i in &considered {
        let c = m.cells[i];
        if c.cols != 1 {
            continue;
        }
        let o = outs[i];
        ms.min[c.col] = ms.min[c.col].max(o.min);
        ms.max[c.col] = ms.max[c.col].max(if ms.constrained[c.col] { o.max_constrained } else { o.max_free });
        ms.pct[c.col] = ms.pct[c.col].max(o.pct);
    }
    for c in 0..n {
        ms.max[c] = ms.max[c].max(ms.min[c]);
    }
    // "the column's non-spanning max-content width"
    let max1 = ms.max.clone();
    let mut multi: Vec<usize> = considered.iter().copied().filter(|&i| m.cells[i].cols > 1).collect();
    multi.sort_by_key(|&i| m.cells[i].cols);
    let mut k = 0;
    while k < multi.len() {
        let span = m.cells[multi[k]].cols;
        let mut e = k;
        while e < multi.len() && m.cells[multi[e]].cols == span {
            e += 1;
        }
        let (pmin, pmax, ppct) = (ms.min.clone(), ms.max.clone(), ms.pct.clone());
        for &i in &multi[k..e] {
            let cell = m.cells[i];
            let range = cell.col..cell.col + cell.cols;
            let o = outs[i];
            // "Define the baseline min-content width as the sum of the min-content widths based
            // on cells of span up to N-1 of all columns that the cell spans", the same for
            // max-content; "Define the baseline border spacing as the sum of the horizontal
            // border-spacing for any columns spanned by the cell, other than the one in which
            // the cell originates."
            let bmin: f64 = pmin[range.clone()].iter().sum();
            let bmax: f64 = pmax[range.clone()].iter().sum();
            let bsp = f(hs) * (span - 1) as f64;
            let cell_max = if o.len { o.max_constrained } else { o.max_free };
            // "the outer min-content width of the cell minus the baseline min-content width and
            // the baseline border spacing, clamped to be at least 0 and at most the difference
            // between the baseline max-content width and the baseline min-content width"
            let t1 = (o.min - bmin - bsp).max(0.0).min((bmax - bmin).max(0.0));
            // "the outer min-content width of the cell minus the baseline max-content width and
            // baseline border spacing, or 0 if this is negative"
            let t2 = (o.min - bmax - bsp).max(0.0);
            let tmax = (cell_max - bmax - bsp).max(0.0);
            for j in range.clone() {
                // "the ratio of: the max-content width ... minus the min-content width ... to
                // the baseline max-content width minus the baseline min-content width, or zero
                // if this ratio is undefined"
                let r1 = if bmax - bmin > 0.0 { (pmax[j] - pmin[j]) / (bmax - bmin) } else { 0.0 };
                // "the ratio of the max-content width ... of the column to the baseline
                // max-content width"; undefined (all zero): an equal share.
                let r2 = if bmax > 0.0 { pmax[j] / bmax } else { 1.0 / span as f64 };
                ms.min[j] = ms.min[j].max(pmin[j] + r1 * t1 + r2 * t2);
                ms.max[j] = ms.max[j].max(pmax[j] + r2 * tmax);
            }
            // "If the intrinsic percentage width of a column based on cells of span up to N-1
            // is greater than 0%, then [it stays]. Otherwise, it is the largest of the
            // contributions of the cells in the column whose colSpan is N": "Start with the
            // percentage contribution of the cell. Subtract the intrinsic percentage width of
            // the column based on cells of span up to N-1 of all columns that the cell spans.
            // If this gives a negative result, change it to 0%. Multiply by the ratio of the
            // column's non-spanning max-content width to the sum of the non-spanning
            // max-content widths of all columns spanned by the cell that have an intrinsic
            // percentage width ... equal to 0%. However, if this ratio is undefined ... use the
            // 1 divided by the number of columns spanned by the cell that have an intrinsic
            // percentage width ... equal to zero."
            if o.pct > 0.0 {
                let sum_p: f64 = ppct[range.clone()].iter().sum();
                let rest = (o.pct - sum_p).max(0.0);
                let zero: Vec<usize> = range.clone().filter(|&j| ppct[j] == 0.0).collect();
                let denom: f64 = zero.iter().map(|&j| max1[j]).sum();
                for &j in &zero {
                    let ratio = if denom > 0.0 { max1[j] / denom } else { 1.0 / zero.len() as f64 };
                    ms.pct[j] = ms.pct[j].max(rest * ratio);
                }
            }
        }
        for c in 0..n {
            ms.max[c] = ms.max[c].max(ms.min[c]);
        }
        k = e;
    }
    // "the smaller of: the intrinsic percentage width of the column based on cells of span up
    // to N ...; 100% minus the sum of the intrinsic percentage width of all prior columns in the
    // table". Not in fixed mode: there percentages over 100 % are scaled to the assignable
    // width as they are (`distribute_fixed`; WPT css-tables/tentative/
    // table-width-redistribution-fixed.html: 200 %, 300 % and 500 % in 100px are 20, 30 and 50).
    if !fixed {
        let mut acc: f64 = 0.0;
        for c in 0..n {
            ms.pct[c] = ms.pct[c].min((100.0 - acc).max(0.0));
            acc += ms.pct[c];
        }
    }
    if fixed {
        // In fixed mode "the min-content width of percent-columns and auto-columns is
        // considered to be zero" (§4.7.3).
        for c in 0..n {
            if ms.pct[c] > 0.0 {
                ms.min[c] = 0.0;
                ms.max[c] = 0.0;
            }
        }
    }
    ms
}

// ---------------------------------------------------------------------------------------
// Width distribution (css-tables-3 §4.7)
// ---------------------------------------------------------------------------------------

/// "Distribution algorithm" (auto mode): the four sizing-guesses, and the linear combination
/// of the two that bound the assignable width; past the max-content guess, the excess.
fn distribute_auto(ms: &Measures, a: f64) -> Vec<f64> {
    let n = ms.min.len();
    if n == 0 {
        return Vec::new();
    }
    let is_pct = |c: usize| ms.pct[c] > 0.0;
    // "each percent-column is assigned the larger of: its intrinsic percentage width times the
    // assignable width and its min-content width"
    let pct_w = |c: usize| (ms.pct[c] / 100.0 * a).max(ms.min[c]);
    let guesses: [Vec<f64>; 4] = [
        // "The min-content sizing-guess"
        ms.min.clone(),
        // "The min-content-percentage sizing-guess"
        (0..n).map(|c| if is_pct(c) { pct_w(c) } else { ms.min[c] }).collect(),
        // "The min-content-specified sizing-guess": "any other column that is constrained is
        // assigned its max-content width"
        (0..n)
            .map(|c| {
                if is_pct(c) {
                    pct_w(c)
                } else if ms.constrained[c] {
                    ms.max[c]
                } else {
                    ms.min[c]
                }
            })
            .collect(),
        // "The max-content sizing-guess"
        (0..n).map(|c| if is_pct(c) { pct_w(c) } else { ms.max[c] }).collect(),
    ];
    let sums: Vec<f64> = guesses.iter().map(|g| g.iter().sum()).collect();
    // "If the assignable table width is less than or equal to the max-content sizing-guess, the
    // used widths of the columns must be the linear combination (with weights adding to 1) of
    // the two consecutive sizing-guesses whose width sums bound the available width."
    if a <= sums[3] {
        if a <= sums[0] {
            return guesses[0].clone();
        }
        for i in 0..3 {
            if a <= sums[i + 1] {
                let span = sums[i + 1] - sums[i];
                if span <= 0.0 {
                    return guesses[i].clone();
                }
                let t = ((a - sums[i]) / span).clamp(0.0, 1.0);
                return (0..n).map(|c| guesses[i][c] + t * (guesses[i + 1][c] - guesses[i][c])).collect();
            }
        }
    }
    // "Otherwise, the used widths of the columns are the result of starting from the
    // max-content sizing-guess and distributing the excess width to the columns".
    let mut w = guesses[3].clone();
    distribute_excess(&mut w, a - sums[3], ms);
    w
}

/// "Distributing excess width to columns" (for used width).
fn distribute_excess(w: &mut [f64], excess: f64, ms: &Measures) {
    let n = w.len();
    if n == 0 || excess <= 0.0 {
        return;
    }
    let pick = |pred: &dyn Fn(usize) -> bool| -> Vec<usize> { (0..n).filter(|&c| pred(c)).collect() };
    let grow = |w: &mut [f64], cols: &[usize], weight: &dyn Fn(usize) -> f64| {
        let total: f64 = cols.iter().map(|&c| weight(c)).sum();
        for &c in cols {
            w[c] += if total > 0.0 { excess * weight(c) / total } else { excess / cols.len() as f64 };
        }
    };
    let free = |c: usize| !ms.constrained[c];
    // "If there are non-constrained columns that have originating cells with intrinsic
    // percentage width of 0% and with nonzero max-content width ..., the distributed widths ...
    // are increased in proportion to max-content width"
    let a = pick(&|c| free(c) && ms.origin[c] && ms.pct[c] == 0.0 && ms.max[c] > 0.0);
    if !a.is_empty() {
        return grow(w, &a, &|c| ms.max[c]);
    }
    // "Otherwise, if there are non-constrained columns that have originating cells with
    // intrinsic percentage width of 0% ..., increased by equal amounts"
    let b = pick(&|c| free(c) && ms.origin[c] && ms.pct[c] == 0.0);
    if !b.is_empty() {
        return grow(w, &b, &|_| 1.0);
    }
    // "Otherwise, if there are constrained columns with intrinsic percentage width of 0% and
    // with nonzero max-content width ..., in proportion to max-content width"
    let c3 = pick(&|c| !free(c) && ms.pct[c] == 0.0 && ms.max[c] > 0.0);
    if !c3.is_empty() {
        return grow(w, &c3, &|c| ms.max[c]);
    }
    // "Otherwise, if there are columns with intrinsic percentage width greater than 0% ..., in
    // proportion to intrinsic percentage width"
    let d = pick(&|c| ms.pct[c] > 0.0);
    if !d.is_empty() {
        return grow(w, &d, &|c| ms.pct[c]);
    }
    // "Otherwise, if there is any such column, the distributed widths of all columns that have
    // originating cells are increased by equal amounts"
    let e = pick(&|c| ms.origin[c]);
    if !e.is_empty() {
        return grow(w, &e, &|_| 1.0);
    }
    // "Otherwise, the distributed widths of all columns are increased by equal amounts"
    let all: Vec<usize> = (0..n).collect();
    grow(w, &all, &|_| 1.0);
}

/// Fixed mode: "columns with indefinite widths are attributed their fair share of the
/// remaining space after the columns with a definite width have been considered, or 0px if
/// there is no remaining space" (§3.1), with §4.7.3's changes.
fn distribute_fixed(ms: &Measures, a: f64) -> Vec<f64> {
    let n = ms.min.len();
    let px = |c: usize| ms.pct[c] == 0.0 && ms.max[c] > 0.0;
    let mut w: Vec<f64> = (0..n).map(|c| if ms.pct[c] > 0.0 { ms.pct[c] / 100.0 * a } else if px(c) { ms.max[c] } else { 0.0 }).collect();
    let sum_px: f64 = (0..n).filter(|&c| px(c)).map(|c| w[c]).sum();
    let sum_pw: f64 = (0..n).filter(|&c| ms.pct[c] > 0.0).map(|c| w[c]).sum();
    // "If, when percentages are resolved based on the assignable table width, the sum of
    // columns widths based on this resolution would exceed the assignable table width, they
    // are instead to be resolved relative to their percentage value such that the sum of
    // columns width meets the assignable table width exactly."
    if sum_px + sum_pw > a && sum_pw > 0.0 {
        let room = (a - sum_px).max(0.0);
        let tp: f64 = ms.pct.iter().sum();
        for c in 0..n {
            if ms.pct[c] > 0.0 {
                w[c] = room * ms.pct[c] / tp;
            }
        }
    }
    let excess = a - w.iter().sum::<f64>();
    if excess > 0.0 && n > 0 {
        // "If there are any columns with no width specified, the excess width is distributed
        // in equally to such columns, otherwise, if there are columns with non-zero length
        // widths from the base assignment, the excess width is distributed proportionally to
        // width among those columns, otherwise, if there are columns with non-zero percentage
        // widths from the base assignment, the excess width is distributed proportionally to
        // percentage width among those columns, otherwise, the excess width is distributed
        // equally to the zero-sized columns"
        let autos: Vec<usize> = (0..n).filter(|&c| ms.pct[c] == 0.0 && !px(c)).collect();
        let lens: Vec<usize> = (0..n).filter(|&c| px(c) && w[c] > 0.0).collect();
        let pcts: Vec<usize> = (0..n).filter(|&c| ms.pct[c] > 0.0 && w[c] > 0.0).collect();
        if !autos.is_empty() {
            for &c in &autos {
                w[c] += excess / autos.len() as f64;
            }
        } else if !lens.is_empty() {
            let t: f64 = lens.iter().map(|&c| w[c]).sum();
            for &c in &lens {
                w[c] += excess * w[c] / t;
            }
        } else if !pcts.is_empty() {
            let t: f64 = pcts.iter().map(|&c| ms.pct[c]).sum();
            for &c in &pcts {
                w[c] += excess * ms.pct[c] / t;
            }
        } else {
            for x in w.iter_mut() {
                *x += excess / n as f64;
            }
        }
    }
    w
}

// ---------------------------------------------------------------------------------------
// The table's own measures
// ---------------------------------------------------------------------------------------

struct Prepared {
    m: Model,
    fixed: bool,
    /// `border-spacing` in the table's inline and block axes; zero when collapsed.
    hs: Au,
    vs: Au,
    /// The table grid box's used border and padding, in its writing mode.
    border: LogicalSides<Au>,
    padding: LogicalSides<Au>,
    cell_border: Vec<LogicalSides<Au>>,
    ms: Measures,
    /// GRIDMIN, GRIDMAX and CAPMIN, border-box sizes.
    grid_min: Au,
    grid_max: Au,
    cap_min: Au,
}

fn sizing_is_fixed<S: StyleSource>(style: &S, wm: WritingMode) -> bool {
    // "A table-root is said to be laid out in fixed mode whenever the computed value of the
    // 'table-layout' property is equal to fixed, and the specified width of the table root is
    // not auto or max-content."
    style.table_layout() == TableLayout::Fixed && !matches!(LogicalSizing::from_style(style, wm).inline, Size::Auto | Size::MaxContent)
}

fn prepare<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, wm: WritingMode, pct_inline: Option<Au>, icb: PhysicalSize) -> Prepared {
    let style = tree.style(id);
    let fixed = sizing_is_fixed(style, wm);
    let m = build(tree, id, wm, fixed);
    let collapse = style.border_collapse() == BorderCollapse::Collapse;
    let sp = style.border_spacing();
    // `hs` goes between columns (the table's inline axis), `vs` between rows. The draft names
    // the first value the horizontal spacing (§3.5.2.1); WPT css-writing-modes
    // border-spacing-vrl-002 and -vlr-003..005 and the browsers apply the first along the
    // table's inline axis whatever its writing mode, the second along its block axis.
    let (hs, vs) = if collapse { (Au::ZERO, Au::ZERO) } else { (sp.horizontal.non_negative(), sp.vertical.non_negative()) };
    let bm = BoxModel::resolve(style, wm, pct_inline);
    let (cell_border, border, padding) = if collapse {
        // "The 'padding' of the table-root is ignored (as if it was set to 0px)."
        let (cells, table) = collapse_borders(tree, id, &m, wm);
        (cells, table, LogicalSides::all(Au::ZERO))
    } else {
        let cells = m.cells.iter().map(|c| BoxModel::resolve(tree.style(c.node), wm, None).border).collect();
        (cells, bm.border, bm.padding)
    };
    let ms = measure(tree, &m, wm, fixed, hs, &cell_border, icb);
    let bp_i = border.inline_sum() + padding.inline_sum();
    // "The undistributable space of the table is the sum of the distances between the borders
    // of consecutive table-cells (and between the border of the table-root and the
    // table-cells)": "the horizontal component of the computed value of the border-spacing
    // property times one plus the number of columns in the table" (with a column at least).
    let spacing = if m.ncols > 0 { f(hs) * (m.ncols + 1) as f64 } else { 0.0 };
    let sum_min: f64 = ms.min.iter().sum();
    let mut sum_max: f64 = ms.max.iter().sum();
    if !fixed {
        // A percentage column asks for its share of the table: the table's max-content width
        // grows until each percentage can be met (what browsers do; css-tables-3 has no text
        // for it yet).
        let total: f64 = ms.pct.iter().sum();
        if total > 0.0 {
            let mut need = sum_max;
            for c in 0..m.ncols {
                if ms.pct[c] > 0.0 {
                    need = need.max(ms.max[c] * 100.0 / ms.pct[c]);
                }
            }
            let rest: f64 = (0..m.ncols).filter(|&c| ms.pct[c] == 0.0).map(|c| ms.max[c]).sum();
            if rest > 0.0 {
                need = need.max(if total < 100.0 { rest * 100.0 / (100.0 - total) } else { f(Au::MAX) / 4.0 });
            }
            sum_max = need.min(f(Au::MAX) / 4.0);
        }
    }
    let grid_min = au(sum_min + spacing) + bp_i;
    let grid_max = au(sum_max + spacing) + bp_i;
    // "The caption width minimum (CAPMIN) is the largest of the table captions min-content
    // contribution."
    let cap_min = m.captions.iter().map(|&c| intrinsic_contribution(tree, c, wm).min_content).max().unwrap_or(Au::ZERO);
    Prepared { m, fixed, hs, vs, border, padding, cell_border, ms, grid_min, grid_max: grid_max.max(grid_min), cap_min }
}

/// The min-content and max-content sizes of a table's content box (sizing.rs adds the border
/// and padding of its style): "The min-content width of a table is the width required to fit
/// all of its columns min-content widths and its undistributable spaces", the same for
/// max-content (§4.1); captions' min-content contributions too.
pub(crate) fn intrinsic_table_sizes<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> IntrinsicSizes {
    let style = tree.style(id);
    let wm = style.writing_mode();
    let p = prepare(tree, id, wm, None, PhysicalSize::new(Au::ZERO, Au::ZERO));
    let min = p.grid_min.max(p.cap_min);
    let max = p.grid_max.max(min);
    let style_bp = BoxModel::resolve(style, wm, None).border_padding_inline();
    IntrinsicSizes::new((min - style_bp).non_negative(), (max - style_bp).non_negative())
}

// ---------------------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum VAlign {
    Baseline,
    Top,
    Middle,
    Bottom,
}

/// A cell after its first layout (css-tables-3 §4.8.2, "Row layout (first pass)").
struct CellRun {
    r: LayoutResult,
    space: ConstraintSpace,
    ov: SizeOverride,
    /// Border box inline size.
    width: Au,
    /// The used border, and border plus padding (used), in the table's writing mode.
    border: LogicalSides<Au>,
    bp: LogicalSides<Au>,
    /// Border plus padding as the cell's own layout used them (from its style).
    style_bp: LogicalSides<Au>,
    content_b: Au,
    /// The border box's block size from content.
    natural: Au,
    /// From the border box's block-start edge.
    baseline: Au,
    valign: VAlign,
    /// The specified block size, border box (zero for none), and a percentage one.
    spec_h: Au,
    pct_h: f64,
}

fn valign_of<S: StyleSource>(style: &S) -> VAlign {
    // css-align-3 §5.4: `align-content` other than `normal` aligns a cell's content in its
    // block axis instead (table.rs `cell_content_offset`); it takes no part in the row's
    // baseline then.
    if style.align_content().position != crate::style::ContentPosition::Normal {
        return VAlign::Top;
    }
    // "Other values do not apply to cells; the cell is aligned at the baseline instead."
    match style.inline_style().vertical_align {
        VerticalAlign::Top => VAlign::Top,
        VerticalAlign::Middle => VAlign::Middle,
        VerticalAlign::Bottom => VAlign::Bottom,
        _ => VAlign::Baseline,
    }
}

fn collapsed<S: StyleSource>(tree: &BoxTree<S>, n: Option<NodeId>) -> bool {
    n.is_some_and(|n| tree.style(n).visibility() == Visibility::Collapse)
}

/// Lay out the table `id` (css-tables-3 §4.2) under `space`, with sizes its parent imposes
/// (`ov`, as a flex or grid item).
pub(crate) fn layout_table<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> LayoutResult {
    let style = tree.style(id);
    let cb_wm = space.writing_mode;
    let wm = style.writing_mode();
    let orth = wm.is_orthogonal_to(cb_wm);
    let icb = space.initial_containing_block;
    let cbm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    // The table's own inline axis: along the containing block's inline axis, or its block axis
    // when orthogonal.
    let (pct_i, avail_i, ov_i, pct_b, avail_b, ov_b) = if !orth {
        (space.percentage_inline, space.available_inline, ov.inline, space.percentage_block, space.available_block, ov.block)
    } else {
        (
            space.percentage_block,
            space.available_block.unwrap_or(space.icb_block_extent()),
            ov.block,
            space.percentage_inline,
            Some(space.available_inline),
            ov.inline,
        )
    };
    let (m_is, m_ie, m_bs, m_be) = if !orth {
        (cbm.margin.inline_start, cbm.margin.inline_end, cbm.margin.block_start, cbm.margin.block_end)
    } else {
        (cbm.margin.block_start, cbm.margin.block_end, cbm.margin.inline_start, cbm.margin.inline_end)
    };
    let avail = (avail_i - m_is.unwrap_or_default() - m_ie.unwrap_or_default()).non_negative();
    let p = prepare(tree, id, wm, pct_i, icb);
    let m = &p.m;
    let (nr, nc) = (m.rows.len(), m.ncols);
    let bp_i = p.border.inline_sum() + p.padding.inline_sum();
    let bp_b = p.border.block_sum() + p.padding.block_sum();
    let sizing = LogicalSizing::from_style(style, wm);

    // §4.7.1 "Computing the table width".
    let table_intr = IntrinsicSizes::new(p.grid_min.max(p.cap_min), p.grid_max.max(p.grid_min).max(p.cap_min));
    let mut intr = || table_intr;
    let mut ctx = AxisContext { percentage_base: pct_i, border_padding: bp_i, box_sizing: style.box_sizing(), stretch: Some(avail), intrinsic: &mut intr };
    let specified = ctx.preferred(sizing.inline);
    let min_w = ctx.minimum(sizing.min_inline);
    let max_w = ctx.maximum(sizing.max_inline);
    // "The used min-width of a table is the greater of the resolved 'min-width', CAPMIN, and
    // GRIDMIN."
    let used_min = min_w.max(p.cap_min).max(p.grid_min);
    // "If the table-root's 'width' property has a computed value (resolving to
    // resolved-table-width) other than auto, the used width is the greater of
    // resolved-table-width, and the used min-width of the table." "If the table-root has
    // 'width: auto', the used width is the greater of min(GRIDMAX, the table's containing block
    // width), the used min-width of the table."
    let tentative = ov_i.or(specified).unwrap_or_else(|| p.grid_max.min(avail));
    let used = tentative.min(max_w).max(used_min);
    // "The assignable table width is the used width of the table minus the total horizontal
    // border spacing (if any)." (and its border and padding)
    let spacing_i = if nc > 0 { p.hs * (nc as i32 + 1) } else { Au::ZERO };
    let assignable = f((used - bp_i - spacing_i).non_negative());
    let widths = to_au(&if p.fixed { distribute_fixed(&p.ms, assignable) } else { distribute_auto(&p.ms, assignable) });

    // Columns' places; `visibility: collapse` columns take no room (§4.9 "Visible tracks").
    let col_vis: Vec<bool> = (0..nc)
        .map(|c| {
            let d = m.cols[c];
            !collapsed(tree, d.col) && !collapsed(tree, d.group.map(|g| m.col_groups[g].node))
        })
        .collect();
    let nvis_c = col_vis.iter().filter(|v| **v).count();
    let mut col_start = vec![Au::ZERO; nc];
    // A collapsed column's box sits where the visible one before it ends, before the spacing
    // after that one (where the next would start when it is the first): its place is not
    // specified (css-tables-3 issue #478), and this is where browsers put it.
    let mut x = if nvis_c > 0 { p.hs } else { Au::ZERO };
    let mut seen = false;
    for c in 0..nc {
        if col_vis[c] {
            col_start[c] = x;
            x += widths[c] + p.hs;
            seen = true;
        } else {
            col_start[c] = if seen { x - p.hs } else { x };
        }
    }
    let grid_inline = x;
    let span_inline = |s: usize, n: usize| -> Au {
        let vis: Vec<usize> = (s..s + n).filter(|&c| col_vis[c]).collect();
        if vis.is_empty() {
            Au::ZERO
        } else {
            vis.iter().map(|&c| widths[c]).sum::<Au>() + p.hs * (vis.len() as i32 - 1)
        }
    };
    let table_inline = if nc > 0 { grid_inline + bp_i } else { used };
    let content_inline = (table_inline - bp_i).non_negative();

    // §4.8.2: each cell laid out once at its width, its block size from its content: "In this
    // hypothetical linebox, cell heights are considered auto, their width (including borders
    // and paddings) is forced to the widths and inner spacings of the columns they span".
    let mut runs: Vec<CellRun> = Vec::with_capacity(m.cells.len());
    for (i, c) in m.cells.iter().enumerate() {
        let cs = tree.style(c.node);
        let width = span_inline(c.col, c.cols);
        let sbm = BoxModel::resolve(cs, wm, Some(content_inline));
        let style_bp = sbm.border_padding();
        let border = p.cell_border[i];
        let bp = LogicalSides::new(
            border.inline_start + sbm.padding.inline_start,
            border.inline_end + sbm.padding.inline_end,
            border.block_start + sbm.padding.block_start,
            border.block_end + sbm.padding.block_end,
        );
        let mut sp = ConstraintSpace::new(wm, width, None, icb);
        sp.percentage_inline = Some(content_inline);
        sp.establishes_bfc = true;
        let inner = (width - bp.inline_sum()).non_negative();
        let ov = SizeOverride { inline: Some(inner + style_bp.inline_sum()), block: None, own_block_from_content: true };
        let r = layout_overridden(tree, c.node, &sp, &ov);
        let cell_wm = cs.writing_mode();
        let content_b = (r.fragment.size_in(wm).block - style_bp.block_sum()).non_negative();
        let natural = content_b + bp.block_sum();
        // "The baseline of a cell is defined as the baseline of the first in-flow line box in
        // the cell, or the first in-flow table-row in the cell, whichever comes first. If there
        // is no such line box or table-row, the baseline is the bottom of content edge of the
        // cell box."
        let own_baseline = if cell_wm.block_flow == wm.block_flow { r.fragment.first_baseline } else { None };
        let baseline = match own_baseline {
            Some(b) => (b - style_bp.block_start) + bp.block_start,
            None => bp.block_start + content_b,
        };
        let sz = LogicalSizing::from_style(cs, wm);
        let spec_h = match sz.block {
            Size::Length(l) => to_border_box(l, bp.block_sum(), cs.box_sizing()),
            _ => Au::ZERO,
        };
        let pct_h = match sz.block {
            Size::Percent(v) | Size::Calc(_, v) => v as f64,
            _ => 0.0,
        };
        runs.push(CellRun { r, space: sp, ov, width, border, bp, style_bp, content_b, natural, baseline, valign: valign_of(cs), spec_h, pct_h });
    }

    // Rows' first-pass heights (§4.8.2).
    let mut row_h = vec![Au::ZERO; nr];
    let mut row_pct = vec![0.0f64; nr];
    let mut auto_row = vec![true; nr];
    // Rows with a fixed height (theirs or a cell's spanning only them): "constrained" when a
    // rowspan's height is given out.
    let mut fixed_row = vec![false; nr];
    // "The maximum distance between the top of the cell box and the baseline over all cells
    // that have 'vertical-align: baseline' is used to set the baseline of the row."
    let mut row_base: Vec<Option<Au>> = vec![None; nr];
    for (i, c) in m.cells.iter().enumerate() {
        if runs[i].valign == VAlign::Baseline {
            let b = runs[i].baseline;
            row_base[c.row] = Some(row_base[c.row].map_or(b, |x| x.max(b)));
        }
    }
    for r in 0..nr {
        if let Some(n) = m.rows[r].node {
            // "the computed 'height' (if definite, percentages being considered 0px) of its
            // corresponding table-row (if any)"
            match LogicalSizing::from_style(tree.style(n), wm).block {
                Size::Length(l) => {
                    row_h[r] = row_h[r].max(l.non_negative());
                    auto_row[r] = false;
                    fixed_row[r] = true;
                }
                Size::Percent(v) | Size::Calc(_, v) => {
                    row_pct[r] = row_pct[r].max(v as f64);
                    auto_row[r] = false;
                }
                _ => {}
            }
        }
    }
    // A row reaches at least down to its baseline, which a cell spanning it and the rows
    // below sets too: a baseline-aligned cell with no line box has its baseline at its content's
    // bottom, so its first row takes its height and the rows below none (as browsers do; the
    // draft's row height counts only the cells spanning the row alone).
    for r in 0..nr {
        if let Some(b) = row_base[r] {
            row_h[r] = row_h[r].max(b);
        }
    }
    let need_of = |i: usize, c: &CellDef, row_base: &[Option<Au>]| -> Au {
        let run = &runs[i];
        let mut h = run.natural.max(run.spec_h);
        if run.valign == VAlign::Baseline {
            if let Some(rb) = row_base[c.row] {
                h = h.max(rb - run.baseline + run.natural);
            }
        }
        h
    };
    for (i, c) in m.cells.iter().enumerate() {
        if c.rows != 1 {
            continue;
        }
        // "the computed 'height' of each cell spanning the current row exclusively (if definite,
        // percentages being treated as 0px), and the minimum height (ROWMIN) required by the
        // cells spanning the row"
        row_h[c.row] = row_h[c.row].max(need_of(i, c, &row_base));
        if runs[i].spec_h > Au::ZERO || runs[i].pct_h > 0.0 {
            auto_row[c.row] = false;
        }
        if runs[i].spec_h > Au::ZERO {
            fixed_row[c.row] = true;
        }
        row_pct[c.row] = row_pct[c.row].max(runs[i].pct_h);
    }
    // "Since during row layout the specified heights of cells in the row were ignored and cells
    // that were spanning more than one row have not been sized correctly, their height will
    // need to be eventually distributed to the set of rows they spanned" (§3.10.2; the draft
    // does not say how, and notes that browsers differ). As WPT's
    // css-tables/tentative/rowspan-height-redistribution.html and the browsers that pass it:
    // - a cell enclosed in another's rows goes before it, else the higher one first, and of
    //   cells over the same rows the taller first (`spans_in_order`);
    // - a cell's missing height goes, evenly, to the rows it spans (after its first) in which
    //   another spanning cell starts: they are likely to grow later;
    // - else to the rows that are not empty (taller than 0) and not fixed, in proportion to
    //   their heights; else to the fixed ones that are not empty, likewise; else, every row
    //   being empty, all to the last.
    // Percentage rows count as not fixed here: the table's height is not known yet.
    let starts_span: Vec<bool> = {
        let mut v = vec![false; nr];
        for c in &m.cells {
            if c.rows > 1 {
                v[c.row] = true;
            }
        }
        v
    };
    for i in spans_in_order(&m.cells, |i| need_of(i, &m.cells[i], &row_base)) {
        let c = m.cells[i];
        let range = c.row..c.row + c.rows;
        let base: Au = row_h[range.clone()].iter().copied().sum();
        let extra = need_of(i, &c, &row_base) - base - p.vs * (c.rows as i32 - 1);
        if extra <= Au::ZERO {
            continue;
        }
        let pick = |keep: &dyn Fn(usize) -> bool| -> Vec<usize> { range.clone().filter(|&j| keep(j)).collect() };
        let others = pick(&|j| j != c.row && starts_span[j]);
        let (rows, even) = if !others.is_empty() {
            (others, true)
        } else {
            let free = pick(&|j| !fixed_row[j] && row_h[j] > Au::ZERO);
            if !free.is_empty() {
                (free, false)
            } else {
                let fixed = pick(&|j| fixed_row[j] && row_h[j] > Au::ZERO);
                if !fixed.is_empty() {
                    (fixed, false)
                } else {
                    (vec![range.end - 1], true)
                }
            }
        };
        let total: f64 = rows.iter().map(|&j| f(row_h[j])).sum();
        let shares: Vec<f64> =
            rows.iter().map(|&j| if even || total <= 0.0 { f(extra) / rows.len() as f64 } else { f(extra) * f(row_h[j]) / total }).collect();
        for (&j, inc) in rows.iter().zip(to_au(&shares)) {
            row_h[j] += inc;
        }
    }

    // A row group's height (a length) is a minimum for its rows and spacing between them, and
    // so can make the table taller (WPT css-tables/tentative/tbody-height-redistribution.html
    // and table-height-redistribution.html; the draft has no section heights). A percentage is
    // of the table's height and is met below, only from the room the table has.
    let group_size = |g: usize| -> (Option<Au>, f64) {
        match m.groups[g].node.map(|n| LogicalSizing::from_style(tree.style(n), wm).block) {
            Some(Size::Length(l)) => (Some(l.non_negative()), 0.0),
            Some(Size::Percent(v)) => (None, v as f64),
            Some(Size::Calc(l, v)) => (Some(l.non_negative()), v as f64),
            _ => (None, 0.0),
        }
    };
    let rows_of = |g: usize| m.groups[g].start..m.groups[g].end;
    let inner_spacing = |g: usize| p.vs * (m.groups[g].end - m.groups[g].start).saturating_sub(1) as i32;
    let kinds = RowKinds { pct: &row_pct, auto: &auto_row, fixed: &fixed_row };
    for g in 0..m.groups.len() {
        if let (Some(l), pct) = group_size(g) {
            if pct == 0.0 && !rows_of(g).is_empty() {
                let want = l - inner_spacing(g);
                let have: Au = row_h[rows_of(g)].iter().copied().sum();
                if want > have {
                    grow_rows(&mut row_h, rows_of(g), want - have, f(l), &kinds);
                }
            }
        }
    }

    // §4.8.1 "Computing the table height": "The height of a table is the sum of the row heights
    // plus any cell spacing or borders. If the table has a 'height' property with a value other
    // than auto, it is treated as a minimum height for the table grid".
    let spacing_b = if nr > 0 { p.vs * (nr as i32 + 1) } else { Au::ZERO };
    let rows_sum: Au = row_h.iter().copied().sum();
    let mut zero = || IntrinsicSizes::ZERO;
    let mut bctx = AxisContext {
        percentage_base: pct_b,
        border_padding: bp_b,
        box_sizing: style.box_sizing(),
        stretch: avail_b.map(|b| (b - m_bs.unwrap_or_default() - m_be.unwrap_or_default()).max(bp_b)),
        intrinsic: &mut zero,
    };
    let keyword = |s: Size| matches!(s, Size::MinContent | Size::MaxContent | Size::FitContent(_));
    let spec_b = ov_b.or_else(|| if keyword(sizing.block) { None } else { bctx.preferred(sizing.block) });
    let min_b = if keyword(sizing.min_block) { bp_b } else { bctx.minimum(sizing.min_block) };
    let max_b = if keyword(sizing.max_block) { Au::MAX } else { bctx.maximum(sizing.max_block) };
    let wanted = clamp(spec_b.unwrap_or(bp_b), min_b, max_b);
    let grid_block = (rows_sum + spacing_b + bp_b).max(wanted);
    // §4.8.5 "Distribution algorithm", by sections as WPT css-tables/tentative/
    // table-height-redistribution.html and tbody-height-redistribution.html (and the browsers)
    // give the table's extra height: a section with a percentage height first grows to it (of
    // the table's content height, only from the room there is: a percentage never makes the
    // table taller); the rest goes to the table-row-groups (the header and footer only when
    // there is no other section): those with an auto height first, else those with a length,
    // else those with a percentage, each in proportion to its height or equally when all are
    // empty. A section passes what it gains to its rows (`grow_rows`). The draft's weighted
    // mean of base and reference heights is what this gives when every row is in one section.
    if nr > 0 {
        let target = grid_block - bp_b - spacing_b;
        let table_content = f((grid_block - bp_b).non_negative());
        let mut left = target - row_h.iter().copied().sum::<Au>();
        let groups: Vec<usize> = (0..m.groups.len()).filter(|&g| !rows_of(g).is_empty()).collect();
        let held = |row_h: &[Au], g: usize| -> Au { row_h[rows_of(g)].iter().copied().sum() };
        for &g in &groups {
            let pct = group_size(g).1;
            if pct > 0.0 && left > Au::ZERO {
                let size = Au((pct / 100.0 * table_content).round() as i32);
                let want = size - inner_spacing(g) - held(&row_h, g);
                let give = want.min(left);
                if give > Au::ZERO {
                    let reached = held(&row_h, g) + give + inner_spacing(g);
                    grow_rows(&mut row_h, rows_of(g), give, f(reached), &kinds);
                    left -= give;
                }
            }
        }
        if left > Au::ZERO {
            let bodies: Vec<usize> = groups.iter().copied().filter(|&g| m.groups[g].body).collect();
            let takers = if bodies.is_empty() { groups.clone() } else { bodies };
            let auto: Vec<usize> = takers.iter().copied().filter(|&g| group_size(g) == (None, 0.0)).collect();
            let length: Vec<usize> = takers.iter().copied().filter(|&g| matches!(group_size(g), (Some(_), p) if p == 0.0)).collect();
            let chosen = if !auto.is_empty() {
                auto
            } else if !length.is_empty() {
                length
            } else {
                takers
            };
            let sizes: Vec<f64> = chosen.iter().map(|&g| f(held(&row_h, g))).collect();
            let total: f64 = sizes.iter().sum();
            let shares: Vec<f64> = sizes
                .iter()
                .map(|&h| if total > 0.0 { f(left) * h / total } else { f(left) / chosen.len() as f64 })
                .collect();
            for (&g, give) in chosen.iter().zip(to_au(&shares)) {
                if give > Au::ZERO {
                    let size = held(&row_h, g) + give + inner_spacing(g);
                    grow_rows(&mut row_h, rows_of(g), give, f(size), &kinds);
                }
            }
        }
    }

    // Rows' places. A collapsed row takes its share of the table's height and is then taken
    // out with it (WPT css-tables/visibility-collapse-row-004: three rows in a 150px table, one
    // collapsed: 100 tall); one collapsed itself takes no spacing either
    // (visibility-collapse-border-spacing-001); rows collapsed by their group keep their
    // spacing, as browsers do (no WPT test decides). A collapsed row's box sits where the row
    // before it ends, as a collapsed column's.
    let row_vis: Vec<bool> = (0..nr).map(|r| !collapsed(tree, m.rows[r].node) && !collapsed(tree, m.groups[m.rows[r].group].node)).collect();
    let row_spaced: Vec<bool> = (0..nr).map(|r| !collapsed(tree, m.rows[r].node)).collect();
    let nvis_r = row_spaced.iter().filter(|v| **v).count();
    let mut row_y = vec![Au::ZERO; nr];
    let mut y = if nvis_r > 0 { p.vs } else { Au::ZERO };
    let mut seen = false;
    for r in 0..nr {
        if row_spaced[r] {
            row_y[r] = y;
            y += if row_vis[r] { row_h[r] } else { Au::ZERO } + p.vs;
            seen = true;
        } else {
            row_y[r] = if seen { y - p.vs } else { y };
        }
    }
    let grid_rows_block = y;
    let span_block = |s: usize, n: usize| -> Au {
        let vis: Vec<usize> = (s..s + n).filter(|&r| row_spaced[r]).collect();
        if vis.is_empty() {
            Au::ZERO
        } else {
            vis.iter().map(|&r| if row_vis[r] { row_h[r] } else { Au::ZERO }).sum::<Au>() + p.vs * (vis.len() as i32 - 1)
        }
    };
    let grid_bb = if nr > 0 { grid_rows_block + bp_b } else { grid_block };
    let grid_content_b = (grid_bb - bp_b).non_negative();

    // Captions (§4.9), each laid out as a block in the table's width and stacked with its
    // margins. The draft collapses the margins of captions next to each other ("any necessary
    // extra top margin remaining after collapsing margins with the previous caption"); WPT
    // css-tables/tentative/caption.html ("Caption margins": two captions with 20px margins at
    // 20 and 90, the grid at 140) and the browsers add them, and so does this: a caption box
    // is its own formatting context and its margins stay its own.
    let mut cap_space = ConstraintSpace::new(wm, table_inline, None, icb);
    cap_space.establishes_bfc = true;
    let mut caps: Vec<(NodeId, LayoutResult, bool)> = Vec::new();
    for &c in &m.captions {
        let top = tree.style(c).caption_side() == crate::style::CaptionSide::Top;
        caps.push((c, layout_block_level(tree, c, &cap_space), top));
    }
    let stack_caps = |top: bool| -> (Vec<(usize, Au)>, Au) {
        let mut placed = Vec::new();
        let mut cursor = Au::ZERO;
        for (i, (_, r, t)) in caps.iter().enumerate() {
            if *t != top {
                continue;
            }
            let at = cursor + r.start_margin.resolve();
            placed.push((i, at));
            cursor = at + r.fragment.size_in(wm).block + r.end_margin.resolve();
        }
        (placed, cursor)
    };
    let (top_caps, cap_top) = stack_caps(true);
    let (bottom_caps, cap_bottom) = stack_caps(false);

    // The fragment's content box starts at the grid's border and padding, measured from the
    // wrapper's top; grid positions are moved down by the top captions.
    let bp_start_i = p.border.inline_start + p.padding.inline_start;
    let bp_start_b = p.border.block_start + p.padding.block_start;
    let grid_at = |v: LogicalVec| LogicalVec::new(v.inline, v.block + cap_top);
    let rel_base = (content_inline, Some(grid_content_b));
    let rel = |n: NodeId| relative_offset(tree.style(n), wm, rel_base.0, rel_base.1);

    // Cells' final boxes (§4.8.5, §4.9): "cell boxes that are smaller than the collective
    // height of the rows they span receive extra top and/or bottom padding such that their
    // content does not move vertically but their top/bottom edges meet the ones of the
    // first/last row they span." Where the content sits follows 'vertical-align': "baseline:
    // The baseline of the cell is aligned with the baseline of the other cells of the first row
    // it spans", "top: The top of the cell box is aligned with the top of the first row it
    // spans", "bottom: The bottom of the cell box is aligned with the bottom of the last row it
    // spans", "middle: The center of the cell is aligned with the center of the rows it spans".
    let table_height_given = !matches!(sizing.block, Size::Auto);
    let mut cell_frags: Vec<(ChildFragment, Au)> = Vec::with_capacity(m.cells.len());
    for (i, c) in m.cells.iter().enumerate() {
        let run = &runs[i];
        let h = span_block(c.row, c.rows);
        let free = (h - run.natural).non_negative();
        let cs = tree.style(c.node);
        let off = if cs.align_content().position != crate::style::ContentPosition::Normal {
            // css-align-3 §5.4: "The align-content property applies along the block axis" of
            // block containers, table cells among them: the cell's contents as a unit in its
            // content box, safe unless the cell scrolls in its block axis.
            let scrolls = if wm.is_horizontal() { cs.overflow_y() } else { cs.overflow_x() }.is_scroll_container();
            crate::block::block_content_offset(cs, h - run.natural, scrolls)
        } else {
            match run.valign {
                VAlign::Top => Au::ZERO,
                VAlign::Bottom => free,
                VAlign::Middle => free / 2,
                VAlign::Baseline => row_base[c.row].map_or(Au::ZERO, |b| (b - run.baseline).max(Au::ZERO)).min(free),
            }
        };
        // "Resolve percentage heights in table-cell content": a second layout "if the cell is
        // considered to have its height specified explicitly" ("if the computed height of the
        // cell is a length, or if the computed height of its table-root ancestor is a length or
        // percentage"), done for cells with a child whose block size is a percentage.
        let explicit = run.spec_h > Au::ZERO || table_height_given;
        let pct_child = explicit
            && tree.box_children(c.node).any(|k| {
                let s = LogicalSizing::from_style(tree.style(k), wm);
                matches!(s.block, Size::Percent(_) | Size::Calc(..)) || matches!(s.min_block, Size::Percent(_) | Size::Calc(..))
            });
        // A positioned cell is the containing block of its positioned boxes: its padding box at
        // its final size, so it is laid out again at that size (its content at the top as
        // before, then moved by `off` like the rest; the positioned boxes are moved back).
        let positioned = crate::contain::contains_absolute(tree, c.node);
        let style_border_b = run.style_bp.block_sum() - (run.bp.block_sum() - run.border.block_sum());
        let (r, off, content_b) = if pct_child {
            let inner_b = (h - run.bp.block_sum()).non_negative();
            let ov = SizeOverride { block: Some(inner_b + run.style_bp.block_sum()), own_block_from_content: false, ..run.ov };
            (layout_overridden(tree, c.node, &run.space, &ov), Au::ZERO, inner_b)
        } else if positioned && (h != run.natural || run.border != LogicalSides::from_physical(&cs.border_width().map(Au::non_negative), wm)) {
            let ov = SizeOverride { block: Some((h - run.border.block_sum() + style_border_b).non_negative()), own_block_from_content: false, ..run.ov };
            (layout_overridden(tree, c.node, &run.space, &ov), off, run.content_b)
        } else {
            (run.r.clone(), off, run.content_b)
        };
        let cell_wm = cs.writing_mode();
        let old = &r.fragment;
        let mut frag: Fragment = (**old).clone();
        let pad_b_start = run.bp.block_start - run.border.block_start + off;
        let pad_b_end = (h - content_b - run.bp.block_start - off - run.border.block_end).max(Au::ZERO);
        let padding = LogicalSides::new(
            run.bp.inline_start - run.border.inline_start,
            run.bp.inline_end - run.border.inline_end,
            pad_b_start,
            pad_b_end,
        );
        frag.size = LogicalSize::new(run.width, h).convert(wm, cell_wm);
        frag.border = run.border.convert(wm, cell_wm);
        frag.padding = padding.convert(wm, cell_wm);
        // Baselines and the static positions of positioned boxes inside move with the content.
        let shift_b = (frag.border.block_start + frag.padding.block_start) - (old.border.block_start + old.padding.block_start);
        frag.first_baseline = old.first_baseline.map(|b| b + shift_b);
        frag.last_baseline = old.last_baseline.map(|b| b + shift_b);
        if positioned {
            // The positioned boxes it placed belong to its padding box, which has not moved:
            // they go back by the content's move.
            let shift_i = (frag.border.inline_start + frag.padding.inline_start) - (old.border.inline_start + old.padding.inline_start);
            for k in frag.children.iter_mut().filter(|k| !k.in_flow) {
                k.offset = LogicalVec::new(k.offset.inline - shift_i, k.offset.block - shift_b);
            }
        }
        let old_phys = old.physical_border_padding();
        let new_phys = frag.physical_border_padding();
        let (dx, dy) = (new_phys.left - old_phys.left, new_phys.top - old_phys.top);
        if dx != Au::ZERO || dy != Au::ZERO {
            for o in tree.node(c.node).out_of_flow.borrow_mut().iter_mut() {
                o.point = PhysicalPoint::new(o.point.x + dx, o.point.y + dy);
            }
        }
        let content_bottom = run.bp.block_start + off + content_b;
        let at = LogicalVec::new(col_start[c.col], row_y[c.row]);
        let rv = rel(c.node);
        cell_frags.push((
            ChildFragment {
                offset: LogicalVec::new(at.inline + rv.inline, at.block + rv.block),
                fragment: Arc::new(frag),
                margin: LogicalSides::all(Au::ZERO),
                in_flow: true,
            },
            content_bottom,
        ));
    }
    // "If a row doesn't have any cell that has 'vertical-align: baseline', the baseline of that
    // row is the bottom content edge of the lowest cell in the row."
    let mut row_line: Vec<Option<Au>> = row_base.clone();
    for (i, c) in m.cells.iter().enumerate() {
        if row_base[c.row].is_none() {
            let b = cell_frags[i].1;
            row_line[c.row] = Some(row_line[c.row].map_or(b, |x| x.max(b)));
        }
    }

    // Assemble: rows into row groups into the table, cells into their rows.
    let mut children: Vec<ChildFragment> = Vec::new();
    let mut found = FoundOutOfFlow::default();
    let grid_inner_inline = if nvis_c > 0 { (grid_inline - p.hs * 2).non_negative() } else { Au::ZERO };
    let gx0 = if nvis_c > 0 { p.hs } else { Au::ZERO };
    for &(i, at) in &top_caps {
        push_caption(tree, &caps[i], LogicalVec::new(-bp_start_i, at - bp_start_b), &rel, &mut children, &mut found);
    }
    // Columns and column groups (css-tables-3 §4.9): "the rectangle whose width/height is the
    // sum of the widths/heights of all spanned visible columns/rows" (a column group spans all
    // the rows).
    let rows_inner = if nvis_r > 0 { (grid_rows_block - p.vs * 2).non_negative() } else { Au::ZERO };
    let gy0 = if nvis_r > 0 { p.vs } else { Au::ZERO };
    // A column box over collapsed columns only is 0 tall, as browsers make it.
    let col_block = |s: usize, e: usize| if (s..e).any(|c| col_vis[c]) { rows_inner } else { Au::ZERO };
    let col_frags = |s: usize, e: usize, origin: LogicalVec| -> Vec<ChildFragment> {
        let mut out = Vec::new();
        let mut c = s;
        while c < e {
            let node = m.cols[c].col;
            let mut end = c + 1;
            while end < e && m.cols[end].col == node && node.is_some() {
                end += 1;
            }
            if let Some(n) = node {
                let at = LogicalVec::new(col_start[c] - origin.inline, gy0 - origin.block);
                out.push(ChildFragment {
                    offset: at,
                    fragment: Arc::new(empty_fragment(n, wm, LogicalSize::new(span_inline(c, end - c), col_block(c, end)))),
                    margin: LogicalSides::all(Au::ZERO),
                    in_flow: true,
                });
            }
            c = end;
        }
        out
    };
    let rows_end = if nvis_r > 0 { grid_rows_block - p.vs } else { Au::ZERO };
    let mut covered = 0;
    for g in &m.col_groups {
        if g.start > covered {
            children.extend(col_frags(covered, g.start, LogicalVec::new(Au::ZERO, Au::ZERO)).into_iter().map(|cf| move_by(cf, LogicalVec::new(Au::ZERO, cap_top))));
        }
        let gs = if g.start < nc { col_start[g.start] } else { grid_inline };
        let origin = LogicalVec::new(gs, gy0);
        let mut f = empty_fragment(g.node, wm, LogicalSize::new(if g.end > g.start { span_inline(g.start, g.end - g.start) } else { Au::ZERO }, col_block(g.start, g.end)));
        f.children = col_frags(g.start, g.end, origin);
        children.push(ChildFragment { offset: grid_at(origin), fragment: Arc::new(f), margin: LogicalSides::all(Au::ZERO), in_flow: true });
        covered = covered.max(g.end);
    }
    if covered < nc {
        children.extend(col_frags(covered, nc, LogicalVec::new(Au::ZERO, Au::ZERO)).into_iter().map(|cf| move_by(cf, LogicalVec::new(Au::ZERO, cap_top))));
    }

    let mut cells_of_row: Vec<Vec<usize>> = vec![Vec::new(); nr];
    for (i, c) in m.cells.iter().enumerate() {
        cells_of_row[c.row].push(i);
    }
    let mut cell_frags: Vec<Option<ChildFragment>> = cell_frags.into_iter().map(|(cf, _)| Some(cf)).collect();
    let mut next_loose = 0;
    let mut loose = m.loose.clone();
    loose.sort_by_key(|&(_, r)| r);
    // A table with sections but no rows: its height goes to its sections as it would to rows,
    // the bodies first, equally (WPT css-tables/tentative/table-height-redistribution.html
    // "single empty tbody": the tbody is as tall as the table).
    let mut empty_h = vec![Au::ZERO; m.groups.len()];
    if nr == 0 && !m.groups.is_empty() {
        let bodies: Vec<usize> = (0..m.groups.len()).filter(|&g| m.groups[g].body).collect();
        let takers: Vec<usize> = if bodies.is_empty() { (0..m.groups.len()).collect() } else { bodies };
        let share = vec![f(grid_content_b) / takers.len() as f64; takers.len()];
        for (&g, h) in takers.iter().zip(to_au(&share)) {
            empty_h[g] = h;
        }
    }
    let mut empty_y = Au::ZERO;
    for (gi, g) in m.groups.iter().enumerate() {
        let g_y = if g.start < nr { row_y[g.start] } else { rows_end + empty_y };
        let g_h = if g.end > g.start { span_block(g.start, g.end - g.start) } else { empty_h[gi] };
        empty_y += empty_h[gi];
        let g_origin = LogicalVec::new(gx0, g_y);
        let mut g_children: Vec<ChildFragment> = Vec::new();
        let mut g_found = FoundOutOfFlow::default();
        // Where a box sits: in its row group's fragment when the group has a box, else in the
        // table's.
        let in_group = g.node.is_some();
        for r in g.start..g.end {
            let r_origin = LogicalVec::new(gx0, row_y[r]);
            let mut r_children: Vec<ChildFragment> = Vec::new();
            let mut r_found = FoundOutOfFlow::default();
            let row_node = m.rows[r].node;
            for &i in &cells_of_row[r] {
                let mut cf = cell_frags[i].take().unwrap();
                let parent_origin = if row_node.is_some() {
                    r_origin
                } else if in_group {
                    g_origin
                } else {
                    LogicalVec::new(Au::ZERO, -cap_top)
                };
                cf.offset = LogicalVec::new(cf.offset.inline - parent_origin.inline, cf.offset.block - parent_origin.block);
                let has_oof = !tree.node(m.cells[i].node).out_of_flow.borrow().is_empty();
                let list = if row_node.is_some() {
                    &mut r_children
                } else if in_group {
                    &mut g_children
                } else {
                    &mut children
                };
                list.push(cf);
                if has_oof {
                    let idx = list.len() - 1;
                    let target = if row_node.is_some() {
                        &mut r_found
                    } else if in_group {
                        &mut g_found
                    } else {
                        &mut found
                    };
                    target.from_children.push((idx, m.cells[i].node));
                }
            }
            if let Some(rn) = row_node {
                let size = LogicalSize::new(grid_inner_inline, if row_vis[r] { row_h[r] } else { Au::ZERO });
                finish_box(tree, rn, wm, size, LogicalSides::all(Au::ZERO), LogicalSides::all(Au::ZERO), &mut r_children, r_found, icb);
                let mut rf = empty_fragment(rn, wm, size);
                rf.children = r_children;
                rf.first_baseline = row_line[r];
                rf.last_baseline = row_line[r];
                let rv = rel(rn);
                let at = if in_group { LogicalVec::new(Au::ZERO, row_y[r] - g_y) } else { grid_at(r_origin) };
                let cf = ChildFragment {
                    offset: LogicalVec::new(at.inline + rv.inline, at.block + rv.block),
                    fragment: Arc::new(rf),
                    margin: LogicalSides::all(Au::ZERO),
                    in_flow: true,
                };
                let has_oof = !tree.node(rn).out_of_flow.borrow().is_empty();
                if in_group {
                    g_children.push(cf);
                    if has_oof {
                        g_found.from_children.push((g_children.len() - 1, rn));
                    }
                } else {
                    children.push(cf);
                    if has_oof {
                        found.from_children.push((children.len() - 1, rn));
                    }
                }
            }
        }
        if let Some(gn) = g.node {
            let size = LogicalSize::new(grid_inner_inline, g_h);
            finish_box(tree, gn, wm, size, LogicalSides::all(Au::ZERO), LogicalSides::all(Au::ZERO), &mut g_children, g_found, icb);
            let mut gf = empty_fragment(gn, wm, size);
            gf.children = g_children;
            let rv = rel(gn);
            let at = grid_at(g_origin);
            children.push(ChildFragment {
                offset: LogicalVec::new(at.inline + rv.inline, at.block + rv.block),
                fragment: Arc::new(gf),
                margin: LogicalSides::all(Au::ZERO),
                in_flow: true,
            });
            if !tree.node(gn).out_of_flow.borrow().is_empty() {
                found.from_children.push((children.len() - 1, gn));
            }
        }
        // Positioned children of a tree that was not fixed up: their static position is the
        // start of the row they come before.
        while next_loose < loose.len() && loose[next_loose].1 < g.end {
            let (n, r) = loose[next_loose];
            let yy = if r < nr { row_y[r] } else { grid_rows_block };
            found.own.push((n, grid_at(LogicalVec::new(gx0, yy))));
            next_loose += 1;
        }
    }
    while next_loose < loose.len() {
        let (n, _) = loose[next_loose];
        found.own.push((n, grid_at(LogicalVec::new(gx0, grid_rows_block))));
        next_loose += 1;
    }
    for &(i, at) in &bottom_caps {
        let y0 = cap_top + grid_bb;
        push_caption(tree, &caps[i], LogicalVec::new(-bp_start_i, y0 + at - bp_start_b), &rel, &mut children, &mut found);
    }

    // "The baseline of a table-root is the baseline of its first row, if any. Otherwise, it is
    // the bottom content edge of the table-root."
    let first_row = (0..nr).find(|&r| row_vis[r]);
    let last_row = (0..nr).rev().find(|&r| row_vis[r]);
    let base_at = |r: usize| bp_start_b + cap_top + row_y[r] + row_line[r].unwrap_or(Au::ZERO);
    let content_bottom = bp_start_b + cap_top + grid_content_b;
    let first_baseline = Some(first_row.map_or(content_bottom, base_at));
    let last_baseline = Some(last_row.map_or(content_bottom, base_at));

    let size = LogicalSize::new(table_inline, cap_top + grid_bb + cap_bottom);
    finish_box(tree, id, wm, size, p.border, p.padding, &mut children, found, icb);
    let fragment = Fragment { node: id, writing_mode: wm, size, border: p.border, padding: p.padding, children, first_baseline, last_baseline };

    // Margins: "a table can be centered using left and right auto margins".
    let (ms, me) = if !orth && ov.inline.is_none() && space.inline_sizing == InlineSizing::Stretch {
        solve_inline_margins(space.available_inline, table_inline, m_is, m_ie)
    } else {
        (m_is.unwrap_or_default(), m_ie.unwrap_or_default())
    };
    let (mbs, mbe) = (m_bs.unwrap_or_default(), m_be.unwrap_or_default());
    let margin = if !orth { LogicalSides::new(ms, me, mbs, mbe) } else { LogicalSides::new(mbs, mbe, ms, me) };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin,
        // A table establishes a formatting context: its margins do not collapse with its
        // children's (CSS 2.2 §8.3.1).
        start_margin: CollapsedMargin::new(margin.block_start),
        end_margin: CollapsedMargin::new(margin.block_end),
        collapses_through: false,
    }
}

fn move_by(mut cf: ChildFragment, by: LogicalVec) -> ChildFragment {
    cf.offset = LogicalVec::new(cf.offset.inline + by.inline, cf.offset.block + by.block);
    cf
}

fn empty_fragment(node: NodeId, wm: WritingMode, size: LogicalSize) -> Fragment {
    Fragment {
        node,
        writing_mode: wm,
        size,
        border: LogicalSides::all(Au::ZERO),
        padding: LogicalSides::all(Au::ZERO),
        children: Vec::new(),
        first_baseline: None,
        last_baseline: None,
    }
}

fn push_caption<S: StyleSource>(
    tree: &BoxTree<S>,
    cap: &(NodeId, LayoutResult, bool),
    at: LogicalVec,
    rel: &dyn Fn(NodeId) -> LogicalVec,
    children: &mut Vec<ChildFragment>,
    found: &mut FoundOutOfFlow,
) {
    let (n, r, _) = cap;
    let rv = rel(*n);
    // Laid out as a block in the table's width: its inline offset is its inline-start margin
    // (block flow's §10.3.3 solution) from the wrapper's edge, which is `at.inline` from the
    // children's frame (it starts after the grid's border and padding).
    children.push(ChildFragment {
        offset: LogicalVec::new(at.inline + r.margin.inline_start + rv.inline, at.block + rv.block),
        fragment: r.fragment.clone(),
        margin: r.margin,
        in_flow: true,
    });
    if !tree.node(*n).out_of_flow.borrow().is_empty() {
        found.from_children.push((children.len() - 1, *n));
    }
}

/// What kind of height each row has: a percentage (of its section), auto (neither a length nor
/// a percentage, its cells' included), a length.
struct RowKinds<'a> {
    pct: &'a [f64],
    auto: &'a [bool],
    fixed: &'a [bool],
}

/// Gives `extra` to the rows `rows` of a section `size` tall (WPT css-tables/tentative/
/// tbody-height-redistribution.html, as browsers): rows with a percentage first grow to it, in
/// order, as far as `extra` goes; the rest goes to the auto rows (an empty one too), else the
/// rows with a length, else those with a percentage, else all, in proportion to their heights or
/// equally when all are 0. Linear in the rows.
fn grow_rows(row_h: &mut [Au], rows: std::ops::Range<usize>, extra: Au, size: f64, k: &RowKinds) {
    let mut left = extra;
    for r in rows.clone() {
        if left <= Au::ZERO {
            return;
        }
        if k.pct[r] > 0.0 {
            let want = Au((k.pct[r] / 100.0 * size).round() as i32) - row_h[r];
            let give = want.min(left);
            if give > Au::ZERO {
                row_h[r] += give;
                left -= give;
            }
        }
    }
    if left <= Au::ZERO {
        return;
    }
    let pick = |keep: &dyn Fn(usize) -> bool| -> Vec<usize> { rows.clone().filter(|&r| keep(r)).collect() };
    let mut chosen = pick(&|r| k.auto[r]);
    if chosen.is_empty() {
        chosen = pick(&|r| k.fixed[r]);
    }
    if chosen.is_empty() {
        chosen = pick(&|r| k.pct[r] > 0.0);
    }
    if chosen.is_empty() {
        chosen = pick(&|_| true);
    }
    if chosen.is_empty() {
        return;
    }
    let total: f64 = chosen.iter().map(|&r| f(row_h[r])).sum();
    let shares: Vec<f64> =
        chosen.iter().map(|&r| if total > 0.0 { f(left) * f(row_h[r]) / total } else { f(left) / chosen.len() as f64 }).collect();
    for (&r, give) in chosen.iter().zip(to_au(&shares)) {
        row_h[r] += give;
    }
}

/// The cells spanning more than one row, in the order their heights are given to their rows
/// (WPT css-tables/tentative/rowspan-height-redistribution.html): a cell whose rows lie within
/// another's first, else the one starting higher; of cells over the same rows, the one that
/// needs more first. Sorting by the row after the last (then the first row, later first) gives
/// that: an enclosed cell ends no later and starts no earlier than the one around it.
fn spans_in_order(cells: &[CellDef], need: impl Fn(usize) -> Au) -> Vec<usize> {
    let mut v: Vec<(usize, usize, std::cmp::Reverse<usize>, std::cmp::Reverse<Au>)> = (0..cells.len())
        .filter(|&i| cells[i].rows > 1)
        .map(|i| (i, cells[i].row + cells[i].rows, std::cmp::Reverse(cells[i].row), std::cmp::Reverse(need(i))))
        .collect();
    v.sort_by(|a, b| (a.1, a.2, a.3).cmp(&(b.1, b.2, b.3)));
    v.into_iter().map(|t| t.0).collect()
}
