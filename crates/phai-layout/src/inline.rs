//! Inline layout (ล5): inline formatting contexts (CSS 2.2 §9.4.2, css-inline-3), line boxes
//! and their heights (CSS 2.2 §10.8), white space (css-text-3 §4, css-text-4 §3), line
//! breaking (css-text-3 §5, css-text-4), alignment and justification (css-text-3 §7),
//! spacing (§9), indentation (§8.1), and lines beside floats (CSS 2.2 §9.5).
//!
//! How it runs. Block flow (`block.rs`) hands over each run of inline-level children (an
//! anonymous block box, CSS 2.2 §9.2.1.1). They are flattened once into `Unit`s: one per
//! character after white space processing, one per inline box start and end, one per atomic
//! inline, float and positioned box. Each run of text is shaped once (the host's
//! `TextShaper`), and the soft wrap opportunities of the whole context are found in one call,
//! over its text with U+FFFC for each atomic inline, so a word may run across inline boxes.
//! Lines are then built in one pass: each line scans forward from where the last ended and
//! goes back at most to the last opportunity, so each unit is looked at a bounded number of
//! times; the work is linear in the length of the paragraph.
//!
//! What a line gives: a fragment per piece of text (one per run per line, its text kept beside
//! it: `BoxTree::text_piece`), a fragment per inline box per line (its pieces nested in it),
//! and the atomic inlines' own fragments. There is no fragment for the line box itself.
//!
//! Bidi (css-writing-modes-4 §2, UAX #9 in `bidi.rs`): levels are resolved once per context
//! (`compute_bidi`, `unicode-bidi` as control classes at box edges), lines are broken in
//! logical order and each is reordered (`line_order`, `emit_bidi`), inline boxes cut where
//! content outside them comes between their pieces. Vertical text aligns on the central
//! baseline unless sideways (`Dominant`), shapes by `text-orientation`
//! (`TextShaper::shape_vertical`) and combines `text-combine-upright` runs into one em. A
//! positioned inline box is the containing block of the absolutely positioned boxes inside
//! it (`CbAcc`); a block-level box inside an inline box splits the lines around it
//! (`InlineRun`, placed by block flow). Justification follows `text-justify`, stretching Thai
//! and CJK without spaces.
//!
//! `text-box-trim` (css-inline-3 §4) trims the first and last formatted lines to the root
//! inline box's `text-box-edge` metrics (block flow passes it down to the box that holds them:
//! `ConstraintSpace::trim`), and an inline box's own content area. Each text fragment keeps
//! its caret stops (`TextPiece::carets`), between typographic character units.
//!
//! An inline box or an atomic inline with `initial-letter` at the context's start
//! (css-inline-3 §7) is sized to span its lines (an atomic one keeps its own size, or takes
//! the letter's height when its height is auto), placed after the first line's indentation as
//! an exclusion in the float context, and the lines wrap beside it (`LineCtx::place_letter`).
//!
//! Hyphenation (css-text-3 §5.4, `Hyphens`): soft hyphens break with a visible hyphen under
//! `manual` and `auto`; `auto` also asks the host where a word may break
//! (`TextShaper::hyphenate`, by the content's `LangKey`). `hanging-punctuation` (css-text-3
//! §8.2) hangs opening and closing brackets and quotes and stops and commas outside the line.
//!
//! A ruby container (css-ruby-1, `StyleSource::ruby_display`) is split into segments, each
//! base paired with its annotations (`ruby_segments`); each pair, or a segment under a
//! spanning or merged (`ruby-merge`) annotation, is one column on the line: an atomic unit as
//! wide as its widest part, the parts (ruby bases and annotations as inline boxes, with their
//! own margins, borders and padding) spread by `ruby-align` and stacked by `ruby-position`
//! (`Builder::ruby_column`). A one-base column wider than the line breaks inside its base
//! (`ruby_pieces`); a column whose annotation is wider than its base overhangs the text beside
//! it (`apply_overhang`); the container's floats and positioned boxes are the context's.
//!
//! TODO: the dominant baseline is the container's for the whole context (a box with another
//! `text-orientation` inside keeps it); `text-orientation: upright` does not yet make the
//! container's used direction ltr (the host gives the used `direction`).

use std::collections::HashMap;
use std::sync::Arc;

use crate::block::{layout_block_level, layout_overridden, CollapsedMargin, LayoutResult, SizeOverride};
use crate::constraint::{ConstraintSpace, InlineSizing};
use crate::float::{clear_sides, float_offset, float_side, line_left_is_start, FloatContext, FloatRequest, FloatSide};
use crate::fragment::{ChildFragment, Fragment};
use crate::bidi::{self, BidiClass};
use crate::geom::{Au, BlockFlow, Direction, LogicalRect, PhysicalPoint, LogicalSides, LogicalSize, LogicalVec, WritingMode};
use crate::positioned::{add as add_point, logical_point, relative_offset, ContainingBlock, OutOfFlow};
use crate::sizing::{intrinsic_contribution, BoxModel, IntrinsicSizes, LogicalSizing};
use crate::style::{DisplayInner, DisplayOuter, Float, RubyDisplay, Size, StyleSource, Position};
use crate::text::{
    is_ideographic, is_south_east_asian, BreakOptions, FontKey, FontMetrics, InlineStyle, LineBreak, OverflowWrap,
    Caret, ShapedChar, SimpleShaper, TabSize, TextAlign, TextAlignLast, TextPiece, TextShaper, VerticalAlign, WhiteSpaceCollapse,
    hangable_bracket, is_stop_or_comma, HangEnd, Hyphens, RubyAlign, RubyMerge, RubyPosition, TextBoxTrim, TextCombineUpright, TextJustify, TextOrientation, UnicodeBidi, WordBreak,
};
use crate::tree::{BoxTree, NodeId, NodeKind};

/// The host's shaper, kept in the tree.
pub(crate) struct ShaperBox(pub(crate) Box<dyn TextShaper + Send>);

impl Default for ShaperBox {
    fn default() -> Self {
        ShaperBox(Box::new(SimpleShaper))
    }
}

impl std::fmt::Debug for ShaperBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TextShaper")
    }
}

/// What each text fragment shows, by the fragment's address. An entry lives while something
/// besides the table holds its fragment (a fragment tree, a cached result); the rest are let
/// go when the table has doubled since it was last swept, so the work stays linear and the
/// table bounded by the live fragments.
#[derive(Default, Debug)]
pub(crate) struct PieceTable {
    map: HashMap<usize, (Arc<Fragment>, TextPiece)>,
    swept_at: usize,
}

impl PieceTable {
    fn insert(&mut self, fragment: &Arc<Fragment>, piece: TextPiece) {
        if self.map.len() >= 2 * self.swept_at + 64 {
            self.map.retain(|_, (f, _)| Arc::strong_count(f) > 1);
            self.swept_at = self.map.len();
        }
        self.map.insert(Arc::as_ptr(fragment) as usize, (fragment.clone(), piece));
    }
}

impl<S: StyleSource> BoxTree<S> {
    /// The text a text fragment (one whose node is a `NodeKind::Run`) shows, while the
    /// fragment is alive.
    pub fn text_piece(&self, fragment: &Fragment) -> Option<TextPiece> {
        let pieces = self.pieces.borrow();
        let (f, p) = pieces.map.get(&(fragment as *const Fragment as usize))?;
        (std::ptr::eq(Arc::as_ptr(f), fragment)).then(|| p.clone())
    }

    /// Text fragments kept for `text_piece` (for tests: it must not grow without bound).
    pub fn text_pieces_kept(&self) -> usize {
        self.pieces.borrow().map.len()
    }
}

/// A box that takes part in an inline formatting context (css-display-3 §2.1: inline-level):
/// text, inline boxes and atomic inlines. Floats and positioned boxes are block-level
/// (CSS 2.2 §9.7) but belong to the anonymous block they sit in (`joins_inline_run`).
pub(crate) fn is_inline_level<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    match tree.kind(id) {
        NodeKind::Run => true,
        NodeKind::Text(_) => false,
        _ => {
            let s = tree.style(id);
            s.display_outer() == DisplayOuter::Inline && s.float() == Float::None && !s.position().is_out_of_flow()
        }
    }
}

/// A child that goes into the run of inline-level content before it: inline-level, a float
/// or a positioned box.
pub(crate) fn joins_inline_run<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    if is_inline_level(tree, id) {
        return true;
    }
    if matches!(tree.kind(id), NodeKind::Text(_)) {
        return false;
    }
    let s = tree.style(id);
    s.float() != Float::None || s.position().is_out_of_flow()
}

fn is_inline_box<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    matches!(tree.kind(id), NodeKind::Container)
        && tree.style(id).display_outer() == DisplayOuter::Inline
        && tree.style(id).display_inner() == DisplayInner::Flow
        && matches!(tree.style(id).ruby_display(), RubyDisplay::None | RubyDisplay::Base | RubyDisplay::Text)
}

/// Whether the inline content `items` makes any line box that is not a phantom (css-inline-3
/// §2.3: "Line boxes that contain no text, no preserved white space, no inline boxes with
/// non-zero inline-axis margins, padding, or borders, and no other in-flow content ... and do
/// not end with a forced line break are phantom line boxes"). Linear, no shaping.
pub(crate) fn has_line_content<S: StyleSource>(tree: &BoxTree<S>, items: &[NodeId], wm: WritingMode) -> bool {
    let mut stack: Vec<NodeId> = items.iter().rev().copied().collect();
    while let Some(n) = stack.pop() {
        match tree.kind(n) {
            NodeKind::Run => {
                let st = tree.style(n).inline_style();
                let text = tree.text(n);
                let content = match st.white_space_collapse {
                    WhiteSpaceCollapse::Collapse | WhiteSpaceCollapse::Discard => {
                        text.chars().any(|c| !matches!(c, ' ' | '\t' | '\n' | '\r'))
                    }
                    WhiteSpaceCollapse::PreserveBreaks => text.chars().any(|c| !matches!(c, ' ' | '\t')),
                    _ => !text.is_empty(),
                };
                if content {
                    return true;
                }
            }
            _ => {
                let s = tree.style(n);
                if s.float() != Float::None || s.position().is_out_of_flow() {
                    continue;
                }
                if !is_inline_box(tree, n) {
                    return true;
                }
                let bm = BoxModel::resolve(s, wm, None);
                let m = bm.margin.inline_start.unwrap_or_default() + bm.margin.inline_end.unwrap_or_default();
                if bm.border_padding_inline() != Au::ZERO || m != Au::ZERO {
                    return true;
                }
                let kids: Vec<NodeId> = tree.box_children(n).collect();
                stack.extend(kids.into_iter().rev());
            }
        }
    }
    false
}

/// Whether a run of inline content `items` holds a formatted line for `text-box-trim`: it has
/// a line that is not a phantom, or an inline box with margins, borders or padding in either
/// axis (its anonymous block box has a line box then, though a phantom one for layout; WPT
/// text-box-trim-half-leading-block-box-003). A run of collapsible white space alone does not
/// (no anonymous block box is made for it).
pub(crate) fn takes_trim<S: StyleSource>(tree: &BoxTree<S>, items: &[NodeId], wm: WritingMode) -> bool {
    if has_line_content(tree, items, wm) {
        return true;
    }
    let mut stack: Vec<NodeId> = items.iter().rev().copied().collect();
    while let Some(n) = stack.pop() {
        if !is_inline_box(tree, n) {
            continue;
        }
        let s = tree.style(n);
        if s.float() != Float::None || s.position().is_out_of_flow() {
            continue;
        }
        let bm = BoxModel::resolve(s, wm, None);
        let m = bm.margin.block_start.unwrap_or_default() + bm.margin.block_end.unwrap_or_default();
        if bm.border.block_sum() + bm.padding.block_sum() != Au::ZERO || m != Au::ZERO {
            return true;
        }
        let kids: Vec<NodeId> = tree.box_children(n).collect();
        stack.extend(kids.into_iter().rev());
    }
    false
}

/// The over and under edges `text-box-edge` names in a box's first available font, measured
/// from the dominant baseline (above it and below it).
fn text_edges(st: &InlineStyle, m: &FontMetrics, dom: Dominant) -> (Au, Au) {
    let (over, under) = st.text_box_edge.edges(m, st.font);
    match dom {
        Dominant::Alphabetic => (over, under),
        Dominant::Central | Dominant::CentralUpright => {
            let c = m.central();
            (over - c, under + c)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Ruby (css-ruby-1)

/// A base of a ruby segment, or white space between bases.
enum RubyBase {
    Box(NodeId),
    Space(NodeId),
}

/// One level of annotations of a segment: paired with the bases by index, or one annotation
/// spanning them all (an annotation container holding text, no ruby text boxes).
struct RubyLevel {
    notes: Vec<NodeId>,
    spanning: Option<NodeId>,
    /// Its ruby annotation container, if not anonymous.
    container: Option<NodeId>,
    /// Ruby text boxes directly in the container: the ones that follow join it.
    loose: bool,
}

#[derive(Default)]
struct RubySegment {
    bases: Vec<RubyBase>,
    levels: Vec<RubyLevel>,
}

fn is_white_run<S: StyleSource>(tree: &BoxTree<S>, n: NodeId) -> bool {
    matches!(tree.kind(n), NodeKind::Run)
        && matches!(tree.style(n).inline_style().white_space_collapse, WhiteSpaceCollapse::Collapse | WhiteSpaceCollapse::Discard | WhiteSpaceCollapse::PreserveBreaks)
        && tree.text(n).chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
}

/// A ruby container's children in segments (css-ruby-1 §2.2, §2.3): "the ruby container's
/// content is split into ruby segments": a run of bases (ruby bases, base containers'
/// children, and other content as anonymous bases) followed by annotation levels (each ruby
/// text container one level, consecutive ruby text boxes one level). "Within each segment,
/// each ruby base ... is paired with the ruby annotations of the same index in each level";
/// white space between levels is dropped, between bases kept. Floats and positioned boxes
/// inside are not laid out.
fn ruby_segments<S: StyleSource>(tree: &BoxTree<S>, ruby: NodeId) -> Vec<RubySegment> {
    let mut segs = Vec::new();
    let mut cur = RubySegment::default();
    let close = |cur: &mut RubySegment, segs: &mut Vec<RubySegment>| {
        while matches!(cur.bases.last(), Some(RubyBase::Space(_))) {
            cur.bases.pop();
        }
        if !cur.bases.is_empty() || !cur.levels.is_empty() {
            segs.push(std::mem::take(cur));
        }
    };
    let display = |n: NodeId| match tree.kind(n) {
        NodeKind::Container => tree.style(n).ruby_display(),
        _ => RubyDisplay::None,
    };
    let out_of_flow = |n: NodeId| {
        matches!(tree.kind(n), NodeKind::Container | NodeKind::Replaced(_))
            && (tree.style(n).float() != Float::None || tree.style(n).position().is_out_of_flow())
    };
    for c in tree.box_children(ruby) {
        if out_of_flow(c) {
            continue;
        }
        match display(c) {
            RubyDisplay::Text => match cur.levels.last_mut() {
                Some(l) if l.loose => l.notes.push(c),
                _ => cur.levels.push(RubyLevel { notes: vec![c], spanning: None, container: None, loose: true }),
            },
            RubyDisplay::TextContainer => {
                let kids: Vec<NodeId> = tree.box_children(c).filter(|&k| !is_white_run(tree, k) && !out_of_flow(k)).collect();
                let all_rt = !kids.is_empty() && kids.iter().all(|&k| display(k) == RubyDisplay::Text);
                if all_rt {
                    cur.levels.push(RubyLevel { notes: kids, spanning: None, container: Some(c), loose: false });
                } else {
                    cur.levels.push(RubyLevel { notes: Vec::new(), spanning: Some(c), container: Some(c), loose: false });
                }
            }
            _ if is_white_run(tree, c) => {
                if cur.levels.is_empty() && !cur.bases.is_empty() {
                    cur.bases.push(RubyBase::Space(c));
                }
            }
            RubyDisplay::BaseContainer => {
                if !cur.levels.is_empty() {
                    close(&mut cur, &mut segs);
                }
                for k in tree.box_children(c) {
                    if out_of_flow(k) {
                        continue;
                    }
                    if is_white_run(tree, k) {
                        if !cur.bases.is_empty() {
                            cur.bases.push(RubyBase::Space(k));
                        }
                    } else {
                        cur.bases.push(RubyBase::Box(k));
                    }
                }
            }
            _ => {
                if !cur.levels.is_empty() {
                    close(&mut cur, &mut segs);
                }
                cur.bases.push(RubyBase::Box(c));
            }
        }
    }
    close(&mut cur, &mut segs);
    segs
}

/// A level of a column: over or under the bases, its annotations paired with the slots or one
/// across them all.
struct ColLevel {
    over: bool,
    notes: LevelNotes,
}

enum LevelNotes {
    Paired(Vec<Option<RubyPart>>),
    Spanning(RubyPart),
}

/// A float or an absolutely positioned box (not laid out inside a ruby part).
fn is_out_of_flow_box<S: StyleSource>(tree: &BoxTree<S>, n: NodeId) -> bool {
    matches!(tree.kind(n), NodeKind::Container | NodeKind::Replaced(_))
        && (tree.style(n).float() != Float::None || tree.style(n).position().is_out_of_flow())
}

/// A ruby base or annotation as laid out: `items` (the ruby base or annotation box itself, an
/// inline box whose margins, borders and padding apply as an inline box's (css-ruby-1 §3.3);
/// a run of text or a box as an anonymous base; a spanning container's content; the
/// annotations of a merged level) on lines of their own, the root inline box's style from
/// `style` (its `ruby-align`).
struct RubyPart {
    style: NodeId,
    items: Vec<NodeId>,
}

impl RubyPart {
    fn of(n: NodeId) -> Self {
        RubyPart { style: n, items: vec![n] }
    }
}

/// The floats and positioned boxes inside a ruby container, its base and annotation
/// containers and its bases' and annotations' inline content: "floats, for example, are trapped
/// by the ruby container's containing block, not any of the ruby box types" (css-ruby-1
/// §2.1.1).
fn ruby_out_of_flow<S: StyleSource>(tree: &BoxTree<S>, ruby: NodeId) -> Vec<NodeId> {
    let mut flat = Vec::new();
    for c in tree.box_children(ruby) {
        let containers = matches!(tree.kind(c), NodeKind::Container)
            && matches!(tree.style(c).ruby_display(), RubyDisplay::BaseContainer | RubyDisplay::TextContainer);
        if containers {
            flat.extend(tree.box_children(c));
        } else {
            flat.push(c);
        }
    }
    out_of_flow_in(tree, &flat)
}

/// A ruby base's or annotation's content, built (shaped, broken) once for `ruby_part`; its
/// floats and positioned boxes are the ruby container's context's (`ruby_out_of_flow`).
fn ruby_run<'a, S: StyleSource>(tree: &'a BoxTree<S>, part: &RubyPart, cs: &ConstraintSpace) -> InlineRun<'a, S> {
    let space = ConstraintSpace {
        available_block: None,
        percentage_block: None,
        inline_sizing: InlineSizing::Stretch,
        establishes_bfc: true,
        stretch_margins_adjoin: (false, false),
        trim: (false, false),
        ..*cs
    };
    InlineRun::make(tree, part.style, &part.items, &space, true)
}

/// A ruby base's or annotation's max-content width: its content on one line.
fn ruby_part_width<S: StyleSource>(tree: &BoxTree<S>, part: &RubyPart) -> Au {
    intrinsic_sizes_with(tree, part.style, &part.items, true).max_content
}

/// A laid-out part: its fragments (block offsets from its top), its block size, its first
/// baseline from its block-start edge.
struct PartOut {
    children: Vec<ChildFragment>,
    block: Au,
    baseline: Option<Au>,
}

/// Lay out a ruby base or annotation on lines `width` wide, its content `natural` wide,
/// spread by its `ruby-align` (css-ruby-1 §4.1): "start", "center", "space-between" (the
/// extra space between its justification opportunities), "space-around" (the same "with
/// half-sized spaces at the start and end": a share at the ends, its content justified in
/// the rest); with no opportunity (a single typographic character unit), centred.
fn ruby_part<'a, S: StyleSource>(tree: &'a BoxTree<S>, mut run: InlineRun<'a, S>, width: Au, natural: Au) -> PartOut {
    let n = run.lc.container;
    let units = run.lc.ifc.units.len();
    let offset = ruby_align_setup(&mut run, 0, units, width, natural);
    let mut ctx = FloatContext::new();
    let mut env = InlineEnv { ctx: &mut ctx, content_ll: Au::ZERO, content_top: Au::ZERO };
    let mut r = run.lines(Au::ZERO, false, &mut env);
    run.finish_into(&mut r);
    tree.node(n).out_of_flow.borrow_mut().clear();
    let children = r
        .children
        .into_iter()
        .map(|(_, mut c)| {
            c.offset.inline += offset;
            c
        })
        .collect();
    PartOut { children, block: r.end, baseline: r.first_baseline }
}

/// Set `run` up to lay units `s..e` out `width` wide, their content `natural` wide, as
/// `ruby-align` says (css-ruby-1 §4.1): "start", "center", "space-between" (the extra space
/// between its justification opportunities), "space-around" (the same "with half-sized spaces
/// at the start and end": a share at the ends, the content justified in the rest); with no
/// opportunity (a single typographic character unit), centred. The inline offset of the
/// content.
fn ruby_align_setup<S: StyleSource>(run: &mut InlineRun<'_, S>, s: usize, e: usize, width: Au, natural: Au) -> Au {
    run.lc.cw = width;
    run.lc.space.available_inline = width;
    run.lc.space.percentage_inline = Some(width);
    let ifc = &run.lc.ifc;
    let units = ifc.units[s..e].iter().filter(|u| (u.kind == Kind::Char && !u.has(COLLAPSIBLE) && !u.has(CLUSTER_CONT)) || u.kind == Kind::Atomic).count();
    let gaps = units.saturating_sub(1) as i32;
    let free = (width - natural).non_negative();
    let mut offset = Au::ZERO;
    let (align, last) = match ifc.root.ruby_align {
        RubyAlign::Start => (TextAlign::Start, TextAlignLast::Start),
        _ if gaps == 0 || free == Au::ZERO => (TextAlign::Center, TextAlignLast::Center),
        RubyAlign::Center => (TextAlign::Center, TextAlignLast::Center),
        RubyAlign::SpaceBetween => (TextAlign::Justify, TextAlignLast::Justify),
        RubyAlign::SpaceAround => {
            let share = Au(free.0 / (gaps + 1));
            offset = share / 2;
            run.lc.cw = width - share;
            run.lc.space.available_inline = run.lc.cw;
            (TextAlign::Justify, TextAlignLast::Justify)
        }
    };
    run.lc.ifc.root.text_align = align;
    run.lc.ifc.root.text_align_last = last;
    // Text without word separators (a word, CJK, Thai) is spread between its typographic
    // character units, as the share at the ends counts them; with separators, as
    // `text-justify` says.
    let separators = run.lc.ifc.units[s..e].iter().any(|u| u.has(WORD_SEP) && !u.has(COLLAPSIBLE));
    if !separators {
        let ifc = &mut run.lc.ifc;
        for st in std::iter::once(&mut ifc.root).chain(ifc.texts.iter_mut().map(|t| &mut t.style)) {
            if st.text_justify == TextJustify::Auto {
                st.text_justify = TextJustify::InterCharacter;
            }
        }
    }
    offset
}

/// A part's pieces when its column breaks: each a range of its units and its width.
type Ranges = Vec<(usize, usize, Au)>;

/// A broken column's pieces: (width, the base's piece, the annotations' pieces (over, piece)).
type Pieces = Vec<(Au, PartOut, Vec<(bool, PartOut)>)>;

