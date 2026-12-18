//! Block flow: block-level boxes in a block formatting context (CSS 2.2 §9.4.1), their widths
//! (§10.3.3, §10.3.4), heights (§10.6.2, §10.6.3), min/max sizes (§10.4, §10.7), and margin
//! collapsing (§8.3.1).
//!
//! How a box is laid out: its box model (border, padding, margins, sizes) is resolved in its
//! containing block's writing mode, since that is the block it sits in; its contents are laid
//! out in its own writing mode. Its result reports its margins in the containing block's
//! block axis, already collapsed with whatever of its children's margins pass through it,
//! so the parent never looks inside it.
//!
//! Floats, clearance and boxes beside floats (§9.5) are placed here with the BFC's float
//! context (`float.rs`); positioned boxes are handed to their containing block
//! (`positioned.rs`) and relative offsets applied as children are placed (§9.4.3).
//!
//! Runs of inline-level children are anonymous blocks laid out in lines (`inline.rs`, ล5);
//! a pre-measured `NodeKind::Text` is still one block-level line box of its measured size.
//!
//! Not written yet (each a later step of docs/layout-plan.md), with the hook where it goes:
//! - table (ล6): laid out as a flow root.
//!
//! Recursion: laying out a box lays out its children by calling back here, so the stack
//! used grows with the nesting depth: 1,000 levels need more than 2 MB and less than 4 MB in
//! a debug build, more than 1 MB in a release build (measured 2026-12-14). Each step down
//! goes through `stack::deeper`, which goes on on a thread of its own when the host's stack
//! budget is spent: any depth lays out on any stack (stack.rs). Work grows linearly with the
//! number of boxes.

use std::sync::Arc;

use crate::constraint::{ConstraintSpace, InlineSizing};
use crate::float::{
    clear_sides, float_offset, float_side, line_left_is_start, BlockPos, FloatContext, FloatRequest, FloatSide, FlowEnv,
    PendingFloat,
};
use crate::fragment::{ChildFragment, Fragment};
use crate::geom::{Au, LogicalRect, LogicalSides, LogicalSize, LogicalVec, PhysicalPoint, PhysicalRect, PhysicalSize, WritingMode};
use crate::positioned::{finish_box, relative_offset, ContainingBlock, FoundOutOfFlow};
use crate::sizing::{
    clamp, intrinsic_content_sizes, ratio_block_from_inline, replaced_constraints, replaced_used_size,
    used_aspect_ratio, AxisContext, BoxModel, IntrinsicSizes, LogicalSizing,
};
use crate::style::{DisplayInner, Float, StyleSource, Size};
use crate::tree::{BoxTree, NodeId, NodeKind};

/// Adjoining margins collapsed together (CSS 2.2 §8.3.1): the largest positive margin and the
/// most negative one; the collapsed margin is their sum.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct CollapsedMargin {
    pub positive: Au,
    pub negative: Au,
}

impl CollapsedMargin {
    pub const ZERO: CollapsedMargin = CollapsedMargin { positive: Au::ZERO, negative: Au::ZERO };

    pub fn new(margin: Au) -> Self {
        if margin >= Au::ZERO {
            CollapsedMargin { positive: margin, negative: Au::ZERO }
        } else {
            CollapsedMargin { positive: Au::ZERO, negative: margin }
        }
    }

    /// This margin collapsed with another adjoining one.
    pub fn adjoin(self, o: CollapsedMargin) -> Self {
        CollapsedMargin { positive: self.positive.max(o.positive), negative: self.negative.min(o.negative) }
    }

    /// The collapsed margin's width: "the maximum of the adjoining margin widths... the most
    /// negative is deducted from the maximum of the positive ones" (§8.3.1).
    pub fn resolve(self) -> Au {
        self.positive + self.negative
    }
}

/// What laying out one box gives its parent.
#[derive(Clone, PartialEq, Debug)]
pub struct LayoutResult {
    pub fragment: Arc<Fragment>,
    /// The used margins, in the containing block's writing mode (before collapsing).
    pub margin: LogicalSides<Au>,
    /// The box's block-start margin, collapsed with every margin of its descendants that is
    /// adjoining to it.
    pub start_margin: CollapsedMargin,
    /// The same at the block-end side.
    pub end_margin: CollapsedMargin,
    /// The box's own top and bottom margins are adjoining (an empty box, §8.3.1): its margins
    /// collapse through it; all of them are in `start_margin` and `end_margin` is zero.
    pub collapses_through: bool,
}

/// Lay out the block-level box `id` under `space`, or take its kept result.
pub fn layout_block_level<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace) -> LayoutResult {
    let node = tree.node(id);
    if node.reusable.get() {
        if let Some(kept) = node.cache.get(space, &node.out_of_flow) {
            return kept;
        }
    }
    tree.layouts_done.set(tree.layouts_done.get() + 1);
    node.float_free.set(true);
    let result = layout_uncached(tree, id, space, &SizeOverride::NONE);
    node.cache.store(*space, result.clone(), &node.out_of_flow);
    tree.kept_any.set(true);
    // A box that put floats into a context of its own making (it was laid out alone, though
    // it is no formatting context root) must not be taken from the cache into a parent's flow.
    node.reusable.set(node.float_free.get());
    result
}

/// Lay out an in-flow child of block flow with its parent's float context (float.rs). A box
/// that establishes a formatting context, a replaced box and text do not share it and go
/// through `layout_block_level`. A box that shares it is taken from the cache only when the
/// context is empty and the kept layout put no float into it: otherwise the floats around
/// it, and those it adds, make its layout depend on more than its constraint space.
pub(crate) fn layout_in_flow<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    env: &mut FlowEnv,
) -> LayoutResult {
    crate::stack::deeper(|| layout_in_flow_here(tree, id, space, env))
}

fn layout_in_flow_here<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    env: &mut FlowEnv,
) -> LayoutResult {
    let node = tree.node(id);
    if node.foreign && matches!(node.kind, NodeKind::Container) && !establishes_bfc(&node.style, space) {
        // The host's block container in this formatting context (host.rs): its layout
        // depends on the floats, so it is kept only where there are none.
        let empty = env.ctx.is_empty();
        if empty && node.reusable.get() {
            if let Some(kept) = node.cache.get(space, &node.out_of_flow) {
                // Its position is settled as a laid-out one's would be.
                let margin_bs = BoxModel::resolve(&node.style, space.writing_mode, space.percentage_inline).margin.block_start;
                env.ctx.resolve(env.pos.border_top(CollapsedMargin::new(margin_bs.unwrap_or_default())));
                return kept;
            }
        }
        tree.layouts_done.set(tree.layouts_done.get() + 1);
        let added = env.ctx.added();
        let result = crate::host::layout_foreign_in_flow(tree, id, space, env);
        let free = empty && env.ctx.added() == added;
        node.float_free.set(env.ctx.added() == added);
        if free {
            node.cache.store(*space, result.clone(), &node.out_of_flow);
            tree.kept_any.set(true);
        }
        node.reusable.set(free);
        return result;
    }
    if !matches!(node.kind, NodeKind::Container) || node.foreign || establishes_bfc(&node.style, space) {
        return layout_block_level(tree, id, space);
    }
    let empty = env.ctx.is_empty();
    if empty && node.reusable.get() {
        if let Some(kept) = node.cache.get(space, &node.out_of_flow) {
            return kept;
        }
    }
    tree.layouts_done.set(tree.layouts_done.get() + 1);
    node.float_free.set(true);
    // Size containment without layout containment still shares the float context.
    let ov = size_contained(tree, id, space, &SizeOverride::NONE).unwrap_or(SizeOverride::NONE);
    let result = layout_container_env(tree, id, space, &ov, Some(env));
    if empty && node.float_free.get() {
        node.cache.store(*space, result.clone(), &node.out_of_flow);
        tree.kept_any.set(true);
        node.reusable.set(true);
    } else {
        node.reusable.set(false);
    }
    result
}

/// Sizes a parent (a flex container, ล2) imposes on a child, border box, in the containing
/// block's writing mode, replacing what the child's own style would give.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub(crate) struct SizeOverride {
    pub inline: Option<Au>,
    pub block: Option<Au>,
    /// The child's own block size comes from its content: its block-size, min-block-size and
    /// max-block-size are ignored (a flex base size from `content`, css-flexbox-1 §9.2.3.E).
    pub own_block_from_content: bool,
}

impl SizeOverride {
    pub const NONE: SizeOverride = SizeOverride { inline: None, block: None, own_block_from_content: false };

    /// (preferred, min, max) in the block axis of a parallel box, with the override applied.
    pub(crate) fn block_constraints(&self, c: (Option<Au>, Au, Au), bp: Au) -> (Option<Au>, Au, Au) {
        match self.block {
            Some(b) => (Some(b.max(bp)), bp, Au::MAX),
            None if self.own_block_from_content => (None, bp, Au::MAX),
            None => c,
        }
    }
}

/// Lay out `id` under `space` with sizes imposed by its parent (`SizeOverride`), or take the
/// result kept for that space and imposed size (`cache.rs`).
pub(crate) fn layout_overridden<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    ov: &SizeOverride,
) -> LayoutResult {
    if *ov == SizeOverride::NONE {
        return layout_block_level(tree, id, space);
    }
    let node = tree.node(id);
    if let Some(kept) = node.cache.get_with(space, ov, &node.out_of_flow) {
        return kept;
    }
    tree.layouts_done.set(tree.layouts_done.get() + 1);
    let result = layout_uncached(tree, id, space, ov);
    node.cache.store_with(*space, *ov, result.clone(), &node.out_of_flow);
    tree.kept_any.set(true);
    result
}

/// Lay out `id` with no cache: its kind's layout, with size containment's two phases and
/// layout containment's missing baselines (contain.rs).
fn layout_uncached<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> LayoutResult {
    // One step down the tree: deep trees go on on a stack of their own (stack.rs).
    crate::stack::deeper(|| layout_uncached_here(tree, id, space, ov))
}

fn layout_uncached_here<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> LayoutResult {
    let mut result = match size_contained(tree, id, space, ov) {
        Some(ov) => dispatch(tree, id, space, &ov),
        None => dispatch(tree, id, space, ov),
    };
    drop_contained_baselines(tree, id, &mut result);
    result
}

/// Layout containment: "the containment box is treated as having no baseline" (css-contain-2
/// §3.3 item 7).
fn drop_contained_baselines<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, result: &mut LayoutResult) {
    let node = tree.node(id);
    if node.foreign || node.style.contain() == crate::style::Contain::NONE || !crate::contain::used(tree, id).layout {
        return;
    }
    if result.fragment.first_baseline.is_some() || result.fragment.last_baseline.is_some() {
        let f = Arc::make_mut(&mut result.fragment);
        f.first_baseline = None;
        f.last_baseline = None;
    }
}

