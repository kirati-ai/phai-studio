//! A flex container as Phai Browser's bridge gives it (servo/components/layout/phai.rs): the
//! container's content box with its size imposed, 10,000 foreign items with padding and
//! borders, `flex: 1 0 auto`, wrapping with a gap (tests/layout-speed/flex-wrap.html). What
//! phai-layout itself costs, and how often it asks the host, when the width changes.

mod common;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use common::*;

/// Items of words, as the speed page's: "itemN" or "itemN longer words". Like Servo's host
/// (phai-browser servo/components/layout/phai.rs) it keeps its layouts by inline size: what is
/// inside does not depend on the block size, so a layout serves at any block size; and it lays
/// prepared boxes out ahead (Servo's does that on several threads).
struct Host {
    words: Vec<i32>,
    intrinsic: Cell<u32>,
    /// Layouts of what is inside a box, done (prepared or asked for).
    layouts: Cell<u32>,
    /// Of those, done in `prepare`.
    prepared: Cell<u32>,
    kept: RefCell<HashMap<(NodeId, Au), Au>>,
}

impl Host {
    fn lay(&self, node: NodeId, inline: Au) -> Au {
        self.layouts.set(self.layouts.get() + 1);
        let w = self.words[node.index() - 1];
        let per_line = (inline.0 / px(40).0).max(1);
        px((w + per_line - 1) / per_line * 20)
    }
}

impl LayoutHost for Host {
    fn intrinsic_sizes(&self, node: NodeId) -> IntrinsicSizes {
        self.intrinsic.set(self.intrinsic.get() + 1);
        let w = self.words[node.index() - 1];
        IntrinsicSizes::new(px(40), px(40 * w))
    }
    fn layout(&self, node: NodeId, input: &HostLayoutInput) -> HostLayoutOutput {
        let kept = self.kept.borrow().get(&(node, input.inline_size)).copied();
        let block = kept.unwrap_or_else(|| {
            let b = self.lay(node, input.inline_size);
            self.kept.borrow_mut().insert((node, input.inline_size), b);
            b
        });
        HostLayoutOutput { content_block_size: block, first_baseline: Some(px(16)), last_baseline: Some(block - px(4)) }
    }
    fn prepare_from(&self) -> usize {
        64
    }
    fn prepare(&self, requests: &[(NodeId, HostLayoutInput)]) {
        for (node, input) in requests {
            if !self.kept.borrow().contains_key(&(*node, input.inline_size)) {
                self.prepared.set(self.prepared.get() + 1);
                let b = self.lay(*node, input.inline_size);
                self.kept.borrow_mut().insert((*node, input.inline_size), b);
            }
        }
    }
}

fn tree(n: usize) -> (BoxTree, Host) {
    let mut tree = BoxTree::new();
    let root = tree.add_container(Style {
        display_inner: DisplayInner::Flex,
        flex_wrap: FlexWrap::Wrap,
        column_gap: LengthPercentage::length(px(4)),
        row_gap: LengthPercentage::length(px(4)),
        ..Style::default()
    });
    let mut words = Vec::with_capacity(n);
    let mut seed = 3u32;
    for _ in 0..n {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        words.push(if seed % 10 < 3 { 3 } else { 1 });
        let id = tree.add_foreign(Style {
            flex_grow: 1.0,
            flex_shrink: 0.0,
            padding: PhysicalSides::new(
                LengthPercentage::length(px(2)),
                LengthPercentage::length(px(4)),
                LengthPercentage::length(px(2)),
                LengthPercentage::length(px(4)),
            ),
            border_width: border(1),
            ..Style::default()
        });
        tree.append_child(root, id);
    }
    (tree, Host { words, intrinsic: Cell::new(0), layouts: Cell::new(0), prepared: Cell::new(0), kept: RefCell::default() })
}

fn lay(tree: &BoxTree, host: &Host, width: i32) -> LayoutResult {
    let wm = WritingMode::HORIZONTAL_TB;
    let mut space = ConstraintSpace::new(wm, px(width), None, PhysicalSize::from_px(width, 600));
    space.establishes_bfc = true;
    with_layout_host(tree, host, || layout_with_sizes(tree, NodeId(0), &space, Some(px(width)), None))
}

#[test]
fn a_width_change_asks_the_host_once_per_item() {
    let n = 10_000;
    let (tree, host) = tree(n);
    let start = std::time::Instant::now();
    let first = lay(&tree, &host, 800);
    let first_took = start.elapsed();
    let (i1, l1, p1) = (host.intrinsic.get(), host.layouts.get(), host.prepared.get());
    // The bridge's next layout: the host's items may have changed, so nothing of theirs is kept.
    for i in 1..=n {
        tree.mark_dirty(NodeId(i as u32));
    }
    host.kept.borrow_mut().clear();
    let start = std::time::Instant::now();
    let second = lay(&tree, &host, 801);
    let second_took = start.elapsed();
    let (i2, l2, p2) = (host.intrinsic.get() - i1, host.layouts.get() - l1, host.prepared.get() - p1);
    eprintln!(
        "flex bridge, {n} items: first {first_took:?} ({i1} intrinsic, {l1} layouts, {p1} prepared), \
         width change {second_took:?} ({i2} intrinsic, {l2} layouts, {p2} prepared)"
    );
    assert!(first.fragment.size.block > px(1000));
    assert!(second.fragment.size.block > px(1000));
    // One content-size question and one layout per item: an item's layout at its
    // hypothetical main size serves at its stretched cross size (nothing in it depends on it).
    assert!(l1 as usize <= n, "{l1} host layouts for {n} items");
    assert!(l2 as usize <= n, "{l2} host layouts for {n} items");
    assert!(i1 as usize <= n && i2 as usize <= n);
    // All of them told to the host ahead, so it could lay them out at once.
    assert_eq!((p1, p2), (l1, l2));
}

/// The relayout page's row (tests/layout-speed/relayout.html): three items, the middle one's width
/// changed again and again. What one such layout costs phai-layout itself (the host's work aside),
/// to set beside Servo's own flex layout of the same row (16 us a change, 2026-12-16).
#[test]
fn a_small_row_laid_out_again() {
    let (mut tree, host) = tree(3);
    let rounds = std::env::var("PHAI_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(2_000u32);
    lay(&tree, &host, 800);
    let start = std::time::Instant::now();
    for i in 0..rounds {
        let mut style = tree.style(NodeId(2)).clone();
        style.width = Size::px(60 + (i % 40) as i32);
        tree.set_style(NodeId(2), style);
        let r = lay(&tree, &host, 800);
        assert!(r.fragment.size.block > px(0));
    }
    let each = start.elapsed() / rounds;
    // The container alone again (its items kept), and nothing changed at all.
    let start = std::time::Instant::now();
    for _ in 0..rounds {
        tree.mark_dirty(NodeId(0));
        lay(&tree, &host, 800);
    }
    let container = start.elapsed() / rounds;
    let start = std::time::Instant::now();
    for _ in 0..rounds {
        lay(&tree, &host, 800);
    }
    let kept = start.elapsed() / rounds;
    eprintln!(
        "small row laid out again: {each:?} a layout, the container alone {container:?}, all kept {kept:?} ({} host layouts in all)",
        host.layouts.get()
    );
}
