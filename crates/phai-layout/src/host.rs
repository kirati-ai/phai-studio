//! Boxes the host lays out itself.
//!
//! A host that brings its own layout engine (Phai Browser's Servo, while phai-layout takes over
//! one formatting context at a time: docs/layout-bridge.md in phai-browser) builds a tree whose
//! container is laid out here and whose children are *foreign*: boxes with a style but no
//! content of their own in this tree. For a foreign box, layout asks the host, as Taffy's
//! `compute_child_layout` does for its hosts:
//!
//! - its min-content and max-content inline sizes (`LayoutHost::intrinsic_sizes`), wherever
//!   phai-layout needs content sizes (an `auto` flex basis, the automatic minimum size, a
//!   fit-content width);
//! - its content block size and baselines once its inline size and, when known, its block
//!   size are fixed (`LayoutHost::layout`).
//!
//! Everything else about the box (its margins, border, padding, sizing properties, where it
//! goes) is phai-layout's, read from its style as for any other box. The host lays out what is
//! inside it and keeps that result: the fragment phai-layout gives back has the box's size and
//! no children.
//!
//! The host is lent to layout for the length of a call (`with_layout_host`), so it may borrow
//! anything it needs (the host engine's layout context): nothing of it is kept.

use std::cell::RefCell;
use std::sync::Arc;

use crate::block::{resolve_block_constraints, resolve_inline_size, CollapsedMargin, LayoutResult, SizeOverride};
use crate::constraint::ConstraintSpace;
use crate::fragment::Fragment;
use crate::geom::{Au, LogicalSides, LogicalSize, WritingMode};
use crate::sizing::{clamp, BoxModel, IntrinsicSizes, LogicalSizing};
use crate::style::StyleSource;
use crate::tree::{BoxTree, NodeId};

/// What a foreign box is laid out under, in its own writing mode's axes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HostLayoutInput {
    /// The box's own writing mode.
    pub writing_mode: WritingMode,
    /// The used inline size of its content box.
    pub inline_size: Au,
    /// The used block size of its content box, when it is already fixed (a stretched flex
    /// item, a column flex item's main size, a definite `height`).
    pub block_size: Option<Au>,
    /// When `block_size` is `None`: the bounds the content block size will be clamped to
    /// (content box; `Au::MAX` for none).
    pub min_block_size: Au,
    pub max_block_size: Au,
    /// The space phai-layout laid the box out in (its containing block's axes): what its
    /// percentages resolve against.
    pub space: ConstraintSpace,
}

/// What the host found.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HostLayoutOutput {
    /// The block size of the content (before `min_block_size`/`max_block_size`; ignored when
    /// `block_size` was given).
    pub content_block_size: Au,
    /// Baselines from the content box's block-start edge, in the box's own block axis.
    pub first_baseline: Option<Au>,
    pub last_baseline: Option<Au>,
}

/// The host's side of foreign boxes.
pub trait LayoutHost {
    /// The box's min-content and max-content content-box sizes in its own inline axis.
    fn intrinsic_sizes(&self, node: NodeId) -> IntrinsicSizes;
    /// The same with `cb_block` as the containing block's definite block size, the base of the
    /// box's own percentage block sizes (a grid item in rows of fixed sizes, css-grid-2 §12.1).
    /// Not kept by phai-layout. By default as `intrinsic_sizes`.
    fn intrinsic_sizes_in(&self, node: NodeId, cb_block: Au) -> IntrinsicSizes {
        let _ = cb_block;
        self.intrinsic_sizes(node)
    }
    /// Whether the box's content sizes may change with its containing block's block size (a
    /// percentage height inside it, an aspect ratio carrying it): a grid sizes its columns
    /// again once its rows are known only when an item's may (css-grid-2 §12.1 step 3, WPT
    /// grid-item-inline-contribution-003/005). By default no.
    fn sizes_depend_on_block(&self, node: NodeId) -> bool {
        let _ = node;
        false
    }
    /// Lay out what is inside the box under `input`. The host keeps the result: phai-layout
    /// may call this more than once for a box (measuring, then the final layout) and gives
    /// back only sizes, so the host matches its kept results to the final fragment's size.
    fn layout(&self, node: NodeId, input: &HostLayoutInput) -> HostLayoutOutput;
    /// The fewest layouts worth telling [`LayoutHost::prepare`] about at once: below it phai-layout
    /// does not work out what it would ask (a host that lays them out on several threads gains
    /// nothing from a handful, and the asking costs). `usize::MAX`, the default: never.
    fn prepare_from(&self) -> usize {
        usize::MAX
    }
    /// The layouts phai-layout is about to ask for, none depending on another's result (a flex
    /// container's items at their used main sizes, css-flexbox-1 §9.4 step 7): the host may lay
    /// them out at once, on several threads, and keep the results, so the `layout` calls that
    /// follow (with these very inputs, in any order, some perhaps not at all) find them done.
    /// A box comes at most once. Nothing is done by default.
    fn prepare(&self, _requests: &[(NodeId, HostLayoutInput)]) {}
}