/// Breaking a one-base ruby column inside its base (css-ruby-1 §3.4.2): "a line break is
/// allowed within a ruby base ... if ... there is a soft wrap opportunity within the base and
/// all its parallel annotations"; "each fragment is laid out and aligned on its own" (§3.4).
/// The base is broken as at `avail`, into k lines; each annotation, at about 1/k of its width,
/// into k pieces too ("the UA may ... balance"): an annotation with more pieces has its
/// narrowest neighbours joined, one with fewer leaves the last bases' pieces bare. Each piece
/// of the base with its annotations' pieces is a column of its own, breakable from the next.
/// `Err` gives the runs back when the column cannot break: a part with no opportunity.
#[allow(clippy::type_complexity)]
fn ruby_pieces<'a, S: StyleSource>(
    mut base: InlineRun<'a, S>,
    base_w: Au,
    mut notes: Vec<(bool, Au, InlineRun<'a, S>)>,
    avail: Au,
) -> Result<Pieces, (InlineRun<'a, S>, Vec<(bool, Au, InlineRun<'a, S>)>)> {
    let base_ranges = base.line_ranges(avail);
    let k = base_ranges.len();
    if k < 2 {
        return Err((base, notes));
    }
    let mut note_ranges = Vec::with_capacity(notes.len());
    for (_, nw, run) in notes.iter_mut() {
        let per = Au((nw.0 + k as i32 - 1) / k as i32);
        let mut r = run.line_ranges(per);
        if r.len() < 2 {
            return Err((base, notes));
        }
        // Join the narrowest neighbours until there are k.
        while r.len() > k {
            let j = (0..r.len() - 1).min_by_key(|&j| r[j].2 + r[j + 1].2).unwrap_or(0);
            let (s, _, w0) = r[j];
            let (_, e, w1) = r.remove(j + 1);
            let _ = (w0, w1);
            r[j] = (s, e, run.range_width(s, e));
        }
        note_ranges.push(r);
    }
    let _ = base_w;
    let mut out: Pieces = Vec::with_capacity(k);
    for (i, &(s, e, bw)) in base_ranges.iter().enumerate() {
        let pw = note_ranges.iter().filter_map(|r| r.get(i)).fold(bw, |a, r| a.max(r.2));
        let b = base.piece(s, e, pw, bw);
        let ann = notes
            .iter_mut()
            .zip(&note_ranges)
            .filter_map(|((over, _, run), r)| r.get(i).map(|&(s, e, nw)| (*over, run.piece(s, e, pw, nw))))
            .collect();
        out.push((pw, b, ann));
    }
    Ok(out)
}

/// Overhang (css-ruby-1 §5.1, `ruby-overhang: auto`: "Whether, how much, and under which
/// conditions to overhang are determined by the UA"): a column with one base whose annotation
/// is wider than it may reach over text beside it, on each side half the difference, at most
/// half an em of the annotation's font ("0.5ic ... as the maximum overhang length"), never
/// over another ruby column, an atomic inline, white space or a box's edges, so it collides
/// with nothing.
fn apply_overhang(ifc: &mut Ifc) {
    for ai in 0..ifc.atomics.len() {
        let Some((k, most)) = ifc.atomics[ai].overhang else { continue };
        let text = |u: Option<&Unit>| u.is_some_and(|u| u.kind == Kind::Char && !u.has(COLLAPSIBLE) && !u.has(FORCED) && !u.ch.is_whitespace());
        let before = if text(k.checked_sub(1).and_then(|p| ifc.units.get(p))) { most } else { Au::ZERO };
        let after = if text(ifc.units.get(k + 1)) { most } else { Au::ZERO };
        if before == Au::ZERO && after == Au::ZERO {
            continue;
        }
        let a = &mut ifc.atomics[ai];
        a.outer_inline -= before + after;
        a.intrinsic = IntrinsicSizes::new(a.intrinsic.min_content - before - after, a.intrinsic.max_content - before - after);
        if let Some(r) = a.result.as_mut() {
            r.margin.inline_start = -before;
            r.margin.inline_end = -after;
        }
    }
}

/// The floats and positioned boxes in `items` and inside their inline boxes, in order.
pub(crate) fn out_of_flow_in<S: StyleSource>(tree: &BoxTree<S>, items: &[NodeId]) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack: Vec<NodeId> = items.iter().rev().copied().collect();
    while let Some(n) = stack.pop() {
        if matches!(tree.kind(n), NodeKind::Run | NodeKind::Text(_)) {
            continue;
        }
        let s = tree.style(n);
        if s.float() != Float::None || s.position().is_out_of_flow() {
            out.push(n);
        } else if is_inline_box(tree, n) {
            let kids: Vec<NodeId> = tree.box_children(n).collect();
            stack.extend(kids.into_iter().rev());
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Units

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Char,
    Open,
    Close,
    Atomic,
    Float,
    OutOfFlow,
    /// An in-flow block-level box inside an inline box (CSS 2.2 §9.2.1.1: "the inline box ...
    /// [is] broken around the block-level box"); `src` keeps the inline box it is in.
    Block,
}

/// A collapsible space (css-text-3 §4.1.1): removed at the start and end of a line.
const COLLAPSIBLE: u16 = 1;
/// Preserved white space that hangs at the end of a line (`pre-wrap`, §4.1.2: "the UA must
/// (unconditionally) hang this sequence").
const HANGS: u16 = 2;
/// A forced line break after this unit (a preserved segment break, a BK or NL character).
const FORCED: u16 = 4;
/// A soft wrap opportunity before this unit.
const SOFT: u16 = 8;
/// Starts no typographic character unit (it joins the one before).
const CLUSTER_CONT: u16 = 16;
/// A preserved tab.
const TAB: u16 = 32;
/// A word-separator character (§9.1).
const WORD_SEP: u16 = 64;
/// `overflow-wrap` may break before this unit when nothing else fits.
const EMERGENCY: u16 = 128;
/// That break also counts for min-content (`anywhere`, `word-break: break-word`).
const EMERGENCY_MIN: u16 = 256;
/// A float already placed.
const PLACED: u16 = 512;
/// A break before this unit hyphenates the line (after a soft hyphen, or at an automatic
/// hyphenation opportunity): the line ends in a hyphen.
const HYPHEN: u16 = 2048;
/// Part of a `text-combine-upright` composition (its first unit starts it).
const COMBINED: u16 = 1024;

#[derive(Clone, Copy, Debug)]
struct Unit {
    kind: Kind,
    /// Char: the text item; Open/Close: the inline box; Atomic: the atomic; Float and
    /// OutOfFlow: the node.
    item: u32,
    ch: char,
    adv: Au,
    /// Char: the byte offset in its run's text.
    src: u32,
    flags: u16,
}

impl Unit {
    fn has(&self, f: u16) -> bool {
        self.flags & f != 0
    }
}

const ROOT: u32 = u32::MAX;

/// Font numbers a box's alignment uses (CSS 2.2 §10.8.1).
#[derive(Clone, Copy, Debug, Default)]
struct VMetrics {
    /// A and D: the content area.
    a: Au,
    d: Au,
    /// A' and D': with half the leading each ("A' = A + L/2 and ... D' = D + L/2").
    a2: Au,
    d2: Au,
    line_height: Au,
    x_height: Au,
    sub: Au,
    sup: Au,
}

/// The baseline boxes are aligned by in a context (css-writing-modes-4 §4.2: "In vertical
/// typographic mode, the central baseline is used as the dominant baseline when
/// 'text-orientation' is mixed or upright. Otherwise the alphabetic baseline is used").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dominant {
    Alphabetic,
    Central,
    /// Central, under `text-orientation: upright`, where `middle` is central too (css-inline-3
    /// `dominant-baseline: middle`: "except under text-orientation: upright ... use the
    /// central baseline").
    CentralUpright,
}

/// What a run of text in font `st.font` (`vm`: that font's metrics) adds to its line box's
/// height, in a box whose first available font is `parent_font`. The run is an anonymous inline
/// box, and such a box takes its parent's font (CSS 2.2 §9.2.2.1: "inherit inheritable properties
/// from their block parent box"), so its A and D are its parent's first available font's
/// (css-inline-3 §5.3, "the first available font"): glyphs drawn in a fallback font, or in a
/// font made smaller for small capitals, do not make the line taller. Under `line-height:
/// normal`, each font used counts (css-inline-3 §5.3: "the UA may use the metrics of the fonts
/// used"; browsers do), and so does the run's own.
fn bounds(st: &InlineStyle, vm: VMetrics, parent_font: FontKey, shaper: &dyn TextShaper, dom: Dominant) -> VMetrics {
    if parent_font == st.font || matches!(st.line_height, crate::LineHeight::Normal) {
        return vm;
    }
    vmetrics(&InlineStyle { font: parent_font, ..*st }, &shaper.metrics(parent_font), dom)
}

fn vmetrics(st: &InlineStyle, m: &FontMetrics, dom: Dominant) -> VMetrics {
    let lh = st.line_height.resolve(st.font, m);
    // "L = 'line-height' - AD. Half the leading is added above A and the other half below D"
    // (CSS 2.2 §10.8.1); for `normal` the line gap is that leading (css-inline-3 §5.3).
    let l = lh - (m.ascent + m.descent);
    let half = l / 2;
    // The central baseline: "If the font is missing this baseline, it is assumed to be halfway
    // between the ascender (over) and descender (under) edges" (css-writing-modes-4 §4.2): A
    // and D measured from it are equal, and `c` is how far it is above the alphabetic one.
    let (a, d, x_height) = match dom {
        Dominant::Alphabetic => (m.ascent, m.descent, m.x_height),
        Dominant::Central | Dominant::CentralUpright => {
            let ad = m.ascent + m.descent;
            let c = m.ascent - ad / 2;
            // `middle` aligns at "the baseline of the parent box plus half the x-height of
            // the parent", the alphabetic baseline being `c` below this one.
            (ad / 2, ad - ad / 2, if dom == Dominant::Central { m.x_height - c * 2 } else { Au::ZERO })
        }
    };
    VMetrics {
        a,
        d,
        a2: a + half,
        d2: d + (l - half),
        line_height: lh,
        x_height,
        sub: m.subscript_offset,
        sup: m.superscript_offset,
    }
}

struct TextItem {
    node: NodeId,
    style: InlineStyle,
    /// Its glyphs' font's metrics: its content area (CSS 2.2 §10.6.1).
    vm: VMetrics,
    /// What it adds to its line box's height (CSS 2.2 §10.8.1, `bounds`).
    bounds: VMetrics,
    /// The first available font of the box it is in (`bounds`).
    parent_font: FontKey,
    /// The advance of the hyphen a line hyphenated after it ends in (`hyphens` not none).
    hyphen_adv: Au,
}

struct BoxItem {
    node: NodeId,
    style: InlineStyle,
    vm: VMetrics,
    margin: LogicalSides<Au>,
    border: LogicalSides<Au>,
    padding: LogicalSides<Au>,
    /// Its content area above and below its baseline: A and D, or with `text-box-trim` the
    /// `text-box-edge` metrics on the trimmed sides ("For inline boxes, trim the block-start
    /// side of the box to the corresponding text-box-edge metric of the box itself",
    /// css-inline-3 §4.2).
    content_a: Au,
    content_d: Au,
    /// It has margins, borders or padding in the block axis (holds a formatted line for
    /// `text-box-trim`: `takes_trim`).
    block_edged: bool,
    rel: LogicalVec,
    /// The inline box it is in (`ROOT`: the root inline box) and how deep it is (1 in the root).
    parent: u32,
    depth: u32,
    /// Its own 'direction' is rtl.
    rtl: bool,
    /// It is the containing block of absolutely positioned boxes inside it (css-position-3
    /// §2.1: 'position' other than static).
    cb: bool,
    /// Its parent's direction is not the container's: "The start-most fragment on the first
    /// line box in which the box appears has the start edge's margin, border, and padding ...
    /// When the parent's 'direction' property is ltr, the left-most box fragment"
    /// (css-writing-modes-4 §2.4.5.2), so its start edges are on the container's end side.
    flip: bool,
}

struct AtomicItem {
    node: NodeId,
    parent: u32,
    valign: VerticalAlign,
    /// Laid out (lines) or measured (intrinsic sizes).
    result: Option<LayoutResult>,
    intrinsic: IntrinsicSizes,
    /// The margin box in the line's axes.
    outer_inline: Au,
    outer_block: Au,
    /// From the margin box's block-start edge to its baseline (CSS 2.2 §10.8.1: "If the box
    /// does not have a baseline, align the bottom margin edge").
    baseline: Au,
    rel: LogicalVec,
    /// A ruby column that may overhang the text beside it: its unit and how far on each side
    /// (`apply_overhang`).
    overhang: Option<(usize, Au)>,
}

/// One inline formatting context, flattened.
struct Ifc {
    wm: WritingMode,
    units: Vec<Unit>,
    texts: Vec<TextItem>,
    boxes: Vec<BoxItem>,
    atomics: Vec<AtomicItem>,
    root: InlineStyle,
    root_vm: VMetrics,
    /// The advance of a space in the container's font, with its spacing (tab stops).
    space_adv: Au,
    zero_adv: Au,
    /// Bidi levels and fragments, when the context needs them (`compute_bidi`).
    bidi: Option<Box<BidiInfo>>,
    /// Vertical typographic mode (vertical-rl, vertical-lr; the sideways modes are
    /// horizontal, css-writing-modes-4 §1).
    vertical: bool,
    dom: Dominant,
    /// An initial letter at the context's start, not yet placed (`LineCtx::place_letter`).
    letter: Option<Letter>,
}

/// An inline box set as an initial letter (css-inline-3 §7): its Open and Close units.
#[derive(Clone, Copy, Debug)]
struct Letter {
    open: usize,
    close: usize,
    b: u32,
    size: f32,
    sink: u32,
    /// An atomic initial letter (css-inline-3 §7.5): its atomic; `open` and `close` are its
    /// unit and `b` is unused.
    atomic: Option<u32>,
}

/// White space waiting for the next character (css-text-3 §4.1.1).
#[derive(Default)]
struct WsState {
    /// A collapsible space: its text item and byte offset.
    space: Option<(u32, u32)>,
    /// A collapsible segment break.
    brk: Option<(u32, u32)>,
    /// The last character unit is a collapsible space.
    last_collapsible: bool,
    last_char: Option<char>,
}

struct Builder<'t, S: StyleSource> {
    tree: &'t BoxTree<S>,
    ifc: Ifc,
    ws: WsState,
    /// Lay atomic inlines out in this space; `None` to measure them (intrinsic sizes).
    space: Option<ConstraintSpace>,
    /// Leave floats and positioned boxes out: a ruby part's, which are the ruby container's
    /// context's (`ruby_out_of_flow`).
    hoist: bool,
}

/// Wide characters on both sides of a segment break remove it (css-text-3 §4.1.3, the UA's
/// rules: Chinese and Japanese are written without spaces).
fn is_wide(c: char) -> bool {
    is_ideographic(c) && !matches!(c as u32, 0xAC00..=0xD7AF)
}

fn is_word_separator(c: char) -> bool {
    // "the space (U+0020), the no-break space (U+00A0), the Ethiopic word space (U+1361), the
    // Aegean word separators (U+10100,U+10101), the Ugaritic word divider (U+1039F), and the
    // Phoenician word separator (U+1091F)" (css-text-3 §9.1).
    matches!(c as u32, 0x20 | 0xA0 | 0x1361 | 0x10100 | 0x10101 | 0x1039F | 0x1091F)
}

fn is_forced_char_or_nl(c: char) -> bool {
    c == '\n' || is_forced_char(c)
}

fn is_forced_char(c: char) -> bool {
    // "any Unicode character with the BK and NL line breaking class, must be treated as forced
    // line breaks" (css-text-3 §5.6).
    matches!(c as u32, 0x0B | 0x0C | 0x85 | 0x2028 | 0x2029)
}

/// Glue (UAX #14 GL, WJ, ZWJ) that keeps an atomic inline to its neighbour: "there must be no
/// soft wrap opportunity between atomic inlines and adjacent characters belonging to the
/// Unicode GL, WJ, or ZWJ line breaking classes" (css-text-3 §5.6), U+00A0 excepted.
fn is_glue(c: char) -> bool {
    matches!(c as u32, 0x034F | 0x2007 | 0x2011 | 0x202F | 0x2060 | 0xFEFF | 0x200D | 0x0F08 | 0x0F0C | 0x0F12 | 0x180E)
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || is_south_east_asian(c) || is_ideographic(c)
}

impl<'t, S: StyleSource> Builder<'t, S> {
    fn new(tree: &'t BoxTree<S>, container: NodeId, wm: WritingMode, space: Option<ConstraintSpace>) -> Self {
        let root = *tree.style(container).inline_style();
        let shaper = &tree.shaper.0;
        let m = shaper.metrics(root.font);
        let mut sp = Vec::new();
        shaper.shape(" ", root.font, &mut sp);
        let space_adv = sp.first().map_or(Au::ZERO, |s| s.advance) + root.letter_spacing + root.word_spacing;
        let vertical = matches!(wm.block_flow, BlockFlow::VerticalRl | BlockFlow::VerticalLr);
        let dom = match (vertical, root.text_orientation) {
            (false, _) | (true, TextOrientation::Sideways) => Dominant::Alphabetic,
            (true, TextOrientation::Mixed) => Dominant::Central,
            (true, TextOrientation::Upright) => Dominant::CentralUpright,
        };
        Builder {
            tree,
            ifc: Ifc {
                wm,
                units: Vec::new(),
                texts: Vec::new(),
                boxes: Vec::new(),
                atomics: Vec::new(),
                root,
                root_vm: vmetrics(&root, &m, dom),
                space_adv,
                zero_adv: m.zero_advance,
                bidi: None,
                vertical,
                dom,
                letter: None,
            },
            ws: WsState::default(),
            space,
            hoist: false,
        }
    }

    fn push(&mut self, kind: Kind, item: u32, ch: char, src: u32, flags: u16) {
        self.ifc.units.push(Unit { kind, item, ch, adv: Au::ZERO, src, flags });
    }

    fn emit_char(&mut self, c: char, item: u32, src: u32, flags: u16) {
        let flags = if is_word_separator(c) { flags | WORD_SEP } else { flags };
        self.push(Kind::Char, item, c, src, flags);
        self.ws.last_collapsible = flags & COLLAPSIBLE != 0;
        self.ws.last_char = Some(c);
    }

    /// "Any collapsible space immediately following another collapsible space—even one
    /// outside the boundary of the inline containing that space, provided both spaces are
    /// within the same inline formatting context—is collapsed to have zero advance width"
    /// (css-text-3 §4.1.1): it is left out (the soft wrap opportunity is the first one's).
    fn emit_collapsible_space(&mut self, item: u32, src: u32) {
        if !self.ws.last_collapsible {
            self.emit_char(' ', item, src, COLLAPSIBLE | WORD_SEP);
        }
    }

    /// Settle the white space waiting before `next` (`None`: a box boundary or the end).
    fn flush(&mut self, next: Option<char>) {
        if let Some((item, src)) = self.ws.brk.take() {
            self.ws.space = None;
            // "Then any remaining segment break is either transformed into a space (U+0020) or
            // removed depending on the context before and after the break" (§4.1.3).
            let prev = self.ws.last_char;
            let zwsp = prev == Some('\u{200B}') || next == Some('\u{200B}');
            let wide = prev.is_some_and(is_wide) && next.is_some_and(is_wide);
            if !zwsp && !wide {
                self.emit_collapsible_space(item, src);
            }
        } else if let Some((item, src)) = self.ws.space.take() {
            self.emit_collapsible_space(item, src);
        }
    }

    fn add_run(&mut self, n: NodeId) {
        let st = *self.tree.style(n).inline_style();
        let item = self.ifc.texts.len() as u32;
        let m = self.tree.shaper.0.metrics(st.font);
        let vm = vmetrics(&st, &m, self.ifc.dom);
        let parent_font = self.tree.parent(n).map_or(st.font, |p| self.tree.style(p).inline_style().font);
        let bounds = bounds(&st, vm, parent_font, &*self.tree.shaper.0, self.ifc.dom);
        self.ifc.texts.push(TextItem { node: n, style: st, vm, bounds, parent_font, hyphen_adv: Au::ZERO });
        let text = self.tree.text(n);
        let mode = st.white_space_collapse;
        let mut it = text.char_indices().peekable();
        while let Some((b, c)) = it.next() {
            let b = b as u32;
            // A CR LF pair is one segment break; a lone CR is one too.
            let c = if c == '\r' {
                if matches!(it.peek(), Some((_, '\n'))) {
                    continue;
                }
                '\n'
            } else {
                c
            };
            match mode {
                WhiteSpaceCollapse::Collapse | WhiteSpaceCollapse::PreserveBreaks => match c {
                    ' ' | '\t' => {
                        // "Any sequence of collapsible spaces and tabs immediately preceding or
                        // following a segment break is removed" (§4.1.1).
                        if self.ws.brk.is_none() && self.ws.space.is_none() {
                            self.ws.space = Some((item, b));
                        }
                    }
                    '\n' if mode == WhiteSpaceCollapse::PreserveBreaks => {
                        // `pre-line`: "preserves segment breaks in the source as forced line
                        // breaks" (css-text-4).
                        self.ws.space = None;
                        self.flush(Some('\n'));
                        self.emit_char('\n', item, b, FORCED);
                    }
                    '\n' => {
                        self.ws.space = None;
                        if self.ws.brk.is_none() {
                            self.ws.brk = Some((item, b));
                        }
                    }
                    _ => {
                        self.flush(Some(c));
                        let f = if is_forced_char(c) { FORCED } else { 0 };
                        self.emit_char(c, item, b, f);
                    }
                },
                WhiteSpaceCollapse::Discard => {
                    if !matches!(c, ' ' | '\t' | '\n') {
                        self.flush(Some(c));
                        self.emit_char(c, item, b, if is_forced_char(c) { FORCED } else { 0 });
                    }
                }
                WhiteSpaceCollapse::Preserve | WhiteSpaceCollapse::BreakSpaces | WhiteSpaceCollapse::PreserveSpaces => {
                    self.flush(Some(c));
                    let hang = if mode == WhiteSpaceCollapse::BreakSpaces { 0 } else { HANGS };
                    let c = if mode == WhiteSpaceCollapse::PreserveSpaces && matches!(c, '\t' | '\n') { ' ' } else { c };
                    match c {
                        ' ' => self.emit_char(' ', item, b, hang | WORD_SEP),
                        '\t' => self.emit_char('\t', item, b, hang | TAB),
                        '\n' => self.emit_char('\n', item, b, FORCED),
                        _ => self.emit_char(c, item, b, if is_forced_char(c) { FORCED } else { 0 }),
                    }
                }
            }
        }
    }

    /// Nothing with content is in this context yet: an initial letter may start here.
    fn at_start(&self) -> bool {
        self.ifc.letter.is_none()
            && self.ifc.units.iter().all(|u| match u.kind {
                Kind::Char => u.has(COLLAPSIBLE),
                Kind::Open | Kind::Float | Kind::OutOfFlow => true,
                _ => false,
            })
    }

    fn add_atomic(&mut self, n: NodeId, parent: u32) {
        self.flush(Some('\u{FFFC}'));
        // An atomic inline with `initial-letter` at the start (css-inline-3 §7.5).
        if let Some(il) = self.tree.style(n).inline_style().initial_letter {
            if self.at_start() {
                let open = self.ifc.units.len();
                let atomic = Some(self.ifc.atomics.len() as u32);
                self.ifc.letter = Some(Letter { open, close: open, b: u32::MAX, size: il.size, sink: il.sink, atomic });
            }
        }
        let wm = self.ifc.wm;
        let style = self.tree.style(n);
        let valign = style.inline_style().vertical_align;
        let index = self.ifc.atomics.len() as u32;
        let mut a = AtomicItem {
            node: n,
            parent,
            valign,
            result: None,
            intrinsic: IntrinsicSizes::ZERO,
            outer_inline: Au::ZERO,
            outer_block: Au::ZERO,
            baseline: Au::ZERO,
            rel: LogicalVec::default(),
            overhang: None,
        };
        match self.space {
            Some(cs) => {
                // "inline-block ... shrink-to-fit" (CSS 2.2 §10.3.9); it is a formatting context
                // of its own (§9.4.1).
                let space = ConstraintSpace { inline_sizing: InlineSizing::ShrinkToFit, establishes_bfc: true, ..cs };
                let r = layout_block_level(self.tree, n, &space);
                let size = r.fragment.size_in(wm);
                let m = r.margin;
                a.outer_inline = size.inline + m.inline_start + m.inline_end;
                a.outer_block = size.block + m.block_start + m.block_end;
                // "The baseline of an 'inline-block' is the baseline of its last line box in
                // the normal flow, unless it has either no in-flow line boxes or if its
                // 'overflow' property has a computed value other than 'visible', in which case
                // the baseline is the bottom margin edge" (CSS 2.2 §10.8.1); a flex or grid box
                // gives its first (css-align-3 §9.1).
                let orth = r.fragment.writing_mode.is_orthogonal_to(wm);
                let scroll = style.overflow_x().is_scroll_container() || style.overflow_y().is_scroll_container();
                let own = match (matches!(self.tree.kind(n), NodeKind::Container), style.display_inner()) {
                    (true, DisplayInner::Flow | DisplayInner::FlowRoot) => r.fragment.last_baseline,
                    (true, _) => r.fragment.first_baseline,
                    _ => r.fragment.first_baseline,
                };
                a.baseline = match own {
                    Some(b) if !orth && !scroll && !matches!(self.tree.kind(n), NodeKind::Replaced(_)) => m.block_start + b,
                    // "If an atomic inline ... does not have a baseline, then the UA synthesizes
                    // a baseline table thus: alphabetic ... at the under margin edge. central:
                    // halfway between the under and over margin edges of the box"
                    // (css-writing-modes-4 §4.3).
                    _ if self.ifc.dom != Dominant::Alphabetic => a.outer_block / 2,
                    _ => a.outer_block,
                };
                a.rel = relative_offset(style, wm, cs.available_inline, cs.percentage_block);
                a.result = Some(r);
            }
            None => {
                a.intrinsic = intrinsic_contribution(self.tree, n, wm);
                a.outer_inline = a.intrinsic.max_content;
            }
        }
        self.ifc.atomics.push(a);
        self.push(Kind::Atomic, index, '\u{FFFC}', 0, 0);
        self.ws.last_collapsible = false;
        self.ws.last_char = Some('\u{FFFC}');
    }

