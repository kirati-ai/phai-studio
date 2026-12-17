//! Floats (CSS 2.2 §9.5, §9.5.1 the rules of `float`, §9.5.2 `clear`) and where boxes sit in
//! their block formatting context while block flow places them.
//!
//! Each block formatting context has one `FloatContext`: the floats placed in it so far, kept
//! as bands along the block axis. A band runs from its key to the next key and says how far
//! the left floats reach in (their furthest line-right margin edge) and how far the right
//! floats reach in (their furthest line-left margin edge). Coordinates are line-relative
//! (css-writing-modes-4 §6.3): `float: left` and `right` are line-left and line-right in
//! every writing mode, so a nested box of the other `direction` shares the same bands; the
//! block coordinate runs along the BFC's block axis from its content box's block-start edge.
//!
//! What it costs: placing a float or asking for the space at a block position finds the band
//! by a search in a `BTreeMap` (O(log n)) and then visits only the bands the box spans; a float
//! adds at most two bands. Nothing rescans all floats. Every change is written to an undo log,
//! so block flow can lay a box out, look at the result (clearance, §9.5.2) and take back the
//! floats that layout placed: O(changes undone).
//!
//! A float met while its parent's position in the BFC is not known yet (the parent's top
//! margin may still collapse with a later child's, §8.3.1) waits in `pending` and is placed
//! once some box resolves the position (`FloatContext::resolve`): "the float is positioned as
//! if it had an otherwise empty anonymous block parent taking part in the flow" (§9.5.1 rule 4).

use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

use crate::block::CollapsedMargin;
use crate::geom::{Au, Direction, LogicalVec, WritingMode};
use crate::style::{Clear, Float};
use crate::tree::NodeId;

/// A float's line-relative side.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FloatSide {
    Left,
    Right,
}

/// Line-left is the inline-start side exactly when the direction is ltr (css-writing-modes-4
/// §6.3, in every writing mode, sideways-lr included as `geom` maps it).
pub(crate) fn line_left_is_start(wm: WritingMode) -> bool {
    wm.direction == Direction::Ltr
}

/// The side a float goes to in a containing block of writing mode `cb_wm` ("left: the element
/// generates a block box that is floated to the left", §9.5.1; css-logical-1 §2.3 for
/// inline-start and inline-end, which follow the containing block's direction).
pub fn float_side(float: Float, cb_wm: WritingMode) -> Option<FloatSide> {
    let ltr = line_left_is_start(cb_wm);
    match float {
        Float::None => None,
        Float::Left => Some(FloatSide::Left),
        Float::Right => Some(FloatSide::Right),
        Float::InlineStart => Some(if ltr { FloatSide::Left } else { FloatSide::Right }),
        Float::InlineEnd => Some(if ltr { FloatSide::Right } else { FloatSide::Left }),
    }
}

/// Which sides `clear` clears, (left, right), in a containing block of writing mode `cb_wm`
/// (§9.5.2; css-logical-1 §2.3).
pub fn clear_sides(clear: Clear, cb_wm: WritingMode) -> (bool, bool) {
    let ltr = line_left_is_start(cb_wm);
    match clear {
        Clear::None => (false, false),
        Clear::Left => (true, false),
        Clear::Right => (false, true),
        Clear::Both => (true, true),
        Clear::InlineStart => (ltr, !ltr),
        Clear::InlineEnd => (!ltr, ltr),
    }
}

/// One band: how far the floats reach into the line from each side. `left` is `Au::MIN` and
/// `right` is `Au::MAX` where there are none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Band {
    left: Au,
    right: Au,
}

const OPEN: Band = Band { left: Au::MIN, right: Au::MAX };

#[derive(Clone, Copy, Debug)]
enum Undo {
    Inserted(Au),
    Changed(Au, Band),
}

/// Where a float's margin box was put: its line-left edge and its block-start edge, in the
/// BFC's line-relative coordinates.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PlacedFloat {
    pub line_left: Au,
    pub block: Au,
}

/// What placing a float needs to know.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FloatRequest {
    pub side: FloatSide,
    /// The margin box's inline and block sizes.
    pub inline_size: Au,
    pub block_size: Au,
    /// The containing block's content box: its line-left edge and inline size in the BFC.
    pub cb_line_left: Au,
    pub cb_inline: Au,
    /// `clear` on the float itself (§9.5.2 rule 10): (left, right).
    pub clear: (bool, bool),
}

