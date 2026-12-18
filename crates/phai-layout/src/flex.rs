//! Flex layout (css-flexbox-1), written from the specification's text (§9, "Flex Layout
//! Algorithm"), with alignment from css-align-3. Each step quotes the line of the spec it
//! carries out.
//!
//! How it is laid out: the container resolves its own box in its containing block (as a
//! block-level box, or shrink-to-fit for `inline-flex`), then lays out its items in its own
//! writing mode. The items are worked on in flex-relative terms (main-start, cross-start),
//! and turned into the container's logical offsets (inline, block) at the end.
//!
//! Work: the items are sorted by `order` with a stable sort (O(n log n)); collecting lines,
//! measuring and placing are linear. Each item is laid out at most three times per container
//! layout (its flex base size when that needs layout, its hypothetical cross size, and its
//! final size when that differs), and a measurement whose imposed sizes match the final ones
//! is reused, and the per-box cache keeps results keyed by the imposed size too, so flex
//! containers nested d deep cost O(d) layouts, not 2^d. Resolving flexible lengths (§9.7)
//! runs the spec's rounds as written for short lines and in O(n log n) for long ones
//! (`freeze_loop_fast`, checked against the loop as written).
//!
//! Absolutely positioned children get their static position here (§4.1) and, with what the
//! items hand up, go to `positioned::finish_box`, which lays them out in their containing
//! block (this container when it is positioned).
//!
//! TODO(ล2): fragmentation (§10); `align-content: baseline`.

use std::sync::Arc;

use crate::block::{layout_block_level, layout_overridden, resolve_block_constraints, resolve_inline_size, solve_inline_margins, CollapsedMargin, LayoutResult, SizeOverride};
use crate::constraint::{ConstraintSpace, InlineSizing};
use crate::fragment::{ChildFragment, Fragment};
use crate::positioned::{finish_box, FoundOutOfFlow};
use crate::geom::{Au, BlockFlow, Direction, LogicalSide, LogicalSides, LogicalSize, LogicalVec, PhysicalSide, PhysicalSize, WritingMode};
use crate::sizing::{
    clamp, intrinsic_content_sizes, intrinsic_contribution, to_border_box, used_aspect_ratio, AxisContext, BoxModel,
    IntrinsicSizes, LogicalSizing,
};
use crate::style::{
    AlignSafety, BoxSizing, ContentAlignment, ContentPosition, DisplayOuter, FlexBasis, FlexDirection, FlexWrap,
    StyleSource, SelfAlignment, SelfPosition, Size, Visibility,
};
use crate::tree::{BoxTree, NodeId, NodeKind, TextMetrics};

fn f(a: Au) -> f64 {
    a.0 as f64
}

/// The flex container's axes (css-flexbox-1 §2, §5.1, §5.2), in its own writing mode.
#[derive(Clone, Copy, Debug)]
struct Axes {
    wm: WritingMode,
    /// The main axis is the inline axis (`row`, `row-reverse`).
    row: bool,
    /// main-start is the inline-end or block-end side (`-reverse`).
    main_reversed: bool,
    /// cross-start is the block-end or inline-end side (`wrap-reverse`).
    cross_reversed: bool,
}

impl Axes {
    fn new<S: StyleSource>(style: &S) -> Axes {
        let dir = style.flex_direction();
        Axes {
            wm: style.writing_mode(),
            row: matches!(dir, FlexDirection::Row | FlexDirection::RowReverse),
            main_reversed: matches!(dir, FlexDirection::RowReverse | FlexDirection::ColumnReverse),
            cross_reversed: style.flex_wrap() == FlexWrap::WrapReverse,
        }
    }
    fn main(&self, s: LogicalSize) -> Au {
        if self.row { s.inline } else { s.block }
    }
    fn cross(&self, s: LogicalSize) -> Au {
        if self.row { s.block } else { s.inline }
    }
    /// (main-start, main-end) as logical sides of the container.
    fn main_sides(&self) -> (LogicalSide, LogicalSide) {
        use LogicalSide::*;
        let (s, e) = if self.row { (InlineStart, InlineEnd) } else { (BlockStart, BlockEnd) };
        if self.main_reversed { (e, s) } else { (s, e) }
    }
    fn cross_sides(&self) -> (LogicalSide, LogicalSide) {
        use LogicalSide::*;
        let (s, e) = if self.row { (BlockStart, BlockEnd) } else { (InlineStart, InlineEnd) };
        if self.cross_reversed { (e, s) } else { (s, e) }
    }
    /// The main axis is the physical horizontal one.
    fn main_is_width(&self) -> bool {
        self.row == self.wm.is_horizontal()
    }
}

fn set_side(sides: &mut LogicalSides<Au>, side: LogicalSide, v: Au) {
    match side {
        LogicalSide::InlineStart => sides.inline_start = v,
        LogicalSide::InlineEnd => sides.inline_end = v,
        LogicalSide::BlockStart => sides.block_start = v,
        LogicalSide::BlockEnd => sides.block_end = v,
    }
}

/// One flex item, with everything read from its style resolved in the container's axes.
struct Item {
    id: NodeId,
    order: i32,
    text: Option<TextMetrics>,
    replaced: bool,
    own_wm: WritingMode,
    /// The item's own inline axis is the main axis (else it is the cross axis).
    inline_is_main: bool,
    collapsed: bool,
    grow: f32,
    shrink: f32,
    basis: FlexBasis,
    /// Sizing properties in the container's axes.
    main_prop: Size,
    cross_prop: Size,
    min_main_prop: Size,
    max_main_prop: Size,
    min_cross_prop: Size,
    max_cross_prop: Size,
    box_sizing: BoxSizing,
    /// The box the aspect ratio relates (`ratio_box_sizing`).
    ratio_box_sizing: BoxSizing,
    ratio: Option<f32>,
    scroll: bool,
    align: SelfAlignment,
    /// Margins: main-start, main-end, cross-start, cross-end; `None` for `auto`.
    margin: [Option<Au>; 4],
    bp_main: Au,
    bp_cross: Au,
    /// Border-box sizes.
    base: Au,
    min_main: Au,
    max_main: Au,
    hypo: Au,
    target: f64,
    main: Au,
    hypo_cross: Au,
    cross: Au,
    stretched: bool,
    /// The last layout, with what it was laid out with: (main, cross, content_main).
    kept: Option<((Option<Au>, Option<Au>, bool), LayoutResult)>,
    /// Used margins after alignment (main-start, main-end, cross-start, cross-end).
    used_margin: [Au; 4],
    pos_main: Au,
    pos_cross: Au,
    /// Baseline alignment: 0 none, 1 first, 2 last (participating, §8.3).
    baseline_group: u8,
    /// Distance from the outer cross-start edge to its baseline (first group) or from its
    /// baseline to its outer cross-end edge (last group).
    baseline_dist: Au,
}

impl Item {
    fn m(&self, i: usize) -> Au {
        self.margin[i].unwrap_or_default()
    }
    fn margins_main(&self) -> Au {
        self.m(0) + self.m(1)
    }
    fn margins_cross(&self) -> Au {
        self.m(2) + self.m(3)
    }
    fn outer_hypo(&self) -> Au {
        if self.collapsed { Au::ZERO } else { self.hypo + self.margins_main() }
    }
}

struct Line {
    /// Indices into the item list, in order-modified document order.
    items: Vec<usize>,
    cross: Au,
    pos: Au,
    max_first: (Au, Au),
    max_last: (Au, Au),
    strut: Au,
}

/// What laying out the items gives the container.
struct FlexOutput {
    children: Vec<ChildFragment>,
    content_block: Au,
    first_baseline: Option<Au>,
    last_baseline: Option<Au>,
    /// Absolutely positioned children (with their static positions) and items that hand up
    /// positioned boxes, for `positioned::finish_box`.
    found: FoundOutOfFlow,
}

/// The container while its items are laid out.
struct Flex<'a, S: StyleSource> {
    tree: &'a BoxTree<S>,
    style: &'a S,
    axes: Axes,
    inner_inline: Au,
    inner_block: Option<Au>,
    min_block: Au,
    max_block: Au,
    item_space: ConstraintSpace,
    main_gap: Au,
    cross_gap: Au,
    single_line: bool,
}

/// Lay out the flex container `id` (css-flexbox-1 §9) under `space`, with sizes imposed by
/// its own parent when it is itself a flex item (`ov`).
/// A flex or grid container's own box in its containing block: its inline size (border box),
/// its block size when definite, its block min/max, all in its own writing mode, and the
/// inner (content-box) sizes its children are laid out in. An orthogonal container's inline
/// axis runs along the containing block's block axis.
pub(crate) struct OwnBox {
    pub cb_wm: WritingMode,
    pub wm: WritingMode,
    pub bm: BoxModel,
    pub sp: ConstraintSpace,
    pub orthogonal: bool,
    pub inline_bb: Au,
    pub block_def: Option<Au>,
    pub min_b: Au,
    pub max_b: Au,
    pub bp_b: Au,
    pub ms: Au,
    pub me: Au,
    pub margin_bs: Au,
    pub margin_be: Au,
    pub inner_inline: Au,
    pub inner_block: Option<Au>,
    pub min_block: Au,
    pub max_block: Au,
}

pub(crate) fn own_box<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, space: &ConstraintSpace, ov: &SizeOverride) -> OwnBox {
    let style = tree.style(id);
    let cb_wm = space.writing_mode;
    let wm = style.writing_mode();
    let bm = BoxModel::resolve(style, cb_wm, space.percentage_inline);
    let sizing = LogicalSizing::from_style(style, cb_wm);
    let bp_i = bm.border_padding_inline();
    let bp_b = bm.border_padding_block();
    let mut sp = *space;
    // An inline-level flex container is sized as an atomic inline (CSS 2.2 §10.3.9).
    if style.display_outer() == DisplayOuter::Inline {
        sp.inline_sizing = InlineSizing::ShrinkToFit;
    }
    let orthogonal = wm.is_orthogonal_to(cb_wm);
    let margin_bs = bm.margin.block_start.unwrap_or_default();
    let margin_be = bm.margin.block_end.unwrap_or_default();

    // The container's own inline size (border box), its block size when definite, and its
    // block min/max, all in its own writing mode.
    let (own_inline_bb, own_block_def, own_min_b, own_max_b, own_bp_i, own_bp_b, ms, me);
    if !orthogonal {
        let (inline_bb, s, e) = resolve_inline_size(tree, id, &sizing, &bm, &sp);
        let inline_bb = ov.inline.map_or(inline_bb, |v| v.max(bp_i));
        let (pref, min_b, max_b) = ov.block_constraints(resolve_block_constraints(style, &sizing, &bm, &sp), bp_b);
        let ratio = used_aspect_ratio(style.aspect_ratio(), None);
        let ratio_block = match (pref, ratio) {
            (None, Some(r)) => Some(ratio_size(inline_bb, bp_i, bp_b, style.box_sizing(), r, cb_wm.is_horizontal())),
            _ => None,
        };
        own_inline_bb = inline_bb;
        own_block_def = pref.or(ratio_block).map(|b| clamp(b, min_b, max_b).max(bp_b));
        (own_min_b, own_max_b, own_bp_i, own_bp_b, ms, me) = (min_b, max_b, bp_i, bp_b, s, e);
    } else {
        // Its inline axis runs along the containing block's block axis (css-writing-modes-4
        // §7.3): fit-content in the available block size, else the initial containing block.
        let avail = space.available_block.unwrap_or(space.icb_block_extent());
        let stretch = (avail - margin_bs - margin_be).max(bp_b);
        let mut content: Option<IntrinsicSizes> = None;
        let mut intr = || *content.get_or_insert_with(|| intrinsic_content_sizes(tree, id).plus(bp_b));
        let mut ctx = AxisContext {
            percentage_base: space.percentage_block,
            border_padding: bp_b,
            box_sizing: style.box_sizing(),
            stretch: Some(stretch),
            intrinsic: &mut intr,
        };
        let tentative = ctx.preferred(sizing.block).unwrap_or_else(|| (ctx.intrinsic)().shrink_to_fit(stretch));
        let inline = clamp(tentative, ctx.minimum(sizing.min_block), ctx.maximum(sizing.max_block)).max(bp_b);
        own_inline_bb = ov.block.map_or(inline, |v| v.max(bp_b));
        let mut none = || IntrinsicSizes::ZERO;
        let mut ctx_i = AxisContext {
            percentage_base: space.percentage_inline,
            border_padding: bp_i,
            box_sizing: style.box_sizing(),
            stretch: Some((space.available_inline - bm.margin.inline_start.unwrap_or_default() - bm.margin.inline_end.unwrap_or_default()).max(bp_i)),
            intrinsic: &mut none,
        };
        let keyword = matches!(sizing.inline, Size::MinContent | Size::MaxContent | Size::FitContent(_));
        let pref = if keyword { None } else { ctx_i.preferred(sizing.inline) };
        let (min_i, max_i) = (ctx_i.minimum(sizing.min_inline), ctx_i.maximum(sizing.max_inline));
        let (pref, min_i, max_i) = SizeOverride { block: ov.inline, ..*ov }.block_constraints((pref, min_i, max_i), bp_i);
        own_block_def = pref.map(|v| clamp(v, min_i, max_i).max(bp_i));
        (own_min_b, own_max_b, own_bp_i, own_bp_b) = (min_i, max_i, bp_b, bp_i);
        ms = bm.margin.inline_start.unwrap_or_default();
        me = bm.margin.inline_end.unwrap_or_default();
    }

    let inner_inline = (own_inline_bb - own_bp_i).non_negative();
    let inner_block = own_block_def.map(|b| (b - own_bp_b).non_negative());
    let min_block = (own_min_b - own_bp_b).non_negative();
    let max_block = if own_max_b == Au::MAX { Au::MAX } else { (own_max_b - own_bp_b).non_negative() };

    OwnBox {
        cb_wm,
        wm,
        bm,
        sp,
        orthogonal,
        inline_bb: own_inline_bb,
        block_def: own_block_def,
        min_b: own_min_b,
        max_b: own_max_b,
        bp_b: own_bp_b,
        ms,
        me,
        margin_bs,
        margin_be,
        inner_inline,
        inner_block,
        min_block,
        max_block,
    }
}

