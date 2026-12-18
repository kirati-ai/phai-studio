//! The box tree: an arena of boxes, each with its style, its kind and its children.
//!
//! Boxes are addressed by `NodeId` (an index), so the tree has no reference cycles and a
//! box's data sits in one `Vec`. A removed subtree gives its slots back to a free list that
//! the next `add` takes from, so a long session that adds and removes boxes does not grow.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use crate::cache::LayoutCache;
use crate::geom::Au;
use crate::positioned::OutOfFlow;
use crate::style::{DisplayBox, StyleSource, Style};

/// A box's index in its `BoxTree`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NodeId(pub u32);

impl NodeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A run of text measured by someone else (text shaping is ล5's): until inline layout is
/// written, a text box is laid out as one line box of these sizes, in its parent's writing
/// mode.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct TextMetrics {
    /// The widest unbreakable piece (min-content, css-sizing-3 §2).
    pub min_inline: Au,
    /// The whole run on one line (max-content).
    pub max_inline: Au,
    /// The line's block size.
    pub block: Au,
    /// The baseline, from the line's block-start edge.
    pub baseline: Au,
}

/// A replaced element's natural size and ratio (css-images-3 §4.1: "natural dimensions"),
/// physical. Any of them may be missing.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct NaturalSize {
    pub width: Option<Au>,
    pub height: Option<Au>,
    /// Width divided by height.
    pub ratio: Option<f32>,
}

impl NaturalSize {
    pub fn px(width: i32, height: i32) -> Self {
        NaturalSize { width: Some(Au::from_px(width)), height: Some(Au::from_px(height)), ratio: None }
    }

    /// A `ratio` that says there is none, even with a natural width and height (a size-contained
    /// replaced box, `BoxTree::kind`).
    pub const NO_RATIO: f32 = f32::NAN;

    /// The natural ratio: given, or from the natural width and height (css-images-3 §4.1);
    /// none when `ratio` is `NO_RATIO`.
    pub fn effective_ratio(&self) -> Option<f32> {
        if self.ratio.is_some_and(|r| r.is_nan()) {
            return None;
        }
        self.ratio.or(match (self.width, self.height) {
            (Some(w), Some(h)) if w.0 > 0 && h.0 > 0 => Some(w.0 as f32 / h.0 as f32),
            _ => None,
        })
    }
}

/// What kind of box a node is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NodeKind {
    /// A box with children (a block container, or a box whose inner display layout lays out as
    /// a block container until its formatting context is written).
    Container,
    /// Text, measured already.
    Text(TextMetrics),
    /// A replaced element (an image, a video...).
    Replaced(NaturalSize),
    /// A run of text to be shaped and broken into lines (inline layout, inline.rs): its
    /// string is the node's `text` (`BoxTree::add_text_run`), its style the text's computed
    /// style (the parent's inherited properties).
    Run,
}

/// One box.
#[derive(Debug)]
pub struct Node<S> {
    pub(crate) style: S,
    pub(crate) kind: NodeKind,
    pub(crate) parent: Option<NodeId>,
    pub(crate) children: Vec<NodeId>,
    pub(crate) cache: LayoutCache,
    /// The absolutely positioned and fixed boxes under this one whose containing block is
    /// above it, as its last layout found them (positioned.rs): kept beside the cached
    /// result, so a box taken from the cache still hands them up.
    pub(crate) out_of_flow: RefCell<Vec<OutOfFlow>>,
    /// The last layout of this box put no float into a float context it shares with its
    /// parent (float.rs).
    pub(crate) float_free: Cell<bool>,
    /// The cached results may be taken: the last layout of this box was `float_free`, and no
    /// layout since the results were kept wrote side data they do not hold. Each kept result
    /// carries the out-of-flow boxes of its own layout, which a hit puts back into
    /// `out_of_flow` (cache.rs).
    pub(crate) reusable: Cell<bool>,
    /// A `NodeKind::Run`'s text.
    pub(crate) text: Option<Arc<str>>,
    /// The host lays out what is inside this box (host.rs).
    pub(crate) foreign: bool,
    /// While set, the box is sized as if it had no content (size containment, contain.rs):
    /// `box_children` gives none.
    pub(crate) as_if_empty: Cell<bool>,
    /// For an absolutely positioned box placed in block flow: the inline size of its
    /// static-position rectangle (css-position-3 §4.1, the content box of the block container
    /// it would have stood in, in that container's writing mode); `None` where alignment does
    /// not use one (a box among inline content). Written by block flow, read by positioned.rs.
    pub(crate) static_inline: Cell<Option<crate::geom::Au>>,
    /// Hidden by `position-visibility` in its last layout (positioned.rs).
    pub(crate) force_hidden: Cell<bool>,
}

