//! Positioned layout (CSS 2.2 §9.3, §9.4.3, §10.3.7, §10.3.8, §10.6.4, §10.6.5;
//! css-position-3 §3-§4): relative offsets, and absolutely positioned and fixed boxes laid
//! out in their containing block once its size is known.
//!
//! How an absolutely positioned box travels: block flow records its static position (where
//! it would have been with `position: static`, §10.3.7 and §10.6.4) and goes on as if it were
//! not there. At the end of each box's layout the box gathers those it found and those its
//! children handed up (`OutOfFlow`, kept beside the cached result in the tree), with each
//! static position moved into its own frame. A positioned box (`position` other than
//! `static`) is the containing block of the absolute ones (§10.1 rule 4, the padding box) and
//! lays them out there; fixed ones go on up to the document, whose initial containing block
//! is theirs (§10.1 rule 3, "the containing block is established by the viewport"). So each
//! box is handled once per level it passes: linear in the boxes times the levels.
//!
//! Sizes and positions are solved in the containing block's writing mode, axis by axis
//! (css-position-3 §4: "the inset-modified containing block"); `left`/`right`/`top`/`bottom`
//! are mapped to its logical sides first. `position: sticky` is laid out where a static
//! box would be and is a containing block of absolute boxes; its offset depends on the scroll
//! position, so it is found when the page is drawn or scrolled, by `sticky_offset` (§3.4).
//! With both insets auto in an axis, a positional `justify-self`/`align-self` aligns the box
//! against its static-position rectangle (css-position-3 §4.1; block flow writes its extent,
//! `Node::static_inline`). Not yet: anchor positioning (css-anchor-position-1); the stretch of
//! an orthogonal box's own inline size between two insets.

use crate::block::{layout_block_level, layout_overridden, resolve_block_constraints, solve_inline_margins, SizeOverride};
use crate::constraint::{ConstraintSpace, InlineSizing};
use crate::fragment::ChildFragment;
use crate::geom::{Au, LogicalRect, LogicalSides, LogicalSize, LogicalVec, PhysicalPoint, PhysicalRect, PhysicalSides, PhysicalSize, WritingMode};
use crate::sizing::{clamp, used_aspect_ratio, BoxModel, LogicalSizing};
use crate::style::{AlignSafety, SelfAlignment, SelfPosition, StyleSource, Position};
use crate::tree::{BoxTree, NodeId, NodeKind};

/// An absolutely positioned or fixed box on its way to its containing block.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct OutOfFlow {
    pub node: NodeId,
    /// `position: fixed`: its containing block is the initial containing block.
    pub fixed: bool,
    /// The static position: the corner of the hypothetical box's margin box at its
    /// inline-start and block-start sides (of `static_wm`), physical, from the top-left corner
    /// of the border box of the box that holds the entry.
    pub point: PhysicalPoint,
    /// The writing mode of the static-position containing block (§10.3.7: "the 'direction'
    /// property of the element establishing the static-position containing block").
    pub static_wm: WritingMode,
}

pub(crate) fn add(a: PhysicalPoint, b: PhysicalPoint) -> PhysicalPoint {
    PhysicalPoint::new(a.x + b.x, a.y + b.y)
}

/// The physical point of a logical position `v` in a box of writing mode `wm` and physical
/// size `size`.
pub(crate) fn logical_point(v: LogicalVec, wm: WritingMode, size: PhysicalSize) -> PhysicalPoint {
    LogicalRect::new(v, LogicalSize::new(Au::ZERO, Au::ZERO)).to_physical(wm, size).origin
}

/// Whether `wm`'s start side along the physical x axis (`x_axis`) or y axis is the side of
/// smaller coordinates.
fn start_at_min(wm: WritingMode, x_axis: bool) -> bool {
    match (x_axis, wm.is_horizontal()) {
        (true, true) => !wm.is_inline_reversed(),
        (true, false) => !wm.is_block_reversed(),
        (false, true) => true,
        (false, false) => !wm.is_inline_reversed(),
    }
}

