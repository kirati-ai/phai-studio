//! Sizing: the box model in logical terms, sizing keywords, min/max clamping, `box-sizing`,
//! intrinsic sizes (css-sizing-3), replaced elements' sizes (CSS 2.2 §10.3.2, §10.4, §10.6.2).

use crate::geom::{Au, LogicalSides, PhysicalSides, WritingMode};
use crate::style::{AspectRatio, BoxSizing, Margin, StyleSource, Size};
use crate::tree::{BoxTree, NaturalSize, NodeId, NodeKind};

/// A box's min-content and max-content sizes (css-sizing-3 §2), in some inline axis.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct IntrinsicSizes {
    pub min_content: Au,
    pub max_content: Au,
}

impl IntrinsicSizes {
    pub const ZERO: IntrinsicSizes = IntrinsicSizes { min_content: Au::ZERO, max_content: Au::ZERO };

    pub fn new(min_content: Au, max_content: Au) -> Self {
        IntrinsicSizes { min_content, max_content }
    }

    /// Both sizes plus `by`.
    pub fn plus(self, by: Au) -> Self {
        IntrinsicSizes::new(self.min_content + by, self.max_content + by)
    }

    /// The larger of each.
    pub fn max(self, o: Self) -> Self {
        IntrinsicSizes::new(self.min_content.max(o.min_content), self.max_content.max(o.max_content))
    }

    /// The fit-content size in `available` (css-sizing-3 §2: "fit-content size",
    /// CSS 2.2 §10.3.5 "shrink-to-fit"): min(max-content, max(min-content, available)).
    pub fn shrink_to_fit(self, available: Au) -> Au {
        self.max_content.min(self.min_content.max(available))
    }
}

/// A box's sizing properties mapped to a writing mode's axes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LogicalSizing {
    pub inline: Size,
    pub block: Size,
    pub min_inline: Size,
    pub min_block: Size,
    pub max_inline: Size,
    pub max_block: Size,
}

impl LogicalSizing {
    pub fn from_style<S: StyleSource>(style: &S, wm: WritingMode) -> Self {
        if wm.is_vertical() {
            LogicalSizing {
                inline: style.height(),
                block: style.width(),
                min_inline: style.min_height(),
                min_block: style.min_width(),
                max_inline: style.max_height(),
                max_block: style.max_width(),
            }
        } else {
            LogicalSizing {
                inline: style.width(),
                block: style.height(),
                min_inline: style.min_width(),
                min_block: style.min_height(),
                max_inline: style.max_width(),
                max_block: style.max_height(),
            }
        }
    }
}

/// Border, padding and margins resolved in a writing mode (the containing block's).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BoxModel {
    pub border: LogicalSides<Au>,
    pub padding: LogicalSides<Au>,
    /// `None` for `auto`.
    pub margin: LogicalSides<Option<Au>>,
}

impl BoxModel {
    /// Percentages of padding and margins resolve against the containing block's inline size
    /// on every side (CSS 2.2 §8.3, §8.4; css-writing-modes-4 §7.2 for vertical modes);
    /// with no base they are zero (css-sizing-3 §5.2.1, for intrinsic contributions).
    pub fn resolve<S: StyleSource>(style: &S, wm: WritingMode, percentage_inline: Option<Au>) -> Self {
        let padding = style.padding().map(|p| p.resolve_or_zero(percentage_inline).non_negative());
        let margin: PhysicalSides<Option<Au>> = style.margin().map(|m| match m {
            Margin::Auto => None,
            Margin::LengthPercentage(lp) => Some(lp.resolve_or_zero(percentage_inline)),
        });
        BoxModel {
            border: LogicalSides::from_physical(&style.border_width().map(Au::non_negative), wm),
            padding: LogicalSides::from_physical(&padding, wm),
            margin: LogicalSides::from_physical(&margin, wm),
        }
    }

    pub fn border_padding_inline(&self) -> Au {
        self.border.inline_sum() + self.padding.inline_sum()
    }