type HostPtr = *const (dyn LayoutHost + 'static);

thread_local! {
    /// The hosts lent to layout, innermost last, with the tree each is for: a host's layout
    /// of a foreign box may itself lay out another tree with another host.
    static HOSTS: RefCell<Vec<(usize, HostPtr)>> = const { RefCell::new(Vec::new()) };
}

/// Run `f` (a layout of `tree`) with `host` answering for the tree's foreign boxes. Without a
/// host, a foreign box is laid out as an empty box.
pub fn with_layout_host<S: StyleSource, R>(tree: &BoxTree<S>, host: &dyn LayoutHost, f: impl FnOnce() -> R) -> R {
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            HOSTS.with(|h| {
                h.borrow_mut().pop();
            });
        }
    }
    let ptr: *const (dyn LayoutHost + '_) = host;
    // SAFETY: only the lifetime is erased. The pointer is in `HOSTS` only while this call
    // runs (`Pop` takes it out on return and on unwinding), and `host` outlives the call.
    let ptr: HostPtr = unsafe { std::mem::transmute::<*const (dyn LayoutHost + '_), HostPtr>(ptr) };
    HOSTS.with(|h| h.borrow_mut().push((tree_key(tree), ptr)));
    let _pop = Pop;
    f()
}

fn tree_key<S: StyleSource>(tree: &BoxTree<S>) -> usize {
    tree as *const BoxTree<S> as usize
}

/// Call `f` with the host lent for `tree`, if there is one. The registry is not borrowed while
/// `f` runs, so the host may lay out other trees.
fn with_host<S: StyleSource, R>(tree: &BoxTree<S>, f: impl FnOnce(&dyn LayoutHost) -> R) -> Option<R> {
    let key = tree_key(tree);
    let ptr = HOSTS.with(|h| h.borrow().iter().rev().find(|(k, _)| *k == key).map(|(_, p)| *p))?;
    // SAFETY: the pointer is in `HOSTS` only while `with_layout_host` for it runs, which is
    // still on the stack here (this is called from inside its `f`).
    Some(f(unsafe { &*ptr }))
}

/// A foreign box's content sizes (sizing.rs, `intrinsic_content_sizes`): the host's, or zero.
pub(crate) fn foreign_intrinsic_sizes<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> IntrinsicSizes {
    with_host(tree, |h| h.intrinsic_sizes(id)).unwrap_or(IntrinsicSizes::ZERO)
}

/// A foreign box's content sizes with `cb_block` as its containing block's block size.
pub(crate) fn foreign_intrinsic_sizes_in<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, cb_block: Au) -> IntrinsicSizes {
    with_host(tree, |h| h.intrinsic_sizes_in(id, cb_block)).unwrap_or(IntrinsicSizes::ZERO)
}

/// `LayoutHost::sizes_depend_on_block` for a foreign box (no when there is no host).
pub(crate) fn foreign_sizes_depend_on_block<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    with_host(tree, |h| h.sizes_depend_on_block(id)).unwrap_or(false)
}

/// Lay out a foreign box: its sizes from its style and `ov` as for a block container (CSS 2.2
/// §10.3.3, §10.6.3; `stretch` and `fit-content` from the containing block), its content's
/// block size and baselines from the host.
pub(crate) fn layout_foreign<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> LayoutResult {
    layout_foreign_with(tree, id, space, ov, |input| with_host(tree, |h| h.layout(id, input)).unwrap_or_default())
}