/// The box tree.
#[derive(Debug)]
pub struct BoxTree<S: StyleSource = Style> {
    nodes: Vec<Option<Node<S>>>,
    free: Vec<u32>,
    /// How many boxes have been laid out (not taken from the cache) so far: for tests and
    /// for measuring.
    pub(crate) layouts_done: Cell<u64>,
    /// Some box has kept a result (cache.rs) since the tree was made: until then there is
    /// nothing for `mark_dirty` to clear, and a tree built from the top down is built in time
    /// linear in its size, however deep.
    pub(crate) kept_any: Cell<bool>,
    /// The initial containing block of the last layout (css-writing-modes-4 §7.3): a box
    /// written across its parent is sized in it when nothing else gives the room, its content
    /// sizes too, which have no constraint space of their own. A new one clears what was kept.
    icb: Cell<crate::geom::PhysicalSize>,
    /// Shapes text and finds where lines may break (text.rs); `SimpleShaper` until the host
    /// gives its own.
    pub(crate) shaper: crate::inline::ShaperBox,
    /// What each text fragment shows (inline.rs, `text_piece`).
    pub(crate) pieces: RefCell<crate::inline::PieceTable>,
    /// The host places the absolutely positioned foreign boxes among a block container's
    /// children itself (`set_host_places_out_of_flow`).
    host_places_out_of_flow: bool,
}

impl<S: StyleSource> Default for BoxTree<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: StyleSource> BoxTree<S> {
    pub fn new() -> Self {
        BoxTree {
            nodes: Vec::new(),
            free: Vec::new(),
            layouts_done: Cell::new(0),
            kept_any: Cell::new(false),
            icb: Cell::new(crate::geom::PhysicalSize::default()),
            shaper: crate::inline::ShaperBox::default(),
            pieces: RefCell::new(crate::inline::PieceTable::default()),
            host_places_out_of_flow: false,
        }
    }

    /// Add a box with no parent; returns its id. Takes a freed slot when there is one.
    pub fn add(&mut self, style: S, kind: NodeKind) -> NodeId {
        let node = Node {
            style,
            kind,
            parent: None,
            children: Vec::new(),
            cache: LayoutCache::default(),
            out_of_flow: RefCell::new(Vec::new()),
            float_free: Cell::new(true),
            reusable: Cell::new(true),
            text: None,
            foreign: false,
            as_if_empty: Cell::new(false),
            static_inline: Cell::new(None),
            force_hidden: Cell::new(false),
        };
        if let Some(i) = self.free.pop() {
            self.nodes[i as usize] = Some(node);
            NodeId(i)
        } else {
            let i = u32::try_from(self.nodes.len()).expect("more than 4 billion boxes");
            self.nodes.push(Some(node));
            NodeId(i)
        }
    }

    pub fn add_container(&mut self, style: S) -> NodeId {
        self.add(style, NodeKind::Container)
    }

    pub fn add_text(&mut self, style: S, metrics: TextMetrics) -> NodeId {
        self.add(style, NodeKind::Text(metrics))
    }

    pub fn add_replaced(&mut self, style: S, natural: NaturalSize) -> NodeId {
        self.add(style, NodeKind::Replaced(natural))
    }

    /// Add a box whose inside the host lays out (host.rs): layout sizes it from its style and
    /// asks the host for its content.
    pub fn add_foreign(&mut self, style: S) -> NodeId {
        let id = self.add(style, NodeKind::Container);
        self.node_mut(id).foreign = true;
        id
    }