/// The layout of `id`'s kind.
fn dispatch<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> LayoutResult {
    let node = tree.node(id);
    match node.kind {
        _ if node.foreign => crate::host::layout_foreign(tree, id, space, ov),
        NodeKind::Text(_) => layout_text(tree, id, space),
        NodeKind::Run => crate::inline::layout_run_block(tree, id, space, ov.inline, ov.block),
        NodeKind::Replaced(_) => layout_replaced_with(tree, id, space, ov),
        NodeKind::Container => {
            if node.style.display_inner() == DisplayInner::Flex {
                crate::flex::layout_flex(tree, id, space, ov)
            } else if node.style.display_inner() == DisplayInner::Grid {
                crate::grid::layout_grid(tree, id, space, ov)
            } else if node.style.display_inner() == DisplayInner::Table && crate::table::part_of(&node.style) == crate::style::TablePart::None {
                crate::table::layout_table(tree, id, space, ov)
            } else if crate::fragment_break::is_multicol(&node.style, space) {
                crate::fragment_break::layout_multicol(tree, id, space, ov)
            } else if node.style.writing_mode().is_orthogonal_to(space.writing_mode) {
                layout_orthogonal_container_with(tree, id, space, ov)
            } else {
                layout_container_with(tree, id, space, ov)
            }
        }
    }
}

/// Size containment in the box's own block axis (css-contain-2 §3.1): "the used 'width' and
/// 'height' of the containment box are determined as if performing a normal layout of the box,
/// except that it is treated as having no content", then its content is laid out in that size.
/// With `contain-intrinsic-*` the content counts as "one child of the specified explicit
/// intrinsic inner size" (css-sizing-4 §6.2), within the box's min and max sizes. Gives the
/// size to impose, or `None` when the size does not come from the content (a definite block
/// size, an imposed one) or there is no size containment. Its inline axis is sized from its
/// intrinsic sizes (sizing.rs) or its containing block, never from laying the content out.
fn size_contained<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> Option<SizeOverride> {
    let node = tree.node(id);
    if node.foreign || !matches!(node.kind, NodeKind::Container) || node.style.contain() == crate::style::Contain::NONE {
        return None;
    }
    let explicit = crate::contain::explicit_block(tree, id)?;
    let style = &node.style;
    let cb_wm = space.writing_mode;
    let sizing = LogicalSizing::from_style(style, cb_wm);
    let bm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    let empty = || tree.as_if_empty(id, || dispatch(tree, id, space, ov)).fragment.size_in(cb_wm);
    if style.writing_mode().is_orthogonal_to(cb_wm) {
        // Its own block axis is the containing block's inline axis (css-writing-modes-4 §7.3).
        if ov.inline.is_some() || sizing.inline.length_percentage().and_then(|lp| lp.resolve(space.percentage_inline)).is_some() {
            return None;
        }
        let bp = bm.border_padding_inline();
        let edge = |sz: Size| {
            sz.length_percentage()
                .and_then(|lp| lp.resolve(space.percentage_inline))
                .map(|v| crate::sizing::to_border_box(v, bp, style.box_sizing()))
        };
        let lo = edge(sizing.min_inline).unwrap_or(bp).max(bp);
        let hi = edge(sizing.max_inline).unwrap_or(Au::MAX).max(lo);
        let target = empty().inline.max(clamp(explicit + bp, lo, hi));
        return Some(SizeOverride { inline: Some(target), ..*ov });
    }
    let bp = bm.border_padding_block();
    let (preferred, lo, hi) = ov.block_constraints(resolve_block_constraints(style, &sizing, &bm, space), bp);
    if preferred.is_some() {
        return None;
    }
    let target = empty().block.max(clamp(explicit + bp, lo, hi.max(lo)));
    Some(SizeOverride { block: Some(target), own_block_from_content: false, ..*ov })
}

/// The document: the root box laid out in the initial containing block (CSS 2.2 §10.1),
/// whose size is the viewport's and whose writing mode is the root's (css-writing-modes-4
/// §8). The root establishes the first block formatting context and its margins do not
/// collapse (§8.3.1).
#[derive(Clone, PartialEq, Debug)]
pub struct DocumentLayout {
    pub viewport: PhysicalSize,
    pub writing_mode: crate::geom::WritingMode,
    pub root: ChildFragment,
}

impl DocumentLayout {
    /// Every box with its physical rectangles, from the viewport's top-left corner.
    pub fn boxes(&self) -> Vec<crate::fragment::PhysicalBox> {
        crate::fragment::physical_boxes(
            &self.root,
            self.writing_mode,
            PhysicalRect::new(Au::ZERO, Au::ZERO, self.viewport.width, self.viewport.height),
        )
    }
}

pub fn layout_document<S: StyleSource>(tree: &BoxTree<S>, root: NodeId, viewport: PhysicalSize) -> DocumentLayout {
    let wm = tree.style(root).writing_mode();
    let size = LogicalSize::from_physical(viewport, wm);
    let mut space = ConstraintSpace::new(wm, size.inline, Some(size.block), viewport);
    space.establishes_bfc = true;
    tree.set_initial_containing_block(viewport);
    let r = layout_block_level(tree, root, &space);
    let rel = relative_offset(tree.style(root), wm, size.inline, Some(size.block));
    let offset = LogicalVec::new(r.margin.inline_start + rel.inline, r.margin.block_start + rel.block);
    let mut fragment = r.fragment;
    // Absolutely positioned boxes with no positioned ancestor, and fixed boxes: their
    // containing block is the initial containing block (§10.1 rules 2-4; for fixed boxes the
    // viewport, which is the initial containing block's size here).
    let entries = tree.node(root).out_of_flow.borrow().clone();
    if !entries.is_empty() {
        let root_size = fragment.size_in(wm);
        let at = LogicalRect::new(offset, root_size).to_physical(wm, viewport).origin;
        let bp = fragment.border.convert(fragment.writing_mode, wm);
        let pd = fragment.padding.convert(fragment.writing_mode, wm);
        let cb = ContainingBlock {
            wm,
            padding_size: size,
            origin: PhysicalPoint::new(-at.x, -at.y),
            content_start: LogicalVec::new(
                offset.inline + bp.inline_start + pd.inline_start,
                offset.block + bp.block_start + pd.block_start,
            ),
            icb: viewport,
        };
        // The anchors: the root box itself and what is in it (from the initial containing
        // block's origin).
        let root_child = ChildFragment { offset, fragment: fragment.clone(), margin: r.margin, in_flow: true };
        let anchors = || {
            let frame = crate::anchor::Frame { wm, start: LogicalVec::new(Au::ZERO, Au::ZERO), padding: viewport };
            crate::anchor::AnchorMap::build(tree, [&root_child], frame, None)
        };
        let cell = std::cell::OnceCell::new();
        let base: crate::anchor::AnchorBase = (&cell, &anchors, PhysicalPoint::new(Au::ZERO, Au::ZERO));
        let (placed, _) = crate::positioned::place_in_containing_block_with(tree, entries, &cb, true, Some(base));
        Arc::make_mut(&mut fragment).children.extend(placed);
    }
    DocumentLayout { viewport, writing_mode: wm, root: ChildFragment { offset, fragment, margin: r.margin, in_flow: true } }
}

/// Whether the box establishes a new block formatting context (CSS 2.2 §9.4.1; css-display-3
/// §2.2 for flow-root; css-overflow-3 §3 for scroll containers; css-writing-modes-4 §3.2 for
/// a writing mode other than the parent's; css-contain-2 §3.3 and §3.5 for layout and paint
/// containment).
pub fn establishes_bfc<S: StyleSource>(style: &S, space: &ConstraintSpace) -> bool {
    let contain = crate::contain::of(style, false, false);
    space.establishes_bfc
        || contain.layout
        || contain.paint
        || aligns_content(style)
        || style.overflow_x().is_scroll_container()
        || style.overflow_y().is_scroll_container()
        || !matches!(style.display_inner(), DisplayInner::Flow)
        || style.float() != Float::None
        || style.position().is_out_of_flow()
        || style.writing_mode().block_flow != space.writing_mode.block_flow
        || crate::fragment_break::is_multicol(style, space)
}

/// A block container whose `align-content` is not `normal`: "All values other than normal
/// force the block container to establish an independent formatting context" (css-align-3
/// §5.4, block containers). Table cells align by `vertical-align` (table.rs).
fn aligns_content<S: StyleSource>(style: &S) -> bool {
    matches!(style.display_inner(), DisplayInner::Flow | DisplayInner::FlowRoot)
        && style.table_part() == crate::style::TablePart::None
        && style.align_content().position != crate::style::ContentPosition::Normal
}

/// How far `align-content` moves a block container's contents, as a unit, along the block
/// axis within its content box (css-align-3 §5.4: "The entire contents of the block, as a
/// unit"); `free` is the content box's block size less the contents' extent. A distribution
/// takes its fallback (§4.3: `space-between` and `stretch` flex-start, `space-around` and
/// `space-evenly` safe center); `left` and `right` are `start` in the block axis (§5.1). With
/// no overflow position the alignment is safe unless the box scrolls in its block axis, so
/// contents larger than the box stay at its start.
pub(crate) fn block_content_offset<S: StyleSource>(style: &S, free: Au, block_scrolls: bool) -> Au {
    use crate::style::{AlignSafety, ContentPosition as P};
    let a = style.align_content();
    let (pos, safe) = match a.position {
        P::Normal | P::Start | P::FlexStart | P::Left | P::Right | P::SpaceBetween | P::Stretch => return Au::ZERO,
        P::SpaceAround | P::SpaceEvenly => (P::Center, true),
        p => (
            p,
            match a.safety {
                AlignSafety::Safe => true,
                AlignSafety::Unsafe => false,
                AlignSafety::Default => !block_scrolls,
            },
        ),
    };
    if free < Au::ZERO && safe {
        return Au::ZERO;
    }
    match pos {
        P::Center => free / 2,
        _ => free,
    }
}

/// Margins in the inline axis for a box of border-box inline size `used` in normal flow
/// (CSS 2.2 §10.3.3): auto margins take what is left, split evenly when both are auto; when
/// nothing is auto (over-constrained) the inline-end margin gives way (margin-right in ltr,
/// margin-left in rtl: the end of the containing block's direction).
pub fn solve_inline_margins(available: Au, used: Au, start: Option<Au>, end: Option<Au>) -> (Au, Au) {
    let remaining = available - used - start.unwrap_or_default() - end.unwrap_or_default();
    let (start, end) = if remaining < Au::ZERO {
        // "...any 'auto' values for 'margin-left' or 'margin-right' are, for the following
        // rules, treated as zero."
        (Some(start.unwrap_or_default()), Some(end.unwrap_or_default()))
    } else {
        (start, end)
    };
    match (start, end) {
        (None, None) => {
            let s = remaining / 2;
            (s, remaining - s)
        }
        (None, Some(e)) => (available - used - e, e),
        (Some(s), _) => (s, available - used - s),
    }
}

