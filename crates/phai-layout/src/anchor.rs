//! Anchor positioning (css-anchor-position-1): where an absolutely positioned box finds its
//! anchors, and what `anchor()`, `anchor-size()`, `position-area` and `anchor-center` resolve
//! to. positioned.rs applies them (and position fallback, position-visibility) when it lays
//! the box out in its containing block.
//!
//! The anchors of a box are found among the boxes its containing block's layout made (§2.3
//! "possible anchor": a descendant of the box's containing block, laid out before it): the
//! containing block's fragments are walked once, when one of the boxes placed in it uses
//! anchors, and the positioned boxes placed there are added as they are placed (they come
//! after in-flow content: "laid out strictly before positioned el"). What is inside an
//! absolutely positioned box among them is not taken: "the last containing block in el's
//! containing block chain before reaching query el's containing block is not absolutely
//! positioned". The anchor box is "the border box edge of the principal box": the bounding
//! rectangle of its fragments (an inline box's on several lines).
//!
//! All rectangles here are physical, from the top-left corner of the containing block's
//! padding box.

use std::collections::HashMap;

use crate::fragment::ChildFragment;
use crate::geom::{Au, LogicalRect, LogicalVec, PhysicalPoint, PhysicalRect, PhysicalSize, WritingMode};
use crate::style::{AnchorDim, AnchorFn, AnchorName, AnchorSide, AnchorSizeFn, AnchorValue, AreaAxis, AreaRegion, PositionArea, StyleSource};
use crate::tree::{BoxTree, NodeId};

/// A frame the fragments given to `AnchorMap` are placed in: offsets in `wm` from `start`,
/// a point given from the start corner of the containing block's padding box, which is
/// `padding` (physical) in size.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub wm: WritingMode,
    pub start: LogicalVec,
    pub padding: PhysicalSize,
}

/// The named boxes found in a containing block, in the order found.
#[derive(Default)]
pub(crate) struct AnchorMap {
    /// Each named box once, with its bounding rectangle.
    boxes: Vec<(NodeId, PhysicalRect)>,
    at: HashMap<NodeId, usize>,
    /// The boxes (indices into `boxes`) with each name.
    by_name: HashMap<AnchorName, Vec<usize>>,
    /// Only descendants of this box are taken (an inline containing block, whose fragments
    /// sit among others on its lines).
    within: Option<NodeId>,
}

impl AnchorMap {
    /// The named boxes in the fragments laid out in a containing block (in `frame`), those
    /// inside absolutely positioned boxes placed there left out; with `within`, only that
    /// box's descendants.
    pub(crate) fn build<'a, S: StyleSource>(
        tree: &BoxTree<S>,
        children: impl IntoIterator<Item = &'a ChildFragment>,
        frame: Frame,
        within: Option<NodeId>,
    ) -> AnchorMap {
        let mut map = AnchorMap { within, ..AnchorMap::default() };
        for c in children {
            // "If el has a different containing block from query el, the last containing block
            // in el's containing block chain before reaching query el's containing block is not
            // absolutely positioned": what is inside a positioned box placed here is not taken.
            let alone = tree.contains(c.fragment.node) && tree.style(c.fragment.node).position().is_out_of_flow();
            map.add_child(tree, c, frame, alone);
        }
        map
    }

    /// Add a fragment placed in the containing block and, unless `alone`, the boxes inside it.
    pub(crate) fn add_child<S: StyleSource>(&mut self, tree: &BoxTree<S>, c: &ChildFragment, frame: Frame, alone: bool) {
        let top = LogicalRect::new(
            LogicalVec::new(frame.start.inline + c.offset.inline, frame.start.block + c.offset.block),
            c.fragment.size_in(frame.wm),
        )
        .to_physical(frame.wm, frame.padding);
        let mut stack: Vec<(&ChildFragment, PhysicalRect, bool)> = vec![(c, top, alone)];
        while let Some((child, rect, alone)) = stack.pop() {
            let f = &child.fragment;
            self.note(tree, f.node, rect);
            if alone {
                continue;
            }
            // Deeper down everything was laid out before the boxes placed here, positioned
            // boxes of other containing blocks and what is in them too.
            let inner = rect.deflate(&f.physical_border_padding());
            for k in f.children.iter().rev() {
                let r = LogicalRect::new(k.offset, k.fragment.size_in(f.writing_mode)).to_physical(f.writing_mode, inner.size).translate(inner.origin);
                stack.push((k, r, false));
            }
        }
    }

    fn note<S: StyleSource>(&mut self, tree: &BoxTree<S>, node: NodeId, rect: PhysicalRect) {
        if !tree.contains(node) || self.within.is_some_and(|w| !is_ancestor(tree, w, node)) {
            return;
        }
        let names = tree.style(node).anchor_names();
        if names.is_empty() {
            return;
        }
        if let Some(&i) = self.at.get(&node) {
            // Another fragment of the same box (an inline box on several lines).
            let r = &mut self.boxes[i].1;
            *r = union(*r, rect);
            return;
        }
        let i = self.boxes.len();
        self.boxes.push((node, rect));
        self.at.insert(node, i);
        for &n in names {
            self.by_name.entry(n).or_default().push(i);
        }
    }

    /// The target anchor of `query` for `name` (§2.3 "target anchor element"): the last box
    /// in tree order with that name that `query` may see through `anchor-scope`.
    pub(crate) fn find<S: StyleSource>(&self, tree: &BoxTree<S>, query: NodeId, name: AnchorName) -> Option<(NodeId, PhysicalRect)> {
        let list = self.by_name.get(&name)?;
        let mut best: Option<(NodeId, PhysicalRect)> = None;
        for &i in list {
            let (n, r) = self.boxes[i];
            if n == query || is_ancestor(tree, query, n) || !in_scope(tree, query, n, name) {
                continue;
            }
            best = match best {
                Some((b, _)) if tree_order_before(tree, n, b) => best,
                _ => Some((n, r)),
            };
        }
        best
    }
}

