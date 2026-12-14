//! The layout cache: each box keeps its last result and the constraint space it was laid out
//! under, and its intrinsic sizes.
//!
//! A change to a box (its style, its content, its children) clears the cache of that box and
//! of each ancestor, since an ancestor's size may depend on it: O(depth) per change
//! (`BoxTree::mark_dirty`). A box whose cache is kept and whose constraint space is equal is
//! not laid out again. One entry per box: the memory is bounded by the number of boxes, and a
//! box removed from the tree gives its slot (and its entry) back.

use std::cell::{Cell, RefCell};

use crate::block::LayoutResult;
use crate::constraint::ConstraintSpace;
use crate::sizing::IntrinsicSizes;

#[derive(Debug, Default)]
pub(crate) struct LayoutCache {
    layout: RefCell<Option<(ConstraintSpace, LayoutResult)>>,
    intrinsic: Cell<Option<IntrinsicSizes>>,
}

impl LayoutCache {
    /// The kept result, when it was laid out under an equal space.
    pub(crate) fn get(&self, space: &ConstraintSpace) -> Option<LayoutResult> {
        match &*self.layout.borrow() {
            Some((kept, result)) if kept == space => Some(result.clone()),
            _ => None,
        }
    }

    pub(crate) fn store(&self, space: ConstraintSpace, result: LayoutResult) {
        *self.layout.borrow_mut() = Some((space, result));
    }

    pub(crate) fn intrinsic(&self) -> Option<IntrinsicSizes> {
        self.intrinsic.get()
    }

    pub(crate) fn store_intrinsic(&self, sizes: IntrinsicSizes) {
        self.intrinsic.set(Some(sizes));
    }

    /// Forget everything kept (the box changed).
    pub(crate) fn clear(&self) {
        *self.layout.borrow_mut() = None;
        self.intrinsic.set(None);
    }

    /// True when no layout result is kept.
    pub(crate) fn is_empty(&self) -> bool {
        self.layout.borrow().is_none()
    }
}