/// The inline size and margins of a non-replaced, non-orthogonal block-level box.
pub(crate) fn resolve_inline_size<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    sizing: &LogicalSizing,
    bm: &BoxModel,
    space: &ConstraintSpace,
) -> (Au, Au, Au) {
    let style = tree.style(id);
    let bp = bm.border_padding_inline();
    let (ms, me) = (bm.margin.inline_start, bm.margin.inline_end);
    let avail = space.available_inline;
    let stretch = (avail - ms.unwrap_or_default() - me.unwrap_or_default()).max(bp);
    let mut content: Option<IntrinsicSizes> = None;
    let mut intr = || *content.get_or_insert_with(|| intrinsic_content_sizes(tree, id).plus(bp));
    let mut ctx = AxisContext {
        percentage_base: space.percentage_inline,
        border_padding: bp,
        box_sizing: style.box_sizing(),
        stretch: Some(stretch),
        intrinsic: &mut intr,
    };
    let tentative = match ctx.preferred(sizing.inline) {
        Some(v) => v,
        None => match space.inline_sizing {
            InlineSizing::Stretch => stretch,
            InlineSizing::ShrinkToFit => (ctx.intrinsic)().shrink_to_fit(stretch),
        },
    };
    let min = ctx.minimum(sizing.min_inline);
    let max = ctx.maximum(sizing.max_inline);
    let used = clamp(tentative, min, max).max(bp);
    let (s, e) = match space.inline_sizing {
        InlineSizing::Stretch => solve_inline_margins(avail, used, ms, me),
        // Floats and positioned boxes: auto margins are zero (§10.3.5, §10.3.7 TODO).
        InlineSizing::ShrinkToFit => (ms.unwrap_or_default(), me.unwrap_or_default()),
    };
    (used, s, e)
}

/// The block size a box would have from its style alone (border box), and its min and max:
/// (preferred, min, max). Preferred is `None` for auto.
pub(crate) fn resolve_block_constraints<S: StyleSource>(
    style: &S,
    sizing: &LogicalSizing,
    bm: &BoxModel,
    space: &ConstraintSpace,
) -> (Option<Au>, Au, Au) {
    let bp = bm.border_padding_block();
    // Margins that would collapse with the parent's count as zero for `stretch` (layout_flow).
    let (adjoin_start, adjoin_end) = space.stretch_margins_adjoin;
    let margins = if adjoin_start { Au::ZERO } else { bm.margin.block_start.unwrap_or_default() }
        + if adjoin_end { Au::ZERO } else { bm.margin.block_end.unwrap_or_default() };
    let mut no_intrinsic = || IntrinsicSizes::ZERO;
    let mut ctx = AxisContext {
        percentage_base: space.percentage_block,
        border_padding: bp,
        box_sizing: style.box_sizing(),
        stretch: space.available_block.map(|b| (b - margins).max(bp)),
        intrinsic: &mut no_intrinsic,
    };
    // In the block axis, min-content, max-content and fit-content are the content size:
    // they behave as auto for a block container (css-sizing-3 §3.1).
    let block_keyword = |s: Size| matches!(s, Size::MinContent | Size::MaxContent | Size::FitContent(_));
    let preferred = if block_keyword(sizing.block) { None } else { ctx.preferred(sizing.block) };
    let min = if block_keyword(sizing.min_block) { bp } else { ctx.minimum(sizing.min_block) };
    let max = if block_keyword(sizing.max_block) { Au::MAX } else { ctx.maximum(sizing.max_block) };
    (preferred, min, max)
}

/// The state of block flow while children are placed (§8.3.1).
struct Flow {
    children: Vec<ChildFragment>,
    /// The block-end edge of the last in-flow child that is not collapsed through.
    cursor: Au,
    /// Margins adjoining at the cursor, not yet resolved.
    pending: CollapsedMargin,
    /// Nothing with content placed yet (and the box's block-start margin still open to
    /// collapse with a child's).
    at_start: bool,
    /// When the box's block-start margin collapses with its first child's: the collapsed
    /// margin, once a child with content is placed.
    start_escape: Option<CollapsedMargin>,
    first_baseline: Option<Au>,
    last_baseline: Option<Au>,
    /// The last margins at the cursor belong to a box with clearance whose margins collapse
    /// through it: "that resulting margin does not collapse with the bottom margin of the
    /// parent block" (§8.3.1).
    clearance_through: bool,
    /// Absolutely positioned and fixed boxes met (positioned.rs).
    found: FoundOutOfFlow,
}

/// Where the box whose children block flow places sits in its block formatting context.
struct FlowCtx<'a> {
    ctx: &'a mut FloatContext,
    /// The line-left edge of the box's content box in the BFC.
    content_ll: Au,
    /// The block-start edge of the box's content box in the BFC, once known: it is not while
    /// the box's block-start margin may still collapse with a later child's (§8.3.1).
    content_top: Option<Au>,
    /// Where the box's border box sits, as its parent told it.
    outer: BlockPos,
}

impl FlowCtx<'_> {
    /// Where a child's border box starts: after the cursor and the margins pending there, or,
    /// while this box's position is open, wherever this box's own margins end up.
    fn child_pos(&self, f: &Flow) -> BlockPos {
        match self.content_top {
            Some(ct) if !f.at_start || !f.collapsing() => BlockPos::Pending { cursor: ct + f.cursor, strut: f.pending },
            // At the start of a box whose position was fixed outside it (clearance): its
            // first child's margins are outside it too, the child sits at its content edge.
            Some(ct) => BlockPos::Fixed(ct),
            None => match self.outer {
                BlockPos::Pending { cursor, strut } => BlockPos::Pending { cursor, strut: strut.adjoin(f.pending) },
                BlockPos::Fixed(t) => BlockPos::Fixed(t),
            },
        }
    }

    /// The box's position is now known: its content box starts at `ct`; the floats waiting for
    /// it are placed there.
    fn resolve(&mut self, ct: Au) {
        self.content_top = Some(ct);
        self.ctx.resolve(ct);
    }
}

impl Flow {
    /// Children's margins still collapse with this box's block-start margin.
    fn collapsing(&self) -> bool {
        self.start_escape.is_none()
    }

    /// The block offset (from the content box) a box would start at whose collapsed start
    /// margin is `start`, before anything moves it: the content edge when its margins
    /// collapse with this box's, otherwise after the cursor and the margins there.
    fn hypothetical(&self, collapse_start: bool, start: CollapsedMargin) -> Au {
        if self.at_start && collapse_start {
            Au::ZERO
        } else {
            self.cursor + self.pending.adjoin(start).resolve()
        }
    }

    fn baselines(&mut self, r: &LayoutResult, wm: WritingMode, block_offset: Au) {
        if !r.fragment.writing_mode.is_orthogonal_to(wm) {
            if self.first_baseline.is_none() {
                self.first_baseline = r.fragment.first_baseline.map(|b| block_offset + b);
            }
            if let Some(b) = r.fragment.last_baseline {
                self.last_baseline = Some(block_offset + b);
            }
        }
    }

    /// Push a child's fragment; returns its index.
    fn push<S: StyleSource>(&mut self, tree: &BoxTree<S>, child: NodeId, cf: ChildFragment) -> usize {
        let i = self.children.len();
        self.children.push(cf);
        if !tree.node(child).out_of_flow.borrow().is_empty() {
            self.found.from_children.push((i, child));
        }
        i
    }
}

/// The floats waiting in `fc` that belong to `id` (its own float children, or ones its
/// children handed up) and have been placed: write their offsets into the fragments.
/// The child fragment that stands for an out-of-flow box the host places
/// (`BoxTree::set_host_places_out_of_flow`): no size, not in flow, at its static position `at`.
pub(crate) fn out_of_flow_placeholder(node: NodeId, wm: WritingMode, at: LogicalVec) -> ChildFragment {
    ChildFragment {
        offset: at,
        fragment: Arc::new(Fragment {
            node,
            writing_mode: wm,
            size: LogicalSize::default(),
            border: LogicalSides::default(),
            padding: LogicalSides::default(),
            children: Vec::new(),
            first_baseline: None,
            last_baseline: None,
        }),
        margin: LogicalSides::default(),
        in_flow: false,
    }
}

fn patch_floats(fc: &mut FlowCtx, id: NodeId, children: &mut [ChildFragment]) {
    if fc.ctx.pending.is_empty() {
        return;
    }
    let mut i = 0;
    while i < fc.ctx.pending.len() {
        let p = &fc.ctx.pending[i];
        if p.owner == id && p.placed.is_some() {
            let p = fc.ctx.pending.remove(i);
            let (inline, block) = p.offset().unwrap();
            set_offset(children, &p.path, LogicalVec::new(inline + p.relative.inline, block + p.relative.block));
        } else {
            i += 1;
        }
    }
}

fn set_offset(children: &mut [ChildFragment], path: &[u32], offset: LogicalVec) {
    let c = &mut children[path[0] as usize];
    if path.len() == 1 {
        c.offset = offset;
    } else {
        set_offset(&mut Arc::make_mut(&mut c.fragment).children, &path[1..], offset);
    }
}

/// Floats a child left waiting (it collapses through, §8.3.1): they are now `id`'s, one
/// level further down.
fn adopt_floats(fc: &mut FlowCtx, id: NodeId, child: NodeId, index: usize) {
    for p in fc.ctx.pending.iter_mut().filter(|p| p.owner == child) {
        p.owner = id;
        p.path.insert(0, index as u32);
    }
}

/// The space the in-flow children of the block container `id` are laid out in, given its
/// content inline size and (when definite) content block size (`layout_flow`, `prepare_flow`).
fn flow_child_space<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    content_inline: Au,
    content_block: Option<Au>,
    parent_space: &ConstraintSpace,
) -> ConstraintSpace {
    let wm = tree.style(id).writing_mode();
    let mut child_space = ConstraintSpace::new(wm, content_inline, content_block, parent_space.initial_containing_block);
    // css-sizing-3 "Stretch-fit Sizing": "For in-flow block-level boxes when resolving the
    // block axis size: if the ancestor element percentages resolve against does not have a
    // block-start 'border' or 'padding' and is not an independent formatting context, treat
    // the element's block-start margin as zero for the purpose of calculating this size. Do
    // the same for the block-end margin, analogously."
    if !establishes_bfc(tree.style(id), parent_space) {
        let pbm = BoxModel::resolve(tree.style(id), wm, parent_space.percentage_inline);
        child_space.stretch_margins_adjoin = (
            (pbm.border.block_start + pbm.padding.block_start).is_zero(),
            (pbm.border.block_end + pbm.padding.block_end).is_zero(),
        );
    }
    child_space
}