impl OwnBox {
    /// The used border-box block size, given the content's block size when it is not definite.
    pub fn block_bb(&self, content_block: Au) -> Au {
        match self.block_def {
            Some(b) => b,
            None => clamp(content_block + self.bp_b, self.min_b, self.max_b).max(self.bp_b),
        }
    }

    /// The inline margins: an orthogonal box stretched in its containing block solves them
    /// once its block size (which runs along that inline axis) is known.
    pub fn inline_margins(&self, space: &ConstraintSpace, ov: &SizeOverride, block_bb: Au) -> (Au, Au) {
        if self.orthogonal && self.sp.inline_sizing == InlineSizing::Stretch && ov.inline.is_none() {
            solve_inline_margins(space.available_inline, block_bb, self.bm.margin.inline_start, self.bm.margin.inline_end)
        } else {
            (self.ms, self.me)
        }
    }
}

pub(crate) fn layout_flex<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    ov: &SizeOverride,
) -> LayoutResult {
    let style = tree.style(id);
    let ob = own_box(tree, id, space, ov);
    let (cb_wm, wm, bm) = (ob.cb_wm, ob.wm, ob.bm);
    let (inner_inline, inner_block, min_block, max_block) = (ob.inner_inline, ob.inner_block, ob.min_block, ob.max_block);
    let axes = Axes::new(style);
    let main_gap_lp = if axes.row { style.column_gap() } else { style.row_gap() };
    let cross_gap_lp = if axes.row { style.row_gap() } else { style.column_gap() };
    let (main_base, cross_base) = if axes.row { (Some(inner_inline), inner_block) } else { (inner_block, Some(inner_inline)) };
    let mut item_space = ConstraintSpace::new(wm, inner_inline, inner_block, space.initial_containing_block);
    item_space.establishes_bfc = true;
    let flex = Flex {
        tree,
        style,
        axes,
        inner_inline,
        inner_block,
        min_block,
        max_block,
        item_space,
        // Gaps (css-align-3 §8): a percentage against an indefinite size is zero.
        main_gap: main_gap_lp.resolve_or_zero(main_base).non_negative(),
        cross_gap: cross_gap_lp.resolve_or_zero(cross_base).non_negative(),
        single_line: style.flex_wrap() == FlexWrap::Nowrap,
    };
    let out = flex.run(id);

    let block_bb = ob.block_bb(out.content_block);
    let (ms, me) = ob.inline_margins(space, ov, block_bb);
    let (own_inline_bb, margin_bs, margin_be) = (ob.inline_bb, ob.margin_bs, ob.margin_be);
    let bp_own = bm.border_padding().convert(cb_wm, wm);
    let (border, padding) = (bm.border.convert(cb_wm, wm), bm.padding.convert(cb_wm, wm));
    let size = LogicalSize::new(own_inline_bb, block_bb);
    let mut children = out.children;
    // Positioned boxes found here go to their containing block: this container when it is
    // positioned, else up to the parent (positioned.rs).
    finish_box(tree, id, wm, size, border, padding, &mut children, out.found, space.initial_containing_block);
    let fragment = Fragment {
        node: id,
        writing_mode: wm,
        size,
        border,
        padding,
        children,
        first_baseline: out.first_baseline.map(|b| b + bp_own.block_start),
        last_baseline: out.last_baseline.map(|b| b + bp_own.block_start),
    };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin: LogicalSides::new(ms, me, margin_bs, margin_be),
        // A flex container establishes a flex formatting context: its margins do not
        // collapse with its children's, and never through it (CSS 2.2 §8.3.1).
        start_margin: CollapsedMargin::new(margin_bs),
        end_margin: CollapsedMargin::new(margin_be),
        collapses_through: false,
    }
}

/// A size converted through an aspect ratio (width / height), in the box that `box-sizing`
/// names (css-sizing-4 §5.1). `from_width`: `from` is the physical width.
fn ratio_size(from: Au, bp_from: Au, bp_to: Au, bs: BoxSizing, r: f32, from_width: bool) -> Au {
    let conv = |v: Au| if from_width { Au::from_raw_f64(f(v) / r as f64) } else { v.scale_by(r) };
    match bs {
        BoxSizing::ContentBox => conv((from - bp_from).non_negative()) + bp_to,
        BoxSizing::BorderBox => conv(from).max(bp_to),
    }
}

impl<'a, S: StyleSource> Flex<'a, S> {
    fn wm(&self) -> WritingMode {
        self.axes.wm
    }
    fn inner_main(&self) -> Option<Au> {
        if self.axes.row { Some(self.inner_inline) } else { self.inner_block }
    }
    fn inner_cross(&self) -> Option<Au> {
        if self.axes.row { self.inner_block } else { Some(self.inner_inline) }
    }

    /// The flex items (§4): in-flow children, text as anonymous items.
    fn make_item(&self, id: NodeId) -> Item {
        let tree = self.tree;
        let wm = self.wm();
        let row = self.axes.row;
        let kind = tree.kind(id);
        let text = if let NodeKind::Text(m) = kind { Some(m) } else { None };
        let (ms, mc) = (self.axes.main_sides(), self.axes.cross_sides());
        let mut it = Item {
            id,
            order: 0,
            text,
            replaced: matches!(kind, NodeKind::Replaced(_)),
            own_wm: wm,
            inline_is_main: row,
            collapsed: false,
            grow: 0.0,
            shrink: 1.0,
            basis: FlexBasis::default(),
            main_prop: Size::Auto,
            cross_prop: Size::Auto,
            min_main_prop: Size::Auto,
            max_main_prop: Size::None,
            min_cross_prop: Size::Auto,
            max_cross_prop: Size::None,
            box_sizing: BoxSizing::ContentBox,
            ratio_box_sizing: BoxSizing::ContentBox,
            ratio: None,
            scroll: false,
            // "For anonymous flex items, 'align-self' always matches the value of
            // 'align-items' on their associated flex container" (§8.3).
            align: self.style.align_items(),
            margin: [Some(Au::ZERO); 4],
            bp_main: Au::ZERO,
            bp_cross: Au::ZERO,
            base: Au::ZERO,
            min_main: Au::ZERO,
            max_main: Au::MAX,
            hypo: Au::ZERO,
            target: 0.0,
            main: Au::ZERO,
            hypo_cross: Au::ZERO,
            cross: Au::ZERO,
            stretched: false,
            kept: None,
            used_margin: [Au::ZERO; 4],
            pos_main: Au::ZERO,
            pos_cross: Au::ZERO,
            baseline_group: 0,
            baseline_dist: Au::ZERO,
        };
        if text.is_some() {
            return it;
        }
        let st = tree.style(id);
        it.order = st.order();
        it.own_wm = st.writing_mode();
        it.inline_is_main = row != it.own_wm.is_orthogonal_to(wm);
        it.collapsed = st.visibility() == Visibility::Collapse;
        it.grow = st.flex_grow().max(0.0);
        it.shrink = st.flex_shrink().max(0.0);
        it.basis = st.flex_basis();
        let sz = LogicalSizing::from_style(st, wm);
        (it.main_prop, it.min_main_prop, it.max_main_prop) =
            if row { (sz.inline, sz.min_inline, sz.max_inline) } else { (sz.block, sz.min_block, sz.max_block) };
        (it.cross_prop, it.min_cross_prop, it.max_cross_prop) =
            if row { (sz.block, sz.min_block, sz.max_block) } else { (sz.inline, sz.min_inline, sz.max_inline) };
        it.box_sizing = st.box_sizing();
        let natural = if let NodeKind::Replaced(n) = kind { n.effective_ratio() } else { None };
        it.ratio = used_aspect_ratio(st.aspect_ratio(), natural);
        it.ratio_box_sizing = crate::sizing::ratio_box_sizing(st.aspect_ratio(), natural, it.box_sizing);
        it.scroll = st.overflow_x().is_scroll_container() || st.overflow_y().is_scroll_container();
        let a = st.align_self();
        if a.position != SelfPosition::Auto {
            it.align = a;
        }
        // "Percentage margins and paddings on flex items ... are resolved against the inline
        // size of their containing block" (§4.2).
        let bm = BoxModel::resolve(st, wm, Some(self.inner_inline));
        it.margin = [bm.margin.get(ms.0), bm.margin.get(ms.1), bm.margin.get(mc.0), bm.margin.get(mc.1)];
        let bp = bm.border_padding();
        it.bp_main = bp.get(ms.0) + bp.get(ms.1);
        it.bp_cross = bp.get(mc.0) + bp.get(mc.1);
        it
    }

    /// Lay the item out with imposed border-box main and cross sizes (either may be left to
    /// the item); `content_main`: its own block size comes from its content.
    fn measure(&self, it: &mut Item, main: Option<Au>, cross: Option<Au>, content_main: bool) -> LayoutResult {
        let key = (main, cross, content_main);
        if let Some((k, r)) = &it.kept {
            if *k == key {
                return r.clone();
            }
        }
        let r = if let Some(m) = it.text {
            // A text run is one line in the container's writing mode until inline layout
            // (ล5): its inline size fits its text into the space there is.
            let row = self.axes.row;
            let avail = self.inner_inline;
            let fit = m.max_inline.min(avail).max(m.min_inline.min(avail)).non_negative();
            let (inline, block) = if row { (main.unwrap_or(fit), cross.unwrap_or(m.block)) } else { (cross.unwrap_or(fit), main.unwrap_or(m.block)) };
            LayoutResult {
                fragment: Arc::new(Fragment {
                    node: it.id,
                    writing_mode: self.wm(),
                    size: LogicalSize::new(inline, block),
                    border: LogicalSides::all(Au::ZERO),
                    padding: LogicalSides::all(Au::ZERO),
                    children: Vec::new(),
                    first_baseline: Some(m.baseline),
                    last_baseline: Some(m.baseline),
                }),
                margin: LogicalSides::all(Au::ZERO),
                start_margin: CollapsedMargin::ZERO,
                end_margin: CollapsedMargin::ZERO,
                collapses_through: false,
            }
        } else {
            layout_overridden(self.tree, it.id, &self.item_space, &self.measure_override(it, main, cross, content_main))
        };
        it.kept = Some((key, r.clone()));
        r
    }

    /// The sizes `measure` imposes on a box item.
    fn measure_override(&self, it: &Item, main: Option<Au>, cross: Option<Au>, content_main: bool) -> SizeOverride {
        let (inline, block) = if self.axes.row { (main, cross) } else { (cross, main) };
        SizeOverride { inline, block, own_block_from_content: content_main && !it.inline_is_main }
    }