    pub fn border_padding_block(&self) -> Au {
        self.border.block_sum() + self.padding.block_sum()
    }

    /// Border plus padding per side.
    pub fn border_padding(&self) -> LogicalSides<Au> {
        LogicalSides::new(
            self.border.inline_start + self.padding.inline_start,
            self.border.inline_end + self.padding.inline_end,
            self.border.block_start + self.padding.block_start,
            self.border.block_end + self.padding.block_end,
        )
    }
}

/// A specified size (of `box-sizing`'s box) turned into a border-box size, never smaller
/// than border plus padding (css-sizing-3 §4.4: the content box cannot be negative).
pub fn to_border_box(specified: Au, border_padding: Au, box_sizing: BoxSizing) -> Au {
    match box_sizing {
        BoxSizing::ContentBox => specified.non_negative() + border_padding,
        BoxSizing::BorderBox => specified.max(border_padding),
    }
}

/// What a sizing value means in the axis being sized. All results are border-box sizes.
pub(crate) struct AxisContext<'a> {
    /// What percentages resolve against; `None` when indefinite.
    pub percentage_base: Option<Au>,
    pub border_padding: Au,
    pub box_sizing: BoxSizing,
    /// The stretch-fit size (css-sizing-3 §2: "stretch fit"): the available space less
    /// margins, as a border box; `None` when the available space is indefinite.
    pub stretch: Option<Au>,
    /// Border-box min-content and max-content sizes, computed only when a keyword asks.
    pub intrinsic: &'a mut dyn FnMut() -> IntrinsicSizes,
}

impl AxisContext<'_> {
    /// A preferred size (`width`/`height`): `None` for `auto`, or when the value cannot be
    /// resolved and so behaves as `auto` (a percentage against an indefinite size, CSS 2.2
    /// §10.5; `stretch` in an indefinite space).
    pub fn preferred(&mut self, size: Size) -> Option<Au> {
        match size {
            Size::Auto | Size::None => None,
            Size::Length(_) | Size::Percent(_) | Size::Calc(..) => {
                let lp = size.length_percentage().unwrap();
                lp.resolve(self.percentage_base).map(|v| to_border_box(v, self.border_padding, self.box_sizing))
            }
            Size::MinContent => Some((self.intrinsic)().min_content),
            Size::MaxContent => Some((self.intrinsic)().max_content),
            Size::FitContent(arg) => {
                // fit-content(<lp>) (css-sizing-4): the fit-content formula with the argument
                // in place of the available space.
                let avail = match arg {
                    None => self.stretch,
                    Some(lp) => lp.resolve(self.percentage_base).map(|v| to_border_box(v, self.border_padding, self.box_sizing)),
                };
                let intr = (self.intrinsic)();
                Some(match avail {
                    Some(a) => intr.shrink_to_fit(a),
                    None => intr.max_content,
                })
            }
            Size::Stretch => self.stretch,
        }
    }

    /// A minimum size: `auto` is zero for the boxes laid out here (css-sizing-3 §4.5, CSS 2.2
    /// §10.4), and so is anything that cannot be resolved.
    pub fn minimum(&mut self, size: Size) -> Au {
        match size {
            Size::Auto | Size::None => self.border_padding,
            other => self.preferred(other).unwrap_or(self.border_padding),
        }
    }

    /// A maximum size: `none` (and anything that cannot be resolved) is no limit.
    pub fn maximum(&mut self, size: Size) -> Au {
        match size {
            Size::Auto | Size::None => Au::MAX,
            other => self.preferred(other).unwrap_or(Au::MAX),
        }
    }
}

/// Clamp a border-box size between a minimum and a maximum; the minimum wins when they
/// conflict (CSS 2.2 §10.4 and §10.7: max applied first, then min).
pub fn clamp(size: Au, min: Au, max: Au) -> Au {
    size.min(max).max(min)
}