/// Lay out the children of `id` in block flow, in their containing block's (this box's)
/// writing mode, given this box's content inline size and (when definite) content block
/// size. `collapse_start`: this box's block-start margin collapses with its first child's,
/// and `own_start` is that margin.
#[allow(clippy::too_many_arguments)]
fn layout_flow<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    content_inline: Au,
    content_block: Option<Au>,
    collapse_start: bool,
    own_start: CollapsedMargin,
    parent_space: &ConstraintSpace,
    fc: &mut FlowCtx,
) -> Flow {
    let wm = tree.style(id).writing_mode();
    let child_space = flow_child_space(tree, id, content_inline, content_block, parent_space);
    // text-box-trim (css-inline-3 §4.2): the box's own, or an ancestor's reaching it. The
    // first formatted line is in the first in-flow block-level child (an inline run is an
    // anonymous block box), the last in the last; `trim.0` is cleared once the first is met.
    let own_trim = tree.style(id).inline_style().text_box_trim;
    let mut trim = (own_trim.start() || parent_space.trim.0, own_trim.end() || parent_space.trim.1);
    let trim_end_at = if trim.1 { last_formatted_child(tree, id, wm) } else { None };
    trim.1 = false;
    let mut f = Flow {
        children: Vec::new(),
        cursor: Au::ZERO,
        pending: if collapse_start { own_start } else { CollapsedMargin::ZERO },
        at_start: true,
        start_escape: if collapse_start { None } else { Some(own_start) },
        first_baseline: None,
        last_baseline: None,
        clearance_through: false,
        found: FoundOutOfFlow::default(),
    };
    // Inline-level children (with the floats and positioned boxes among them) go into an
    // anonymous block box each run of them (§9.2.1.1), laid out in lines (inline.rs).
    let mut inline_run: Vec<NodeId> = Vec::new();
    for child in tree.box_children(id) {
        if crate::inline::is_inline_level(tree, child)
            || (!inline_run.is_empty() && crate::inline::joins_inline_run(tree, child))
        {
            inline_run.push(child);
            continue;
        }
        if !inline_run.is_empty() {
            let end = trim_end_at == Some(inline_run[0]);
            place_inline_run(tree, id, &inline_run, &child_space, collapse_start, (&mut trim.0, end), &mut f, fc);
            inline_run.clear();
        }
        let cstyle = tree.style(child);
        if cstyle.position().is_out_of_flow() && !matches!(tree.kind(child), NodeKind::Text(_)) {
            // Its static position (§10.6.4): "the top margin edge of a hypothetical box that
            // would have been the first box of the element" (§10.3.7: its left margin edge at
            // the containing block's start edge); it takes no space in the flow.
            let block = if f.at_start && collapse_start { Au::ZERO } else { f.cursor + f.pending.resolve() };
            if tree.host_places_out_of_flow() && tree.node(child).foreign {
                f.children.push(out_of_flow_placeholder(child, wm, LogicalVec::new(Au::ZERO, block)));
                continue;
            }
            f.found.own.push((child, LogicalVec::new(Au::ZERO, block)));
            // css-position-3 §4.1: in a block container the static-position rectangle of a
            // block-level box spans its content box in the inline axis, zero-thick at the
            // static position; an inline-level one is aligned at its static position only.
            let block_level = cstyle.display_outer() == crate::style::DisplayOuter::Block;
            tree.node(child).static_inline.set(block_level.then_some(content_inline));
            continue;
        }
        let rel = relative_offset(cstyle, wm, content_inline, content_block);
        if let Some(side) = float_side(cstyle.float(), wm) {
            place_float(tree, id, child, side, &child_space, collapse_start, rel, &mut f, fc);
        } else {
            let cs = trimmed_space(tree, child, &child_space, (std::mem::take(&mut trim.0), trim_end_at == Some(child)));
            if avoids_floats(tree, child, &cs) {
                place_float_avoider(tree, child, &cs, collapse_start, rel, &mut f, fc);
            } else {
                place_in_flow(tree, id, child, &cs, collapse_start, rel, &mut f, fc);
            }
        }
        patch_floats(fc, id, &mut f.children);
    }
    if !inline_run.is_empty() {
        let end = trim_end_at == Some(inline_run[0]);
        place_inline_run(tree, id, &inline_run, &child_space, collapse_start, (&mut trim.0, end), &mut f, fc);
    }
    f
}

/// The child of `id` (an in-flow block-level box, or the first item of a run of inline
/// content) that holds its last formatted line, for `text-box-trim: trim-end`. Linear in the
/// children (and the inline runs' content).
fn last_formatted_child<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, wm: WritingMode) -> Option<NodeId> {
    let mut last = None;
    let mut run: Vec<NodeId> = Vec::new();
    let close = |run: &mut Vec<NodeId>, last: &mut Option<NodeId>| {
        if !run.is_empty() && crate::inline::takes_trim(tree, run, wm) {
            *last = Some(run[0]);
        }
        run.clear();
    };
    for child in tree.box_children(id) {
        if crate::inline::is_inline_level(tree, child) || (!run.is_empty() && crate::inline::joins_inline_run(tree, child)) {
            run.push(child);
            continue;
        }
        close(&mut run, &mut last);
        let s = tree.style(child);
        if s.float() != Float::None || (s.position().is_out_of_flow() && !matches!(tree.kind(child), NodeKind::Text(_))) {
            continue;
        }
        last = Some(child);
    }
    close(&mut run, &mut last);
    last
}

/// `child_space` for an in-flow block-level `child` that holds its parent's first and/or last
/// formatted line (`trim`): the trimming reaches into it when it is a block container whose
/// lines are its own flow ("If there is no such line, or if there is intervening non-zero
/// padding or borders, there is no effect", css-inline-3 §4.2). Margins do not intervene.
fn trimmed_space<S: StyleSource>(tree: &BoxTree<S>, child: NodeId, child_space: &ConstraintSpace, trim: (bool, bool)) -> ConstraintSpace {
    if trim == (false, false) {
        return *child_space;
    }
    let s = tree.style(child);
    let container = match tree.kind(child) {
        NodeKind::Container => matches!(s.display_inner(), DisplayInner::Flow | DisplayInner::FlowRoot),
        NodeKind::Run => true,
        _ => false,
    };
    if !container {
        return *child_space;
    }
    let bm = BoxModel::resolve(s, child_space.writing_mode, child_space.percentage_inline);
    let wm = s.writing_mode();
    // An orthogonal child's lines run the other way: its first line is not at this block-start.
    if wm.is_vertical() != child_space.writing_mode.is_vertical() {
        return *child_space;
    }
    let start = trim.0 && (bm.border.block_start + bm.padding.block_start).is_zero();
    let end = trim.1 && (bm.border.block_end + bm.padding.block_end).is_zero();
    ConstraintSpace { trim: (start, end), ..*child_space }
}

/// A run of inline-level content: an anonymous block box (CSS 2.2 §9.2.1.1) with no margins,
/// laid out in line boxes (inline.rs) beside the floats of the BFC. With no line that is not
/// a phantom (css-inline-3 §2.3: "treated as not existing for any other purpose"), only its
/// floats and positioned boxes are placed, as if they stood in the flow here.
fn place_inline_run<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    items: &[NodeId],
    child_space: &ConstraintSpace,
    collapse_start: bool,
    trim: (&mut bool, bool),
    f: &mut Flow,
    fc: &mut FlowCtx,
) {
    let wm = child_space.writing_mode;
    // text-box-trim: this run (an anonymous block box) holds the first formatted line when
    // nothing in flow came before it and it has a line.
    let trim_start = *trim.0 && crate::inline::takes_trim(tree, items, wm);
    if trim_start {
        *trim.0 = false;
    }
    if !crate::inline::has_line_content(tree, items, wm) {
        for n in crate::inline::out_of_flow_in(tree, items) {
            let cstyle = tree.style(n);
            if cstyle.position().is_out_of_flow() {
                let block = if f.at_start && collapse_start { Au::ZERO } else { f.cursor + f.pending.resolve() };
                if tree.host_places_out_of_flow() && tree.node(n).foreign {
                    f.children.push(out_of_flow_placeholder(n, wm, LogicalVec::new(Au::ZERO, block)));
                    continue;
                }
                f.found.own.push((n, LogicalVec::new(Au::ZERO, block)));
                let block_level = cstyle.display_outer() == crate::style::DisplayOuter::Block;
                tree.node(n).static_inline.set(block_level.then_some(child_space.available_inline));
            } else if let Some(side) = float_side(cstyle.float(), wm) {
                let rel = relative_offset(cstyle, wm, child_space.available_inline, child_space.percentage_block);
                place_float(tree, id, n, side, child_space, collapse_start, rel, f, fc);
                patch_floats(fc, id, &mut f.children);
            }
        }
        return;
    }
    // The lines, split around block-level boxes inside inline boxes (CSS 2.2 §9.2.1.1: "The
    // line boxes before the break and after the break are enclosed in anonymous block boxes,
    // and the block-level box becomes a sibling of those anonymous boxes"): each piece of
    // lines is an anonymous block, each block-level box placed as a child here.
    let mut run = crate::inline::InlineRun::new(tree, id, items, child_space);
    run.set_trim(trim_start, trim.1);
    let hand_on = |r: crate::inline::LinesResult, f: &mut Flow| {
        for (node, cf) in r.children {
            match node {
                Some(n) => {
                    f.push(tree, n, cf);
                }
                None => f.children.push(cf),
            }
        }
        f.found.own.extend(r.out_of_flow);
        f.found.deep.extend(r.deep);
    };
    while !run.done() {
        if run.at_blocks() {
            for (n, around, parent, trim) in run.take_blocks() {
                let r0 = relative_offset(tree.style(n), wm, child_space.available_inline, child_space.percentage_block);
                let rel = LogicalVec::new(r0.inline + around.inline, r0.block + around.block);
                let cs = trimmed_space(tree, n, child_space, trim);
                if avoids_floats(tree, n, &cs) {
                    place_float_avoider(tree, n, &cs, collapse_start, rel, f, fc);
                } else {
                    place_in_flow(tree, id, n, &cs, collapse_start, rel, f, fc);
                }
                patch_floats(fc, id, &mut f.children);
                // Inside a positioned inline box, the boxes it hands up are that box's.
                if let Some(i) = f.children.iter().rposition(|c| c.fragment.node == n) {
                    let c = &f.children[i];
                    let at = LogicalVec::new(c.offset.inline - around.inline, c.offset.block - around.block);
                    let rect = crate::geom::LogicalRect::new(at, c.fragment.size_in(wm));
                    if run.hand_block_out_of_flow(parent, n, rect) {
                        f.found.from_children.retain(|&(_, c)| c != n);
                    }
                }
            }
            continue;
        }
        if !run.lines_have_content() {
            // Phantom lines only (an empty side of a split inline box): as a run with no
            // content, its floats and positioned boxes stand in the flow here.
            let block = if f.at_start && collapse_start { Au::ZERO } else { f.cursor + f.pending.resolve() };
            let (floats, oofs) = run.skip_lines(block);
            f.found.own.extend(oofs);
            for n in floats {
                let cstyle = tree.style(n);
                if let Some(side) = float_side(cstyle.float(), wm) {
                    let rel = relative_offset(cstyle, wm, child_space.available_inline, child_space.percentage_block);
                    place_float(tree, id, n, side, child_space, collapse_start, rel, f, fc);
                    patch_floats(fc, id, &mut f.children);
                }
            }
            let made = run.take_made();
            hand_on(made, f);
            continue;
        }
        // "the first line of an anonymous block box is only affected if it is the first child
        // of its parent element" (css-text-3 §8.1): nothing with content before it.
        let first_formatted = f.at_start && f.first_baseline.is_none();
        // The first line box's margins: the anonymous block has none, so the margins before it
        // are resolved here (or, at the start of a box whose own margin they collapse with, go
        // outside it).
        let (ct, start) = if f.at_start && collapse_start {
            (close_start(f, fc, CollapsedMargin::ZERO), Au::ZERO)
        } else {
            (fc.content_top.expect("a box with content placed knows its position"), f.cursor + f.pending.resolve())
        };
        let mut env = crate::inline::InlineEnv { ctx: &mut *fc.ctx, content_ll: fc.content_ll, content_top: ct };
        let mut r = run.lines(start, first_formatted, &mut env);
        if run.done() {
            run.finish_into(&mut r);
        }
        let (end, first_baseline, last_baseline) = (r.end, r.first_baseline, r.last_baseline);
        hand_on(r, f);
        if f.first_baseline.is_none() {
            f.first_baseline = first_baseline;
        }
        if last_baseline.is_some() {
            f.last_baseline = last_baseline;
        }
        f.cursor = end;
        f.pending = CollapsedMargin::ZERO;
        f.at_start = false;
        f.clearance_through = false;
    }
    let mut rest = run.take_made();
    run.finish_into(&mut rest);
    hand_on(rest, f);
}