    /// Tell the host which of these `measure` calls are about to lay out foreign items, so it
    /// may lay them out together (`LayoutHost::prepare`): those not already measured so.
    fn prepare<'i>(&self, wanted: impl Iterator<Item = (&'i Item, Option<Au>, Option<Au>)>) {
        let requests: Vec<(NodeId, SizeOverride)> = wanted
            .filter(|(it, main, cross)| {
                it.text.is_none()
                    && !it.collapsed
                    && self.tree.is_foreign(it.id)
                    && !matches!(&it.kept, Some((k, _)) if *k == (*main, *cross, false))
            })
            .map(|(it, main, cross)| (it.id, self.measure_override(it, main, cross, false)))
            .collect();
        crate::host::prepare_foreign(self.tree, &self.item_space, &requests);
    }

    fn size_of(&self, r: &LayoutResult) -> LogicalSize {
        r.fragment.size_in(self.wm())
    }

    /// The item's border-box min-content and max-content sizes along its own inline axis.
    fn own_inline_intrinsic(&self, it: &Item, bp: Au) -> IntrinsicSizes {
        if let Some(m) = it.text {
            return IntrinsicSizes::new(m.min_inline, m.max_inline.max(m.min_inline));
        }
        // A replaced item with a ratio and no natural size (an `<svg viewBox>` with no width or
        // height) takes the inline size there is, as a block does (CSS 2.2 §10.3.2, "the used
        // width ... is the containing block's width"; css-sizing-3 §5.1): its default object
        // size only where there is none, while the container's own content sizes are found.
        if let NodeKind::Replaced(n) = self.tree.kind(it.id) {
            if n.width.is_none() && n.height.is_none() && it.ratio.is_some() && !it.own_wm.is_orthogonal_to(self.wm()) {
                let margins = if it.inline_is_main { it.margins_main() } else { it.margins_cross() };
                let mut v = (self.inner_inline - margins).max(bp);
                // Within the min and max cross sizes carried through the ratio (CSS 2.2 §10.4:
                // `max-height` limits the width an auto-sized ratio gives).
                if it.inline_is_main {
                    let r = it.ratio.unwrap_or(1.0);
                    let through = |cross: Au| {
                        let content = (cross - it.bp_cross).non_negative();
                        crate::sizing::ratio_inline_from_block(content, r, self.wm()) + bp
                    };
                    let hi = self.max_cross(it);
                    if hi != Au::MAX {
                        v = v.min(through(hi));
                    }
                    v = v.max(through(self.min_cross(it))).max(bp);
                }
                return IntrinsicSizes::new(v, v);
            }
        }
        intrinsic_content_sizes(self.tree, it.id).plus(bp)
    }

    /// A size property in the main axis (border box), when it resolves.
    fn resolve_main(&self, it: &Item, s: Size) -> Option<Au> {
        let bp = it.bp_main;
        let avail_main = self.inner_main().map(|m| (m - it.margins_main()).max(bp));
        let inline_is_main = it.inline_is_main;
        let intr_val = if inline_is_main && matches!(s, Size::MinContent | Size::MaxContent | Size::FitContent(_)) {
            Some(self.own_inline_intrinsic(it, bp))
        } else {
            None
        };
        if !inline_is_main && matches!(s, Size::MinContent | Size::MaxContent | Size::FitContent(_)) {
            // In the block axis these keywords are the content size (css-sizing-3 §3.1): the
            // item's block size laid out at its cross size with an auto block size. As a
            // preferred size that is what auto gives; as a min or max size it limits the
            // flexed size (`min-height: min-content`).
            return Some(self.content_block_main(it));
        }
        let mut intr = || intr_val.unwrap_or_default();
        let mut ctx = AxisContext {
            percentage_base: self.inner_main(),
            border_padding: bp,
            box_sizing: it.box_sizing,
            stretch: avail_main,
            intrinsic: &mut intr,
        };
        ctx.preferred(s)
    }

    /// The border-box size along the main axis of an item whose main axis is its block axis,
    /// from its content: laid out at its cross size (fit-content when not definite, §9.2 step
    /// 3.E) with its own block size from content.
    fn content_block_main(&self, it: &Item) -> Au {
        if let Some(m) = it.text {
            return if self.axes.row { m.max_inline } else { m.block };
        }
        let cross = self.inline_cross(it, None);
        let (inline, block) = if self.axes.row { (None, Some(cross)) } else { (Some(cross), None) };
        let ov = SizeOverride { inline, block, own_block_from_content: true };
        let r = layout_overridden(self.tree, it.id, &self.item_space, &ov);
        self.axes.main(self.size_of(&r))
    }

    /// A size property in the cross axis (border box), when it resolves.
    fn resolve_cross(&self, it: &Item, s: Size) -> Option<Au> {
        let bp = it.bp_cross;
        let keyword = matches!(s, Size::MinContent | Size::MaxContent | Size::FitContent(_));
        if keyword && it.inline_is_main {
            return None;
        }
        let intr_val = if keyword { Some(self.own_inline_intrinsic(it, bp)) } else { None };
        let mut intr = || intr_val.unwrap_or_default();
        let mut ctx = AxisContext {
            percentage_base: self.inner_cross(),
            border_padding: bp,
            box_sizing: it.box_sizing,
            stretch: self.inner_cross().map(|c| (c - it.margins_cross()).max(bp)),
            intrinsic: &mut intr,
        };
        ctx.preferred(s)
    }

    fn min_cross(&self, it: &Item) -> Au {
        match it.min_cross_prop {
            Size::Auto | Size::None => it.bp_cross,
            s => self.resolve_cross(it, s).unwrap_or(it.bp_cross),
        }
    }
    fn max_cross(&self, it: &Item) -> Au {
        match it.max_cross_prop {
            Size::Auto | Size::None => Au::MAX,
            s => self.resolve_cross(it, s).unwrap_or(Au::MAX),
        }
    }

    /// The item is stretched (§8.3 "stretch"): `align-self` stretch (or normal, which
    /// "behaves as stretch" for flex items, css-align-3 §6.1), its cross size property
    /// `auto`, and neither cross margin `auto`.
    fn stretches(&self, it: &Item) -> bool {
        matches!(it.align.position, SelfPosition::Stretch | SelfPosition::Normal | SelfPosition::Auto)
            && matches!(it.cross_prop, Size::Auto)
            && it.margin[2].is_some()
            && it.margin[3].is_some()
    }

    /// The item's cross size when it is definite before layout (border box): its cross size
    /// property, or "If a single-line flex container has a definite cross size, the automatic
    /// preferred outer cross size of any stretched flex items is the flex container's inner
    /// cross size (clamped to the flex item's min and max cross size) and is considered
    /// definite" (§9.8, 3).
    fn definite_cross(&self, it: &Item) -> Option<Au> {
        let c = match self.resolve_cross(it, it.cross_prop) {
            Some(c) => Some(c),
            None if self.single_line && self.stretches(it) => self.inner_cross().map(|c| c - it.margins_cross()),
            None => None,
        }?;
        Some(clamp(c, self.min_cross(it), self.max_cross(it)).max(it.bp_cross))
    }

    /// The cross size an item whose cross axis is its inline axis takes before stretching:
    /// definite, else from its main size through its aspect ratio, else fit-content
    /// ("treating auto as fit-content", §9.4 step 7).
    fn inline_cross(&self, it: &Item, main: Option<Au>) -> Au {
        if let Some(c) = self.definite_cross(it) {
            return c;
        }
        let min = self.min_cross(it);
        let max = self.max_cross(it);
        if let (Some(r), Some(m)) = (it.ratio, main) {
            let c = ratio_size(m, it.bp_main, it.bp_cross, it.ratio_box_sizing, r, self.axes.main_is_width());
            return clamp(c, min, max).max(it.bp_cross);
        }
        let avail = self
            .inner_cross()
            .unwrap_or_else(|| self.item_space.icb_block_extent())
            - it.margins_cross();
        let intr = self.own_inline_intrinsic(it, it.bp_cross);
        clamp(intr.shrink_to_fit(avail.max(it.bp_cross)), min, max).max(it.bp_cross)
    }

    /// The cross size imposed while measuring the main size of an item whose main axis is
    /// its block axis: "If a cross size is needed to determine the main size ... and the flex
    /// item's cross size is auto and not definite, in this calculation use fit-content as the
    /// flex item's cross size" (§9.2 step 3.E).
    fn measure_content_main(&self, it: &mut Item) -> Au {
        if let Some(m) = it.text {
            return if self.axes.row { m.max_inline } else { m.block };
        }
        if it.inline_is_main {
            return self.own_inline_intrinsic(it, it.bp_main).max_content;
        }
        // A replaced item with a ratio and no definite cross size: its natural size in the main
        // axis (from the other one through the ratio, else the default object size), clamped by
        // its min and max cross sizes carried through the ratio (css-sizing-4 §5.1; its own
        // min/max main sizes limit it later, as the hypothetical main size). Not its fit-content
        // cross size, which `min-height` would have widened through the ratio (WPT
        // flex-aspect-ratio-img-column-012).
        if let (true, Some(r), NodeKind::Replaced(n)) = (it.replaced, it.ratio, self.tree.kind(it.id)) {
            // With no natural size at all (an <svg viewBox> alone), it takes the cross size there
            // is, below (WPT svg-root-as-flex-item-004/005).
            if self.definite_cross(it).is_none() && (n.width.is_some() || n.height.is_some()) {
                let main_w = self.axes.main_is_width();
                let (main_n, cross_n) = if main_w { (n.width, n.height) } else { (n.height, n.width) };
                let content = main_n
                    .or_else(|| cross_n.map(|c| if main_w { c.scale_by(r) } else { Au::from_raw_f64(c.0 as f64 / r as f64) }))
                    .unwrap_or(if main_w { crate::sizing::DEFAULT_OBJECT_WIDTH } else { crate::sizing::DEFAULT_OBJECT_HEIGHT });
                let mut v = content + it.bp_main;
                let conv = |c: Au| ratio_size(c, it.bp_cross, it.bp_main, it.ratio_box_sizing, r, !main_w);
                let max_c = self.max_cross(it);
                if max_c != Au::MAX {
                    v = v.min(conv(max_c));
                }
                if !matches!(it.min_cross_prop, Size::Auto | Size::None) {
                    v = v.max(conv(self.min_cross(it)));
                }
                return v.max(it.bp_main);
            }
        }
        let cross = self.inline_cross(it, None);
        let r = self.measure(it, None, Some(cross), true);
        self.axes.main(self.size_of(&r))
    }

    /// §9.2 step 3: the flex base size (border box; the content box may be negative).
    fn flex_base_size(&self, it: &mut Item) -> Au {
        let basis = match it.basis {
            FlexBasis::Content => None,
            // "auto: ... retrieve the value of the main size property as the used flex-basis.
            // If that value is itself auto, then the used value is content."
            FlexBasis::Size(Size::Auto) => Some(it.main_prop),
            FlexBasis::Size(s) => Some(s),
        };
        // "A. If the item has a definite used flex basis, that's the flex base size."
        // "...the sizing calculations that floor the content box size at zero when applying
        // box-sizing are also ignored."
        if let Some(s) = basis {
            if let Some(lp) = s.length_percentage() {
                if let Some(v) = lp.resolve(self.inner_main()) {
                    return match it.box_sizing {
                        BoxSizing::ContentBox => v + it.bp_main,
                        BoxSizing::BorderBox => v,
                    };
                }
            } else if !matches!(s, Size::Auto | Size::None) {
                if let Some(v) = self.resolve_main(it, s) {
                    return v;
                }
            }
        }
        // "B. If the flex item has a preferred aspect ratio, a used flex basis of content,
        // and a definite cross size, then the flex base size is calculated from its used
        // cross size and the flex item's aspect ratio."
        if let Some(r) = it.ratio {
            if let Some(c) = self.definite_cross(it) {
                return ratio_size(c, it.bp_cross, it.bp_main, it.ratio_box_sizing, r, !self.axes.main_is_width());
            }
        }
        // "D./E. ... treating a value of content as max-content."
        self.measure_content_main(it)
    }

    /// §4.5: the content-based minimum size (border box).
    fn content_based_minimum(&self, it: &mut Item, max_main: Au) -> Au {
        if let Some(m) = it.text {
            return if self.axes.row { m.min_inline } else { m.block };
        }
        // "specified size suggestion: If the item's preferred main size is definite and not
        // automatic, then the specified size suggestion is that size."
        let specified = self.resolve_main(it, it.main_prop);
        // "transferred size suggestion: If the item has a preferred aspect ratio and its
        // preferred cross size is definite, then the transferred size suggestion is that size
        // (clamped by its minimum and maximum cross sizes if they are definite), converted
        // through the aspect ratio."
        let main_w = self.axes.main_is_width();
        // A stretched item's cross size counts when it is definite (§9.8, 3), as browsers
        // take it (WPT flex-aspect-ratio-img-row-013); `definite_cross` clamps it already.
        let transferred = match (it.ratio, self.definite_cross(it)) {
            (Some(r), Some(c)) => Some(ratio_size(c, it.bp_cross, it.bp_main, it.ratio_box_sizing, r, !main_w)),
            _ => None,
        };
        // "content size suggestion: the min-content size in the main axis, clamped, if it has
        // a preferred aspect ratio, by any definite minimum and maximum cross sizes converted
        // through the aspect ratio."
        let mut content = if it.inline_is_main {
            self.own_inline_intrinsic(it, it.bp_main).min_content
        } else {
            self.measure_content_main(it)
        };
        if let Some(r) = it.ratio {
            let conv = |c: Au| ratio_size(c, it.bp_cross, it.bp_main, it.ratio_box_sizing, r, !main_w);
            let max_c = self.max_cross(it);
            if max_c != Au::MAX {
                content = content.min(conv(max_c));
            }
            if !matches!(it.min_cross_prop, Size::Auto | Size::None) {
                content = content.max(conv(self.min_cross(it)));
            }
        }
        // "For replaced elements: Use the smaller of the content size suggestion and the
        // transferred size suggestion (if one exists), capped by the specified size suggestion
        // (if one exists). For non-replaced elements: Use the larger of ..."
        let mut m = match transferred {
            Some(t) if it.replaced => content.min(t),
            Some(t) => content.max(t),
            None => content,
        };
        if let Some(s) = specified {
            m = m.min(s);
        }
        // "In either case, the size is clamped by the maximum main size if it's definite."
        m.min(max_main).max(it.bp_main)
    }

    /// Flex base size, used min/max main sizes and hypothetical main size of one item.
    fn size_item(&self, it: &mut Item) {
        it.base = self.flex_base_size(it);
        it.max_main = match it.max_main_prop {
            Size::Auto | Size::None => Au::MAX,
            s => self.resolve_main(it, s).unwrap_or(Au::MAX),
        };
        it.min_main = match it.min_main_prop {
            // "the used value of a main axis automatic minimum size on a flex item whose
            // computed overflow value is non-scrollable is its content-based minimum size;
            // for main-axis scroll containers the automatic minimum size is zero" (§4.5).
            Size::Auto if !it.scroll => self.content_based_minimum(it, it.max_main),
            Size::Auto | Size::None => it.bp_main,
            s => self.resolve_main(it, s).unwrap_or(it.bp_main),
        };
        // "The hypothetical main size is the item's flex base size clamped according to its
        // used min and max main sizes (and flooring the content box size at zero)."
        it.hypo = clamp(it.base, it.min_main, it.max_main).max(it.bp_main);
    }

    /// §9.3 step 5: "collect consecutive items one by one until the first time that the next
    /// collected item would not fit into the flex container's inner main size".
    fn collect_lines(&self, items: &[Item], order: &[usize], limit: Option<Au>) -> Vec<Vec<usize>> {
        let mut lines: Vec<Vec<usize>> = Vec::new();
        let mut cur: Vec<usize> = Vec::new();
        let mut used = Au::ZERO;
        for &i in order {
            let it = &items[i];
            let size = it.outer_hypo();
            let gap = if cur.is_empty() || it.collapsed { Au::ZERO } else { self.main_gap };
            if !self.single_line {
                if let Some(limit) = limit {
                    // "If the very first uncollected item wouldn't fit, collect just it."
                    if !cur.is_empty() && used + gap + size > limit {
                        lines.push(std::mem::take(&mut cur));
                        used = Au::ZERO;
                        cur.push(i);
                        used += size;
                        continue;
                    }
                }
            }
            cur.push(i);
            used = used + gap + size;
        }
        if !cur.is_empty() || lines.is_empty() {
            lines.push(cur);
        }
        lines
    }

    /// §9.7 Resolving Flexible Lengths, for one line.
    fn resolve_flexible_lengths(&self, items: &mut [Item], line: &[usize], inner_main: Au) {
        let line: Vec<usize> = line.iter().copied().filter(|&i| !items[i].collapsed).collect();
        if line.is_empty() {
            return;
        }
        let gaps = f(self.main_gap) * (line.len() - 1) as f64;
        let avail = f(inner_main) - gaps;
        // "1. Determine the used flex factor. Sum the outer hypothetical main sizes of all
        // items on the line. If the sum is less than the flex container's inner main size,
        // use the flex grow factor for the rest of this algorithm; otherwise, use the flex
        // shrink factor." (Gaps take space as fixed items do, css-align-3 §8.)
        let sum_hypo: f64 = line.iter().map(|&i| f(items[i].hypo + items[i].margins_main())).sum();
        let grow = sum_hypo < avail;
        let inputs: Vec<FlexInput> = line
            .iter()
            .map(|&i| {
                let it = &items[i];
                FlexInput {
                    base: f(it.base),
                    hypo: f(it.hypo),
                    // The clamp of step 4.d: min wins over max, and the content box is floored
                    // at zero (min_main is never below border plus padding).
                    lo: f(it.min_main.max(it.bp_main)),
                    hi: if it.max_main == Au::MAX { f64::INFINITY } else { f(it.max_main.max(it.min_main).max(it.bp_main)) },
                    factor: if grow { it.grow as f64 } else { it.shrink as f64 },
                    inner_base: f(it.base - it.bp_main),
                    margins: f(it.margins_main()),
                }
            })
            .collect();
        let targets = resolve_targets(&inputs, avail, grow);
        // "5. Set each item's used main size to its target main size."
        for (&i, t) in line.iter().zip(targets) {
            items[i].target = t;
            items[i].main = Au::from_raw_f64(t);
        }
    }

    /// The item's baseline from its own border-box start edge in the cross axis (§8.3: "If
    /// the item does not have a baseline in the necessary axis, then one is synthesized from
    /// the flex item's border box"), measured from its border-box cross-start edge.
    fn item_baseline(&self, r: &LayoutResult, cross_bb: Au, last: bool) -> Au {
        let fr = &r.fragment;
        let own_wm = fr.writing_mode;
        let own_bs = own_wm.physical_side(LogicalSide::BlockStart);
        let cs = self.wm().physical_side(self.axes.cross_sides().0);
        // The item has baselines across the cross axis when its block axis is the cross axis.
        let has = own_bs == cs || own_bs == opposite(cs);
        if has {
            if let Some(b) = if last { fr.last_baseline } else { fr.first_baseline } {
                // css-align-3 §9.1, baseline export: a scroll container's baselines are found
                // "as if it were scrolled to its initial scroll position", and past its border
                // box "the baseline is clamped to the border edge" (as browsers do: WPT
                // flex-align-baseline-overflow-001..003).
                let st = self.tree.style(fr.node);
                let b = if st.overflow_x().is_scroll_container() || st.overflow_y().is_scroll_container() {
                    b.max(Au::ZERO).min(cross_bb)
                } else {
                    b
                };
                return if own_bs == cs { b } else { cross_bb - b };
            }
        }
        // css-align-3 §9.1, "synthesize baselines": a container whose dominant baseline is
        // central (vertical, not sideways: css-inline-3 §3.1) aligns by the middle of the box.
        let wm = self.wm();
        if wm.is_vertical() && !matches!(wm.block_flow, BlockFlow::SidewaysRl | BlockFlow::SidewaysLr) {
            return cross_bb / 2;
        }
        // Otherwise the alphabetic baseline from the line-under edge, in the item's writing
        // mode, or, when its block axis is along the main axis, "an axis-compatible writing
        // mode": the container's when its block axis is the cross axis, else horizontal-tb for
        // a vertical item and vertical-lr (ltr) or vertical-rl (rtl) for a horizontal one.
        let synth_wm = if has {
            own_wm
        } else if self.axes.row {
            wm
        } else if own_wm.is_vertical() {
            WritingMode::HORIZONTAL_TB
        } else if own_wm.direction == Direction::Rtl {
            WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr)
        } else {
            WritingMode::new(BlockFlow::VerticalLr, Direction::Ltr)
        };
        if line_under(synth_wm) == cs { Au::ZERO } else { cross_bb }
    }

    /// Whether an item aligned by its baseline is in the baseline-sharing group at the line's
    /// cross-end (css-align-3 §9.2): `last baseline` items, but a box whose block flow runs
    /// against the container's own axis along the cross axis (its block-start, or inline-start
    /// in a column, before `wrap-reverse`) has its preference flipped.
    fn baseline_group_is_cross_end(&self, own_wm: WritingMode, last: bool) -> bool {
        let axis_start = self.wm().physical_side(if self.axes.row { LogicalSide::BlockStart } else { LogicalSide::InlineStart });
        let against = own_wm.physical_side(LogicalSide::BlockStart) == opposite(axis_start);
        against != last
    }

    /// Lay out all the items. Returns the children, the content block size, baselines.
    fn run(&self, id: NodeId) -> FlexOutput {
        let tree = self.tree;
        let mut items: Vec<Item> = Vec::new();
        let mut abspos: Vec<NodeId> = Vec::new();
        // §9.1 "Generate anonymous flex items as described in §4." Absolutely positioned
        // children are not flex items (§4.1); floats are (`float` does not apply, §3).
        for child in tree.box_children(id) {
            if !matches!(tree.kind(child), NodeKind::Text(_)) && tree.style(child).position().is_out_of_flow() {
                abspos.push(child);
                continue;
            }
            items.push(self.make_item(child));
        }
        // "Flex layout works with the flex items in order-modified document order": a stable
        // sort keeps document order among equal `order` values (§5.4).
        items.sort_by_key(|it| it.order);
        let order: Vec<usize> = (0..items.len()).collect();

        // §9.2 step 3, for every item.
        for it in items.iter_mut() {
            self.size_item(it);
        }

        let any_collapsed = items.iter().any(|it| it.collapsed);
        // First round with collapsed items as ordinary ones, to find their struts (§9.4 step 10).
        let mut struts: Vec<Au> = vec![Au::ZERO; items.len()];
        if any_collapsed {
            let saved: Vec<bool> = items.iter().map(|it| it.collapsed).collect();
            for it in items.iter_mut() {
                it.collapsed = false;
            }
            let (lines, _, _) = self.lines_and_cross(&mut items, &order, &struts);
            for line in &lines {
                for &i in &line.items {
                    if saved[i] {
                        struts[i] = line.cross;
                    }
                }
            }
            for (it, c) in items.iter_mut().zip(saved) {
                it.collapsed = c;
            }
        }
        let (mut lines, main_size, cross_size) = self.lines_and_cross(&mut items, &order, &struts);

        // §9.4 step 11: "Determine the used cross size of each flex item."
        let mut given: Vec<Option<Au>> = vec![None; items.len()];
        for line in &lines {
            for &i in &line.items {
                let it = &mut items[i];
                if it.collapsed {
                    continue;
                }
                let (min_c, max_c) = (self.min_cross(it), self.max_cross(it));
                if self.stretches(it) {
                    // "Its used value is the length necessary to make the cross size of the
                    // item's margin box as close to the same size as the line as possible,
                    // while still respecting the constraints imposed by min/max" (§8.3).
                    it.cross = clamp(line.cross - it.margins_cross(), min_c, max_c).max(it.bp_cross);
                    it.stretched = true;
                } else {
                    it.cross = it.hypo_cross;
                }
                // "redo layout for its contents, treating this used size as its definite cross
                // size so that percentage-sized children can be resolved."
                given[i] = if it.stretched || !it.inline_is_main || self.definite_cross(it).is_some() { Some(it.cross) } else { None };
            }
        }
        // Each item's layout at its used size depends on no other's: the host may do them at once.
        self.prepare(lines.iter().flat_map(|l| l.items.iter()).map(|&i| (&items[i], Some(items[i].main), given[i])));
        for line in &lines {
            for &i in &line.items {
                let it = &mut items[i];
                if it.collapsed {
                    continue;
                }
                let main = it.main;
                let r = self.measure(it, Some(main), given[i], false);
                it.cross = self.axes.cross(self.size_of(&r));
            }
        }

        // §9.5 Main-Axis Alignment, step 12.
        let jc = self.style.justify_content();
        for line in &lines {
            self.align_main(&mut items, &line.items, main_size, jc);
        }
        // §9.6 Cross-Axis Alignment, steps 13-14.
        for line in lines.iter_mut() {
            self.align_cross_in_line(&mut items, line);
        }
        // Step 16: "Align all flex lines per align-content."
        self.align_lines(&mut lines, cross_size);

        // Place the fragments.
        let (c_main, c_cross) = (main_size, cross_size);
        let (ms, mc) = (self.axes.main_sides(), self.axes.cross_sides());
        let mut children = Vec::with_capacity(items.len());
        let mut found = FoundOutOfFlow::default();
        let mut placed: Vec<Option<usize>> = vec![None; items.len()];
        for line in &lines {
            for &i in &line.items {
                let it = &items[i];
                if it.collapsed {
                    continue;
                }
                let r = &it.kept.as_ref().expect("laid out").1;
                let size = self.size_of(r);
                let (sm, sc) = (self.axes.main(size), self.axes.cross(size));
                let pc = line.pos + it.pos_cross;
                let main_off = if self.axes.main_reversed { c_main - it.pos_main - sm } else { it.pos_main };
                let cross_off = if self.axes.cross_reversed { c_cross - pc - sc } else { pc };
                let offset = if self.axes.row { LogicalVec::new(main_off, cross_off) } else { LogicalVec::new(cross_off, main_off) };
                let mut margin = LogicalSides::all(Au::ZERO);
                set_side(&mut margin, ms.0, it.used_margin[0]);
                set_side(&mut margin, ms.1, it.used_margin[1]);
                set_side(&mut margin, mc.0, it.used_margin[2]);
                set_side(&mut margin, mc.1, it.used_margin[3]);
                placed[i] = Some(children.len());
                if it.text.is_none() {
                    self.restore_out_of_flow(it);
                    if !tree.node(it.id).out_of_flow.borrow().is_empty() {
                        found.from_children.push((children.len(), it.id));
                    }
                }
                children.push(ChildFragment { offset, fragment: r.fragment.clone(), margin, in_flow: true });
            }
        }
        if crate::host::wants_flex_gaps(tree, id) {
            crate::host::give_flex_gaps(tree, id, self.gaps(&items, &lines, c_main, c_cross));
        }
        let content_block = if self.axes.row { c_cross } else { c_main };
        let (first_baseline, last_baseline) = self.container_baselines(&items, &lines, &placed, &children);
        for child in abspos {
            found.own.push((child, self.static_position(child, c_main, c_cross)));
        }
        FlexOutput { children, content_block, first_baseline, last_baseline, found }
    }

    /// The lines and the gutters between their items, for the host's gap decorations
    /// (css-gaps-1 §2: "gap decorations are placed in the gutters between ... flex items").
    fn gaps(&self, items: &[Item], lines: &[Line], c_main: Au, c_cross: Au) -> crate::host::FlexGaps {
        let lines = lines
            .iter()
            .map(|line| {
                let live: Vec<&Item> = line.items.iter().map(|&i| &items[i]).filter(|it| !it.collapsed).collect();
                let gutters = live
                    .windows(2)
                    .map(|w| {
                        let start = w[0].pos_main + w[0].main + w[0].used_margin[1];
                        let end = w[1].pos_main - w[1].used_margin[0];
                        if self.axes.main_reversed { (c_main - end, c_main - start) } else { (start, end) }
                    })
                    .collect();
                let cross_start = if self.axes.cross_reversed { c_cross - line.pos - line.cross } else { line.pos };
                crate::host::FlexLineGaps { cross_start, cross_size: line.cross, gutters }
            })
            .collect();
        crate::host::FlexGaps { main_is_inline: self.axes.row, main_size: c_main, lines }
    }

    /// Steps 2-10: lines, flexible lengths, hypothetical cross sizes, line cross sizes and
    /// `align-content: stretch`. Returns the lines, the container's inner main size and its
    /// inner cross size.
    fn lines_and_cross(&self, items: &mut [Item], order: &[usize], struts: &[Au]) -> (Vec<Line>, Au, Au) {
        // §9.2 step 2 with §9.3 step 5: the main size lines are broken at. A column container
        // with an indefinite block size breaks its lines at its max block size.
        let limit = self.inner_main().or(if self.max_block != Au::MAX && !self.axes.row { Some(self.max_block.max(self.min_block)) } else { None });
        let raw_lines = self.collect_lines(items, order, limit);
        // §9.2 step 4: "Determine the main size of the flex container using the rules of the
        // formatting context in which it participates." "The automatic block size of a
        // block-level flex container is its max-content size": the largest line.
        let main_size = match self.inner_main() {
            Some(m) => m,
            None => {
                let mut largest = Au::ZERO;
                for line in &raw_lines {
                    let live: Vec<&Item> = line.iter().map(|&i| &items[i]).filter(|it| !it.collapsed).collect();
                    let sum: Au = live.iter().map(|it| it.outer_hypo()).sum::<Au>() + self.main_gap * (live.len().saturating_sub(1) as i32);
                    largest = largest.max(sum);
                }
                clamp(largest, self.min_block, self.max_block)
            }
        };
        // §9.3 step 6: resolve the flexible lengths.
        for line in &raw_lines {
            self.resolve_flexible_lengths(items, line, main_size);
        }
        // §9.4 step 7: "Determine the hypothetical cross size of each item by performing
        // layout as if it were an in-flow block-level box with the used main size and the
        // given available space, treating auto as fit-content."
        // These layouts depend on no other's: the host may do them at once. (An item whose
        // inline axis is the cross axis needs its content sizes first: asked here, in order.)
        let wanted: Vec<(usize, Option<Au>)> = order
            .iter()
            .filter(|&&i| !items[i].collapsed && items[i].text.is_none())
            .map(|&i| {
                let it = &items[i];
                let cross = if it.inline_is_main { self.definite_cross(it) } else { Some(self.inline_cross(it, Some(it.main))) };
                (i, cross)
            })
            .collect();
        self.prepare(wanted.iter().map(|&(i, cross)| (&items[i], Some(items[i].main), cross)));
        for &i in order {
            let it = &mut items[i];
            if it.collapsed {
                continue;
            }
            let main = it.main;
            if it.inline_is_main {
                let cross = self.definite_cross(it).filter(|_| !it.text.is_some());
                let r = self.measure(it, Some(main), cross, false);
                it.hypo_cross = self.axes.cross(self.size_of(&r));
            } else {
                let c = self.inline_cross(it, Some(main));
                let r = self.measure(it, Some(main), Some(c), false);
                it.hypo_cross = self.axes.cross(self.size_of(&r));
            }
        }
        // Step 8: "Calculate the cross size of each flex line."
        let mut lines: Vec<Line> = Vec::with_capacity(raw_lines.len());
        for line_items in raw_lines {
            let mut line = Line { items: line_items, cross: Au::ZERO, pos: Au::ZERO, max_first: (Au::ZERO, Au::ZERO), max_last: (Au::ZERO, Au::ZERO), strut: Au::ZERO };
            let mut largest = Au::ZERO;
            for &i in &line.items {
                let it = &mut items[i];
                if it.collapsed {
                    line.strut = line.strut.max(struts[i]);
                    continue;
                }
                let outer = it.hypo_cross + it.margins_cross();
                // "Collect all the flex items ... whose align-self is baseline, and whose
                // cross-axis margins are both non-auto." css-align-3 §9.3 lets an item of any
                // writing mode take part (one with no baseline in the cross axis has one
                // synthesized, §9.1), as browsers do; flexbox-1's "whose inline-axis is
                // parallel to the main-axis" is the older text.
                let pos = it.align.position;
                let baseline = matches!(pos, SelfPosition::Baseline | SelfPosition::LastBaseline)
                    && it.margin[2].is_some()
                    && it.margin[3].is_some();
                it.baseline_group = 0;
                if baseline {
                    let last = pos == SelfPosition::LastBaseline;
                    let r = it.kept.as_ref().unwrap().1.clone();
                    let b = self.item_baseline(&r, it.hypo_cross, last);
                    if self.baseline_group_is_cross_end(it.own_wm, last) {
                        it.baseline_group = 2;
                        let d = it.hypo_cross - b + it.m(3);
                        it.baseline_dist = d;
                        line.max_last = (line.max_last.0.max(d), line.max_last.1.max(outer - d));
                    } else {
                        it.baseline_group = 1;
                        let a = it.m(2) + b;
                        it.baseline_dist = a;
                        line.max_first = (line.max_first.0.max(a), line.max_first.1.max(outer - a));
                    }
                } else {
                    // "Among all the items not collected by the previous step, find the largest
                    // outer hypothetical cross size."
                    largest = largest.max(outer);
                }
            }
            // "The used cross size of the flex line is the largest of the numbers found in the
            // previous two steps and zero."
            line.cross = largest.max(line.max_first.0 + line.max_first.1).max(line.max_last.0 + line.max_last.1);
            lines.push(line);
        }
        if self.single_line {
            if let Some(c) = self.inner_cross() {
                // "If the flex container is single-line and has a definite cross size, the
                // cross size of the flex line is the flex container's inner cross size."
                lines[0].cross = c;
            } else {
                // "If the flex container is single-line, then clamp the line's cross-size to be
                // within the container's computed min and max cross sizes."
                lines[0].cross = clamp(lines[0].cross, self.min_block, self.max_block);
            }
        }
        // Step 10 (second round): "if any line's cross size is less than the largest strut
        // size among all the collapsed items in the line, set its cross size to that strut."
        for line in lines.iter_mut() {
            line.cross = line.cross.max(line.strut);
        }
        // Step 15 ahead of step 9: the container's inner cross size; "If a content-based cross
        // size is needed, use the sum of the flex lines' cross sizes."
        let gaps = self.cross_gap * (lines.len().saturating_sub(1) as i32);
        let sum: Au = lines.iter().map(|l| l.cross).sum::<Au>() + gaps;
        let cross_size = match self.inner_cross() {
            Some(c) => c,
            None => clamp(sum, self.min_block, self.max_block),
        };
        // Step 9: "If the flex container has a definite cross size, align-content is stretch,
        // and the sum of the flex lines' cross sizes is less than the flex container's inner
        // cross size, increase the cross size of each flex line by equal amounts." (normal
        // behaves as stretch, css-align-3 §5.1; a size clamped by min-height counts as known.)
        let ac = self.style.align_content().position;
        if !self.single_line && matches!(ac, ContentPosition::Normal | ContentPosition::Stretch) && sum < cross_size {
            let n = lines.len() as i32;
            let extra = cross_size - sum;
            let each = extra / n;
            let rest = extra - each * n;
            for (k, line) in lines.iter_mut().enumerate() {
                line.cross += each + if k as i32 == n - 1 { rest } else { Au::ZERO };
            }
        }
        (lines, main_size, cross_size)
    }

    /// §9.5 step 12: auto margins and `justify-content` in one line.
    fn align_main(&self, items: &mut [Item], line: &[usize], main_size: Au, jc: ContentAlignment) {
        let live: Vec<usize> = line.iter().copied().filter(|&i| !items[i].collapsed).collect();
        let n = live.len();
        if n == 0 {
            return;
        }
        let used: Au = live.iter().map(|&i| items[i].main + items[i].margins_main()).sum::<Au>() + self.main_gap * (n as i32 - 1);
        let free = main_size - used;
        let autos: i32 = live.iter().map(|&i| items[i].margin[..2].iter().filter(|m| m.is_none()).count() as i32).sum();
        let (mut start, mut between) = (Au::ZERO, Au::ZERO);
        let mut auto_each = Au::ZERO;
        if free > Au::ZERO && autos > 0 {
            // "If the remaining free space is positive and at least one main-axis margin on
            // this line is auto, distribute the free space equally among these margins."
            auto_each = free / autos;
        } else {
            // "Otherwise, set all auto margins to zero." Then justify-content (§8.2).
            (start, between) = self.distribute(jc, free, n, true);
        }
        let mut left = if autos > 0 && free > Au::ZERO { 0 } else { leftover(jc, free, n) };
        let mut cursor = start;
        for &i in &live {
            let it = &mut items[i];
            let between = between + Au(if left > 0 { left -= 1; 1 } else { 0 });
            let m0 = it.margin[0].unwrap_or(auto_each);
            let m1 = it.margin[1].unwrap_or(auto_each);
            it.used_margin[0] = m0;
            it.used_margin[1] = m1;
            cursor += m0;
            it.pos_main = cursor;
            cursor = cursor + it.main + m1 + self.main_gap + between;
        }
    }

    /// Where the first subject starts and the extra space between subjects, for a
    /// content-distribution value (css-flexbox-1 §8.2, §8.4; css-align-3 §5). `main`: the
    /// main axis (justify-content), else the cross axis (align-content).
    fn distribute(&self, a: ContentAlignment, free: Au, n: usize, main: bool) -> (Au, Au) {
        use ContentPosition::*;
        let reversed = if main { self.axes.main_reversed } else { self.axes.cross_reversed };
        // "start": the container's own start side; flex-start is main-start / cross-start.
        let start_pos = |free: Au| if reversed { free } else { Au::ZERO };
        let end_pos = |free: Au| if reversed { Au::ZERO } else { free };
        // "safe: If the size of the alignment subject overflows the alignment container, the
        // alignment subject is instead aligned as if the alignment mode were flow-start."
        let safe = |pos: Au| if free < Au::ZERO { start_pos(free) } else { pos };
        let inline_axis = main == self.axes.row;
        let ltr = self.wm().direction == Direction::Ltr;
        let (pos, between) = match a.position {
            Normal | Stretch | FlexStart => (Au::ZERO, Au::ZERO),
            FlexEnd => (free, Au::ZERO),
            Center => (free / 2, Au::ZERO),
            Start => (start_pos(free), Au::ZERO),
            End => (end_pos(free), Au::ZERO),
            // "left/right: ... If the property's axis is not parallel with the inline axis,
            // this value behaves as start." Line-left is inline-start in ltr.
            Left => (if !inline_axis || ltr { start_pos(free) } else { end_pos(free) }, Au::ZERO),
            Right => (if !inline_axis { start_pos(free) } else if ltr { end_pos(free) } else { start_pos(free) }, Au::ZERO),
            // css-align-3 §5.1 (csswg-drafts #11937): "The default fallback alignment for this
            // value is flex-start", not safe: an overflowing item stays at main-start
            // (WPT justify-content_space-between-003.tentative).
            SpaceBetween => {
                if free < Au::ZERO || n <= 1 {
                    return (Au::ZERO, Au::ZERO);
                }
                (Au::ZERO, free / (n as i32 - 1))
            }
            // "If the leftover free-space is negative or there is only a single flex item on
            // the line, this value falls back to safe center."
            SpaceAround => {
                if free < Au::ZERO || n <= 1 {
                    return (safe(free / 2), Au::ZERO);
                }
                let b = free / n as i32;
                (b / 2, b)
            }
            // css-align-3 §5.1: "The default fallback alignment for this value is safe center."
            SpaceEvenly => {
                if free < Au::ZERO {
                    return (safe(free / 2), Au::ZERO);
                }
                let b = free / (n as i32 + 1);
                (b, b)
            }
        };
        if a.safety == AlignSafety::Safe {
            (safe(pos), between)
        } else {
            (pos, between)
        }
    }

    /// §9.6 steps 13-14 for the items of one line: auto margins and `align-self`.
    fn align_cross_in_line(&self, items: &mut [Item], line: &mut Line) {
        let l = line.cross;
        // The baseline-sharing groups with the final cross sizes.
        let (mut max_a, mut max_d) = (Au::ZERO, Au::ZERO);
        for &i in &line.items {
            let it = &mut items[i];
            if it.collapsed || it.baseline_group == 0 {
                continue;
            }
            let r = it.kept.as_ref().unwrap().1.clone();
            let b = self.item_baseline(&r, it.cross, it.align.position == SelfPosition::LastBaseline);
            if it.baseline_group == 1 {
                it.baseline_dist = it.m(2) + b;
                max_a = max_a.max(it.baseline_dist);
            } else {
                it.baseline_dist = it.cross - b + it.m(3);
                max_d = max_d.max(it.baseline_dist);
            }
        }
        line.max_first.0 = max_a;
        line.max_last.0 = max_d;
        for &i in &line.items {
            let it = &mut items[i];
            if it.collapsed {
                continue;
            }
            let outer = it.cross + it.margins_cross();
            let (m2, m3) = (it.m(2), it.m(3));
            it.used_margin[2] = m2;
            it.used_margin[3] = m3;
            // Step 13: "Resolve cross-axis auto margins."
            if it.margin[2].is_none() || it.margin[3].is_none() {
                let autos = it.margin[2..].iter().filter(|m| m.is_none()).count() as i32;
                if outer < l {
                    // "distribute the difference in those sizes equally to the auto margins."
                    let diff = l - outer;
                    let each = diff / autos;
                    if it.margin[2].is_none() {
                        it.used_margin[2] = each;
                    }
                    if it.margin[3].is_none() {
                        it.used_margin[3] = l - it.cross - it.used_margin[2];
                    }
                    it.pos_cross = it.used_margin[2];
                } else {
                    // "if the block-start or inline-start margin (whichever is in the cross axis)
                    // is auto, set it to zero. Set the opposite margin so that the outer cross
                    // size of the item equals the cross size of its flex line."
                    let logical_start_is_cross_start = !self.axes.cross_reversed;
                    let (ls, le) = if logical_start_is_cross_start { (2, 3) } else { (3, 2) };
                    let start_m = it.margin[ls].unwrap_or_default();
                    it.used_margin[ls] = start_m;
                    it.used_margin[le] = l - it.cross - start_m;
                    it.pos_cross = it.used_margin[2];
                }
                continue;
            }
            // Step 14: "Align all flex items along the cross-axis per align-self."
            let free = l - outer;
            let offset = match it.baseline_group {
                // "the item with the largest distance between its baseline and its cross-start
                // margin edge is placed flush against the cross-start edge of the line."
                1 => max_a - it.baseline_dist,
                2 => l - (max_d - it.baseline_dist) - outer,
                _ => self.self_offset(it, free),
            };
            it.pos_cross = offset + m2;
        }
    }

    /// The offset of an item's outer cross-start edge in its line for `align-self` (§8.3,
    /// css-align-3 §6).
    fn self_offset(&self, it: &Item, free: Au) -> Au {
        use SelfPosition::*;
        let reversed = self.axes.cross_reversed;
        let start = if reversed { free } else { Au::ZERO };
        let end = if reversed { Au::ZERO } else { free };
        // The item's own start side along the cross axis (self-start).
        let own_side = if it.inline_is_main { LogicalSide::BlockStart } else { LogicalSide::InlineStart };
        let own_start_is_cross_start =
            it.own_wm.physical_side(own_side) == self.wm().physical_side(self.axes.cross_sides().0);
        let self_start = if own_start_is_cross_start { Au::ZERO } else { free };
        let self_end = if own_start_is_cross_start { free } else { Au::ZERO };
        let mut safe_forced = false;
        let pos = match it.align.position {
            Auto | Normal | Stretch | FlexStart | Left | Right => Au::ZERO,
            FlexEnd => free,
            Center => free / 2,
            Start => start,
            End => end,
            SelfStart => self_start,
            SelfEnd => self_end,
            // Items that cannot take part in baseline alignment: "The fallback alignment for
            // first baseline is safe self-start ... for last baseline is safe self-end."
            Baseline => {
                safe_forced = true;
                self_start
            }
            LastBaseline => {
                safe_forced = true;
                self_end
            }
        };
        if (it.align.safety == AlignSafety::Safe || safe_forced) && free < Au::ZERO {
            start
        } else {
            pos
        }
    }

    /// Step 16: place the lines in the cross axis.
    fn align_lines(&self, lines: &mut [Line], cross_size: Au) {
        let n = lines.len();
        if self.single_line {
            // "Note, this property has no effect on a single-line flex container."
            lines[0].pos = Au::ZERO;
            return;
        }
        let gaps = self.cross_gap * (n as i32 - 1);
        let sum: Au = lines.iter().map(|l| l.cross).sum::<Au>() + gaps;
        let free = cross_size - sum;
        let (start, between) = self.distribute(self.style.align_content(), free, n, false);
        let mut left = leftover(self.style.align_content(), free, n);
        let mut cursor = start;
        for line in lines.iter_mut() {
            let between = between + Au(if left > 0 { left -= 1; 1 } else { 0 });
            line.pos = cursor;
            cursor = cursor + line.cross + self.cross_gap + between;
        }
    }

    /// §8.5 Flex Container Baselines, from the content box's block-start edge.
    fn container_baselines(
        &self,
        items: &[Item],
        lines: &[Line],
        placed: &[Option<usize>],
        children: &[ChildFragment],
    ) -> (Option<Au>, Option<Au>) {
        let wm = self.wm();
        // An item's first/last baseline in the container's block axis, from the content box's
        // block-start edge; synthesized from its border box (line-under: block-end) if none.
        let baseline_of = |i: usize, last: bool, synth: bool| -> Option<Au> {
            let c = &children[placed[i]?];
            let fr = &c.fragment;
            let size = fr.size_in(wm);
            if fr.writing_mode.is_orthogonal_to(wm) {
                return if synth { Some(c.offset.block + size.block) } else { None };
            }
            let b = if last { fr.last_baseline } else { fr.first_baseline };
            let b = match b {
                Some(b) => b,
                None if synth => size.block,
                None => return None,
            };
            let same = fr.writing_mode.physical_side(LogicalSide::BlockStart) == wm.physical_side(LogicalSide::BlockStart);
            Some(if same { c.offset.block + b } else { c.offset.block + size.block - b })
        };
        let live = |line: &Line| -> Vec<usize> { line.items.iter().copied().filter(|&i| !items[i].collapsed).collect() };
        if lines.is_empty() || items.iter().all(|it| it.collapsed) {
            return (None, None);
        }
        if self.axes.row {
            // Main-axis baseline set: "1. If any of the flex items on the flex container's
            // startmost flex line participate in first baseline alignment ... 2. ... last
            // baseline alignment ... 3. Otherwise, if any flex items in the startmost flex line
            // have a baseline set along the main axis, take the baseline set from the first such
            // flex item ... 4. Otherwise ... synthesize a baseline set from the startmost flex
            // item on the startmost line." Last baselines are analogous.
            let pick = |line: &Line, last: bool| -> Option<Au> {
                let items_in = live(line);
                if items_in.is_empty() {
                    return None;
                }
                // Items in first (last) baseline alignment: aligned by that baseline preference.
                for want_last in [last, !last] {
                    let found = items_in.iter().find(|&&i| {
                        items[i].baseline_group != 0 && (items[i].align.position == SelfPosition::LastBaseline) == want_last
                    });
                    if let Some(&i) = found {
                        return baseline_of(i, want_last, true);
                    }
                }
                let ordered: Vec<usize> = if last { items_in.iter().rev().copied().collect() } else { items_in.clone() };
                for &i in &ordered {
                    if items[i].inline_is_main {
                        if let Some(b) = baseline_of(i, last, false) {
                            return Some(b);
                        }
                    }
                }
                // The startmost item in the inline direction.
                let startmost = if last != self.axes.main_reversed { *items_in.last().unwrap() } else { items_in[0] };
                baseline_of(startmost, last, true)
            };
            // The startmost line is the one nearest the block-start edge.
            let (first_line, last_line) = if self.axes.cross_reversed { (lines.last().unwrap(), &lines[0]) } else { (&lines[0], lines.last().unwrap()) };
            (pick(first_line, false), pick(last_line, true))
        } else {
            // Cross-axis baseline set: "generated from the alignment baseline of the
            // startmost/endmost flex item. (If that item has no alignment baseline parallel to
            // the flex container's cross axis, then one is first synthesized from its border
            // edges.)"
            let mut first: Option<(Au, usize)> = None;
            let mut last: Option<(Au, usize)> = None;
            for (i, it) in items.iter().enumerate() {
                if it.collapsed {
                    continue;
                }
                let Some(k) = placed[i] else { continue };
                let c = &children[k];
                let start = c.offset.block;
                let end = start + c.fragment.size_in(wm).block;
                if first.map_or(true, |(s, _)| start < s) {
                    first = Some((start, i));
                }
                if last.map_or(true, |(e, _)| end >= e) {
                    last = Some((end, i));
                }
            }
            (first.and_then(|(_, i)| baseline_of(i, false, true)), last.and_then(|(_, i)| baseline_of(i, true, true)))
        }
    }

    /// §4.1: an absolutely positioned child at its static position: "where the margin edges
    /// of the child would be positioned if it were the sole flex item in the flex container,
    /// assuming both the child and the flex container were fixed-size boxes of their used
    /// size. (For this purpose, the child's auto margins are treated as zero.)" In the cross
    /// axis it is aligned by align-self within the content box (css-align-3 §6.2). Returns the
    /// corner of its margin box at the inline-start and block-start sides, from the content
    /// box, which positioned layout takes as its static position.
    fn static_position(&self, child: NodeId, c_main: Au, c_cross: Au) -> LogicalVec {
        let wm = self.wm();
        let (inline, block) = if self.axes.row { (c_main, c_cross) } else { (c_cross, c_main) };
        let mut space = ConstraintSpace::new(wm, inline, Some(block), self.item_space.initial_containing_block);
        space.inline_sizing = InlineSizing::ShrinkToFit;
        space.establishes_bfc = true;
        let r = layout_block_level(self.tree, child, &space);
        let size = r.fragment.size_in(wm);
        let (ms, mc) = (self.axes.main_sides(), self.axes.cross_sides());
        let mg = |s: LogicalSide| r.margin.get(s);
        let outer_main = self.axes.main(size) + mg(ms.0) + mg(ms.1);
        let outer_cross = self.axes.cross(size) + mg(mc.0) + mg(mc.1);
        let (pm, _) = self.distribute(self.style.justify_content(), c_main - outer_main, 1, true);
        let st = self.tree.style(child);
        let mut align = st.align_self();
        if align.position == SelfPosition::Auto {
            align = self.style.align_items();
        }
        let tmp = Item {
            align,
            own_wm: st.writing_mode(),
            inline_is_main: self.axes.row != st.writing_mode().is_orthogonal_to(wm),
            ..self.make_item(child)
        };
        let pc = self.self_offset(&tmp, c_cross - outer_cross);
        let main_pos = pm + mg(ms.0);
        let cross_pos = pc + mg(mc.0);
        let main_off = if self.axes.main_reversed { c_main - main_pos - self.axes.main(size) } else { main_pos };
        let cross_off = if self.axes.cross_reversed { c_cross - cross_pos - self.axes.cross(size) } else { cross_pos };
        let offset = if self.axes.row { LogicalVec::new(main_off, cross_off) } else { LogicalVec::new(cross_off, main_off) };
        LogicalVec::new(offset.inline - r.margin.inline_start, offset.block - r.margin.block_start)
    }

    /// Put back in the tree the positioned boxes the item's kept layout handed up: the item
    /// may have been laid out at other sizes since (measuring), and the box's `out_of_flow`
    /// belongs to its last layout. The cache keeps them per result, so this is a lookup.
    fn restore_out_of_flow(&self, it: &Item) {
        if let Some(((main, cross, content_main), _)) = it.kept {
            let (inline, block) = if self.axes.row { (main, cross) } else { (cross, main) };
            let ov = SizeOverride { inline, block, own_block_from_content: content_main && !it.inline_is_main };
            layout_overridden(self.tree, it.id, &self.item_space, &ov);
        }
    }
}