/// Tell the host the layouts of foreign boxes about to be asked for, each under `space` and its
/// imposed sizes (`LayoutHost::prepare`): only those not kept already, and only when there are
/// as many as the host takes (`LayoutHost::prepare_from`, and two at least).
pub(crate) fn prepare_foreign<S: StyleSource>(tree: &BoxTree<S>, space: &ConstraintSpace, requests: &[(NodeId, SizeOverride)]) {
    with_host(tree, |h| {
        let from = h.prepare_from().max(2);
        if requests.len() < from {
            return;
        }
        let mut inputs = Vec::with_capacity(requests.len());
        for (id, ov) in requests {
            let node = tree.node(*id);
            if !node.foreign || node.cache.has(space, ov) {
                continue;
            }
            // The input `layout_foreign` would give the host, found without asking it.
            let mut input = None;
            layout_foreign_with(tree, *id, space, ov, |i| {
                input = Some(*i);
                HostLayoutOutput::default()
            });
            if let Some(i) = input {
                inputs.push((*id, i));
            }
        }
        if inputs.len() >= from {
            h.prepare(&inputs);
        }
    });
}

/// `layout_foreign` with `ask` standing for the host's layout of what is inside the box.
fn layout_foreign_with<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    ov: &SizeOverride,
    ask: impl FnOnce(&HostLayoutInput) -> HostLayoutOutput,
) -> LayoutResult {
    let style = tree.style(id);
    let cb_wm = space.writing_mode;
    let own_wm = style.writing_mode();
    let orthogonal = own_wm.is_orthogonal_to(cb_wm);
    let bm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    let sizing = LogicalSizing::from_style(style, cb_wm);
    let (bp_inline, bp_block) = (bm.border_padding_inline(), bm.border_padding_block());
    let margin_bs = bm.margin.block_start.unwrap_or_default();
    let margin_be = bm.margin.block_end.unwrap_or_default();

    // Sizes in the containing block's axes: (inline border box, inline margins), and the
    // block axis's (preferred, min, max) border-box constraints.
    let (cb_inline, ms, me, cb_block) = if !orthogonal {
        let (inline_bb, ms, me) = resolve_inline_size(tree, id, &sizing, &bm, space);
        let inline_bb = ov.inline.map_or(inline_bb, |v| v.max(bp_inline));
        // A block size the parent imposes (a stretched grid item) on a box with an auto inline
        // size and a ratio gives the inline size through it: "the used value for width is
        // ... (used height) * (intrinsic ratio)" (CSS 2 §10.3.2), the stretched size being
        // definite (css-align-3 §6.2 "stretch", css-sizing-4 §5.1 transferred sizes), within
        // its min and max inline sizes.
        // The block size the ratio carries: imposed by the parent, else the box's own when its
        // style makes it definite (`height: 100%` of a grid area: WPT grid aspect-ratio-001).
        // Within its min and max block sizes (WPT grid-automatic-minimum-intrinsic-aspect-ratio-001:
        // `height: 25px; min-height: 30px` is 30 px tall).
        let own_block = ov.block.or_else(|| {
            let (pref, lo, hi) = resolve_block_constraints(style, &sizing, &bm, space);
            pref.map(|v| clamp(v, lo, hi.max(lo)))
        });
        let inline_bb = match (ov.inline, own_block, sizing.inline) {
            (None, Some(block), crate::style::Size::Auto) => {
                let natural = match tree.kind(id) {
                    crate::tree::NodeKind::Replaced(n) => n.effective_ratio(),
                    _ => None,
                };
                match crate::sizing::used_aspect_ratio(style.aspect_ratio(), natural) {
                    Some(r) => {
                        let border_box = matches!(
                            crate::sizing::ratio_box_sizing(style.aspect_ratio(), natural, style.box_sizing()),
                            crate::style::BoxSizing::BorderBox
                        );
                        let block = block.max(bp_block);
                        let v = if border_box {
                            crate::sizing::ratio_inline_from_block(block, r, cb_wm)
                        } else {
                            crate::sizing::ratio_inline_from_block(block - bp_block, r, cb_wm) + bp_inline
                        };
                        let edge = |sz: crate::style::Size| {
                            sz.length_percentage()
                                .and_then(|lp| lp.resolve(space.percentage_inline))
                                .map(|v| crate::sizing::to_border_box(v, bp_inline, style.box_sizing()))
                        };
                        let lo = edge(sizing.min_inline).unwrap_or(bp_inline);
                        let hi = edge(sizing.max_inline).unwrap_or(Au::MAX);
                        clamp(v, lo, hi).max(bp_inline)
                    },
                    None => inline_bb,
                }
            },
            _ => inline_bb,
        };
        let c = resolve_block_constraints(style, &sizing, &bm, space);
        (Some(inline_bb), ms, me, ov.block_constraints(c, bp_block))
    } else {
        // An orthogonal box (css-writing-modes-4 §7.3): its own inline axis is the containing
        // block's block axis, sized from its style there or fit to its content within the
        // space there is (the containing block's block size, else the initial containing
        // block's). Its own block axis is the containing block's inline axis: imposed, fixed
        // by its style, or its content's.
        let ms = bm.margin.inline_start.unwrap_or_default();
        let me = bm.margin.inline_end.unwrap_or_default();
        let (pref, min, max) = ov.block_constraints(resolve_block_constraints(style, &sizing, &bm, space), bp_block);
        let own_inline = match pref {
            Some(v) => clamp(v, min, max).max(bp_block),
            None => {
                let avail = space.available_block.unwrap_or_else(|| space.icb_block_extent());
                let stretch = (avail - margin_bs - margin_be).max(bp_block);
                let fit = foreign_intrinsic_sizes(tree, id).plus(bp_block).shrink_to_fit(stretch);
                clamp(fit, min, max).max(bp_block)
            }
        };
        let fixed = ov.inline.or_else(|| {
            sizing.inline.length_percentage().and_then(|lp| lp.resolve(space.percentage_inline)).map(|v| crate::sizing::to_border_box(v, bp_inline, style.box_sizing()))
        });
        let cb_block = (Some(own_inline), own_inline, own_inline);
        // An auto size in its own block axis comes from its own inline size through an aspect
        // ratio (css-sizing-4 §5.1), in the box `box-sizing` names.
        let cb_inline = fixed.map(|v| v.max(bp_inline)).or_else(|| {
            let natural = match tree.kind(id) {
                crate::tree::NodeKind::Replaced(n) => n.effective_ratio(),
                _ => None,
            };
            let r = crate::sizing::used_aspect_ratio(style.aspect_ratio(), natural)?;
            Some(match crate::sizing::ratio_box_sizing(style.aspect_ratio(), natural, style.box_sizing()) {
                crate::style::BoxSizing::ContentBox => crate::sizing::ratio_inline_from_block(own_inline - bp_block, r, cb_wm) + bp_inline,
                crate::style::BoxSizing::BorderBox => crate::sizing::ratio_inline_from_block(own_inline, r, cb_wm).max(bp_inline),
            })
        });
        (cb_inline, ms, me, cb_block)
    };

    // The same in the box's own axes, content box.
    let border_own = bm.border.convert(cb_wm, own_wm);
    let padding_own = bm.padding.convert(cb_wm, own_wm);
    let bp_own = bm.border_padding().convert(cb_wm, own_wm);
    let (own_bp_inline, own_bp_block) = (bp_own.inline_sum(), bp_own.block_sum());
    let (own_inline_bb, own_block) = if !orthogonal {
        let (pref, min, max) = cb_block;
        let inline_bb = cb_inline.unwrap_or(bp_inline);
        // aspect-ratio (css-sizing-4 §5.1): an auto block size comes from the inline size
        // through the ratio, in the box `box-sizing` names.
        let pref = pref.or_else(|| {
            let natural = match tree.kind(id) {
                crate::tree::NodeKind::Replaced(n) => n.effective_ratio(),
                _ => None,
            };
            let r = crate::sizing::used_aspect_ratio(style.aspect_ratio(), natural)?;
            Some(match crate::sizing::ratio_box_sizing(style.aspect_ratio(), natural, style.box_sizing()) {
                crate::style::BoxSizing::ContentBox => crate::sizing::ratio_block_from_inline(inline_bb - bp_inline, r, cb_wm) + bp_block,
                crate::style::BoxSizing::BorderBox => crate::sizing::ratio_block_from_inline(inline_bb, r, cb_wm).max(bp_block),
            })
        });
        (inline_bb, (pref.map(|p| clamp(p, min, max).max(bp_block)), min, max))
    } else {
        // Its own block axis is the containing block's inline axis: `min-width`/`max-width`
        // there bound it too (css-writing-modes-4 §7.3: an orthogonal box's sizes are its
        // style's in the physical axes, its min and max with them).
        let edge = |sz: crate::style::Size| {
            sz.length_percentage()
                .and_then(|lp| lp.resolve(space.percentage_inline))
                .map(|v| crate::sizing::to_border_box(v, bp_inline, style.box_sizing()))
        };
        let lo = edge(sizing.min_inline).unwrap_or(bp_inline).max(bp_inline);
        let hi = edge(sizing.max_inline).unwrap_or(Au::MAX).max(lo);
        (cb_block.0.unwrap_or(bp_block), (cb_inline.map(|v| clamp(v, lo, hi)), lo, hi))
    };
    let (block_fixed, block_min, block_max) = own_block;
    let content = |v: Au| (v - own_bp_block).non_negative();
    let input = HostLayoutInput {
        writing_mode: own_wm,
        inline_size: (own_inline_bb - own_bp_inline).non_negative(),
        block_size: block_fixed.map(content),
        min_block_size: content(block_min),
        max_block_size: if block_max == Au::MAX { Au::MAX } else { content(block_max) },
        space: *space,
    };
    let out = ask(&input);
    let own_block_bb = match block_fixed {
        Some(b) => b,
        None => clamp(out.content_block_size + own_bp_block, block_min, block_max).max(own_bp_block),
    };
    let fragment = Fragment {
        node: id,
        writing_mode: own_wm,
        size: LogicalSize::new(own_inline_bb, own_block_bb),
        border: border_own,
        padding: padding_own,
        children: Vec::new(),
        first_baseline: out.first_baseline.map(|b| b + bp_own.block_start),
        last_baseline: out.last_baseline.map(|b| b + bp_own.block_start),
    };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin: LogicalSides::new(ms, me, margin_bs, margin_be),
        start_margin: CollapsedMargin::new(margin_bs),
        end_margin: CollapsedMargin::new(margin_be),
        collapses_through: false,
    }
}