/// Boxes that "must not overlap the margin box of any floats in the same block formatting
/// context" (§9.5): block-level replaced elements and boxes that establish a new block
/// formatting context. A text box stands for a line box until ล5, and line boxes are
/// "shortened" beside floats, so it is placed the same way when it has content.
pub(crate) fn avoids_floats<S: StyleSource>(tree: &BoxTree<S>, child: NodeId, space: &ConstraintSpace) -> bool {
    match tree.kind(child) {
        NodeKind::Text(m) => !(m.max_inline.is_zero() && m.block.is_zero()),
        NodeKind::Run => false,
        NodeKind::Replaced(_) => true,
        NodeKind::Container => establishes_bfc(tree.style(child), space),
    }
}

/// A float (§9.5.1): laid out shrink-to-fit (§10.3.5, auto margins 0) and placed in the BFC's
/// float context; it takes no space in the flow.
#[allow(clippy::too_many_arguments)]
fn place_float<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    child: NodeId,
    side: FloatSide,
    child_space: &ConstraintSpace,
    collapse_start: bool,
    rel: LogicalVec,
    f: &mut Flow,
    fc: &mut FlowCtx,
) {
    let wm = child_space.writing_mode;
    // A float is not in flow: its margins never collapse, so stretch keeps them.
    let space = ConstraintSpace {
        inline_sizing: InlineSizing::ShrinkToFit,
        establishes_bfc: true,
        stretch_margins_adjoin: (false, false),
        ..*child_space
    };
    let r = layout_block_level(tree, child, &space);
    let size = r.fragment.size_in(wm);
    let req = FloatRequest {
        side,
        inline_size: size.inline + r.margin.inline_start + r.margin.inline_end,
        block_size: size.block + r.margin.block_start + r.margin.block_end,
        cb_line_left: fc.content_ll,
        cb_inline: child_space.available_inline,
        clear: clear_sides(tree.style(child).clear(), wm),
    };
    let ltr = line_left_is_start(wm);
    let mut cf = ChildFragment { offset: LogicalVec::new(Au::ZERO, Au::ZERO), fragment: r.fragment, margin: r.margin, in_flow: false };
    match fc.content_top {
        Some(ct) => {
            // "When the float occurs between two collapsing margins, the float is positioned as
            // if it had an otherwise empty anonymous block parent taking part in the flow"
            // (§9.5.1 rule 4): below the margins before it (§9.5.2 example 1: "the top of F
            // is at y = M1"); rule 6, "may not be higher than the outer top of any block ...
            // earlier", is the cursor.
            let floor = ct + if f.at_start && collapse_start { Au::ZERO } else { f.cursor + f.pending.resolve() };
            let p = fc.ctx.place(&req, floor);
            let (i, b) = float_offset(p, ct, &req, ltr, r.margin.inline_start, r.margin.block_start);
            cf.offset = LogicalVec::new(i + rel.inline, b + rel.block);
            f.push(tree, child, cf);
        }
        None => {
            // Rule 4's anonymous block collapses with this box's top margin, whose place is not
            // known yet: the float waits.
            let index = f.push(tree, child, cf);
            fc.ctx.queue(PendingFloat {
                owner: id,
                path: vec![index as u32],
                request: req,
                cb_ltr: ltr,
                margin_inline_start: r.margin.inline_start,
                margin_block_start: r.margin.block_start,
                relative: rel,
                placed: None,
            });
        }
    }
}

/// The margins of an in-flow child that collapse at its block-start side, known before it is
/// laid out: its own (a box that avoids floats establishes a formatting context, so none of
/// its children's margins collapse with its own, §8.3.1).
fn own_block_start_margin<S: StyleSource>(tree: &BoxTree<S>, child: NodeId, space: &ConstraintSpace) -> CollapsedMargin {
    match tree.kind(child) {
        NodeKind::Text(_) => CollapsedMargin::ZERO,
        _ => {
            let bm = BoxModel::resolve(tree.style(child), space.writing_mode, space.percentage_inline);
            CollapsedMargin::new(bm.margin.block_start.unwrap_or_default())
        }
    }
}

/// Close this box's block-start margin before `child` (clearance, §8.3.1: "the child has no
/// clearance"; or a box beside floats): its margins so far go outside it and its content box
/// position becomes known.
fn close_start(f: &mut Flow, fc: &mut FlowCtx, with: CollapsedMargin) -> Au {
    let chain = f.pending.adjoin(with);
    if fc.content_top.is_none() {
        let ct = fc.outer.border_top(chain);
        fc.resolve(ct);
    }
    f.start_escape = Some(chain);
    f.pending = CollapsedMargin::ZERO;
    f.at_start = false;
    fc.content_top.unwrap()
}

/// A box that avoids floats (§9.5): placed at its hypothetical position or below, in the
/// first place beside the floats where it fits; with an auto inline size it is made narrower
/// to fit ("They may even make the border box of said element narrower than defined by
/// section 10.3.3").
#[allow(clippy::too_many_arguments)]
fn place_float_avoider<S: StyleSource>(
    tree: &BoxTree<S>,
    child: NodeId,
    child_space: &ConstraintSpace,
    collapse_start: bool,
    rel: LogicalVec,
    f: &mut Flow,
    fc: &mut FlowCtx,
) {
    let wm = child_space.writing_mode;
    let ltr = line_left_is_start(wm);
    let cw = child_space.available_inline;
    let ll = fc.content_ll;
    let m = own_block_start_margin(tree, child, child_space);
    let clear = clear_sides(tree.style(child).clear(), wm);
    let clearing = clear != (false, false);
    // Its margins collapse with the ones before it (it is in the flow); when they also
    // collapse with this box's own, this box's position is settled by them.
    let hyp_offset;
    let ct;
    if f.at_start && collapse_start {
        ct = close_start(f, fc, m);
        hyp_offset = Au::ZERO;
    } else {
        ct = fc.content_top.expect("a box with content placed knows its position");
        hyp_offset = f.cursor + f.pending.adjoin(m).resolve();
    }
    let mut y = ct + hyp_offset;
    if clearing {
        // "Requires that the top border edge of the box be below the bottom outer edge of
        // any left-floating boxes ... earlier" (§9.5.2).
        if let Some(fb) = fc.ctx.clearance_floor(clear) {
            y = y.max(fb);
        }
    }
    let (ms0, me0) = match tree.kind(child) {
        NodeKind::Text(_) => (Au::ZERO, Au::ZERO),
        _ => {
            let bm = BoxModel::resolve(tree.style(child), wm, child_space.percentage_inline);
            (bm.margin.inline_start.unwrap_or_default(), bm.margin.inline_end.unwrap_or_default())
        }
    };
    // The narrowest it can be (css-sizing-3 §2 min-content), in the same axis as its width.
    // Asked only beside floats: its content's intrinsic sizes are a pass over all of it (a
    // grid of thousands of items), and with no float near it, it fits whatever its size.
    let min_content = || match tree.kind(child) {
        NodeKind::Text(m) => m.min_inline,
        // A box with an auto inline size: given one, its own size is what has to fit.
        NodeKind::Container
            if !tree.style(child).writing_mode().is_orthogonal_to(wm)
                && LogicalSizing::from_style(tree.style(child), wm).inline.is_auto_or_none() =>
        {
            let bm = BoxModel::resolve(tree.style(child), wm, child_space.percentage_inline);
            intrinsic_content_sizes(tree, child).min_content + bm.border_padding_inline()
        }
        _ => Au::ZERO,
    };
    let mut min_kept: Option<Au> = None;
    let (r, base) = loop {
        let (lo, hi, _) = fc.ctx.opportunity(y, y, ll, cw);
        // How far the floats reach in from this box's inline-start and inline-end edges.
        let (si, ei) = if ltr { (lo - ll, ll + cw - hi) } else { (ll + cw - hi, lo - ll) };
        // A margin is measured from the containing block's edge; where a float already
        // covers it the border box only has to clear the float.
        let start = if si > Au::ZERO { ms0.max(si) } else { ms0 };
        let end = if ei > Au::ZERO { me0.max(ei) } else { me0 };
        let base = start - ms0;
        let avail_bb = cw - start - end;
        let space = ConstraintSpace { available_inline: avail_bb + ms0 + me0, ..*child_space };
        let r = layout_block_level(tree, child, &space);
        let size = r.fragment.size_in(wm);
        let inline_start = base + r.margin.inline_start;
        let bl = if ltr { ll + inline_start } else { ll + cw - inline_start - size.inline };
        let (l2, r2) = fc.ctx.edges(y, y + size.block.max(Au(1)));
        // Where no float reaches into the containing block over the box's whole block size,
        // it fits whatever its size. Beside floats it needs a place at least as wide as its
        // border box and its min-content size (a line box: "too small to contain any
        // content", §9.5), and floats that do not reach into it lower down.
        let intrudes = l2 > ll || r2 < ll + cw;
        let fits = !intrudes
            || (avail_bb > Au::ZERO
                && size.inline.max(*min_kept.get_or_insert_with(min_content)) <= avail_bb
                && l2 <= bl.max(ll)
                && r2 >= (bl + size.inline).min(ll + cw));
        if fits {
            break (r, base);
        }
        match fc.ctx.next_boundary(y) {
            Some(next) => y = next,
            None => break (r, base),
        }
    };
    let size = r.fragment.size_in(wm);
    let block_offset = y - ct;
    f.cursor = block_offset + size.block;
    f.pending = r.end_margin;
    f.at_start = false;
    f.clearance_through = false;
    f.baselines(&r, wm, block_offset);
    f.push(
        tree,
        child,
        ChildFragment {
            offset: LogicalVec::new(base + r.margin.inline_start + rel.inline, block_offset + rel.block),
            fragment: r.fragment,
            margin: r.margin,
            in_flow: true,
        },
    );
}

