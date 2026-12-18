//! A block formatting context tells the host, at once, the layouts of its foreign in-flow
//! boxes (`LayoutHost::prepare`, block.rs `prepare_flow`), so a host may lay them out on
//! several threads, as a browser lays out the blocks of a context that holds no float. With
//! no float in it (CSS 2.2 §9.5), none of them depends on another's layout: each is laid
//! out under the very input it was told.

mod common;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use common::*;

/// Lays out `words` words of 10 px in lines of 20 px; records what it was told and asked.
#[derive(Default)]
struct Host {
    words: HashMap<NodeId, i32>,
    from: usize,
    prepared: RefCell<Vec<Vec<(NodeId, HostLayoutInput)>>>,
    asked: RefCell<Vec<(NodeId, HostLayoutInput)>>,
}

impl LayoutHost for Host {
    fn intrinsic_sizes(&self, node: NodeId) -> IntrinsicSizes {
        IntrinsicSizes::new(px(10), px(10 * self.words[&node]))
    }
    fn layout(&self, node: NodeId, input: &HostLayoutInput) -> HostLayoutOutput {
        self.asked.borrow_mut().push((node, *input));
        let per_line = (input.inline_size.0 / px(10).0).max(1);
        let lines = (self.words[&node] + per_line - 1) / per_line;
        HostLayoutOutput { content_block_size: px(lines * 20), first_baseline: Some(px(16)), last_baseline: Some(px(lines * 20 - 4)) }
    }
    fn layout_in_flow(&self, node: NodeId, input: &HostLayoutInput, _floats: &mut dyn FloatSpace) -> HostLayoutOutput {
        self.layout(node, input)
    }
    fn prepare_from(&self) -> usize {
        self.from
    }
    fn prepare(&self, requests: &[(NodeId, HostLayoutInput)]) {
        self.prepared.borrow_mut().push(requests.to_vec());
    }
}

struct Scene {
    tree: BoxTree,
    root: NodeId,
    host: Host,
}

impl Scene {
    fn new(from: usize) -> Scene {
        let mut tree = BoxTree::new();
        let root = tree.add_container(Style { padding: pad(3), ..Style::default() });
        Scene { tree, root, host: Host { from, ..Host::default() } }
    }
    /// A block container under `parent`.
    fn block(&mut self, parent: NodeId, style: Style) -> NodeId {
        let id = self.tree.add_container(style);
        self.tree.append_child(parent, id);
        id
    }
    /// A foreign block container that shares its parent's formatting context (a browser's
    /// inline content in a block).
    fn words(&mut self, parent: NodeId, words: i32) -> NodeId {
        let id = self.tree.add_foreign(Style::default());
        self.tree.append_child(parent, id);
        self.host.words.insert(id, words);
        id
    }
    fn layout(&self, w: i32) -> HashMap<NodeId, Rect> {
        let doc = with_layout_host(&self.tree, &self.host, || layout_document(&self.tree, self.root, PhysicalSize::from_px(w, 600)));
        doc.boxes().into_iter().map(|b| (b.node, to_px(b.border_box))).collect()
    }
}

/// Sections of various widths, padding, borders and margins, two boxes of words in each, one
/// deeper still.
fn sections(from: usize) -> (Scene, Vec<NodeId>) {
    let mut s = Scene::new(from);
    let mut boxes = Vec::new();
    let styles = [
        Style { margin: mv(8, 8), ..Style::default() },
        Style { padding: pad(7), border_width: border(2), width: Size::px(300), ..Style::default() },
        Style { margin: m4(4, 20, 4, 50), width: Size::percent(50.0), ..Style::default() },
    ];
    for st in styles {
        let sec = s.block(s.root, st);
        boxes.push(s.words(sec, 25));
        let inner = s.block(sec, Style { padding: pad(4), ..Style::default() });
        boxes.push(s.words(inner, 60));
    }
    (s, boxes)
}

fn sorted(mut v: Vec<(NodeId, HostLayoutInput)>) -> Vec<(NodeId, HostLayoutInput)> {
    v.sort_by_key(|(n, _)| n.index());
    v
}

#[test]
fn the_boxes_of_a_context_are_told_at_once_with_the_inputs_they_are_laid_out_under() {
    let (s, boxes) = sections(4);
    let with = s.layout(800);
    let prepared = s.host.prepared.borrow();
    assert_eq!(prepared.len(), 1, "told once");
    let told = sorted(prepared[0].clone());
    assert_eq!(told.iter().map(|(n, _)| *n).collect::<Vec<_>>(), boxes);
    // Each was laid out once, under the input it was told.
    assert_eq!(sorted(s.host.asked.borrow().clone()), told);
    // The inputs follow each box's containing block: 800 - 6 = 794 at the root, then 794 - 8
    // inside the first section's inner box, 300 and 292 in the second, 397 and 389 in the third.
    let inline: Vec<i32> = told.iter().map(|(_, i)| i.inline_size.0 / px(1).0).collect();
    assert_eq!(inline, vec![794, 786, 300, 292, 397, 389]);
    // The same boxes as a host that is told nothing.
    let (t, _) = sections(usize::MAX);
    assert_eq!(with, t.layout(800));
    assert!(t.host.prepared.borrow().is_empty());
}