/// The relative offset of a box (§9.4.3, css-position-3 §3.4), in its containing block's
/// writing mode: "If opposing inset properties in an axis both compute to auto ... their used
/// values are zero", "If only one is auto, its used value becomes the negation of the other",
/// "If neither is auto ... the computed end side value is ignored". A block-axis percentage
/// against an indefinite block size behaves as `auto`.
pub(crate) fn relative_offset<S: StyleSource>(style: &S, cb_wm: WritingMode, cb_inline: Au, cb_block: Option<Au>) -> LogicalVec {
    if style.position() != Position::Relative {
        return LogicalVec::new(Au::ZERO, Au::ZERO);
    }
    let ins = LogicalSides::from_physical(&style.inset(), cb_wm);
    let axis = |s: Option<Au>, e: Option<Au>| match (s, e) {
        (Some(s), _) => s,
        (None, Some(e)) => -e,
        (None, None) => Au::ZERO,
    };
    LogicalVec::new(
        axis(ins.inline_start.resolve(Some(cb_inline)), ins.inline_end.resolve(Some(cb_inline))),
        axis(ins.block_start.resolve(cb_block), ins.block_end.resolve(cb_block)),
    )
}

/// A containing block for positioned boxes: its padding box (§10.1 rule 4: "the containing
/// block is formed by the padding edge of the ancestor").
pub(crate) struct ContainingBlock {
    pub wm: WritingMode,
    /// The padding box's size, in `wm`.
    pub padding_size: LogicalSize,
    /// The padding box's top-left corner in the frame the entries' points are in.
    pub origin: PhysicalPoint,
    /// Where the content box (the frame of the fragment's children's offsets) starts, from the
    /// padding box's start corner, in `wm`.
    pub content_start: LogicalVec,
    pub icb: PhysicalSize,
}

/// Lay out the entries whose containing block is `cb` (all of them when `take_fixed`, the
/// absolute ones otherwise); returns their fragments (offsets from `cb`'s content box) and the
/// entries that go on up (points in the same frame as the ones given).
pub(crate) fn place_in_containing_block<S: StyleSource>(
    tree: &BoxTree<S>,
    entries: Vec<OutOfFlow>,
    cb: &ContainingBlock,
    take_fixed: bool,
) -> (Vec<ChildFragment>, Vec<OutOfFlow>) {
    let mut placed = Vec::new();
    let mut up = Vec::new();
    // A worklist: a box laid out here may hand up fixed boxes of its own.
    let mut work: Vec<OutOfFlow> = entries;
    work.reverse();
    while let Some(e) = work.pop() {
        if e.fixed && !take_fixed {
            up.push(e);
            continue;
        }
        let (child, own_up) = layout_absolute(tree, &e, cb);
        placed.push(child);
        for o in own_up.into_iter().rev() {
            if o.fixed && !take_fixed {
                up.push(o);
            } else {
                work.push(o);
            }
        }
    }
    (placed, up)
}

