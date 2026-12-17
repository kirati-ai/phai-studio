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

use crate::anchor::{AnchorBase, AnchorMap, Anchors, Eval, Frame};
use crate::block::{layout_block_level, layout_overridden, resolve_block_constraints, solve_inline_margins, SizeOverride};
use crate::constraint::{ConstraintSpace, InlineSizing};
use crate::fragment::ChildFragment;
use crate::geom::{Au, LogicalRect, LogicalSides, LogicalSize, LogicalVec, PhysicalPoint, PhysicalRect, PhysicalSides, PhysicalSize, WritingMode};
use crate::sizing::{clamp, used_aspect_ratio, BoxModel, LogicalSizing};
use crate::style::{AlignSafety, AnchorName, PositionTryOrder, SelfAlignment, SelfPosition, Size, StyleSource, Position};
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
pub(crate) fn start_at_min(wm: WritingMode, x_axis: bool) -> bool {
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

pub(crate) fn place_in_containing_block_with<S: StyleSource>(
    tree: &BoxTree<S>,
    entries: Vec<OutOfFlow>,
    cb: &ContainingBlock,
    take_fixed: bool,
    base: Option<AnchorBase>,
) -> (Vec<ChildFragment>, Vec<OutOfFlow>) {
    let mut placed: Vec<ChildFragment> = Vec::new();
    let mut up = Vec::new();
    // The positioned boxes placed here, once some box uses anchors.
    let mut map: Option<AnchorMap> = None;
    let mut shared: Option<(&AnchorMap, PhysicalPoint)> = None;
    // Where the boxes placed here are (offsets from the containing block's content box).
    let frame = Frame { wm: cb.wm, start: cb.content_start, padding: cb.padding_size.to_physical(cb.wm) };
    // A worklist: a box laid out here may hand up fixed boxes of its own.
    let mut work: Vec<OutOfFlow> = entries;
    work.reverse();
    while let Some(e) = work.pop() {
        if e.fixed && !take_fixed {
            up.push(e);
            continue;
        }
        if map.is_none() && uses_anchors(tree.style(e.node)) {
            shared = base.map(|(cell, build, at)| (cell.get_or_init(build), at));
            let mut m = AnchorMap::default();
            // The positioned boxes placed before it are possible anchors too.
            for p in &placed {
                m.add_child(tree, p, frame, true);
            }
            map = Some(m);
        }
        let anchors = map.as_ref().map(|local| Anchors { base: shared, local });
        let (child, own_up) = layout_absolute(tree, &e, cb, anchors.as_ref());
        if let Some(m) = map.as_mut() {
            // A positioned box placed here is a possible anchor of those after it.
            m.add_child(tree, &child, frame, true);
        }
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

/// The most position options tried (css-anchor-position-1 §5.1: "Implementations may choose to
/// impose an implementation-defined limit on the length of position options lists ... This
/// limit must be at least five").
const MAX_POSITION_OPTIONS: usize = 16;

/// Whether the box uses anchor positioning (anchor.rs).
fn uses_anchors<S: StyleSource>(s: &S) -> bool {
    let i = s.anchor_insets();
    s.position_anchor().is_some()
        || i.top.is_some()
        || i.right.is_some()
        || i.bottom.is_some()
        || i.left.is_some()
        || !s.anchor_sizes().is_empty()
        || s.anchor_margins() != PhysicalSides::default()
        || !s.position_area().is_none()
        || s.anchor_center() != (false, false)
}

/// What anchor positioning changes in how a box is placed (css-anchor-position-1, anchor.rs);
/// the default changes nothing.
#[derive(Clone, Default)]
struct Anchoring {
    /// position-area: the containing block is this area of it (§3.1.2), from the padding box's
    /// start corner, in its writing mode.
    area: Option<LogicalRect>,
    /// The insets `anchor()` gives, by the containing block's logical sides; `Some(None)` is
    /// `auto` (no anchor and no fallback).
    insets: LogicalSides<Option<Option<Au>>>,
    /// width, height, min-width, min-height, max-width, max-height with `anchor-size()`
    /// resolved, when one of them has it.
    sizes: Option<[Size; 6]>,
    /// The margins `anchor-size()` gives, by the containing block's logical sides;
    /// `Some(None)` is invalid (0, the initial value).
    margins: LogicalSides<Option<Option<Au>>>,
    /// "The used value of any auto inset properties and auto margin properties resolves to 0"
    /// (position-area, anchor-center), in the inline and block axis.
    zero_auto: (bool, bool),
    /// What `normal` becomes in the inline and block axis (§3.1.3).
    normal: (Option<SelfAlignment>, Option<SelfAlignment>),
    /// `anchor-center` in the inline and block axis: centered whatever the alignment says.
    force: (bool, bool),
    /// anchor-center (§3.4): the default anchor's center in the inline and block axis, from the
    /// start of the (area of the) containing block.
    center: (Option<Au>, Option<Au>),
    /// "If the box overflows its inset-modified containing block, but would still fit within
    /// its original containing block, by default it will shift to stay within its original
    /// containing block" (§3.1.3), in the inline and block axis.
    keep_in_cb: (bool, bool),
    /// An anchor the box refers to was not found (position-visibility: anchors-valid).
    missing: bool,
    /// The default anchor is not visible (anchors-visible).
    anchor_hidden: bool,
}

impl Anchoring {
    fn resolve<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, s: &S, cb: &ContainingBlock, map: Option<&Anchors>) -> Anchoring {
        use crate::anchor::{area_alignment, area_rect, area_tracks};
        let wm = cb.wm;
        let own = s.writing_mode();
        let phys = cb.padding_size.to_physical(wm);
        let whole = PhysicalRect::new(Au::ZERO, Au::ZERO, phys.width, phys.height);
        let mut a = Anchoring::default();
        let default_name = s.position_anchor();
        let find = |name: Option<AnchorName>| name.or(default_name).and_then(|n| map.and_then(|m| m.find(tree, id, n)));
        let default = find(None);
        if let Some((n, _)) = default {
            a.anchor_hidden = tree.style(n).visibility() != crate::style::Visibility::Visible;
        }
        // The containing block anchor() and the alignment work in: the area, or the whole.
        let mut frame = whole;
        let area = s.position_area();
        if !area.is_none() {
            // "If the box does not have a default anchor box ... this value has no effect."
            match (default, area_tracks(area, wm, own)) {
                (Some((_, ar)), Some(t)) => {
                    frame = area_rect(t, ar, whole);
                    a.area = Some(LogicalRect::from_physical(frame, wm, phys));
                    a.zero_auto = (true, true);
                    a.keep_in_cb = (true, true);
                    for inline in [true, false] {
                        let x = inline == wm.is_horizontal();
                        let al = match area_alignment(t[if x { 0 } else { 1 }]) {
                            Some(Some(toward_max)) => {
                                let end = toward_max == start_at_min(wm, x);
                                Some(SelfAlignment::new(if end { SelfPosition::End } else { SelfPosition::Start }))
                            }
                            Some(None) => Some(SelfAlignment::new(SelfPosition::Center)),
                            None => {
                                let c = anchor_center(ar, frame, wm, inline);
                                if inline {
                                    a.center.0 = Some(c);
                                } else {
                                    a.center.1 = Some(c);
                                }
                                Some(SelfAlignment::new(SelfPosition::Center))
                            }
                        };
                        if inline {
                            a.normal.0 = al;
                        } else {
                            a.normal.1 = al;
                        }
                    }
                }
                (None, _) => a.missing = true,
                _ => {}
            }
        }
        // anchor-center (§3.4): "if the positioned box has a default anchor box, then it is
        // centered (insofar as possible) over the default anchor box in the relevant axis";
        // otherwise it is `center` (as `justify_self()` / `align_self()` give it).
        let (cj, ca) = s.anchor_center();
        for (on, inline) in [(cj, true), (ca, false)] {
            if !on {
                continue;
            }
            if inline {
                a.force.0 = true;
                a.normal.0 = Some(SelfAlignment::new(SelfPosition::Center));
            } else {
                a.force.1 = true;
                a.normal.1 = Some(SelfAlignment::new(SelfPosition::Center));
            }
            match default {
                Some((_, ar)) => {
                    let c = anchor_center(ar, frame, wm, inline);
                    if inline {
                        a.center.0 = Some(c);
                        a.zero_auto.0 = true;
                        a.keep_in_cb.0 = true;
                    } else {
                        a.center.1 = Some(c);
                        a.zero_auto.1 = true;
                        a.keep_in_cb.1 = true;
                    }
                }
                None => a.missing = true,
            }
        }
        // anchor() and anchor-size() in the insets (§3.2, §3.3): against the containing block
        // (its area), percentages of its size in the inset's axis.
        let find_rect = |name: Option<AnchorName>| find(name).map(|(_, r)| r);
        let ev = Eval { find: &find_rect, frame, cb_wm: wm, own_wm: own, missing: std::cell::Cell::new(a.missing) };
        let fi = s.anchor_insets();
        let mut out: [Option<Option<Au>>; 4] = [None; 4];
        for (k, v) in [&fi.top, &fi.right, &fi.bottom, &fi.left].into_iter().enumerate() {
            let Some(v) = v else { continue };
            let x = k == 1 || k == 3;
            // Invalid: `auto`, the initial value.
            out[k] = Some(ev.value(v, x, Some(k), if x { frame.width() } else { frame.height() }));
        }
        a.insets = LogicalSides::from_physical(&PhysicalSides::new(out[0], out[1], out[2], out[3]), wm);
        // anchor-size() in the sizing properties (§3.3), percentages of the containing block's
        // size in their axis.
        let fs = s.anchor_sizes();
        if !fs.is_empty() {
            let mut sizes = [s.width(), s.height(), s.min_width(), s.min_height(), s.max_width(), s.max_height()];
            let fns = [&fs.width, &fs.height, &fs.min_width, &fs.min_height, &fs.max_width, &fs.max_height];
            for (k, v) in fns.into_iter().enumerate() {
                let Some(v) = v else { continue };
                let x = k % 2 == 0;
                sizes[k] = match ev.value(v, x, None, if x { frame.width() } else { frame.height() }) {
                    Some(len) => Size::Length(len.non_negative()),
                    // Invalid: the initial value.
                    None if k >= 4 => Size::None,
                    None => Size::Auto,
                };
            }
            a.sizes = Some(sizes);
        }
        // anchor-size() in the margins, percentages of the containing block's inline size
        // (CSS 2.2 §8.3).
        let fm = s.anchor_margins();
        let inline_len = if wm.is_horizontal() { frame.width() } else { frame.height() };
        let mut m: [Option<Option<Au>>; 4] = [None; 4];
        for (k, v) in [&fm.top, &fm.right, &fm.bottom, &fm.left].into_iter().enumerate() {
            let Some(v) = v else { continue };
            m[k] = Some(ev.value(v, k == 1 || k == 3, None, inline_len));
        }
        a.margins = LogicalSides::from_physical(&PhysicalSides::new(m[0], m[1], m[2], m[3]), wm);
        a.missing = ev.missing.get();
        a
    }
}

/// The center of the anchor box `ar` in the inline (`inline`) or block axis of `wm`, from the
/// start of `frame`.
fn anchor_center(ar: PhysicalRect, frame: PhysicalRect, wm: WritingMode, inline: bool) -> Au {
    let rel = PhysicalRect::new(ar.x() - frame.x(), ar.y() - frame.y(), ar.width(), ar.height());
    let l = LogicalRect::from_physical(rel, wm, frame.size);
    if inline {
        l.start.inline + l.size.inline / 2
    } else {
        l.start.block + l.size.block / 2
    }
}

/// One absolutely positioned box placed by `place_one`: where it went, and whether its margin
/// box stayed inside its inset-modified containing block.
struct Placed {
    child: ChildFragment,
    up: Vec<OutOfFlow>,
    fits: bool,
}

/// One absolutely positioned box in its containing block (§10.3.7, §10.3.8, §10.6.4, §10.6.5,
/// css-position-3 §4-§5), with anchor positioning (css-anchor-position-1): its anchors, then
/// position fallback (§5: "When a positioned box ... overflows its inset-modified containing
/// block, and has more than one position option in its position options list, it determines
/// position fallback styles to attempt to find an option that avoids overflow") and
/// position-visibility (§6).
fn layout_absolute<S: StyleSource>(tree: &BoxTree<S>, e: &OutOfFlow, cb: &ContainingBlock, map: Option<&Anchors>) -> (ChildFragment, Vec<OutOfFlow>) {
    let id = e.node;
    let style = tree.style(id);
    let node = tree.node(id);
    if !uses_anchors(style) {
        node.force_hidden.set(false);
        let p = place_one(tree, e, cb, style, &Anchoring::default());
        return (p.child, p.up);
    }
    let base = Anchoring::resolve(tree, id, style, cb, map);
    let order = style.position_try_order();
    let mut chosen = place_one(tree, e, cb, style, &base);
    let mut chosen_missing = base.missing;
    let mut chosen_hidden = base.anchor_hidden;
    if !chosen.fits || order != PositionTryOrder::Normal {
        let options = style.position_try_options();
        if !options.is_empty() {
            // "Together with the fallback base styles, these options form the position options
            // list"; with position-try-order, "Stably sort the position options list according
            // to this size, with the largest coming first".
            let mut list: Vec<(&S, Anchoring)> = std::iter::once((style, base))
                .chain(options.iter().take(MAX_POSITION_OPTIONS).map(|o| (o, Anchoring::resolve(tree, id, o, cb, map))))
                .collect();
            if order != PositionTryOrder::Normal {
                let inline_is_width = cb.wm.is_horizontal();
                list.sort_by_key(|(s, a)| {
                    let m = imcb_size(*s, cb, a);
                    std::cmp::Reverse(match order {
                        PositionTryOrder::MostInlineSize => m.inline,
                        PositionTryOrder::MostBlockSize => m.block,
                        PositionTryOrder::MostWidth if inline_is_width => m.inline,
                        PositionTryOrder::MostWidth => m.block,
                        PositionTryOrder::MostHeight if inline_is_width => m.block,
                        PositionTryOrder::MostHeight => m.inline,
                        PositionTryOrder::Normal => Au::ZERO,
                    })
                });
            }
            // "For each option ... if el rect is not fully contained within cb rect,
            // continue ... Otherwise, return el's new styles"; with none that fits, "return
            // current styles": the first of the list.
            let mut picked = None;
            for (s, a) in &list {
                let p = place_one(tree, e, cb, *s, a);
                if p.fits {
                    picked = Some((p, a.missing, a.anchor_hidden));
                    break;
                }
            }
            (chosen, chosen_missing, chosen_hidden) = match picked {
                Some(p) => p,
                None => {
                    // Laid out again so the box's side data is that of the one kept.
                    let (s, a) = &list[0];
                    (place_one(tree, e, cb, *s, a), a.missing, a.anchor_hidden)
                }
            };
        }
    }
    // position-visibility (§6): "anchors-valid: If any of the box's required anchor references
    // do not resolve to a target anchor element, the box's visibility property computes to
    // force-hidden"; "anchors-visible: If the box has a default anchor box but that anchor box
    // is invisible"; "no-overflow: If the box overflows its inset-modified containing block".
    let vis = style.position_visibility();
    let hidden = (vis.anchors_valid && chosen_missing) || (vis.anchors_visible && chosen_hidden) || (vis.no_overflow && !chosen.fits);
    node.force_hidden.set(hidden);
    (chosen.child, chosen.up)
}

/// The insets of `s` in the (area of the) containing block, by its logical sides, with
/// `anchor()` resolved; and that containing block, from the padding box's start corner.
fn insets_in<S: StyleSource>(s: &S, cb: &ContainingBlock, a: &Anchoring) -> (LogicalSides<Option<Au>>, LogicalRect) {
    let wm = cb.wm;
    let frame = a.area.unwrap_or(LogicalRect::new(LogicalVec::new(Au::ZERO, Au::ZERO), cb.padding_size));
    let (ci, cbk) = (frame.size.inline, frame.size.block);
    let ins = LogicalSides::from_physical(&s.inset(), wm);
    let pick = |anch: Option<Option<Au>>, own: crate::style::Inset, base: Au| anch.unwrap_or_else(|| own.resolve(Some(base)));
    let mut v = LogicalSides::new(
        pick(a.insets.inline_start, ins.inline_start, ci),
        pick(a.insets.inline_end, ins.inline_end, ci),
        pick(a.insets.block_start, ins.block_start, cbk),
        pick(a.insets.block_end, ins.block_end, cbk),
    );
    if a.zero_auto.0 {
        v.inline_start = Some(v.inline_start.unwrap_or_default());
        v.inline_end = Some(v.inline_end.unwrap_or_default());
    }
    if a.zero_auto.1 {
        v.block_start = Some(v.block_start.unwrap_or_default());
        v.block_end = Some(v.block_end.unwrap_or_default());
    }
    (v, frame)
}

/// The inset-modified containing block's size with auto insets as zero (§5.2
/// position-try-order: "find the inset-modified containing block size that results from
/// those styles (treating auto inset values as zero)").
fn imcb_size<S: StyleSource>(s: &S, cb: &ContainingBlock, a: &Anchoring) -> LogicalSize {
    let (v, f) = insets_in(s, cb, a);
    LogicalSize::new(
        f.size.inline - v.inline_start.unwrap_or_default() - v.inline_end.unwrap_or_default(),
        f.size.block - v.block_start.unwrap_or_default() - v.block_end.unwrap_or_default(),
    )
}

/// Place one absolutely positioned box with the style `style` (its own, or a position option)
/// and what its anchors change (`anch`).
fn place_one<S: StyleSource>(tree: &BoxTree<S>, e: &OutOfFlow, cb: &ContainingBlock, style: &S, anch: &Anchoring) -> Placed {
    let id = e.node;
    let wm = cb.wm;
    let phys_size = cb.padding_size.to_physical(wm);

    // The insets in the containing block's logical sides; percentages against its size in
    // that axis (css-position-3 §3.1). With a position-area, the containing block is its area.
    let (ins, frame) = insets_in(style, cb, anch);
    let ci = frame.size.inline;
    let cbk = frame.size.block;
    let mut is = ins.inline_start;
    let mut ie = ins.inline_end;
    let mut bs = ins.block_start;
    let mut be = ins.block_end;

    // The static position (§10.3.7): "if the 'direction' property of the element establishing
    // the static-position containing block is 'ltr' set 'left' to the static position ...;
    // otherwise, set 'right' to the static position". Generalised per physical axis: the
    // static point is the hypothetical box's start corner in its own writing mode, so where
    // that start is the containing block's end, the point gives the end inset. (With a
    // position-area no inset is auto.)
    let p = PhysicalPoint::new(e.point.x - cb.origin.x, e.point.y - cb.origin.y);
    let sp = LogicalRect::from_physical(PhysicalRect::new(p.x, p.y, Au::ZERO, Au::ZERO), wm, phys_size).start;
    let inline_is_x = wm.is_horizontal();
    let mut js = style.justify_self();
    let mut als = style.align_self();
    // A position-area's alignment for `normal` (§3.1.3): "However, if only one inset property
    // in the relevant axis is auto, the default alignment is instead towards the edge with the
    // non-auto inset; and this is an unsafe alignment."
    let spec = LogicalSides::from_physical(&style.inset(), wm);
    let auto = |a: Option<Option<Au>>, own: crate::style::Inset| a.map_or(own == crate::style::Inset::Auto, |v| v.is_none());
    let auto_i = (auto(anch.insets.inline_start, spec.inline_start), auto(anch.insets.inline_end, spec.inline_end));
    let auto_b = (auto(anch.insets.block_start, spec.block_start), auto(anch.insets.block_end, spec.block_end));
    for (a, normal, autos, force) in [(&mut js, anch.normal.0, auto_i, anch.force.0), (&mut als, anch.normal.1, auto_b, anch.force.1)] {
        if force {
            *a = SelfAlignment { position: SelfPosition::Center, safety: a.safety };
            continue;
        }
        if !matches!(a.position, SelfPosition::Normal | SelfPosition::Auto) {
            continue;
        }
        if let Some(n) = normal {
            *a = match autos {
                (true, false) => SelfAlignment { position: SelfPosition::End, safety: AlignSafety::Unsafe },
                (false, true) => SelfAlignment { position: SelfPosition::Start, safety: AlignSafety::Unsafe },
                _ => n,
            };
        }
    }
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
    let mut bm = BoxModel::resolve(style, wm, Some(ci));
    // anchor-size() in the margins (invalid: 0).
    for (side, v) in [
        (&mut bm.margin.inline_start, anch.margins.inline_start),
        (&mut bm.margin.inline_end, anch.margins.inline_end),
        (&mut bm.margin.block_start, anch.margins.block_start),
        (&mut bm.margin.block_end, anch.margins.block_end),
    ] {
        if let Some(v) = v {
            *side = Some(v.unwrap_or_default());
        }
    }
    // position-area, anchor-center: auto margins are zero.
    if anch.zero_auto.0 {
        bm.margin.inline_start = Some(bm.margin.inline_start.unwrap_or_default());
        bm.margin.inline_end = Some(bm.margin.inline_end.unwrap_or_default());
    }
    if anch.zero_auto.1 {
        bm.margin.block_start = Some(bm.margin.block_start.unwrap_or_default());
        bm.margin.block_end = Some(bm.margin.block_end.unwrap_or_default());
    }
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
    let stretch_i = both_i && !orthogonal && stretches(js);
    let stretch_b = both_b && !orthogonal && stretches(als);
    let space = ConstraintSpace {
        writing_mode: wm,
        available_inline: avail_i,
        available_block: Some(avail_b),
        percentage_inline: Some(ci),
        percentage_block: Some(cbk),
        inline_sizing: if stretch_i { InlineSizing::Stretch } else { InlineSizing::ShrinkToFit },
        establishes_bfc: true,
        stretch_margins_adjoin: (false, false),
        initial_containing_block: cb.icb,
        trim: (false, false),
    };
    // Sizes other than the box's own (a position option's, `anchor-size()`): imposed.
    let own_sizes = std::ptr::eq(style, tree.style(id)) && anch.sizes.is_none() && anch.margins == LogicalSides::new(None, None, None, None);
    let mut block_given = true;
    let mut r = if own_sizes || orthogonal {
        layout_block_level(tree, id, &space)
    } else {
        let (r, given) = layout_with_sizes(tree, id, style, anch, &space, &bm, stretch_i, stretch_b, avail_i, avail_b);
        block_given = given;
        r
    };
    let sizing = LogicalSizing::from_style(style, wm);
    if own_sizes {
        // A replaced box stretched in the inline axis (`justify-self: stretch`): the
        // stretch-fit size within its min and max, auto margins as zero (§4.3).
        if replaced && both_i && !orthogonal && js.position == SelfPosition::Stretch && matches!(sizing.inline, Size::Auto) {
            let bp = bm.border_padding_inline();
            let edge = |sz: Size| sz.length_percentage().and_then(|lp| lp.resolve(Some(ci))).map(|v| crate::sizing::to_border_box(v, bp, style.box_sizing()));
            let lo = edge(sizing.min_inline).unwrap_or(bp).max(bp);
            let hi = edge(sizing.max_inline).unwrap_or(Au::MAX).max(lo);
            let margins = bm.margin.inline_start.unwrap_or_default() + bm.margin.inline_end.unwrap_or_default();
            let target = clamp(avail_i - margins, lo, hi);
            if target != r.fragment.size_in(wm).inline {
                r = layout_overridden(tree, id, &space, &SizeOverride { inline: Some(target), ..SizeOverride::NONE });
                tree.node(id).reusable.set(false);
            }
        }

        // Block size (§10.6.4 rule 5): "'height' is auto, 'top' and 'bottom' are not auto,
        // then 'auto' values for 'margin-top' and 'margin-bottom' are set to 0 and solve for
        // 'height'", then min/max (§10.7: "the rules above are applied again" with the limit as
        // 'height', which makes none of the three auto, so auto margins take the rest).
        if stretch_b {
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
                    // The cache still holds the other layout; this one wrote the tree's side
                    // data.
                    tree.node(id).reusable.set(false);
                }
            }
        }
    }
    let size = r.fragment.size_in(wm);

    // Inline margins: the layout solved them (auto margins zero with an auto inset,
    // §10.3.7 "set auto values for 'margin-left' and 'margin-right' to 0"; between two
    // insets the stretch rules). A box sized fit-content between two insets (an orthogonal
    // one, a replaced one, any with a self-alignment other than normal or stretch, any whose
    // size was imposed) has its margins solved here (css-position-3 §4.4): "if in the inline
    // axis the remaining space is negative and both margins are auto, the start margin
    // resolves to zero" (css-position-3 §5.2).
    let (ms, me) = if both_i && (!stretch_i || !own_sizes) {
        solve_inline_margins(avail_i, size.inline, bm.margin.inline_start, bm.margin.inline_end)
    } else if !own_sizes {
        (bm.margin.inline_start.unwrap_or_default(), bm.margin.inline_end.unwrap_or_default())
    } else {
        (r.margin.inline_start, r.margin.inline_end)
    };
    // With both insets and no auto margin, the margin box is aligned in the inset-modified
    // containing block (§4.5).
    let align_i = match (both_i, bm.margin.inline_start, bm.margin.inline_end) {
        (true, Some(a), Some(b)) => {
            let outer = size.inline + a + b;
            align_in(js, avail_i - outer, true, wm, style.writing_mode(), (anch.center.0, anch.keep_in_cb.0), (frame.start.inline, is.unwrap_or_default()), outer, cb.padding_size.inline)
        }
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
        (true, Some(a), Some(b)) => {
            let outer = size.block + a + b;
            align_in(als, avail_b - outer, false, wm, style.writing_mode(), (anch.center.1, anch.keep_in_cb.1), (frame.start.block, bs.unwrap_or_default()), outer, cb.padding_size.block)
        }
        _ => Au::ZERO,
    };
    let pos_b = match bs {
        Some(s) => s + mbs + align_b,
        None => cbk - be.unwrap_or_default() - mbe - size.block,
    };
    // Whether the margin box stays in the inset-modified containing block (position fallback,
    // position-visibility).
    let inside = |pos: Au, a: Au, b: Au, len: Au, s: Option<Au>, e: Option<Au>, whole: Au| pos - a >= s.unwrap_or_default() && pos + len + b <= whole - e.unwrap_or_default();
    let fits = inside(pos_i, ms, me, size.inline, is, ie, ci) && inside(pos_b, mbs, mbe, size.block, bs, be, cbk);
    // Into the whole containing block (from a position-area's area).
    let pos_i = pos_i + frame.start.inline;
    let pos_b = pos_b + frame.start.block;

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
    Placed { child, up, fits }
}