/// The aspect ratio a box uses (css-sizing-4 §5.1): `auto` takes a replaced element's natural
/// ratio, `auto <ratio>` takes the natural one when there is one and the given otherwise,
/// `<ratio>` takes the given. Returned as width divided by height.
pub fn used_aspect_ratio(ratio: AspectRatio, natural: Option<f32>) -> Option<f32> {
    let given = ratio.ratio.filter(|r| r.is_finite() && *r > 0.0);
    if ratio.auto {
        natural.or(given)
    } else {
        given
    }
}

/// The box a used aspect ratio relates: css-sizing-4 §5.1, `box-sizing` names it, "unless
/// [the ratio] is the natural aspect ratio" (`aspect-ratio: auto` or `auto && <ratio>` on a box
/// with one), which relates the content box.
pub fn ratio_box_sizing(ratio: AspectRatio, natural: Option<f32>, box_sizing: crate::style::BoxSizing) -> crate::style::BoxSizing {
    if ratio.auto && natural.is_some() {
        crate::style::BoxSizing::ContentBox
    } else {
        box_sizing
    }
}

/// The block size a ratio gives an inline size (and the reverse), in `wm`.
pub fn ratio_block_from_inline(inline: Au, ratio: f32, wm: WritingMode) -> Au {
    // ratio = width / height. In a horizontal mode inline is the width.
    if wm.is_vertical() {
        inline.scale_by(ratio)
    } else {
        Au::from_raw_f64(inline.0 as f64 / ratio as f64)
    }
}

pub fn ratio_inline_from_block(block: Au, ratio: f32, wm: WritingMode) -> Au {
    if wm.is_vertical() {
        Au::from_raw_f64(block.0 as f64 / ratio as f64)
    } else {
        block.scale_by(ratio)
    }
}

/// The default object size (css-images-3 §4.3): 300 x 150 px.
pub const DEFAULT_OBJECT_WIDTH: Au = Au::from_px(300);
pub const DEFAULT_OBJECT_HEIGHT: Au = Au::from_px(150);

/// Constraints of a replaced element, content-box and physical, already resolved.
#[derive(Clone, Copy, Debug)]
pub struct ReplacedConstraints {
    pub width: Option<Au>,
    pub height: Option<Au>,
    pub min_width: Au,
    pub max_width: Au,
    pub min_height: Au,
    pub max_height: Au,
    /// The width to use when only a ratio is known (CSS 2.2 §10.3.2: the block-level
    /// constraint equation), when known.
    pub fallback_width: Option<Au>,
}

/// A replaced element's used content width and height (CSS 2.2 §10.3.2, §10.6.2, and the
/// table of §10.4 when both are `auto`).
pub fn replaced_used_size(natural: &NaturalSize, ratio: Option<f32>, c: &ReplacedConstraints) -> (Au, Au) {
    // max(min, max) so that min <= max holds (§10.4).
    let max_w = c.max_width.max(c.min_width);
    let max_h = c.max_height.max(c.min_height);
    let clamp_w = |w: Au| w.min(max_w).max(c.min_width);
    let clamp_h = |h: Au| h.min(max_h).max(c.min_height);
    match (c.width, c.height) {
        (Some(w), Some(h)) => (clamp_w(w), clamp_h(h)),
        (Some(w), None) => {
            let w = clamp_w(w);
            let h = match (ratio, natural.height) {
                (Some(r), _) => Au::from_raw_f64(w.0 as f64 / r as f64),
                (None, Some(h)) => h,
                (None, None) => DEFAULT_OBJECT_HEIGHT,
            };
            (w, clamp_h(h))
        }
        (None, Some(h)) => {
            let h = clamp_h(h);
            let w = match (ratio, natural.width) {
                (Some(r), _) => h.scale_by(r),
                (None, Some(w)) => w,
                (None, None) => DEFAULT_OBJECT_WIDTH,
            };
            (clamp_w(w), h)
        }
        (None, None) => {
            // §10.3.2 / §10.6.2 with both auto: the tentative size.
            let (w, h) = match (natural.width, natural.height, ratio) {
                (Some(w), Some(h), _) => (w, h),
                (Some(w), None, Some(r)) => (w, Au::from_raw_f64(w.0 as f64 / r as f64)),
                (Some(w), None, None) => (w, DEFAULT_OBJECT_HEIGHT),
                (None, Some(h), Some(r)) => (h.scale_by(r), h),
                (None, Some(h), None) => (DEFAULT_OBJECT_WIDTH, h),
                (None, None, Some(r)) => {
                    let w = c.fallback_width.unwrap_or(DEFAULT_OBJECT_WIDTH);
                    (w, Au::from_raw_f64(w.0 as f64 / r as f64))
                }
                (None, None, None) => (DEFAULT_OBJECT_WIDTH, DEFAULT_OBJECT_HEIGHT),
            };
            if ratio.is_none() || w.0 <= 0 || h.0 <= 0 {
                return (clamp_w(w), clamp_h(h));
            }
            constraint_violation_table(w, h, c.min_width, max_w, c.min_height, max_h)
        }
    }
}