/// One absolutely positioned box in its containing block (§10.3.7, §10.3.8, §10.6.4, §10.6.5,
/// css-position-3 §4-§5).
fn layout_absolute<S: StyleSource>(tree: &BoxTree<S>, e: &OutOfFlow, cb: &ContainingBlock) -> (ChildFragment, Vec<OutOfFlow>) {
    let id = e.node;
    let style = tree.style(id);
    let wm = cb.wm;
    let ci = cb.padding_size.inline;
    let cbk = cb.padding_size.block;
    let phys_size = cb.padding_size.to_physical(wm);

    // The insets in the containing block's logical sides; percentages against its size in
    // that axis (css-position-3 §3.1).
    let ins = LogicalSides::from_physical(&style.inset(), wm);
    let mut is = ins.inline_start.resolve(Some(ci));
    let mut ie = ins.inline_end.resolve(Some(ci));
    let mut bs = ins.block_start.resolve(Some(cbk));
    let mut be = ins.block_end.resolve(Some(cbk));

    // The static position (§10.3.7): "if the 'direction' property of the element establishing
    // the static-position containing block is 'ltr' set 'left' to the static position ...;
    // otherwise, set 'right' to the static position". Generalised per physical axis: the
    // static point is the hypothetical box's start corner in its own writing mode, so where
    // that start is the containing block's end, the point gives the end inset.
    let p = PhysicalPoint::new(e.point.x - cb.origin.x, e.point.y - cb.origin.y);
    let sp = LogicalRect::from_physical(PhysicalRect::new(p.x, p.y, Au::ZERO, Au::ZERO), wm, phys_size).start;
    let inline_is_x = wm.is_horizontal();
    let mut js = style.justify_self();
    let mut als = style.align_self();
    // With both insets auto in an axis, the box is aligned by its self-alignment against its
    // static-position rectangle (css-position-3 §4.1): "for self-start alignment or its
    // equivalent: Set its start-edge inset property to the static position, and its end-edge
    // inset property to zero. for self-end alignment or its equivalent: Set its end-edge inset
    // property to the static position, and its start-edge inset property to zero. for center
    // alignment: Let start distance be the distance from the center of its static-position
    // rectangle to the start edge of its containing block, and end distance be the distance
    // from the center of its static-position rectangle to the end edge of its containing
    // block. Let half distance be the minimum of start distance and end distance. Set its
    // start-edge inset property to start distance minus half distance, and its end-edge inset
    // property to end distance minus half distance." Only block flow gives a rectangle
    // (spanning its content box in the inline axis); flex and grid align the static position
    // themselves, and `normal` keeps CSS 2.2's rule (below). The box may overflow its
    // containing block there unless the alignment says `safe`.
    if let Some(rect) = static_rect(tree, e, cb, sp) {
        for inline in [true, false] {
            let (start, end, a) = if inline { (&mut is, &mut ie, &mut js) } else { (&mut bs, &mut be, &mut als) };
            if start.is_some() || end.is_some() {
                continue;
            }
            let Some(at_end) = keyword_at_end(*a, inline, wm, style.writing_mode()) else { continue };
            let (lo, len, size) = if inline { (rect.start.inline, rect.size.inline, ci) } else { (rect.start.block, rect.size.block, cbk) };
            let (s0, e0) = match at_end {
                Some(false) => (lo, Au::ZERO),
                Some(true) => (Au::ZERO, size - lo - len),
                None => {
                    let c = lo + len / 2;
                    let half = c.min(size - c);
                    (c - half, size - c - half)
                }
            };
            *start = Some(s0);
            *end = Some(e0);
            if a.safety == AlignSafety::Default {
                a.safety = AlignSafety::Unsafe;
            }
        }
    }
    if is.is_none() && ie.is_none() {
        if start_at_min(e.static_wm, inline_is_x) == start_at_min(wm, inline_is_x) {
            is = Some(sp.inline);
        } else {
            ie = Some(ci - sp.inline);
        }
    }
    if bs.is_none() && be.is_none() {
        // §10.6.4: "If all three of 'top', 'height', and 'bottom' are auto, set 'top' to the
        // static position".
        if start_at_min(e.static_wm, !inline_is_x) == start_at_min(wm, !inline_is_x) {
            bs = Some(sp.block);
        } else {
            be = Some(cbk - sp.block);
        }
    }

    let orthogonal = style.writing_mode().is_orthogonal_to(wm);
    let replaced = matches!(tree.kind(id), NodeKind::Replaced(_));
    let bm = BoxModel::resolve(style, wm, Some(ci));
    let both_i = is.is_some() && ie.is_some();
    let both_b = bs.is_some() && be.is_some();
    // Self-alignment (css-position-3 §4.3, §4.5): `justify-self` in the containing block's
    // inline axis, `align-self` in its block axis (`js`, `als` above); `auto` is `normal` here
    // (css-align-3 §6.1).
    // The automatic size is the stretch-fit size with both insets given and `stretch`, or
    // `normal` on a non-replaced box (§4.3); otherwise fit-content.
    let stretches = |a: SelfAlignment| match a.position {
        SelfPosition::Stretch => true,
        SelfPosition::Normal | SelfPosition::Auto => !replaced,
        _ => false,
    };
    // The inset-modified containing block (css-position-3 §4.1); "If only one inset property
    // in a given axis is auto, it is set to zero" for its size.
    let avail_i = ci - is.unwrap_or_default() - ie.unwrap_or_default();
    let avail_b = cbk - bs.unwrap_or_default() - be.unwrap_or_default();
    // Inline sizing: "'width' is auto, 'left' and 'right' are not auto, then solve for
    // 'width'" (rule 5) is the stretch fit; with an auto inset it is "shrink-to-fit" with
    // "the available width ... found by solving for 'width' after setting 'left' (in case 1)
    // or 'right' (in case 3) to 0" (§10.3.7).
    let space = ConstraintSpace {
        writing_mode: wm,
        available_inline: avail_i,
        available_block: Some(avail_b),
        percentage_inline: Some(ci),
        percentage_block: Some(cbk),
        inline_sizing: if both_i && !orthogonal && stretches(js) { InlineSizing::Stretch } else { InlineSizing::ShrinkToFit },
        establishes_bfc: true,
        stretch_margins_adjoin: (false, false),
        initial_containing_block: cb.icb,
    };
    let mut r = layout_block_level(tree, id, &space);
    // A replaced box stretched in the inline axis (`justify-self: stretch`): the stretch-fit
    // size within its min and max, auto margins as zero (§4.3).
    let sizing = LogicalSizing::from_style(style, wm);
    if replaced && both_i && !orthogonal && js.position == SelfPosition::Stretch && matches!(sizing.inline, crate::style::Size::Auto) {
        let bp = bm.border_padding_inline();
        let edge = |sz: crate::style::Size| {
            sz.length_percentage().and_then(|lp| lp.resolve(Some(ci))).map(|v| crate::sizing::to_border_box(v, bp, style.box_sizing()))
        };
        let lo = edge(sizing.min_inline).unwrap_or(bp).max(bp);
        let hi = edge(sizing.max_inline).unwrap_or(Au::MAX).max(lo);
        let margins = bm.margin.inline_start.unwrap_or_default() + bm.margin.inline_end.unwrap_or_default();
        let target = clamp(avail_i - margins, lo, hi);
        if target != r.fragment.size_in(wm).inline {
            r = layout_overridden(tree, id, &space, &SizeOverride { inline: Some(target), ..SizeOverride::NONE });
            tree.node(id).reusable.set(false);
        }
    }

    // Block size (§10.6.4 rule 5): "'height' is auto, 'top' and 'bottom' are not auto, then
    // 'auto' values for 'margin-top' and 'margin-bottom' are set to 0 and solve for 'height'",
    // then min/max (§10.7: "the rules above are applied again" with the limit as 'height',
    // which makes none of the three auto, so auto margins take the rest).
    let mut block_given = true;
    if both_b && !orthogonal && stretches(als) {
        let (preferred, min_b, max_b) = resolve_block_constraints(style, &sizing, &bm, &space);
        if preferred.is_none() && used_aspect_ratio(style.aspect_ratio(), None).is_none() {
            let margins = bm.margin.block_start.unwrap_or_default() + bm.margin.block_end.unwrap_or_default();
            let stretch = avail_b - margins;
            let target = clamp(stretch, min_b, max_b).max(bm.border_padding_block());
            block_given = target != stretch;
            if target != r.fragment.size_in(wm).block {
                let inline = if replaced { Some(r.fragment.size_in(wm).inline) } else { None };
                let ov = SizeOverride { block: Some(target), inline, ..SizeOverride::NONE };
                r = layout_overridden(tree, id, &space, &ov);
                // The cache still holds the other layout; this one wrote the tree's side data.
                tree.node(id).reusable.set(false);
            }
        }
    }
    let size = r.fragment.size_in(wm);

    // Inline margins: the layout solved them (auto margins zero with an auto inset,
    // §10.3.7 "set auto values for 'margin-left' and 'margin-right' to 0"; between two
    // insets the stretch rules). A box sized fit-content between two insets (an orthogonal
    // one, a replaced one, any with a self-alignment other than normal or stretch) has its
    // margins solved here (css-position-3 §4.4): "if in the inline axis the remaining space
    // is negative and both margins are auto, the start margin resolves to zero"
    // (css-position-3 §5.2).
    let stretched_i = both_i && !orthogonal && stretches(js);
    let (ms, me) = if both_i && !stretched_i {
        solve_inline_margins(avail_i, size.inline, bm.margin.inline_start, bm.margin.inline_end)
    } else {
        (r.margin.inline_start, r.margin.inline_end)
    };
    // With both insets and no auto margin, the margin box is aligned in the inset-modified
    // containing block (§4.5).
    let align_i = match (both_i, bm.margin.inline_start, bm.margin.inline_end) {
        (true, Some(a), Some(b)) => self_offset(js, avail_i - size.inline - a - b, true, wm, style.writing_mode()),
        _ => Au::ZERO,
    };
    let pos_i = match is {
        Some(s) => s + ms + align_i,
        None => ci - ie.unwrap_or_default() - me - size.inline,
    };

    // Block margins (§10.6.4): "If none of the three are auto: If both 'margin-top' and
    // 'margin-bottom' are auto, solve the equation under the extra constraint that the two
    // margins get equal values. If one ... is auto, solve the equation for that value. If the
    // values are over-constrained, ignore the value for 'bottom'". Otherwise auto is 0. In the
    // block axis the shared space may be negative (css-position-3 §5.2 keeps the start-zero
    // rule to the inline axis).
    let (mbs, mbe) = if both_b && block_given {
        let rem = avail_b - size.block - bm.margin.block_start.unwrap_or_default() - bm.margin.block_end.unwrap_or_default();
        match (bm.margin.block_start, bm.margin.block_end) {
            (None, None) => {
                let half = rem / 2;
                (half, rem - half)
            }
            (None, Some(e)) => (rem, e),
            (Some(s), None) => (s, rem),
            (Some(s), Some(e)) => (s, e),
        }
    } else {
        (bm.margin.block_start.unwrap_or_default(), bm.margin.block_end.unwrap_or_default())
    };
    let align_b = match (both_b, bm.margin.block_start, bm.margin.block_end) {
        (true, Some(a), Some(b)) => self_offset(als, avail_b - size.block - a - b, false, wm, style.writing_mode()),
        _ => Au::ZERO,
    };
    let pos_b = match bs {
        Some(s) => s + mbs + align_b,
        None => cbk - be.unwrap_or_default() - mbe - size.block,
    };

    // The fixed boxes under it go on up, moved into the frame of `cb`'s entries.
    let at = add(cb.origin, LogicalRect::new(LogicalVec::new(pos_i, pos_b), size).to_physical(wm, phys_size).origin);
    let up: Vec<OutOfFlow> = tree
        .node(id)
        .out_of_flow
        .borrow()
        .iter()
        .map(|o| OutOfFlow { point: add(o.point, at), ..*o })
        .collect();
    let child = ChildFragment {
        offset: LogicalVec::new(pos_i - cb.content_start.inline, pos_b - cb.content_start.block),
        fragment: r.fragment,
        margin: LogicalSides::new(ms, me, mbs, mbe),
        in_flow: false,
    };
    (child, up)
}

