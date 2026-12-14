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
//! Not written yet (each a later step of docs/layout-plan.md), with the hook where it goes:
//! - floats and clearance (ล4): floats are laid out shrink-to-fit and placed at their static
//!   position without taking space; `clear` is ignored (`place_out_of_flow`);
//! - positioned boxes (ล4): absolute and fixed boxes likewise, at their static position;
//!   relative offsets are not applied;
//! - inline layout (ล5): a text box is one line box of its measured size; an inline-level
//!   box is laid out as a block-level one;
//! - flex, grid and table (ล2, ล3, ล6): laid out as flow roots.
//!
//! Recursion: laying out a box lays out its children by calling back here, so the stack
//! used grows with the nesting depth: 1,000 levels need more than 2 MB and less than 4 MB in
//! a debug build, more than 1 MB in a release build (measured 2026-12-14). Run layout on a
//! thread with a stack sized for the deepest tree expected (the 1,000-level test gives
//! 64 MB). TODO: an explicit stack instead of recursion. Work grows linearly with the number
//! of boxes.

use std::sync::Arc;

use crate::constraint::{ConstraintSpace, InlineSizing};
use crate::fragment::{ChildFragment, Fragment};
use crate::geom::{Au, LogicalSides, LogicalSize, LogicalVec, PhysicalRect, PhysicalSize};
use crate::sizing::{
    clamp, intrinsic_content_sizes, ratio_block_from_inline, replaced_constraints, replaced_used_size,
    used_aspect_ratio, AxisContext, BoxModel, IntrinsicSizes, LogicalSizing,
};
use crate::style::{DisplayInner, Float, PhaiStyle, Size};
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
pub fn layout_block_level<S: PhaiStyle>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace) -> LayoutResult {
    let node = tree.node(id);
    if let Some(kept) = node.cache.get(space) {
        return kept;
    }
    tree.layouts_done.set(tree.layouts_done.get() + 1);
    let result = match node.kind {
        NodeKind::Text(_) => layout_text(tree, id, space),
        NodeKind::Replaced(_) => layout_replaced(tree, id, space),
        NodeKind::Container => {
            if node.style.writing_mode().is_orthogonal_to(space.writing_mode) {
                layout_orthogonal_container(tree, id, space)
            } else {
                layout_container(tree, id, space)
            }
        }
    };
    node.cache.store(*space, result.clone());
    result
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

pub fn layout_document<S: PhaiStyle>(tree: &BoxTree<S>, root: NodeId, viewport: PhysicalSize) -> DocumentLayout {
    let wm = tree.style(root).writing_mode();
    let size = LogicalSize::from_physical(viewport, wm);
    let mut space = ConstraintSpace::new(wm, size.inline, Some(size.block), viewport);
    space.establishes_bfc = true;
    let r = layout_block_level(tree, root, &space);
    DocumentLayout {
        viewport,
        writing_mode: wm,
        root: ChildFragment {
            offset: LogicalVec::new(r.margin.inline_start, r.margin.block_start),
            fragment: r.fragment,
            margin: r.margin,
            in_flow: true,
        },
    }
}

/// Whether the box establishes a new block formatting context (CSS 2.2 §9.4.1; css-display-3
/// §2.2 for flow-root; css-overflow-3 §3 for scroll containers; css-writing-modes-4 §3.2 for
/// a writing mode other than the parent's).
pub fn establishes_bfc<S: PhaiStyle>(style: &S, space: &ConstraintSpace) -> bool {
    space.establishes_bfc
        || style.overflow_x().is_scroll_container()
        || style.overflow_y().is_scroll_container()
        || !matches!(style.display_inner(), DisplayInner::Flow)
        || style.float() != Float::None
        || style.position().is_out_of_flow()
        || style.writing_mode().block_flow != space.writing_mode.block_flow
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
fn resolve_inline_size<S: PhaiStyle>(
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
fn resolve_block_constraints<S: PhaiStyle>(
    style: &S,
    sizing: &LogicalSizing,
    bm: &BoxModel,
    space: &ConstraintSpace,
) -> (Option<Au>, Au, Au) {
    let bp = bm.border_padding_block();
    let margins = bm.margin.block_start.unwrap_or_default() + bm.margin.block_end.unwrap_or_default();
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
    /// Nothing with content placed yet.
    at_start: bool,
    /// When the box's block-start margin collapses with its first child's: the collapsed
    /// margin, once a child with content is placed.
    start_escape: Option<CollapsedMargin>,
    first_baseline: Option<Au>,
    last_baseline: Option<Au>,
}

/// Lay out the children of `id` in block flow, in their containing block's (this box's)
/// writing mode, given this box's content inline size and (when definite) content block
/// size. `collapse_start`: this box's block-start margin collapses with its first child's,
/// and `own_start` is that margin.
fn layout_flow<S: PhaiStyle>(
    tree: &BoxTree<S>,
    id: NodeId,
    content_inline: Au,
    content_block: Option<Au>,
    collapse_start: bool,
    own_start: CollapsedMargin,
    parent_space: &ConstraintSpace,
) -> Flow {
    let wm = tree.style(id).writing_mode();
    let child_space = ConstraintSpace::new(wm, content_inline, content_block, parent_space.initial_containing_block);
    let mut f = Flow {
        children: Vec::new(),
        cursor: Au::ZERO,
        pending: if collapse_start { own_start } else { CollapsedMargin::ZERO },
        at_start: true,
        start_escape: None,
        first_baseline: None,
        last_baseline: None,
    };
    for child in tree.box_children(id) {
        let cstyle = tree.style(child);
        if cstyle.float() != Float::None || cstyle.position().is_out_of_flow() {
            place_out_of_flow(tree, child, &child_space, collapse_start, &mut f);
            continue;
        }
        // TODO(clearance, ล4): `clear` needs floats; until then it does nothing.
        let r = layout_block_level(tree, child, &child_space);
        let size = r.fragment.size_in(wm);
        let parallel = !r.fragment.writing_mode.is_orthogonal_to(wm);
        let block_offset;
        if r.collapses_through {
            // The top border edge of a box whose margins collapse through it: the parent's,
            // when they collapse with the parent's top margin; otherwise where it would be if
            // it had a bottom border (§8.3.1).
            block_offset = if f.at_start && collapse_start {
                Au::ZERO
            } else {
                f.cursor + f.pending.adjoin(r.start_margin).resolve()
            };
            f.pending = f.pending.adjoin(r.start_margin).adjoin(r.end_margin);
        } else {
            let chain = f.pending.adjoin(r.start_margin);
            if f.at_start && collapse_start {
                // The first child's top margin collapses with this box's own: it all goes
                // outside this box, and the child sits at the content edge.
                f.start_escape = Some(chain);
                block_offset = f.cursor;
            } else {
                block_offset = f.cursor + chain.resolve();
            }
            f.cursor = block_offset + size.block;
            f.pending = r.end_margin;
            f.at_start = false;
            if parallel {
                if f.first_baseline.is_none() {
                    f.first_baseline = r.fragment.first_baseline.map(|b| block_offset + b);
                }
                if let Some(b) = r.fragment.last_baseline {
                    f.last_baseline = Some(block_offset + b);
                }
            }
        }
        f.children.push(ChildFragment {
            offset: LogicalVec::new(r.margin.inline_start, block_offset),
            fragment: r.fragment,
            margin: r.margin,
            in_flow: true,
        });
    }
    f
}

/// The hook for floats and absolutely positioned boxes (ล4): laid out shrink-to-fit as
/// formatting context roots (§10.3.5, §10.3.7), placed at their static position (where the
/// next in-flow box would start), taking no space in the flow.
fn place_out_of_flow<S: PhaiStyle>(
    tree: &BoxTree<S>,
    child: NodeId,
    child_space: &ConstraintSpace,
    collapse_start: bool,
    f: &mut Flow,
) {
    let space = ConstraintSpace { inline_sizing: InlineSizing::ShrinkToFit, establishes_bfc: true, ..*child_space };
    let r = layout_block_level(tree, child, &space);
    let wm = child_space.writing_mode;
    let size = r.fragment.size_in(wm);
    let block = if f.at_start && collapse_start { Au::ZERO } else { f.cursor + f.pending.resolve() };
    let end_side = match tree.style(child).float() {
        Float::InlineEnd => true,
        Float::Right => !wm.is_vertical() && !wm.is_inline_reversed(),
        Float::Left => !wm.is_vertical() && wm.is_inline_reversed(),
        _ => false,
    };
    let inline = if end_side {
        child_space.available_inline - size.inline - r.margin.inline_end
    } else {
        r.margin.inline_start
    };
    f.children.push(ChildFragment {
        offset: LogicalVec::new(inline, block + r.margin.block_start),
        fragment: r.fragment,
        margin: r.margin,
        in_flow: false,
    });
}

/// A block container (or a box laid out as one) whose writing mode is parallel to its
/// containing block's.
fn layout_container<S: PhaiStyle>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace) -> LayoutResult {
    let style = tree.style(id);
    let cb_wm = space.writing_mode;
    let own_wm = style.writing_mode();
    let bfc = establishes_bfc(style, space);
    let bm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    let sizing = LogicalSizing::from_style(style, cb_wm);
    let bp_block = bm.border_padding_block();

    // Inline axis (§10.3.3, §10.4).
    let (inline_bb, ms, me) = resolve_inline_size(tree, id, &sizing, &bm, space);
    let content_inline = inline_bb - bm.border_padding_inline();

    // Block axis (§10.6.3, §10.7), before the content is known.
    let (preferred, min_b, max_b) = resolve_block_constraints(style, &sizing, &bm, space);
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

    let margin_bs = bm.margin.block_start.unwrap_or_default();
    let margin_be = bm.margin.block_end.unwrap_or_default();
    let own_start = CollapsedMargin::new(margin_bs);
    let own_end = CollapsedMargin::new(margin_be);
    let collapse_start = !bfc && bm.border.block_start.is_zero() && bm.padding.block_start.is_zero();

    let f = layout_flow(
        tree,
        id,
        content_inline,
        definite_block.map(|b| b - bp_block),
        collapse_start,
        own_start,
        space,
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
    let content_block = if collapse_end || (f.at_start && collapse_start) { f.cursor } else { f.cursor + f.pending.resolve() };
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

    let fragment = Fragment {
        node: id,
        writing_mode: own_wm,
        size: LogicalSize::new(inline_bb, block_bb),
        border: bm.border.convert(cb_wm, own_wm),
        padding: bm.padding.convert(cb_wm, own_wm),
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

impl Flow {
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
fn layout_orthogonal_container<S: PhaiStyle>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace) -> LayoutResult {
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
    let definite = preferred.map(|v| clamp(v, min_i, max_i).max(bp_i));

    let f = layout_flow(tree, id, own_inline_bb - bp_b, definite.map(|v| v - bp_i), false, CollapsedMargin::ZERO, space);
    let content_block = f.cursor + f.pending.resolve();
    let cb_inline_bb = definite.unwrap_or_else(|| clamp(content_block + bp_i, min_i, max_i).max(bp_i));
    let (ms, me) = match space.inline_sizing {
        InlineSizing::Stretch => solve_inline_margins(space.available_inline, cb_inline_bb, bm.margin.inline_start, bm.margin.inline_end),
        InlineSizing::ShrinkToFit => (bm.margin.inline_start.unwrap_or_default(), bm.margin.inline_end.unwrap_or_default()),
    };
    let bp_own = bm.border_padding().convert(cb_wm, own_wm);
    let fragment = Fragment {
        node: id,
        writing_mode: own_wm,
        size: LogicalSize::new(own_inline_bb, cb_inline_bb),
        border: bm.border.convert(cb_wm, own_wm),
        padding: bm.padding.convert(cb_wm, own_wm),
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
fn layout_replaced<S: PhaiStyle>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace) -> LayoutResult {
    let node = tree.node(id);
    let style = &node.style;
    let NodeKind::Replaced(natural) = node.kind else { unreachable!() };
    let cb_wm = space.writing_mode;
    let own_wm = style.writing_mode();
    let bm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    let fallback = space.available_inline - bm.margin.inline_start.unwrap_or_default() - bm.margin.inline_end.unwrap_or_default();
    let c = replaced_constraints(style, cb_wm, space.percentage_inline, space.percentage_block, &bm, Some(fallback));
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
fn layout_text<S: PhaiStyle>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace) -> LayoutResult {
    let NodeKind::Text(m) = tree.kind(id) else { unreachable!() };
    let inline = m.max_inline.min(space.available_inline).max(m.min_inline.min(space.available_inline)).non_negative();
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