/// The anchors a containing block's positioned boxes look among: those of its fragments
/// (`base`, built once and perhaps shared by several containing blocks, as a grid's areas,
/// with where its frame's origin is in this containing block's), and the positioned boxes
/// placed in it so far (`local`).
pub(crate) struct Anchors<'a> {
    pub base: Option<(&'a AnchorMap, PhysicalPoint)>,
    pub local: &'a AnchorMap,
}

impl Anchors<'_> {
    /// The target anchor of `query` for `name`, the later in tree order of the two.
    pub(crate) fn find<S: StyleSource>(&self, tree: &BoxTree<S>, query: NodeId, name: AnchorName) -> Option<(NodeId, PhysicalRect)> {
        let a = self.base.and_then(|(m, at)| m.find(tree, query, name).map(|(n, r)| (n, r.translate(at))));
        let b = self.local.find(tree, query, name);
        match (a, b) {
            (Some(x), Some(y)) => Some(if tree_order_before(tree, x.0, y.0) { y } else { x }),
            (x, y) => x.or(y),
        }
    }
}

/// What a caller gives `place_in_containing_block_with` for the anchors in its fragments: a
/// cell the map is built into when first needed, how to build it, and where the map's origin
/// is in the containing block's padding box.
pub(crate) type AnchorBase<'a> = (&'a std::cell::OnceCell<AnchorMap>, &'a dyn Fn() -> AnchorMap, PhysicalPoint);

fn union(a: PhysicalRect, b: PhysicalRect) -> PhysicalRect {
    let x0 = a.x().min(b.x());
    let y0 = a.y().min(b.y());
    let x1 = (a.x() + a.width()).max(b.x() + b.width());
    let y1 = (a.y() + a.height()).max(b.y() + b.height());
    PhysicalRect::new(x0, y0, x1 - x0, y1 - y0)
}

/// Whether `a` is an ancestor of `n` (not `n` itself).
fn is_ancestor<S: StyleSource>(tree: &BoxTree<S>, a: NodeId, n: NodeId) -> bool {
    let mut cur = tree.parent(n);
    while let Some(p) = cur {
        if p == a {
            return true;
        }
        cur = tree.parent(p);
    }
    false
}

/// The nearest box at or above `n` whose `anchor-scope` covers `name`.
fn scope_of<S: StyleSource>(tree: &BoxTree<S>, n: NodeId, name: AnchorName) -> Option<NodeId> {
    let mut cur = Some(n);
    while let Some(p) = cur {
        if tree.style(p).anchor_scope().scopes(name) {
            return Some(p);
        }
        cur = tree.parent(p);
    }
    None
}

/// `anchor-scope` (§2.3): "scopes the specified anchor names, and lookups for these anchor
/// names, to this element's subtree": the anchor's scope must hold the query, and the query's
/// the anchor.
fn in_scope<S: StyleSource>(tree: &BoxTree<S>, query: NodeId, anchor: NodeId, name: AnchorName) -> bool {
    let holds = |s: Option<NodeId>, n: NodeId| s.is_none_or(|s| s == n || is_ancestor(tree, s, n));
    holds(scope_of(tree, anchor, name), query) && holds(scope_of(tree, query, name), anchor)
}

