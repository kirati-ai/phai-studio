//! Containment (css-contain-2 §3) as layout sees it, and which boxes are containing blocks of
//! positioned descendants (css-position-3 §2.1).
//!
//! - Size containment (§3.1): "the intrinsic sizes of the size containment box are determined
//!   as if the element had no content" and its used size is found "as if performing a normal
//!   layout of the box, except that it is treated as having no content"; then its content is
//!   laid out in that size. With `contain-intrinsic-*` (css-sizing-4 §6.2) the box is sized "as
//!   if the element had one child of the specified explicit intrinsic inner size". Replaced
//!   elements have "a natural width and height of 0 and no natural aspect ratio".
//! - Inline-size containment (§3.2): the same in the inline axis only.
//! - Layout containment (§3.3): an independent formatting context, an absolute and a fixed
//!   positioning containing block, no baseline.
//! - Paint containment (§3.5): an independent formatting context, an absolute and a fixed
//!   positioning containing block.
//!
//! Where each has no effect is read from the box: size and inline-size containment not on a
//! box whose inner display type is `table`, an internal table box, or a non-atomic
//! inline-level box; layout and paint containment not on an internal table box other than a
//! cell, nor on a non-atomic inline-level box. (A box with no principal box is not in the
//! tree.)

use crate::geom::{Au, WritingMode};
use crate::style::{Contain, DisplayInner, DisplayOuter, Float, Position, StyleSource, TablePart};
use crate::tree::{BoxTree, NodeId, NodeKind};

/// The containment that takes effect on `id`.
pub(crate) fn used<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> Contain {
    let node = tree.node(id);
    let replaced = matches!(node.kind, NodeKind::Replaced(_));
    of(&node.style, replaced, node.foreign)
}

/// The containment that takes effect on a box of `style` (`atomic`: a replaced box or a box
/// the host lays out, atomic even when its outer display is inline).
pub(crate) fn of<S: StyleSource>(style: &S, replaced: bool, foreign: bool) -> Contain {
    let c = style.contain();
    if c == Contain::NONE {
        return c;
    }
    let part = style.table_part();
    let in_flow = style.float() == Float::None && !style.position().is_out_of_flow();
    let internal_table = in_flow && !matches!(part, TablePart::None | TablePart::Caption);
    let non_atomic_inline = in_flow
        && !replaced
        && !foreign
        && style.display_outer() == DisplayOuter::Inline
        && style.display_inner() == DisplayInner::Flow;
    let sizing_off = internal_table || non_atomic_inline || (style.display_inner() == DisplayInner::Table && part == TablePart::None);
    let layout_off = (internal_table && part != TablePart::Cell) || non_atomic_inline;
    Contain {
        size: c.size && !sizing_off,
        inline_size: c.inline_size && !sizing_off,
        layout: c.layout && !layout_off,
        paint: c.paint && !layout_off,
    }
}

/// Whether the box is the containing block of fixed-position descendants (css-position-3 §2.1;
/// css-contain-2 §3.3 item 4, §3.5 item 2; and the host's reasons, `contains_fixed`).
pub(crate) fn contains_fixed<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    let style = tree.style(id);
    if style.contains_fixed() {
        return true;
    }
    let c = used(tree, id);
    c.layout || c.paint
}

/// Whether the box is the containing block of absolutely positioned descendants: a positioned
/// box (CSS 2.2 §10.1 rule 4: "'position' of 'absolute', 'relative' or 'fixed'", and `sticky`,
/// css-position-3 §2.1), or one that contains fixed ones.
pub(crate) fn contains_absolute<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> bool {
    tree.style(id).position() != Position::Static || contains_fixed(tree, id)
}

/// The explicit intrinsic inner size of a size-contained box in its own inline axis (0 for
/// `contain-intrinsic-*: none`), when size or inline-size containment takes effect.
pub(crate) fn explicit_inline<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> Option<Au> {
    if !used(tree, id).inline_axis() {
        return None;
    }
    let style = tree.style(id);
    Some(axis(style, style.writing_mode(), true).unwrap_or_default())
}

/// The same in its own block axis, when size containment takes effect.
pub(crate) fn explicit_block<S: StyleSource>(tree: &BoxTree<S>, id: NodeId) -> Option<Au> {
    if !used(tree, id).size {
        return None;
    }
    let style = tree.style(id);
    Some(axis(style, style.writing_mode(), false).unwrap_or_default())
}

/// `contain-intrinsic-width` or `-height`, whichever is the `inline` (or block) axis of `wm`.
fn axis<S: StyleSource>(style: &S, wm: WritingMode, inline: bool) -> Option<Au> {
    if wm.is_horizontal() == inline {
        style.contain_intrinsic_width()
    } else {
        style.contain_intrinsic_height()
    }
    .map(|v| v.non_negative())
}
