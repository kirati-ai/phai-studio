//! The result of layout: a tree of fragments.
//!
//! A fragment knows its own size; where it sits is kept by its parent (`ChildFragment`), so
//! a fragment kept in the cache can be placed again somewhere else without being copied.
//! Fragments are shared with `Arc`: a parent laid out again takes its unchanged children's
//! fragments as they are.

use std::sync::Arc;

use crate::geom::{Au, LogicalRect, LogicalSides, LogicalSize, LogicalVec, PhysicalRect, PhysicalSides, WritingMode};
use crate::tree::NodeId;

/// One box's fragment. Sizes and sides are in the box's own writing mode.
#[derive(Clone, PartialEq, Debug)]
pub struct Fragment {
    pub node: NodeId,
    pub writing_mode: WritingMode,
    /// The border box.
    pub size: LogicalSize,
    pub border: LogicalSides<Au>,
    pub padding: LogicalSides<Au>,
    pub children: Vec<ChildFragment>,
    /// The first and last baselines, from the border box's block-start edge (css-align-3
    /// §9.1: a block container's are those of its first and last in-flow line boxes).
    pub first_baseline: Option<Au>,
    pub last_baseline: Option<Au>,
}

/// Dropping a fragment drops its children: a chain as deep as the tree. Done with a list
/// instead of recursion, so a fragment tree of any depth drops on any stack (stack.rs).
impl Drop for Fragment {
    fn drop(&mut self) {
        if self.children.is_empty() {
            return;
        }
        let mut pending: Vec<Arc<Fragment>> = self.children.drain(..).map(|c| c.fragment).collect();
        while let Some(f) = pending.pop() {
            // Shared elsewhere (a cache, another parent): only the count goes down.
            if let Ok(mut f) = Arc::try_unwrap(f) {
                pending.extend(f.children.drain(..).map(|c| c.fragment));
            }
        }
    }
}

/// A fragment placed in its parent.
#[derive(Clone, PartialEq, Debug)]
pub struct ChildFragment {
    /// The child's border-box start corner, relative to the parent's content-box start
    /// corner, in the parent's writing mode.
    pub offset: LogicalVec,
    pub fragment: Arc<Fragment>,
    /// The used margins (before collapsing), in the parent's writing mode.
    pub margin: LogicalSides<Au>,
    /// False for a float or a positioned box placed at its static position by the hook in
    /// block flow (floats and positioned layout are not written yet).
    pub in_flow: bool,
}

impl Fragment {
    /// The border-box size measured in `wm`'s axes.
    pub fn size_in(&self, wm: WritingMode) -> LogicalSize {
        self.size.convert(self.writing_mode, wm)
    }

    /// The content-box size, in the box's own writing mode.
    pub fn content_size(&self) -> LogicalSize {
        LogicalSize::new(
            (self.size.inline - self.border.inline_sum() - self.padding.inline_sum()).non_negative(),
            (self.size.block - self.border.block_sum() - self.padding.block_sum()).non_negative(),
        )
    }

    /// Border plus padding, by physical side.
    pub fn physical_border_padding(&self) -> PhysicalSides<Au> {
        let b = self.border.to_physical(self.writing_mode);
        let p = self.padding.to_physical(self.writing_mode);
        PhysicalSides::new(b.top + p.top, b.right + p.right, b.bottom + p.bottom, b.left + p.left)
    }
}

/// A box's place on the page, in physical coordinates from the top-left of the initial
/// containing block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PhysicalBox {
    pub node: NodeId,
    pub border_box: PhysicalRect,
    pub content_box: PhysicalRect,
    /// Nesting depth below the starting fragment (0 for it).
    pub depth: u32,
}

/// Every box under `root` (included) with its physical rectangles. `parent_wm` and
/// `container` are the writing mode and the physical content box of the box `root` sits in.
/// Walks with its own stack, so a deep tree does not use the thread's stack; linear in the
/// number of fragments.
pub fn physical_boxes(root: &ChildFragment, parent_wm: WritingMode, container: PhysicalRect) -> Vec<PhysicalBox> {
    let mut out = Vec::new();
    let mut stack: Vec<(&ChildFragment, WritingMode, PhysicalRect, u32)> = vec![(root, parent_wm, container, 0)];
    while let Some((child, wm, cont, depth)) = stack.pop() {
        let frag = &child.fragment;
        let rect = LogicalRect::new(child.offset, frag.size_in(wm)).to_physical(wm, cont.size).translate(cont.origin);
        let content = rect.deflate(&frag.physical_border_padding());
        out.push(PhysicalBox { node: frag.node, border_box: rect, content_box: content, depth });
        // Pushed in reverse so that boxes come out in tree order.
        for c in frag.children.iter().rev() {
            stack.push((c, frag.writing_mode, content, depth + 1));
        }
    }
    out
}