/// CSS 2.2 §10.4's table for replaced elements with both sizes `auto`: clamps while keeping
/// the ratio where it can.
fn constraint_violation_table(w: Au, h: Au, min_w: Au, max_w: Au, min_h: Au, max_h: Au) -> (Au, Au) {
    let (wf, hf) = (w.0 as f64, h.0 as f64);
    let scale = |v: Au, num: f64, den: f64| Au::from_raw_f64(v.0 as f64 * num / den);
    let over_w = w > max_w;
    let under_w = w < min_w;
    let over_h = h > max_h;
    let under_h = h < min_h;
    match (over_w, under_w, over_h, under_h) {
        (false, false, false, false) => (w, h),
        (true, _, false, false) => (max_w, scale(max_w, hf, wf).max(min_h)),
        (_, true, false, false) => (min_w, scale(min_w, hf, wf).min(max_h)),
        (false, false, true, _) => (scale(max_h, wf, hf).max(min_w), max_h),
        (false, false, _, true) => (scale(min_h, wf, hf).min(max_w), min_h),
        (true, _, true, _) => {
            if max_w.0 as f64 / wf <= max_h.0 as f64 / hf {
                (max_w, min_h.max(scale(max_w, hf, wf)))
            } else {
                (min_w.max(scale(max_h, wf, hf)), max_h)
            }
        }
        (_, true, _, true) => {
            if min_w.0 as f64 / wf <= min_h.0 as f64 / hf {
                (max_w.min(scale(min_h, wf, hf)), min_h)
            } else {
                (min_w, max_h.min(scale(min_w, hf, wf)))
            }
        }
        (_, true, true, _) => (min_w, max_h),
        (true, _, _, true) => (max_w, min_h),
    }
}

/// A replaced element's constraints from its style, for a containing block in `cb_wm` with
/// percentage bases `pct_inline` / `pct_block` and border+padding `bm`. Physical results.
pub(crate) fn replaced_constraints<S: StyleSource>(
    style: &S,
    cb_wm: WritingMode,
    pct_inline: Option<Au>,
    pct_block: Option<Au>,
    bm: &BoxModel,
    fallback_inline_bb: Option<Au>,
) -> ReplacedConstraints {
    // Physical percentage bases: width against the containing block's width, height against
    // its height.
    let (pct_w, pct_h) = if cb_wm.is_vertical() { (pct_block, pct_inline) } else { (pct_inline, pct_block) };
    let bp = bm.border_padding().to_physical(cb_wm);
    let bp_w = bp.left + bp.right;
    let bp_h = bp.top + bp.bottom;
    let bs = style.box_sizing();
    // Content-box lengths; keywords other than lengths are the natural size for a replaced
    // element (css-sizing-3 §3.1: min-content/max-content/fit-content of a replaced element
    // with no stretch are its natural size), so they behave as auto here.
    let content = |s: Size, base: Option<Au>, bp: Au| -> Option<Au> {
        s.length_percentage()
            .and_then(|lp| lp.resolve(base))
            .map(|v| to_border_box(v, bp, bs) - bp)
    };
    let fallback_w = if cb_wm.is_vertical() { None } else { fallback_inline_bb.map(|v| (v - bp_w).non_negative()) };
    let stretch_w = if style.width() == Size::Stretch { fallback_w } else { None };
    ReplacedConstraints {
        width: content(style.width(), pct_w, bp_w).or(stretch_w),
        height: content(style.height(), pct_h, bp_h),
        min_width: content(style.min_width(), pct_w, bp_w).unwrap_or(Au::ZERO),
        max_width: if style.max_width().is_auto_or_none() { Au::MAX } else { content(style.max_width(), pct_w, bp_w).unwrap_or(Au::MAX) },
        min_height: content(style.min_height(), pct_h, bp_h).unwrap_or(Au::ZERO),
        max_height: if style.max_height().is_auto_or_none() { Au::MAX } else { content(style.max_height(), pct_h, bp_h).unwrap_or(Au::MAX) },
        fallback_width: fallback_w,
    }
}