/// Whether `a` comes before `b` in tree order (pre-order).
fn tree_order_before<S: StyleSource>(tree: &BoxTree<S>, a: NodeId, b: NodeId) -> bool {
    if is_ancestor(tree, a, b) {
        return true;
    }
    if is_ancestor(tree, b, a) {
        return false;
    }
    let path = |n: NodeId| {
        let mut p = vec![n];
        let mut cur = tree.parent(n);
        while let Some(x) = cur {
            p.push(x);
            cur = tree.parent(x);
        }
        p.reverse();
        p
    };
    let (pa, pb) = (path(a), path(b));
    let mut k = 0;
    while k < pa.len() && k < pb.len() && pa[k] == pb[k] {
        k += 1;
    }
    if k == 0 || k >= pa.len() || k >= pb.len() {
        return false;
    }
    let kids = tree.children(pa[k - 1]);
    let ia = kids.iter().position(|&c| c == pa[k]);
    let ib = kids.iter().position(|&c| c == pb[k]);
    ia < ib
}

/// Whether `wm`'s start side along the physical x axis (`x`) or y axis is the side of smaller
/// coordinates.
pub(crate) fn start_at_min(wm: WritingMode, x: bool) -> bool {
    crate::positioned::start_at_min(wm, x)
}

/// An edge of the anchor box, as a physical coordinate along x (`x`) or y.
fn edge(r: PhysicalRect, x: bool, max: bool) -> Au {
    match (x, max) {
        (true, false) => r.x(),
        (true, true) => r.x() + r.width(),
        (false, false) => r.y(),
        (false, true) => r.y() + r.height(),
    }
}

/// The value of `anchor()` (§3.2) in the inset of the physical side `side` (0 top, 1 right, 2
/// bottom, 3 left) of a containing block `cb`, the anchor box being `a`; `None` where the
/// side does not apply to that inset ("If its <anchor-side> specifies a physical keyword, it's
/// specified in an inset property applicable to that axis").
pub(crate) fn inset_value(f: &AnchorFn, side: usize, a: PhysicalRect, cb: PhysicalRect, cb_wm: WritingMode, own_wm: WritingMode) -> Option<Au> {
    let x = side == 1 || side == 3;
    // The inset's own side is the max side of its axis for right and bottom.
    let inset_at_max = side == 1 || side == 2;
    let along = |start_min: bool, frac: f32| {
        let (s, e) = if start_min { (edge(a, x, false), edge(a, x, true)) } else { (edge(a, x, true), edge(a, x, false)) };
        s + Au::from_f32_px((e - s).to_f32_px() * frac)
    };
    let pos = match f.side {
        // "inside refers to the same side as the inset property ... while outside refers to
        // the opposite."
        AnchorSide::Inside => edge(a, x, inset_at_max),
        AnchorSide::Outside => edge(a, x, !inset_at_max),
        AnchorSide::Top if !x => edge(a, false, false),
        AnchorSide::Bottom if !x => edge(a, false, true),
        AnchorSide::Left if x => edge(a, true, false),
        AnchorSide::Right if x => edge(a, true, true),
        AnchorSide::Top | AnchorSide::Bottom | AnchorSide::Left | AnchorSide::Right => return None,
        // "by resolving the keyword against the writing mode of either the positioned element
        // (for self-start and self-end) or the positioned element's containing block (for
        // start and end)."
        AnchorSide::Start => along(start_at_min(cb_wm, x), 0.0),
        AnchorSide::End => along(start_at_min(cb_wm, x), 1.0),
        AnchorSide::SelfStart => along(start_at_min(own_wm, x), 0.0),
        AnchorSide::SelfEnd => along(start_at_min(own_wm, x), 1.0),
        // "center is equivalent to 50%."
        AnchorSide::Center => along(start_at_min(cb_wm, x), 0.5),
        // "a corresponding percentage between the start and end sides, with 0% being
        // equivalent to start and 100% being equivalent to end."
        AnchorSide::Percent(p) => along(start_at_min(cb_wm, x), p / 100.0),
    };
    // The inset is the distance from the containing block's edge on its side.
    Some(if inset_at_max { edge(cb, x, true) - pos } else { pos - edge(cb, x, false) })
}

/// The value of `anchor-size()` (§3.3) in a sizing property of the physical axis `x`
/// (`width`, `min-width`, `max-width`) or y.
pub(crate) fn size_value(f: &AnchorSizeFn, x: bool, a: PhysicalRect, cb_wm: WritingMode, own_wm: WritingMode) -> Au {
    // "If the <anchor-size> keyword is omitted, it defaults to behaving as whatever keyword
    // matches the axis of the property that anchor-size() is used in."
    let width = match f.dim {
        AnchorDim::Same => x,
        AnchorDim::Width => true,
        AnchorDim::Height => false,
        AnchorDim::Inline => cb_wm.is_horizontal(),
        AnchorDim::Block => !cb_wm.is_horizontal(),
        AnchorDim::SelfInline => own_wm.is_horizontal(),
        AnchorDim::SelfBlock => !own_wm.is_horizontal(),
    };
    if width {
        a.width()
    } else {
        a.height()
    }
}