#[test]
fn a_float_anywhere_in_the_context_and_nothing_is_told() {
    // Lines beside a float depend on where it is (CSS 2.2 §9.5).
    let (mut s, _) = sections(2);
    let deep = s.tree.children(s.root)[2];
    let inner = s.tree.children(deep)[1];
    s.block(inner, Style { float: Float::Left, width: Size::px(30), height: Size::px(30), ..Style::default() });
    s.layout(800);
    assert!(s.host.prepared.borrow().is_empty());
    // Inside an inline box too.
    let (mut s, _) = sections(2);
    let sec = s.block(s.root, Style::default());
    let span = s.block(sec, Style { display_outer: DisplayOuter::Inline, ..Style::default() });
    s.block(span, Style { float: Float::Right, width: Size::px(30), height: Size::px(30), ..Style::default() });
    s.layout(800);
    assert!(s.host.prepared.borrow().is_empty());
}

#[test]
fn a_nested_formatting_context_tells_its_own_boxes() {
    let (mut s, boxes) = sections(2);
    let root2 = s.block(s.root, Style { display_inner: DisplayInner::FlowRoot, width: Size::px(200), ..Style::default() });
    let a = s.words(root2, 30);
    let b = s.words(root2, 40);
    // A float in the nested one keeps its own boxes from being told, not the outer ones.
    s.block(root2, Style { float: Float::Left, width: Size::px(30), height: Size::px(30), ..Style::default() });
    s.layout(800);
    let prepared = s.host.prepared.borrow();
    assert_eq!(prepared.len(), 1);
    assert_eq!(sorted(prepared[0].clone()).iter().map(|(n, _)| *n).collect::<Vec<_>>(), boxes);
    drop(prepared);
    // Without the float: each context tells its own, no box twice.
    let (mut s, boxes) = sections(2);
    let root2 = s.block(s.root, Style { display_inner: DisplayInner::FlowRoot, width: Size::px(200), ..Style::default() });
    let a2 = s.words(root2, 30);
    let b2 = s.words(root2, 40);
    s.layout(800);
    let prepared = s.host.prepared.borrow();
    assert_eq!(prepared.len(), 2);
    let mut all: Vec<NodeId> = prepared.iter().flatten().map(|(n, _)| *n).collect();
    all.sort_by_key(|n| n.index());
    let mut want = boxes.clone();
    want.extend([a2, b2]);
    want.sort_by_key(|n| n.index());
    assert_eq!(all, want);
    let _ = (a, b);
}

#[test]
fn a_size_contained_section_gives_its_boxes_the_space_they_are_laid_out_in() {
    // contain: size with a width and an intrinsic height: the section's content box is its own (css-contain-2 §3.1),
    // as `layout_in_flow` lays it out.
    let mut s = Scene::new(2);
    let sec = s.block(s.root, Style { contain: Contain { size: true, ..Contain::NONE }, contain_intrinsic_height: Some(px(40)), width: Size::px(250), padding: pad(5), ..Style::default() });
    let a = s.words(sec, 30);
    let b = s.words(sec, 50);
    s.layout(800);
    let told = sorted(s.host.prepared.borrow()[0].clone());
    assert_eq!(told.iter().map(|(n, _)| *n).collect::<Vec<_>>(), vec![a, b]);
    assert_eq!(sorted(s.host.asked.borrow().clone()), told);
}

#[test]
fn fewer_than_the_host_takes_and_nothing_is_told() {
    let (s, _) = sections(7);
    s.layout(800);
    assert!(s.host.prepared.borrow().is_empty());
}

#[test]
fn kept_layouts_are_not_told_again() {
    let (s, _) = sections(2);
    s.layout(800);
    s.layout(800);
    assert_eq!(s.host.prepared.borrow().len(), 1, "the second layout is the kept one");
    // A new width: every box again.
    s.layout(700);
    let prepared = s.host.prepared.borrow();
    assert_eq!(prepared.len(), 2);
    assert_eq!(prepared[1].len(), 6);
}

#[test]
fn ten_thousand_blocks_are_told_at_once_in_linear_time() {
    let build_from = |n: usize, from: usize| {
        let mut s = Scene::new(from);
        for _ in 0..n {
            let b = s.block(s.root, Style { margin: mv(4, 4), padding: pad(2), border_width: border(1), ..Style::default() });
            s.words(b, 3);
        }
        s
    };
    let time = |s: &Scene| {
        let t = Instant::now();
        s.layout(800);
        t.elapsed().as_secs_f64()
    };
    let build = |n: usize| build_from(n, 2);
    let small = build(2_500);
    let big = build(10_000);
    let t1 = time(&small);
    let t2 = time(&big);
    let prepared = big.host.prepared.borrow();
    assert_eq!(prepared.len(), 1);
    assert_eq!(prepared[0].len(), 10_000);
    assert_eq!(big.host.asked.borrow().len(), 10_000);
    // Four times the boxes: well under sixteen times the time.
    assert!(t2 < t1 * 10.0 + 0.05, "2,500 in {t1:.4} s, 10,000 in {t2:.4} s");
    // The walk costs a fraction of the layout: against a host told nothing.
    // Taken in turn, so neither pays for the other's warming up.
    let (mut told, mut not) = (f64::MAX, f64::MAX);
    for _ in 0..4 {
        told = told.min(time(&build_from(4_000, 2)));
        not = not.min(time(&build_from(4_000, usize::MAX)));
    }
    eprintln!("4,000 blocks: {told:.4} s told, {not:.4} s not told");
    // One walk of the context per layout (about 1 µs a block in release, 2026-12-18): a walk
    // made again for each block, or growing as the square, would be many times this.
    assert!(told < not * 3.0 + 0.05, "told {told:.4} s, not told {not:.4} s");
}