/// Lay out `id` (the root of a host's tree, usually a flex container) with its border-box
/// sizes imposed by the host, as the host's own layout has already sized it: `inline` its
/// inline size, `block` its block size when the host knows it. Sizes are in `space`'s axes.
pub fn layout_with_sizes<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, inline: Option<Au>, block: Option<Au>) -> LayoutResult {
    let ov = SizeOverride { inline, block, own_block_from_content: false };
    tree.set_initial_containing_block(space.initial_containing_block);
    crate::block::layout_overridden(tree, id, space, &ov)
}

/// One axis of a grid as laid out, for a host that shows it (Phai Browser's resolved
/// `grid-template-columns`, gap decorations, a grid's scrollable overflow).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridAxisTracks {
    /// Implicit tracks before the explicit grid, explicit tracks, implicit tracks after it.
    pub negative_implicit: usize,
    pub explicit: usize,
    pub positive_implicit: usize,
    /// Where each track starts and its size, from the container's content box's start along
    /// the axis (the container's own writing mode).
    pub tracks: Vec<(Au, Au)>,
    /// Which tracks collapsed (`auto-fit`).
    pub collapsed: Vec<bool>,
    /// The names of each explicit grid line (one more than the explicit tracks).
    pub names: Vec<Vec<std::sync::Arc<str>>>,
}