/// A box's min-content and max-content content-box sizes in its own inline axis
/// (css-sizing-3 §5.1), kept in the cache until the box or something under it changes.
/// Linear in the size of the subtree the first time, O(1) after.
pub fn intrinsic_content_sizes<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> IntrinsicSizes {
    // One step down the tree (stack.rs).
    crate::stack::deeper(|| intrinsic_content_sizes_here(tree, id))
}

fn intrinsic_content_sizes_here<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> IntrinsicSizes {
    let node = tree.node(id);
    if let Some(kept) = node.cache.intrinsic() {
        return kept;
    }
    // Size or inline-size containment (css-contain-2 §3.1, §3.2): "as if the element had no
    // content", and with `contain-intrinsic-*` "as if the element had one child of the specified
    // explicit intrinsic inner size" (css-sizing-4 §6.2). A grid keeps its fixed tracks. A
    // replaced box's natural size is the explicit one already (`BoxTree::kind`).
    let sizes = match crate::contain::explicit_inline(tree, id) {
        Some(explicit) if !node.foreign && matches!(node.kind, NodeKind::Container | NodeKind::Run) => {
            let empty = tree.as_if_empty(id, || content_sizes(tree, id));
            IntrinsicSizes::new(empty.min_content.max(explicit), empty.max_content.max(explicit))
        }
        _ => content_sizes(tree, id),
    };
    node.cache.store_intrinsic(sizes);
    tree.kept_any.set(true);
    sizes
}