/// One item of a line for §9.7, in app units (f64).
#[derive(Clone, Copy, Debug)]
struct FlexInput {
    base: f64,
    hypo: f64,
    /// The clamp of step 4.d: [lo, hi], lo <= hi.
    lo: f64,
    hi: f64,
    /// The flex grow or shrink factor, whichever is in use.
    factor: f64,
    /// The inner (content-box) flex base size, for the scaled flex shrink factor.
    inner_base: f64,
    margins: f64,
}

/// A total violation this close to zero is zero (rounding of sums in app units).
const ZERO_VIOLATION: f64 = 0.01;

/// §9.7 steps 2-5 for one line: each item's target main size. Lines of up to 32 items run the
/// loop as written; longer lines run the same rounds in O(n log n) (`freeze_loop_fast`), which
/// the tests check against the loop as written.
fn resolve_targets(items: &[FlexInput], avail: f64, grow: bool) -> Vec<f64> {
    if items.len() <= 32 {
        freeze_loop_simple(items, avail, grow)
    } else {
        freeze_loop_fast(items, avail, grow)
    }
}

/// The weight an unfrozen item takes of the remaining free space: its flex grow factor, or
/// "its flex shrink factor by its inner flex base size ... its scaled flex shrink factor"
/// (a negative inner base counts as zero).
fn weight(it: &FlexInput, grow: bool) -> f64 {
    if grow { it.factor } else { it.factor * it.inner_base.max(0.0) }
}

