//! Helpers shared by the tests. Expected numbers in the tests are worked out from the
//! specifications (section named beside each); where Chrome 158's number is known it is the
//! same unless the test says otherwise.
#![allow(dead_code)]

use std::collections::HashMap;

pub mod html;

pub use phai_layout::*;

pub fn px(v: i32) -> Au {
    Au::from_px(v)
}

/// A rectangle in px: (x, y, width, height).
pub type Rect = (f64, f64, f64, f64);

pub fn to_px(r: PhysicalRect) -> Rect {
    (r.x().to_f64_px(), r.y().to_f64_px(), r.width().to_f64_px(), r.height().to_f64_px())
}

/// Vertical margins only (top, bottom).
pub fn mv(top: i32, bottom: i32) -> PhysicalSides<Margin> {
    PhysicalSides::new(Margin::px(top), Margin::px(0), Margin::px(bottom), Margin::px(0))
}

/// All four margins in px (top, right, bottom, left).
pub fn m4(top: i32, right: i32, bottom: i32, left: i32) -> PhysicalSides<Margin> {
    PhysicalSides::new(Margin::px(top), Margin::px(right), Margin::px(bottom), Margin::px(left))
}

/// Left and right margins auto, top and bottom zero.
pub fn auto_inline() -> PhysicalSides<Margin> {
    PhysicalSides::new(Margin::px(0), Margin::Auto, Margin::px(0), Margin::Auto)
}

pub fn pad(v: i32) -> PhysicalSides<LengthPercentage> {
    PhysicalSides::all(LengthPercentage::px(v))
}

pub fn border(v: i32) -> PhysicalSides<Au> {
    PhysicalSides::all(px(v))
}

pub fn text(min: i32, max: i32, block: i32) -> TextMetrics {
    TextMetrics { min_inline: px(min), max_inline: px(max), block: px(block), baseline: px(block * 4 / 5) }
}

pub const RTL: WritingMode = WritingMode::new(BlockFlow::HorizontalTb, Direction::Rtl);
pub const VRL: WritingMode = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
pub const VLR: WritingMode = WritingMode::new(BlockFlow::VerticalLr, Direction::Ltr);

/// A tree being built, with its root.
pub struct T {
    pub tree: BoxTree,
    pub root: NodeId,
}

impl T {
    pub fn new(root_style: Style) -> T {
        let mut tree = BoxTree::new();
        let root = tree.add_container(root_style);
        T { tree, root }
    }
    pub fn root() -> T {
        T::new(Style::default())
    }
    /// Add a container under `parent`.
    pub fn add(&mut self, parent: NodeId, style: Style) -> NodeId {
        let id = self.tree.add_container(style);
        self.tree.append_child(parent, id);
        id
    }
    pub fn add_text(&mut self, parent: NodeId, metrics: TextMetrics) -> NodeId {
        let id = self.tree.add_text(Style::default(), metrics);
        self.tree.append_child(parent, id);
        id
    }
    pub fn add_replaced(&mut self, parent: NodeId, style: Style, natural: NaturalSize) -> NodeId {
        let id = self.tree.add_replaced(style, natural);
        self.tree.append_child(parent, id);
        id
    }
    /// Lay out in a viewport of `w` x `h` px and return every box's border box in px.
    pub fn layout(&self, w: i32, h: i32) -> Laid {
        let doc = layout_document(&self.tree, self.root, PhysicalSize::from_px(w, h));
        html::dump(module_path!(), &self.tree, self.root, w, h, &doc);
        let boxes = doc.boxes();
        let mut map = HashMap::new();
        for b in &boxes {
            map.insert(b.node, *b);
        }
        Laid { doc, map }
    }
    pub fn layout800(&self) -> Laid {
        self.layout(800, 600)
    }
}

pub struct Laid {
    pub doc: DocumentLayout,
    pub map: HashMap<NodeId, PhysicalBox>,
}

impl Laid {
    /// The border box of `id` in px.
    pub fn r(&self, id: NodeId) -> Rect {
        to_px(self.map.get(&id).expect("box not laid out").border_box)
    }
    pub fn content(&self, id: NodeId) -> Rect {
        to_px(self.map.get(&id).expect("box not laid out").content_box)
    }
    pub fn has(&self, id: NodeId) -> bool {
        self.map.contains_key(&id)
    }
    /// The child fragment of `id` within its parent fragment `parent`.
    pub fn child_of(&self, parent: NodeId, id: NodeId) -> ChildFragment {
        fn find(c: &ChildFragment, parent: NodeId, id: NodeId) -> Option<ChildFragment> {
            if c.fragment.node == parent {
                return c.fragment.children.iter().find(|k| k.fragment.node == id).cloned();
            }
            c.fragment.children.iter().find_map(|k| find(k, parent, id))
        }
        find(&self.doc.root, parent, id).expect("child fragment")
    }
}
