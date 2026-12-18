//! Fragmentation (ล1): pages and columns (css-break-3), multi-column layout (css-multicol-1),
//! written from the specifications; each rule quotes the line it follows.
//!
//! How it runs. A box is laid out once as a continuous flow (block.rs and the rest), then the
//! flow is cut: "Each fragmentation break ... ends layout of the fragmented box in the current
//! fragmentainer and causes the remaining content to be laid out in the next fragmentainer"
//! (css-break-3 §2). The cut walks the fragment tree with a cursor (a fragmentainer and a place
//! in it): a child that fits where the cursor stands is placed whole without being looked into;
//! one that does not is broken inside (its own children cut the same way) or moved on whole, by
//! the rules of §4.4. What a break pushes on makes the box longer, as §5.3 says: "A
//! fragmentation break that pushes content to the next fragmentainer effectively increases the
//! block size of a box's contents". Each box that crosses a break becomes one fragment per
//! fragmentainer, with the same node.
//!
//! Units. The children of a block container are cut between "units": a block-level box, or a
//! line box (lines are monolithic; a line is the inline-level fragments of one line, found by
//! where they sit, since inline.rs keeps no line box fragment). In a flex, grid or table
//! container the units are rows: the items whose block ranges overlap, which "fragment
//! independently" (§2.1 "Parallel Fragmentation Flows"): each item breaks on its own, the row
//! ends where its longest item ends, and an item that has to move whole takes its row with it.
//! Floats and positioned boxes are placed where their place in the flow went, and cut on their
//! own.
//!
//! How much it costs. Units are found once per fragment (sorting a grid's items by row:
//! n log n) and kept for every cut of the same tree. A run that only measures (balancing
//! columns) jumps over the units that fit in a column with one binary search, so each column
//! looks only at what lies in it, and the break it ends with. Balancing tries the content
//! shared equally first (the answer when it breaks anywhere), then heights upward from it in
//! doubling steps sized by what spilled over, then a binary search between the last two, each
//! try ending as soon as it needs one column too many. A fragment with no children (the
//! thousands of items of a grid) is read from itself and kept in no map.
//!
//! TODO: positioned boxes in a multicol container: the static positions of those whose
//! containing block is outside it are not mapped through its columns (the boxes are placed
//! from the unbroken flow), and those whose containing block is the container go with its last
//! stretch between spanners; `left`/`right`/`recto`/`verso` inside columns cut by pages;
//! the extra size at a break counted against `min-height`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use crate::block::{layout_block_level, resolve_block_constraints, resolve_inline_size, CollapsedMargin, DocumentLayout, LayoutResult, SizeOverride};
use crate::constraint::ConstraintSpace;
use crate::fragment::{ChildFragment, Fragment};
use crate::geom::{Au, BlockFlow, LogicalSides, LogicalSize, LogicalVec, PhysicalSize, WritingMode};
use crate::sizing::{clamp, BoxModel, IntrinsicSizes, LogicalSizing};
use crate::style::{BoxDecorationBreak, BreakBetween, BreakKind, ColumnFill, ColumnSpan, DisplayInner, StyleSource, Size, TablePart};
use crate::tree::{BoxTree, NodeId, NodeKind};

/// The fragments of a cut flow: for each fragmentainer, the pieces of the fragmented root in it
/// (one, or none past its end), placed at their block offset from the fragmentainer's
/// block-start edge.
pub type FragmentedFlow = Vec<Vec<ChildFragment>>;

/// A place in a fragmentation context: fragmentainer `k`, `y` from its block-start edge.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Pos {
    k: usize,
    y: Au,
}

/// What a box's children are cut under.
#[derive(Clone, Copy, Debug)]
struct Level {
    /// Where content at this level starts in a fragmentainer it continues into: below the
    /// cloned border and padding of the boxes around it (`box-decoration-break: clone`).
    top: Au,
    /// Room kept at the end of each fragmentainer for cloned borders and paddings below.
    reserve: Au,
    /// An ancestor has `break-inside: avoid` (rules 2 and 4).
    avoid: bool,
    /// The box may ask its parent to break before it instead of inside it.
    may_push: bool,
    /// Rules dropped: 0 none, 1 rule 3 (orphans and widows), 2 rules 1, 2 and 4 too.
    relax: u8,
}

enum Fail {
    /// The box asks to be moved on whole (a break before it).
    Push,
    /// More fragmentainers than allowed (a measuring run of column balancing).
    Stop,
}

/// The page a forced page break asks the next content to begin on (css-break-3 §3.1:
/// "left: Force one or two page breaks before/after the principal box so that the next page is
/// formatted as a left page", "recto: ... a right page in a left-to-right spread or a left page
/// in a right-to-left spread").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Any,
    Left,
    Right,
    Recto,
    Verso,
}

/// A break value as layout reads it in one kind of context.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Brk {
    Auto,
    Avoid,
    Forced(Side),
}

impl Brk {
    fn forced(self) -> bool {
        matches!(self, Brk::Forced(_))
    }
}

fn classify(b: BreakBetween, kind: BreakKind) -> Brk {
    if b.forces(kind) {
        Brk::Forced(match b {
            BreakBetween::Left => Side::Left,
            BreakBetween::Right => Side::Right,
            BreakBetween::Recto => Side::Recto,
            BreakBetween::Verso => Side::Verso,
            _ => Side::Any,
        })
    } else if b.avoids(kind) {
        Brk::Avoid
    } else {
        Brk::Auto
    }
}

