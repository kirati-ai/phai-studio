//! Shapes: the layout of an object's named properties, shared by every object built the same way.
//!
//! An object's named properties are a list of values (its slots) and a shape: the keys, in the
//! order they were added, with their attributes. A shape is a node in a tree: the empty shape at
//! the root, and each child adds one key. Two objects that got the same keys in the same order,
//! with the same attributes, point at the same shape, so code that reads `o.x` can later remember
//! "for this shape, x is slot 3" (inline caches, จ8).
//!
//! The tree's links from parent to child (transitions) are weak: a shape no object uses is
//! collected, and its parent forgets it (gc.rs). An object that grows past [`MAX_SHAPED`]
//! properties, deletes one, or changes one's attributes leaves the tree for a dictionary of its
//! own (object.rs), so no program can make the tree grow without bound by doing those.

use std::collections::HashMap;

use super::gc::{Cell, Handle, Heap, ShapeRef};
use super::value::PropertyKey;

/// The most named properties an object keeps in a shape; past it, a dictionary. Lookups in a
/// shape walk up to this many parents, so it also bounds their cost.
pub const MAX_SHAPED: u32 = 64;

/// A property's attributes (6.1.7.1), and whether it is an accessor.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Attrs(pub(crate) u8);

impl Attrs {
    pub const WRITABLE: u8 = 1;
    pub const ENUMERABLE: u8 = 2;
    pub const CONFIGURABLE: u8 = 4;
    pub const ACCESSOR: u8 = 8;

    /// Writable, enumerable, configurable data: what assignment and CreateDataProperty make.
    pub const DEFAULT: Attrs = Attrs(Self::WRITABLE | Self::ENUMERABLE | Self::CONFIGURABLE);

    pub fn data(writable: bool, enumerable: bool, configurable: bool) -> Attrs {
        Attrs(
            (writable as u8 * Self::WRITABLE)
                | (enumerable as u8 * Self::ENUMERABLE)
                | (configurable as u8 * Self::CONFIGURABLE),
        )
    }

    pub fn accessor(enumerable: bool, configurable: bool) -> Attrs {
        Attrs(Self::ACCESSOR | (enumerable as u8 * Self::ENUMERABLE) | (configurable as u8 * Self::CONFIGURABLE))
    }

    pub fn writable(self) -> bool {
        self.0 & Self::WRITABLE != 0
    }

    pub fn enumerable(self) -> bool {
        self.0 & Self::ENUMERABLE != 0
    }

    pub fn configurable(self) -> bool {
        self.0 & Self::CONFIGURABLE != 0
    }

    pub fn is_accessor(self) -> bool {
        self.0 & Self::ACCESSOR != 0
    }
}

pub struct ShapeData {
    pub(crate) parent: Option<ShapeRef>,
    /// The key this shape adds (none for the root).
    pub(crate) key: Option<PropertyKey>,
    pub(crate) attrs: Attrs,
    /// How many properties: the key's slot is `len - 1`.
    pub(crate) len: u32,
    /// Children by the key and attributes they add (weak).
    pub(crate) transitions: HashMap<(PropertyKey, Attrs), ShapeRef>,
}

impl ShapeData {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        if let Some(p) = self.parent {
            out.push(p.0);
        }
        if let Some(k) = self.key {
            k.trace(out);
        }
    }
}

impl Heap {
    /// A new root: the shape of an object with no named properties.
    pub fn alloc_root_shape(&mut self) -> ShapeRef {
        ShapeRef(self.alloc(Cell::Shape(ShapeData {
            parent: None,
            key: None,
            attrs: Attrs::default(),
            len: 0,
            transitions: HashMap::new(),
        })))
    }

    pub(crate) fn shape(&self, s: ShapeRef) -> &ShapeData {
        match self.cell(s.0) {
            Cell::Shape(d) => d,
            _ => panic!("not a shape"),
        }
    }

    fn shape_mut(&mut self, s: ShapeRef) -> &mut ShapeData {
        match self.cell_mut(s.0) {
            Cell::Shape(d) => d,
            _ => panic!("not a shape"),
        }
    }

    pub fn shape_len(&self, s: ShapeRef) -> u32 {
        self.shape(s).len
    }

    /// The shape `parent` with `key` added: the existing child if there is one.
    pub fn shape_with(&mut self, parent: ShapeRef, key: PropertyKey, attrs: Attrs) -> ShapeRef {
        if let Some(&child) = self.shape(parent).transitions.get(&(key, attrs)) {
            return child;
        }
        let len = self.shape(parent).len + 1;
        let child = ShapeRef(self.alloc(Cell::Shape(ShapeData {
            parent: Some(parent),
            key: Some(key),
            attrs,
            len,
            transitions: HashMap::new(),
        })));
        self.shape_mut(parent).transitions.insert((key, attrs), child);
        child
    }

    /// Where `key` is in shape `s`: its slot and attributes.
    pub fn shape_find(&self, s: ShapeRef, key: PropertyKey) -> Option<(u32, Attrs)> {
        let mut at = s;
        loop {
            let d = self.shape(at);
            if d.key == Some(key) {
                return Some((d.len - 1, d.attrs));
            }
            at = d.parent?;
        }
    }

    /// The keys of shape `s` and their attributes, first added first.
    pub fn shape_entries(&self, s: ShapeRef) -> Vec<(PropertyKey, Attrs)> {
        let mut out = Vec::with_capacity(self.shape(s).len as usize);
        let mut at = Some(s);
        while let Some(x) = at {
            let d = self.shape(x);
            if let Some(k) = d.key {
                out.push((k, d.attrs));
            }
            at = d.parent;
        }
        out.reverse();
        out
    }

    /// How many children a shape has now (for tests of the weak transitions).
    pub fn shape_transition_count(&self, s: ShapeRef) -> usize {
        self.shape(s).transitions.len()
    }
}