/// The offset of the margin box (`outer` long) from the start of the inset-modified
/// containing block, with `free` the space left there: self-alignment (`self_offset`), or
/// anchor-center over the center in `anchored.0` (from the start of the area). The
/// inset-modified containing block starts at `at.1` in the area of a position-area, which
/// starts at `at.0` in the containing block, `cb_len` long. With `anchored.1` (position-area, anchor-center), a box that
/// overflows the inset-modified containing block by default "will shift to stay within its
/// original containing block".
#[allow(clippy::too_many_arguments)]
fn align_in(a: SelfAlignment, free: Au, inline: bool, wm: WritingMode, own: WritingMode, anchored: (Option<Au>, bool), at: (Au, Au), outer: Au, cb_len: Au) -> Au {
    let (center, keep_in_cb) = anchored;
    let (area_start, imcb_in_area) = at;
    if !keep_in_cb && center.is_none() {
        return self_offset(a, free, inline, wm, own);
    }
    let off = match center {
        // "it is centered (insofar as possible) over the default anchor box"
        Some(c) if a.position == SelfPosition::Center => c - outer / 2 - imcb_in_area,
        _ => self_offset(SelfAlignment { safety: AlignSafety::Unsafe, ..a }, free, inline, wm, own),
    };
    match a.safety {
        AlignSafety::Unsafe => return off,
        AlignSafety::Safe => return if free < Au::ZERO { Au::ZERO } else { off },
        AlignSafety::Default => {}
    }
    let imcb_len = free + outer;
    if off >= Au::ZERO && off + outer <= imcb_len {
        return off;
    }
    // Within the original containing block (or the inset-modified one where that reaches
    // further), in the containing block's frame.
    let imcb_start = area_start + imcb_in_area;
    let lo = Au::ZERO.min(imcb_start);
    let hi = cb_len.max(imcb_start + imcb_len) - outer;
    (imcb_start + off).min(hi).max(lo) - imcb_start
}