/// Where self-alignment puts an absolutely positioned box's margin box in its inset-modified
/// containing block, from its start, with `free` the space left there (css-position-3 §4.5,
/// css-align-3 §6.1). In the containing block's (`cb_wm`) inline axis when `inline`. `normal`,
/// `stretch` (its size given) and `baseline` are start, `last baseline` end; `self-start` and
/// `self-end` follow the box's own writing mode (`own_wm`) along the axis; `left` and `right`
/// the line-left side. Without an overflow position the box does not overflow to the start:
/// "if an explicit overflow alignment is not specified and its margin box overflows the
/// inset-modified containing block, its alignment is adjusted to minimize overflow".
fn self_offset(a: SelfAlignment, free: Au, inline: bool, cb_wm: WritingMode, own_wm: WritingMode) -> Au {
    use SelfPosition::*;
    let at_end = match a.position {
        Auto | Normal | Stretch | Baseline => Some(false),
        LastBaseline => Some(true),
        _ => keyword_at_end(a, inline, cb_wm, own_wm).unwrap_or(Some(false)),
    };
    if free < Au::ZERO && a.safety != AlignSafety::Unsafe {
        return Au::ZERO;
    }
    match at_end {
        Some(false) => Au::ZERO,
        Some(true) => free,
        None => free / 2,
    }
}