/// `intrinsic_content_sizes` without the cache.
fn content_sizes<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> IntrinsicSizes {
    let node = tree.node(id);
    let style = &node.style;
    let own_wm = style.writing_mode();
    match tree.kind(id) {
        _ if node.foreign => crate::host::foreign_intrinsic_sizes(tree, id),
        NodeKind::Text(m) => IntrinsicSizes::new(m.min_inline, m.max_inline.max(m.min_inline)),
        NodeKind::Replaced(natural) => {
            // The natural size along the inline axis, with the box's own fixed block size
            // carried through the ratio (css-sizing-3 §5.1, CSS 2.2 §10.3.2). Percentages
            // here have no base yet.
            let bm = BoxModel::resolve(style, own_wm, None);
            let ratio = used_aspect_ratio(style.aspect_ratio(), natural.effective_ratio());
            let c = replaced_constraints(style, own_wm, None, None, &bm, None);
            let (w, h) = replaced_used_size(&natural, ratio, &c);
            let inline = if own_wm.is_vertical() { h } else { w };
            IntrinsicSizes::new(inline, inline)
        }
        NodeKind::Container if style.display_inner() == crate::style::DisplayInner::Flex => {
            crate::flex::intrinsic_flex_sizes(tree, id)
        }
        NodeKind::Container if style.display_inner() == crate::style::DisplayInner::Grid => {
            crate::grid::intrinsic_grid_sizes(tree, id)
        }
        NodeKind::Container
            if style.display_inner() == crate::style::DisplayInner::Table
                && crate::table::part_of(style) == crate::style::TablePart::None =>
        {
            crate::table::intrinsic_table_sizes(tree, id)
        }
        NodeKind::Run => crate::inline::intrinsic_sizes(tree, id, &[id]),
        NodeKind::Container => {
            let mut acc = IntrinsicSizes::ZERO;
            // Runs of inline-level content (an anonymous block each, CSS 2.2 §9.2.1.1) are
            // measured as lines (inline.rs).
            let mut inline_run: Vec<NodeId> = Vec::new();
            // Floats side by side (CSS 2.2 §9.5.1 rules 2 and 7): in max-content they sit on
            // one line, so the floats met since the last in-flow block add up, each side, until
            // `clear` takes a side back (§9.5.2); a box that avoids floats (a formatting
            // context root, a replaced box, a line) sits beside them, so they add to its
            // max-content; a normal block sits below the floats after it, which start a new
            // line. Floats followed by inline content are lines' content: they start its run.
            let mut floats: Vec<NodeId> = Vec::new();
            let (mut left, mut right) = (Au::ZERO, Au::ZERO);
            let space = crate::constraint::ConstraintSpace::new(own_wm, Au::ZERO, None, tree.initial_containing_block());
            for child in tree.box_children(id) {
                if crate::inline::is_inline_level(tree, child)
                    || (!inline_run.is_empty() && crate::inline::joins_inline_run(tree, child))
                {
                    if inline_run.is_empty() && !floats.is_empty() {
                        inline_run.append(&mut floats);
                        (left, right) = (Au::ZERO, Au::ZERO);
                    }
                    inline_run.push(child);
                    continue;
                }
                if !inline_run.is_empty() {
                    acc = acc.max(crate::inline::intrinsic_sizes(tree, id, &inline_run));
                    inline_run.clear();
                }
                // Absolutely positioned boxes do not contribute (css-sizing-3 §5.1, CSS 2.2
                // §10.3.7).
                let text = matches!(tree.kind(child), NodeKind::Text(_));
                let cstyle = tree.style(child);
                if !text && cstyle.position().is_out_of_flow() {
                    continue;
                }
                if !text {
                    let (cl, cr) = crate::float::clear_sides(cstyle.clear(), own_wm);
                    if cl {
                        left = Au::ZERO;
                    }
                    if cr {
                        right = Au::ZERO;
                    }
                }
                let mut c = intrinsic_contribution(tree, child, own_wm);
                let side = if text { None } else { crate::float::float_side(cstyle.float(), own_wm) };
                match side {
                    Some(side) => {
                        match side {
                            crate::float::FloatSide::Left => left += c.max_content,
                            crate::float::FloatSide::Right => right += c.max_content,
                        }
                        acc.min_content = acc.min_content.max(c.min_content);
                        acc.max_content = acc.max_content.max(left + right);
                        floats.push(child);
                    }
                    None => {
                        if crate::block::avoids_floats(tree, child, &space) {
                            c.max_content += left + right;
                        }
                        acc = acc.max(c);
                        (left, right) = (Au::ZERO, Au::ZERO);
                        floats.clear();
                    }
                }
            }
            if !inline_run.is_empty() {
                acc = acc.max(crate::inline::intrinsic_sizes(tree, id, &inline_run));
            }
            crate::fragment_break::multicol_intrinsic(style, acc)
        }
    }
}