/// A grid container's tracks and its items' areas, as laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridTracks {
    pub columns: GridAxisTracks,
    pub rows: GridAxisTracks,
    /// Each in-flow item and its area: per axis (columns, rows), the tracks [start, end),
    /// 0-based, the implicit tracks before the explicit grid included.
    pub items: Vec<(NodeId, [(usize, usize); 2])>,
}

thread_local! {
    /// Grids whose tracks a host asked for (`with_grid_tracks`): tree, container, what was
    /// found.
    static GRID_TRACKS: RefCell<Vec<(usize, NodeId, Option<GridTracks>)>> = const { RefCell::new(Vec::new()) };
}

/// Run `f` and give back, with what it returns, the tracks of the grid container `id` of `tree`
/// as last laid out in it (`None` if it was not laid out as a grid).
pub fn with_grid_tracks<S: StyleSource, R>(tree: &BoxTree<S>, id: NodeId, f: impl FnOnce() -> R) -> (R, Option<GridTracks>) {
    let key = tree_key(tree);
    GRID_TRACKS.with(|g| g.borrow_mut().push((key, id, None)));
    // Taken off again even when `f` unwinds.
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            GRID_TRACKS.with(|g| {
                g.borrow_mut().pop();
            });
        }
    }
    let pop = Pop;
    let r = f();
    let found = GRID_TRACKS.with(|g| g.borrow_mut().last_mut().and_then(|e| e.2.take()));
    drop(pop);
    (r, found)
}