/// "2. Size inflexible items. Freeze, setting its target main size to its hypothetical main
/// size, any item that has a flex factor of zero; if using the flex grow factor: any item that
/// has a flex base size greater than its hypothetical main size; if using the flex shrink
/// factor: any item that has a flex base size smaller than its hypothetical main size."
fn initially_frozen(it: &FlexInput, grow: bool) -> bool {
    it.factor == 0.0 || (grow && it.base > it.hypo) || (!grow && it.base < it.hypo)
}

/// The share of the remaining free space per unit of weight (the target is base + r x weight):
/// "If the remaining free space is non-zero, distribute it proportional to the flex factors."
/// Shrinking takes "a fraction of the absolute value of the remaining free space".
fn per_weight(remaining: f64, sum_weights: f64, grow: bool) -> f64 {
    if remaining == 0.0 || sum_weights <= 0.0 {
        0.0
    } else if grow {
        remaining / sum_weights
    } else {
        -remaining.abs() / sum_weights
    }
}

/// "b. Calculate the remaining free space as for initial free space, above. If the sum of the
/// unfrozen flex items' flex factors is less than one, multiply the initial free space by this
/// sum. If the magnitude of this value is less than the magnitude of the remaining free space,
/// use this as the remaining free space."
fn remaining_free(remaining: f64, initial: f64, sum_factors: f64) -> f64 {
    if sum_factors < 1.0 {
        let v = initial * sum_factors;
        if v.abs() < remaining.abs() {
            return v;
        }
    }
    remaining
}

