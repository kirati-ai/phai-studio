//! Helpers for the fragmentation tests (css-break-3, css-multicol-1). Numbers in the tests are
//! worked out from the specifications' rules (named beside each).
#![allow(dead_code)]

use super::common::*;

/// A box of `h` px block size (auto inline size).
pub fn hb(h: i32) -> Style {
    Style { height: Size::px(h), ..Style::default() }
}

pub fn with_margin(s: Style, top: i32, bottom: i32) -> Style {
    Style { margin: m4(top, 0, bottom, 0), ..s }
}

pub fn before(s: Style, b: BreakBetween) -> Style {
    Style { break_before: b, ..s }
}

pub fn after(s: Style, b: BreakBetween) -> Style {
    Style { break_after: b, ..s }
}

pub fn inside(s: Style, b: BreakInside) -> Style {
    Style { break_inside: b, ..s }
}

pub fn ow(s: Style, orphans: u32, widows: u32) -> Style {
    Style { orphans, widows, ..s }
}

/// A multicol container of `n` columns with this gap.
pub fn cols(n: u32, gap: i32) -> Style {
    Style { column_count: Some(n), column_gap: LengthPercentage::px(gap), ..Style::default() }
}

/// An image-like box of `w` x `h` (monolithic).
pub fn img(t: &mut T, parent: NodeId, w: i32, h: i32) -> NodeId {
    t.add_replaced(parent, Style::default(), NaturalSize::px(w, h))
}

/// `n` lines of text in `p`: words of four letters in a box 40px wide, one word a line, each
/// line 16px tall (the default font: 16px, letters 8px).
pub fn lines(t: &mut T, p: NodeId, n: usize) -> NodeId {
    let words = vec!["xxxx"; n].join(" ");
    let r = t.tree.add_text_run(Style::default(), &words);
    t.tree.append_child(p, r);
    r
}

/// Every fragment of `id` in a layout, in order: (border box).
pub fn all(l: &Laid, id: NodeId) -> Vec<Rect> {
    l.doc.boxes().into_iter().filter(|b| b.node == id).map(|b| to_px(b.border_box)).collect()
}

/// Every fragment of `id` on each page: (page, border box).
pub fn on_pages(pages: &[DocumentLayout], id: NodeId) -> Vec<(usize, Rect)> {
    let mut out = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        for b in p.boxes() {
            if b.node == id {
                out.push((i, to_px(b.border_box)));
            }
        }
    }
    out
}

/// The page each fragment of `id` is on.
pub fn pages_of(pages: &[DocumentLayout], id: NodeId) -> Vec<usize> {
    on_pages(pages, id).into_iter().map(|(p, _)| p).collect()
}

/// Lay `t` out in pages of `w` x `h` px.
pub fn paged(t: &T, w: i32, h: i32) -> Vec<DocumentLayout> {
    layout_pages(&t.tree, t.root, PhysicalSize::from_px(w, h))
}

/// The text pieces' border boxes of a run, on each page.
pub fn line_tops(pages: &[DocumentLayout], run: NodeId) -> Vec<(usize, f64)> {
    on_pages(pages, run).into_iter().map(|(p, r)| (p, r.1)).collect()
}