/// Where a positional alignment puts a box in an axis of its containing block (`inline`:
/// the inline axis of `cb_wm`): `Some(false)` at the start, `Some(true)` at the end, `None`
/// in the center (css-align-3 §4.2); the outer `None` for the values that are not positional
/// (`auto`, `normal`, `stretch`, baselines).
fn keyword_at_end(a: SelfAlignment, inline: bool, cb_wm: WritingMode, own_wm: WritingMode) -> Option<Option<bool>> {
    use SelfPosition::*;
    let x_axis = inline == cb_wm.is_horizontal();
    Some(match a.position {
        Auto | Normal | Stretch | Baseline | LastBaseline => return None,
        Start | FlexStart => Some(false),
        End | FlexEnd => Some(true),
        Center => None,
        SelfStart | SelfEnd => Some((a.position == SelfEnd) == (start_at_min(cb_wm, x_axis) == start_at_min(own_wm, x_axis))),
        Left | Right if inline => Some((a.position == Left) != crate::float::line_left_is_start(cb_wm)),
        Left | Right => Some(false),
    })
}

/// The static-position rectangle of `e` in `cb`'s logical frame (css-position-3 §4.1), when
/// block flow gave one: from the static point toward the inline end of the static-position
/// containing block's writing mode, as long as its content box, zero-thick in its block axis.
fn static_rect<S: StyleSource>(tree: &BoxTree<S>, e: &OutOfFlow, cb: &ContainingBlock, sp: LogicalVec) -> Option<LogicalRect> {
    use crate::style::DisplayInner;
    let len = tree.node(e.node).static_inline.get()?;
    // Written by block flow; a parent that is no longer a block container (a flex or grid
    // container now) placed the box itself.
    let parent = tree.parent(e.node)?;
    if !matches!(tree.style(parent).display_inner(), DisplayInner::Flow | DisplayInner::FlowRoot) {
        return None;
    }
    let wm = cb.wm;
    let phys_size = cb.padding_size.to_physical(wm);
    let p = LogicalRect::new(sp, LogicalSize::new(Au::ZERO, Au::ZERO)).to_physical(wm, phys_size).origin;
    let x_axis = e.static_wm.is_horizontal();
    let toward_max = start_at_min(e.static_wm, x_axis);
    let lo = |c: Au| if toward_max { c } else { c - len };
    let r = if x_axis {
        PhysicalRect::new(lo(p.x), p.y, len, Au::ZERO)
    } else {
        PhysicalRect::new(p.x, lo(p.y), Au::ZERO, len)
    };
    Some(LogicalRect::from_physical(r, wm, phys_size))
}

