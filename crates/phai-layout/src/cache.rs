//! The layout cache: each box keeps its last few results, each with the constraint space and
//! the imposed size (`SizeOverride`, from a flex or grid container) it was laid out under,
//! and its intrinsic sizes.
//!
//! A change to a box (its style, its content, its children) clears the cache of that box and
//! of each ancestor, since an ancestor's size may depend on it: O(depth) per change
//! (`BoxTree::mark_dirty`). A box whose cache holds an equal key is not laid out again.
//!
//! Why more than one entry: a flex container lays an item out more than once (to measure it,
//! then at its final size), and its own parent may do the same to it; with one entry per box
//! each pass would push out the other and a box nested d flex containers deep would be laid
//! out 2^d times. With a few entries both passes hit. The number is bounded (`ENTRIES`, least
//! recently used goes first), so memory stays bounded by the number of boxes, and a box removed
//! from the tree gives its slot (and its entries) back.

use std::cell::{Cell, RefCell};

use crate::block::{LayoutResult, SizeOverride};
use crate::constraint::ConstraintSpace;
use crate::positioned::OutOfFlow;
use crate::sizing::IntrinsicSizes;

/// Entries kept per box.
pub(crate) const ENTRIES: usize = 4;

type Key = (ConstraintSpace, SizeOverride);

#[derive(Debug, Default)]
pub(crate) struct LayoutCache {
    /// Most recently used first; at most `ENTRIES`. Each result keeps the out-of-flow boxes its
    /// layout handed up (the box's `out_of_flow` in the tree): a hit puts them back, so a box
    /// taken from the cache hands up the static positions of the layout it gives, not those
    /// of whichever layout ran last.
    layout: RefCell<Vec<(Key, LayoutResult, Vec<OutOfFlow>)>>,
    intrinsic: Cell<Option<IntrinsicSizes>>,
}

impl LayoutCache {
    /// The kept result laid out under an equal space with no imposed size; `out_of_flow` (the
    /// box's own, in the tree) is set to what that layout handed up.
    pub(crate) fn get(&self, space: &ConstraintSpace, out_of_flow: &RefCell<Vec<OutOfFlow>>) -> Option<LayoutResult> {
        self.get_with(space, &SizeOverride::NONE, out_of_flow)
    }

    /// Keep a result with what its layout left in `out_of_flow`.
    pub(crate) fn store(&self, space: ConstraintSpace, result: LayoutResult, out_of_flow: &RefCell<Vec<OutOfFlow>>) {
        self.store_with(space, SizeOverride::NONE, result, out_of_flow)
    }

    /// The kept result laid out under an equal space and imposed size; a hit becomes the most
    /// recently used.
    pub(crate) fn get_with(
        &self,
        space: &ConstraintSpace,
        ov: &SizeOverride,
        out_of_flow: &RefCell<Vec<OutOfFlow>>,
    ) -> Option<LayoutResult> {
        let mut v = self.layout.borrow_mut();
        let pos = v.iter().position(|((s, o), _, _)| s == space && o == ov)?;
        let entry = v.remove(pos);
        let result = entry.1.clone();
        if *out_of_flow.borrow() != entry.2 {
            *out_of_flow.borrow_mut() = entry.2.clone();
        }
        v.insert(0, entry);
        Some(result)
    }

    pub(crate) fn store_with(
        &self,
        space: ConstraintSpace,
        ov: SizeOverride,
        result: LayoutResult,
        out_of_flow: &RefCell<Vec<OutOfFlow>>,
    ) {
        let mut v = self.layout.borrow_mut();
        if let Some(pos) = v.iter().position(|((s, o), _, _)| *s == space && *o == ov) {
            v.remove(pos);
        }
        v.insert(0, ((space, ov), result, out_of_flow.borrow().clone()));
        v.truncate(ENTRIES);
    }

    /// Whether a result laid out under an equal space and imposed size is kept (nothing moves).
    pub(crate) fn has(&self, space: &ConstraintSpace, ov: &SizeOverride) -> bool {
        self.layout.borrow().iter().any(|((s, o), _, _)| s == space && o == ov)
    }

    pub(crate) fn intrinsic(&self) -> Option<IntrinsicSizes> {
        self.intrinsic.get()
    }

    pub(crate) fn store_intrinsic(&self, sizes: IntrinsicSizes) {
        self.intrinsic.set(Some(sizes));
    }

    /// Forget everything kept (the box changed).
    pub(crate) fn clear(&self) {
        self.layout.borrow_mut().clear();
        self.intrinsic.set(None);
    }

    /// True when no layout result is kept.
    pub(crate) fn is_empty(&self) -> bool {
        self.layout.borrow().is_empty()
    }
}