    /// A ruby container (css-ruby-1): its segments (`ruby_segments`), each base with its
    /// annotations one column, an atomic unit on the line (no break inside it; breaks between
    /// columns, white space between bases kept as spaces); a segment with a spanning or merged
    /// annotation level is one column holding all its bases. Its floats and positioned boxes
    /// come first, at its start (`ruby_out_of_flow`).
    fn add_ruby(&mut self, n: NodeId, parent: u32) {
        let tree = self.tree;
        for h in ruby_out_of_flow(tree, n) {
            self.flush(None);
            if tree.style(h).position().is_out_of_flow() {
                self.push(Kind::OutOfFlow, h.0, '\0', parent, 0);
            } else {
                self.push(Kind::Float, h.0, '\0', 0, 0);
            }
        }
        for seg in ruby_segments(tree, n) {
            let position = |_j: usize, l: &RubyLevel| {
                let first = l.spanning.or(l.container).or_else(|| l.notes.first().copied());
                first.map_or(RubyPosition::AlternateOver, |f| tree.style(f).inline_style().ruby_position)
            };
            // "alternate: If multiple levels of annotation are present, alternate over and
            // under"; the first level where `over` or `under` says.
            let over = |j: usize, p: RubyPosition| match p {
                RubyPosition::Over | RubyPosition::InterCharacter => true,
                RubyPosition::Under => false,
                RubyPosition::AlternateOver => j % 2 == 0,
                RubyPosition::AlternateUnder => j % 2 == 1,
            };
            let base_nodes: Vec<NodeId> = seg.bases.iter().filter_map(|b| if let RubyBase::Box(x) = b { Some(*x) } else { None }).collect();
            let mut levels: Vec<ColLevel> = Vec::new();
            for (j, l) in seg.levels.iter().enumerate() {
                let p = position(j, l);
                let o = over(j, p);
                if let Some(s) = l.spanning {
                    let items = tree.box_children(s).filter(|&k| !is_out_of_flow_box(tree, k)).collect();
                    levels.push(ColLevel { over: o, notes: LevelNotes::Spanning(RubyPart { style: s, items }) });
                    continue;
                }
                // `ruby-merge` (§4.2) on the level's annotation container: "merge: ...
                // concatenated as inline boxes within their annotation container, and laid out
                // in a single anonymous ruby annotation box spanning all their associated ruby
                // base boxes"; "auto: ... render as separate if all ruby annotation boxes fit
                // within the advances of their corresponding base boxes", merged otherwise.
                // "Inter-character annotations are always separate".
                let style_of = l.container.unwrap_or(l.notes[0]);
                let merge = p != RubyPosition::InterCharacter
                    && l.notes.len() > 1
                    && match tree.style(style_of).inline_style().ruby_merge {
                        RubyMerge::Separate => false,
                        RubyMerge::Merge => true,
                        RubyMerge::Auto => l.notes.iter().enumerate().any(|(i, &x)| {
                            let base = base_nodes.get(i).map_or(Au::ZERO, |&b| ruby_part_width(tree, &RubyPart::of(b)));
                            ruby_part_width(tree, &RubyPart::of(x)) > base
                        }),
                    };
                let notes = if merge {
                    LevelNotes::Spanning(RubyPart { style: style_of, items: l.notes.clone() })
                } else {
                    LevelNotes::Paired(l.notes.iter().map(|&x| Some(RubyPart::of(x))).collect())
                };
                levels.push(ColLevel { over: o, notes });
            }
            if levels.iter().any(|l| matches!(l.notes, LevelNotes::Spanning(_))) {
                let bases = base_nodes.iter().map(|&b| RubyPart::of(b)).collect();
                self.ruby_column(n, parent, bases, levels);
                continue;
            }
            // Separate: a column per base, the white space between bases kept.
            let count = levels.iter().map(|l| if let LevelNotes::Paired(v) = &l.notes { v.len() } else { 0 }).max().unwrap_or(0).max(base_nodes.len());
            let take = |levels: &mut Vec<ColLevel>, i: usize| -> Vec<ColLevel> {
                levels
                    .iter_mut()
                    .filter_map(|l| match &mut l.notes {
                        LevelNotes::Paired(v) => v.get_mut(i).and_then(Option::take).map(|p| ColLevel { over: l.over, notes: LevelNotes::Paired(vec![Some(p)]) }),
                        LevelNotes::Spanning(_) => None,
                    })
                    .collect()
            };
            let mut i = 0;
            let last_box = seg.bases.iter().rposition(|b| matches!(b, RubyBase::Box(_)));
            for (k, part) in seg.bases.iter().enumerate() {
                match *part {
                    // "Inter-base white space" stays between the columns, as a space.
                    RubyBase::Space(s) => {
                        if last_box.is_some_and(|l| k < l) && i > 0 {
                            self.add_run(s);
                        }
                    }
                    RubyBase::Box(b) => {
                        let notes = take(&mut levels, i);
                        self.ruby_column(n, parent, vec![RubyPart::of(b)], notes);
                        i += 1;
                    }
                }
            }
            // Annotations past the bases pair with empty bases.
            while i < count {
                let notes = take(&mut levels, i);
                self.ruby_column(n, parent, Vec::new(), notes);
                i += 1;
            }
        }
    }