/// §9.7 as written: each round touches every unfrozen item.
fn freeze_loop_simple(items: &[FlexInput], avail: f64, grow: bool) -> Vec<f64> {
    let mut target: Vec<f64> = items.iter().map(|it| it.base).collect();
    let mut unfrozen: Vec<usize> = Vec::new();
    let (mut frozen_outer, mut unfrozen_base_outer) = (0.0, 0.0);
    for (i, it) in items.iter().enumerate() {
        if initially_frozen(it, grow) {
            target[i] = it.hypo;
            frozen_outer += it.hypo + it.margins;
        } else {
            unfrozen.push(i);
            unfrozen_base_outer += it.base + it.margins;
        }
    }
    // "3. Calculate initial free space. Sum the outer sizes of all items on the line, and
    // subtract this from the flex container's inner main size. For frozen items, use their
    // outer target main size; for other items, use their outer flex base size."
    let initial = avail - frozen_outer - unfrozen_base_outer;
    // "4. Loop: a. Check for flexible items. If all the flex items on the line are frozen,
    // exit this loop."
    while !unfrozen.is_empty() {
        let sum_factors: f64 = unfrozen.iter().map(|&i| items[i].factor).sum();
        let remaining = remaining_free(avail - frozen_outer - unfrozen_base_outer, initial, sum_factors);
        let sum_w: f64 = unfrozen.iter().map(|&i| weight(&items[i], grow)).sum();
        let r = per_weight(remaining, sum_w, grow);
        // "d. Fix min/max violations. Clamp each non-frozen item's target main size by its used
        // min and max main sizes and floor its content-box size at zero. If the item's target
        // main size was made smaller by this, it's a max violation. If the item's target main
        // size was made larger by this, it's a min violation."
        let mut total = 0.0;
        let mut viol = Vec::with_capacity(unfrozen.len());
        for &i in &unfrozen {
            let it = &items[i];
            let t = it.base + r * weight(it, grow);
            let c = t.min(it.hi).max(it.lo);
            total += c - t;
            viol.push(if c < t { -1i8 } else if c > t { 1 } else { 0 });
            target[i] = c;
        }
        // "e. Freeze over-flexed items. The total violation is the sum of the adjustments from
        // the previous step. If the total violation is: Zero: Freeze all items. Positive:
        // Freeze all the items with min violations. Negative: Freeze all the items with max
        // violations."
        let sign = if total.abs() < ZERO_VIOLATION { 0 } else if total > 0.0 { 1 } else { -1 };
        let mut still = Vec::with_capacity(unfrozen.len());
        for (k, &i) in unfrozen.iter().enumerate() {
            if sign == 0 || viol[k] == sign {
                frozen_outer += target[i] + items[i].margins;
                unfrozen_base_outer -= items[i].base + items[i].margins;
            } else {
                still.push(i);
            }
        }
        unfrozen = still;
        // "f. Return to the start of this loop."
    }
    target
}