/// An in-flow block-level box that does not avoid floats: margins collapse (§8.3.1), and
/// `clear` may give it clearance (§9.5.2).
#[allow(clippy::too_many_arguments)]
fn place_in_flow<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    child: NodeId,
    child_space: &ConstraintSpace,
    collapse_start: bool,
    rel: LogicalVec,
    f: &mut Flow,
    fc: &mut FlowCtx,
) {
    let wm = child_space.writing_mode;
    let clear = clear_sides(tree.style(child).clear(), wm);
    let clearing = clear != (false, false);
    if clearing && fc.content_top.is_none() && fc.ctx.has_unplaced() {
        // Floats wait for this box's position, and the clearance depends on them: the
        // position is settled before the child, without its margins.
        close_start(f, fc, CollapsedMargin::ZERO);
    }
    let floor = if clearing { fc.ctx.clearance_floor(clear) } else { None };
    let snap = floor.map(|_| fc.ctx.snapshot());
    let pos = fc.child_pos(f);
    let mut env = FlowEnv { ctx: &mut *fc.ctx, cb_line_left: fc.content_ll, cb_inline: child_space.available_inline, pos };
    let mut r = layout_in_flow(tree, child, child_space, &mut env);
    // "first determining the hypothetical position of the element's top border edge. This
    // position is where the actual top border edge would have been if the element's 'clear'
    // property had been 'none'. If this hypothetical position ... is not past the relevant
    // floats, then clearance is introduced" (§9.5.2).
    let hypothetical = pos.border_top(r.start_margin);
    let clearance = match floor {
        Some(fb) if hypothetical < fb => Some(fb),
        _ => None,
    };
    let size;
    let block_offset;
    if let Some(fb) = clearance {
        // "the amount of clearance is set to the greater of: the amount necessary to place the
        // border edge of the block even with the bottom outer edge of the lowest float that is
        // to be cleared; the amount necessary to place the top border edge of the block at its
        // hypothetical position": with the hypothetical position above the float, the first.
        // "Clearance inhibits margin collapsing": the margins before it are closed.
        fc.ctx.rollback(snap.unwrap());
        let ct = if fc.content_top.is_none() || (f.at_start && collapse_start) {
            close_start(f, fc, CollapsedMargin::ZERO)
        } else {
            fc.content_top.unwrap()
        };
        let mut env = FlowEnv { ctx: &mut *fc.ctx, cb_line_left: fc.content_ll, cb_inline: child_space.available_inline, pos: BlockPos::Fixed(fb) };
        r = layout_in_flow(tree, child, child_space, &mut env);
        size = r.fragment.size_in(wm);
        block_offset = fb - ct;
        if r.collapses_through {
            // "If the top and bottom margins of an element with clearance are adjoining, its
            // margins collapse with the adjoining margins of following siblings but that
            // resulting margin does not collapse with the bottom margin of the parent block."
            // Its top margin is spent in the clearance; its bottom margin is what follows it.
            let own_end = BoxModel::resolve(tree.style(child), wm, child_space.percentage_inline).margin.block_end;
            f.cursor = block_offset;
            f.pending = CollapsedMargin::new(own_end.unwrap_or_default());
            f.clearance_through = true;
        } else {
            f.cursor = block_offset + size.block;
            f.pending = r.end_margin;
            f.clearance_through = false;
            f.baselines(&r, wm, block_offset);
        }
        f.at_start = false;
    } else {
        size = r.fragment.size_in(wm);
        if r.collapses_through {
            // The top border edge of a box whose margins collapse through it: the parent's,
            // when they collapse with the parent's top margin; otherwise where it would be if
            // it had a bottom border (§8.3.1).
            block_offset = f.hypothetical(collapse_start, r.start_margin);
            f.pending = f.pending.adjoin(r.start_margin).adjoin(r.end_margin);
        } else {
            let chain = f.pending.adjoin(r.start_margin);
            if f.at_start && collapse_start {
                // The first child's top margin collapses with this box's own: it all goes
                // outside this box, and the child sits at the content edge.
                if fc.content_top.is_none() {
                    let ct = fc.outer.border_top(chain);
                    fc.resolve(ct);
                }
                f.start_escape = Some(chain);
                block_offset = f.cursor;
            } else {
                block_offset = f.cursor + chain.resolve();
            }
            f.cursor = block_offset + size.block;
            f.pending = r.end_margin;
            f.at_start = false;
            f.clearance_through = false;
            f.baselines(&r, wm, block_offset);
        }
    }
    let index = f.push(
        tree,
        child,
        ChildFragment {
            offset: LogicalVec::new(r.margin.inline_start + rel.inline, block_offset + rel.block),
            fragment: r.fragment,
            margin: r.margin,
            in_flow: true,
        },
    );
    if r.collapses_through && !fc.ctx.pending.is_empty() {
        adopt_floats(fc, id, child, index);
        // When this box's position is known, the child's position is too: the floats it left
        // waiting go at its top border edge (§9.5.1 rule 4's anonymous block).
        if let Some(ct) = fc.content_top {
            fc.ctx.resolve(ct + block_offset);
        }
    }
}

/// A block container (or a box laid out as one) whose writing mode is parallel to its
/// containing block's.
pub(crate) fn layout_container_with<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    ov: &SizeOverride,
) -> LayoutResult {
    layout_container_env(tree, id, space, ov, None)
}

/// `layout_container_with` for a box in its parent's block flow (`env`: where it sits in the
/// parent's BFC), or for a box laid out on its own (`None`).
/// What a block container's layout under `space` knows before its content (§10.3.3, §10.4,
/// §10.6.3, §10.7; css-sizing-4 §5.1): `layout_container_env` goes on from it, and
/// `prepare_flow` makes its children's space from it without laying anything out.
struct Before {
    bm: BoxModel,
    sizing: LogicalSizing,
    /// The border box's inline size and the inline margins.
    inline_bb: Au,
    ms: Au,
    me: Au,
    content_inline: Au,
    /// The block size, its minimum and maximum, border box.
    preferred: Option<Au>,
    min_b: Au,
    max_b: Au,
    /// The block size the aspect ratio gives, border box.
    ratio_block: Option<Au>,
    /// The block size when known before the content, border box.
    definite_block: Option<Au>,
    bp_block: Au,
}

fn before_content<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> Before {
    let style = tree.style(id);
    let cb_wm = space.writing_mode;
    let bm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    let sizing = LogicalSizing::from_style(style, cb_wm);
    let bp_block = bm.border_padding_block();

    // Inline axis (§10.3.3, §10.4).
    let (inline_bb, ms, me) = resolve_inline_size(tree, id, &sizing, &bm, space);
    let inline_bb = ov.inline.map_or(inline_bb, |v| v.max(bm.border_padding_inline()));
    let content_inline = inline_bb - bm.border_padding_inline();

    // Block axis (§10.6.3, §10.7), before the content is known.
    let (preferred, min_b, max_b) = resolve_block_constraints(style, &sizing, &bm, space);
    let (preferred, min_b, max_b) = ov.block_constraints((preferred, min_b, max_b), bp_block);
    // aspect-ratio (css-sizing-4 §5.1): with an auto block size, the ratio gives it from the
    // inline size, in the box that `box-sizing` names.
    let ratio = used_aspect_ratio(style.aspect_ratio(), None);
    let ratio_block = match (preferred, ratio) {
        (None, Some(r)) => Some(match style.box_sizing() {
            crate::style::BoxSizing::ContentBox => ratio_block_from_inline(content_inline, r, cb_wm) + bp_block,
            crate::style::BoxSizing::BorderBox => ratio_block_from_inline(inline_bb, r, cb_wm).max(bp_block),
        }),
        _ => None,
    };
    let definite_block = preferred.or(ratio_block).map(|b| clamp(b, min_b, max_b).max(bp_block));
    Before { bm, sizing, inline_bb, ms, me, content_inline, preferred, min_b, max_b, ratio_block, definite_block, bp_block }
}

/// Tell the host, at once, the layouts of its in-flow boxes in the block formatting context
/// `root` establishes (`LayoutHost::prepare`), found by walking down through the block
/// containers that share it, each child space made as `layout_flow` makes it (the host's
/// boxes there are laid out through `layout_foreign_in_flow` with that space). Their layouts
/// depend on one another only through the floats in the context (CSS 2.2 §9.5: lines and
/// their boxes beside floats): a float anywhere in it, or `text-box-trim` (whose space
/// depends on what came before), and nothing is told. Neither are the boxes kept already,
/// those in a block container whose kept layout will be taken whole, nor those of a nested
/// formatting context (its own layout tells them). Nothing is walked when the host does not
/// prepare, or there is no host. Linear in the boxes of the context, and no deeper on the
/// stack than one call.
fn prepare_flow<S: StyleSource>(tree: &BoxTree<S>, root: NodeId, root_child_space: ConstraintSpace) {
    let Some(from) = crate::host::prepare_from(tree) else { return };
    let mut requests: Vec<(NodeId, ConstraintSpace)> = Vec::new();
    let mut stack: Vec<(NodeId, ConstraintSpace)> = vec![(root, root_child_space)];
    while let Some((id, space)) = stack.pop() {
        let trim = tree.style(id).inline_style().text_box_trim;
        if trim.start() || trim.end() || space.trim != (false, false) {
            return;
        }
        let mut in_run = false;
        for child in tree.box_children(id) {
            let node = tree.node(child);
            let style = &node.style;
            if style.float() != Float::None {
                return;
            }
            // Inline content, laid out in lines (`layout_flow`'s runs): a float in an inline
            // box is in this context too.
            if crate::inline::is_inline_level(tree, child) || (in_run && crate::inline::joins_inline_run(tree, child)) {
                in_run = true;
                if matches!(node.kind, NodeKind::Container) && !node.foreign && !inline_box_float_free(tree, child) {
                    return;
                }
                continue;
            }
            in_run = false;
            if style.position().is_out_of_flow() {
                continue;
            }
            match node.kind {
                NodeKind::Container if establishes_bfc(style, &space) => {}
                NodeKind::Container if node.foreign => {
                    if !(node.reusable.get() && node.cache.has(&space, &SizeOverride::NONE)) {
                        requests.push((child, space));
                    }
                }
                NodeKind::Container if style.display_inner() == DisplayInner::Flow => {
                    if node.reusable.get() && node.cache.has(&space, &SizeOverride::NONE) {
                        continue;
                    }
                    // As `layout_in_flow` lays it out: with the sizes its size containment gives.
                    let ov = size_contained(tree, child, &space, &SizeOverride::NONE).unwrap_or(SizeOverride::NONE);
                    let b = before_content(tree, child, &space, &ov);
                    let content_block = b.definite_block.map(|v| v - b.bp_block);
                    stack.push((child, flow_child_space(tree, child, b.content_inline, content_block, &space)));
                }
                _ => {}
            }
        }
    }
    if requests.len() >= from {
        crate::host::prepare_foreign_spaces(tree, &requests);
    }
}