/// Whether a host asked for the tracks of `id` (grid.rs, so it builds them only then).
pub(crate) fn wants_grid_tracks<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    let key = tree_key(tree);
    GRID_TRACKS.with(|g| g.borrow().iter().any(|e| e.0 == key && e.1 == id))
}

pub(crate) fn give_grid_tracks<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, tracks: GridTracks) {
    let key = tree_key(tree);
    GRID_TRACKS.with(|g| {
        if let Some(e) = g.borrow_mut().iter_mut().rev().find(|e| e.0 == key && e.1 == id) {
            e.2 = Some(tracks);
        }
    });
}

/// One flex line as laid out, for a host that draws gap decorations (css-gaps-1): flow-relative
/// positions from the container's content box, the cross axis after `wrap-reverse`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlexLineGaps {
    /// Where the line starts along the cross axis, and its size.
    pub cross_start: Au,
    pub cross_size: Au,
    /// The gutters between its items in placement order, (start, end) along the main axis
    /// from the content box's own start side along it (`-reverse` applied).
    pub gutters: Vec<(Au, Au)>,
}

/// A flex container's lines and the gutters between their items.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlexGaps {
    /// The main axis is the inline axis.
    pub main_is_inline: bool,
    /// The content box's size along the main axis.
    pub main_size: Au,
    pub lines: Vec<FlexLineGaps>,
}

thread_local! {
    static FLEX_GAPS: RefCell<Vec<(usize, NodeId, Option<FlexGaps>)>> = const { RefCell::new(Vec::new()) };
}

/// Run `f` and give back, with what it returns, the lines of the flex container `id` of
/// `tree` as last laid out in it (`None` if it was not laid out as a flex container).
pub fn with_flex_gaps<S: StyleSource, R>(tree: &BoxTree<S>, id: NodeId, f: impl FnOnce() -> R) -> (R, Option<FlexGaps>) {
    let key = tree_key(tree);
    FLEX_GAPS.with(|g| g.borrow_mut().push((key, id, None)));
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            FLEX_GAPS.with(|g| {
                g.borrow_mut().pop();
            });
        }
    }
    let pop = Pop;
    let r = f();
    let found = FLEX_GAPS.with(|g| g.borrow_mut().last_mut().and_then(|e| e.2.take()));
    drop(pop);
    (r, found)
}

pub(crate) fn wants_flex_gaps<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    let key = tree_key(tree);
    FLEX_GAPS.with(|g| g.borrow().iter().any(|e| e.0 == key && e.1 == id))
}

pub(crate) fn give_flex_gaps<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, gaps: FlexGaps) {
    let key = tree_key(tree);
    FLEX_GAPS.with(|g| {
        if let Some(e) = g.borrow_mut().iter_mut().rev().find(|e| e.0 == key && e.1 == id) {
            e.2 = Some(gaps);
        }
    });
}