/// What block flow found of out-of-flow boxes in one box: those among its own children (their
/// static positions, from its content box, in its writing mode) and those its children
/// handed up (by the child's index in its fragment, or, for an atomic inline nested in inline
/// boxes, by its border box in the box's content box: `deep`).
#[derive(Default)]
pub(crate) struct FoundOutOfFlow {
    pub own: Vec<(NodeId, LogicalVec)>,
    pub from_children: Vec<(usize, NodeId)>,
    /// (the atomic's border box, the atomic, only its fixed boxes: the absolute ones were
    /// placed in a positioned inline box around it).
    pub deep: Vec<(LogicalRect, NodeId, bool)>,
}

impl FoundOutOfFlow {
    pub fn is_empty(&self) -> bool {
        self.own.is_empty() && self.from_children.is_empty() && self.deep.is_empty()
    }
}

/// At the end of a box's layout: move what was found into the box's frame, lay out those it is
/// the containing block of (appended to `children`), and keep the rest in the tree for its
/// parent. `size`, `border` and `padding` are the box's own, in its writing mode `wm`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish_box<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    wm: WritingMode,
    size: LogicalSize,
    border: LogicalSides<Au>,
    padding: LogicalSides<Au>,
    children: &mut Vec<ChildFragment>,
    found: FoundOutOfFlow,
    icb: PhysicalSize,
) {
    let node = tree.node(id);
    if found.is_empty() {
        node.out_of_flow.borrow_mut().clear();
        return;
    }
    let border_phys = border.to_physical(wm);
    let bp = LogicalSides::new(
        border.inline_start + padding.inline_start,
        border.inline_end + padding.inline_end,
        border.block_start + padding.block_start,
        border.block_end + padding.block_end,
    );
    let bp_phys = bp.to_physical(wm);
    let content_origin = PhysicalPoint::new(bp_phys.left, bp_phys.top);
    let content_size = LogicalSize::new(
        (size.inline - bp.inline_sum()).non_negative(),
        (size.block - bp.block_sum()).non_negative(),
    )
    .to_physical(wm);
    let mut entries = Vec::new();
    for (n, v) in found.own {
        let fixed = tree.style(n).position() == Position::Fixed;
        entries.push(OutOfFlow { node: n, fixed, point: add(content_origin, logical_point(v, wm, content_size)), static_wm: wm });
    }
    let rects = found.from_children.iter().map(|&(i, child)| {
        let c = &children[i];
        (LogicalRect::new(c.offset, c.fragment.size_in(wm)), child, false)
    });
    for (rect, child, only_fixed) in rects.chain(found.deep.iter().copied()) {
        let at = add(content_origin, rect.to_physical(wm, content_size).origin);
        for o in tree.node(child).out_of_flow.borrow().iter() {
            if only_fixed && !o.fixed {
                continue;
            }
            entries.push(OutOfFlow { point: add(o.point, at), ..*o });
        }
    }
    // A positioned box, or one that contains fixed ones too (contain.rs).
    let up = if crate::contain::contains_absolute(tree, id) {
        // §10.1 rule 4: "the containing block is formed by the padding edge of the ancestor".
        let cb = ContainingBlock {
            wm,
            padding_size: LogicalSize::new(
                (size.inline - border.inline_sum()).non_negative(),
                (size.block - border.block_sum()).non_negative(),
            ),
            origin: PhysicalPoint::new(border_phys.left, border_phys.top),
            content_start: LogicalVec::new(padding.inline_start, padding.block_start),
            icb,
        };
        let (placed, up) = place_in_containing_block(tree, entries, &cb, crate::contain::contains_fixed(tree, id));
        children.extend(placed);
        up
    } else {
        entries
    };
    *node.out_of_flow.borrow_mut() = up;
}