    /// One ruby column (css-ruby-1 §3.1): `bases` side by side in slots, each slot as wide as
    /// its base and the annotations paired with it ("the ruby column ... as wide as the
    /// widest"), a spanning annotation's extra width "distributed equally among the spanned
    /// columns"; the levels stacked over and under the bases, the nearest first, each part
    /// spread in its slot (or across the column) by its `ruby-align`. Its baseline is the
    /// bases'. A one-base column wider than the line breaks inside its base when it can
    /// (`ruby_pieces`).
    fn ruby_column(&mut self, ruby: NodeId, parent: u32, bases: Vec<RubyPart>, levels: Vec<ColLevel>) {
        self.flush(Some('\u{FFFC}'));
        let tree = self.tree;
        let nslots = bases.len().max(1);
        // Each part built once: widths from its units when laid out, from its intrinsic sizes
        // when only measured.
        let space = self.space;
        let width_of = |part: &RubyPart| -> (Au, Option<InlineRun<'t, S>>) {
            match space {
                Some(cs) => {
                    let run = ruby_run(tree, part, &cs);
                    (run.one_line_width(&part.items), Some(run))
                }
                None => (ruby_part_width(tree, part), None),
            }
        };
        let mut base_w = vec![Au::ZERO; nslots];
        let mut base_runs = Vec::new();
        for (i, b) in bases.iter().enumerate() {
            let (w, r) = width_of(b);
            base_w[i] = w;
            base_runs.push(r);
        }
        // Per level: (over, spanning, [(slot, width, run, part)]).
        let mut rows: Vec<(bool, bool, Vec<(usize, Au, Option<InlineRun<'t, S>>, &RubyPart)>)> = Vec::new();
        let mut font_em = Au::ZERO;
        for l in &levels {
            match &l.notes {
                LevelNotes::Spanning(p) => {
                    font_em = font_em.max(tree.style(p.style).inline_style().font.size);
                    let (w, r) = width_of(p);
                    rows.push((l.over, true, vec![(0, w, r, p)]));
                }
                LevelNotes::Paired(v) => {
                    let mut row = Vec::new();
                    for (i, p) in v.iter().enumerate() {
                        if let Some(p) = p.as_ref().filter(|_| i < nslots) {
                            font_em = font_em.max(tree.style(p.style).inline_style().font.size);
                            let (w, r) = width_of(p);
                            row.push((i, w, r, p));
                        }
                    }
                    rows.push((l.over, false, row));
                }
            }
        }
        let mut slot_w = base_w.clone();
        for (_, spanning, row) in &rows {
            if !spanning {
                for &(i, w, _, _) in row {
                    slot_w[i] = slot_w[i].max(w);
                }
            }
        }
        let total: Au = slot_w.iter().fold(Au::ZERO, |a, &w| a + w);
        let need = rows.iter().filter(|r| r.1).flat_map(|r| r.2.iter().map(|x| x.1)).fold(Au::ZERO, Au::max);
        if need > total {
            let extra = need - total;
            let n = nslots as i32;
            for (i, w) in slot_w.iter_mut().enumerate() {
                *w += Au(extra.0 / n + if (i as i32) < extra.0 % n { 1 } else { 0 });
            }
        }
        let w = slot_w.iter().fold(Au::ZERO, |a, &x| a + x);
        let one_base = bases.len() == 1 && rows.iter().all(|r| !r.1);
        // Overhang over the text beside a one-base column (`apply_overhang`).
        let widest_base = base_w.iter().copied().fold(Au::ZERO, Au::max);
        let overhang = (nslots == 1 && !rows.is_empty() && w > widest_base).then(|| ((w - widest_base) / 2).min(font_em / 2)).filter(|&o| o > Au::ZERO);
        let Some(cs) = space else {
            // Measured: a column that may break inside its base is as narrow as its widest
            // part's min-content.
            let mut min = w;
            if one_base && !rows.is_empty() {
                let parts: Vec<&RubyPart> = std::iter::once(&bases[0]).chain(rows.iter().flat_map(|r| r.2.iter().map(|x| x.3))).collect();
                let sizes: Vec<IntrinsicSizes> = parts.iter().map(|p| intrinsic_sizes_with(tree, p.style, &p.items, true)).collect();
                if sizes.iter().all(|s| s.min_content < s.max_content) {
                    min = sizes.iter().map(|s| s.min_content).fold(Au::ZERO, Au::max);
                }
            }
            self.push_column(ruby, parent, w, IntrinsicSizes::new(min, w), None, overhang);
            return;
        };
        // Breaking inside the base (§3.4.2).
        if one_base && !rows.is_empty() && w > cs.available_inline {
            if let Some(base_run) = base_runs[0].take() {
                let notes: Vec<(bool, Au, InlineRun<'t, S>)> =
                    rows.iter_mut().filter_map(|r| r.2.first_mut().and_then(|x| x.2.take().map(|run| (r.0, x.1, run)))).collect();
                match ruby_pieces(base_run, base_w[0], notes, cs.available_inline) {
                    Ok(pieces) => {
                        for (pw, base, ann) in pieces {
                            let ann = ann.into_iter().map(|(o, p)| (o, vec![(Au::ZERO, p)], Au::ZERO)).collect();
                            self.push_column(ruby, parent, pw, IntrinsicSizes::new(pw, pw), Some((vec![(Au::ZERO, base)], ann)), None);
                        }
                        return;
                    }
                    Err((base_run, notes)) => {
                        base_runs[0] = Some(base_run);
                        let mut it = notes.into_iter();
                        for r in rows.iter_mut() {
                            if let Some(x) = r.2.first_mut() {
                                x.2 = it.next().map(|n| n.2);
                            }
                        }
                    }
                }
            }
        }
        let mut slot_x = Vec::with_capacity(nslots);
        let mut x = Au::ZERO;
        for &sw in &slot_w {
            slot_x.push(x);
            x += sw;
        }
        let base_parts: Vec<(Au, PartOut)> = base_runs
            .into_iter()
            .enumerate()
            .filter_map(|(i, r)| r.map(|r| (slot_x[i], ruby_part(tree, r, slot_w[i], base_w[i]))))
            .collect();
        let mut ann: Vec<(bool, Vec<(Au, PartOut)>, Au)> = Vec::new();
        for (o, spanning, row) in rows {
            let mut parts = Vec::new();
            for (i, nw, r, _) in row {
                let Some(r) = r else { continue };
                let (x0, sw) = if spanning { (Au::ZERO, w) } else { (slot_x[i], slot_w[i]) };
                parts.push((x0, ruby_part(tree, r, sw, nw)));
            }
            ann.push((o, parts, Au::ZERO));
        }
        self.push_column(ruby, parent, w, IntrinsicSizes::new(w, w), Some((base_parts, ann)), overhang);
    }

    /// A ruby column `w` wide on the line: its bases' and annotations' parts laid out (`None`
    /// when only measured), each at its inline offset, the annotation rows over or under.
    fn push_column(
        &mut self,
        ruby: NodeId,
        parent: u32,
        w: Au,
        intrinsic: IntrinsicSizes,
        parts: Option<(Vec<(Au, PartOut)>, Vec<(bool, Vec<(Au, PartOut)>, Au)>)>,
        overhang: Option<Au>,
    ) {
        let tree = self.tree;
        let wm = self.ifc.wm;
        let style = tree.style(ruby);
        let index = self.ifc.atomics.len() as u32;
        let mut a = AtomicItem {
            node: ruby,
            parent,
            valign: style.inline_style().vertical_align,
            result: None,
            intrinsic,
            outer_inline: w,
            outer_block: Au::ZERO,
            baseline: Au::ZERO,
            rel: LogicalVec::default(),
            overhang: overhang.map(|o| (self.ifc.units.len(), o)),
        };
        if let (Some(cs), Some((base_parts, ann))) = (self.space, parts) {
            let over_start = over_is_block_start(wm);
            let over_of = |p: &PartOut| {
                let bl = p.baseline.unwrap_or(p.block);
                if over_start { bl } else { p.block - bl }
            };
            let mut bl = Au::ZERO;
            let mut below = Au::ZERO;
            if base_parts.is_empty() {
                // An empty base (annotations past the bases) still has the container's line:
                // its annotations stand where the others do.
                let st = style.inline_style();
                let vm = vmetrics(st, &tree.shaper.0.metrics(st.font), self.ifc.dom);
                (bl, below) = (vm.a2, vm.d2);
            }
            for (_, p) in &base_parts {
                bl = bl.max(over_of(p));
                below = below.max(p.block - over_of(p));
            }
            // Over to under: the over levels farthest first, the bases, the under levels; each
            // row as tall as its tallest part.
            let mut placed: Vec<(Au, Au, PartOut)> = Vec::new();
            let mut d = Au::ZERO;
            let (overs, unders): (Vec<_>, Vec<_>) = ann.into_iter().partition(|r| r.0);
            for (_, parts, _) in overs.into_iter().rev() {
                let h = parts.iter().map(|p| p.1.block).fold(Au::ZERO, Au::max);
                for (x0, p) in parts {
                    placed.push((x0, d, p));
                }
                d += h;
            }
            let base_d = d;
            for (x0, p) in base_parts {
                let at = base_d + bl - over_of(&p);
                placed.push((x0, at, p));
            }
            d += bl + below;
            for (_, parts, _) in unders {
                let h = parts.iter().map(|p| p.1.block).fold(Au::ZERO, Au::max);
                for (x0, p) in parts {
                    placed.push((x0, d, p));
                }
                d += h;
            }
            let total_b = d;
            let mut children = Vec::new();
            for (x0, d, p) in placed {
                let top = if over_start { d } else { total_b - d - p.block };
                for mut c in p.children {
                    c.offset.inline += x0;
                    c.offset.block += top;
                    children.push(c);
                }
            }
            let baseline = if over_start { base_d + bl } else { total_b - base_d - bl };
            let fragment = Fragment {
                node: ruby,
                writing_mode: wm,
                size: LogicalSize::new(w, total_b),
                border: LogicalSides::all(Au::ZERO),
                padding: LogicalSides::all(Au::ZERO),
                children,
                first_baseline: Some(baseline),
                last_baseline: Some(baseline),
            };
            a.outer_block = total_b;
            a.baseline = baseline;
            a.rel = relative_offset(style, wm, cs.available_inline, cs.percentage_block);
            a.result = Some(LayoutResult {
                fragment: Arc::new(fragment),
                margin: LogicalSides::all(Au::ZERO),
                start_margin: CollapsedMargin::ZERO,
                end_margin: CollapsedMargin::ZERO,
                collapses_through: false,
            });
        }
        self.ifc.atomics.push(a);
        self.push(Kind::Atomic, index, '\u{FFFC}', 0, 0);
        self.ws.last_collapsible = false;
        self.ws.last_char = Some('\u{FFFC}');
    }

    fn add_items(&mut self, items: &[NodeId]) {
        enum Walk {
            Enter(NodeId, u32),
            Exit(u32),
        }
        let mut stack: Vec<Walk> = items.iter().rev().map(|&n| Walk::Enter(n, ROOT)).collect();
        while let Some(w) = stack.pop() {
            match w {
                Walk::Exit(b) => {
                    self.flush(None);
                    self.push(Kind::Close, b, '\0', 0, 0);
                }
                Walk::Enter(n, parent) => {
                    if matches!(self.tree.kind(n), NodeKind::Run) {
                        self.add_run(n);
                        continue;
                    }
                    let style = self.tree.style(n);
                    if self.hoist && is_out_of_flow_box(self.tree, n) {
                        continue;
                    }
                    if !matches!(self.tree.kind(n), NodeKind::Text(_)) && style.position().is_out_of_flow() {
                        // White space is processed as if it were not there: a space before it
                        // stays before it on the line, and one after it collapses with that one
                        // (css-text-3 §4.1.1), so its static position is after the space (the
                        // place a zero-width inline box there would have, CSS 2.2 §10.3.7). A
                        // segment break waits for the character after it (§4.1.3).
                        if self.ws.brk.is_none() {
                            if let Some((item, src)) = self.ws.space.take() {
                                self.emit_collapsible_space(item, src);
                            }
                        }
                        // `src` keeps the inline box it is in.
                        self.push(Kind::OutOfFlow, n.0, '\0', parent, 0);
                    } else if !matches!(self.tree.kind(n), NodeKind::Text(_)) && style.float() != Float::None {
                        self.push(Kind::Float, n.0, '\0', 0, 0);
                    } else if parent != ROOT && style.display_outer() == DisplayOuter::Block && !matches!(self.tree.kind(n), NodeKind::Text(_)) {
                        // The lines around it end; white space next to it is at a line's end
                        // or start.
                        self.flush(None);
                        self.push(Kind::Block, n.0, '\0', parent, 0);
                        self.ws.last_collapsible = true;
                        self.ws.last_char = None;
                    } else if !matches!(self.tree.kind(n), NodeKind::Run | NodeKind::Text(_))
                        && style.ruby_display() == RubyDisplay::Container
                    {
                        self.add_ruby(n, parent);
                    } else if is_inline_box(self.tree, n) {
                        self.flush(None);
                        let wm = self.ifc.wm;
                        let pct = self.space.and_then(|s| s.percentage_inline);
                        let bm = BoxModel::resolve(style, wm, pct);
                        let st = *style.inline_style();
                        let m = self.tree.shaper.0.metrics(st.font);
                        let rel = match self.space {
                            Some(cs) => relative_offset(style, wm, cs.available_inline, cs.percentage_block),
                            None => LogicalVec::default(),
                        };
                        let b = self.ifc.boxes.len() as u32;
                        let container_rtl = wm.direction == Direction::Rtl;
                        let (parent_rtl, depth) = if parent == ROOT {
                            (container_rtl, 1)
                        } else {
                            let p = &self.ifc.boxes[parent as usize];
                            (p.rtl, p.depth + 1)
                        };
                        let vm = vmetrics(&st, &m, self.ifc.dom);
                        let (mut content_a, mut content_d) = (vm.a, vm.d);
                        if st.text_box_trim != TextBoxTrim::None {
                            let (over, under) = text_edges(&st, &m, self.ifc.dom);
                            // Block-start is the over side unless the lines are flipped
                            // (vertical-lr: "trims the block-start (not over) side").
                            let over_start = over_is_block_start(self.ifc.wm);
                            let (trim_over, trim_under) = if over_start {
                                (st.text_box_trim.start(), st.text_box_trim.end())
                            } else {
                                (st.text_box_trim.end(), st.text_box_trim.start())
                            };
                            if trim_over {
                                content_a = over;
                            }
                            if trim_under {
                                content_d = under;
                            }
                        }
                        let margin = bm.margin.map(|m| m.unwrap_or_default());
                        let block_edged =
                            bm.border.block_sum() + bm.padding.block_sum() + margin.block_start + margin.block_end != Au::ZERO;
                        self.ifc.boxes.push(BoxItem {
                            node: n,
                            style: st,
                            vm,
                            margin,
                            border: bm.border,
                            padding: bm.padding,
                            content_a,
                            content_d,
                            block_edged,
                            rel,
                            parent,
                            depth,
                            rtl: style.writing_mode().direction == Direction::Rtl,
                            cb: style.position() != Position::Static,
                            flip: parent_rtl != container_rtl,
                        });
                        // "The initial-letter property applies to ... inline-level boxes at the
                        // start of the first line" (css-inline-3 §7.2): nothing with content
                        // before it in this context.
                        if let Some(il) = st.initial_letter {
                            if self.at_start() {
                                let open = self.ifc.units.len();
                                self.ifc.letter = Some(Letter { open, close: open, b, size: il.size, sink: il.sink, atomic: None });
                            }
                        }
                        self.push(Kind::Open, b, '\0', 0, 0);
                        stack.push(Walk::Exit(b));
                        let kids: Vec<NodeId> = self.tree.box_children(n).collect();
                        stack.extend(kids.into_iter().rev().map(|k| Walk::Enter(k, b)));
                    } else {
                        self.add_atomic(n, parent);
                    }
                }
            }
        }
        self.flush(None);
    }

    /// Shape each run, add spacing, find the soft wrap opportunities.
    fn finish(mut self) -> Ifc {
        let shaper = &self.tree.shaper.0;
        let ifc = &mut self.ifc;
        // Advances: each run's characters are contiguous.
        let mut shaped: Vec<ShapedChar> = Vec::new();
        let mut buf = String::new();
        let mut i = 0;
        while i < ifc.units.len() {
            let u = ifc.units[i];
            match u.kind {
                Kind::Char => {
                    let item = u.item;
                    let mut j = i;
                    buf.clear();
                    while j < ifc.units.len() && ifc.units[j].kind == Kind::Char && ifc.units[j].item == item {
                        let c = ifc.units[j].ch;
                        buf.push(if c == '\t' || c == '\n' || is_forced_char(c) { ' ' } else { c });
                        j += 1;
                    }
                    shaped.clear();
                    let st = ifc.texts[item as usize].style;
                    if st.hyphens != Hyphens::None {
                        // `hyphenate-character: auto` (css-text-4 §6.2): U+2010.
                        let mut h = Vec::new();
                        if ifc.vertical {
                            shaper.shape_vertical("\u{2010}", st.font, st.text_orientation, &mut h);
                        } else {
                            shaper.shape("\u{2010}", st.font, &mut h);
                        }
                        ifc.texts[item as usize].hyphen_adv = h.first().map_or(Au::ZERO, |s| s.advance);
                    }
                    if ifc.vertical {
                        shaper.shape_vertical(&buf, st.font, st.text_orientation, &mut shaped);
                    } else {
                        shaper.shape(&buf, st.font, &mut shaped);
                    }
                    for k in i..j {
                        let sc = shaped.get(k - i).copied().unwrap_or_default();
                        let unit = &mut ifc.units[k];
                        if !sc.cluster_start {
                            unit.flags |= CLUSTER_CONT;
                        }
                        if unit.has(FORCED) || unit.has(TAB) {
                            continue;
                        }
                        // A soft hyphen is not rendered unless the line breaks after it.
                        if unit.ch == '\u{AD}' {
                            unit.adv = Au::ZERO;
                            continue;
                        }
                        let mut adv = sc.advance;
                        // "Letter-spacing is applied to each typographic character unit"
                        // (§9.2), here after it; `line_end_spacing` takes back the last one on a
                        // line ("it is not applied at the beginning or end of a line").
                        if sc.cluster_start {
                            adv += st.letter_spacing;
                        }
                        // "Additional spacing is applied to each word separator" (§9.1); "if a
                        // word-separating character has a zero advance width ... the user agent
                        // must not create an additional spacing".
                        if unit.has(WORD_SEP) && sc.advance != Au::ZERO {
                            adv += st.word_spacing;
                        }
                        unit.adv = adv;
                    }
                    if ifc.vertical && st.text_combine_upright != TextCombineUpright::None {
                        combine_upright(ifc, i, j);
                    }
                    i = j;
                }
                // A box's start edges are on the container's start side, or its end side when it
                // is `flip`ped (css-writing-modes-4 §2.4.5.2).
                Kind::Open | Kind::Close => {
                    let b = &ifc.boxes[u.item as usize];
                    let start = b.margin.inline_start + b.border.inline_start + b.padding.inline_start;
                    let end = b.margin.inline_end + b.border.inline_end + b.padding.inline_end;
                    ifc.units[i].adv = if (u.kind == Kind::Open) != b.flip { start } else { end };
                    i += 1;
                }
                Kind::Atomic => {
                    ifc.units[i].adv = ifc.atomics[u.item as usize].outer_inline;
                    i += 1;
                }
                _ => i += 1,
            }
        }
        find_breaks(ifc, shaper.as_ref());
        self.ifc
    }
}

/// The style that governs a unit's text properties: its run's, or for an atomic inline its
/// parent box's (or the container's).
/// Unit `i` is a character with `hanging-punctuation: first` that hangs at a line's start
/// (an opening bracket or quote; it is the line's first content, which the caller knows).
fn hangs_first(ifc: &Ifc, i: usize) -> bool {
    let u = &ifc.units[i];
    u.kind == Kind::Char && !u.has(COLLAPSIBLE) && ifc.texts[u.item as usize].style.hanging_punctuation.first && hangable_bracket(u.ch).0
}

/// Nothing after unit `i` draws on its line before a break: the end of the content, or a
/// soft wrap opportunity or forced break past spaces that collapse or hang and boxes with no
/// inline edges. `content_end`: only the end of the content counts.
fn line_may_end_after(ifc: &Ifc, i: usize, content_end: bool) -> bool {
    if ifc.units[i].has(FORCED) {
        return !content_end;
    }
    for u in &ifc.units[i + 1..] {
        if !content_end && u.has(SOFT) {
            return true;
        }
        match u.kind {
            Kind::Char if u.has(COLLAPSIBLE) || u.has(HANGS) => {
                if u.has(FORCED) && !content_end {
                    return true;
                }
            }
            Kind::Float | Kind::OutOfFlow => {}
            Kind::Open | Kind::Close if u.adv == Au::ZERO => {}
            Kind::Block => return !content_end,
            _ => return false,
        }
    }
    true
}

/// Unit `i` hangs at the end of a line if the line ends after it: a stop or comma with
/// `force-end` (or `allow-end` when `allow`: in fitting, where it only hangs if it does not
/// fit), or a closing bracket or quote with `last` at the end of the content.
fn hangs_end(ifc: &Ifc, i: usize, allow: bool) -> bool {
    let u = &ifc.units[i];
    if u.kind != Kind::Char || u.has(COLLAPSIBLE) {
        return false;
    }
    let hp = ifc.texts[u.item as usize].style.hanging_punctuation;
    let stop = is_stop_or_comma(u.ch) && (hp.end == HangEnd::Force || (allow && hp.end == HangEnd::Allow));
    if stop && line_may_end_after(ifc, i, false) {
        return true;
    }
    hp.last && hangable_bracket(u.ch).1 && line_may_end_after(ifc, i, true)
}

/// The hyphen's advance when the line breaks before unit `i` (`HYPHEN`): the hyphen of the
/// text before it.
fn hyphen_before(ifc: &Ifc, i: usize) -> Au {
    if !ifc.units.get(i).is_some_and(|u| u.has(HYPHEN)) {
        return Au::ZERO;
    }
    ifc.units[..i].iter().rev().find(|u| u.kind == Kind::Char).map_or(Au::ZERO, |u| ifc.texts[u.item as usize].hyphen_adv)
}

/// The text unit a hyphen is drawn after when the line [.., e) is hyphenated.
fn hyphenated_unit(ifc: &Ifc, s: usize, e: usize) -> Option<usize> {
    if e <= s || !ifc.units.get(e).is_some_and(|u| u.has(HYPHEN)) || ifc.units[e - 1].has(FORCED) {
        return None;
    }
    (s..e).rev().find(|&k| ifc.units[k].kind == Kind::Char)
}

fn unit_style<'a>(ifc: &'a Ifc, u: &Unit) -> &'a InlineStyle {
    match u.kind {
        Kind::Char => &ifc.texts[u.item as usize].style,
        Kind::Atomic => {
            let p = ifc.atomics[u.item as usize].parent;
            if p == ROOT { &ifc.root } else { &ifc.boxes[p as usize].style }
        }
        Kind::Open | Kind::Close => &ifc.boxes[u.item as usize].style,
        _ => &ifc.root,
    }
}

/// Whether `c` may be combined under `tcu`.
fn combinable(c: char, tcu: TextCombineUpright) -> bool {
    match tcu {
        TextCombineUpright::None => false,
        TextCombineUpright::All => !matches!(c, ' ' | '\t' | '\n'),
        TextCombineUpright::Digits(_) => c.is_ascii_digit(),
    }
}

/// `text-combine-upright` over the run's units [i, j) (css-writing-modes-4 §9.1): each
/// sequence to combine becomes one unit of the line 1em long ("The effective size of the
/// composition is assumed to be 1em square"), its first unit carrying the advance and the
/// others joined to it (no break inside: "consecutive typographic character units that are not
/// interrupted by a box boundary"), all marked `COMBINED`.
fn combine_upright(ifc: &mut Ifc, i: usize, j: usize) {
    let st = ifc.texts[ifc.units[i].item as usize].style;
    let tcu = st.text_combine_upright;
    // The neighbour across box boundaries only (§9.1.1: "if the boundary of a
    // potentially-combinable run is due only to one or more inline box boundaries, the UA must
    // inspect any characters that appear immediately before and immediately after the run, and
    // if these characters would, without the intervening box, form a sequence that would (if
    // it were not too long) combine, then the candidate run does not combine").
    let neighbour = |ifc: &Ifc, from: usize, back: bool| -> bool {
        let mut k = from;
        loop {
            if back {
                if k == 0 {
                    return false;
                }
                k -= 1;
            } else {
                k += 1;
                if k >= ifc.units.len() {
                    return false;
                }
            }
            let u = &ifc.units[k];
            match u.kind {
                Kind::Open | Kind::Close => continue,
                Kind::Char => {
                    let t = ifc.texts[u.item as usize].style.text_combine_upright;
                    return t != TextCombineUpright::None && combinable(u.ch, t) && combinable(u.ch, tcu);
                }
                _ => return false,
            }
        }
    };
    let mut k = i;
    while k < j {
        if !combinable(ifc.units[k].ch, tcu) && tcu != TextCombineUpright::All {
            k += 1;
            continue;
        }
        let (a, b) = match tcu {
            // "all consecutive typographic character units within the box and text run";
            // "Any document white space included at the start/end of the combined text is
            // processed as at the start/end of such an inline block": collapsible spaces at
            // the ends are left out.
            TextCombineUpright::All => {
                let mut a = i;
                while a < j && ifc.units[a].has(COLLAPSIBLE) {
                    a += 1;
                }
                let mut b = j;
                while b > a && ifc.units[b - 1].has(COLLAPSIBLE) {
                    b -= 1;
                }
                (a, b)
            }
            // "each maximal sequence of consecutive ASCII digits (U+0030–U+0039) that has as many
            // or fewer digits than the specified integer".
            _ => {
                let mut b = k;
                while b < j && ifc.units[b].ch.is_ascii_digit() {
                    b += 1;
                }
                (k, b)
            }
        };
        k = b.max(k + 1);
        if a >= b {
            continue;
        }
        if let TextCombineUpright::Digits(n) = tcu {
            if b - a > n as usize {
                continue;
            }
        }
        if (a == i && neighbour(ifc, i, true)) || (b == j && neighbour(ifc, j - 1, false)) {
            continue;
        }
        let em = st.font.size;
        for (n, u) in ifc.units[a..b].iter_mut().enumerate() {
            // "ignoring 'letter-spacing' and any forced line breaks": the composition is one
            // glyph, spaced as one.
            u.flags = (u.flags & !(FORCED | TAB | HANGS | WORD_SEP)) | COMBINED;
            if n == 0 {
                u.flags &= !CLUSTER_CONT;
                u.adv = em + st.letter_spacing;
            } else {
                u.flags |= CLUSTER_CONT;
                u.adv = Au::ZERO;
            }
        }
        if tcu == TextCombineUpright::All {
            break;
        }
    }
}

/// Soft wrap opportunities (css-text-3 §5): the shaper's (UAX #14 and dictionaries), then
/// what `white-space`, `word-break`, `line-break` and atomic inlines change.
fn find_breaks(ifc: &mut Ifc, shaper: &dyn TextShaper) {
    let mut chars: Vec<char> = Vec::new();
    let mut map: Vec<u32> = Vec::new();
    for (i, u) in ifc.units.iter().enumerate() {
        if matches!(u.kind, Kind::Char | Kind::Atomic) {
            chars.push(u.ch);
            map.push(i as u32);
        }
    }
    if chars.is_empty() {
        return;
    }
    let mut ops = Vec::new();
    let options = BreakOptions {
        strictness: ifc.root.line_break,
        lexical: ifc.root.word_break != WordBreak::Manual,
    };
    shaper.break_opportunities(&chars, options, &mut ops);
    let mut soft = vec![false; chars.len()];
    for &o in &ops {
        if let Some(s) = soft.get_mut(o as usize) {
            *s = true;
        }
    }
    // `hyphens: auto` (css-text-3 §5.4): each word (letters of one text item) in a known
    // language goes to the host's hyphenation resource.
    let mut hyph = vec![false; chars.len()];
    let mut i = 0;
    while i < chars.len() {
        let u = &ifc.units[map[i] as usize];
        let st = unit_style(ifc, u);
        let auto = u.kind == Kind::Char && st.hyphens == Hyphens::Auto && st.lang.is_some() && is_letter(chars[i]);
        if !auto {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len() && is_letter(chars[j]) && ifc.units[map[j] as usize].kind == Kind::Char && ifc.units[map[j] as usize].item == u.item {
            j += 1;
        }
        ops.clear();
        shaper.hyphenate(&chars[i..j], st.lang.expect("known"), &mut ops);
        for &o in &ops {
            if o > 0 && (o as usize) < j - i {
                hyph[i + o as usize] = true;
            }
        }
        i = j;
    }
    // Flags to add, by unit: set after the walk, which reads the styles.
    let mut add: Vec<(u32, u16)> = Vec::new();
    for i in 1..chars.len() {
        let (a, b) = (chars[i - 1], chars[i]);
        let (ua, ub) = (&ifc.units[map[i - 1] as usize], &ifc.units[map[i] as usize]);
        let (sa, sb) = (unit_style(ifc, ua), unit_style(ifc, ub));
        let mut s = soft[i] || hyph[i];
        // "U+00AD SOFT HYPHEN ... indicates a hyphenation opportunity" (§5.4), and none with
        // `hyphens: none` (the line breaker's break after it is taken away too).
        let shy = a == '\u{AD}' && ua.kind == Kind::Char;
        if shy {
            s = sa.hyphens != Hyphens::None;
        }
        let hyphenates = shy || (hyph[i] && !soft[i]);
        let atomic = ua.kind == Kind::Atomic || ub.kind == Kind::Atomic;
        if atomic {
            // "there is a soft wrap opportunity before and after each replaced element or other
            // atomic inline, even when adjacent to a character that would normally suppress
            // them, including U+00A0 NO-BREAK SPACE. However, with the exception of U+00A0
            // NO-BREAK SPACE, there must be no soft wrap opportunity between atomic inlines and
            // adjacent characters belonging to the Unicode GL, WJ, or ZWJ line breaking classes"
            // (§5.6).
            let other = if ua.kind == Kind::Atomic { b } else { a };
            s = !(is_glue(other) && other != '\u{A0}');
        }
        // word-break (§5.2): "break-all: ... treated as ID (“ideographic characters”) for the
        // purpose of line-breaking"; "keep-all: Breaking is forbidden within “words”"; manual
        // (css-text-4): "lexical breaking must not be performed".
        let letters = is_letter(a) && is_letter(b);
        if letters && sa.word_break == WordBreak::BreakAll && sb.word_break == WordBreak::BreakAll {
            s = true;
        }
        if letters && sa.word_break == WordBreak::KeepAll && sb.word_break == WordBreak::KeepAll {
            s = false;
        }
        if sa.word_break == WordBreak::Manual && sb.word_break == WordBreak::Manual && is_south_east_asian(a) && is_south_east_asian(b) {
            s = false;
        }
        // line-break: anywhere: "There is a soft wrap opportunity around every typographic
        // character unit ... disregarding any prohibition against line breaks".
        if sa.line_break == LineBreak::Anywhere || sb.line_break == LineBreak::Anywhere {
            s = true;
        }
        // break-spaces: "a soft wrap opportunity exists after every space and every tab"
        // (§4.1.1).
        if sa.white_space_collapse == WhiteSpaceCollapse::BreakSpaces && (a == ' ' || a == '\t') {
            s = true;
        }
        // "CSS never allows soft wrap opportunities within typographic character units"
        // (§5.6).
        if ub.has(CLUSTER_CONT) {
            s = false;
        }
        // Which box's 'white-space' governs: "For soft wrap opportunities created by characters
        // that disappear at the line break (e.g. U+0020 SPACE), properties on the box directly
        // containing that character control"; between two characters, "the nearest common
        // ancestor" (§5.6), here both of them.
        let after_space = a == ' ' || a == '\t' || a == '\u{3000}';
        let wraps = if after_space { sa.wraps() } else { sa.wraps() && sb.wraps() };
        if !wraps {
            s = false;
        }
        if s {
            // "For soft wrap opportunities before the first or after the last character of a
            // box, the break occurs immediately before/after the box (at its margin edge)": past
            // the ends of boxes that close here, before those that open.
            let mut p = map[i - 1] as usize + 1;
            while p < map[i] as usize && ifc.units[p].kind == Kind::Close {
                p += 1;
            }
            add.push((p as u32, if hyphenates { SOFT | HYPHEN } else { SOFT }));
        }
        // overflow-wrap (§5.5): "An otherwise unbreakable sequence of characters may be broken
        // at an arbitrary point if there are no otherwise-acceptable break points in the line";
        // anywhere's "are considered when calculating min-content intrinsic sizes".
        let ow = |st: &InlineStyle| {
            if st.word_break == WordBreak::BreakWord {
                OverflowWrap::Anywhere
            } else {
                st.overflow_wrap
            }
        };
        let owb = ow(sb);
        if owb != OverflowWrap::Normal && sb.wraps() && !ub.has(CLUSTER_CONT) {
            let f = if owb == OverflowWrap::Anywhere { EMERGENCY | EMERGENCY_MIN } else { EMERGENCY };
            add.push((map[i], f));
        }
    }
    for (u, f) in add {
        ifc.units[u as usize].flags |= f;
    }
}

fn build<S: StyleSource>(
    tree: &BoxTree<S>,
    container: NodeId,
    items: &[NodeId],
    wm: WritingMode,
    space: Option<ConstraintSpace>,
    hoist: bool,
) -> Ifc {
    let mut b = Builder::new(tree, container, wm, space);
    b.hoist = hoist;
    b.add_items(items);
    apply_overhang(&mut b.ifc);
    if b.ifc.letter.is_some() {
        size_letter(tree, &mut b.ifc, space);
    }
    b.finish()
}

/// The initial letter's font size (css-inline-3 §7.3: "the font size is scaled so that its
/// cap height is ... the distance from the cap-height of the first line to the alphabetic
/// baseline of the Nth line": (N - 1) line heights and the container's cap height; its own
/// `font-size` and `line-height` are not used): every run and box inside it takes that size.
fn size_letter<S: StyleSource>(tree: &BoxTree<S>, ifc: &mut Ifc, space: Option<ConstraintSpace>) {
    let Some(mut l) = ifc.letter else { return };
    if let Some(ai) = l.atomic {
        size_atomic_letter(tree, ifc, &l, ai, space);
        return;
    }
    let Some(close) = (l.open + 1..ifc.units.len()).find(|&k| ifc.units[k].kind == Kind::Close && ifc.units[k].item == l.b) else {
        ifc.letter = None;
        return;
    };
    l.close = close;
    ifc.letter = Some(l);
    let shaper = &tree.shaper.0;
    let cap = |m: &FontMetrics| if m.cap_height > Au::ZERO { m.cap_height } else { m.ascent };
    let root_cap = cap(&shaper.metrics(ifc.root.font));
    let target = ifc.root_vm.line_height.scale_by(l.size - 1.0) + root_cap;
    let own = ifc.boxes[l.b as usize].style.font;
    let own_cap = cap(&shaper.metrics(own));
    if own_cap <= Au::ZERO {
        return;
    }
    let ratio = target.0 as f32 / own_cap.0 as f32;
    let scaled = |f: FontKey| FontKey { size: f.size.scale_by(ratio), ..f };
    let dom = ifc.dom;
    let mut seen_texts: Vec<u32> = Vec::new();
    for k in l.open..=close {
        let u = ifc.units[k];
        match u.kind {
            Kind::Open => {
                let bi = &mut ifc.boxes[u.item as usize];
                bi.style.font = scaled(bi.style.font);
                let m = shaper.metrics(bi.style.font);
                bi.vm = vmetrics(&bi.style, &m, dom);
                bi.content_a = bi.vm.a;
                bi.content_d = bi.vm.d;
            }
            Kind::Char if seen_texts.last() != Some(&u.item) => {
                seen_texts.push(u.item);
                let ti = &mut ifc.texts[u.item as usize];
                ti.style.font = scaled(ti.style.font);
                ti.parent_font = scaled(ti.parent_font);
                let m = shaper.metrics(ti.style.font);
                ti.vm = vmetrics(&ti.style, &m, dom);
                ti.bounds = bounds(&ti.style, ti.vm, ti.parent_font, &**shaper, dom);
            }
            _ => {}
        }
    }
}

/// An atomic initial letter (css-inline-3 §7.5): "For atomic initial letters, sizing follows
/// the usual rules for that type of atomic inline"; with an auto block size, "its block size is
/// determined as for an inline initial letter with border-box alignment, and is definite": its
/// border box from the first line's cap height to the Nth line's baseline. "If the initial
/// letter is an atomic inline, use its over and under content-box edges" as its alignment
/// points (§7.4): its baseline is its under content edge (central: its content box's middle),
/// and `vertical-align` does not apply (§7.5.1).
fn size_atomic_letter<S: StyleSource>(tree: &BoxTree<S>, ifc: &mut Ifc, l: &Letter, ai: u32, space: Option<ConstraintSpace>) {
    let wm = ifc.wm;
    let over_start = over_is_block_start(wm);
    let dom = ifc.dom;
    let shaper = &tree.shaper.0;
    let m = shaper.metrics(ifc.root.font);
    let root_cap = if m.cap_height > Au::ZERO { m.cap_height } else { m.ascent };
    let target = ifc.root_vm.line_height.scale_by(l.size - 1.0) + root_cap;
    let a = &mut ifc.atomics[ai as usize];
    a.valign = VerticalAlign::Baseline;
    let Some(cs) = space else { return };
    let n = a.node;
    let style = tree.style(n);
    if LogicalSizing::from_style(style, wm).block == Size::Auto {
        let space = ConstraintSpace { inline_sizing: InlineSizing::ShrinkToFit, establishes_bfc: true, ..cs };
        let ov = SizeOverride { block: Some(target), ..SizeOverride::NONE };
        let r = layout_overridden(tree, n, &space, &ov);
        let size = r.fragment.size_in(wm);
        a.outer_inline = size.inline + r.margin.inline_start + r.margin.inline_end;
        a.outer_block = size.block + r.margin.block_start + r.margin.block_end;
        a.result = Some(r);
    }
    let Some(r) = a.result.as_ref() else { return };
    let f = &r.fragment;
    let size = f.size_in(wm);
    let (border, padding) = (f.border.convert(f.writing_mode, wm), f.padding.convert(f.writing_mode, wm));
    let content = (size.block - border.block_sum() - padding.block_sum()).non_negative();
    let over_mbp = if over_start {
        r.margin.block_start + border.block_start + padding.block_start
    } else {
        r.margin.block_end + border.block_end + padding.block_end
    };
    a.baseline = over_mbp + if dom == Dominant::Alphabetic && over_start { content } else { content / 2 };
}

// ---------------------------------------------------------------------------------------------
// Bidi (css-writing-modes-4 §2.4, UAX #9)

const NO_FRAG: u32 = u32::MAX;

/// The bidi levels of a context's units and the box fragments bidi reordering makes.
struct BidiInfo {
    /// Each unit's resolved level (UAX #9 I1-I2; units removed by X9 placed beside their
    /// neighbours: an inline box's start with what follows it, everything else with what
    /// precedes it, so a box's own edges never split a run).
    levels: Vec<u8>,
    /// Each unit's original class, for L1 at a line's end.
    classes: Vec<BidiClass>,
    /// Each unit's paragraph level.
    base: Vec<u8>,
    /// Each unit's innermost box fragment (`NO_FRAG`: the root inline box). "When bidi
    /// reordering would split apart an inline box due to intervening content, the inline box
    /// is considered to be broken into multiple box fragments ... if it would be divided by
    /// intervening content on an infinitely long line" (§2.4.5.1): the fragments are found
    /// once, on the paragraph laid out as one line, and a line's pieces of a box never join
    /// two of them.
    frag: Vec<u32>,
    frag_parent: Vec<u32>,
    frag_box: Vec<u32>,
}

/// The bidi control classes `unicode-bidi` puts at the start and the end of an inline box
/// (css-writing-modes-4 §2.2's table: "Bidi control codes injected by 'unicode-bidi' at the
/// start/end of display: inline boxes"); `normal` puts none (BN stands for the box's edge).
fn bidi_codes(ub: UnicodeBidi, rtl: bool, start: bool, out: &mut Vec<BidiClass>) {
    use BidiClass::*;
    let (embed, over, iso) = if rtl { (RLE, RLO, RLI) } else { (LRE, LRO, LRI) };
    match (ub, start) {
        (UnicodeBidi::Normal, _) => out.push(BN),
        (UnicodeBidi::Embed, true) => out.push(embed),
        (UnicodeBidi::Isolate, true) => out.push(iso),
        (UnicodeBidi::BidiOverride, true) => out.push(over),
        (UnicodeBidi::IsolateOverride, true) => out.extend([FSI, over]),
        (UnicodeBidi::Plaintext, true) => out.push(FSI),
        (UnicodeBidi::Embed | UnicodeBidi::BidiOverride, false) => out.push(PDF),
        (UnicodeBidi::Isolate | UnicodeBidi::Plaintext, false) => out.push(PDI),
        (UnicodeBidi::IsolateOverride, false) => out.extend([PDF, PDI]),
    }
}

/// Levels for the context, or `None` when every unit is at the paragraph level of a
/// left-to-right container and no box changes direction (no right-to-left character, no
/// `unicode-bidi`): then nothing is reordered.
fn compute_bidi<S: StyleSource>(tree: &BoxTree<S>, ifc: &Ifc) -> Option<Box<BidiInfo>> {
    use BidiClass::*;
    let shaper = &tree.shaper.0;
    let container_rtl = ifc.wm.direction == Direction::Rtl;
    let cub = ifc.root.unicode_bidi;
    let n = ifc.units.len();
    // The classes of the characters, once.
    let mut char_class: Vec<BidiClass> = Vec::with_capacity(n);
    let mut needed = container_rtl
        || matches!(cub, UnicodeBidi::BidiOverride | UnicodeBidi::IsolateOverride | UnicodeBidi::Plaintext)
        || ifc.boxes.iter().any(|b| b.style.unicode_bidi != UnicodeBidi::Normal || b.flip);
    for u in &ifc.units {
        let c = match u.kind {
            // "For bidi reordering, the composition is treated the same as a typographic
            // character unit with text-orientation: upright" (css-writing-modes-4 §9.1.2), and
            // upright "for the purposes of bidi reordering, causes all characters to be treated
            // as strong LTR" (§5.1).
            Kind::Char if u.has(COMBINED) || (ifc.vertical && ifc.texts[u.item as usize].style.text_orientation == TextOrientation::Upright) => L,
            Kind::Char => shaper.bidi_class(u.ch),
            Kind::Atomic => {
                // "replaced elements with display: inline are treated as neutral characters,
                // unless their 'unicode-bidi' property is either embed or bidi-override, in
                // which case they are treated as strong characters in the 'direction'
                // specified for the element. ... All other atomic inline-level boxes are
                // treated as neutral characters always" (§2.4.3).
                let node = ifc.atomics[u.item as usize].node;
                let st = tree.style(node);
                let strong = matches!(st.inline_style().unicode_bidi, UnicodeBidi::Embed | UnicodeBidi::BidiOverride);
                if strong && matches!(tree.kind(node), NodeKind::Replaced(_)) {
                    if st.writing_mode().direction == Direction::Rtl { R } else { L }
                } else {
                    ON
                }
            }
            _ => BN,
        };
        needed |= matches!(c, R | AL | AN | RLE | RLO | RLI | FSI | LRE | LRO | LRI);
        char_class.push(c);
    }
    if !needed {
        return None;
    }
    let mut info = BidiInfo {
        levels: vec![0; n],
        classes: vec![BN; n],
        base: vec![0; n],
        frag: vec![NO_FRAG; n],
        frag_parent: Vec::new(),
        frag_box: Vec::new(),
    };
    // Each unit's innermost box, and which units are a box's start.
    let mut inner: Vec<u32> = Vec::with_capacity(n);
    let mut open: Vec<u32> = Vec::new();
    for u in &ifc.units {
        match u.kind {
            Kind::Open => {
                open.push(u.item);
                inner.push(u.item);
            }
            Kind::Close => {
                open.pop();
                inner.push(u.item);
            }
            _ => inner.push(open.last().copied().unwrap_or(ROOT)),
        }
    }
    let mut entries: Vec<BidiClass> = Vec::new();
    let mut brackets: Vec<Option<bidi::Bracket>> = Vec::new();
    let mut owner: Vec<u32> = Vec::new();
    let mut levels: Vec<u8> = Vec::new();
    let mut codes: Vec<BidiClass> = Vec::new();
    let mut stack: Vec<u32> = Vec::new();
    let mut order: Vec<usize> = Vec::new();
    let mut ps = 0;
    while ps < n {
        // "every sequence of inline-level boxes uninterrupted by any block boundary or bidi
        // type B forced paragraph break ... forms the paragraph unit" (§2.4).
        let mut pe = ps;
        while pe < n {
            pe += 1;
            if char_class[pe - 1] == B {
                break;
            }
        }
        entries.clear();
        brackets.clear();
        owner.clear();
        // "The LRO/RLO+PDF pairs are also applied to the root inline box of a block container
        // if these values of 'unicode-bidi' were specified on the block container."
        if matches!(cub, UnicodeBidi::BidiOverride | UnicodeBidi::IsolateOverride) {
            entries.push(if container_rtl { RLO } else { LRO });
            brackets.push(None);
            owner.push(u32::MAX);
        }
        // "any embedding levels, isolates, or overrides started by the box are closed at the
        // paragraph break and reopened on the other side of it" (§2.4.4).
        stack.clear();
        {
            let mut b = inner.get(ps).copied().unwrap_or(ROOT);
            if ps < n && ifc.units[ps].kind == Kind::Open {
                b = ifc.boxes[b as usize].parent;
            }
            while b != ROOT {
                stack.push(b);
                b = ifc.boxes[b as usize].parent;
            }
        }
        for &b in stack.iter().rev() {
            let bi = &ifc.boxes[b as usize];
            codes.clear();
            bidi_codes(bi.style.unicode_bidi, bi.rtl, true, &mut codes);
            for &c in &codes {
                entries.push(c);
                brackets.push(None);
                owner.push(u32::MAX);
            }
        }
        for k in ps..pe {
            let u = &ifc.units[k];
            match u.kind {
                Kind::Open | Kind::Close => {
                    let bi = &ifc.boxes[u.item as usize];
                    codes.clear();
                    bidi_codes(bi.style.unicode_bidi, bi.rtl, u.kind == Kind::Open, &mut codes);
                    for &c in &codes {
                        entries.push(c);
                        brackets.push(None);
                        owner.push(k as u32);
                    }
                }
                _ => {
                    entries.push(char_class[k]);
                    brackets.push(if u.kind == Kind::Char { shaper.bidi_bracket(u.ch) } else { None });
                    owner.push(k as u32);
                }
            }
        }
        // "the paragraph embedding level must be set ... according to the 'direction' property
        // of the paragraph's containing block"; "when the computed 'unicode-bidi' of the
        // paragraph's containing block is plaintext, the Unicode heuristics in P2 and P3 are
        // used" (§2.4.1).
        let para = if cub == UnicodeBidi::Plaintext { bidi::paragraph_level(&entries) } else { container_rtl as u8 };
        bidi::resolve_levels(&entries, &brackets, para, &mut levels);
        // Back to units: a unit's level is that of its entry the algorithm keeps (an
        // isolate's initiator or PDI), and its class that entry's.
        const UNSET: u8 = u8::MAX;
        for k in ps..pe {
            info.levels[k] = UNSET;
            info.base[k] = para;
        }
        for (j, &o) in owner.iter().enumerate() {
            if o == u32::MAX {
                continue;
            }
            let k = o as usize;
            if !bidi::removed_by_x9(entries[j]) {
                info.levels[k] = levels[j];
                info.classes[k] = entries[j];
            }
        }
        // Removed units: a box's start goes with what follows it, the rest with what precedes
        // them, so they stay beside their own box's content after reordering.
        let mut next = para;
        for k in (ps..pe).rev() {
            if info.levels[k] != UNSET {
                next = info.levels[k];
            } else if ifc.units[k].kind == Kind::Open {
                info.levels[k] = next;
            }
        }
        let mut prev = para;
        for k in ps..pe {
            if info.levels[k] == UNSET {
                info.levels[k] = prev;
            }
            prev = info.levels[k];
        }
        // The fragments on an infinitely long line (L1 and L2 over the paragraph).
        levels.clear();
        levels.extend_from_slice(&info.levels[ps..pe]);
        bidi::reset_line_end(&info.classes[ps..pe], &mut levels, para);
        bidi::reorder(&levels, &mut order);
        let mut fstack: Vec<(u32, u32)> = Vec::new();
        let mut path: Vec<u32> = Vec::new();
        let (frag_box, frag_parent) = (&mut info.frag_box, &mut info.frag_parent);
        for &v in &order {
            let k = ps + v;
            sync_chain(
                inner[k],
                |b| ifc.boxes[b as usize].depth as usize,
                |b| ifc.boxes[b as usize].parent,
                &mut fstack,
                &mut path,
                |_| {},
                |b, parent| {
                    frag_box.push(b);
                    frag_parent.push(parent.unwrap_or(NO_FRAG));
                    (frag_box.len() - 1) as u32
                },
            );
            info.frag[k] = fstack.last().map_or(NO_FRAG, |e| e.1);
        }
        ps = pe;
    }
    Some(Box::new(info))
}

/// Make `stack` hold the chain of `node` and its ancestors, outermost first (`ROOT`: none),
/// as (node, id): pop what is not on the chain (`pop`), push what is missing (`push(node,
/// parent's id)` gives its id). `depth` of a node is its chain's length. Linear in what
/// changes.
fn sync_chain(
    node: u32,
    depth: impl Fn(u32) -> usize,
    parent: impl Fn(u32) -> u32,
    stack: &mut Vec<(u32, u32)>,
    path: &mut Vec<u32>,
    mut pop: impl FnMut((u32, u32)),
    mut push: impl FnMut(u32, Option<u32>) -> u32,
) {
    path.clear();
    let d = |x: u32| if x == ROOT { 0 } else { depth(x) };
    let mut x = node;
    while d(x) > stack.len() {
        path.push(x);
        x = parent(x);
    }
    while stack.len() > d(x) {
        pop(stack.pop().unwrap());
    }
    while x != ROOT && stack.last().is_some_and(|e| e.0 != x) {
        pop(stack.pop().unwrap());
        path.push(x);
        x = parent(x);
    }
    for &y in path.iter().rev() {
        let id = push(y, stack.last().map(|e| e.1));
        stack.push((y, id));
    }
}

// ---------------------------------------------------------------------------------------------
// Intrinsic sizes

/// "Percentages must be treated as 0 for the purpose of calculating intrinsic size
/// contributions" (css-text-3 §8.1).
fn indent_for_lines(st: &InlineStyle, base: Option<Au>) -> Au {
    st.text_indent.length.resolve_or_zero(base)
}

/// Whether text-indent applies to a line: "only lines that are the first formatted line";
/// "each-line: ... each line after a forced line break"; "hanging: Inverts which lines are
/// affected" (css-text-3 §8.1).
fn indent_applies(st: &InlineStyle, first: bool, after_forced: bool) -> bool {
    let base = first || (st.text_indent.each_line && after_forced);
    base != st.text_indent.hanging
}

/// The advance of a preserved tab at `x` from the block container's start content edge:
/// "lines up the start edge of the next glyph with the next tab stop. If this distance is
/// less than 0.5ch, then the subsequent tab stop is used instead" (css-text-3 §4.1.2).
fn tab_advance(ifc: &Ifc, st: &InlineStyle, x: Au) -> Au {
    let stop = match st.tab_size {
        TabSize::Spaces(n) => ifc.space_adv.scale_by(n),
        TabSize::Length(l) => l,
    };
    // "If the tab size is zero, preserved tabs are not rendered."
    if stop <= Au::ZERO {
        return Au::ZERO;
    }
    let (x, t) = (x.0 as i64, stop.0 as i64);
    let mut next = (x.div_euclid(t) + 1) * t;
    if next - x < (ifc.zero_adv.0 / 2) as i64 {
        next += t;
    }
    Au((next - x) as i32)
}

/// The min-content and max-content sizes of the inline content `items` of `container`
/// (css-sizing-3 §4.1, §5.2): max-content puts each forced line on one line; min-content
/// breaks at every soft wrap opportunity (and `overflow-wrap: anywhere`'s), so Thai is as wide
/// as its widest dictionary word, never a single letter. Floats among them count as on a line
/// of their own (min) and beside the text (max). Linear.
pub(crate) fn intrinsic_sizes<S: StyleSource>(tree: &BoxTree<S>, container: NodeId, items: &[NodeId]) -> IntrinsicSizes {
    intrinsic_sizes_with(tree, container, items, false)
}

/// `intrinsic_sizes`, with the floats and positioned boxes left out when `hoist`.
fn intrinsic_sizes_with<S: StyleSource>(tree: &BoxTree<S>, container: NodeId, items: &[NodeId], hoist: bool) -> IntrinsicSizes {
    let wm = tree.style(container).writing_mode();
    let ifc = build(tree, container, items, wm, None, hoist);
    let root = ifc.root;
    let indent = indent_for_lines(&root, None);
    let mut max = Au::ZERO;
    let mut min = Au::ZERO;
    // The current forced line: its width with and without hanging white space at its end.
    let mut first = true;
    let mut line_start = true;
    let mut x = Au::ZERO;
    let mut x_content = Au::ZERO;
    let mut seen = false;
    // The current unbreakable piece.
    let mut seg = Au::ZERO;
    let mut seg_content = Au::ZERO;
    // The floats of the current line (CSS 2.2 §9.5.1): in max-content they sit beside it, left
    // and right adding up, until one clears a side that holds floats (§9.5.2: "the top border
    // edge of the box be below the bottom outer edge of any ... floats ... resulting from
    // elements earlier in the source document"); that one starts a row below the line, the
    // other side's floats still beside it. The line is as wide as its content and the floats
    // of its first row; each row below is as wide as its own floats.
    let mut floats = LineFloats::default();
    // An initial letter (css-inline-3 §7) stands at the start of the lines beside it: its
    // margin box is added to each of them, to every unbreakable piece on them (for
    // min-content: no piece may overlap it), past its descent (one line more than it spans).
    let (letter_range, letter_w, letter_lines) = match ifc.letter {
        Some(l) => {
            // Twice the first line's indent before it (`place_letter`).
            let ind = if indent_applies(&root, first, true) { indent } else { Au::ZERO };
            let w = ifc.units[l.open..=l.close].iter().fold(ind * 2, |a, u| a + u.adv);
            (l.open..l.close + 1, w, l.size.ceil().max(l.sink as f32) as u32 + 1)
        }
        None => (0..0, Au::ZERO, 0),
    };
    let mut line_no = 0u32;
    // A forced break was met: its line ends before the next unit that is not a box's end (the
    // ends right after a break are on its line, `find_line_end`).
    let mut forced = false;
    macro_rules! end_forced_line {
        () => {
            let beside = floats.beside_line(&mut max);
            max = max.max(x_content + beside);
            min = min.max(seg_content);
            first = false;
            line_start = true;
            line_no += 1;
            forced = false;
        };
    }
    for (i, u) in ifc.units.iter().enumerate() {
        if letter_range.contains(&i) {
            continue;
        }
        if forced && u.kind != Kind::Close {
            end_forced_line!();
        }
        let beside_letter = if line_no < letter_lines { letter_w } else { Au::ZERO };
        if line_start {
            let ind = if indent_applies(&root, first, true) { indent } else { Au::ZERO };
            x = if beside_letter > Au::ZERO { beside_letter } else { ind };
            x_content = x;
            seg = x;
            seg_content = x;
            seen = false;
            line_start = false;
            floats = LineFloats::default();
        }
        if i > 0 && (u.has(SOFT) || u.has(EMERGENCY_MIN)) && seen {
            let hy = if u.has(SOFT) { hyphen_before(&ifc, i) } else { Au::ZERO };
            min = min.max(seg_content + hy);
            seg = beside_letter;
            seg_content = beside_letter;
        }
        let st = *unit_style(&ifc, u);
        let (adv, min_adv, hang) = match u.kind {
            Kind::Char if u.has(COLLAPSIBLE) => (if seen { u.adv } else { Au::ZERO }, if seen { u.adv } else { Au::ZERO }, true),
            Kind::Char if u.has(TAB) => {
                let t = tab_advance(&ifc, &st, x);
                (t, t, u.has(HANGS))
            }
            // Hanging punctuation takes no room (css-text-3 §8.2).
            Kind::Char => (u.adv, u.adv, u.has(HANGS) || hangs_end(&ifc, i, false) || (!seen && first && hangs_first(&ifc, i))),
            Kind::Atomic => {
                let a = &ifc.atomics[u.item as usize];
                (a.intrinsic.max_content, a.intrinsic.min_content, false)
            }
            Kind::Float => {
                let n = NodeId(u.item);
                let c = intrinsic_contribution(tree, n, wm);
                min = min.max(c.min_content);
                let fs = tree.style(n);
                floats.add(float_side(fs.float(), wm), clear_sides(fs.clear(), wm), c.max_content, &mut max);
                (Au::ZERO, Au::ZERO, false)
            }
            Kind::Open | Kind::Close => (u.adv, u.adv, false),
            Kind::OutOfFlow => (Au::ZERO, Au::ZERO, true),
            Kind::Block => {
                // A line of its own between the lines before and after it.
                if seen {
                    min = min.max(seg_content);
                }
                let beside = floats.beside_line(&mut max);
                max = max.max(if seen { x_content } else { Au::ZERO } + beside);
                let c = intrinsic_contribution(tree, NodeId(u.item), wm);
                max = max.max(c.max_content);
                min = min.max(c.min_content);
                first = false;
                line_start = true;
                line_no += 1;
                continue;
            }
        };
        x += adv;
        seg += min_adv;
        if !hang {
            x_content = x;
            seg_content = seg;
        }
        if !(u.kind == Kind::Char && u.has(COLLAPSIBLE)) && u.kind != Kind::OutOfFlow && u.kind != Kind::Float {
            seen = true;
        }
        if u.has(FORCED) {
            forced = true;
        }
    }
    if forced {
        let beside = floats.beside_line(&mut max);
        max = max.max(x_content + beside);
        min = min.max(seg_content);
        line_start = true;
    }
    if !line_start {
        let beside = floats.beside_line(&mut max);
        max = max.max(x_content + beside);
        min = min.max(seg_content);
    }
    IntrinsicSizes::new(min.min(max).max(min), max.max(min))
}

/// The floats of one line in its max-content (`intrinsic_sizes`): the widths on each side of
/// the current row, and those of the first row once a float has cleared it.
#[derive(Default)]
struct LineFloats {
    left: Au,
    right: Au,
    first_row: Option<Au>,
}

impl LineFloats {
    fn add(&mut self, side: Option<FloatSide>, (cl, cr): (bool, bool), width: Au, max: &mut Au) {
        if (cl && self.left > Au::ZERO) || (cr && self.right > Au::ZERO) {
            match self.first_row {
                None => self.first_row = Some(self.left + self.right),
                Some(_) => *max = (*max).max(self.left + self.right),
            }
            if cl {
                self.left = Au::ZERO;
            }
            if cr {
                self.right = Au::ZERO;
            }
        }
        match side {
            Some(FloatSide::Right) => self.right += width,
            _ => self.left += width,
        }
    }

    /// The floats beside the line's content; the rows below go into `max`.
    fn beside_line(&self, max: &mut Au) -> Au {
        match self.first_row {
            None => self.left + self.right,
            Some(first) => {
                *max = (*max).max(self.left + self.right);
                first
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lines

/// Where the container sits in its block formatting context (block.rs gives it).
pub(crate) struct InlineEnv<'a> {
    pub ctx: &'a mut FloatContext,
    /// The line-left edge of the container's content box in the BFC.
    pub content_ll: Au,
    /// The block-start edge of the container's content box in the BFC.
    pub content_top: Au,
}

/// What laying out the lines gives block flow.
pub(crate) struct LinesResult {
    /// Fragments for the container's content box, with the node to hand out-of-flow boxes up
    /// from (atomic inlines that are direct children).
    pub children: Vec<(Option<NodeId>, ChildFragment)>,
    /// The block offset after the last line (from the container's content box).
    pub end: Au,
    pub first_baseline: Option<Au>,
    pub last_baseline: Option<Au>,
    /// Static positions of positioned boxes in the content (§10.3.7, §10.6.4).
    pub out_of_flow: Vec<(NodeId, LogicalVec)>,
    /// Atomic inlines nested in inline boxes whose layout handed positioned boxes up.
    pub deep: Vec<(LogicalRect, NodeId, bool)>,
    /// Line boxes made (phantom ones not counted).
    pub lines: u32,
}

/// One line, measured.
struct LineMeasure {
    /// Per unit of the line: inline position from the line's start content edge, advance,
    /// and (subtree, baseline offset up from that subtree's baseline).
    x: Vec<Au>,
    adv: Vec<Au>,
    vert: Vec<(u32, Au)>,
    /// Each aligned subtree's baseline from the line's over edge.
    subtree_baseline: Vec<Au>,
    height: Au,
    /// The root inline box's baseline from the over edge.
    baseline: Au,
    /// Inline offset of the content from the line box's start edge (text-align).
    align: Au,
    phantom: bool,
    /// Each inline box on the line: (subtree, baseline offset).
    box_vert: HashMap<u32, (u32, Au)>,
    /// The unit the line's hyphen is drawn after (a hyphenated line).
    hyphen: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SubKind {
    Root,
    Top,
    Bottom,
}

/// A line's units from its start edge in visual order (UAX #9 L1 and L2, css-writing-modes-4
/// §2.4.2: "The final order of characters within each bidi paragraph is the same as if the
/// bidi control codes had been added ..., markup had been stripped, and the resulting
/// character sequence had been passed to an implementation of the Unicode bidirectional
/// algorithm for plain text that produced the same line-breaks"), without what draws nothing
/// (spaces trimmed at its ends, forced breaks, floats). `None`: the logical order, and no box
/// on it has its edges swapped.
fn line_order(ifc: &Ifc, s: usize, e: usize, adv: &[Au], hyphen: Option<usize>) -> Option<Vec<usize>> {
    let b = ifc.bidi.as_ref()?;
    let mut levels: Vec<u8> = b.levels[s..e].to_vec();
    bidi::reset_line_end(&b.classes[s..e], &mut levels, b.base[e - 1]);
    // The hyphen of a hyphenated line ends the word it hyphenates, in that word's direction:
    // the soft hyphen it follows is not white space at the line's end (L1).
    if let Some(h) = hyphen {
        levels[h - s] = b.levels[h];
        if let Some(k) = (s..h).rev().find(|&k| ifc.units[k].kind == Kind::Char) {
            if ifc.units[h].ch == '\u{AD}' {
                levels[h - s] = levels[k - s];
            }
        }
    }
    let mut order = Vec::with_capacity(e - s);
    bidi::reorder(&levels, &mut order);
    // The visual order is left to right; lines are laid out from their start edge.
    if ifc.wm.direction == Direction::Rtl {
        order.reverse();
    }
    let mut out: Vec<usize> = Vec::with_capacity(order.len());
    for v in order {
        let u = &ifc.units[s + v];
        let drawn = match u.kind {
            Kind::Char => !u.has(FORCED) && !(u.has(COLLAPSIBLE) && adv[v] == Au::ZERO),
            Kind::Float | Kind::Block => false,
            _ => true,
        };
        if drawn {
            out.push(s + v);
        }
    }
    let flips = ifc.units[s..e].iter().any(|u| matches!(u.kind, Kind::Open | Kind::Close) && ifc.boxes[u.item as usize].flip);
    if !flips && out.windows(2).all(|w| w[0] < w[1]) {
        return None;
    }
    Some(out)
}

/// The line's over edge is its block-start edge, except in vertical-lr (css-writing-modes-4
/// §6.4: "line-over is on right" while the block flows left to right).
fn over_is_block_start(wm: WritingMode) -> bool {
    wm.block_flow != BlockFlow::VerticalLr
}

struct LineCtx<'a, S: StyleSource> {
    tree: &'a BoxTree<S>,
    /// Each line's units (and whether it is phantom), when asked for (`line_ranges`).
    ranges: Option<Vec<(usize, usize, bool)>>,
    /// The line being laid out is the first formatted line (`hanging-punctuation: first`).
    first_line: bool,
    /// The block container whose content this is.
    container: NodeId,
    ifc: Ifc,
    space: ConstraintSpace,
    /// The container's content inline size.
    cw: Au,
    ltr: bool,
    /// Inline boxes open at the start of the current line (outermost first).
    open: Vec<u32>,
    out: LinesResult,
    /// Floats placed so far in this line attempt (undone when the line is laid out again).
    placed_now: Vec<usize>,
    /// Positioned inline boxes met so far and what they hold.
    cbs: HashMap<u32, CbAcc>,
    /// The floats placed so far (offsets from the content box): anchors of the positioned
    /// boxes of a positioned inline box they are in (anchor.rs).
    floats: Vec<ChildFragment>,
}

/// A positioned inline box as a containing block, gathered over its lines.
#[derive(Default)]
struct CbAcc {
    /// The start corner of its first fragment's content box, and the end-most end edges.
    first: Option<LogicalVec>,
    end: LogicalVec,
    /// Absolutely positioned boxes inside it and their static positions (the container's
    /// content box), and atomic inlines inside it whose own layout handed some up.
    pending: Vec<(NodeId, LogicalVec)>,
    deep: Vec<(LogicalRect, NodeId)>,
    /// Its fragments, offsets from the content box (with its relative offset): the anchors
    /// of its positioned boxes are inside them.
    frags: Vec<ChildFragment>,
}

impl<S: StyleSource> LineCtx<'_, S> {
    fn float_request(&self, n: NodeId, env: &InlineEnv) -> (FloatRequest, LayoutResult) {
        let wm = self.space.writing_mode;
        let space = ConstraintSpace { inline_sizing: InlineSizing::ShrinkToFit, establishes_bfc: true, ..self.space };
        let r = layout_block_level(self.tree, n, &space);
        let size = r.fragment.size_in(wm);
        let side = float_side(self.tree.style(n).float(), wm).unwrap();
        let req = FloatRequest {
            side,
            inline_size: size.inline + r.margin.inline_start + r.margin.inline_end,
            block_size: size.block + r.margin.block_start + r.margin.block_end,
            cb_line_left: env.content_ll,
            cb_inline: self.cw,
            clear: clear_sides(self.tree.style(n).clear(), wm),
        };
        (req, r)
    }

    /// Place the float of unit `i` with its outer top at or below `floor` (BFC block
    /// position, the line's top): "The outer top of an element's floating box may not be
    /// higher than the top of any line-box containing a box generated by an element earlier in
    /// the source document" (CSS 2.2 §9.5.1 rule 6).
    fn place_float(&mut self, i: usize, floor: Au, env: &mut InlineEnv) {
        let n = NodeId(self.ifc.units[i].item);
        let (req, r) = self.float_request(n, env);
        let p = env.ctx.place(&req, floor);
        let (inline, block) = float_offset(p, env.content_top, &req, self.ltr, r.margin.inline_start, r.margin.block_start);
        let rel = relative_offset(self.tree.style(n), self.space.writing_mode, self.cw, self.space.percentage_block);
        let cf = ChildFragment {
            offset: LogicalVec::new(inline + rel.inline, block + rel.block),
            fragment: r.fragment,
            margin: r.margin,
            in_flow: false,
        };
        self.floats.push(cf.clone());
        self.out.children.push((Some(n), cf));
        self.ifc.units[i].flags |= PLACED;
        self.placed_now.push(i);
    }

    /// Place the initial letter `l` (units `pos..=l.close`, with any inline boxes open before
    /// it) for lines starting at block offset `y`, and return where the first line starts.
    ///
    /// Block axis (css-inline-3 §7.5.1): its cap height spans from the first line's cap height
    /// to the baseline of line `size` (line heights: the container's); with `sink` less than
    /// `size` the lines move down until line `sink`'s baseline is the letter's ("the text moves
    /// down by (size - sink) lines"), with more the letter moves down to line `sink`. On a
    /// central baseline (vertical text) it is centred across its lines. Its block-start margin
    /// moves it down, its block-end margin extends what it excludes. It starts below earlier
    /// initial letters (§7.6), moving the first line down with it.
    ///
    /// Inline axis (§7.5.2): at the line's start, after `indent`, beside any float there, as a
    /// float would be: the lines it spans are shortened by its margin box.
    fn place_letter(&mut self, l: Letter, pos: usize, y: Au, indent: Au, env: &mut InlineEnv) -> Au {
        let wm = self.space.writing_mode;
        let over_start = over_is_block_start(wm);
        let rv = self.ifc.root_vm;
        let lh = rv.line_height;
        let e = l.close + 1;
        let width: Au = self.ifc.units[pos..e].iter().fold(Au::ZERO, |a, u| a + u.adv);
        let m = self.measure(pos, e, Au::ZERO, width, Au::ZERO, true, true);
        let (size, sink) = (l.size, l.sink as f32);
        let central = self.ifc.dom != Dominant::Alphabetic || !over_start;
        // The letter's baseline (dominant) below the first line's block-start edge.
        let first_baseline = if over_start { rv.a2 } else { rv.d2 };
        let letter_baseline = first_baseline
            + if central {
                lh.scale_by((size - 1.0) / 2.0) + lh.scale_by((sink - size).max(0.0))
            } else {
                lh.scale_by((size - 1.0).max(sink - 1.0))
            };
        let shift = lh.scale_by((size - sink).max(0.0));
        // The letter box around its baseline, block-start side first.
        let (start_ext, end_ext, m_start, m_end) = match l.atomic {
            Some(ai) => {
                // Its margin box, over its baseline and under it.
                let a = &self.ifc.atomics[ai as usize];
                let mg = a.result.as_ref().map_or(LogicalSides::all(Au::ZERO), |r| r.margin);
                let (m_over, m_under) = if over_start { (mg.block_start, mg.block_end) } else { (mg.block_end, mg.block_start) };
                let over = a.baseline - m_over;
                let under = a.outer_block - a.baseline - m_under;
                let (s, e) = if over_start { (over, under) } else { (under, over) };
                (s, e, mg.block_start, mg.block_end)
            }
            None => {
                let bi = &self.ifc.boxes[l.b as usize];
                let over_bp = bi.border.block_start + bi.padding.block_start;
                let under_bp = bi.border.block_end + bi.padding.block_end;
                let (s, e) = if over_start {
                    (bi.content_a + over_bp, bi.content_d + under_bp)
                } else {
                    (bi.content_d + under_bp, bi.content_a + over_bp)
                };
                (s, e, bi.margin.block_start, bi.margin.block_end)
            }
        };
        let excl_h = (start_ext + end_ext + m_start + m_end).non_negative();
        let mut top = y;
        let mut floor = env.content_top + top + letter_baseline - start_ext;
        if let Some(lb) = env.ctx.letters_bottom().filter(|&lb| lb > floor) {
            top += lb - floor;
            floor = lb;
        }
        let side = if self.ltr { FloatSide::Left } else { FloatSide::Right };
        // "text-indent ... cause[s] a shift in the start of the line's contents including the
        // initial letter itself" (css-inline-3 §7.8.2); browsers (WPT css-inline
        // initial-letter-indentation) put the letter twice the indent in and the lines beside it
        // right after it: the exclusion holds both.
        let req = FloatRequest {
            side,
            inline_size: indent * 2 + width,
            block_size: excl_h,
            cb_line_left: env.content_ll,
            cb_inline: self.cw,
            clear: (false, false),
        };
        let p = env.ctx.place_letter(&req, floor);
        let margin_box_start = if self.ltr {
            p.line_left - env.content_ll
        } else {
            env.content_ll + self.cw - (p.line_left + req.inline_size)
        };
        let base_from_start = if over_start { m.baseline } else { m.height - m.baseline };
        let line_top = p.block - env.content_top + m_start + start_ext - base_from_start;
        self.emit(pos, e, &m, line_top, margin_box_start + indent * 2);
        top + shift
    }

    /// The line's available space at BFC block range [y, y + h): (inline offset of its start
    /// edge from the content box's start edge, its inline size, floats reach in).
    fn opportunity(&self, env: &InlineEnv, y: Au, h: Au) -> (Au, Au, bool) {
        let (lo, hi, intrudes) = env.ctx.opportunity(y, y + h, env.content_ll, self.cw);
        let start = if self.ltr { lo - env.content_ll } else { env.content_ll + self.cw - hi };
        (start, (hi - lo).non_negative(), intrudes)
    }

    /// The width from `pos` to its first soft wrap opportunity (or forced break): the least
    /// that must fit on a line starting there.
    fn first_piece(&self, pos: usize) -> Au {
        let mut w = Au::ZERO;
        let mut content = Au::ZERO;
        let mut seen = false;
        for (k, u) in self.ifc.units[pos..].iter().enumerate() {
            if (k > 0 && seen && (u.has(SOFT) || u.has(EMERGENCY))) || u.kind == Kind::Block {
                if u.has(SOFT) {
                    content += hyphen_before(&self.ifc, pos + k);
                }
                break;
            }
            let collapsible = u.kind == Kind::Char && u.has(COLLAPSIBLE);
            if collapsible && !seen {
                continue;
            }
            w += u.adv;
            if !(collapsible || u.has(HANGS)) {
                content = w;
            }
            if !collapsible && !matches!(u.kind, Kind::Float | Kind::OutOfFlow) {
                seen = true;
            }
            if u.has(FORCED) {
                break;
            }
        }
        content
    }

    /// Find where the line starting at `pos` ends: (end, ended by a forced break, it has
    /// content). Floats met that fit beside the line are placed at its top (`y`), the others
    /// are returned to be placed below it.
    fn scan(&mut self, pos: usize, y: Au, h: Au, indent: Au, env: &mut InlineEnv, deferred: &mut Vec<usize>) -> (usize, bool, bool) {
        let n = self.ifc.units.len();
        let (mut line_off, mut width, _) = self.opportunity(env, y, h);
        let mut avail = width - indent;
        let mut x = Au::ZERO;
        let mut x_content = Au::ZERO;
        let mut seen = false;
        let mut last_break: Option<usize> = None;
        let mut overflowing = false;
        let mut i = pos;
        while i < n {
            let u = self.ifc.units[i];
            // The anonymous block box of these lines ends before a block-level box.
            if u.kind == Kind::Block {
                return (i, true, seen);
            }
            if i > pos && seen && u.has(SOFT) {
                if overflowing {
                    return (i, false, true);
                }
                // A hyphenated break is one only where the hyphen fits too.
                if x_content + hyphen_before(&self.ifc, i) <= avail || last_break.is_none() {
                    last_break = Some(i);
                }
            }
            if i > pos && seen && overflowing && u.has(EMERGENCY) {
                return (i, false, true);
            }
            let collapsible = u.kind == Kind::Char && u.has(COLLAPSIBLE);
            let adv = match u.kind {
                // "A sequence of collapsible spaces at the beginning of a line is removed"
                // (§4.1.2).
                Kind::Char if collapsible && !seen => Au::ZERO,
                Kind::Char if u.has(TAB) => {
                    let st = self.ifc.texts[u.item as usize].style;
                    tab_advance(&self.ifc, &st, line_off + indent + x)
                }
                Kind::Float => {
                    if !u.has(PLACED) {
                        let (req, _) = self.float_request(NodeId(u.item), env);
                        // Chrome's rule, and §9.5's "Any content in the current line before a
                        // floated box is reflowed in the same line on the other side of the
                        // float": a float that fits beside what the line holds goes at its top.
                        if req.inline_size <= avail - x_content || !seen {
                            self.place_float(i, y, env);
                            let (o, w, _) = self.opportunity(env, y, h);
                            line_off = o;
                            width = w;
                            avail = width - indent;
                        } else if !deferred.contains(&i) {
                            deferred.push(i);
                        }
                    }
                    Au::ZERO
                }
                _ => u.adv,
            };
            let hang = collapsible
                || u.has(HANGS)
                || matches!(u.kind, Kind::Float | Kind::OutOfFlow)
                || (!seen && self.first_line && hangs_first(&self.ifc, i))
                || hangs_end(&self.ifc, i, true);
            let nx = x + adv;
            if !hang && nx > avail && seen {
                // "the UA must minimize the amount of content overflowing a line by wrapping the
                // line at a soft wrap opportunity, if one exists" (§5).
                if let Some(b) = last_break {
                    return (b, false, true);
                }
                if u.has(EMERGENCY) {
                    return (i, false, true);
                }
                overflowing = true;
            }
            x = nx;
            if !hang {
                x_content = x;
            }
            let content = match u.kind {
                Kind::Char => !collapsible,
                Kind::Atomic => true,
                Kind::Open | Kind::Close => u.adv != Au::ZERO,
                _ => false,
            };
            seen |= content;
            if u.has(FORCED) {
                // The boxes that end right after the break end on this line, as in browsers:
                // `<span>a<br></span>b` and a `<br>` that is an inline box (a browser's) leave no
                // empty fragment at the start of the next line.
                let mut e = i + 1;
                while e < n && self.ifc.units[e].kind == Kind::Close {
                    e += 1;
                }
                return (e, true, true);
            }
            i += 1;
        }
        (n, false, seen)
    }

    /// Measure the line [s, e): positions, trimming, alignment and the heights (CSS 2.2
    /// §10.8.1).
    #[allow(clippy::too_many_arguments)]
    fn measure(&self, s: usize, e: usize, line_off: Au, avail: Au, indent: Au, last: bool, has_content: bool) -> LineMeasure {
        let units = &self.ifc.units[s..e];
        let len = units.len();
        let mut adv: Vec<Au> = units.iter().map(|u| u.adv).collect();
        // Trimming (§4.1.2): collapsible spaces at the start of the line removed...
        let mut first_content = len;
        for (k, u) in units.iter().enumerate() {
            let collapsible = u.kind == Kind::Char && u.has(COLLAPSIBLE);
            if collapsible {
                adv[k] = Au::ZERO;
                continue;
            }
            if matches!(u.kind, Kind::Float | Kind::OutOfFlow) || (matches!(u.kind, Kind::Open | Kind::Close) && u.adv == Au::ZERO) {
                continue;
            }
            first_content = k;
            break;
        }
        for (k, u) in units.iter().enumerate() {
            if matches!(u.kind, Kind::Float | Kind::OutOfFlow) {
                adv[k] = Au::ZERO;
            }
        }
        // ... and at its end ("A sequence of collapsible spaces at the end of a line is
        // removed"); preserved ones there hang ("the UA must (unconditionally) hang this
        // sequence"): they take no part in the line's width.
        let mut last_vis: Option<usize> = None;
        let mut hanging = Au::ZERO;
        for k in (0..len).rev() {
            let u = &units[k];
            match u.kind {
                Kind::Char if u.has(COLLAPSIBLE) => adv[k] = Au::ZERO,
                Kind::Char if u.has(HANGS) || u.has(FORCED) => hanging += adv[k],
                Kind::Float | Kind::OutOfFlow => {}
                Kind::Open | Kind::Close if u.adv == Au::ZERO => {}
                _ => {
                    last_vis = Some(k);
                    break;
                }
            }
        }
        // A hyphenated line ends in the hyphen, after the soft hyphen or the letter before the
        // break: its advance goes to that unit.
        let hyphen = hyphenated_unit(&self.ifc, s, e);
        if let Some(h) = hyphen {
            adv[h - s] += hyphen_before(&self.ifc, e);
        }
        // Letter spacing "is not applied at ... the end of a line": taken from the last
        // character unit (its first character carries it); a hyphen ends a hyphenated one.
        if let Some(mut k) = last_vis.filter(|_| hyphen.is_none()) {
            while k > 0 && units[k].has(CLUSTER_CONT) && units[k - 1].kind == Kind::Char && units[k - 1].item == units[k].item {
                k -= 1;
            }
            let u = &units[k];
            if u.kind == Kind::Char {
                let ls = self.ifc.texts[u.item as usize].style.letter_spacing;
                if ls != Au::ZERO && !u.has(CLUSTER_CONT) {
                    adv[k] -= ls;
                }
            }
        }
        // Tabs at their stops.
        let mut x = Au::ZERO;
        let mut xs = Vec::with_capacity(len);
        for (k, u) in units.iter().enumerate() {
            if u.kind == Kind::Char && u.has(TAB) {
                let st = self.ifc.texts[u.item as usize].style;
                adv[k] = tab_advance(&self.ifc, &st, line_off + indent + x);
            }
            xs.push(x);
            x += adv[k];
        }
        let total = x;
        // Hanging punctuation (css-text-3 §8.2): one mark at each edge, the line's first or
        // last content, not counted in its width for alignment.
        let mut start_hang = Au::ZERO;
        if self.first_line && first_content < len && hangs_first(&self.ifc, s + first_content) {
            start_hang = adv[first_content];
        }
        let mut end_hang = Au::ZERO;
        if let Some(k) = last_vis.filter(|&k| k != first_content || start_hang == Au::ZERO) {
            let u = &units[k];
            let hp = if u.kind == Kind::Char { self.ifc.texts[u.item as usize].style.hanging_punctuation } else { Default::default() };
            let stop = u.kind == Kind::Char && is_stop_or_comma(u.ch);
            let force = stop && hp.end == HangEnd::Force;
            // "allow-end: ... hangs if it does not otherwise fit prior to justification".
            let allow = stop && hp.end == HangEnd::Allow && total - hanging > avail - indent;
            let last_mark = e >= self.ifc.units.len() && hangs_end(&self.ifc, s + k, false);
            if force || allow || last_mark {
                end_hang = adv[k];
            }
        }
        let width = total - hanging - start_hang - end_hang;
        // Alignment (§7).
        let root = &self.ifc.root;
        // "This property describes how the last line of a block or a line right before a
        // forced line break is aligned. If auto is specified, content on the affected line is
        // aligned per 'text-align-all' unless 'text-align-all' is set to justify, in which case
        // it is start-aligned" (§7.3).
        let align = if last {
            match root.text_align_last {
                TextAlignLast::Auto if root.text_align == TextAlign::Justify => TextAlign::Start,
                TextAlignLast::Auto => root.text_align,
                TextAlignLast::Start => TextAlign::Start,
                TextAlignLast::End => TextAlign::End,
                TextAlignLast::Left => TextAlign::Left,
                TextAlignLast::Right => TextAlign::Right,
                TextAlignLast::Center => TextAlign::Center,
                TextAlignLast::Justify => TextAlign::Justify,
            }
        } else {
            root.text_align
        };
        let free = avail - indent - width;
        let mut offset = Au::ZERO;
        // "If (after justification, if any) the inline contents of a line box are too long to
        // fit within it, then the contents are start-aligned" (§7.1).
        if free > Au::ZERO {
            match align {
                TextAlign::Start => {}
                TextAlign::End => offset = free,
                TextAlign::Center => offset = free / 2,
                TextAlign::Left => offset = if self.ltr { Au::ZERO } else { free },
                TextAlign::Right => offset = if self.ltr { free } else { Au::ZERO },
                TextAlign::Justify => {
                    // "Text is justified ... in order to exactly fill the line box" (§7.1), at
                    // the justification opportunities between the line's first and last
                    // content (`justification_opportunities`); with none, start-aligned.
                    if let Some(lv) = last_vis {
                        let ops = self.justification_opportunities(s, first_content, lv, &adv);
                        if !ops.is_empty() {
                            let n = ops.len() as i32;
                            let each = free.0 / n;
                            let rem = free.0 % n;
                            for (j, &k) in ops.iter().enumerate() {
                                adv[k] += Au(each + if (j as i32) < rem { 1 } else { 0 });
                            }
                            let mut x = Au::ZERO;
                            for k in 0..len {
                                xs[k] = x;
                                x += adv[k];
                            }
                        }
                    }
                }
            }
        }
        // A mark hanging at the start sits before the line's start edge.
        offset -= start_hang;
        // Heights (CSS 2.2 §10.8.1): each box's baseline relative to its parent's, by
        // 'vertical-align'; boxes aligned 'top' or 'bottom' start subtrees of their own.
        let mut vert: Vec<(u32, Au)> = vec![(0, Au::ZERO); len];
        // (kind, up, down) per subtree: how far its members reach above and below its root's
        // baseline.
        let mut subs: Vec<(SubKind, Au, Au)> = vec![(SubKind::Root, Au::ZERO, Au::ZERO)];
        let rv = self.ifc.root_vm;
        // The strut: "as if each line box starts with a zero-width inline box with the
        // element's font and line height properties".
        subs[0].1 = rv.a2;
        subs[0].2 = rv.d2;
        // Frames: (box or ROOT, subtree, baseline, metrics).
        let mut frames: Vec<(u32, u32, Au, VMetrics)> = vec![(ROOT, 0, Au::ZERO, rv)];
        let extend = |subs: &mut Vec<(SubKind, Au, Au)>, sub: u32, base: Au, a2: Au, d2: Au| {
            let s = &mut subs[sub as usize];
            s.1 = s.1.max(base + a2);
            s.2 = s.2.max(d2 - base);
        };
        let place = |subs: &mut Vec<(SubKind, Au, Au)>, parent: &(u32, u32, Au, VMetrics), va: VerticalAlign, vm: &VMetrics| -> (u32, Au) {
            let (_, psub, pbase, pm) = *parent;
            let base = match va {
                VerticalAlign::Baseline => pbase,
                VerticalAlign::Sub => pbase - pm.sub,
                VerticalAlign::Super => pbase + pm.sup,
                // "Align the top of the box with the top of the parent's content area".
                VerticalAlign::TextTop => pbase + pm.a - vm.a2,
                // "Align the bottom of the box with the bottom of the parent's content area".
                VerticalAlign::TextBottom => pbase - pm.d + vm.d2,
                // "Align the vertical midpoint of the box with the baseline of the parent box
                // plus half the x-height of the parent."
                VerticalAlign::Middle => pbase + pm.x_height / 2 - (vm.a2 - vm.d2) / 2,
                // "Raise (positive value) or lower (negative value) the box by this distance (a
                // percentage of the 'line-height' value)."
                VerticalAlign::Length(l) => pbase + l,
                VerticalAlign::Percent(p) => pbase + vm.line_height.scale_by(p / 100.0),
                VerticalAlign::Top | VerticalAlign::Bottom => {
                    let kind = if va == VerticalAlign::Top { SubKind::Top } else { SubKind::Bottom };
                    subs.push((kind, Au::ZERO, Au::ZERO));
                    return ((subs.len() - 1) as u32, Au::ZERO);
                }
            };
            (psub, base)
        };
        let mut box_vert = HashMap::new();
        for &b in &self.open {
            let bi = &self.ifc.boxes[b as usize];
            let (sub, base) = place(&mut subs, frames.last().unwrap(), bi.style.vertical_align, &bi.vm);
            extend(&mut subs, sub, base, bi.vm.a2, bi.vm.d2);
            frames.push((b, sub, base, bi.vm));
            box_vert.insert(b, (sub, base));
        }
        for (k, u) in units.iter().enumerate() {
            match u.kind {
                Kind::Open => {
                    let bi = &self.ifc.boxes[u.item as usize];
                    let (sub, base) = place(&mut subs, frames.last().unwrap(), bi.style.vertical_align, &bi.vm);
                    // "Empty inline elements generate empty inline boxes, but these boxes still
                    // have margins, padding, borders and a line height".
                    extend(&mut subs, sub, base, bi.vm.a2, bi.vm.d2);
                    frames.push((u.item, sub, base, bi.vm));
                    vert[k] = (sub, base);
                    box_vert.insert(u.item, (sub, base));
                }
                Kind::Close => {
                    let f = frames.pop().unwrap();
                    vert[k] = (f.1, f.2);
                }
                Kind::Char => {
                    let f = frames.last().unwrap();
                    vert[k] = (f.1, f.2);
                    // A run is an anonymous inline box (its glyphs "aligned ... by their
                    // relevant baselines") with its parent's font and line-height (`bounds`);
                    // trimmed spaces are not on the line.
                    if adv[k] != Au::ZERO || !u.has(COLLAPSIBLE) {
                        let vm = self.ifc.texts[u.item as usize].bounds;
                        extend(&mut subs, f.1, f.2, vm.a2, vm.d2);
                    }
                }
                Kind::Atomic => {
                    // "For replaced elements, inline-block elements, and inline-table elements,
                    // this is the height of their margin box" (§10.8).
                    let a = &self.ifc.atomics[u.item as usize];
                    let vm = VMetrics { a2: a.baseline, d2: a.outer_block - a.baseline, line_height: a.outer_block, ..VMetrics::default() };
                    let (sub, base) = place(&mut subs, frames.last().unwrap(), a.valign, &vm);
                    extend(&mut subs, sub, base, vm.a2, vm.d2);
                    vert[k] = (sub, base);
                }
                _ => {
                    let f = frames.last().unwrap();
                    vert[k] = (f.1, f.2);
                }
            }
        }
        // "The line box height is the distance between the uppermost box top and the lowermost
        // box bottom"; boxes aligned top or bottom "must be aligned so as to minimize the line
        // box height".
        let (_, up, down) = subs[0];
        let mut baseline = up;
        for &(k, u, d) in &subs[1..] {
            if k == SubKind::Bottom {
                baseline = baseline.max(u + d - down);
            }
        }
        let mut height = baseline + down;
        for &(_, u, d) in &subs[1..] {
            height = height.max(u + d);
        }
        let subtree_baseline = subs
            .iter()
            .map(|&(k, u, d)| match k {
                SubKind::Root => baseline,
                SubKind::Top => u,
                SubKind::Bottom => height - d,
            })
            .collect();
        let phantom = !has_content;
        LineMeasure {
            x: xs,
            adv,
            vert,
            subtree_baseline,
            height: if phantom { Au::ZERO } else { height },
            baseline: if phantom { Au::ZERO } else { baseline },
            align: offset,
            phantom,
            box_vert,
            hyphen,
        }
    }

    /// Where a justified line [s + first, s + last] stretches (css-text-3 §7.4): each index is
    /// a unit after which space goes. "whether a typographic character unit provides a
    /// justification opportunity is controlled by the 'text-justify' value of its parent;
    /// similarly, whether a justification opportunity exists between two consecutive
    /// typographic character units is determined by the 'text-justify' value of their nearest
    /// common ancestor" (here: the run's, or the container's between runs).
    /// - inter-word: "adjusts spacing at word separators only";
    /// - inter-character: "between each pair of adjacent typographic character units";
    /// - auto: "a simple universal compromise for all writing systems-- such as primarily
    ///   expanding word separators and between CJK typographic letter units along with
    ///   secondarily expanding between Southeast Asian typographic letter units", which "falls
    ///   back to inter-cluster behavior for lines that don't" have word separators or CJK: so
    ///   a Thai line without spaces stretches between its clusters;
    /// - none: "there are no justification opportunities within the text".
    fn justification_opportunities(&self, s: usize, first: usize, last: usize, adv: &[Au]) -> Vec<usize> {
        let units = &self.ifc.units[s..];
        let mut primary = Vec::new();
        let mut secondary = Vec::new();
        // The next unit that starts a typographic character unit with content, after k.
        let next_content = |k: usize| -> Option<usize> {
            let mut j = k + 1;
            while j <= last {
                let u = &units[j];
                match u.kind {
                    Kind::Char if u.has(CLUSTER_CONT) => return None,
                    Kind::Char if u.has(COLLAPSIBLE) && adv[j] == Au::ZERO => {}
                    Kind::Char | Kind::Atomic => return Some(j),
                    _ => {}
                }
                j += 1;
            }
            None
        };
        for k in first..last {
            let u = &units[k];
            if !matches!(u.kind, Kind::Char | Kind::Atomic) || (u.kind == Kind::Char && u.has(COLLAPSIBLE) && adv[k] == Au::ZERO) {
                continue;
            }
            // Only at the end of a typographic character unit.
            let Some(j) = next_content(k) else { continue };
            let v = &units[j];
            let own = unit_style(&self.ifc, u).text_justify;
            let between = if u.kind == Kind::Char && v.kind == Kind::Char && u.item == v.item { own } else { self.ifc.root.text_justify };
            let word_sep = u.kind == Kind::Char && u.has(WORD_SEP) && adv[k] > Au::ZERO;
            match (between, word_sep) {
                (TextJustify::None, _) => {}
                (TextJustify::InterCharacter, _) => primary.push(k),
                (_, true) if own != TextJustify::None => primary.push(k),
                (TextJustify::InterWord, _) | (_, true) => {}
                (TextJustify::Auto, false) => {
                    let (a, b) = (u.ch, v.ch);
                    if (is_ideographic(a) && !is_word_separator(b)) || (is_ideographic(b) && !is_word_separator(a)) {
                        primary.push(k);
                    } else if is_south_east_asian(a) && is_south_east_asian(b) {
                        secondary.push(k);
                    }
                }
            }
        }
        if primary.is_empty() {
            secondary
        } else {
            primary
        }
    }

    /// Make the line's fragments.    /// Make the line's fragments. `top` is the line's block offset in the content box,
    /// `start` its inline start (floats and indent).
    fn emit(&mut self, s: usize, e: usize, m: &LineMeasure, top: Au, start: Au) {
        let x0 = start + m.align;
        if m.phantom {
            // "treated as zero-height line boxes for the purposes of determining the positions
            // of any descendant content (such as absolutely positioned boxes)" (css-inline-3
            // §2.3); nothing else of it exists.
            for k in s..e {
                let u = self.ifc.units[k];
                match u.kind {
                    Kind::OutOfFlow => self.hand_out_of_flow(u, LogicalVec::new(x0 + m.x[k - s], top)),
                    Kind::Open => {
                        self.open.push(u.item);
                        // A positioned box with nothing on any line: a containing block of no
                        // size where it would be.
                        if self.ifc.boxes[u.item as usize].cb {
                            let at = LogicalVec::new(x0 + m.x[k - s], top);
                            let acc = self.cbs.entry(u.item).or_default();
                            if acc.first.is_none() {
                                acc.first = Some(at);
                                acc.end = at;
                            }
                        }
                    }
                    Kind::Close => {
                        self.open.pop();
                    }
                    _ => {}
                }
            }
            self.finish_cbs(s, e);
            return;
        }
        if let Some(order) = line_order(&self.ifc, s, e, &m.adv, m.hyphen) {
            self.emit_bidi(s, e, m, top, x0, &order);
            return;
        }
        let mut stack: Vec<OpenPiece> = self.open.iter().map(|&b| OpenPiece { b, x_border: x0, start_edge: false, children: Vec::new() }).collect();
        let mut open_now = self.open.clone();
        let mut root: Vec<(Option<NodeId>, ChildFragment)> = Vec::new();
        let mut piece: Option<PieceAcc> = None;
        let mut x_end_line = x0;
        for k in s..e {
            let u = self.ifc.units[k];
            let i = k - s;
            let ux = x0 + m.x[i];
            x_end_line = x_end_line.max(ux + m.adv[i]);
            // A piece of text: the run's characters on this line, without the spaces trimmed
            // at the line's ends and without a forced break.
            let in_piece = u.kind == Kind::Char && !u.has(FORCED) && !(u.has(COLLAPSIBLE) && m.adv[i] == Au::ZERO);
            if let Some(p) = piece.as_mut() {
                if u.kind == Kind::Char && p.item == u.item && !piece_break(&self.ifc.units[p.last], &u) {
                    if in_piece {
                        p.last = k;
                        p.x1 = ux + m.adv[i];
                    }
                    continue;
                }
                let p = *p;
                self.text_fragment(p, m, s, top, &mut stack, &mut root);
                piece = None;
            }
            match u.kind {
                Kind::Char => {
                    if in_piece {
                        let level = self.ifc.bidi.as_ref().map_or(0, |b| b.levels[k]);
                        piece = Some(PieceAcc { item: u.item, first: k, last: k, x0: ux, x1: ux + m.adv[i], level });
                    }
                }
                Kind::Open => {
                    let bi = &self.ifc.boxes[u.item as usize];
                    stack.push(OpenPiece { b: u.item, x_border: ux + bi.margin.inline_start, start_edge: true, children: Vec::new() });
                    open_now.push(u.item);
                }
                Kind::Close => {
                    let o = stack.pop().expect("a box closes that opened");
                    open_now.pop();
                    let bi = &self.ifc.boxes[o.b as usize];
                    let x_end = ux + bi.border.inline_end + bi.padding.inline_end;
                    let b = o.b;
                    let cf = self.box_fragment(o, x_end, true, m, top);
                    self.note_cb_fragment(b, &cf.1);
                    match stack.last_mut() {
                        Some(p) => p.children.push(cf),
                        None => root.push(cf),
                    }
                }
                Kind::Atomic => self.place_atomic(u.item, i, ux, m, top, &mut stack, &mut root),
                Kind::OutOfFlow => self.place_out_of_flow(u, ux, m.x[i] > Au::ZERO, m, top),
                Kind::Float | Kind::Block => {}
            }
        }
        if let Some(p) = piece {
            self.text_fragment(p, m, s, top, &mut stack, &mut root);
        }
        // Boxes still open go on on the next line: "When an inline box is split, margins,
        // borders, and padding have no visual effect where the split occurs" (CSS 2.2 §9.4.2).
        while let Some(o) = stack.pop() {
            let b = o.b;
            let cf = self.box_fragment(o, x_end_line, false, m, top);
            self.note_cb_fragment(b, &cf.1);
            match stack.last_mut() {
                Some(p) => p.children.push(cf),
                None => root.push(cf),
            }
        }
        self.open = open_now;
        self.out.children.extend(root);
        self.finish_cbs(s, e);
    }

    /// Finish the positioned inline boxes that end on the line [s, e).
    fn finish_cbs(&mut self, s: usize, e: usize) {
        if self.cbs.is_empty() {
            return;
        }
        for k in s..e {
            let u = self.ifc.units[k];
            if u.kind == Kind::Close && self.ifc.boxes[u.item as usize].cb {
                self.finish_cb(u.item);
            }
        }
    }

    /// An atomic inline at `ux` on the line (unit `i` of it).
    #[allow(clippy::too_many_arguments)]
    fn place_atomic(
        &mut self,
        item: u32,
        i: usize,
        ux: Au,
        m: &LineMeasure,
        top: Au,
        stack: &mut [OpenPiece],
        root: &mut Vec<(Option<NodeId>, ChildFragment)>,
    ) {
        let wm = self.ifc.wm;
        let flip = !over_is_block_start(wm);
        let a = &self.ifc.atomics[item as usize];
        let r = a.result.as_ref().expect("laid out");
        let (sub, base) = m.vert[i];
        let y = m.subtree_baseline[sub as usize] - base - a.baseline;
        let size = r.fragment.size_in(wm);
        let mbox = if flip { top + m.height - y - a.outer_block } else { top + y };
        let block = mbox + if flip { r.margin.block_end } else { r.margin.block_start };
        let offset = LogicalVec::new(ux + r.margin.inline_start + a.rel.inline, block + a.rel.block);
        let nested = !stack.is_empty();
        let hands_up = !self.tree.node(a.node).out_of_flow.borrow().is_empty();
        if nested && hands_up {
            // Its place in the content box (offsets are the content box's until
            // `box_fragment` moves them), for the boxes it hands up.
            let rect = LogicalRect::new(offset, size);
            match self.cb_box(a.parent) {
                Some(b) => self.cbs.entry(b).or_default().deep.push((rect, a.node)),
                None => self.out.deep.push((rect, a.node, false)),
            }
        }
        let cf = ChildFragment { offset, fragment: r.fragment.clone(), margin: r.margin, in_flow: true };
        match stack.last_mut() {
            Some(p) => p.children.push((None, cf)),
            None => root.push((Some(a.node), cf)),
        }
    }

    /// The static position (§10.3.7, §10.6.4) of a positioned box at `ux` on the line: where
    /// it would be ("the top margin edge of a hypothetical box that would have been the first
    /// box of the element"); a block-level one would start a new line if anything is before it.
    fn place_out_of_flow(&mut self, u: Unit, ux: Au, after_content: bool, m: &LineMeasure, top: Au) {
        let n = NodeId(u.item);
        let block_level = self.tree.style(n).display_outer() == DisplayOuter::Block;
        let v = match (block_level, after_content) {
            (true, true) => LogicalVec::new(Au::ZERO, top + m.height),
            (true, false) => LogicalVec::new(Au::ZERO, top),
            (false, _) => LogicalVec::new(ux, top),
        };
        // css-position-3 §4.1: a block-level one's static-position rectangle spans the
        // container's content box in the inline axis; an inline-level one is aligned at its
        // static position only.
        self.tree.node(n).static_inline.set(block_level.then_some(self.cw));
        self.hand_out_of_flow(u, v);
    }

    /// A positioned box's static position goes to the positioned inline box around it, if
    /// any, or up to block flow.
    fn hand_out_of_flow(&mut self, u: Unit, v: LogicalVec) {
        let n = NodeId(u.item);
        if self.tree.host_places_out_of_flow() && self.tree.node(n).foreign {
            // The host places it, from here (`BoxTree::set_host_places_out_of_flow`); it keeps
            // the containing blocks, positioned inline boxes' too.
            self.out.children.push((None, crate::block::out_of_flow_placeholder(n, self.ifc.wm, v)));
            return;
        }
        let fixed = self.tree.style(n).position() == Position::Fixed;
        match self.cb_box(u.src).filter(|_| !fixed) {
            Some(b) => self.cbs.entry(b).or_default().pending.push((n, v)),
            None => self.out.out_of_flow.push((n, v)),
        }
    }

    /// The nearest inline box from `b` out (itself included) that is a containing block.
    fn cb_box(&self, mut b: u32) -> Option<u32> {
        while b != ROOT {
            let bi = &self.ifc.boxes[b as usize];
            if bi.cb {
                return Some(b);
            }
            b = bi.parent;
        }
        None
    }

    /// Note a fragment of a positioned inline box: "the containing block is formed by forming a
    /// rectangle from the start-most content edges (in both axes) of the first box fragment of
    /// the ancestor, and the end-most content edges of the end-most box fragment(s) of the
    /// ancestor in each axis. If there are multiple fragments on the same line ... take the
    /// start-most fragment as the first fragment" (css-position-3 §2.1).
    fn note_cb_fragment(&mut self, b: u32, cf: &ChildFragment) {
        if !self.ifc.boxes[b as usize].cb {
            return;
        }
        // Where it is in the flow, before its relative offset (added back in `finish_cb`, so
        // static positions, which are in the flow, stay where they belong in it).
        let rel = self.ifc.boxes[b as usize].rel;
        let f = &cf.fragment;
        let start = LogicalVec::new(
            cf.offset.inline - rel.inline + f.border.inline_start + f.padding.inline_start,
            cf.offset.block - rel.block + f.border.block_start + f.padding.block_start,
        );
        let end = LogicalVec::new(
            cf.offset.inline - rel.inline + f.size.inline - f.border.inline_end - f.padding.inline_end,
            cf.offset.block - rel.block + f.size.block - f.border.block_end - f.padding.block_end,
        );
        let acc = self.cbs.entry(b).or_default();
        acc.frags.push(cf.clone());
        if acc.first.is_none() {
            acc.first = Some(start);
            acc.end = end;
        }
        acc.end = LogicalVec::new(acc.end.inline.max(end.inline), acc.end.block.max(end.block));
    }

    /// A positioned inline box has ended: lay out the positioned boxes it is the containing
    /// block of, as children of the container (offsets in its content box).
    fn finish_cb(&mut self, b: u32) {
        let Some(acc) = self.cbs.remove(&b) else { return };
        if acc.pending.is_empty() && acc.deep.is_empty() {
            return;
        }
        let Some(first) = acc.first else {
            // No fragment (nothing of it on any line): its boxes go on up.
            self.out.out_of_flow.extend(acc.pending);
            self.out.deep.extend(acc.deep.into_iter().map(|(r, n)| (r, n, false)));
            return;
        };
        let wm = self.ifc.wm;
        let size = LogicalSize::new((acc.end.inline - first.inline).non_negative(), (acc.end.block - first.block).non_negative());
        let phys = size.to_physical(wm);
        let rel = |v: LogicalVec| LogicalVec::new(v.inline - first.inline, v.block - first.block);
        let mut entries = Vec::new();
        for (n, v) in acc.pending {
            entries.push(OutOfFlow { node: n, fixed: false, point: logical_point(rel(v), wm, phys), static_wm: wm });
        }
        for (r, child) in acc.deep {
            let at = LogicalRect::new(rel(r.start), r.size).to_physical(wm, phys).origin;
            let mut fixed = false;
            for o in self.tree.node(child).out_of_flow.borrow().iter() {
                if o.fixed {
                    fixed = true;
                } else {
                    entries.push(OutOfFlow { point: add_point(o.point, at), ..*o });
                }
            }
            if fixed {
                self.out.deep.push((r, child, true));
            }
        }
        // The frame here is the containing block itself: its content box at (0, 0).
        let cb = ContainingBlock {
            wm,
            padding_size: size,
            origin: PhysicalPoint::new(Au::ZERO, Au::ZERO),
            content_start: LogicalVec::new(Au::ZERO, Au::ZERO),
            icb: self.space.initial_containing_block,
        };
        // The relative offsets of the box and the inline boxes around it move its containing
        // block and all in it.
        let mut shift = first;
        let mut x = b;
        while x != ROOT {
            let bi = &self.ifc.boxes[x as usize];
            shift = LogicalVec::new(shift.inline + bi.rel.inline, shift.block + bi.rel.block);
            x = bi.parent;
        }
        // The anchors (anchor.rs): what is inside its fragments, and the floats inside it, in
        // its frame. Its fragments' offsets have its own relative offset and not yet those of
        // the boxes around it, which move it and its positioned boxes alike; the floats' have
        // none of them.
        let own = self.ifc.boxes[b as usize].rel;
        let (tree, floats, frags) = (self.tree, &self.floats, &acc.frags);
        let node = self.ifc.boxes[b as usize].node;
        let anchors = || {
            let neg = |v: LogicalVec| LogicalVec::new(-v.inline, -v.block);
            let at = |start| crate::anchor::Frame { wm, start, padding: phys };
            let mut m = crate::anchor::AnchorMap::build(tree, frags, at(neg(LogicalVec::new(first.inline + own.inline, first.block + own.block))), Some(node));
            for f in floats {
                m.add_child(tree, f, at(neg(shift)), false);
            }
            m
        };
        let cell = std::cell::OnceCell::new();
        let base: crate::anchor::AnchorBase = (&cell, &anchors, PhysicalPoint::new(Au::ZERO, Au::ZERO));
        let (placed, up) = crate::positioned::place_in_containing_block_with(self.tree, entries, &cb, false, Some(base));
        debug_assert!(up.is_empty(), "fixed boxes go up before");
        for mut c in placed {
            c.offset = LogicalVec::new(c.offset.inline + shift.inline, c.offset.block + shift.block);
            self.out.children.push((None, c));
        }
    }

    /// Make a reordered line's fragments (`order`: its units from the start edge). Each box
    /// is cut where content outside it comes between its pieces ("When bidi reordering would
    /// split apart an inline box due to intervening content, the inline box is considered to
    /// be broken into multiple box fragments", css-writing-modes-4 §2.4.5.1), and "The
    /// start-most fragment on the first line box in which the box appears has the start
    /// edge's margin, border, and padding; and the end-most fragment on the last line box in
    /// which the box appears has the end edge's" (§2.4.5.2), in its parent's direction.
    fn emit_bidi(&mut self, s: usize, e: usize, m: &LineMeasure, top: Au, x0: Au, order: &[usize]) {
        let bidi = self.ifc.bidi.take().expect("bidi levels");
        enum Ev {
            Push(u32),
            Pop,
            Leaf(usize),
        }
        struct LinePiece {
            b: u32,
            start_edge: bool,
            end_edge: bool,
        }
        // The pieces, from the line's start.
        let mut evs: Vec<Ev> = Vec::with_capacity(order.len() + 8);
        let mut pieces: Vec<LinePiece> = Vec::new();
        let mut stack: Vec<(u32, u32)> = Vec::new();
        let mut path: Vec<u32> = Vec::new();
        for &k in order {
            sync_chain(
                bidi.frag[k],
                |f| self.ifc.boxes[bidi.frag_box[f as usize] as usize].depth as usize,
                |f| bidi.frag_parent[f as usize],
                &mut stack,
                &mut path,
                |_| evs.push(Ev::Pop),
                |f, _| {
                    pieces.push(LinePiece { b: bidi.frag_box[f as usize], start_edge: false, end_edge: false });
                    (pieces.len() - 1) as u32
                },
            );
            for &(_, p) in &stack[stack.len() - path.len()..] {
                evs.push(Ev::Push(p));
            }
            evs.push(Ev::Leaf(k));
        }
        for _ in stack.drain(..) {
            evs.push(Ev::Pop);
        }
        // The edges: a box that starts on this line has its start edges on its start-most
        // piece (the line's first piece of it, or its last when flipped), one that ends here
        // its end edges on its end-most.
        let mut ends: HashMap<u32, (u32, u32)> = HashMap::new();
        for (p, lp) in pieces.iter().enumerate() {
            let p = p as u32;
            ends.entry(lp.b).and_modify(|e| e.1 = p).or_insert((p, p));
        }
        let mut open_now = self.open.clone();
        for k in s..e {
            let u = self.ifc.units[k];
            if !matches!(u.kind, Kind::Open | Kind::Close) {
                continue;
            }
            if u.kind == Kind::Open {
                open_now.push(u.item);
            } else {
                open_now.pop();
            }
            let Some(&(first, last)) = ends.get(&u.item) else { continue };
            let flip = self.ifc.boxes[u.item as usize].flip;
            // Open is the box's start; Close its end. On the line's start side unless flipped.
            if (u.kind == Kind::Open) != flip {
                pieces[first as usize].start_edge = true;
            } else {
                pieces[last as usize].end_edge = true;
            }
        }
        // Positions and fragments.
        let mut x = x0;
        let mut ostack: Vec<OpenPiece> = Vec::new();
        let mut piece_end: Vec<bool> = Vec::new();
        let mut root: Vec<(Option<NodeId>, ChildFragment)> = Vec::new();
        let mut piece: Option<(PieceAcc, usize)> = None;
        for ev in evs {
            if !matches!(ev, Ev::Leaf(k) if self.ifc.units[k].kind == Kind::Char) {
                if let Some((p, _)) = piece.take() {
                    self.text_fragment(p, m, s, top, &mut ostack, &mut root);
                }
            }
            match ev {
                Ev::Push(p) => {
                    let lp = &pieces[p as usize];
                    let bi = &self.ifc.boxes[lp.b as usize];
                    if lp.start_edge {
                        x += bi.margin.inline_start;
                    }
                    ostack.push(OpenPiece { b: lp.b, x_border: x, start_edge: lp.start_edge, children: Vec::new() });
                    piece_end.push(lp.end_edge);
                    if lp.start_edge {
                        x += bi.border.inline_start + bi.padding.inline_start;
                    }
                }
                Ev::Pop => {
                    let o = ostack.pop().expect("a piece closes that opened");
                    let end_edge = piece_end.pop().unwrap_or(false);
                    let bi = &self.ifc.boxes[o.b as usize];
                    let margin_end = bi.margin.inline_end;
                    if end_edge {
                        x += bi.border.inline_end + bi.padding.inline_end;
                    }
                    let b = o.b;
                    let cf = self.box_fragment(o, x, end_edge, m, top);
                    self.note_cb_fragment(b, &cf.1);
                    if end_edge {
                        x += margin_end;
                    }
                    match ostack.last_mut() {
                        Some(p) => p.children.push(cf),
                        None => root.push(cf),
                    }
                }
                Ev::Leaf(k) => {
                    let u = self.ifc.units[k];
                    let i = k - s;
                    match u.kind {
                        Kind::Char => {
                            let adv = m.adv[i];
                            // A piece of text: characters of one run next to each other in
                            // both orders (a run of one level, either way round).
                            let joins = piece.as_ref().is_some_and(|(p, prev)| {
                                p.item == u.item
                                    && (k == prev + 1 || k + 1 == *prev)
                                    && p.level == bidi.levels[k]
                                    && !piece_break(&self.ifc.units[*prev], &u)
                            });
                            if joins {
                                let (p, prev) = piece.as_mut().unwrap();
                                p.first = p.first.min(k);
                                p.last = p.last.max(k);
                                p.x1 = x + adv;
                                *prev = k;
                            } else {
                                if let Some((p, _)) = piece.take() {
                                    self.text_fragment(p, m, s, top, &mut ostack, &mut root);
                                }
                                piece = Some((PieceAcc { item: u.item, first: k, last: k, x0: x, x1: x + adv, level: bidi.levels[k] }, k));
                            }
                            x += adv;
                        }
                        Kind::Atomic => {
                            self.place_atomic(u.item, i, x, m, top, &mut ostack, &mut root);
                            x += m.adv[i];
                        }
                        Kind::OutOfFlow => self.place_out_of_flow(u, x, x > x0, m, top),
                        // A box's edges are its pieces'.
                        _ => {}
                    }
                }
            }
        }
        if let Some((p, _)) = piece.take() {
            self.text_fragment(p, m, s, top, &mut ostack, &mut root);
        }
        self.open = open_now;
        self.out.children.extend(root);
        self.ifc.bidi = Some(bidi);
        self.finish_cbs(s, e);
    }

    fn text_fragment(
        &self,
        p: PieceAcc,
        m: &LineMeasure,
        s: usize,
        top: Au,
        stack: &mut [OpenPiece],
        root: &mut Vec<(Option<NodeId>, ChildFragment)>,
    ) {
        let wm = self.ifc.wm;
        let flip = !over_is_block_start(wm);
        let ti = &self.ifc.texts[p.item as usize];
        let (sub, base) = m.vert[p.first - s];
        let baseline_y = m.subtree_baseline[sub as usize] - base;
        // The content area: "CSS assumes that every font has font metrics that specify a
        // characteristic height above the baseline and a depth below it" (CSS 2.2 §10.8.1).
        let mut h = ti.vm.a + ti.vm.d;
        let mut y = baseline_y - ti.vm.a;
        let mut over = ti.vm.a;
        let combined = self.ifc.units[p.first].has(COMBINED);
        if combined {
            // "The effective size of the composition is assumed to be 1em square"; "the square is
            // centered between the text-over and text-under baselines of its parent inline box"
            // (css-writing-modes-4 §9.1.2).
            let em = ti.style.font.size;
            y += (h - em) / 2;
            over -= (h - em) / 2;
            h = em;
        }
        let block = if flip { top + m.height - y - h } else { top + y };
        let baseline = if flip { h - over } else { over };
        let fragment = Arc::new(Fragment {
            node: ti.node,
            writing_mode: wm,
            size: LogicalSize::new(p.x1 - p.x0, h),
            border: LogicalSides::all(Au::ZERO),
            padding: LogicalSides::all(Au::ZERO),
            children: Vec::new(),
            first_baseline: Some(baseline),
            last_baseline: Some(baseline),
        });
        let units = &self.ifc.units[p.first..=p.last];
        let shown = |u: &Unit| u.kind == Kind::Char && !u.has(FORCED) && !(combined && is_forced_char_or_nl(u.ch));
        let mut text: String = units.iter().filter(|u| shown(u)).map(|u| u.ch).collect();
        let hyphen = m.hyphen.is_some_and(|h| (p.first..=p.last).contains(&h));
        let hy = if hyphen { ti.hyphen_adv } else { Au::ZERO };
        // Caret stops: before each typographic character unit and at the end ("CSS never allows
        // soft wrap opportunities within typographic character units", css-text-3 §5.6; a caret
        // stands between them too), each at its inline offset in the fragment. A right-to-left
        // piece is drawn from its last character: the boundary before a character is its right
        // edge.
        let rtl = p.level & 1 == 1;
        let width = p.x1 - p.x0;
        let mut carets = Vec::new();
        if combined {
            carets.push(Caret { offset: 0, inline: if rtl { width } else { Au::ZERO } });
        } else {
            let (mut offset, mut before) = (0u32, Au::ZERO);
            for (j, u) in units.iter().enumerate() {
                if !shown(u) {
                    continue;
                }
                if !u.has(CLUSTER_CONT) {
                    carets.push(Caret { offset, inline: if rtl { width - before } else { before } });
                }
                offset += u.ch.len_utf8() as u32;
                before += m.adv[p.first + j - s];
            }
        }
        carets.push(Caret { offset: text.len() as u32, inline: if rtl { hy } else { width - hy } });
        carets.dedup_by_key(|c| c.offset);
        if hyphen {
            text.push('\u{2010}');
        }
        let last = units.last().unwrap();
        let source_end = (last.src as usize + self.tree.text(ti.node)[last.src as usize..].chars().next().map_or(0, char::len_utf8))
            .max(units[0].src as usize);
        self.tree.pieces.borrow_mut().insert(&fragment, TextPiece { source: units[0].src as usize..source_end, text, level: p.level, combined, carets, hyphen });
        let cf = ChildFragment {
            offset: LogicalVec::new(p.x0, block),
            fragment,
            margin: LogicalSides::all(Au::ZERO),
            in_flow: true,
        };
        match stack.last_mut() {
            Some(o) => o.children.push((None, cf)),
            None => root.push((None, cf)),
        }
    }

    /// The fragment of an inline box on this line, from its border-box start to `x1`, with
    /// its start edges if `o.start_edge` and its end edges if `end_edge` (the line's start
    /// and end sides). Its children are in content-box coordinates and are moved into the
    /// box's.
    fn box_fragment(&self, o: OpenPiece, x1: Au, end_edge: bool, m: &LineMeasure, top: Au) -> (Option<NodeId>, ChildFragment) {
        let wm = self.ifc.wm;
        let flip = !over_is_block_start(wm);
        let bi = &self.ifc.boxes[o.b as usize];
        let (sub, base) = m.box_vert.get(&o.b).copied().unwrap_or((0, Au::ZERO));
        let baseline_y = m.subtree_baseline[sub as usize] - base;
        let mut border = bi.border;
        let mut padding = bi.padding;
        let mut margin = bi.margin;
        if !o.start_edge {
            border.inline_start = Au::ZERO;
            padding.inline_start = Au::ZERO;
            margin.inline_start = Au::ZERO;
        }
        if !end_edge {
            border.inline_end = Au::ZERO;
            padding.inline_end = Au::ZERO;
            margin.inline_end = Au::ZERO;
        }
        // "the height of the content area should be based on the font" (CSS 2.2 §10.6.1): A + D
        // of its first available font, its padding and border around it ("Although margins,
        // borders, and padding of non-replaced elements do not enter into the line box
        // calculation, they are still rendered around inline boxes", §10.8.1).
        let over_pb = if flip { border.block_end + padding.block_end } else { border.block_start + padding.block_start };
        let y_border = baseline_y - bi.content_a - over_pb;
        let h = bi.content_a + bi.content_d + border.block_sum() + padding.block_sum();
        let block = if flip { top + m.height - y_border - h } else { top + y_border };
        let x0 = o.x_border;
        let size = LogicalSize::new((x1 - x0).non_negative(), h);
        let origin = LogicalVec::new(x0 + border.inline_start + padding.inline_start, block + border.block_start + padding.block_start);
        let children = o
            .children
            .into_iter()
            .map(|(_, mut c)| {
                c.offset = LogicalVec::new(c.offset.inline - origin.inline, c.offset.block - origin.block);
                c
            })
            .collect();
        let over = over_pb + bi.content_a;
        let baseline = Some(if flip { h - over } else { over });
        let fragment = Fragment {
            node: bi.node,
            writing_mode: wm,
            size,
            border,
            padding,
            children,
            first_baseline: baseline,
            last_baseline: baseline,
        };
        let cf = ChildFragment {
            offset: LogicalVec::new(x0 + bi.rel.inline, block + bi.rel.block),
            fragment: Arc::new(fragment),
            margin: LogicalSides::new(margin.inline_start, margin.inline_end, Au::ZERO, Au::ZERO),
            in_flow: true,
        };
        (None, cf)
    }
}

/// A text piece ends between these units: at the edges of a `text-combine-upright`
/// composition (drawn as one glyph).
fn piece_break(prev: &Unit, u: &Unit) -> bool {
    prev.has(COMBINED) != u.has(COMBINED) || (u.has(COMBINED) && !u.has(CLUSTER_CONT))
}

/// An inline box being gathered on the current line.
struct OpenPiece {
    b: u32,
    x_border: Au,
    /// It has the box's edges on the line's start side.
    start_edge: bool,
    children: Vec<(Option<NodeId>, ChildFragment)>,
}

/// A piece of text being gathered: its run, its first and last units, its inline extent.
#[derive(Clone, Copy)]
struct PieceAcc {
    item: u32,
    first: usize,
    last: usize,
    x0: Au,
    x1: Au,
    /// Its bidi level.
    level: u8,
}

/// Lay out the inline content `items` of `container` in lines (CSS 2.2 §9.4.2), starting at
/// block offset `start` of its content box. `space` is the space for the container's
/// children (its content inline size, its writing mode). `first_formatted`: these lines hold
/// the container's first formatted line (css-text-3 §8.1's `text-indent`). For content with
/// no block-level box inside an inline box (`InlineRun` splits around those).
pub(crate) fn layout_lines<S: StyleSource>(
    tree: &BoxTree<S>,
    container: NodeId,
    items: &[NodeId],
    space: &ConstraintSpace,
    start: Au,
    first_formatted: bool,
    env: &mut InlineEnv,
) -> LinesResult {
    let mut run = InlineRun::new(tree, container, items, space);
    run.set_trim(space.trim.0, space.trim.1);
    let mut r = run.lines(start, first_formatted, env);
    run.finish_into(&mut r);
    r
}

/// An inline formatting context laid out piece by piece: lines up to each in-flow
/// block-level box inside an inline box, which block flow places between them. "When an
/// inline box contains an in-flow block-level box, the inline box (and its inline ancestors
/// within the same line box) are broken around the block-level box (and any block-level
/// siblings that are consecutive or separated only by collapsible whitespace and/or
/// out-of-flow elements), splitting the inline box into two boxes (even if either side is
/// empty), one on each side of the block-level box(es). The line boxes before the break and
/// after the break are enclosed in anonymous block boxes, and the block-level box becomes a
/// sibling of those anonymous boxes" (CSS 2.2 §9.2.1.1). The context is built, shaped and
/// broken once; the pieces share it.
pub(crate) struct InlineRun<'a, S: StyleSource> {
    lc: LineCtx<'a, S>,
    pos: usize,
    after_forced: bool,
    has_floats: bool,
    /// `text-box-trim` (css-inline-3 §4.2): the unit that holds the run's first formatted
    /// line (a line's content or a block-level box inside an inline box), and the one that
    /// holds its last; `None` when not trimmed there or already done.
    trim_start_at: Option<usize>,
    trim_end_at: Option<usize>,
    /// The root inline box's `text-box-edge` metrics from the dominant baseline.
    root_edges: (Au, Au),
}

impl<'a, S: StyleSource> InlineRun<'a, S> {
    pub(crate) fn new(tree: &'a BoxTree<S>, container: NodeId, items: &[NodeId], space: &ConstraintSpace) -> Self {
        Self::make(tree, container, items, space, false)
    }

    /// `new`, with the floats and positioned boxes left out when `hoist` (a ruby part).
    fn make(tree: &'a BoxTree<S>, container: NodeId, items: &[NodeId], space: &ConstraintSpace, hoist: bool) -> Self {
        let wm = space.writing_mode;
        let mut ifc = build(tree, container, items, wm, Some(*space), hoist);
        ifc.bidi = compute_bidi(tree, &ifc);
        let has_floats = ifc.units.iter().any(|u| u.kind == Kind::Float);
        let lc = LineCtx {
            tree,
            ranges: None,
            first_line: false,
            container,
            ifc,
            space: *space,
            cw: space.available_inline,
            ltr: line_left_is_start(wm),
            open: Vec::new(),
            out: LinesResult::empty(Au::ZERO),
            placed_now: Vec::new(),
            cbs: HashMap::new(),
            floats: Vec::new(),
        };
        let root = lc.ifc.root;
        let root_edges = text_edges(&root, &tree.shaper.0.metrics(root.font), lc.ifc.dom);
        InlineRun { lc, pos: 0, after_forced: true, has_floats, trim_start_at: None, trim_end_at: None, root_edges }
    }

    /// The run's lines at `avail` (start-aligned): each line's units and natural width, a
    /// phantom line's units joined to the line before (or after) it. For breaking a ruby
    /// column (`ruby_pieces`).
    fn line_ranges(&mut self, avail: Au) -> Ranges {
        self.lc.cw = avail;
        self.lc.space.available_inline = avail;
        self.lc.space.percentage_inline = Some(avail);
        let (ta, tl) = (self.lc.ifc.root.text_align, self.lc.ifc.root.text_align_last);
        self.lc.ifc.root.text_align = TextAlign::Start;
        self.lc.ifc.root.text_align_last = TextAlignLast::Start;
        self.lc.ranges = Some(Vec::new());
        let mut ctx = FloatContext::new();
        let mut env = InlineEnv { ctx: &mut ctx, content_ll: Au::ZERO, content_top: Au::ZERO };
        let (pos, after) = (self.pos, self.after_forced);
        let _ = self.lines(Au::ZERO, false, &mut env);
        (self.pos, self.after_forced) = (pos, after);
        let raw = self.lc.ranges.take().unwrap_or_default();
        self.lc.out = LinesResult::empty(Au::ZERO);
        self.lc.ifc.root.text_align = ta;
        self.lc.ifc.root.text_align_last = tl;
        let n = self.lc.ifc.units.len();
        let mut out: Vec<(usize, usize)> = Vec::new();
        let mut pending: Option<usize> = None;
        for (s, e, phantom) in raw {
            if phantom {
                match out.last_mut() {
                    Some(l) => l.1 = e,
                    None => pending = Some(pending.unwrap_or(s)),
                }
                continue;
            }
            out.push((pending.take().unwrap_or(s), e));
        }
        if let Some(l) = out.last_mut() {
            l.1 = n;
        }
        out.into_iter().map(|(s, e)| (s, e, self.range_width(s, e))).collect()
    }

    /// The natural width of units `s..e` on a line of their own: as a line aligned to the end
    /// of a very wide one would leave before it.
    fn range_width(&mut self, s: usize, e: usize) -> Au {
        let wide = Au(1 << 28);
        let root = &mut self.lc.ifc.root;
        let (ta, tl) = (root.text_align, root.text_align_last);
        root.text_align = TextAlign::End;
        root.text_align_last = TextAlignLast::End;
        let m = self.lc.measure(s, e, Au::ZERO, wide, Au::ZERO, true, true);
        let root = &mut self.lc.ifc.root;
        root.text_align = ta;
        root.text_align_last = tl;
        (wide - m.align).non_negative()
    }

    /// Units `s..e` laid out as a piece `width` wide, their content `natural` wide, spread by
    /// `ruby-align` as `ruby_part` spreads a whole part.
    fn piece(&mut self, s: usize, e: usize, width: Au, natural: Au) -> PartOut {
        let offset = ruby_align_setup(self, s, e, width, natural);
        let wm = self.lc.space.writing_mode;
        let avail = self.lc.cw;
        let m = self.lc.measure(s, e, Au::ZERO, avail, Au::ZERO, true, true);
        let len = self.lc.out.children.len();
        self.lc.emit(s, e, &m, Au::ZERO, Au::ZERO);
        let children = self
            .lc
            .out
            .children
            .drain(len..)
            .map(|(_, mut c)| {
                c.offset.inline += offset;
                c
            })
            .collect();
        let baseline = if over_is_block_start(wm) { m.baseline } else { m.height - m.baseline };
        PartOut { children, block: m.height, baseline: Some(baseline) }
    }

    /// The width of the content on one line (its max-content width when it has no forced
    /// break): the advances, less collapsible spaces at its ends; with a forced break or a
    /// block inside, its intrinsic max-content.
    fn one_line_width(&self, items: &[NodeId]) -> Au {
        let units = &self.lc.ifc.units;
        if units.iter().any(|u| u.has(FORCED) || u.has(TAB) || u.kind == Kind::Block) {
            return intrinsic_sizes_with(self.lc.tree, self.lc.container, items, true).max_content;
        }
        let edge = |u: &Unit| (u.kind == Kind::Char && u.has(COLLAPSIBLE)) || matches!(u.kind, Kind::Float | Kind::OutOfFlow);
        let s = units.iter().position(|u| !edge(u)).unwrap_or(units.len());
        let e = units.iter().rposition(|u| !edge(u)).map_or(s, |e| e + 1);
        units[s..e].iter().filter(|u| !matches!(u.kind, Kind::Float | Kind::OutOfFlow)).fold(Au::ZERO, |a, u| a + u.adv)
    }

    /// Trim the block-start side of the run's first formatted line and the block-end side of
    /// its last (`text-box-trim` reaching this run). Each is the line's root inline box's
    /// `text-box-edge` metric, or, when the first (last) thing in the run is a block-level box
    /// inside an inline box, that box's first (last) formatted line (`take_blocks`).
    pub(crate) fn set_trim(&mut self, start: bool, end: bool) {
        let units = &self.lc.ifc.units;
        let holds = |u: &Unit| match u.kind {
            Kind::Block | Kind::Atomic => true,
            Kind::Char => !u.has(COLLAPSIBLE),
            Kind::Open | Kind::Close => u.adv != Au::ZERO || self.lc.ifc.boxes[u.item as usize].block_edged,
            Kind::Float | Kind::OutOfFlow => false,
        };
        self.trim_start_at = if start { units.iter().position(holds) } else { None };
        self.trim_end_at = if end { units.iter().rposition(holds) } else { None };
    }

    /// Everything is laid out.
    pub(crate) fn done(&self) -> bool {
        self.pos >= self.lc.ifc.units.len()
    }

    /// The next piece is block-level boxes.
    pub(crate) fn at_blocks(&self) -> bool {
        self.lc.ifc.units.get(self.pos).is_some_and(|u| u.kind == Kind::Block)
    }

    /// The block-level boxes here, consecutive or separated only by collapsible white space,
    /// each with the relative offsets of the inline boxes around it ("When such an inline box
    /// is affected by relative positioning, any resulting translation also affects the
    /// block-level box contained in the inline box", §9.2.1.1).
    pub(crate) fn take_blocks(&mut self) -> Vec<(NodeId, LogicalVec, u32, (bool, bool))> {
        let units = &self.lc.ifc.units;
        let mut out = Vec::new();
        while let Some(u) = units.get(self.pos) {
            match u.kind {
                Kind::Block => {
                    let mut rel = LogicalVec::default();
                    let mut b = u.src;
                    while b != ROOT {
                        let bi = &self.lc.ifc.boxes[b as usize];
                        rel = LogicalVec::new(rel.inline + bi.rel.inline, rel.block + bi.rel.block);
                        b = bi.parent;
                    }
                    let trim = (self.trim_start_at == Some(self.pos), self.trim_end_at == Some(self.pos));
                    if trim.0 {
                        self.trim_start_at = None;
                    }
                    out.push((NodeId(u.item), rel, u.src, trim));
                }
                Kind::Char if u.has(COLLAPSIBLE) => {}
                _ => break,
            }
            self.pos += 1;
        }
        self.after_forced = false;
        out
    }

    /// Whether the lines up to the next block-level box (or the end) hold anything that is
    /// not a phantom line box (css-inline-3 §2.3).
    pub(crate) fn lines_have_content(&self) -> bool {
        for u in &self.lc.ifc.units[self.pos..] {
            match u.kind {
                Kind::Block => return false,
                Kind::Char if u.has(COLLAPSIBLE) => {}
                Kind::Char | Kind::Atomic => return true,
                Kind::Open | Kind::Close if u.adv != Au::ZERO => return true,
                _ => {}
            }
        }
        false
    }

    /// A block-level box from `take_blocks` (`parent`: its inline box), placed at `rect` (the
    /// container's content box, without `around`): if a positioned inline box is around it,
    /// the absolutely positioned boxes it handed up are that box's to place, and true.
    pub(crate) fn hand_block_out_of_flow(&mut self, parent: u32, node: NodeId, rect: LogicalRect) -> bool {
        if self.lc.tree.node(node).out_of_flow.borrow().is_empty() {
            return false;
        }
        match self.lc.cb_box(parent) {
            Some(b) => {
                self.lc.cbs.entry(b).or_default().deep.push((rect, node));
                true
            }
            None => false,
        }
    }

    /// Pass lines that are all phantoms up to the next block-level box (or the end) without
    /// laying them out (`lines_have_content` is false): their floats are returned for block
    /// flow to place, and their positioned boxes with the static position `block` (from the
    /// container's content box) are given to a positioned inline box around them or returned.
    pub(crate) fn skip_lines(&mut self, block: Au) -> (Vec<NodeId>, Vec<(NodeId, LogicalVec)>) {
        let mut floats = Vec::new();
        let before = self.lc.out.out_of_flow.len();
        while let Some(&u) = self.lc.ifc.units.get(self.pos) {
            match u.kind {
                Kind::Block => break,
                Kind::Float => floats.push(NodeId(u.item)),
                Kind::OutOfFlow => self.lc.hand_out_of_flow(u, LogicalVec::new(Au::ZERO, block)),
                Kind::Open => self.lc.open.push(u.item),
                Kind::Close => {
                    self.lc.open.pop();
                    if self.lc.ifc.boxes[u.item as usize].cb {
                        self.lc.finish_cb(u.item);
                    }
                }
                _ => {}
            }
            self.pos += 1;
        }
        let oofs = self.lc.out.out_of_flow.split_off(before);
        (floats, oofs)
    }

    /// The fragments and positioned boxes made outside `lines` (by `skip_lines`), to hand on.
    pub(crate) fn take_made(&mut self) -> LinesResult {
        std::mem::replace(&mut self.lc.out, LinesResult::empty(Au::ZERO))
    }

    /// Lay out the lines up to the next block-level box (or the end) from block offset
    /// `start`: what they make (the positioned boxes of positioned inline boxes that end in
    /// them too).
    pub(crate) fn lines(&mut self, start: Au, first_formatted: bool, env: &mut InlineEnv) -> LinesResult {
        let lc = &mut self.lc;
        // What `skip_lines` made stays, ahead of these lines.
        lc.out.end = start;
        let wm = lc.space.writing_mode;
        let root = lc.ifc.root;
        // "Percentages: refers to block container's own inline-axis inner size" (§8.1).
        let indent_len = root.text_indent.length.resolve_or_zero(Some(lc.cw));
        let strut = lc.ifc.root_vm.a2 + lc.ifc.root_vm.d2;
        let n = lc.ifc.units.len();
        let mut pos = self.pos;
        let mut y = start;
        let mut first = first_formatted;
        let mut after_forced = self.after_forced;
        let mut deferred: Vec<usize> = Vec::new();
        if let Some(l) = lc.ifc.letter.filter(|l| pos <= l.open) {
            lc.ifc.letter = None;
            let indent = if indent_applies(&root, first, after_forced) { indent_len } else { Au::ZERO };
            y = lc.place_letter(l, pos, y, indent, env);
            pos = l.close + 1;
            // The first line's indentation went to the initial letter, its first content.
            first = false;
        }
        while pos < n && lc.ifc.units[pos].kind != Kind::Block {
            let indent = if indent_applies(&root, first, after_forced) { indent_len } else { Au::ZERO };
            let mut h_est = strut.max(Au::ZERO);
            let mut tries = 0;
            let (yb, end, forced, m, line_off) = loop {
                // "If a shortened line box is too small to contain any content, then the line
                // box is shifted downward (and its width recomputed) until either some content
                // fits or there are no more floats present" (CSS 2.2 §9.5).
                let mut yb = env.content_top + y;
                loop {
                    let (_, w, intrudes) = lc.opportunity(env, yb, h_est);
                    if !intrudes || lc.first_piece(pos) <= w - indent {
                        break;
                    }
                    match env.ctx.next_boundary(yb) {
                        Some(next) => yb = next,
                        None => break,
                    }
                }
                let snap = self.has_floats.then(|| env.ctx.snapshot());
                let children_len = lc.out.children.len();
                let floats_len = lc.floats.len();
                let deferred_len = deferred.len();
                lc.first_line = first;
                let (end, forced, content) = lc.scan(pos, yb, h_est, indent, env, &mut deferred);
                let (line_off, width, _) = lc.opportunity(env, yb, h_est);
                let last = forced || end >= n;
                let m = lc.measure(pos, end, line_off, width, indent, last, content);
                if !m.phantom && m.height > h_est && tries < 4 && !env.ctx.is_empty() {
                    // The line is taller than it was fitted for: "A line box is next to a
                    // float when there exists a vertical position ... at or below the top of
                    // the line box, ... at or above the bottom of the line box" (§9.5): fit it
                    // again over its real height when the floats there differ.
                    let (o2, w2, _) = lc.opportunity(env, yb, m.height);
                    if (o2, w2) != (line_off, width) {
                        if let Some(s) = snap {
                            env.ctx.rollback(s);
                        }
                        lc.out.children.truncate(children_len);
                        lc.floats.truncate(floats_len);
                        for &i in &lc.placed_now {
                            lc.ifc.units[i].flags &= !PLACED;
                        }
                        lc.placed_now.clear();
                        deferred.truncate(deferred_len);
                        h_est = m.height;
                        tries += 1;
                        continue;
                    }
                }
                break (yb, end, forced, m, line_off);
            };
            lc.placed_now.clear();
            let mut top = yb - env.content_top;
            // text-box-trim: "trim the block-start side of the first formatted line to the
            // corresponding text-box-edge metric of its root inline box"; the block-end side of
            // the last. A phantom line that holds it (an empty inline box with block-axis edges)
            // takes it with no effect.
            let over_start = over_is_block_start(wm);
            let (over_e, under_e) = self.root_edges;
            let over_trim = m.baseline - over_e;
            let under_trim = m.height - m.baseline - under_e;
            if let Some(i) = self.trim_start_at.filter(|&i| i < end) {
                self.trim_start_at = None;
                if !m.phantom && i >= pos {
                    top -= if over_start { over_trim } else { under_trim };
                }
            }
            let end_trim = match self.trim_end_at {
                Some(i) if !m.phantom && (pos..end).contains(&i) => if over_start { under_trim } else { over_trim },
                _ => Au::ZERO,
            };
            lc.emit(pos, end, &m, top, line_off + indent);
            if let Some(r) = lc.ranges.as_mut() {
                r.push((pos, end, m.phantom));
            }
            if !m.phantom {
                lc.out.lines += 1;
                let bl = top + if over_is_block_start(wm) { m.baseline } else { m.height - m.baseline };
                if lc.out.first_baseline.is_none() {
                    lc.out.first_baseline = Some(bl);
                }
                lc.out.last_baseline = Some(bl);
                y = top + m.height - end_trim;
                first = false;
            }
            after_forced = forced;
            // Floats that did not fit beside the line go below it.
            for i in std::mem::take(&mut deferred) {
                if !lc.ifc.units[i].has(PLACED) {
                    lc.place_float(i, env.content_top + y, env);
                }
            }
            lc.placed_now.clear();
            pos = end;
        }
        self.pos = pos;
        self.after_forced = after_forced;
        lc.out.end = y;
        std::mem::replace(&mut lc.out, LinesResult::empty(y))
    }

    /// At the end: positioned inline boxes not finished yet (none, when every box closes in
    /// the content) give their positioned boxes, into `r`.
    pub(crate) fn finish_into(&mut self, r: &mut LinesResult) {
        let mut rest: Vec<u32> = self.lc.cbs.keys().copied().collect();
        rest.sort_unstable();
        for b in rest {
            self.lc.finish_cb(b);
        }
        let out = std::mem::replace(&mut self.lc.out, LinesResult::empty(Au::ZERO));
        r.children.extend(out.children);
        r.out_of_flow.extend(out.out_of_flow);
        r.deep.extend(out.deep);
    }
}

impl LinesResult {
    fn empty(start: Au) -> Self {
        LinesResult {
            children: Vec::new(),
            end: start,
            first_baseline: None,
            last_baseline: None,
            out_of_flow: Vec::new(),
            deep: Vec::new(),
            lines: 0,
        }
    }
}

/// A run of text laid out on its own as a block (an anonymous block box around it: a flex
/// item, or a run handed to `layout_block_level`), with the border-box sizes a flex or grid
/// container imposes when it does.
pub(crate) fn layout_run_block<S: StyleSource>(
    tree: &BoxTree<S>,
    id: NodeId,
    space: &ConstraintSpace,
    inline: Option<Au>,
    block: Option<Au>,
) -> LayoutResult {
    let wm = space.writing_mode;
    let inline = inline.unwrap_or_else(|| match space.inline_sizing {
        InlineSizing::ShrinkToFit => intrinsic_sizes(tree, id, &[id]).shrink_to_fit(space.available_inline),
        InlineSizing::Stretch => space.available_inline,
    });
    let cs = ConstraintSpace {
        available_inline: inline,
        percentage_inline: Some(inline),
        inline_sizing: InlineSizing::Stretch,
        establishes_bfc: false,
        ..*space
    };
    let mut ctx = FloatContext::new();
    let mut env = InlineEnv { ctx: &mut ctx, content_ll: Au::ZERO, content_top: Au::ZERO };
    let r = layout_lines(tree, id, &[id], &cs, Au::ZERO, true, &mut env);
    tree.node(id).out_of_flow.borrow_mut().clear();
    let fragment = Fragment {
        node: id,
        writing_mode: wm,
        size: LogicalSize::new(inline, block.unwrap_or(r.end)),
        border: LogicalSides::all(Au::ZERO),
        padding: LogicalSides::all(Au::ZERO),
        children: r.children.into_iter().map(|(_, c)| c).collect(),
        first_baseline: r.first_baseline,
        last_baseline: r.last_baseline,
    };
    LayoutResult {
        fragment: Arc::new(fragment),
        margin: LogicalSides::all(Au::ZERO),
        start_margin: CollapsedMargin::ZERO,
        end_margin: CollapsedMargin::ZERO,
        collapses_through: r.lines == 0,
    }
}