/// "When multiple forced break values apply to a single break point, they combine such that all
/// types of break are honored. When left, right, recto, and/or verso are combined, the value
/// specified on the latest element in the flow wins", and "a forced break value effectively
/// overrides any avoid break value that also applies at that break point" (§4.3). `a` comes
/// before `b` in the flow.
fn combine(a: Brk, b: Brk) -> Brk {
    match (a, b) {
        (Brk::Forced(x), Brk::Forced(Side::Any)) => Brk::Forced(x),
        (_, Brk::Forced(y)) => Brk::Forced(y),
        (Brk::Forced(x), _) => Brk::Forced(x),
        (Brk::Avoid, _) | (_, Brk::Avoid) => Brk::Avoid,
        _ => Brk::Auto,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum UnitKind {
    Line,
    Block,
    Row,
}

/// A unit of a container's content: what the cut may break between.
#[derive(Clone, Debug)]
struct Unit {
    kind: UnitKind,
    /// Indices into `Units::order`.
    first: usize,
    end: usize,
    top: Au,
    bottom: Au,
    margin_start: Au,
    before: Brk,
    after: Brk,
    /// For lines, the run of consecutive lines this one is in (unit indices).
    run_start: usize,
    run_end: usize,
}

#[derive(Default, Debug)]
struct Units {
    /// Children indices, units' members in order.
    order: Vec<usize>,
    units: Vec<Unit>,
    /// Floats, positioned boxes and table columns: placed where the flow put their place.
    oof: Vec<usize>,
    /// A forced break between unit i-1 and i, or inside unit i.
    forced_between: Vec<bool>,
    /// The page side a forced break before unit i asks for.
    sides: Vec<Side>,
    /// A forced page break before unit i, in columns cut by pages (`Ctx::row`).
    row_break: Vec<bool>,
    forced_inside: Vec<bool>,
    avoid_between: Vec<bool>,
    /// Prefix counts of the two above (length n + 1), and the running maximum of `bottom`.
    between_count: Vec<u32>,
    inside_count: Vec<u32>,
    max_bottom: Vec<Au>,
}

/// What a run keeps of a fragment tree, by fragment address: found once, used by every cut of
/// the same tree (balancing tries many column heights).
#[derive(Default)]
struct Memo {
    /// Every fragment keyed below, held so that its address is not given to another fragment
    /// while the memo lives (a multicol container's stretches are made and dropped in turn).
    keep: RefCell<HashMap<usize, Arc<Fragment>>>,
    units: RefCell<HashMap<usize, Rc<Units>>>,
    overflow: RefCell<HashMap<usize, Au>>,
    mc_forced: RefCell<HashMap<usize, bool>>,
    edges: RefCell<HashMap<(usize, bool, bool), Brk>>,
    /// The units of a fragment with no children (one each for a monolithic or multicol one and
    /// for any other): the same for all, made once, so that the thousands of leaves of a grid
    /// or a long flow are not each kept in the maps above.
    leaf: [std::cell::OnceCell<Rc<Units>>; 2],
}

fn key(f: &Arc<Fragment>) -> usize {
    Arc::as_ptr(f) as usize
}

impl Memo {
    fn hold(&self, f: &Arc<Fragment>) {
        self.keep.borrow_mut().entry(key(f)).or_insert_with(|| f.clone());
    }
}

/// A multicol container's flow, kept beside its fragment so that a fragmentation context
/// around it can lay its columns out again in rows (css-break-3 §2.2: "when a multi-column
/// container breaks across pages, it generates a new row of columns on the next page").
struct MulticolFlow {
    /// The stretches of its flow between spanners, and the spanners, in order.
    segs: Vec<McSeg>,
    count: usize,
    width: Au,
    gap: Au,
}

enum McSeg {
    /// A stretch of the flow at the column width (block offsets from its own start).
    Cols(Arc<Fragment>),
    /// A `column-span: all` box as laid out across the container (its inline offset in the
    /// container's content box, its margins).
    Span(ChildFragment),
}

#[derive(Default)]
pub(crate) struct SideTable {
    map: HashMap<usize, (Weak<Fragment>, Rc<MulticolFlow>)>,
    swept_at: usize,
}

thread_local! {
    /// Entries live while their fragment does: the dead are let go when the table has doubled
    /// since it was last swept, so it stays as big as the live multicol fragments.
    static MULTICOL: RefCell<SideTable> = RefCell::new(SideTable::default());
}

/// This thread's multicol side data, taken to go with layout to another thread (stack.rs).
pub(crate) fn take_multicol() -> SideTable {
    MULTICOL.with(|t| std::mem::take(&mut *t.borrow_mut()))
}

pub(crate) fn put_multicol(table: SideTable) {
    MULTICOL.with(|t| *t.borrow_mut() = table);
}

fn remember_multicol(frag: &Arc<Fragment>, entry: MulticolFlow) {
    MULTICOL.with(|t| {
        let mut t = t.borrow_mut();
        if t.map.len() >= 2 * t.swept_at + 64 {
            t.map.retain(|_, (w, _)| w.strong_count() > 0);
            t.swept_at = t.map.len();
        }
        t.map.insert(key(frag), (Arc::downgrade(frag), Rc::new(entry)));
    });
}

fn multicol_of(frag: &Arc<Fragment>) -> Option<Rc<MulticolFlow>> {
    MULTICOL.with(|t| {
        let t = t.borrow();
        let (w, e) = t.map.get(&key(frag))?;
        let live = w.upgrade()?;
        Arc::ptr_eq(&live, frag).then(|| e.clone())
    })
}

/// A piece of a box placed in a fragmentainer: `k`, and the child fragment with its block
/// offset from the fragmentainer's block-start edge.
type Piece = (usize, ChildFragment);

struct UnitOut {
    pieces: Vec<Piece>,
    end: Pos,
}

/// A box cut, before its pieces are made (`finish`).
enum Plan {
    Whole { at: Pos, size: Au },
    Split(Box<Split>),
    Columns(Box<ColumnRows>),
}

struct Split {
    start: Pos,
    bp_s: Au,
    bp_e: Au,
    clone: bool,
    buckets: Vec<Vec<ChildFragment>>,
    content_end: Pos,
    lv: Level,
    clv: Level,
}

struct ColumnRows {
    start: Pos,
    bp_s: Au,
    bp_e: Au,
    lv: Level,
    /// The rows of columns: the fragmentainer, the row's top in it, and its columns'
    /// fragments (block offsets from the row's top).
    rows: Vec<(usize, Au, Vec<Vec<ChildFragment>>)>,
    /// The spanners' pieces.
    spans: Vec<Piece>,
    content_end: Pos,
    width: Au,
    gap: Au,
}

struct FlowOut {
    buckets: Vec<Vec<ChildFragment>>,
    content_end: Pos,
}

struct Ctx<'t, S: StyleSource> {
    tree: &'t BoxTree<S>,
    kind: BreakKind,
    block_flow: BlockFlow,
    size: Box<dyn Fn(usize) -> Au + 't>,
    max_k: usize,
    dry: bool,
    overflowed: Cell<bool>,
    /// A rule was dropped to find a break (§4.4): a balanced height where this happens is
    /// taken only when no taller one keeps every rule.
    strained: Cell<bool>,
    memo: &'t Memo,
    /// The fragment that stands for a multicol container's flow (`columnize`): cut as a block
    /// container, not as a multicol container.
    flow_root: usize,
    /// The columns of a multicol container cut by pages, `n` to a row: a forced page break in
    /// them ends the row, and what follows begins the next row on the next page.
    row: Option<usize>,
    /// Pages progress right to left: the first page is a left page (css-page-3 §3.3).
    rtl_pages: bool,
}

/// Header and footer rows a table repeats on each page it spans (css-tables-3 §11.2).
#[derive(Clone, Copy, Debug)]
struct Repeat {
    /// The unit index and block size of each.
    header: Option<(usize, Au)>,
    footer: Option<(usize, Au)>,
    /// The table's level before room was made for them.
    base: Level,
}

/// What else a flow is cut under.
#[derive(Clone, Copy, Debug, Default)]
struct FlowOpts {
    /// The most block size of the content box (`max-height`), counting what breaks add.
    cap: Option<Au>,
    repeat: Option<Repeat>,
}

fn one_px() -> Au {
    Au::from_px(1)
}

impl<'t, S: StyleSource> Ctx<'t, S> {
    /// "To guarantee progress, fragmentainers are assumed to have a minimum block size of 1px
    /// regardless of their used size" (§4).
    fn limit(&self, k: usize, lv: &Level) -> Au {
        ((self.size)(k) - lv.reserve).max(lv.top + one_px())
    }

    fn next(&self, k: usize, lv: &Level) -> Result<Pos, Fail> {
        if k + 1 > self.max_k {
            return Err(Fail::Stop);
        }
        Ok(Pos { k: k + 1, y: lv.top })
    }

    /// The first column of the next row (`Ctx::row`).
    fn next_row(&self, k: usize, lv: &Level) -> Result<Pos, Fail> {
        let n = self.row.unwrap_or(1).max(1);
        let k = (k / n + 1) * n;
        if k > self.max_k {
            return Err(Fail::Stop);
        }
        Ok(Pos { k, y: lv.top })
    }

    /// Whether page `k` is the side a forced break asks for: "recto" is the side of the first
    /// page, a right page when pages progress left to right.
    fn side_ok(&self, side: Side, k: usize) -> bool {
        let recto = k % 2 == 0;
        match side {
            Side::Any => true,
            Side::Recto => recto,
            Side::Verso => !recto,
            Side::Right => recto != self.rtl_pages,
            Side::Left => recto == self.rtl_pages,
        }
    }

    /// `d` further on in the flow from `p`, filling each fragmentainer to its end on the way.
    fn advance(&self, p: Pos, d: Au, lv: &Level) -> Result<Pos, Fail> {
        let mut p = p;
        let mut d = d;
        loop {
            let l = self.limit(p.k, lv);
            if p.y + d <= l {
                return Ok(Pos { k: p.k, y: p.y + d });
            }
            d -= (l - p.y).max(Au::ZERO);
            p = self.next(p.k, lv)?;
        }
    }

    /// A box with no break inside it (§4.1 "monolithic"): replaced content, a single line of
    /// measured text, a box in another block flow direction, and "elements with 'overflow' set
    /// to auto or scroll and any elements with overflow: hidden and a non-auto logical height
    /// (and no specified maximum logical height)", which UAs "may consider as monolithic".
    fn monolithic(&self, f: &Arc<Fragment>) -> bool {
        let node = self.tree.node(f.node);
        match node.kind {
            NodeKind::Replaced(_) | NodeKind::Text(_) => return true,
            NodeKind::Run if f.children.is_empty() => return true,
            _ => {}
        }
        if f.writing_mode.block_flow != self.block_flow {
            return true;
        }
        let s = &node.style;
        let ov = if f.writing_mode.is_vertical() { s.overflow_x() } else { s.overflow_y() };
        use crate::style::Overflow;
        match ov {
            Overflow::Auto | Overflow::Scroll => true,
            Overflow::Hidden => {
                let z = LogicalSizing::from_style(s, f.writing_mode);
                !matches!(z.block, Size::Auto) && matches!(z.max_block, Size::None)
            }
            _ => false,
        }
    }

    fn is_multicol_fragment(&self, f: &Arc<Fragment>) -> bool {
        key(f) != self.flow_root && is_multicol_style(self.tree.style(f.node)) && matches!(self.tree.kind(f.node), NodeKind::Container)
    }

    /// The break value a box shows at its block-start (`before`) or block-end edge, with what
    /// its first or last child gives it: "a 'break-before' value on a first in-flow child box
    /// is propagated to its container. Likewise a 'break-after' value on a last in-flow child
    /// box is propagated to its container" (§3.1.1).
    fn edge(&self, f: &Arc<Fragment>, before: bool) -> Brk {
        self.edge_in(f, before, self.kind)
    }

    /// `edge` as read in a context of another kind (a multicol container's columns read the
    /// page breaks of the pages around them).
    fn edge_in(&self, f: &Arc<Fragment>, before: bool, kind: BreakKind) -> Brk {
        let s = self.tree.style(f.node);
        let own = || classify(if before { s.break_before() } else { s.break_after() }, kind);
        // No children: nothing propagates to its edges (and nothing to keep).
        if f.children.is_empty() {
            return own();
        }
        let mk = (key(f), before, kind == BreakKind::Page);
        if let Some(b) = self.memo.edges.borrow().get(&mk) {
            return *b;
        }
        let own = own();
        let b = if self.monolithic(f) || self.is_multicol_fragment(f) {
            own
        } else {
            let u = self.units(f);
            let pick = |unit: &Unit| {
                if unit.kind == UnitKind::Line {
                    Brk::Auto
                } else if kind == self.kind {
                    if before {
                        unit.before
                    } else {
                        unit.after
                    }
                } else {
                    u.order[unit.first..unit.end].iter().fold(Brk::Auto, |a, &m| combine(a, self.edge_in(&f.children[m].fragment, before, kind)))
                }
            };
            // The container's own value is earlier than its first child's at the start, and
            // later than its last child's at the end.
            match if before { u.units.first() } else { u.units.last() } {
                Some(unit) if before => combine(own, pick(unit)),
                Some(unit) => combine(pick(unit), own),
                None => own,
            }
        };
        self.memo.hold(f);
        self.memo.edges.borrow_mut().insert(mk, b);
        b
    }

    /// How far below its block-start edge a box's in-flow content and floats reach (at least
    /// its own size); a monolithic box's content stays inside it.
    fn overflow(&self, f: &Arc<Fragment>) -> Au {
        if f.children.is_empty() {
            return f.size.block;
        }
        if let Some(v) = self.memo.overflow.borrow().get(&key(f)) {
            return *v;
        }
        let mut v = f.size.block;
        if !self.monolithic(f) {
            for c in &f.children {
                if self.tree.style(c.fragment.node).position().is_out_of_flow() {
                    continue;
                }
                let top = f.border.block_start + f.padding.block_start + c.offset.block;
                v = v.max(top + self.overflow(&c.fragment));
            }
        }
        self.memo.hold(f);
        self.memo.overflow.borrow_mut().insert(key(f), v);
        v
    }

    fn forced_inside(&self, f: &Arc<Fragment>) -> bool {
        if self.monolithic(f) {
            return false;
        }
        if self.is_multicol_fragment(f) {
            return multicol_of(f).is_some_and(|m| self.multicol_forced(f, &m));
        }
        let u = self.units(f);
        u.between_count.last().copied().unwrap_or(0) > 0 || u.inside_count.last().copied().unwrap_or(0) > 0
    }

    /// The units of a fragment's children (module docs), found once.
    fn units(&self, f: &Arc<Fragment>) -> Rc<Units> {
        if f.children.is_empty() {
            let i = (self.monolithic(f) || self.is_multicol_fragment(f)) as usize;
            return self.memo.leaf[i].get_or_init(|| Rc::new(self.build_units(f))).clone();
        }
        if let Some(u) = self.memo.units.borrow().get(&key(f)) {
            return u.clone();
        }
        let u = Rc::new(self.build_units(f));
        self.memo.hold(f);
        self.memo.units.borrow_mut().insert(key(f), u.clone());
        u
    }

    fn build_units(&self, f: &Arc<Fragment>) -> Units {
        let tree = self.tree;
        let wm = f.writing_mode;
        let mut out = Units::default();
        if self.monolithic(f) || self.is_multicol_fragment(f) {
            return out;
        }
        let extent = |c: &ChildFragment| (c.offset.block, c.offset.block + c.fragment.size_in(wm).block);
        let style = tree.style(f.node);
        let parallel = is_parallel(style);
        if parallel {
            // "The contents of each table cell in a single table row", "each grid item in a
            // single grid row", "each flex item in a flex layout row" fragment independently:
            // a row is the items whose block ranges overlap.
            let mut items: Vec<usize> = Vec::with_capacity(f.children.len());
            for (i, c) in f.children.iter().enumerate() {
                let p = crate::table::part_of(tree.style(c.fragment.node));
                if !c.in_flow || matches!(p, TablePart::Column | TablePart::ColumnGroup) {
                    out.oof.push(i);
                } else {
                    items.push(i);
                }
            }
            items.sort_by_key(|&i| extent(&f.children[i]).0);
            let mut s = 0;
            while s < items.len() {
                let (top, mut bottom) = extent(&f.children[items[s]]);
                let mut e = s + 1;
                while e < items.len() {
                    let (t, b) = extent(&f.children[items[e]]);
                    if t >= bottom {
                        break;
                    }
                    bottom = bottom.max(b);
                    e += 1;
                }
                let kind = if e - s == 1 { UnitKind::Block } else { UnitKind::Row };
                let first = out.order.len();
                out.order.extend_from_slice(&items[s..e]);
                let members = &items[s..e];
                let before = members.iter().fold(Brk::Auto, |a, &m| combine(a, self.edge(&f.children[m].fragment, true)));
                let after = members.iter().fold(Brk::Auto, |a, &m| combine(a, self.edge(&f.children[m].fragment, false)));
                let margin_start = if kind == UnitKind::Block { f.children[items[s]].margin.block_start.max(Au::ZERO) } else { Au::ZERO };
                out.units.push(Unit { kind, first, end: out.order.len(), top, bottom, margin_start, before, after, run_start: 0, run_end: 0 });
                s = e;
            }
        } else {
            // Block flow: block-level boxes, and lines of inline-level fragments. A new line
            // begins where a fragment lies wholly below the line so far and starts before the
            // previous fragment ends in the inline axis (it went back to the line's start).
            let mut line: Option<(usize, Au, Au, Au)> = None; // (first in order, top, bottom, inline end)
            let close = |out: &mut Units, line: &mut Option<(usize, Au, Au, Au)>| {
                if let Some((first, top, bottom, _)) = line.take() {
                    out.units.push(Unit {
                        kind: UnitKind::Line,
                        first,
                        end: out.order.len(),
                        top,
                        bottom,
                        margin_start: Au::ZERO,
                        before: Brk::Auto,
                        after: Brk::Auto,
                        run_start: 0,
                        run_end: 0,
                    });
                }
            };
            for (i, c) in f.children.iter().enumerate() {
                if !c.in_flow {
                    out.oof.push(i);
                    continue;
                }
                let (t, b) = extent(c);
                if crate::inline::is_inline_level(tree, c.fragment.node) {
                    let is = c.offset.inline;
                    let ie = is + c.fragment.size_in(wm).inline;
                    match &mut line {
                        Some((_, lt, lb, le)) if !(t >= *lb && is < *le && *lb > *lt) => {
                            *lb = (*lb).max(b);
                            *lt = (*lt).min(t);
                            *le = ie;
                        }
                        _ => {
                            close(&mut out, &mut line);
                            line = Some((out.order.len(), t, b, ie));
                        }
                    }
                    out.order.push(i);
                    continue;
                }
                close(&mut out, &mut line);
                let first = out.order.len();
                out.order.push(i);
                let cf = &c.fragment;
                out.units.push(Unit {
                    kind: UnitKind::Block,
                    first,
                    end: first + 1,
                    top: t,
                    // A box whose floats or content reach below it fits only if they do.
                    bottom: b.max(c.offset.block + self.overflow(cf)),
                    margin_start: c.margin.block_start.max(Au::ZERO),
                    before: self.edge(cf, true),
                    after: self.edge(cf, false),
                    run_start: 0,
                    run_end: 0,
                });
            }
            close(&mut out, &mut line);
        }
        // Runs of lines (for orphans and widows).
        let n = out.units.len();
        let mut i = 0;
        while i < n {
            if out.units[i].kind != UnitKind::Line {
                i += 1;
                continue;
            }
            let mut e = i;
            while e < n && out.units[e].kind == UnitKind::Line {
                e += 1;
            }
            for u in &mut out.units[i..e] {
                u.run_start = i;
                u.run_end = e;
            }
            i = e;
        }
        out.forced_between = vec![false; n];
        out.sides = vec![Side::Any; n];
        if self.row.is_some() {
            let page_edge = |unit: &Unit, before: bool| -> Brk {
                if unit.kind == UnitKind::Line {
                    return Brk::Auto;
                }
                out.order[unit.first..unit.end]
                    .iter()
                    .fold(Brk::Auto, |a, &m| combine(a, self.edge_in(&f.children[m].fragment, before, BreakKind::Page)))
            };
            let rb: Vec<bool> =
                (0..n).map(|i| i > 0 && combine(page_edge(&out.units[i - 1], false), page_edge(&out.units[i], true)).forced()).collect();
            out.row_break = rb;
        } else {
            out.row_break = vec![false; n];
        }
        out.avoid_between = vec![false; n];
        out.forced_inside = vec![false; n];
        for i in 0..n {
            if i > 0 {
                let b = combine(out.units[i - 1].after, out.units[i].before);
                out.forced_between[i] = b.forced() || out.row_break[i];
                out.sides[i] = match b {
                    Brk::Forced(side) => side,
                    _ => Side::Any,
                };
                out.avoid_between[i] = b == Brk::Avoid;
            }
            let u = &out.units[i];
            if u.kind != UnitKind::Line {
                out.forced_inside[i] = out.order[u.first..u.end].iter().any(|&m| self.forced_inside(&f.children[m].fragment));
            }
        }
        out.between_count = std::iter::once(0)
            .chain(out.forced_between.iter().scan(0u32, |a, &b| {
                *a += b as u32;
                Some(*a)
            }))
            .collect();
        out.inside_count = std::iter::once(0)
            .chain(out.forced_inside.iter().scan(0u32, |a, &b| {
                *a += b as u32;
                Some(*a)
            }))
            .collect();
        let mut m = Au(i32::MIN);
        out.max_bottom = out
            .units
            .iter()
            .map(|u| {
                m = m.max(u.bottom);
                m
            })
            .collect();
        out
    }

    /// Cut a box whose border box starts at `start`.
    fn place_box(&self, cf: &ChildFragment, start: Pos, lv: Level) -> Result<Plan, Fail> {
        let f = &cf.fragment;
        let size = f.size.block;
        if self.monolithic(f) {
            if start.y + size > self.limit(start.k, &lv) {
                self.overflowed.set(true);
            }
            return Ok(Plan::Whole { at: start, size });
        }
        // A box with content that would begin where the fragmentainer ends: none of it fits
        // here, so it begins in the next one (a piece with nothing in it would only repeat its
        // border).
        let mut start = start;
        if size > Au::ZERO && start.y >= self.limit(start.k, &lv) && start.y > lv.top {
            if lv.may_push {
                return Err(Fail::Push);
            }
            start = self.next(start.k, &lv)?;
        }
        let style = self.tree.style(f.node);
        if self.is_multicol_fragment(f) {
            return match multicol_of(f) {
                Some(m) => self.place_multicol(f, &m, start, lv),
                None => Ok(Plan::Whole { at: start, size }),
            };
        }
        let bp_s = f.border.block_start + f.padding.block_start;
        let bp_e = f.border.block_end + f.padding.block_end;
        let clone = style.box_decoration_break() == BoxDecorationBreak::Clone;
        let mut clv = Level {
            top: if clone { lv.top + bp_s } else { lv.top },
            reserve: if clone { lv.reserve + bp_e } else { lv.reserve },
            avoid: lv.avoid || style.break_inside().avoids(self.kind),
            may_push: lv.may_push && start.y > lv.top,
            relax: lv.relax,
        };
        let content_start = Pos { k: start.k, y: start.y + bp_s };
        let extent = f.content_size().block;
        let sizing = LogicalSizing::from_style(style, f.writing_mode);
        let auto = matches!(sizing.block, Size::Auto);
        let mut opts = FlowOpts::default();
        if auto && !matches!(sizing.max_block, Size::None) {
            // "The extra block size contributed by fragmenting the box ... contributes progress
            // towards any specified limits on the box's block size" (§5.3): a box of auto size
            // grows by what its breaks push on, up to its 'max-height'.
            let mut bm = BoxModel::resolve(style, f.writing_mode, Some(f.size.inline));
            bm.border = f.border;
            bm.padding = f.padding;
            let space = ConstraintSpace::new(f.writing_mode, f.size.inline, None, PhysicalSize::from_px(0, 0));
            let (_, _, max) = resolve_block_constraints(style, &sizing, &bm, &space);
            if max < Au::MAX {
                opts.cap = Some((max - bp_s - bp_e).max(Au::ZERO));
            }
        }
        if let Some(r) = self.table_repeat(f, start.k, clv) {
            clv.top += r.header.map_or(Au::ZERO, |h| h.1);
            clv.reserve += r.footer.map_or(Au::ZERO, |h| h.1);
            opts.repeat = Some(r);
        }
        let flow = self.place_flow(f, content_start, extent, clv, auto, opts)?;
        Ok(Plan::Split(Box::new(Split { start, bp_s, bp_e, clone, buckets: flow.buckets, content_end: flow.content_end, lv, clv })))
    }

    /// The header and footer rows a table repeats when it is cut by pages or columns
    /// (css-tables-3 §11.2, which requires it on pages; browsers do it in columns too):
    /// "user agents must repeat header rows and footer rows on each page spanned by a table if
    /// the page is the table's fragmentainer, if the header/footer has avoid 'break-inside'
    /// applied to it, if the height required to do so is inferior to two quarters of the page
    /// height (up to one quarter for header rows, and up to one quarter for footer rows)". The
    /// repeated groups are kept whole; one with a forced break inside is not repeated.
    fn table_repeat(&self, f: &Arc<Fragment>, k: usize, base: Level) -> Option<Repeat> {
        let style = self.tree.style(f.node);
        if style.display_inner() != DisplayInner::Table || crate::table::part_of(style) != TablePart::None {
            return None;
        }
        let units = self.units(f);
        let quarter = (self.size)(k) / 4;
        let part = |i: usize| crate::table::part_of(self.tree.style(f.children[units.order[units.units[i].first]].fragment.node));
        let fits = |i: usize| {
            let u = &units.units[i];
            u.kind == UnitKind::Block && !units.forced_inside[i] && u.bottom - u.top <= quarter
        };
        let n = units.units.len();
        let header = (0..n).find(|&i| units.units[i].kind == UnitKind::Block && part(i) == TablePart::HeaderGroup);
        let footer = (0..n).rev().find(|&i| units.units[i].kind == UnitKind::Block && part(i) == TablePart::FooterGroup);
        let size = |i: usize| (i, units.units[i].bottom - units.units[i].top);
        let header = header.filter(|&i| fits(i)).map(size);
        let footer = footer.filter(|&i| fits(i) && header.is_none_or(|h| h.0 < i)).map(size);
        (header.is_some() || footer.is_some()).then_some(Repeat { header, footer, base })
    }

    /// Cut the children of `f`, its content box starting at `cstart`.
    fn place_flow(&self, f: &Arc<Fragment>, cstart: Pos, extent: Au, lv0: Level, auto: bool, opts: FlowOpts) -> Result<FlowOut, Fail> {
        let units = self.units(f);
        let rep = opts.repeat;
        // Units from the footer on need no room kept for a repeated footer.
        let level_at = |i: usize| match rep {
            Some(Repeat { footer: Some((fi, _)), base, .. }) if i >= fi => Level { reserve: base.reserve, ..lv0 },
            _ => lv0,
        };
        let lv = lv0;
        let us = &units.units;
        let n = us.len();
        let style = self.tree.style(f.node);
        let (orphans, widows) = (style.orphans().max(1) as usize, style.widows().max(1) as usize);
        let mut buckets: Vec<Vec<ChildFragment>> = vec![Vec::new()];
        // Per unit placed in the current stretch: (unit, buckets length, last bucket's length,
        // anchors length), to go back to.
        let mut marks: Vec<(usize, usize, usize, usize)> = Vec::new();
        let mut anchors: Vec<(Au, Pos)> = vec![(Au::ZERO, cstart)];
        let mut cur = cstart;
        let mut prev_b = Au::ZERO;
        let mut first_in_k = 0usize;
        // The stretch placed whole since the last jump of the cursor: before unit `st_i` the
        // cursor was at `st_y`, after `st_u` of the flow.
        let (mut st_i, mut st_u, mut st_y) = (0usize, Au::ZERO, cstart.y);
        let mut broke_before: Option<usize> = None;
        let mut i = 0;
        let emit = |buckets: &mut Vec<Vec<ChildFragment>>, k: usize, cf: ChildFragment| {
            let b = k - cstart.k;
            while buckets.len() <= b {
                buckets.push(Vec::new());
            }
            buckets[b].push(cf);
        };
        while i < n {
            let u = &us[i];
            let lv = level_at(i);
            if i > 0 && broke_before != Some(i) && units.forced_between[i] {
                // "A forced break occurs at a class A break point if, among the 'break-after'
                // properties specified on or propagated to the earlier sibling box and the
                // 'break-before' properties ... of the later sibling box there is at least one
                // with a forced break value." "When a forced break occurs there, adjoining
                // margins before the break are truncated, but margins after the break are
                // preserved."
                cur = if units.row_break[i] { self.next_row(cur.k, &lv)? } else { self.next(cur.k, &lv)? };
                // "left"/"right"/"recto"/"verso": one more break when the next page is the other
                // side, leaving a blank page.
                while !self.side_ok(units.sides[i], cur.k) {
                    cur = self.next(cur.k, &lv)?;
                }
                prev_b = u.top - u.margin_start;
                first_in_k = i;
                (st_i, st_u, st_y) = (i, prev_b, cur.y);
                marks.clear();
                broke_before = Some(i);
                continue;
            }
            let gap = u.top - prev_b;
            let y = cur.y + gap;
            let lim = self.limit(cur.k, &lv);
            if self.dry {
                // Every unit from i on that fits with all before it, with no forced break: one
                // binary search.
                let room = prev_b + (lim - cur.y);
                let ok = |j: usize| {
                    units.max_bottom[j] <= room
                        && units.inside_count[j + 1] == units.inside_count[i]
                        && units.between_count[j + 1] == units.between_count[i + 1]
                };
                if ok(i) {
                    let (mut lo, mut hi) = (i, n - 1);
                    while lo < hi {
                        let mid = (lo + hi).div_ceil(2);
                        if ok(mid) {
                            lo = mid;
                        } else {
                            hi = mid - 1;
                        }
                    }
                    cur.y += us[lo].bottom - prev_b;
                    prev_b = us[lo].bottom;
                    broke_before = None;
                    i = lo + 1;
                    continue;
                }
            }
            let ext = u.bottom - u.top;
            if y + ext <= lim && !units.forced_inside[i] {
                if !self.dry {
                    marks.push((i, buckets.len(), buckets.last().map_or(0, |b| b.len()), anchors.len()));
                    anchors.push((u.top, Pos { k: cur.k, y }));
                    for &m in &units.order[u.first..u.end] {
                        let c = &f.children[m];
                        emit(&mut buckets, cur.k, at_block(c, y + (c.offset.block - u.top)));
                    }
                }
                cur = Pos { k: cur.k, y: y + ext };
                prev_b = u.bottom;
                broke_before = None;
                i += 1;
                continue;
            }
            // It does not fit here: break inside it, or before it.
            let at = Pos { k: cur.k, y };
            if y <= lim && self.breakable(f, &units, i, lv.relax) {
                match self.place_unit(f, &units, i, at, Level { may_push: lv.relax == 0, ..lv }) {
                    Ok(o) => {
                        if !self.dry {
                            marks.push((i, buckets.len(), buckets.last().map_or(0, |b| b.len()), anchors.len()));
                            anchors.push((u.top, at));
                        }
                        self.take(&mut buckets, cstart.k, o.pieces);
                        if o.end.k != cur.k {
                            first_in_k = i + 1;
                            marks.clear();
                        }
                        cur = o.end;
                        prev_b = u.bottom;
                        (st_i, st_u, st_y) = (i + 1, prev_b, cur.y);
                        broke_before = None;
                        i += 1;
                        continue;
                    }
                    Err(Fail::Stop) => return Err(Fail::Stop),
                    Err(Fail::Push) => {}
                }
            }
            // A break before unit i, or before an earlier one.
            let y_before = |j: usize| if j == st_i { st_y } else { st_y + (us[j - 1].bottom - st_u) };
            let allowed = |j: usize, relax: u8| -> bool {
                if relax >= 2 {
                    return true;
                }
                // A repeated header stays with the first row after it.
                if rep.and_then(|r| r.header).is_some_and(|(hi, _)| j == hi + 1) {
                    return false;
                }
                // Rule 2: "if all of them are auto and a common ancestor of all the elements has
                // a 'break-inside' value of avoid, then breaking here is not allowed"; rule 4:
                // class B and C breaks only "if the 'break-inside' property of all ancestors is
                // auto".
                if lv.avoid {
                    return false;
                }
                if j == 0 {
                    // Class C: "Between the content edge of a block container box and the outer
                    // edges of its child content ... if there is a (non-zero) gap between them."
                    return us[0].top > Au::ZERO;
                }
                // Rule 1: "only if all the 'break-after' and 'break-before' values applicable
                // to this break point allow it".
                if units.avoid_between[j] {
                    return false;
                }
                // Rule 3: "Breaking at a class B break point is allowed only if the number of line
                // boxes between the break and the start of the enclosing block box is the value
                // of 'orphans' or more, and the number of line boxes between the break and the
                // end of the box is the value of 'widows' or more."
                if relax == 0 && us[j].kind == UnitKind::Line && us[j - 1].kind == UnitKind::Line {
                    let before = j - us[j].run_start.max(first_in_k);
                    let after = us[j].run_end - j;
                    if before < orphans || after < widows {
                        return false;
                    }
                }
                true
            };
            let progress = cur.y > lv.top;
            let mut target: Option<usize> = None;
            if progress {
                for relax in lv.relax..2 {
                    if allowed(i, relax) {
                        target = Some(i);
                    } else {
                        // "If the above doesn't provide enough break points ..., then rule 3 is
                        // dropped to provide more break points": first the latest earlier break
                        // this fragmentainer allows, then the same without rule 3.
                        let lo = st_i.max(first_in_k);
                        target = (lo..i).rev().find(|&j| y_before(j) > lv.top && allowed(j, relax));
                    }
                    if target.is_some() {
                        if relax > 0 {
                            self.strained.set(true);
                        }
                        break;
                    }
                    if relax == lv.relax && lv.may_push && cur.k == cstart.k {
                        // Nothing allows a break in this box here: ask to be moved on whole.
                        return Err(Fail::Push);
                    }
                }
                if target.is_none() && !self.breakable(f, &units, i, 2) {
                    // "then rules 1, 2 and 4 are dropped in order to find additional
                    // breakpoints": a box that cannot break moves on.
                    self.strained.set(true);
                    target = Some(i);
                }
            }
            if let Some(j) = target {
                if j < i && !self.dry {
                    let at = marks.iter().rposition(|m| m.0 == j);
                    if let Some(p) = at {
                        let (_, bl, ll, al) = marks[p];
                        buckets.truncate(bl);
                        if let Some(last) = buckets.last_mut() {
                            last.truncate(ll);
                        }
                        anchors.truncate(al);
                        marks.truncate(p);
                    }
                }
                // "When an unforced break occurs before or after a block-level box, any margins
                // adjoining the break are truncated to zero."
                cur = self.next(cur.k, &lv)?;
                prev_b = us[j].top;
                first_in_k = j;
                (st_i, st_u, st_y) = (j, prev_b, cur.y);
                marks.clear();
                broke_before = Some(j);
                i = j;
                continue;
            }
            // Nothing before it can break: it goes here, broken inside however it can ("the UA
            // may break anywhere in order to avoid losing content off the edge"), or whole and
            // overflowing.
            let relaxed = Level { may_push: false, relax: lv.relax.max(1), ..lv };
            self.strained.set(true);
            let o = if self.breakable(f, &units, i, 2) {
                self.place_unit(f, &units, i, at, relaxed)?
            } else {
                self.overflowed.set(true);
                self.place_whole(f, &units, i, at)
            };
            if !self.dry {
                marks.push((i, buckets.len(), buckets.last().map_or(0, |b| b.len()), anchors.len()));
                anchors.push((u.top, at));
            }
            self.take(&mut buckets, cstart.k, o.pieces);
            if o.end.k != cur.k {
                first_in_k = i + 1;
                marks.clear();
            }
            cur = o.end;
            prev_b = u.bottom;
            (st_i, st_u, st_y) = (i + 1, prev_b, cur.y);
            broke_before = None;
            i += 1;
        }
        // The content's end. "When a box breaks, its content box extends to fill any remaining
        // fragmentainer extent ... before the content resumes on the next fragmentainer" and
        // "The extra block size contributed by fragmenting the box ... contributes progress
        // towards any specified limits on the box's block size": a box sized by its content
        // ends after it (its trailing margins cut at the fragmentainer's end), a box of a given
        // size after that much progress from its start.
        let content_end = if auto || n == 0 {
            let trail = (extent - prev_b).max(Au::ZERO);
            let l = self.limit(cur.k, &lv);
            if n > 0 && cur.y + trail > l {
                Pos { k: cur.k, y: l.max(cur.y) }
            } else {
                self.advance(cur, trail, &lv)?
            }
        } else {
            self.advance(cstart, extent, &lv)?
        };
        let content_end = match opts.cap.map(|c| self.advance(cstart, c, &lv)) {
            Some(Ok(capped)) if auto => content_end.min(capped),
            _ => content_end,
        };
        // Repeated table headers and footers: a header on each later page the table's rows reach,
        // a footer "directly after the last row" on each page before the last.
        if let (Some(r), false) = (rep, self.dry) {
            let wm = f.writing_mode;
            let last_b = (content_end.k - cstart.k).min(buckets.len().saturating_sub(1));
            let footer_b = r.footer.map(|(fi, _)| {
                let fc = &f.children[units.order[us[fi].first]];
                buckets.iter().position(|b| b.iter().any(|c| Arc::ptr_eq(&c.fragment, &fc.fragment))).unwrap_or(last_b)
            });
            let rows_end = footer_b.unwrap_or(last_b);
            for b in 0..=rows_end {
                if b > 0 {
                    if let Some((hi, _)) = r.header {
                        let hc = &f.children[units.order[us[hi].first]];
                        buckets[b].push(at_block(hc, r.base.top));
                    }
                }
                if let (Some((fi, _)), Some(fb)) = (r.footer, footer_b) {
                    if b < fb {
                        let fc = &f.children[units.order[us[fi].first]];
                        // A row group cut here fills the page; the footer goes after its last row.
                        let end_of = |c: &ChildFragment| {
                            let g = &c.fragment;
                            if crate::table::part_of(self.tree.style(g.node)).is_row_group() && !g.children.is_empty() {
                                let last =
                                    g.children.iter().map(|r| r.offset.block + r.fragment.size_in(g.writing_mode).block).max().unwrap_or_default();
                                c.offset.block + g.border.block_start + g.padding.block_start + last
                            } else {
                                c.offset.block + g.size_in(wm).block
                            }
                        };
                        let bottom = buckets[b].iter().map(end_of).max().unwrap_or(lv.top);
                        buckets[b].push(at_block(fc, bottom));
                    }
                }
            }
        }
        // Floats, positioned boxes and table columns: where the flow took their place.
        if !self.dry {
            for &m in &units.oof {
                let c = &f.children[m];
                let u = c.offset.block;
                let a = anchors.partition_point(|(au, _)| *au <= u).saturating_sub(1);
                let (au, ap) = anchors[a];
                let at = self.advance(ap, u - au, &lv)?;
                let plan = self.place_box(c, at, Level { may_push: false, relax: 2, ..lv })?;
                let o = self.finish(c, plan, None)?;
                self.take(&mut buckets, cstart.k, o.pieces);
            }
        }
        Ok(FlowOut { buckets, content_end })
    }

    fn take(&self, buckets: &mut Vec<Vec<ChildFragment>>, k0: usize, pieces: Vec<Piece>) {
        for (k, cf) in pieces {
            let b = k.saturating_sub(k0);
            while buckets.len() <= b {
                buckets.push(Vec::new());
            }
            buckets[b].push(cf);
        }
    }

    /// Whether a unit may break inside at this relaxation.
    fn breakable(&self, f: &Arc<Fragment>, units: &Units, i: usize, relax: u8) -> bool {
        let u = &units.units[i];
        match u.kind {
            UnitKind::Line => false,
            UnitKind::Row => true,
            UnitKind::Block => {
                let c = &f.children[units.order[u.first]].fragment;
                !self.monolithic(c)
                    && (relax >= 2 || !self.tree.style(c.node).break_inside().avoids(self.kind))
                    && (!self.is_multicol_fragment(c) || multicol_of(c).is_some())
            }
        }
    }

    fn place_whole(&self, f: &Arc<Fragment>, units: &Units, i: usize, at: Pos) -> UnitOut {
        let u = &units.units[i];
        let mut pieces = Vec::new();
        if !self.dry {
            for &m in &units.order[u.first..u.end] {
                let c = &f.children[m];
                pieces.push((at.k, at_block(c, at.y + (c.offset.block - u.top))));
            }
        }
        UnitOut { pieces, end: Pos { k: at.k, y: at.y + (u.bottom - u.top) } }
    }

    fn place_unit(&self, f: &Arc<Fragment>, units: &Units, i: usize, at: Pos, lv: Level) -> Result<UnitOut, Fail> {
        let u = &units.units[i];
        if u.kind == UnitKind::Block {
            let c = &f.children[units.order[u.first]];
            let plan = self.place_box(c, at, lv)?;
            return self.finish(c, plan, None);
        }
        self.place_row(f, units, i, at, lv)
    }

    /// A row of items that fragment independently (module docs).
    fn place_row(&self, f: &Arc<Fragment>, units: &Units, i: usize, at: Pos, lv: Level) -> Result<UnitOut, Fail> {
        let u = &units.units[i];
        let members = &units.order[u.first..u.end];
        let lim = self.limit(at.k, &lv);
        let at_top = at.y <= lv.top;
        let whole = |c: &Arc<Fragment>| self.monolithic(c) || self.tree.style(c.node).break_inside().avoids(self.kind) && lv.relax < 2;
        if !at_top && lv.relax < 2 {
            // An item that cannot break and does not fit moves on, and its row with it.
            for &m in members {
                let c = &f.children[m];
                if whole(&c.fragment) && at.y + (c.offset.block + c.fragment.size.block - u.top) > lim {
                    return Err(Fail::Push);
                }
            }
        }
        let mut plans = Vec::with_capacity(members.len());
        let mut row_end = at;
        for &m in members {
            let c = &f.children[m];
            let ms = self.advance(at, c.offset.block - u.top, &lv)?;
            let size = c.fragment.size.block;
            let plan = if whole(&c.fragment) {
                if ms.y + size <= self.limit(ms.k, &lv) || ms.y <= lv.top {
                    if ms.y + size > self.limit(ms.k, &lv) {
                        self.overflowed.set(true);
                    }
                    Plan::Whole { at: ms, size }
                } else {
                    Plan::Whole { at: self.next(ms.k, &lv)?, size }
                }
            } else {
                match self.place_box(c, ms, Level { may_push: ms.y > lv.top && lv.relax == 0, ..lv }) {
                    Ok(p) => p,
                    Err(Fail::Push) => self.place_box(c, self.next(ms.k, &lv)?, Level { may_push: false, ..lv })?,
                    Err(Fail::Stop) => return Err(Fail::Stop),
                }
            };
            let end = plan_end(&plan);
            let after = self.advance(end, u.bottom - (c.offset.block + size), &lv)?;
            row_end = row_end.max(after);
            plans.push(plan);
        }
        let mut pieces = Vec::new();
        for (plan, &m) in plans.into_iter().zip(members) {
            let c = &f.children[m];
            // Items as tall as their row (stretched) stay as tall as it, now that it grew.
            let fills = c.offset.block + c.fragment.size.block == u.bottom && matches!(plan, Plan::Split(_));
            let o = self.finish(c, plan, fills.then_some(row_end))?;
            pieces.extend(o.pieces);
        }
        Ok(UnitOut { pieces, end: row_end })
    }

    /// The pieces of a cut box (§5.4 `box-decoration-break`): "slice": "no border and no padding
    /// are inserted at a break"; "clone": "Each box fragment is independently wrapped with the
    /// border, padding, and margin", its margins truncated (§5.2: "Cloned margins are always
    /// truncated to zero on block-level boxes").
    fn finish(&self, cf: &ChildFragment, plan: Plan, extend_to: Option<Pos>) -> Result<UnitOut, Fail> {
        match plan {
            Plan::Whole { at, size } => {
                let pieces = if self.dry { Vec::new() } else { vec![(at.k, at_block(cf, at.y))] };
                Ok(UnitOut { pieces, end: Pos { k: at.k, y: at.y + size } })
            }
            Plan::Columns(rows) => Ok(self.finish_columns(cf, *rows)),
            Plan::Split(sp) => {
                let mut content_end = sp.content_end;
                if let Some(e) = extend_to {
                    let want = Pos { k: e.k, y: (e.y - sp.bp_e).max(sp.clv.top) };
                    content_end = content_end.max(want);
                }
                let end = Pos { k: content_end.k, y: content_end.y + sp.bp_e };
                if self.dry {
                    return Ok(UnitOut { pieces: Vec::new(), end });
                }
                let f = &cf.fragment;
                let last_k = end.k.max(sp.start.k + sp.buckets.len() - 1);
                let mut buckets = sp.buckets;
                let mut pieces = Vec::with_capacity(last_k - sp.start.k + 1);
                for k in sp.start.k..=last_k {
                    let first = k == sp.start.k;
                    let is_end = k == end.k;
                    let top = if first { sp.start.y } else { sp.lv.top };
                    let ctop = if first {
                        sp.start.y + sp.bp_s
                    } else if sp.clone {
                        sp.lv.top + sp.bp_s
                    } else {
                        sp.lv.top
                    };
                    let bottom = if is_end {
                        end.y
                    } else if k < end.k {
                        self.limit(k, &sp.lv)
                    } else {
                        top
                    };
                    let bs = first || (sp.clone && k <= end.k);
                    let be = is_end || (sp.clone && k < end.k);
                    let mut piece = Fragment {
                        node: f.node,
                        writing_mode: f.writing_mode,
                        size: LogicalSize::new(f.size.inline, (bottom - top).max(Au::ZERO)),
                        border: f.border,
                        padding: f.padding,
                        children: std::mem::take(buckets.get_mut(k - sp.start.k).unwrap_or(&mut Vec::new())),
                        first_baseline: None,
                        last_baseline: None,
                    };
                    if !bs {
                        piece.border.block_start = Au::ZERO;
                        piece.padding.block_start = Au::ZERO;
                    }
                    if !be {
                        piece.border.block_end = Au::ZERO;
                        piece.padding.block_end = Au::ZERO;
                    }
                    for c in &mut piece.children {
                        c.offset.block -= ctop;
                    }
                    if first {
                        piece.first_baseline = f.first_baseline.filter(|b| *b <= piece.size.block);
                        if is_end {
                            piece.last_baseline = f.last_baseline;
                        }
                    }
                    let mut margin = cf.margin;
                    if !first {
                        margin.block_start = Au::ZERO;
                    }
                    if !is_end {
                        margin.block_end = Au::ZERO;
                    }
                    pieces.push((
                        k,
                        ChildFragment { offset: LogicalVec::new(cf.offset.inline, top), fragment: Arc::new(piece), margin, in_flow: cf.in_flow },
                    ));
                }
                Ok(UnitOut { pieces, end })
            }
        }
    }

    /// Whether a multicol container holds a forced page break: its columns do not take page
    /// breaks (they are not pages), the pages around it do (§4.2: "If the forced break is not
    /// contained within a matching type of fragmentation context, then the forced break has no
    /// effect" - here it is, two levels up).
    fn multicol_forced(&self, f: &Arc<Fragment>, m: &MulticolFlow) -> bool {
        if self.kind != BreakKind::Page {
            return false;
        }
        if let Some(v) = self.memo.mc_forced.borrow().get(&key(f)) {
            return *v;
        }
        let memo = Memo::default();
        let last = m.segs.len().saturating_sub(1);
        let mut v = false;
        for (i, seg) in m.segs.iter().enumerate() {
            v |= match seg {
                McSeg::Cols(flow) => {
                    let ctx = Ctx {
                        tree: self.tree,
                        kind: BreakKind::Page,
                        block_flow: self.block_flow,
                        size: Box::new(|_| Au::MAX),
                        max_k: usize::MAX,
                        dry: true,
                        overflowed: Cell::new(false),
                        strained: Cell::new(false),
                        memo: &memo,
                        flow_root: key(flow),
                        row: None,
                        rtl_pages: false,
                    };
                    ctx.forced_inside(flow)
                }
                McSeg::Span(cf) => {
                    self.forced_inside(&cf.fragment)
                        || (i > 0 && self.edge(&cf.fragment, true).forced())
                        || (i < last && self.edge(&cf.fragment, false).forced())
                }
            };
        }
        self.memo.hold(f);
        self.memo.mc_forced.borrow_mut().insert(key(f), v);
        v
    }

    /// A multicol container met by a fragmentation context around it, when it does not fit or
    /// holds a forced break: each stretch of its flow is laid out again in rows of columns, a
    /// row on each outer fragmentainer, each row as tall as the room left there ("when a
    /// multi-column container breaks across pages, it generates a new row of columns on the
    /// next page", css-break-3 §2.2); "In fragmented contexts, only the last fragment is
    /// balanced" (css-multicol-1 §7.1, `column-fill: balance`). Spanners are cut as any block
    /// between them.
    fn place_multicol(&self, f: &Arc<Fragment>, m: &MulticolFlow, start: Pos, lv: Level) -> Result<Plan, Fail> {
        let bp_s = f.border.block_start + f.padding.block_start;
        let bp_e = f.border.block_end + f.padding.block_end;
        let content_top = Pos { k: start.k, y: start.y + bp_s };
        let mut cur = content_top;
        let mut rows = Vec::new();
        let mut spans = Vec::new();
        let paged = self.kind == BreakKind::Page;
        let mut pending = false;
        for seg in &m.segs {
            match seg {
                McSeg::Cols(flow) => {
                    if flow.children.is_empty() {
                        continue;
                    }
                    if pending {
                        cur = self.next(cur.k, &lv)?;
                        pending = false;
                    }
                    cur = self.place_columns(f, m, flow, cur, lv, &mut rows)?;
                }
                McSeg::Span(cf) => {
                    let ms = cf.margin.block_start.max(Au::ZERO);
                    if (pending || (paged && self.edge(&cf.fragment, true).forced())) && cur != content_top {
                        // "margins after the break are preserved".
                        cur = self.next(cur.k, &lv)?;
                        cur.y += ms;
                    } else if cur.y + ms >= self.limit(cur.k, &lv) && cur.y > lv.top {
                        // "truncated to zero" at an unforced break.
                        cur = self.next(cur.k, &lv)?;
                    } else {
                        cur.y += ms;
                    }
                    let plan = self.place_box(cf, cur, Level { may_push: false, ..lv })?;
                    let o = self.finish(cf, plan, None)?;
                    spans.extend(o.pieces);
                    cur = o.end;
                    let me = cf.margin.block_end.max(Au::ZERO);
                    cur.y = (cur.y + me).min(self.limit(cur.k, &lv).max(cur.y));
                    pending = paged && self.edge(&cf.fragment, false).forced();
                }
            }
        }
        Ok(Plan::Columns(Box::new(ColumnRows { start, bp_s, bp_e, lv, rows, spans, content_end: cur, width: m.width, gap: m.gap })))
    }

    /// One stretch of a multicol container's flow in rows of columns from `cur`; gives where
    /// it ends.
    fn place_columns(
        &self,
        f: &Arc<Fragment>,
        m: &MulticolFlow,
        flow: &Arc<Fragment>,
        cur: Pos,
        lv: Level,
        out_rows: &mut Vec<(usize, Au, Vec<Vec<ChildFragment>>)>,
    ) -> Result<Pos, Fail> {
        let mut cur = cur;
        if cur.y >= self.limit(cur.k, &lv) && cur.y > lv.top {
            cur = self.next(cur.k, &lv)?;
        }
        if cur.y > lv.top {
            // Content that cannot be cut to the room left here (a monolithic box taller than
            // it) begins on the next fragmentainer instead, as a monolithic box would.
            if self.place_columns_at(f, m, flow, cur, lv, None)?.1 {
                cur = self.next(cur.k, &lv)?;
            }
        }
        Ok(self.place_columns_at(f, m, flow, cur, lv, Some(out_rows))?.0)
    }

    /// `place_columns` from `cur`; with no `out_rows`, only whether a first, sequential pass
    /// overflows. Gives the end and that.
    fn place_columns_at(
        &self,
        f: &Arc<Fragment>,
        m: &MulticolFlow,
        flow: &Arc<Fragment>,
        cur: Pos,
        lv: Level,
        out_rows: Option<&mut Vec<(usize, Au, Vec<Vec<ChildFragment>>)>>,
    ) -> Result<(Pos, bool), Fail> {
        let k0 = cur.k;
        let first_room = (self.limit(k0, &lv) - cur.y).max(one_px());
        let n = m.count.max(1);
        let room = |r: usize| -> Au {
            if r == 0 {
                first_room
            } else {
                (self.limit(k0 + r, &lv) - lv.top).max(one_px())
            }
        };
        let memo = Memo::default();
        let style_fill = self.tree.style(f.node).column_fill();
        // In columns cut by pages, a page break ends the row.
        let row = (self.kind == BreakKind::Page).then_some(n);
        let room = &room;
        let run = |last: Option<(usize, Au)>, dry: bool, max_k: usize| -> Result<(usize, bool, FlowOut), Fail> {
            let ctx = Ctx {
                tree: self.tree,
                kind: BreakKind::Column,
                block_flow: self.block_flow,
                size: Box::new(move |k: usize| {
                    let r = k / n;
                    match last {
                        Some((lr, h)) if r >= lr => h,
                        _ => room(r),
                    }
                }),
                max_k,
                dry,
                overflowed: Cell::new(false),
                strained: Cell::new(false),
                memo: &memo,
                flow_root: key(flow),
                row,
                rtl_pages: false,
            };
            let lv0 = Level { top: Au::ZERO, reserve: Au::ZERO, avoid: false, may_push: false, relax: 0 };
            let o = ctx.place_flow(flow, Pos { k: 0, y: Au::ZERO }, flow.size.block, lv0, true, FlowOpts::default())?;
            Ok((o.content_end.k + 1, ctx.overflowed.get() || ctx.strained.get(), o))
        };
        // Rows filled one after another; then the last row balanced.
        let (count, over, _) = run(None, true, usize::MAX)?;
        let Some(out_rows) = out_rows else {
            return Ok((cur, over));
        };
        if over {
            // What does not fit in the inner columns does not fit here either.
            self.overflowed.set(true);
        }
        let rows = count.div_ceil(n).max(1);
        let lr = rows - 1;
        let mut h = room(lr);
        if style_fill != ColumnFill::Auto {
            let (mut lo, mut hi) = (one_px(), h);
            while lo < hi {
                let mid = Au(lo.0 + (hi.0 - lo.0) / 2);
                match run(Some((lr, mid)), true, rows * n - 1) {
                    Ok((c, over, _)) if c <= rows * n && !over => hi = mid,
                    _ => lo = Au(mid.0 + 1),
                }
            }
            h = hi;
        }
        if k0 + lr > self.max_k {
            return Err(Fail::Stop);
        }
        let top = |r: usize| if r == 0 { cur.y } else { lv.top };
        if !self.dry {
            let (_, _, o) = run(Some((lr, h)), false, usize::MAX)?;
            let mut cols = o.buckets.into_iter();
            for r in 0..rows {
                let mut row = Vec::with_capacity(n);
                for _ in 0..n {
                    row.push(cols.next().unwrap_or_default());
                }
                // Columns past the last row's count overflow in the inline axis.
                if r == lr {
                    row.extend(cols.by_ref());
                }
                out_rows.push((k0 + r, top(r), row));
            }
        }
        Ok((Pos { k: k0 + lr, y: top(lr) + h }, over))
    }

    fn finish_columns(&self, cf: &ChildFragment, cr: ColumnRows) -> UnitOut {
        let end = Pos { k: cr.content_end.k, y: cr.content_end.y + cr.bp_e };
        if self.dry {
            return UnitOut { pieces: Vec::new(), end };
        }
        let f = &cf.fragment;
        let s0 = cr.start.k;
        let last_k = cr.rows.iter().map(|r| r.0).chain(cr.spans.iter().map(|p| p.0)).fold(end.k, usize::max);
        let mut per: Vec<Vec<ChildFragment>> = vec![Vec::new(); last_k - s0 + 1];
        for (k, top, cols) in cr.rows {
            for (c, col) in cols.into_iter().enumerate() {
                let shift = (cr.width + cr.gap) * c as i32;
                for mut x in col {
                    x.offset.inline += shift;
                    x.offset.block += top;
                    per[k - s0].push(x);
                }
            }
        }
        for (k, x) in cr.spans {
            per[k - s0].push(x);
        }
        let mut pieces = Vec::with_capacity(per.len());
        for (i, children) in per.into_iter().enumerate() {
            let k = s0 + i;
            let first = i == 0;
            let is_end = k == end.k;
            let top = if first { cr.start.y } else { cr.lv.top };
            let ctop = if first { cr.start.y + cr.bp_s } else { cr.lv.top };
            let bottom = if is_end {
                end.y
            } else if k < end.k {
                self.limit(k, &cr.lv)
            } else {
                top
            };
            let mut piece = Fragment {
                node: f.node,
                writing_mode: f.writing_mode,
                size: LogicalSize::new(f.size.inline, (bottom - top).max(Au::ZERO)),
                border: f.border,
                padding: f.padding,
                children,
                first_baseline: None,
                last_baseline: None,
            };
            if !first {
                piece.border.block_start = Au::ZERO;
                piece.padding.block_start = Au::ZERO;
            }
            if !is_end {
                piece.border.block_end = Au::ZERO;
                piece.padding.block_end = Au::ZERO;
            }
            for c in &mut piece.children {
                c.offset.block -= ctop;
            }
            let mut margin = cf.margin;
            if !first {
                margin.block_start = Au::ZERO;
            }
            if !is_end {
                margin.block_end = Au::ZERO;
            }
            pieces
                .push((k, ChildFragment { offset: LogicalVec::new(cf.offset.inline, top), fragment: Arc::new(piece), margin, in_flow: cf.in_flow }));
        }
        UnitOut { pieces, end }
    }
}

fn plan_end(p: &Plan) -> Pos {
    match p {
        Plan::Whole { at, size } => Pos { k: at.k, y: at.y + *size },
        Plan::Split(s) => Pos { k: s.content_end.k, y: s.content_end.y + s.bp_e },
        Plan::Columns(c) => Pos { k: c.content_end.k, y: c.content_end.y + c.bp_e },
    }
}

fn at_block(c: &ChildFragment, y: Au) -> ChildFragment {
    ChildFragment { offset: LogicalVec::new(c.offset.inline, y), fragment: c.fragment.clone(), margin: c.margin, in_flow: c.in_flow }
}

/// Whether pages progress right to left: "the page progression direction ... is the inline base
/// direction of the root" in horizontal writing modes, right to left in vertical-rl.
fn rtl_progression(wm: WritingMode) -> bool {
    if wm.is_horizontal() {
        wm.is_inline_reversed()
    } else {
        wm.block_flow == BlockFlow::VerticalRl || wm.block_flow == BlockFlow::SidewaysRl
    }
}

/// Flex, grid and table containers, and table row groups and rows: their children are parallel
/// flows (module docs).
fn is_parallel<S: StyleSource>(style: &S) -> bool {
    match style.display_inner() {
        DisplayInner::Flex | DisplayInner::Grid | DisplayInner::Table => true,
        _ => matches!(crate::table::part_of(style), TablePart::RowGroup | TablePart::HeaderGroup | TablePart::FooterGroup | TablePart::Row),
    }
}

/// css-multicol-1 §2: "An element whose 'column-width' or 'column-count' property is not auto
/// establishes a multi-column container", for a block container.
fn is_multicol_style<S: StyleSource>(style: &S) -> bool {
    (style.column_count().is_some() || style.column_width().is_some())
        && matches!(style.display_inner(), DisplayInner::Flow | DisplayInner::FlowRoot)
        && matches!(crate::table::part_of(style), TablePart::None | TablePart::Cell | TablePart::Caption)
}

/// Whether a box is laid out as a multicol container in this space (not when its writing mode
/// is orthogonal to its containing block's: TODO).
pub(crate) fn is_multicol<S: StyleSource>(style: &S, space: &ConstraintSpace) -> bool {
    is_multicol_style(style) && !style.writing_mode().is_orthogonal_to(space.writing_mode)
}

/// `column-gap` of a multicol container: "normal" is 1em (css-multicol-1 §4.1).
fn column_gap<S: StyleSource>(style: &S, base: Option<Au>) -> Au {
    if style.column_gap_normal() {
        style.inline_style().font.size
    } else {
        style.column_gap().resolve(base).unwrap_or(Au::ZERO).max(Au::ZERO)
    }
}

/// The used column count and width, css-multicol-1 §3.4 "The Pseudo-algorithm":
/// "if column-width = auto then N := column-count; else if column-count = auto then N :=
/// max(1, floor((U + column-gap)/(column-width + column-gap))); else N := min(column-count,
/// max(1, floor((U + column-gap)/(column-width + column-gap))))" and "W := max(0, (U +
/// column-gap)/N - column-gap)", with "the column size [floored] to a UA-specified value to
/// avoid division by zero" (1px).
fn used_columns<S: StyleSource>(style: &S, u: Au, gap: Au) -> (usize, Au) {
    let count = style.column_count().map(|c| c.clamp(1, 1000) as i64);
    let fit = |w: Au| -> i64 {
        let w = w.max(one_px());
        (((u + gap).0 as i64) / ((w + gap).0 as i64).max(1)).max(1)
    };
    let n = match (style.column_width(), count) {
        (None, Some(c)) => c,
        (Some(w), None) => fit(w).min(100_000),
        (Some(w), Some(c)) => c.min(fit(w)),
        (None, None) => 1,
    }
    .max(1);
    let w = Au(((((u + gap).0 as i64) / n) - gap.0 as i64).max(0) as i32);
    (n as usize, w)
}

/// The intrinsic sizes of a multicol container's content box from its content's (sizing.rs):
/// the content's for one column, then N columns and their gaps when `column-count` gives N;
/// `column-width` is a floor of the column's max-content size.
pub(crate) fn multicol_intrinsic<S: StyleSource>(style: &S, content: IntrinsicSizes) -> IntrinsicSizes {
    if !is_multicol_style(style) {
        return content;
    }
    let gap = column_gap(style, None);
    let col_max = content.max_content.max(style.column_width().unwrap_or(Au::ZERO));
    match style.column_count() {
        Some(c) => {
            let n = c.clamp(1, 1000) as i32;
            IntrinsicSizes::new(content.min_content * n + gap * (n - 1), col_max * n + gap * (n - 1))
        }
        None => IntrinsicSizes::new(content.min_content, col_max.max(content.min_content)),
    }
}

/// The columns of one stretch of a multicol container's flow (`seg`): the column height and,
/// per column, the fragments in it (block offsets from the column's top).
#[allow(clippy::too_many_arguments)]
fn columnize<S: StyleSource>(
    tree: &BoxTree<S>,
    seg: &Arc<Fragment>,
    n: usize,
    avail: Option<Au>,
    balance: bool,
    memo: &Memo,
) -> (Au, Vec<Vec<ChildFragment>>) {
    let extent = seg.size.block;
    let run = |h: Au, dry: bool, max_k: usize| -> Result<(usize, bool, FlowOut), Fail> {
        #[cfg(test)]
        tests::PASSES.with(|p| p.set(p.get() + 1));
        let ctx = Ctx {
            tree,
            kind: BreakKind::Column,
            block_flow: seg.writing_mode.block_flow,
            size: Box::new(move |_| h),
            max_k,
            dry,
            overflowed: Cell::new(false),
            strained: Cell::new(false),
            memo,
            flow_root: key(seg),
            row: None,
            rtl_pages: false,
        };
        let lv = Level { top: Au::ZERO, reserve: Au::ZERO, avoid: false, may_push: false, relax: 0 };
        let o = ctx.place_flow(seg, Pos { k: 0, y: Au::ZERO }, extent, lv, true, FlowOpts::default())?;
        Ok((o.content_end.k + 1, ctx.overflowed.get() || ctx.strained.get(), o))
    };
    let h = match avail {
        // "auto: fill columns sequentially" when the height is given.
        Some(a) if !balance => a.max(one_px()),
        _ => {
            // "balance: Balance content equally between columns, as far as possible": the least
            // height that holds the content in N columns (or in as many as its forced breaks
            // make) with nothing overflowing a column.
            let mut hi = extent.max(one_px());
            if let Some(a) = avail {
                hi = hi.min(a.max(one_px()));
            }
            let full = run(hi, true, usize::MAX).map(|r| (r.0, r.1)).unwrap_or((usize::MAX, true));
            let target = n.max(full.0);
            if avail.is_some() && (full.0 > n || full.1) {
                hi
            } else {
                let mut lo = Au((extent.0 / target as i32).max(one_px().0)).min(hi);
                // The least it can be is the content shared equally, which is the answer when
                // the content breaks anywhere (rows of items cut where the column ends): try it
                // first. Else look upward from it in steps, the first as much as spilled past
                // the last column spread over the columns, each twice the one before, until a
                // height holds it; the search then runs between the last two. Each try is a
                // pass over all the content: a grid of thousands of items is cut in a few
                // passes, not one per halving of the height in 1/60 px.
                if lo < hi {
                    let base = lo;
                    match run(base, true, usize::MAX) {
                        Ok((c, over, _)) if c <= target && !over => hi = base,
                        tried => {
                            lo = Au(base.0 + 1);
                            let spill = match tried {
                                Ok((c, _, o)) if c > target => {
                                    Au((base.0 as i64 * (c - target - 1) as i64 + o.content_end.y.0 as i64).clamp(0, i32::MAX as i64) as i32)
                                },
                                _ => Au::ZERO,
                            };
                            let mut step = Au((spill.0 + target as i32 - 1) / target as i32).max(one_px());
                            loop {
                                let at = Au(base.0.saturating_add(step.0));
                                if at >= hi {
                                    break;
                                }
                                match run(at, true, target - 1) {
                                    Ok((c, over, _)) if c <= target && !over => {
                                        hi = at;
                                        break;
                                    },
                                    _ => lo = Au(at.0 + 1),
                                }
                                step = Au(step.0.saturating_mul(2));
                            }
                        },
                    }
                }
                while lo < hi {
                    let mid = Au(lo.0 + (hi.0 - lo.0) / 2);
                    match run(mid, true, target - 1) {
                        Ok((c, over, _)) if c <= target && !over => hi = mid,
                        _ => lo = Au(mid.0 + 1),
                    }
                }
                hi
            }
        }
    };
    // Content with no block size takes none ("as far as possible": 1px is the floor of the
    // fragmentainer used to cut it, not of the columns).
    let h_used = if extent == Au::ZERO { Au::ZERO } else { h };
    match run(h, false, usize::MAX) {
        Ok((_, _, o)) => (h_used, o.buckets),
        Err(_) => (h_used, Vec::new()),
    }
}

/// Lay out a multicol container (css-multicol-1 §2): its content is laid out once at the column
/// width as one tall column ("These column boxes establish an independent block formatting
/// context into which the multi-column container's content flows"), then cut into columns
/// (`columnize`); a `column-span: all` child "forces a column break and is taken out of flow
/// to span across all columns", the content before it "balanced across all columns in the
/// immediately preceding multi-column line", what follows in a new line.
pub(crate) fn layout_multicol<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> LayoutResult {
    let style = tree.style(id);
    let wm = style.writing_mode();
    let bm = BoxModel::resolve(style, wm, space.percentage_inline);
    let sizing = LogicalSizing::from_style(style, wm);
    let (used_inline, ms, me) = match ov.inline {
        Some(v) => (v, bm.margin.inline_start.unwrap_or_default(), bm.margin.inline_end.unwrap_or_default()),
        None => resolve_inline_size(tree, id, &sizing, &bm, space),
    };
    let bp_i = bm.border_padding_inline();
    let bp_b = bm.border_padding_block();
    let u = (used_inline - bp_i).max(Au::ZERO);
    let gap = column_gap(style, Some(u));
    let (n, w) = used_columns(style, u, gap);
    let mut fs = *space;
    fs.establishes_bfc = true;
    let flow_r =
        crate::block::layout_container_with(tree, id, &fs, &SizeOverride { inline: Some(w + bp_i), block: None, own_block_from_content: true });
    let flow = flow_r.fragment.clone();
    let (pref, min, max) = ov.block_constraints(resolve_block_constraints(style, &sizing, &bm, space), bp_b);
    let avail = match pref {
        Some(p) => Some((clamp(p, min, max) - bp_b).max(Au::ZERO)),
        None if max < Au::MAX => Some((max - bp_b).max(Au::ZERO)),
        None => None,
    };
    let definite = pref.is_some();
    let fill = style.column_fill();
    // The stretches between spanners.
    let mut spans: Vec<usize> = Vec::new();
    for (i, c) in flow.children.iter().enumerate() {
        let cs = tree.style(c.fragment.node);
        if c.in_flow && cs.column_span() == ColumnSpan::All && !crate::inline::is_inline_level(tree, c.fragment.node) {
            spans.push(i);
        }
    }
    let content_b = flow.content_size().block;
    let seg_of = |a: usize, b: usize, from: Au, to: Au| -> Arc<Fragment> {
        let children = flow.children[a..b]
            .iter()
            .map(|c| ChildFragment { offset: LogicalVec::new(c.offset.inline, c.offset.block - from), ..c.clone() })
            .collect();
        Arc::new(Fragment {
            node: id,
            writing_mode: wm,
            size: LogicalSize::new(w, (to - from).max(Au::ZERO)),
            border: LogicalSides::all(Au::ZERO),
            padding: LogicalSides::all(Au::ZERO),
            children,
            first_baseline: None,
            last_baseline: None,
        })
    };
    let memo = Memo::default();
    let mut children: Vec<ChildFragment> = Vec::new();
    let mut row_top = Au::ZERO;
    let mut from_child = 0;
    let mut from_u = Au::ZERO;
    let mut first_baseline = None;
    let mut first_row_h = None;
    let mut segs: Vec<McSeg> = Vec::new();
    for si in 0..=spans.len() {
        let last = si == spans.len();
        let (to_child, to_u) = if last {
            (flow.children.len(), content_b.max(from_u))
        } else {
            let c = &flow.children[spans[si]];
            (spans[si], (c.offset.block - c.margin.block_start.max(Au::ZERO)).max(from_u))
        };
        let seg = seg_of(from_child, to_child, from_u, to_u);
        if !seg.children.is_empty() {
            segs.push(McSeg::Cols(seg.clone()));
        }
        let room = avail.map(|a| (a - row_top).max(Au::ZERO));
        let balance = !(last && fill == ColumnFill::Auto && definite);
        let (h, cols) =
            if seg.children.is_empty() { (Au::ZERO, Vec::new()) } else { columnize(tree, &seg, n, if last { room } else { None }, balance, &memo) };
        if first_row_h.is_none() {
            first_row_h = Some(h);
        }
        for (ci, col) in cols.into_iter().enumerate() {
            let shift = (w + gap) * ci as i32;
            for mut c in col {
                c.offset.inline += shift;
                c.offset.block += row_top;
                children.push(c);
            }
        }
        row_top += h;
        if !last {
            // The spanner, laid out across the whole content box.
            let node = flow.children[spans[si]].fragment.node;
            let mut ss = ConstraintSpace::new(wm, u, None, space.initial_containing_block);
            ss.establishes_bfc = true;
            let r = layout_block_level(tree, node, &ss);
            let rel = crate::positioned::relative_offset(tree.style(node), wm, u, None);
            row_top += r.margin.block_start;
            let span = ChildFragment {
                offset: LogicalVec::new(r.margin.inline_start + rel.inline, row_top + rel.block),
                fragment: r.fragment.clone(),
                margin: r.margin,
                in_flow: true,
            };
            segs.push(McSeg::Span(span.clone()));
            children.push(span);
            row_top += r.fragment.size_in(wm).block + r.margin.block_end;
            let c = &flow.children[spans[si]];
            from_child = spans[si] + 1;
            from_u = c.offset.block + c.fragment.size_in(wm).block + c.margin.block_end.max(Au::ZERO);
        }
    }
    if let Some(b) = flow.first_baseline {
        let fb = flow.border.block_start + flow.padding.block_start;
        if spans.is_empty() && b - fb <= first_row_h.unwrap_or(Au::ZERO) {
            first_baseline = Some(b - fb + bm.border.block_start + bm.padding.block_start);
        }
    }
    let block = match pref {
        Some(p) => clamp(p, min, max),
        None => clamp(row_top + bp_b, min, max),
    };
    let fragment = Arc::new(Fragment {
        node: id,
        writing_mode: wm,
        size: LogicalSize::new(used_inline, block),
        border: bm.border,
        padding: bm.padding,
        children,
        first_baseline,
        last_baseline: None,
    });
    remember_multicol(&fragment, MulticolFlow { segs, count: n, width: w, gap });
    let margin = LogicalSides::new(ms, me, flow_r.margin.block_start, flow_r.margin.block_end);
    LayoutResult {
        fragment,
        margin,
        start_margin: CollapsedMargin::new(margin.block_start),
        end_margin: CollapsedMargin::new(margin.block_end),
        collapses_through: false,
    }
}

/// Cut a laid-out box (`root`, as placed in its parent: its block offset is where it starts in
/// the first fragmentainer) into fragmentainers of these block sizes (the last size repeats),
/// in a context of this kind whose block flow is `wm`'s. Gives, for each fragmentainer, the
/// root's piece in it.
pub fn fragment_flow<S: StyleSource>(tree: &BoxTree<S>, root: &ChildFragment, wm: WritingMode, kind: BreakKind, sizes: &[Au]) -> FragmentedFlow {
    let sizes: Vec<Au> = if sizes.is_empty() { vec![one_px()] } else { sizes.to_vec() };
    let memo = Memo::default();
    let ctx = Ctx {
        tree,
        kind,
        block_flow: wm.block_flow,
        size: Box::new(move |k| sizes[k.min(sizes.len() - 1)]),
        max_k: usize::MAX,
        dry: false,
        overflowed: Cell::new(false),
        strained: Cell::new(false),
        memo: &memo,
        flow_root: 0,
        row: None,
        rtl_pages: kind == BreakKind::Page && rtl_progression(wm),
    };
    let lv = Level { top: Au::ZERO, reserve: Au::ZERO, avoid: false, may_push: false, relax: 0 };
    let start = Pos { k: 0, y: root.offset.block };
    let mut out: FragmentedFlow = Vec::new();
    let pieces = match ctx.place_box(root, start, lv).and_then(|p| ctx.finish(root, p, None)) {
        Ok(o) => o.pieces,
        Err(_) => vec![(0, root.clone())],
    };
    for (k, cf) in pieces {
        while out.len() <= k {
            out.push(Vec::new());
        }
        out[k].push(cf);
    }
    out
}

/// Lay the document out in pages of this size (css-break-3 with page breaks; css-page-3's
/// margins and page boxes are not here: each page is the size given). Each page is a document
/// layout of its own, holding the root's piece on that page.
pub fn layout_pages<S: StyleSource>(tree: &BoxTree<S>, root: NodeId, page: PhysicalSize) -> Vec<DocumentLayout> {
    let doc = crate::block::layout_document(tree, root, page);
    let wm = doc.writing_mode;
    let block = LogicalSize::from_physical(page, wm).block;
    fragment_flow(tree, &doc.root, wm, BreakKind::Page, &[block])
        .into_iter()
        .map(|pieces| DocumentLayout { viewport: page, writing_mode: wm, root: pieces.into_iter().next().unwrap_or_else(|| doc.root.clone()) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{LengthPercentage, Size, Style};
    use crate::tree::NaturalSize;

    thread_local! {
        /// Passes `columnize` made over the content (dry ones and the last).
        pub(super) static PASSES: Cell<u32> = const { Cell::new(0) };
    }

    /// The column height of a 4-column multicol container 400px wide holding these children
    /// (made by `fill`), and how many passes cutting it took.
    fn balance(fill: impl FnOnce(&mut BoxTree<Style>, NodeId)) -> (Au, u32) {
        let mut tree: BoxTree<Style> = BoxTree::new();
        let root = tree.add_container(Style::default());
        let mc = tree.add_container(Style { column_count: Some(4), column_gap: LengthPercentage::px(0), ..Style::default() });
        tree.append_child(root, mc);
        fill(&mut tree, mc);
        PASSES.with(|p| p.set(0));
        let doc = crate::block::layout_document(&tree, root, crate::geom::PhysicalSize::from_px(400, 600));
        let mc = &doc.root.fragment.children[0].fragment;
        (mc.size.block, PASSES.with(|p| p.get()))
    }

    #[test]
    fn content_that_breaks_anywhere_is_balanced_in_three_passes() {
        // One block 48,000px tall: the columns are a quarter of it. Its full height, the quarter
        // tried first, and the cut: not one pass per halving of the height (24 before).
        let (h, passes) = balance(|t, mc| {
            let b = t.add_container(Style { height: Size::px(48_000), ..Style::default() });
            t.append_child(mc, b);
        });
        assert_eq!(h, Au::from_px(12_000));
        assert_eq!(passes, 3);
    }

    #[test]
    fn unbreakable_pieces_find_the_least_height_that_holds_them() {
        // Ten images 100px tall in 4 columns: 3, 3, 3 and 1 in columns 300px tall; 2,000 rows of
        // 24px make 12,000px columns (500 each).
        for (count, tall, want) in [(10, 100, 300), (2_000, 24, 12_000), (7, 100, 200), (1, 50, 50)] {
            let (h, passes) = balance(|t, mc| {
                for _ in 0..count {
                    let img = t.add_replaced(Style::default(), NaturalSize::px(10, tall));
                    let line = t.add_container(Style::default());
                    t.append_child(line, img);
                    t.append_child(mc, line);
                }
            });
            assert_eq!(h, Au::from_px(want), "{count} pieces of {tall}px");
            assert!(passes <= 20, "{count} pieces of {tall}px: {passes} passes");
        }
    }

    #[test]
    fn a_spill_far_past_the_columns_still_finds_the_least_height() {
        // One piece taller than the rest together: the quarter of the content spills far, and
        // the steps upward double until the tall piece fits.
        let (h, _) = balance(|t, mc| {
            for tall in [10, 10, 10, 1_000, 10] {
                let img = t.add_replaced(Style::default(), NaturalSize::px(10, tall));
                let line = t.add_container(Style::default());
                t.append_child(line, img);
                t.append_child(mc, line);
            }
        });
        assert_eq!(h, Au::from_px(1_000));
    }
}