    /// Make `id` a box whose inside the host lays out (host.rs), or not; a replaced box keeps
    /// its natural size for layout's rules about replaced elements.
    pub fn set_foreign(&mut self, id: NodeId, foreign: bool) {
        self.node_mut(id).foreign = foreign;
        self.mark_dirty(id);
    }

    /// Whether the host lays out the inside of `id` (host.rs).
    pub fn is_foreign(&self, id: NodeId) -> bool {
        self.node(id).foreign
    }

    /// Add a run of text (inline layout): `style` is the text's computed style, its parent's
    /// (CSS 2.2 §9.2.2.1), but for `inline.font`: the font its glyphs are drawn in (a fallback
    /// font, a smaller one for small capitals). The run's content area is that font's; what it
    /// adds to its line's height is its parent box's first available font's, unless
    /// `line-height` is `normal` (css-inline-3 §5.3). Text bigger than its parent's goes in an
    /// inline box of its own, as in HTML.
    pub fn add_text_run(&mut self, style: S, text: &str) -> NodeId {
        let id = self.add(style, NodeKind::Run);
        self.node_mut(id).text = Some(Arc::from(text));
        id
    }

    /// A text run's text ("" for any other box).
    pub fn text(&self, id: NodeId) -> &str {
        self.node(id).text.as_deref().unwrap_or("")
    }

    /// Change a text run's text; it and its ancestors will be laid out again.
    pub fn set_text(&mut self, id: NodeId, text: &str) {
        self.node_mut(id).text = Some(Arc::from(text));
        self.mark_dirty(id);
    }

    /// Let the host place the absolutely and fixed positioned foreign boxes (a host whose own
    /// layout keeps the containing blocks, as a browser engine's does): such a box is not laid
    /// out here, it is a child fragment of no size, not in flow, of the block container whose
    /// content it is in, at its static position (CSS 2.2 §10.3.7, §10.6.4: among blocks, the
    /// block-start margin edge of the hypothetical box at the content box's inline-start edge;
    /// in a line, where it would have been, or after the line for one that was block-level),
    /// from which the host places it; a positioned inline box around it is not its containing
    /// block here. Off by default: phai-layout places them in their containing blocks. Every box
    /// is laid out again.
    pub fn set_host_places_out_of_flow(&mut self, yes: bool) {
        if self.host_places_out_of_flow == yes {
            return;
        }
        self.host_places_out_of_flow = yes;
        for node in self.nodes.iter().flatten() {
            node.cache.clear();
        }
    }

    /// Whether the host places out-of-flow foreign boxes (`set_host_places_out_of_flow`).
    pub fn host_places_out_of_flow(&self) -> bool {
        self.host_places_out_of_flow
    }

    /// Give layout the host's shaper (text.rs). Every box is laid out again.
    pub fn set_text_shaper(&mut self, shaper: Box<dyn crate::text::TextShaper + Send>) {
        self.shaper = crate::inline::ShaperBox(shaper);
        for node in self.nodes.iter().flatten() {
            node.cache.clear();
        }
    }