/// What sticky positioning needs of a box (css-position-3 §3.4), all in one coordinate space
/// (the scroll container's content at its current scroll position, for one), physical.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StickyInput {
    /// The box's border box where layout put it.
    pub border_box: PhysicalRect,
    /// Its used margins.
    pub margin: PhysicalSides<Au>,
    /// Its containing block (the content box of its nearest block container).
    pub containing_block: PhysicalRect,
    /// The scrollport of its nearest scroll container (the viewport's when there is none).
    pub scrollport: PhysicalRect,
    /// `top`, `right`, `bottom`, `left` resolved (percentages against the scrollport's size),
    /// `None` for `auto`.
    pub inset: PhysicalSides<Option<Au>>,
    /// The containing block's writing mode: which edge is the end one.
    pub cb_writing_mode: WritingMode,
}

/// How far a sticky box is shifted from where layout put it (css-position-3 §3.4): for each
/// side whose inset is not `auto`, "if the corresponding border edge of the box would be
/// outside the corresponding edge of the sticky view rectangle, then the box must be visually
/// shifted ... to be inward of that sticky view rectangle edge, insofar as it can while its
/// position box remains contained within its containing block". The sticky view rectangle is
/// the scrollport less the insets (`auto` as zero when the other is given); if it is smaller
/// than the border box, its end edge moves out. Where two opposite sides both push, the top and
/// the left are applied last and win (as browsers do). Constant time.
pub fn sticky_offset(i: &StickyInput) -> PhysicalPoint {
    let b = i.border_box;
    let x = sticky_axis(
        (b.x(), b.x() + b.width()),
        (i.margin.left, i.margin.right),
        (i.containing_block.x(), i.containing_block.x() + i.containing_block.width()),
        (i.scrollport.x(), i.scrollport.x() + i.scrollport.width()),
        (i.inset.left, i.inset.right),
        start_at_min(i.cb_writing_mode, true),
    );
    let y = sticky_axis(
        (b.y(), b.y() + b.height()),
        (i.margin.top, i.margin.bottom),
        (i.containing_block.y(), i.containing_block.y() + i.containing_block.height()),
        (i.scrollport.y(), i.scrollport.y() + i.scrollport.height()),
        (i.inset.top, i.inset.bottom),
        start_at_min(i.cb_writing_mode, false),
    );
    PhysicalPoint::new(x, y)
}