/// Lay out a box whose sizing properties are not its own (a position option's, or with
/// `anchor-size()` resolved): its border-box size worked out here from those values
/// (css-sizing-3 §4-§5, css-position-3 §4.3) and imposed. Returns the result and whether its
/// block size is given (not stretched into the inset-modified containing block, where auto
/// margins take nothing).
#[allow(clippy::too_many_arguments)]
fn layout_with_sizes<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    style: &S,
    anch: &Anchoring,
    space: &ConstraintSpace,
    bm: &BoxModel,
    stretch_i: bool,
    stretch_b: bool,
    avail_i: Au,
    avail_b: Au,
) -> (crate::block::LayoutResult, bool) {
    use crate::sizing::to_border_box;
    let wm = space.writing_mode;
    let ci = space.percentage_inline.unwrap_or_default();
    let cbk = space.percentage_block.unwrap_or_default();
    let sizes = anch.sizes.unwrap_or([style.width(), style.height(), style.min_width(), style.min_height(), style.max_width(), style.max_height()]);
    // Width is the inline axis in a horizontal containing block.
    let (pi, pb, mini, minb, maxi, maxb) = if wm.is_horizontal() {
        (sizes[0], sizes[1], sizes[2], sizes[3], sizes[4], sizes[5])
    } else {
        (sizes[1], sizes[0], sizes[3], sizes[2], sizes[5], sizes[4])
    };
    let bsz = style.box_sizing();
    let (bpi, bpb) = (bm.border_padding_inline(), bm.border_padding_block());
    let lp = |sz: Size, base: Au, bp: Au| sz.length_percentage().and_then(|v| v.resolve(Some(base))).map(|v| to_border_box(v, bp, bsz));
    let margins_i = bm.margin.inline_start.unwrap_or_default() + bm.margin.inline_end.unwrap_or_default();
    let margins_b = bm.margin.block_start.unwrap_or_default() + bm.margin.block_end.unwrap_or_default();
    // Inline: a length, a content keyword, or auto (stretch-fit between two insets with a
    // stretching alignment, fit-content otherwise).
    let content = || crate::sizing::intrinsic_content_sizes(tree, id);
    let lo_i = lp(mini, ci, bpi).unwrap_or(bpi).max(bpi);
    let hi_i = lp(maxi, ci, bpi).unwrap_or(Au::MAX).max(lo_i);
    let room = avail_i - margins_i;
    let fit = |avail: Au| content().shrink_to_fit((avail - bpi).non_negative()) + bpi;
    let pref_i = match pi {
        Size::MinContent => content().min_content + bpi,
        Size::MaxContent => content().max_content + bpi,
        Size::FitContent(Some(v)) => fit(v.resolve(Some(ci)).map_or(room, |v| v + bpi).min(room)),
        Size::Stretch => room,
        Size::Auto | Size::None if stretch_i => room,
        Size::Auto | Size::None | Size::FitContent(None) => fit(room),
        other => lp(other, ci, bpi).unwrap_or_else(|| fit(room)),
    };
    let inline = clamp(pref_i, lo_i, hi_i);
    // Block: a length, stretch-fit between two insets, or the content's.
    let lo_b = lp(minb, cbk, bpb).unwrap_or(bpb).max(bpb);
    let hi_b = lp(maxb, cbk, bpb).unwrap_or(Au::MAX).max(lo_b);
    let stretch = avail_b - margins_b;
    let pref_b = match pb {
        Size::Stretch => Some(stretch),
        Size::Auto | Size::None if stretch_b => Some(stretch),
        other => lp(other, cbk, bpb),
    };
    let mut given = true;
    let r = match pref_b {
        Some(b) => {
            let b = clamp(b, lo_b, hi_b);
            given = b != stretch || !matches!(pb, Size::Auto | Size::None | Size::Stretch);
            layout_overridden(tree, id, space, &SizeOverride { inline: Some(inline), block: Some(b), own_block_from_content: false })
        }
        None => {
            let r = layout_overridden(tree, id, space, &SizeOverride { inline: Some(inline), block: None, own_block_from_content: true });
            let h = r.fragment.size_in(wm).block;
            let b = clamp(h, lo_b, hi_b);
            if b == h {
                r
            } else {
                layout_overridden(tree, id, space, &SizeOverride { inline: Some(inline), block: Some(b), own_block_from_content: false })
            }
        }
    };
    // The cache keeps the layout at these sizes; the box's own is another.
    tree.node(id).reusable.set(false);
    (r, given)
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
        let kids: &[ChildFragment] = children;
        let anchors = || {
            let frame = Frame { wm, start: LogicalVec::new(padding.inline_start, padding.block_start), padding: cb.padding_size.to_physical(wm) };
            AnchorMap::build(tree, kids, frame, None)
        };
        let cell = std::cell::OnceCell::new();
        let base: AnchorBase = (&cell, &anchors, PhysicalPoint::new(Au::ZERO, Au::ZERO));
        let (placed, up) = place_in_containing_block_with(tree, entries, &cb, crate::contain::contains_fixed(tree, id), Some(base));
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