    /// Make `child` (which has no parent) the last child of `parent`.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        let len = self.node(parent).children.len();
        self.insert_child(parent, len, child);
    }

    /// Make `child` (which has no parent) the child of `parent` at `index`.
    pub fn insert_child(&mut self, parent: NodeId, index: usize, child: NodeId) {
        assert!(parent != child, "a box cannot be its own child");
        assert!(self.node(child).parent.is_none(), "the box already has a parent");
        self.node_mut(child).parent = Some(parent);
        self.node_mut(parent).children.insert(index, child);
        self.mark_dirty(parent);
    }

    /// Put runs of `parent`'s children into wrappers: each `(start, end, wrapper)` moves
    /// `children[start..end]` into `wrapper` (a box with no parent and no children), which
    /// takes their place. The runs are in order and do not overlap. One pass over the
    /// children, so wrapping many runs of a long list is linear (anonymous table boxes,
    /// table.rs).
    pub fn regroup_children(&mut self, parent: NodeId, runs: &[(usize, usize, NodeId)]) {
        if runs.is_empty() {
            return;
        }
        let old = std::mem::take(&mut self.node_mut(parent).children);
        let mut new = Vec::with_capacity(old.len());
        let mut next = 0;
        for &(start, end, wrapper) in runs {
            assert!(start >= next && start < end && end <= old.len(), "runs out of order");
            assert!(self.node(wrapper).parent.is_none() && self.node(wrapper).children.is_empty());
            new.extend_from_slice(&old[next..start]);
            for &c in &old[start..end] {
                self.node_mut(c).parent = Some(wrapper);
            }
            self.node_mut(wrapper).children.extend_from_slice(&old[start..end]);
            self.node_mut(wrapper).parent = Some(parent);
            new.push(wrapper);
            next = end;
        }
        new.extend_from_slice(&old[next..]);
        self.node_mut(parent).children = new;
        self.mark_dirty(parent);
    }

    /// Move `boxes`, in order, out of their parents (any, each keeping its other children)
    /// into `wrapper`, which has no parent and no children yet. Linear in the boxes and the
    /// children of their parents.
    pub(crate) fn gather(&mut self, boxes: &[NodeId], wrapper: NodeId) {
        assert!(self.node(wrapper).parent.is_none() && self.node(wrapper).children.is_empty());
        let set: std::collections::HashSet<NodeId> = boxes.iter().copied().collect();
        let mut parents: Vec<NodeId> = boxes.iter().filter_map(|&b| self.node(b).parent).collect();
        parents.sort_unstable();
        parents.dedup();
        for q in parents {
            self.node_mut(q).children.retain(|c| !set.contains(c));
            self.mark_dirty(q);
        }
        for &b in boxes {
            self.node_mut(b).parent = Some(wrapper);
        }
        self.node_mut(wrapper).children.extend_from_slice(boxes);
    }

    /// Take `child` out of its parent; it stays in the arena, with no parent, to be added
    /// again or freed with `remove_subtree`.
    pub fn detach(&mut self, child: NodeId) {
        if let Some(parent) = self.node(child).parent {
            let siblings = &mut self.node_mut(parent).children;
            if let Some(pos) = siblings.iter().position(|&c| c == child) {
                siblings.remove(pos);
            }
            self.node_mut(child).parent = None;
            self.mark_dirty(parent);
        }
    }

    /// Detach `id` and free it and every box under it; their ids may be given out again.
    pub fn remove_subtree(&mut self, id: NodeId) {
        self.detach(id);
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            if let Some(node) = self.nodes[n.index()].take() {
                stack.extend(node.children);
                self.free.push(n.0);
            }
        }
    }

    pub fn style(&self, id: NodeId) -> &S {
        &self.node(id).style
    }

    /// Change a box's style; the box and its ancestors will be laid out again.
    pub fn set_style(&mut self, id: NodeId, style: S) {
        self.node_mut(id).style = style;
        self.mark_dirty(id);
    }

    /// The box's kind as layout sees it: a size-contained replaced box has the explicit
    /// intrinsic size as its natural size (0 for none) and no natural ratio (css-contain-2 §3.1:
    /// "Replaced elements must be treated as having a natural width and height of 0 and no
    /// natural aspect ratio"; css-sizing-4 §6.2).
    pub fn kind(&self, id: NodeId) -> NodeKind {
        let node = self.node(id);
        match node.kind {
            NodeKind::Replaced(natural) if !node.foreign && node.style.contain() != crate::style::Contain::NONE => {
                let c = crate::contain::used(self, id);
                if !c.size && !c.inline_size {
                    return node.kind;
                }
                let horizontal = node.style.writing_mode().is_horizontal();
                let w = node.style.contain_intrinsic_width().unwrap_or_default().non_negative();
                let h = node.style.contain_intrinsic_height().unwrap_or_default().non_negative();
                // Inline-size containment: the inline axis only.
                let (width, height) = if c.size {
                    (Some(w), Some(h))
                } else if horizontal {
                    (Some(w), natural.height)
                } else {
                    (natural.width, Some(h))
                };
                NodeKind::Replaced(NaturalSize { width, height, ratio: Some(NaturalSize::NO_RATIO) })
            }
            k => k,
        }
    }

    /// Change a box's kind or content (new text metrics, an image's natural size known).
    pub fn set_kind(&mut self, id: NodeId, kind: NodeKind) {
        self.node_mut(id).kind = kind;
        self.mark_dirty(id);
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.node(id).children
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).parent
    }

    /// Forget the kept layout of `id` and of every ancestor: O(depth). It always walks to the
    /// root rather than stopping at a box already cleared, because a box layout never
    /// reached (inside `display: none`) may stay cleared under a parent that is kept.
    /// The initial containing block content sizes are found in (orthogonal flows); set by the
    /// layout entry points from their space, and by a host before it asks for content sizes
    /// alone. A change forgets everything kept: kept content sizes may depend on it.
    pub fn set_initial_containing_block(&self, icb: crate::geom::PhysicalSize) {
        if self.icb.get() != icb {
            self.icb.set(icb);
            for node in self.nodes.iter().flatten() {
                node.cache.clear();
            }
        }
    }

    pub fn initial_containing_block(&self) -> crate::geom::PhysicalSize {
        self.icb.get()
    }

    pub fn mark_dirty(&self, id: NodeId) {
        if !self.kept_any.get() {
            return;
        }
        let mut cur = Some(id);
        while let Some(n) = cur {
            let node = self.node(n);
            node.cache.clear();
            cur = node.parent;
        }
    }

    /// True when the box has no kept layout result.
    pub fn is_dirty(&self, id: NodeId) -> bool {
        self.node(id).cache.is_empty()
    }

    /// Boxes laid out (not taken from the cache) since the tree was made.
    pub fn layouts_done(&self) -> u64 {
        self.layouts_done.get()
    }

    /// Slots in the arena (live and free).
    pub fn capacity(&self) -> usize {
        self.nodes.len()
    }

    /// Live boxes.
    pub fn len(&self) -> usize {
        self.nodes.len() - self.free.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether `id` is a box of this tree (not removed).
    pub fn contains(&self, id: NodeId) -> bool {
        self.nodes.get(id.index()).is_some_and(|n| n.is_some())
    }

    /// The box was hidden by `position-visibility` (css-anchor-position-1 §6) in its last
    /// layout: it and everything in it is laid out but not painted ("force-hidden").
    pub fn is_force_hidden(&self, id: NodeId) -> bool {
        self.node(id).force_hidden.get()
    }

    pub(crate) fn node(&self, id: NodeId) -> &Node<S> {
        self.nodes[id.index()].as_ref().expect("a box that was removed")
    }

    fn node_mut(&mut self, id: NodeId) -> &mut Node<S> {
        self.nodes[id.index()].as_mut().expect("a box that was removed")
    }

    /// The boxes that are `id`'s children for layout: its children, with `display: none`
    /// ones left out and `display: contents` ones replaced by their own children
    /// (css-display-3 §2.5), at any depth.
    pub fn box_children(&self, id: NodeId) -> BoxChildren<'_, S> {
        if self.node(id).as_if_empty.get() {
            return BoxChildren { tree: self, stack: Vec::new() };
        }
        BoxChildren { tree: self, stack: vec![(id, 0)] }
    }

    /// Run `f` with `id` taken as having no content (size containment's "sizing as if empty",
    /// css-contain-2 §3.1), also when `f` unwinds.
    pub(crate) fn as_if_empty<R>(&self, id: NodeId, f: impl FnOnce() -> R) -> R {
        struct Reset<'a>(&'a Cell<bool>, bool);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.set(self.1);
            }
        }
        let cell = &self.node(id).as_if_empty;
        let _reset = Reset(cell, cell.get());
        cell.set(true);
        f()
    }
}

/// Iterator of `BoxTree::box_children`. Uses its own stack for nested `display: contents`.
pub struct BoxChildren<'a, S: StyleSource> {
    tree: &'a BoxTree<S>,
    stack: Vec<(NodeId, usize)>,
}

impl<S: StyleSource> Iterator for BoxChildren<'_, S> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        loop {
            let (parent, index) = self.stack.last_mut()?;
            let children = &self.tree.node(*parent).children;
            if *index >= children.len() {
                self.stack.pop();
                continue;
            }
            let child = children[*index];
            *index += 1;
            match self.tree.node(child).style.display_box() {
                DisplayBox::None => continue,
                DisplayBox::Contents => self.stack.push((child, 0)),
                DisplayBox::Normal => return Some(child),
            }
        }
    }
}