/// A box's min-content and max-content contributions to a containing block in `cb_wm`
/// (css-sizing-3 §5.2): its outer (margin-box) size in that block's inline axis.
/// The contribution of a box written across its parent (css-writing-modes-4 §7.3 "Orthogonal
/// Flows"): its size in the parent's inline axis is its own block size, "the block size of the
/// box after laying it out" in the available space: `avail_block`, the parent's block size when
/// definite, else the initial containing block's (§7.3: "the initial containing block's size").
/// Both its min-content and max-content contributions are that size; a fixed size in that axis
/// (`width` in a horizontal parent) is taken as it is, within min and max.
/// `cross`: its border-box size in the parent's block axis when the parent fixes it (a flex
/// item stretched to a definite cross size).
pub(crate) fn orthogonal_contribution<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, cb_wm: WritingMode, avail_block: Option<Au>, cross: Option<Au>) -> IntrinsicSizes {
    let style = tree.style(id);
    let bm = BoxModel::resolve(style, cb_wm, None);
    let bp = bm.border_padding_inline();
    let margins = bm.margin.inline_start.unwrap_or_default() + bm.margin.inline_end.unwrap_or_default();
    let sizing = LogicalSizing::from_style(style, cb_wm);
    let bs = style.box_sizing();
    let edge = |s: Size| match s {
        Size::Length(l) => Some(to_border_box(l, bp, bs)),
        _ => None,
    };
    let size = match edge(sizing.inline) {
        Some(v) => v,
        None => {
            let icb = tree.initial_containing_block();
            let inline = crate::geom::LogicalSize::from_physical(icb, cb_wm).inline;
            let mut space = crate::constraint::ConstraintSpace::new(cb_wm, inline, avail_block, icb);
            // Percentages behave as auto while content sizes are found (css-sizing-3 §5.2.1).
            space.percentage_inline = None;
            space.percentage_block = None;
            space.establishes_bfc = true;
            let ov = crate::block::SizeOverride { block: cross, ..crate::block::SizeOverride::NONE };
            let r = crate::block::layout_overridden(tree, id, &space, &ov);
            r.fragment.size_in(cb_wm).inline
        }
    };
    let lo = edge(sizing.min_inline).unwrap_or(bp);
    let hi = edge(sizing.max_inline).unwrap_or(Au::MAX);
    let v = clamp(size, lo, hi).max(bp);
    IntrinsicSizes::new(v, v).plus(margins)
}

pub fn intrinsic_contribution<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, cb_wm: WritingMode) -> IntrinsicSizes {
    intrinsic_contribution_in(tree, id, cb_wm, None)
}

