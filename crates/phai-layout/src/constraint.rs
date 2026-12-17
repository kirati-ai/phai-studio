//! The constraint space: everything a box's layout depends on from outside the box.
//!
//! A box laid out twice under equal constraint spaces, with no change inside it, gives the
//! same result; that is what lets the cache (`cache.rs`) return the kept result. So anything
//! the containing block passes down must be in here, and nothing else.

use crate::geom::{Au, PhysicalSize, WritingMode};

/// How a box's `auto` inline size is found.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum InlineSizing {
    /// Fill the available space (block-level boxes in normal flow, CSS 2.2 §10.3.3).
    #[default]
    Stretch,
    /// Shrink to fit (floats §10.3.5, absolutely positioned boxes §10.3.7,
    /// inline-blocks §10.3.9): min(max-content, max(min-content, available)).
    ShrinkToFit,
}

/// The constraints a box is laid out under. Sizes are in the containing block's writing mode.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ConstraintSpace {
    /// The containing block's writing mode: the axes the sizes below are measured in.
    pub writing_mode: WritingMode,
    /// The inline size there is to fill (the containing block's content inline size in block
    /// flow).
    pub available_inline: Au,
    /// The block size there is to fill, when it is definite (css-sizing-3 §2: "definite").
    pub available_block: Option<Au>,
    /// What percentages of the inline axis resolve against (CSS 2.2 §10.2: the containing
    /// block's width in horizontal writing); `None` when it is not known.
    pub percentage_inline: Option<Au>,
    /// What percentages of the block axis resolve against; `None` when the containing
    /// block's block size depends on content, which makes a percentage height behave as
    /// `auto` (CSS 2.2 §10.5).
    pub percentage_block: Option<Au>,
    pub inline_sizing: InlineSizing,
    /// The parent requires the box to establish an independent formatting context (the root
    /// element, flex and grid items, floats...), whatever its own style says.
    pub establishes_bfc: bool,
    /// (block-start, block-end): the box is in flow in a parent that has no border or padding on
    /// that side and is not an independent formatting context, so a `stretch` block size treats
    /// that margin as zero (css-sizing-3 "Stretch-fit Sizing").
    pub stretch_margins_adjoin: (bool, bool),
    /// The initial containing block (the viewport), for orthogonal flows whose available
    /// inline size is not otherwise definite (css-writing-modes-4 §7.3).
    pub initial_containing_block: PhysicalSize,
    /// (start, end): an ancestor's `text-box-trim` reaches this box: trim the block-start side
    /// of its first formatted line, the block-end side of its last (css-inline-3 §4.2: "If
    /// there is no such line, or if there is intervening non-zero padding or borders, there is
    /// no effect"; the first formatted line of a block container with block-level content "is
    /// the first formatted line of its first in-flow block-level child", css-pseudo-4 §2.3).
    pub trim: (bool, bool),
}

impl ConstraintSpace {
    /// The space for a box whose containing block has content size `inline` x `block`
    /// (block `None` when indefinite), in `writing_mode`.
    pub fn new(writing_mode: WritingMode, inline: Au, block: Option<Au>, icb: PhysicalSize) -> Self {
        ConstraintSpace {
            writing_mode,
            available_inline: inline,
            available_block: block,
            percentage_inline: Some(inline),
            percentage_block: block,
            inline_sizing: InlineSizing::Stretch,
            establishes_bfc: false,
            stretch_margins_adjoin: (false, false),
            initial_containing_block: icb,
            trim: (false, false),
        }
    }

    /// The initial containing block's extent along this space's block axis: the fallback
    /// available inline size of an orthogonal flow (css-writing-modes-4 §7.3).
    pub fn icb_block_extent(&self) -> Au {
        if self.writing_mode.is_vertical() {
            self.initial_containing_block.width
        } else {
            self.initial_containing_block.height
        }
    }
}