/// A float waiting for its parent's position in the BFC (see the module's comment).
#[derive(Clone, Debug)]
pub(crate) struct PendingFloat {
    /// The box whose fragment's children hold the float at the end of `path`.
    pub owner: NodeId,
    /// Child indices from `owner`'s fragment down to the float.
    pub path: Vec<u32>,
    pub request: FloatRequest,
    /// The containing block's direction, to turn the line-relative place into its inline
    /// offset.
    pub cb_ltr: bool,
    /// The float's margin at its containing block's inline-start and block-start sides.
    pub margin_inline_start: Au,
    pub margin_block_start: Au,
    /// Its relative offset (§9.4.3), added after it is placed.
    pub relative: LogicalVec,
    /// Once placed: where, and the block position its parent's content box starts at (the
    /// position the pending floats were resolved at).
    pub placed: Option<(PlacedFloat, Au)>,
}

impl PendingFloat {
    /// The float's border-box offset in its containing block, in the containing block's
    /// logical coordinates (inline from its inline-start content edge, block from its
    /// block-start content edge).
    pub fn offset(&self) -> Option<(Au, Au)> {
        let (p, top) = self.placed?;
        Some(float_offset(p, top, &self.request, self.cb_ltr, self.margin_inline_start, self.margin_block_start))
    }
}

/// The border-box offset of a float placed at `p` in a containing block whose content box
/// starts at block position `cb_top`.
pub(crate) fn float_offset(
    p: PlacedFloat,
    cb_top: Au,
    req: &FloatRequest,
    cb_ltr: bool,
    margin_inline_start: Au,
    margin_block_start: Au,
) -> (Au, Au) {
    let margin_box_start = if cb_ltr {
        p.line_left - req.cb_line_left
    } else {
        req.cb_line_left + req.cb_inline - (p.line_left + req.inline_size)
    };
    (margin_box_start + margin_inline_start, p.block - cb_top + margin_block_start)
}

/// The floats of one block formatting context.
#[derive(Debug, Default)]
pub struct FloatContext {
    bands: BTreeMap<Au, Band>,
    undo: Vec<Undo>,
    /// The highest outer top a new float may have (§9.5.1 rule 5: "The outer top of a floating
    /// box may not be higher than the outer top of any ... floated box generated by an element
    /// earlier in the source document").
    last_top: Option<Au>,
    /// The lowest bottom outer edge of the left and of the right floats.
    left_bottom: Option<Au>,
    right_bottom: Option<Au>,
    /// Floats placed or queued so far: grows only (taken back by `rollback`).
    added: u64,
    pub(crate) pending: Vec<PendingFloat>,
    /// The lowest block-end edge of the initial letters placed (css-inline-3 §7.6: a paragraph
    /// with an initial letter starts below the earlier ones').
    letters_bottom: Option<Au>,
}

/// A point to come back to (`FloatContext::rollback`).
#[derive(Debug)]
pub(crate) struct Snapshot {
    undo_len: usize,
    last_top: Option<Au>,
    left_bottom: Option<Au>,
    right_bottom: Option<Au>,
    added: u64,
    pending: Vec<PendingFloat>,
    letters_bottom: Option<Au>,
}