/// What resolving a property's `anchor()` and `anchor-size()` needs: how to find an anchor box
/// (`None`: the default anchor), the containing block (or a position-area's area of it) and the
/// writing modes; it notes whether some reference found no anchor (position-visibility:
/// anchors-valid).
pub(crate) struct Eval<'a> {
    pub find: &'a dyn Fn(Option<AnchorName>) -> Option<PhysicalRect>,
    pub frame: PhysicalRect,
    pub cb_wm: WritingMode,
    pub own_wm: WritingMode,
    pub missing: std::cell::Cell<bool>,
}

impl Eval<'_> {
    /// `v` in a property of the physical axis x (`x`) or y: the inset of the side `inset` (0
    /// top, 1 right, 2 bottom, 3 left), or another property (where `anchor()` is invalid);
    /// percentages of `base`. `None`: invalid at computed-value time, an `anchor()` or
    /// `anchor-size()` without its anchor and without a fallback (§3.2: "If no fallback value
    /// is specified, it makes the declaration referencing it invalid at computed-value time").
    pub(crate) fn value(&self, v: &AnchorValue, x: bool, inset: Option<usize>, base: Au) -> Option<Au> {
        match v {
            AnchorValue::Anchor(f) => {
                let got = inset.and_then(|side| (self.find)(f.name).and_then(|r| inset_value(f, side, r, self.frame, self.cb_wm, self.own_wm)));
                if got.is_none() {
                    self.missing.set(true);
                }
                got.or_else(|| f.fallback.and_then(|lp| lp.resolve(Some(base))))
            }
            AnchorValue::Size(f) => {
                let got = (self.find)(f.name).map(|r| size_value(f, x, r, self.cb_wm, self.own_wm));
                if got.is_none() {
                    self.missing.set(true);
                }
                got.or_else(|| f.fallback.and_then(|lp| lp.resolve(Some(base))))
            }
            AnchorValue::Value(lp) => lp.resolve(Some(base)),
            // Every term is resolved (each notes a missing anchor), then combined.
            AnchorValue::Sum(vs) => self.all(vs, x, inset, base).map(|t| t.into_iter().fold(Au::ZERO, |a, b| a + b)),
            AnchorValue::Product(v, k) => self.value(v, x, inset, base).map(|a| Au::from_f32_px(a.to_f32_px() * k)),
            AnchorValue::Min(vs) => self.all(vs, x, inset, base).and_then(|t| t.into_iter().min()),
            AnchorValue::Max(vs) => self.all(vs, x, inset, base).and_then(|t| t.into_iter().max()),
            // css-values-4 §10.3: "clamp(MIN, VAL, MAX) ... max(MIN, min(VAL, MAX))".
            AnchorValue::Clamp(b) => {
                let t = self.all(&b[..], x, inset, base)?;
                Some(t[1].min(t[2]).max(t[0]))
            }
        }
    }

    fn all(&self, vs: &[AnchorValue], x: bool, inset: Option<usize>, base: Au) -> Option<Vec<Au>> {
        let t: Vec<Option<Au>> = vs.iter().map(|v| self.value(v, x, inset, base)).collect();
        t.into_iter().collect()
    }
}