/// The same with `cb_block` as the containing block's definite block size, when known (a grid
/// item in rows of fixed sizes, css-grid-2 §12.1): a foreign box's percentage block sizes
/// resolve against it, as do a replaced box's, carried through its ratio.
pub(crate) fn intrinsic_contribution_in<S: StyleSource>(tree: &BoxTree<S>, id: NodeId, cb_wm: WritingMode, cb_block: Option<Au>) -> IntrinsicSizes {
    let node = tree.node(id);
    let style = &node.style;
    if let NodeKind::Text(m) = node.kind {
        // Text has no box of its own here: no margins, border or padding.
        return IntrinsicSizes::new(m.min_inline, m.max_inline.max(m.min_inline));
    }
    if let NodeKind::Run = node.kind {
        // Nor has a run of text (its anonymous block has none).
        return intrinsic_content_sizes(tree, id);
    }
    let own_wm = style.writing_mode();
    if own_wm.is_orthogonal_to(cb_wm) {
        return orthogonal_contribution(tree, id, cb_wm, None, None);
    }
    // Percentages of padding and margins count as zero, and a percentage size behaves as
    // auto (css-sizing-3 §5.2.1, "cyclic percentages").
    let bm = BoxModel::resolve(style, cb_wm, None);
    let bp = bm.border_padding_inline();
    let margins = bm.margin.inline_start.unwrap_or_default() + bm.margin.inline_end.unwrap_or_default();
    let sizing = LogicalSizing::from_style(style, cb_wm);
    let bs = style.box_sizing();
    let is_replaced = matches!(node.kind, NodeKind::Replaced(_));
    let mut content: Option<IntrinsicSizes> = None;
    let own = |tree: &BoxTree<S>| match (cb_block, &node.kind) {
        (Some(b), _) if node.foreign => crate::host::foreign_intrinsic_sizes_in(tree, id, b),
        (Some(b), NodeKind::Container) if style.display_inner() == crate::style::DisplayInner::Grid && crate::grid::rows_subgridded(style) => {
            crate::grid::intrinsic_grid_sizes_in(tree, id, Some(b.to_f64_px()))
        }
        (Some(b), NodeKind::Replaced(natural)) if !style.writing_mode().is_orthogonal_to(cb_wm) => {
            let own_wm = style.writing_mode();
            let bm = BoxModel::resolve(style, own_wm, None);
            let ratio = used_aspect_ratio(style.aspect_ratio(), natural.effective_ratio());
            let c = replaced_constraints(style, own_wm, None, Some(b), &bm, None);
            let (w, h) = replaced_used_size(natural, ratio, &c);
            let inline = if own_wm.is_vertical() { h } else { w };
            IntrinsicSizes::new(inline, inline)
        }
        _ => intrinsic_content_sizes(tree, id),
    };
    let mut intr = || *content.get_or_insert_with(|| own(tree).plus(bp));
    let mut ctx = AxisContext { percentage_base: None, border_padding: bp, box_sizing: bs, stretch: None, intrinsic: &mut intr };
    let size = match sizing.inline {
        // `fit-content` gives min-content to the min-content contribution and max-content to
        // the max-content one, as auto does.
        Size::Auto | Size::None | Size::Stretch | Size::FitContent(None) => None,
        s => {
            let percent = matches!(s, Size::Percent(_) | Size::Calc(..));
            if percent && is_replaced {
                // A compressible replaced element with a percentage size contributes zero to
                // min-content (css-sizing-3 §5.2.2).
                let max = (ctx.intrinsic)().max_content;
                Some(IntrinsicSizes::new(bp, max))
            } else {
                ctx.preferred(s).map(|v| IntrinsicSizes::new(v, v))
            }
        }
    };
    // aspect-ratio (css-sizing-4 §5.1): an auto inline size comes from a definite block size
    // through the ratio (a fixed one, or a percentage of `cb_block`), and the content's
    // min-content size keeps it from being smaller (the automatic minimum size).
    let size = size.or_else(|| {
        if !matches!(sizing.inline, Size::Auto) || is_replaced {
            return None;
        }
        let r = used_aspect_ratio(style.aspect_ratio(), None)?;
        let bp_b = bm.border_padding_block();
        let block_bb = match sizing.block {
            Size::Length(l) => to_border_box(l, bp_b, bs),
            s @ (Size::Percent(_) | Size::Calc(..)) => to_border_box(s.length_percentage()?.resolve(cb_block)?, bp_b, bs),
            _ => return None,
        };
        let v = match ratio_box_sizing(style.aspect_ratio(), None, bs) {
            crate::style::BoxSizing::ContentBox => ratio_inline_from_block((block_bb - bp_b).non_negative(), r, cb_wm) + bp,
            crate::style::BoxSizing::BorderBox => ratio_inline_from_block(block_bb, r, cb_wm).max(bp),
        };
        let floor = if matches!(sizing.min_inline, Size::Auto) { (ctx.intrinsic)().min_content } else { bp };
        let v = v.max(floor);
        Some(IntrinsicSizes::new(v, v))
    });
    let mut base = size.unwrap_or_else(|| (ctx.intrinsic)());
    // So does one whose max-width is a percentage (css-sizing-3 §5.2.2: "a percentage ...
    // max-width ... compressible replaced elements": WPT grid-align-baseline-single-item-001).
    if is_replaced && matches!(sizing.max_inline, Size::Percent(_) | Size::Calc(..)) {
        base.min_content = bp;
    }
    let min = ctx.minimum(sizing.min_inline);
    let max = ctx.maximum(sizing.max_inline);
    let clamped = IntrinsicSizes::new(clamp(base.min_content, min, max), clamp(base.max_content, min, max));
    clamped.plus(margins)
}