/// A Fenwick tree of (sum, weight) pairs over positions, with removal.
struct Fenwick {
    t: Vec<(f64, f64)>,
}

impl Fenwick {
    fn new(n: usize) -> Self {
        Fenwick { t: vec![(0.0, 0.0); n + 1] }
    }
    fn add(&mut self, pos: usize, v: (f64, f64)) {
        let mut i = pos + 1;
        while i < self.t.len() {
            self.t[i].0 += v.0;
            self.t[i].1 += v.1;
            i += i & i.wrapping_neg();
        }
    }
    /// The sums over positions [0, n).
    fn prefix(&self, n: usize) -> (f64, f64) {
        let (mut s, mut w) = (0.0, 0.0);
        let mut i = n;
        while i > 0 {
            s += self.t[i].0;
            w += self.t[i].1;
            i -= i & i.wrapping_neg();
        }
        (s, w)
    }
}

/// The next position not yet taken, from `p` on (path-halving union-find).
fn next_free(next: &mut [usize], mut p: usize) -> usize {
    while next[p] != p {
        next[p] = next[next[p]];
        p = next[p];
    }
    p
}

/// The same rounds as `freeze_loop_simple`, in O(n log n) over the whole loop.
///
/// With the target of an unfrozen item `base + r x w` (r the share per unit of weight this
/// round, w its weight), it is a max violation exactly when r > a = (hi - base) / w and a min
/// violation exactly when r < b = (lo - base) / w (for w = 0 the condition does not depend on
/// r, and a and b are -inf or +inf). Sorting the items once by a and by b, each round finds its
/// violators as a prefix of each order (binary search), the total violation from prefix sums
/// (Fenwick trees), and freezes them by walking those prefixes, skipping items frozen before;
/// each item is frozen once.
fn freeze_loop_fast(items: &[FlexInput], avail: f64, grow: bool) -> Vec<f64> {
    let n = items.len();
    let mut target: Vec<f64> = items.iter().map(|it| it.base).collect();
    let mut frozen = vec![false; n];
    let (mut frozen_outer, mut unfrozen_base_outer, mut sum_factors, mut sum_w) = (0.0, 0.0, 0.0, 0.0);
    let mut live = 0usize;
    for (i, it) in items.iter().enumerate() {
        if initially_frozen(it, grow) {
            target[i] = it.hypo;
            frozen[i] = true;
            frozen_outer += it.hypo + it.margins;
        } else {
            unfrozen_base_outer += it.base + it.margins;
            sum_factors += it.factor;
            sum_w += weight(it, grow);
            live += 1;
        }
    }
    let initial = avail - frozen_outer - unfrozen_base_outer;
    let w: Vec<f64> = items.iter().map(|it| weight(it, grow)).collect();
    let a: Vec<f64> = (0..n)
        .map(|i| {
            let it = &items[i];
            if w[i] > 0.0 { (it.hi - it.base) / w[i] } else if it.base > it.hi { f64::NEG_INFINITY } else { f64::INFINITY }
        })
        .collect();
    let b: Vec<f64> = (0..n)
        .map(|i| {
            let it = &items[i];
            if w[i] > 0.0 { (it.lo - it.base) / w[i] } else if it.base < it.lo { f64::INFINITY } else { f64::NEG_INFINITY }
        })
        .collect();
    // Unfrozen items by a ascending and by b descending.
    let mut by_a: Vec<usize> = (0..n).filter(|&i| !frozen[i]).collect();
    let mut by_b = by_a.clone();
    by_a.sort_by(|&x, &y| a[x].total_cmp(&a[y]));
    by_b.sort_by(|&x, &y| b[y].total_cmp(&b[x]));
    let m = by_a.len();
    let a_sorted: Vec<f64> = by_a.iter().map(|&i| a[i]).collect();
    let b_sorted: Vec<f64> = by_b.iter().map(|&i| b[i]).collect();
    let (mut pos_a, mut pos_b) = (vec![0usize; n], vec![0usize; n]);
    let (mut fa, mut fb) = (Fenwick::new(m), Fenwick::new(m));
    for (p, &i) in by_a.iter().enumerate() {
        pos_a[i] = p;
        // A max violator adds (hi - base) - r w.
        fa.add(p, (if items[i].hi.is_finite() { items[i].hi - items[i].base } else { 0.0 }, w[i]));
    }
    for (p, &i) in by_b.iter().enumerate() {
        pos_b[i] = p;
        fb.add(p, (items[i].lo - items[i].base, w[i]));
    }
    // Skip lists over each order (index m is the end).
    let mut next_a: Vec<usize> = (0..=m).collect();
    let mut next_b: Vec<usize> = (0..=m).collect();
    let mut freeze = |i: usize, t: f64, target: &mut Vec<f64>, state: &mut (f64, f64, f64, f64, usize), fa: &mut Fenwick, fb: &mut Fenwick, next_a: &mut Vec<usize>, next_b: &mut Vec<usize>| {
        target[i] = t;
        frozen[i] = true;
        state.0 += t + items[i].margins;
        state.1 -= items[i].base + items[i].margins;
        state.2 -= items[i].factor;
        state.3 -= w[i];
        state.4 -= 1;
        let pa = pos_a[i];
        fa.add(pa, (-(if items[i].hi.is_finite() { items[i].hi - items[i].base } else { 0.0 }), -w[i]));
        next_a[pa] = pa + 1;
        let pb = pos_b[i];
        fb.add(pb, (-(items[i].lo - items[i].base), -w[i]));
        next_b[pb] = pb + 1;
    };
    let mut state = (frozen_outer, unfrozen_base_outer, sum_factors, sum_w, live);
    while state.4 > 0 {
        let remaining = remaining_free(avail - state.0 - state.1, initial, state.2);
        let r = per_weight(remaining, state.3, grow);
        let na = a_sorted.partition_point(|&x| x < r);
        let nb = b_sorted.partition_point(|&x| x > r);
        let (sa, wa) = fa.prefix(na);
        let (sb, wb) = fb.prefix(nb);
        let total = (sa - r * wa) + (sb - r * wb);
        let sign = if total.abs() < ZERO_VIOLATION { 0 } else if total > 0.0 { 1 } else { -1 };
        if sign == 0 {
            // Freeze all, each at its clamped target.
            let mut p = next_free(&mut next_a, 0);
            while p < m {
                let i = by_a[p];
                let t = (items[i].base + r * w[i]).min(items[i].hi).max(items[i].lo);
                freeze(i, t, &mut target, &mut state, &mut fa, &mut fb, &mut next_a, &mut next_b);
                p = next_free(&mut next_a, p);
            }
        } else if sign > 0 {
            let mut p = next_free(&mut next_b, 0);
            while p < nb {
                let i = by_b[p];
                freeze(i, items[i].lo, &mut target, &mut state, &mut fa, &mut fb, &mut next_a, &mut next_b);
                p = next_free(&mut next_b, p);
            }
        } else {
            let mut p = next_free(&mut next_a, 0);
            while p < na {
                let i = by_a[p];
                freeze(i, items[i].hi, &mut target, &mut state, &mut fa, &mut fb, &mut next_a, &mut next_b);
                p = next_free(&mut next_a, p);
            }
        }
    }
    target
}

/// The min-content and max-content sizes of a flex container's content box in its own
/// inline axis (§9.9).
pub(crate) fn intrinsic_flex_sizes<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> IntrinsicSizes {
    let style = tree.style(id);
    let wm = style.writing_mode();
    let axes = Axes::new(style);
    let single_line = style.flex_wrap() == FlexWrap::Nowrap;
    let children: Vec<NodeId> = tree
        .box_children(id)
        .filter(|&c| matches!(tree.kind(c), NodeKind::Text(_)) || !tree.style(c).position().is_out_of_flow())
        .collect();
    if axes.row {
        // §9.9.1, the Web-compatible algorithm: "For the max-content size of a flex
        // container, take the sum of the max-content contributions of all the non-collapsed
        // flex items." "For the min-content size of a single-line container, take the sum of
        // the min-content contributions." Multi-line: "the min-content main size is simply the
        // largest min-content contribution of all the non-collapsed flex items."
        let gap = style.column_gap().resolve_or_zero(None).non_negative();
        let mut sum = IntrinsicSizes::ZERO;
        let mut largest_min = Au::ZERO;
        let mut n = 0;
        for c in children {
            if !matches!(tree.kind(c), NodeKind::Text(_)) && tree.style(c).visibility() == Visibility::Collapse {
                continue;
            }
            let k = row_item_contributions(tree, c, wm, if single_line { definite_inner_block(style, wm) } else { None });
            sum = IntrinsicSizes::new(sum.min_content + k.min_content, sum.max_content + k.max_content);
            largest_min = largest_min.max(k.min_content);
            n += 1;
        }
        let gaps = gap * (n.max(1) - 1);
        let max = sum.max_content + gaps;
        let min = if single_line { sum.min_content + gaps } else { largest_min };
        IntrinsicSizes::new(min.min(max), max)
    } else {
        // §9.9.2: "The min-content/max-content cross size of a single-line flex container is
        // the largest min-content contribution/max-content contribution (respectively) of its
        // flex items."
        let contribs: Vec<(NodeId, IntrinsicSizes)> = children.iter().map(|&c| (c, intrinsic_contribution(tree, c, wm))).collect();
        let largest = contribs.iter().fold(IntrinsicSizes::ZERO, |a, (_, k)| a.max(*k));
        if single_line {
            return largest;
        }
        // Multi-line column: "The max-content cross size is the sum of the flex line cross
        // sizes resulting from sizing the flex container under a cross-axis max-content
        // constraint, using the largest max-content cross-size contribution among the flex
        // items as the available space in the cross axis for each of the flex items during
        // layout." Lines break only where the main size is definite.
        let bm = BoxModel::resolve(style, wm, None);
        let sizing = LogicalSizing::from_style(style, wm);
        let bp_b = bm.border_padding_block();
        let fixed = |s: Size| match s {
            Size::Length(l) => Some((to_border_box(l, bp_b, style.box_sizing()) - bp_b).non_negative()),
            _ => None,
        };
        let limit = fixed(sizing.block).or(fixed(sizing.max_block));
        let Some(limit) = limit else { return largest };
        let space = {
            let mut s = ConstraintSpace::new(wm, largest.max_content, None, PhysicalSize::default());
            s.establishes_bfc = true;
            s
        };
        let row_gap = style.row_gap().resolve_or_zero(Some(limit)).non_negative();
        let col_gap = style.column_gap().resolve_or_zero(None).non_negative();
        let mut total = Au::ZERO;
        let mut line_cross = Au::ZERO;
        let mut used = Au::ZERO;
        let mut in_line = 0;
        let mut lines = 0;
        for (c, k) in contribs {
            let main_outer = if let NodeKind::Text(m) = tree.kind(c) {
                m.block
            } else {
                let cbm = BoxModel::resolve(tree.style(c), wm, None);
                let margins_i = cbm.margin.inline_start.unwrap_or_default() + cbm.margin.inline_end.unwrap_or_default();
                let ov = SizeOverride { inline: Some((k.max_content - margins_i).max(cbm.border_padding_inline())), block: None, own_block_from_content: false };
                let r = layout_overridden(tree, c, &space, &ov);
                r.fragment.size_in(wm).block + cbm.margin.block_start.unwrap_or_default() + cbm.margin.block_end.unwrap_or_default()
            };
            let gap = if in_line == 0 { Au::ZERO } else { row_gap };
            if in_line > 0 && used + gap + main_outer > limit {
                total += line_cross;
                lines += 1;
                line_cross = Au::ZERO;
                used = Au::ZERO;
                in_line = 0;
            }
            used = used + if in_line == 0 { Au::ZERO } else { row_gap } + main_outer;
            line_cross = line_cross.max(k.max_content);
            in_line += 1;
        }
        if in_line > 0 {
            total += line_cross;
            lines += 1;
        }
        let max = total + col_gap * (lines.max(1) - 1);
        IntrinsicSizes::new(largest.min_content.min(max), max.max(largest.min_content))
    }
}