/// One physical axis of `sticky_offset`: (min, max) edges of the border box, margins, the
/// containing block, the scrollport, and the insets at the min and max sides; `end_at_max`:
/// the containing block's end edge is the max one.
fn sticky_axis(border: (Au, Au), margin: (Au, Au), cb: (Au, Au), port: (Au, Au), inset: (Option<Au>, Option<Au>), end_at_max: bool) -> Au {
    if inset.0.is_none() && inset.1.is_none() {
        return Au::ZERO;
    }
    let size = border.1 - border.0;
    let mut view = (port.0 + inset.0.unwrap_or_default(), port.1 - inset.1.unwrap_or_default());
    if view.1 - view.0 < size {
        if end_at_max {
            view.1 = view.0 + size;
        } else {
            view.0 = view.1 - size;
        }
    }
    // The position box: the margin box, a margin that reaches past the containing block
    // counting only as far as its edge ("for any side for which the distance between its margin
    // edge and the corresponding edge of its containing block is less than its corresponding
    // margin, that distance is used": the room between the border edge and the containing
    // block's, so a margin already outside never holds the box back).
    let m0 = margin.0.min((border.0 - cb.0).max(Au::ZERO)).max(Au::ZERO);
    let m1 = margin.1.min((cb.1 - border.1).max(Au::ZERO)).max(Au::ZERO);
    let pos = (border.0 - m0, border.1 + m1);
    let mut shift = Au::ZERO;
    if inset.1.is_some() && border.1 > view.1 {
        // Up (or left), no further than the containing block's min edge allows.
        let room = (cb.0 - pos.0).min(Au::ZERO);
        shift = (view.1 - border.1).max(room);
    }
    if inset.0.is_some() && border.0 + shift < view.0 {
        let room = (cb.1 - pos.1).max(Au::ZERO);
        shift = (view.0 - border.0).min(room).max(shift);
    }
    shift
}