/// No float in the inline box `id`, its inline boxes or the inline content of a block box in
/// them (CSS 2.2 §9.2.1.1); a formatting context root inside keeps its floats.
fn inline_box_float_free<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    let mut stack = vec![id];
    while let Some(n) = stack.pop() {
        for c in tree.box_children(n) {
            let node = tree.node(c);
            if node.style.float() != Float::None {
                return false;
            }
            // Conservative: a formatting context root inside is walked too.
            if matches!(node.kind, NodeKind::Container) && !node.foreign {
                stack.push(c);
            }
        }
    }
    true
}

fn layout_container_env<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    ov: &SizeOverride,
    env: Option<&mut FlowEnv>,
) -> LayoutResult {
    let style = tree.style(id);
    let cb_wm = space.writing_mode;
    let own_wm = style.writing_mode();
    let bfc = establishes_bfc(style, space);
    let Before { bm, sizing, inline_bb, ms, me, content_inline, preferred, min_b, max_b, ratio_block, definite_block, bp_block } =
        before_content(tree, id, space, ov);
    if bfc {
        // The host's boxes in this formatting context, all at once when nothing in it can
        // move them sideways.
        prepare_flow(tree, id, flow_child_space(tree, id, content_inline, definite_block.map(|b| b - bp_block), space));
    }

    let margin_bs = bm.margin.block_start.unwrap_or_default();
    let margin_be = bm.margin.block_end.unwrap_or_default();
    let own_start = CollapsedMargin::new(margin_bs);
    let own_end = CollapsedMargin::new(margin_be);
    let collapse_start = !bfc && bm.border.block_start.is_zero() && bm.padding.block_start.is_zero();

    // Where the box sits in its block formatting context (float.rs). A formatting context
    // root starts its own float context, with its content box at the origin; so does a box
    // laid out on its own.
    let bp_start = bm.border_padding();
    let mut own_ctx = FloatContext::new();
    let mut fc = match env {
        Some(env) if !bfc => {
            let ltr = line_left_is_start(cb_wm);
            let border_ll = env.cb_line_left + if ltr { ms } else { env.cb_inline - ms - inline_bb };
            let content_ll = border_ll + if ltr { bp_start.inline_start } else { bp_start.inline_end };
            let content_top = match env.pos {
                BlockPos::Fixed(t) => Some(t + bp_start.block_start),
                BlockPos::Pending { .. } if !collapse_start => Some(env.pos.border_top(own_start) + bp_start.block_start),
                BlockPos::Pending { .. } => None,
            };
            if let Some(ct) = content_top {
                // Floats waiting for an ancestor's position go at this box's top border edge.
                env.ctx.resolve(ct - bp_start.block_start);
            }
            FlowCtx { ctx: &mut *env.ctx, content_ll, content_top, outer: env.pos }
        }
        _ => FlowCtx { ctx: &mut own_ctx, content_ll: Au::ZERO, content_top: Some(Au::ZERO), outer: BlockPos::Fixed(Au::ZERO) },
    };
    let added_before = fc.ctx.added();

    let mut f = layout_flow(
        tree,
        id,
        content_inline,
        definite_block.map(|b| b - bp_block),
        collapse_start,
        own_start,
        space,
        &mut fc,
    );

    // The block size, now that the content is known (§10.6.3): the content's extent, which
    // includes the last child's bottom margin unless that margin collapses with this box's.
    let end_may_collapse = !bfc
        && preferred.is_none()
        && ratio_block.is_none()
        && bm.border.block_end.is_zero()
        && bm.padding.block_end.is_zero();
    let auto_collapsed = f.cursor + bp_block;
    // The bottom margins collapse only when the height is the content's: a min-height or
    // max-height that changes it keeps them apart (as browsers do).
    let collapse_end = end_may_collapse && clamp(auto_collapsed, min_b, max_b).max(bp_block) == auto_collapsed;
    let collapse_end = collapse_end && !f.clearance_through;
    let mut content_block = if collapse_end || (f.at_start && collapse_start) { f.cursor } else { f.cursor + f.pending.resolve() };
    if bfc {
        // §10.6.7: "if the element has any floating descendants whose bottom margin edge is
        // below the element's bottom content edge, then the height is increased to include
        // those edges. Only floats that participate in this block formatting context are
        // taken into account".
        if let Some(b) = fc.ctx.max_bottom() {
            content_block = content_block.max(b);
        }
    }
    let mut block_bb = match definite_block {
        Some(b) => b,
        None => clamp(content_block + bp_block, min_b, max_b).max(bp_block),
    };
    // A ratio-derived size is a minimum when min-block-size is auto and the box is not a
    // scroll container: content taller than it makes the box taller (css-sizing-4 §5.1,
    // "automatic content-based minimum").
    if ratio_block.is_some()
        && matches!(sizing.min_block, Size::Auto)
        && !(style.overflow_x().is_scroll_container() || style.overflow_y().is_scroll_container())
    {
        block_bb = block_bb.max(clamp(content_block + bp_block, min_b, max_b));
    }
    // align-content on a block container (css-align-3 §5.4): every child, float, line and
    // static position moves by the same amount.
    if aligns_content(style) {
        let block_scrolls = if own_wm.is_horizontal() { style.overflow_y() } else { style.overflow_x() }.is_scroll_container();
        let shift = block_content_offset(style, block_bb - bp_block - content_block, block_scrolls);
        if shift != Au::ZERO {
            f.shift_block(shift);
        }
    }

    // Margins this box gives its parent.
    // §8.3.1: a box with no formatting context of its own, zero min-height, zero or auto
    // height and no in-flow content has adjoining top and bottom margins.
    let collapses_through = !bfc
        && f.at_start
        && collapse_start
        && bm.border.block_end.is_zero()
        && bm.padding.block_end.is_zero()
        && ratio_block.is_none()
        && matches!(preferred, None | Some(Au(0)))
        && block_bb == Au::ZERO
        && min_b.is_zero();
    let (start_margin, end_margin) = if collapses_through {
        (f.pending.adjoin(own_end), CollapsedMargin::ZERO)
    } else {
        let start = if !collapse_start {
            own_start
        } else if f.at_start {
            // No child with content: every child's margin went into this box's top margin.
            f.pending_at_start(own_start)
        } else {
            f.start_escape.unwrap_or(own_start)
        };
        let end = if collapse_end && !f.at_start { f.pending.adjoin(own_end) } else { own_end };
        (start, end)
    };

    // Floats still waiting for this box's position: when its margins do not collapse
    // through it, its parent will put its border box at the outer position with its start
    // margin, so it is known now; a box they collapse through leaves them to its parent.
    if fc.content_top.is_none() && !collapses_through {
        let ct = fc.outer.border_top(start_margin);
        fc.resolve(ct);
    }
    patch_floats(&mut fc, id, &mut f.children);
    if !bfc {
        node_float_free(tree, id, fc.ctx.added() == added_before);
    }

    let border_own = bm.border.convert(cb_wm, own_wm);
    let padding_own = bm.padding.convert(cb_wm, own_wm);
    let size_own = LogicalSize::new(inline_bb, block_bb);
    finish_box(tree, id, own_wm, size_own, border_own, padding_own, &mut f.children, f.found, space.initial_containing_block);
    let fragment = Fragment {
        node: id,
        writing_mode: own_wm,
        size: size_own,
        border: border_own,
        padding: padding_own,
        children: f.children,
        first_baseline: f.first_baseline.map(|b| b + bm.border_padding().convert(cb_wm, own_wm).block_start),
        last_baseline: f.last_baseline.map(|b| b + bm.border_padding().convert(cb_wm, own_wm).block_start),
    };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin: LogicalSides::new(ms, me, margin_bs, margin_be),
        start_margin,
        end_margin,
        collapses_through,
    }
}

/// Record whether the box's last layout put floats into the float context it shares with its
/// parent (`layout_in_flow` and `layout_block_level` read it).
fn node_float_free<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, free: bool) {
    tree.node(id).float_free.set(free);
}

impl Flow {
    /// Move everything placed so far by `by` along the block axis.
    fn shift_block(&mut self, by: Au) {
        for c in &mut self.children {
            c.offset.block += by;
        }
        for (_, v) in &mut self.found.own {
            v.block += by;
        }
        for (r, _, _) in &mut self.found.deep {
            r.start.block += by;
        }
        self.first_baseline = self.first_baseline.map(|b| b + by);
        self.last_baseline = self.last_baseline.map(|b| b + by);
    }

    /// The box's start margin when no child had content: its own margin collapsed with every
    /// child's (they were all adjoining it), which is what `pending` holds when it started
    /// from `own_start`.
    fn pending_at_start(&self, own_start: CollapsedMargin) -> CollapsedMargin {
        self.pending.adjoin(own_start)
    }
}