/// §9.9.3 "Flex Item Intrinsic Size Contributions" in a row container's main (inline) axis:
/// "the larger of its outer min-content size and outer preferred size if that is not an
/// automatic size ... capped by the item's flex base size if the item is not growable,
/// floored by the item's flex base size if the item is not shrinkable, and then further
/// clamped by the item's min/max main size." Percentages behave as auto (css-sizing-3 §5.2.1).
/// A container's inner block size when its style fixes it (a length; percentages behave as
/// auto while intrinsic sizes are found), clamped by its min and max block sizes.
fn definite_inner_block<S: StyleSource>(style: &S, wm: WritingMode) -> Option<Au> {
    let bm = BoxModel::resolve(style, wm, None);
    let sizing = LogicalSizing::from_style(style, wm);
    let bp = bm.border_padding_block();
    let len = |s: Size| match s {
        Size::Length(l) => Some(to_border_box(l, bp, style.box_sizing())),
        _ => None,
    };
    let b = len(sizing.block)?;
    let b = clamp(b, len(sizing.min_block).unwrap_or(bp), len(sizing.max_block).unwrap_or(Au::MAX));
    Some((b - bp).non_negative())
}

/// `container_cross`: the inner cross size of a single-line container when definite, which a
/// stretched item takes as its definite cross size (§9.8, 3), for its aspect ratio to carry
/// into the main axis.
fn row_item_contributions<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, wm: WritingMode, container_cross: Option<Au>) -> IntrinsicSizes {
    if let NodeKind::Text(m) = tree.kind(id) {
        return IntrinsicSizes::new(m.min_inline, m.max_inline.max(m.min_inline));
    }
    let st = tree.style(id);
    let bm = BoxModel::resolve(st, wm, None);
    let bp = bm.border_padding_inline();
    let margins = bm.margin.inline_start.unwrap_or_default() + bm.margin.inline_end.unwrap_or_default();
    let sz = LogicalSizing::from_style(st, wm);
    let bs = st.box_sizing();
    let natural = if let NodeKind::Replaced(n) = tree.kind(id) { n.effective_ratio() } else { None };
    let ratio = used_aspect_ratio(st.aspect_ratio(), natural);
    let bp_b = bm.border_padding_block();
    let stretched = matches!(st.align_self().position, SelfPosition::Stretch | SelfPosition::Normal)
        || (st.align_self().position == SelfPosition::Auto
            && matches!(tree.style(tree.parent(id).unwrap_or(id)).align_items().position, SelfPosition::Stretch | SelfPosition::Normal | SelfPosition::Auto));
    let cross_margins_auto = bm.margin.block_start.is_none() || bm.margin.block_end.is_none();
    let cross_fixed = match sz.block {
        Size::Length(l) => Some(to_border_box(l, bp_b, bs)),
        // `stretch` fills the container's cross size whatever the alignment (css-sizing-4 §3.1).
        Size::Stretch => container_cross.map(|c| {
            let m = bm.margin.block_start.unwrap_or_default() + bm.margin.block_end.unwrap_or_default();
            (c - m).max(bp_b)
        }),
        Size::Auto if stretched && !cross_margins_auto => container_cross.map(|c| {
            let m = bm.margin.block_start.unwrap_or_default() + bm.margin.block_end.unwrap_or_default();
            (c - m).max(bp_b)
        }),
        // A percentage of the container's cross size, when that is definite (css-sizing-3
        // §5.2.1: a percentage only behaves as auto when its base is indefinite).
        Size::Percent(_) | Size::Calc(..) if container_cross.is_some() => sz
            .block
            .length_percentage()
            .and_then(|lp| lp.resolve(container_cross))
            .map(|l| to_border_box(l, bp_b, bs)),
        _ => None,
    };
    if st.writing_mode().is_orthogonal_to(wm) {
        // Its main size is its own block size, laid out in the container's cross size when
        // that is definite, and in its stretched cross size when it has one (css-writing-modes-4
        // §7.3, css-flexbox-1 §9.8, 3).
        return crate::sizing::orthogonal_contribution(tree, id, wm, container_cross, cross_fixed);
    }
    let mut intr = intrinsic_content_sizes(tree, id).plus(bp);
    // A replaced item whose width or max-width is a percentage is compressible: its min-content
    // contribution is zero (css-sizing-3 §5.2.2), as `intrinsic_contribution` takes it.
    let percent = |s: Size| matches!(s, Size::Percent(_) | Size::Calc(..));
    if matches!(tree.kind(id), NodeKind::Replaced(_)) && (percent(sz.inline) || percent(sz.max_inline)) {
        intr.min_content = bp;
    }
    let fixed = |s: Size| -> Option<Au> {
        match s {
            Size::Length(l) => Some(to_border_box(l, bp, bs)),
            Size::MinContent => Some(intr.min_content),
            Size::MaxContent | Size::FitContent(_) => Some(intr.max_content),
            _ => None,
        }
    };
    let preferred = fixed(sz.inline);
    let transferred = match (ratio, cross_fixed) {
        (Some(r), Some(c)) => Some(ratio_size(c, bp_b, bp, crate::sizing::ratio_box_sizing(st.aspect_ratio(), natural, bs), r, wm.is_vertical())),
        _ => None,
    };
    // Flex base size under a min-content / max-content constraint (§9.2 step 3.C).
    let base = |max: bool| -> Au {
        let s = match st.flex_basis() {
            FlexBasis::Content => None,
            FlexBasis::Size(Size::Auto) => Some(sz.inline),
            FlexBasis::Size(s) => Some(s),
        };
        if let Some(Size::Length(l)) = s {
            return match bs {
                BoxSizing::ContentBox => l + bp,
                BoxSizing::BorderBox => l,
            };
        }
        if let Some(v) = s.and_then(fixed) {
            return v;
        }
        if let Some(t) = transferred {
            return t;
        }
        if max { intr.max_content } else { intr.min_content }
    };
    let max_main = match sz.max_inline {
        Size::Auto | Size::None => Au::MAX,
        s => fixed(s).unwrap_or(Au::MAX),
    };
    let min_main = match sz.min_inline {
        Size::Auto if !(st.overflow_x().is_scroll_container() || st.overflow_y().is_scroll_container()) => {
            let content = intr.min_content;
            let mut m = match transferred {
                Some(t) if matches!(tree.kind(id), NodeKind::Replaced(_)) => content.min(t),
                Some(t) => content.max(t),
                None => content,
            };
            if let Some(p) = preferred {
                m = m.min(p);
            }
            m.min(max_main)
        }
        Size::Auto | Size::None => bp,
        s => fixed(s).unwrap_or(bp),
    };
    let contribution = |own: Au, max: bool| -> Au {
        let mut c = preferred.map_or(own, |p| own.max(p));
        let b = base(max);
        if st.flex_grow() <= 0.0 {
            c = c.min(b);
        }
        if st.flex_shrink() <= 0.0 {
            c = c.max(b);
        }
        clamp(c, min_main, max_main).max(bp) + margins
    };
    IntrinsicSizes::new(contribution(intr.min_content, false), contribution(intr.max_content, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small deterministic generator for the comparison below.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 33) as f64) / ((1u64 << 31) as f64)
        }
    }

    fn random_line(g: &mut Lcg, n: usize) -> Vec<FlexInput> {
        (0..n)
            .map(|_| {
                let base = (g.next() * 6000.0).round();
                let lo = if g.next() < 0.4 { (g.next() * 6000.0).round() } else { 0.0 };
                let hi = if g.next() < 0.4 { lo + (g.next() * 3000.0).round() } else { f64::INFINITY };
                let hypo = base.min(hi).max(lo);
                let factor = if g.next() < 0.1 { 0.0 } else { (g.next() * 4.0 * 4.0).round() / 4.0 };
                FlexInput { base, hypo, lo, hi, factor, inner_base: base, margins: (g.next() * 10.0).round() }
            })
            .collect()
    }

    #[test]
    fn fast_freeze_loop_matches_the_loop_as_written() {
        let mut g = Lcg(7);
        for round in 0..3000 {
            let n = 1 + (g.next() * 60.0) as usize;
            let line = random_line(&mut g, n);
            let sum: f64 = line.iter().map(|it| it.hypo + it.margins).sum();
            let avail = (sum * (0.3 + g.next() * 1.4)).round();
            let grow = sum < avail;
            let a = freeze_loop_simple(&line, avail, grow);
            let b = freeze_loop_fast(&line, avail, grow);
            for (x, y) in a.iter().zip(&b) {
                assert!((x - y).abs() < 0.5, "round {round}: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn fast_freeze_loop_with_many_rounds() {
        // Maxes spread so that each round freezes a few more items: the same targets as the
        // loop as written on 3,000 items, and the time on 50,000 items about four times that on
        // 12,500 (n log n; the square would be 16), whatever else the machine is doing.
        let line = |n: usize| -> Vec<FlexInput> {
            (0..n)
                .map(|i| FlexInput { base: 0.0, hypo: 0.0, lo: 0.0, hi: (i as f64 + 1.0) * 3.0, factor: 1.0 + (i % 3) as f64, inner_base: 0.0, margins: 0.0 })
                .collect()
        };
        let small = line(3000);
        let avail = 6_000_000.0;
        let a = freeze_loop_simple(&small, avail, true);
        let b = freeze_loop_fast(&small, avail, true);
        for (x, y) in a.iter().zip(&b) {
            assert!((x - y).abs() < 0.5);
        }
        let timed = |n: usize| -> f64 {
            let big = line(n);
            // About half the maxes' sum (1.5 n (n + 1)), so the rounds freeze items on both sides.
            let avail = 0.8 * n as f64 * (n as f64 + 1.0);
            let start = std::time::Instant::now();
            let b = freeze_loop_fast(&big, avail, true);
            let took = start.elapsed().as_secs_f64();
            let sum: f64 = b.iter().sum();
            assert!((sum - avail).abs() < 1.0, "{sum}");
            took
        };
        let quarter = timed(12_500);
        let all = timed(50_000);
        assert!(all < quarter * 8.0 || all < 0.5, "12,500 items {quarter} s, 50,000 items {all} s");
    }

    #[test]
    fn ratio_size_converts_both_ways() {
        assert_eq!(ratio_size(Au::from_px(200), Au::ZERO, Au::ZERO, BoxSizing::ContentBox, 2.0, true), Au::from_px(100));
        assert_eq!(ratio_size(Au::from_px(100), Au::ZERO, Au::ZERO, BoxSizing::ContentBox, 2.0, false), Au::from_px(200));
    }
}

/// The side across from `side`.
fn opposite(side: PhysicalSide) -> PhysicalSide {
    match side {
        PhysicalSide::Top => PhysicalSide::Bottom,
        PhysicalSide::Bottom => PhysicalSide::Top,
        PhysicalSide::Left => PhysicalSide::Right,
        PhysicalSide::Right => PhysicalSide::Left,
    }
}

/// The line-under side of a writing mode (css-writing-modes-4 §6.4): the bottom in horizontal
/// writing, the left in vertical writing (line-over is on the right), the right in
/// `sideways-lr`.
fn line_under(wm: WritingMode) -> PhysicalSide {
    match wm.block_flow {
        BlockFlow::HorizontalTb => PhysicalSide::Bottom,
        BlockFlow::SidewaysLr => PhysicalSide::Right,
        _ => PhysicalSide::Left,
    }
}

/// What `space-between` leaves over when the free space does not divide into whole units: one
/// unit more for each of the first gaps, so the last subject still ends at the end edge (as
/// browsers place them; WPT align-content-rounding).
fn leftover(a: ContentAlignment, free: Au, n: usize) -> i32 {
    if a.position != ContentPosition::SpaceBetween || free <= Au::ZERO || n <= 1 {
        return 0;
    }
    let gaps = n as i32 - 1;
    free.0 - (free.0 / gaps) * gaps
}