/// The tracks a `position-area` takes in each physical axis (§3.1.1, §3.1.2), x then y: from
/// the first to the last of the three, counted from the smaller coordinates; `None` when the
/// value names one axis twice.
pub(crate) fn area_tracks(area: PositionArea, cb_wm: WritingMode, own_wm: WritingMode) -> Option<[(u8, u8); 2]> {
    let first = area.first?;
    // An axis named outright: (x?, start at the smaller coordinates?).
    let named = |axis: AreaAxis| -> Option<(bool, bool)> {
        Some(match axis {
            AreaAxis::Left => (true, true),
            AreaAxis::Top => (false, true),
            AreaAxis::X => (true, start_at_min(cb_wm, true)),
            AreaAxis::Y => (false, start_at_min(cb_wm, false)),
            AreaAxis::SelfX => (true, start_at_min(own_wm, true)),
            AreaAxis::SelfY => (false, start_at_min(own_wm, false)),
            AreaAxis::Inline => (cb_wm.is_horizontal(), start_at_min(cb_wm, cb_wm.is_horizontal())),
            AreaAxis::Block => (!cb_wm.is_horizontal(), start_at_min(cb_wm, !cb_wm.is_horizontal())),
            AreaAxis::SelfInline => (own_wm.is_horizontal(), start_at_min(own_wm, own_wm.is_horizontal())),
            AreaAxis::SelfBlock => (!own_wm.is_horizontal(), start_at_min(own_wm, !own_wm.is_horizontal())),
            AreaAxis::Either | AreaAxis::SelfEither => return None,
        })
    };
    // An ambiguous keyword in the physical axis `x`, against `wm`.
    let either = |axis: AreaAxis, x: bool| {
        let wm = if axis == AreaAxis::SelfEither { own_wm } else { cb_wm };
        (x, start_at_min(wm, x))
    };
    // An ambiguous keyword alone or first of two: the block axis (of its writing mode).
    let block_x = |axis: AreaAxis| if axis == AreaAxis::SelfEither { !own_wm.is_horizontal() } else { !cb_wm.is_horizontal() };
    let (a, b) = match area.second {
        // "If only a single keyword is given, it behaves as if the second keyword is span-all
        // if the given keyword is unambiguous about its axis; otherwise it behaves as if the
        // given keyword was repeated."
        None => match named(first.0) {
            Some(ax) => (Some((ax, first.1)), Some(((!ax.0, true), AreaRegion::SpanAll))),
            None => {
                let bx = block_x(first.0);
                (Some((either(first.0, bx), first.1)), Some((either(first.0, !bx), first.1)))
            }
        },
        Some(second) => match (named(first.0), named(second.0)) {
            (Some(p), Some(q)) => {
                if p.0 == q.0 {
                    return None;
                }
                (Some((p, first.1)), Some((q, second.1)))
            }
            // "If one keyword is ambiguous, it takes the axis the other does not."
            (Some(p), None) => (Some((p, first.1)), Some((either(second.0, !p.0), second.1))),
            (None, Some(q)) => (Some((either(first.0, !q.0), first.1)), Some((q, second.1))),
            // "the first refers to the block axis and the second to the inline axis".
            (None, None) => {
                let bx = block_x(first.0);
                (Some((either(first.0, bx), first.1)), Some((either(second.0, !bx), second.1)))
            }
        },
    };
    let mut out = [(0u8, 2u8); 2];
    for ((x, start_min), region) in [a, b].into_iter().flatten() {
        let t = match region {
            AreaRegion::Start => (0, 0),
            AreaRegion::SpanStart => (0, 1),
            AreaRegion::Center => (1, 1),
            AreaRegion::SpanEnd => (1, 2),
            AreaRegion::End => (2, 2),
            AreaRegion::SpanAll => (0, 2),
        };
        out[if x { 0 } else { 1 }] = if start_min { t } else { (2 - t.1, 2 - t.0) };
    }
    Some(out)
}

/// The area of the position-area grid the tracks `t` take (§3.1.2 "the start edge of the box's
/// pre-modification containing block, or the start edge of the default anchor box if that is
/// more start-ward; the start edge of the default anchor box; the end edge of the default
/// anchor box; the end edge of the box's pre-modification containing block, or the end edge
/// of the default anchor box if that is more end-ward").
pub(crate) fn area_rect(t: [(u8, u8); 2], a: PhysicalRect, cb: PhysicalRect) -> PhysicalRect {
    let lines = |x: bool| {
        [
            edge(cb, x, false).min(edge(a, x, false)),
            edge(a, x, false),
            edge(a, x, true),
            edge(cb, x, true).max(edge(a, x, true)),
        ]
    };
    let (lx, ly) = (lines(true), lines(false));
    let x0 = lx[t[0].0 as usize];
    let x1 = lx[t[0].1 as usize + 1];
    let y0 = ly[t[1].0 as usize];
    let y1 = ly[t[1].1 as usize + 1];
    PhysicalRect::new(x0, y0, (x1 - x0).non_negative(), (y1 - y0).non_negative())
}

/// The alignment `normal` becomes in a physical axis for the tracks `t` of a position-area
/// (§3.1.3): toward the anchor, centered for the center track alone, `anchor-center` for all
/// three: `Some(Some(true))` toward the larger coordinates, `Some(Some(false))` toward the
/// smaller, `Some(None)` center, `None` anchor-center.
pub(crate) fn area_alignment(t: (u8, u8)) -> Option<Option<bool>> {
    match t {
        (1, 1) => Some(None),
        (0, 2) => None,
        (0, _) => Some(Some(true)),
        _ => Some(Some(false)),
    }
}
