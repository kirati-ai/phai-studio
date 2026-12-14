//! Helpers for the flex tests (css-flexbox-1). Numbers in the tests are worked out from the
//! specification's steps (named beside each); where Chrome's number is known to be the same
//! the test says so.
#![allow(dead_code)]

use super::common::*;

pub fn flex() -> Style {
    Style { display_inner: DisplayInner::Flex, ..Style::default() }
}

pub fn flex_dir(d: FlexDirection) -> Style {
    Style { flex_direction: d, ..flex() }
}

/// A box of `w` x `h` px; a negative number leaves that size `auto`.
pub fn sized(w: i32, h: i32) -> Style {
    Style {
        width: if w < 0 { Size::Auto } else { Size::px(w) },
        height: if h < 0 { Size::Auto } else { Size::px(h) },
        ..Style::default()
    }
}

/// `flex: grow shrink basis` with a px basis (negative: `auto`).
pub fn fx(grow: f32, shrink: f32, basis: i32) -> Style {
    Style {
        flex_grow: grow,
        flex_shrink: shrink,
        flex_basis: if basis < 0 { FlexBasis::Size(Size::Auto) } else { FlexBasis::Size(Size::px(basis)) },
        ..Style::default()
    }
}

pub fn jc(p: ContentPosition) -> ContentAlignment {
    ContentAlignment::new(p)
}

pub fn ai(p: SelfPosition) -> SelfAlignment {
    SelfAlignment::new(p)
}

pub fn text_b(min: i32, max: i32, block: i32, baseline: i32) -> TextMetrics {
    TextMetrics { min_inline: px(min), max_inline: px(max), block: px(block), baseline: px(baseline) }
}

/// A container under the root with `n` children of the given styles; returns the tree, the
/// container and the children.
pub fn build(container: Style, kids: Vec<Style>) -> (T, NodeId, Vec<NodeId>) {
    let mut t = T::root();
    let c = t.add(t.root, container);
    let ids = kids.into_iter().map(|k| t.add(c, k)).collect();
    (t, c, ids)
}

/// A container holding one item that wraps a text run (so the item has content).
pub fn add_text_item(t: &mut T, parent: NodeId, style: Style, m: TextMetrics) -> NodeId {
    let id = t.add(parent, style);
    t.add_text(id, m);
    id
}