/// A block container whose writing mode is orthogonal to its containing block's
/// (css-writing-modes-4 §7.3): its inline axis is the containing block's block axis. It
/// establishes a new formatting context (§3.2), so its margins never collapse with its
/// children's.
///
/// TODO(orthogonal flows): §7.3's full rules for the available space (the nearest
/// scrollport), percentages in both axes, and its intrinsic contribution (`sizing.rs`).
fn layout_orthogonal_container_with<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    ov: &SizeOverride,
) -> LayoutResult {
    let style = tree.style(id);
    let cb_wm = space.writing_mode;
    let own_wm = style.writing_mode();
    let bm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    let sizing = LogicalSizing::from_style(style, cb_wm);
    let bp_i = bm.border_padding_inline();
    let bp_b = bm.border_padding_block();
    let margin_bs = bm.margin.block_start.unwrap_or_default();
    let margin_be = bm.margin.block_end.unwrap_or_default();

    // Its own inline size runs along the containing block's block axis: fit-content in the
    // containing block's block size when definite, else in the initial containing block's.
    let avail_own = space.available_block.unwrap_or(space.icb_block_extent());
    let stretch_own = (avail_own - margin_bs - margin_be).max(bp_b);
    let mut content: Option<IntrinsicSizes> = None;
    let mut intr = || *content.get_or_insert_with(|| intrinsic_content_sizes(tree, id).plus(bp_b));
    let mut ctx = AxisContext {
        percentage_base: space.percentage_block,
        border_padding: bp_b,
        box_sizing: style.box_sizing(),
        stretch: Some(stretch_own),
        intrinsic: &mut intr,
    };
    let tentative = ctx.preferred(sizing.block).unwrap_or_else(|| (ctx.intrinsic)().shrink_to_fit(stretch_own));
    let own_inline_bb = clamp(tentative, ctx.minimum(sizing.min_block), ctx.maximum(sizing.max_block)).max(bp_b);
    let own_inline_bb = ov.block.map_or(own_inline_bb, |v| v.max(bp_b));

    // Its own block size runs along the containing block's inline axis.
    let mut none = || IntrinsicSizes::ZERO;
    let stretch_cb = (space.available_inline
        - bm.margin.inline_start.unwrap_or_default()
        - bm.margin.inline_end.unwrap_or_default())
    .max(bp_i);
    let mut ctx_i = AxisContext {
        percentage_base: space.percentage_inline,
        border_padding: bp_i,
        box_sizing: style.box_sizing(),
        stretch: Some(stretch_cb),
        intrinsic: &mut none,
    };
    let keyword = matches!(sizing.inline, Size::MinContent | Size::MaxContent | Size::FitContent(_));
    let preferred = if keyword { None } else { ctx_i.preferred(sizing.inline) };
    let (min_i, max_i) = (ctx_i.minimum(sizing.min_inline), ctx_i.maximum(sizing.max_inline));
    // Its own block size is the containing block's inline size here.
    let (preferred, min_i, max_i) = SizeOverride { block: ov.inline, ..*ov }.block_constraints((preferred, min_i, max_i), bp_i);
    // aspect-ratio (css-sizing-4 §5.1): an auto size here comes from its own inline size
    // through the ratio, in the box `box-sizing` names.
    let preferred = preferred.or_else(|| {
        if keyword {
            return None;
        }
        let r = used_aspect_ratio(style.aspect_ratio(), None)?;
        Some(match style.box_sizing() {
            crate::style::BoxSizing::ContentBox => crate::sizing::ratio_inline_from_block(own_inline_bb - bp_b, r, cb_wm) + bp_i,
            crate::style::BoxSizing::BorderBox => crate::sizing::ratio_inline_from_block(own_inline_bb, r, cb_wm).max(bp_i),
        })
    });
    let definite = preferred.map(|v| clamp(v, min_i, max_i).max(bp_i));

    // It establishes a formatting context: its own float context.
    let mut own_ctx = FloatContext::new();
    let mut fc = FlowCtx { ctx: &mut own_ctx, content_ll: Au::ZERO, content_top: Some(Au::ZERO), outer: BlockPos::Fixed(Au::ZERO) };
    let mut f = layout_flow(tree, id, own_inline_bb - bp_b, definite.map(|v| v - bp_i), false, CollapsedMargin::ZERO, space, &mut fc);
    patch_floats(&mut fc, id, &mut f.children);
    // §10.6.7: its auto block size includes its floats.
    let content_block = (f.cursor + f.pending.resolve()).max(fc.ctx.max_bottom().unwrap_or(Au::ZERO));
    let cb_inline_bb = definite.unwrap_or_else(|| clamp(content_block + bp_i, min_i, max_i).max(bp_i));
    if aligns_content(style) {
        let block_scrolls = if own_wm.is_horizontal() { style.overflow_y() } else { style.overflow_x() }.is_scroll_container();
        let shift = block_content_offset(style, cb_inline_bb - bp_i - content_block, block_scrolls);
        if shift != Au::ZERO {
            f.shift_block(shift);
        }
    }
    let (ms, me) = match space.inline_sizing {
        InlineSizing::Stretch => solve_inline_margins(space.available_inline, cb_inline_bb, bm.margin.inline_start, bm.margin.inline_end),
        InlineSizing::ShrinkToFit => (bm.margin.inline_start.unwrap_or_default(), bm.margin.inline_end.unwrap_or_default()),
    };
    let bp_own = bm.border_padding().convert(cb_wm, own_wm);
    let size_own = LogicalSize::new(own_inline_bb, cb_inline_bb);
    let (border_own, padding_own) = (bm.border.convert(cb_wm, own_wm), bm.padding.convert(cb_wm, own_wm));
    finish_box(tree, id, own_wm, size_own, border_own, padding_own, &mut f.children, f.found, space.initial_containing_block);
    let fragment = Fragment {
        node: id,
        writing_mode: own_wm,
        size: size_own,
        border: border_own,
        padding: padding_own,
        children: f.children,
        first_baseline: f.first_baseline.map(|b| b + bp_own.block_start),
        last_baseline: f.last_baseline.map(|b| b + bp_own.block_start),
    };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin: LogicalSides::new(ms, me, margin_bs, margin_be),
        start_margin: CollapsedMargin::new(margin_bs),
        end_margin: CollapsedMargin::new(margin_be),
        collapses_through: false,
    }
}

/// A block-level replaced element (CSS 2.2 §10.3.4, §10.6.2): its size from its natural size,
/// ratio and style; margins as for a non-replaced box of that width. It never collapses
/// through.
fn layout_replaced_with<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    ov: &SizeOverride,
) -> LayoutResult {
    let node = tree.node(id);
    let style = &node.style;
    let NodeKind::Replaced(natural) = tree.kind(id) else { unreachable!() };
    let cb_wm = space.writing_mode;
    let own_wm = style.writing_mode();
    let bm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    let fallback = space.available_inline - bm.margin.inline_start.unwrap_or_default() - bm.margin.inline_end.unwrap_or_default();
    let mut c = replaced_constraints(style, cb_wm, space.percentage_inline, space.percentage_block, &bm, Some(fallback));
    // Imposed sizes (border box, logical) become content-box physical ones.
    let bp_phys = bm.border_padding().to_physical(cb_wm);
    let (bp_w, bp_h) = (bp_phys.left + bp_phys.right, bp_phys.top + bp_phys.bottom);
    let (ov_w, ov_h) = if cb_wm.is_vertical() { (ov.block, ov.inline) } else { (ov.inline, ov.block) };
    let own_block_is_width = style.writing_mode().is_vertical();
    if ov.own_block_from_content {
        if own_block_is_width {
            (c.width, c.min_width, c.max_width) = (None, Au::ZERO, Au::MAX);
        } else {
            (c.height, c.min_height, c.max_height) = (None, Au::ZERO, Au::MAX);
        }
    }
    if let Some(w) = ov_w {
        (c.width, c.min_width, c.max_width) = (Some((w - bp_w).non_negative()), Au::ZERO, Au::MAX);
    }
    if let Some(h) = ov_h {
        (c.height, c.min_height, c.max_height) = (Some((h - bp_h).non_negative()), Au::ZERO, Au::MAX);
    }
    let ratio = used_aspect_ratio(style.aspect_ratio(), natural.effective_ratio());
    let (w, h) = replaced_used_size(&natural, ratio, &c);
    let content = LogicalSize::from_physical(PhysicalSize::new(w, h), cb_wm);
    let inline_bb = content.inline + bm.border_padding_inline();
    let block_bb = content.block + bm.border_padding_block();
    let (ms, me) = match space.inline_sizing {
        InlineSizing::Stretch => solve_inline_margins(space.available_inline, inline_bb, bm.margin.inline_start, bm.margin.inline_end),
        InlineSizing::ShrinkToFit => (bm.margin.inline_start.unwrap_or_default(), bm.margin.inline_end.unwrap_or_default()),
    };
    let margin_bs = bm.margin.block_start.unwrap_or_default();
    let margin_be = bm.margin.block_end.unwrap_or_default();
    let fragment = Fragment {
        node: id,
        writing_mode: own_wm,
        size: LogicalSize::new(inline_bb, block_bb).convert(cb_wm, own_wm),
        border: bm.border.convert(cb_wm, own_wm),
        padding: bm.padding.convert(cb_wm, own_wm),
        children: Vec::new(),
        first_baseline: None,
        last_baseline: None,
    };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin: LogicalSides::new(ms, me, margin_bs, margin_be),
        start_margin: CollapsedMargin::new(margin_bs),
        end_margin: CollapsedMargin::new(margin_be),
        collapses_through: false,
    }
}

/// A text box, until inline layout (ล5) is written: one line box, as wide as its text up to
/// the available inline size, as tall as its measured line, in its containing block's
/// writing mode. A line box with no text is zero-height and margins collapse through it
/// (§8.3.1 with §9.4.2).
fn layout_text<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace) -> LayoutResult {
    let NodeKind::Text(m) = tree.kind(id) else { unreachable!() };
    // Never narrower than its widest unbreakable piece: what does not fit overflows
    // (css-sizing-3 §2 min-content; css-overflow-3), as browsers draw it.
    let inline = m.max_inline.min(space.available_inline).max(m.min_inline).non_negative();
    let empty = m.max_inline.is_zero() && m.block.is_zero();
    let fragment = Fragment {
        node: id,
        writing_mode: space.writing_mode,
        size: LogicalSize::new(inline, m.block),
        border: LogicalSides::all(Au::ZERO),
        padding: LogicalSides::all(Au::ZERO),
        children: Vec::new(),
        first_baseline: Some(m.baseline),
        last_baseline: Some(m.baseline),
    };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin: LogicalSides::all(Au::ZERO),
        start_margin: CollapsedMargin::ZERO,
        end_margin: CollapsedMargin::ZERO,
        collapses_through: empty,
    }
}

#[cfg(test)]
mod tests {
    use crate::geom::{Au, PhysicalSize};
    use crate::style::{DisplayInner, Float, Size, Style};
    use crate::tree::BoxTree;

    /// A grid (a box that avoids floats) in a block, after a float or not: whether placing it
    /// asked for its min-content size.
    fn asked_min_content(float_before: bool) -> bool {
        let mut tree: BoxTree<Style> = BoxTree::new();
        let root = tree.add_container(Style::default());
        if float_before {
            let f = tree.add_container(Style { float: Float::Left, width: Size::px(50), height: Size::px(20), ..Style::default() });
            tree.append_child(root, f);
        }
        let grid = tree.add_container(Style { display_inner: DisplayInner::Grid, ..Style::default() });
        tree.append_child(root, grid);
        let item = tree.add_container(Style { height: Size::px(10), ..Style::default() });
        tree.append_child(grid, item);
        let doc = super::layout_document(&tree, root, PhysicalSize::from_px(400, 600));
        assert!(doc.root.fragment.size.block > Au::ZERO);
        tree.node(grid).cache.intrinsic().is_some()
    }

    #[test]
    fn a_float_avoider_is_measured_only_beside_floats() {
        // Its min-content size is a pass over its whole content (a grid of thousands of
        // items): with no float near it, it fits whatever its size.
        assert!(!asked_min_content(false));
        assert!(asked_min_content(true));
    }
}