impl FloatContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// No float placed or waiting.
    pub fn is_empty(&self) -> bool {
        self.added == 0
    }

    /// How many floats have been placed or queued: a box's layout added floats when this
    /// changed across it.
    pub fn added(&self) -> u64 {
        self.added
    }

    /// The number of bands (for tests of the cost).
    pub fn band_count(&self) -> usize {
        self.bands.len()
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        Snapshot {
            undo_len: self.undo.len(),
            last_top: self.last_top,
            left_bottom: self.left_bottom,
            right_bottom: self.right_bottom,
            added: self.added,
            pending: self.pending.clone(),
            letters_bottom: self.letters_bottom,
        }
    }

    /// Take back everything done since `s`.
    pub(crate) fn rollback(&mut self, s: Snapshot) {
        while self.undo.len() > s.undo_len {
            match self.undo.pop().unwrap() {
                Undo::Inserted(k) => {
                    self.bands.remove(&k);
                }
                Undo::Changed(k, b) => {
                    self.bands.insert(k, b);
                }
            }
        }
        self.last_top = s.last_top;
        self.left_bottom = s.left_bottom;
        self.right_bottom = s.right_bottom;
        self.added = s.added;
        self.pending = s.pending;
        self.letters_bottom = s.letters_bottom;
    }

    /// The block-end edge of the lowest initial letter placed so far.
    pub(crate) fn letters_bottom(&self) -> Option<Au> {
        self.letters_bottom
    }

    /// Place an initial letter's exclusion as a float at the line's start side (css-inline-3
    /// §7.5: "the initial letter is ... excluded from the line's content" for the lines it
    /// spans), and keep its block-end edge.
    pub(crate) fn place_letter(&mut self, req: &FloatRequest, floor: Au) -> PlacedFloat {
        // It is no float: the floats' rule 5 ("may not be higher than the outer top of any
        // ... floated box generated by an element earlier") does not hold it, nor do later
        // floats look at its top.
        let last_top = self.last_top.take();
        let p = self.place(req, floor);
        self.last_top = last_top;
        let bottom = p.block + req.block_size;
        self.letters_bottom = Some(self.letters_bottom.map_or(bottom, |b| b.max(bottom)));
        p
    }

    /// The band in force at `y`.
    fn band_at(&self, y: Au) -> Band {
        self.bands.range(..=y).next_back().map_or(OPEN, |(_, b)| *b)
    }

    /// How far the floats reach in over the block range [y0, y1) (at least the band at y0):
    /// (the left floats' furthest right edge, the right floats' furthest left edge).
    pub fn edges(&self, y0: Au, y1: Au) -> (Au, Au) {
        let b = self.band_at(y0);
        let (mut l, mut r) = (b.left, b.right);
        if y1 > y0 {
            for (_, b) in self.bands.range((Excluded(y0), Excluded(y1))) {
                l = l.max(b.left);
                r = r.min(b.right);
            }
        }
        (l, r)
    }

    /// The next block position below `y` where the floats change.
    pub fn next_boundary(&self, y: Au) -> Option<Au> {
        self.bands.range((Excluded(y), Unbounded)).next().map(|(k, _)| *k)
    }

    /// The space left in a containing block's content box [cb_ll, cb_ll + cb_inline) over
    /// [y0, y1): (line-left edge, line-right edge, whether any float reaches into it).
    pub fn opportunity(&self, y0: Au, y1: Au, cb_ll: Au, cb_inline: Au) -> (Au, Au, bool) {
        let (l, r) = self.edges(y0, y1);
        let cb_lr = cb_ll + cb_inline;
        let intrudes = l > cb_ll || r < cb_lr;
        (l.max(cb_ll), r.min(cb_lr), intrudes)
    }

    fn split(&mut self, k: Au) {
        if !self.bands.contains_key(&k) {
            let v = self.band_at(k);
            self.bands.insert(k, v);
            self.undo.push(Undo::Inserted(k));
        }
    }

    fn exclude(&mut self, side: FloatSide, top: Au, bottom: Au, edge: Au) {
        // "floats with zero outer height or negative outer height do not shorten line boxes"
        // (§9.5): they take no band.
        if bottom <= top {
            return;
        }
        self.split(top);
        self.split(bottom);
        let keys: Vec<Au> = self.bands.range(top..bottom).map(|(k, _)| *k).collect();
        for k in keys {
            let b = self.bands.get_mut(&k).unwrap();
            let old = *b;
            match side {
                FloatSide::Left => b.left = b.left.max(edge),
                FloatSide::Right => b.right = b.right.min(edge),
            }
            if *b != old {
                self.undo.push(Undo::Changed(k, old));
            }
        }
    }

    /// The lowest bottom outer edge among the floats `clear` names: (left, right).
    pub fn clearance_floor(&self, sides: (bool, bool)) -> Option<Au> {
        let l = if sides.0 { self.left_bottom } else { None };
        let r = if sides.1 { self.right_bottom } else { None };
        match (l, r) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }

    /// The lowest bottom margin edge of any float (§10.6.7: a BFC root's auto height includes
    /// "those edges").
    pub fn max_bottom(&self) -> Option<Au> {
        self.clearance_floor((true, true))
    }

    /// Place a float whose outer top may not be above `floor` (§9.5.1 rules 4, 6 and 7 give the
    /// floor; rule 5 and rule 10 are applied here). Rules 1-3 and 7: inside the containing
    /// block, beside earlier floats, and "A left-floating box that has another left-floating
    /// box to its left may not have its right outer edge to the right of its containing
    /// block's right edge"; rule 8 "as high as possible", rule 9 "as far to the left as
    /// possible" (for a left float).
    pub fn place(&mut self, req: &FloatRequest, floor: Au) -> PlacedFloat {
        let mut y = floor;
        if let Some(t) = self.last_top {
            y = y.max(t);
        }
        if let Some(c) = self.clearance_floor(req.clear) {
            // Rule 10: "The top outer edge of the float must be below the bottom outer edge of
            // all earlier left-floating boxes (in the case of 'clear: left')..."
            y = y.max(c);
        }
        let probe = req.block_size.max(Au(1));
        let line_left = loop {
            let (lo, hi, intrudes) = self.opportunity(y, y + probe, req.cb_line_left, req.cb_inline);
            // "If there is not enough horizontal room for the float, it is shifted downward
            // until either it fits or there are no more floats present." (§9.5)
            if !intrudes || hi - lo >= req.inline_size {
                break match req.side {
                    FloatSide::Left => lo,
                    FloatSide::Right => hi - req.inline_size,
                };
            }
            match self.next_boundary(y) {
                Some(next) => y = next,
                None => {
                    break match req.side {
                        FloatSide::Left => req.cb_line_left,
                        FloatSide::Right => req.cb_line_left + req.cb_inline - req.inline_size,
                    }
                }
            }
        };
        let bottom = y + req.block_size;
        match req.side {
            FloatSide::Left => {
                self.exclude(FloatSide::Left, y, bottom, line_left + req.inline_size);
                self.left_bottom = Some(self.left_bottom.map_or(bottom, |b| b.max(bottom)));
            }
            FloatSide::Right => {
                self.exclude(FloatSide::Right, y, bottom, line_left);
                self.right_bottom = Some(self.right_bottom.map_or(bottom, |b| b.max(bottom)));
            }
        }
        self.last_top = Some(y);
        self.added += 1;
        PlacedFloat { line_left, block: y }
    }

    /// Queue a float until its parent's position is known.
    pub(crate) fn queue(&mut self, p: PendingFloat) {
        self.added += 1;
        self.pending.push(p);
    }

    /// Whether floats are waiting.
    pub(crate) fn has_unplaced(&self) -> bool {
        self.pending.iter().any(|p| p.placed.is_none())
    }

    /// The position the waiting floats' parents start at is now known: place them there, in
    /// order.
    pub(crate) fn resolve(&mut self, at: Au) {
        for i in 0..self.pending.len() {
            if self.pending[i].placed.is_none() {
                let req = self.pending[i].request;
                let p = self.place(&req, at);
                // `place` counted it again; it was counted when queued.
                self.added -= 1;
                self.pending[i].placed = Some((p, at));
            }
        }
    }
}

/// Where a box's border box starts in its BFC's block axis, as its parent knows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BlockPos {
    /// At `cursor` plus the margins `strut` collapsed with the box's own collapsed block-start
    /// margin, which is known once the box is laid out.
    Pending { cursor: Au, strut: CollapsedMargin },
    /// Exactly here (the box has clearance, §9.5.2, or its margins were resolved outside it).
    Fixed(Au),
}

impl BlockPos {
    /// The border box's block-start edge for a box whose collapsed start margin is `start`.
    pub fn border_top(self, start: CollapsedMargin) -> Au {
        match self {
            BlockPos::Pending { cursor, strut } => cursor + strut.adjoin(start).resolve(),
            BlockPos::Fixed(t) => t,
        }
    }
}

/// What a box in block flow is told about its BFC by its parent.
pub(crate) struct FlowEnv<'a> {
    pub ctx: &'a mut FloatContext,
    /// The containing block's content box: line-left edge and inline size, in the BFC.
    pub cb_line_left: Au,
    pub cb_inline: Au,
    pub pos: BlockPos,
}
