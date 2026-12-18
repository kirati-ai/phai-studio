//! A grid inside balanced columns as Phai Browser's bridge gives it
//! (tests/layout-speed/columns-grid.html): `columns: 4` holding a grid of `repeat(3, 1fr)` with a
//! 2px gap and thousands of foreign items with a 1px border, each a number. Each item is laid
//! out once: sizing the rows lays it out in its column's width, and when the row is as tall as
//! it is, that layout is its final one (grid.rs `measured_at`); the block flow asks for the
//! grid's min-content size only beside floats. Time grows linearly.

mod common;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use common::*;

/// Items holding a number each, as the page's. Like Servo's host it keeps its layouts by
/// inline size. `tall`: items whose number is a multiple of it take two lines (`usize::MAX`:
/// none).
struct Host {
    tall: usize,
    depends_on_block: bool,
    /// What it answers to `layout_depends_on_block`.
    layout_depends: bool,
    intrinsic: Cell<u32>,
    asked: Cell<u32>,
    layouts: Cell<u32>,
    /// The block sizes it was given, per item, in the last layout.
    given: RefCell<HashMap<NodeId, Option<Au>>>,
    kept: RefCell<HashMap<(NodeId, Au), Au>>,
}

impl Host {
    fn new(tall: usize) -> Host {
        Host {
            tall,
            depends_on_block: false,
            layout_depends: false,
            intrinsic: Cell::new(0),
            asked: Cell::new(0),
            layouts: Cell::new(0),
            given: RefCell::default(),
            kept: RefCell::default(),
        }
    }
    fn counts(&self) -> (u32, u32, u32) {
        (self.intrinsic.get(), self.asked.get(), self.layouts.get())
    }
    fn lines(&self, node: NodeId) -> i32 {
        if self.tall != usize::MAX && (node.index() - 2) % self.tall == 0 { 2 } else { 1 }
    }
}

fn digits(node: NodeId) -> i32 {
    (node.index() as i32 - 2).max(1).to_string().len() as i32
}

impl LayoutHost for Host {
    fn intrinsic_sizes(&self, node: NodeId) -> IntrinsicSizes {
        self.intrinsic.set(self.intrinsic.get() + 1);
        IntrinsicSizes::new(px(8 * digits(node)), px(8 * digits(node)))
    }
    fn sizes_depend_on_block(&self, _node: NodeId) -> bool {
        self.depends_on_block
    }
    fn layout_depends_on_block(&self, _node: NodeId) -> bool {
        self.layout_depends
    }
    fn layout(&self, node: NodeId, input: &HostLayoutInput) -> HostLayoutOutput {
        self.asked.set(self.asked.get() + 1);
        self.given.borrow_mut().insert(node, input.block_size);
        let kept = self.kept.borrow().get(&(node, input.inline_size)).copied();
        let block = kept.unwrap_or_else(|| {
            self.layouts.set(self.layouts.get() + 1);
            let b = px(20 * self.lines(node));
            self.kept.borrow_mut().insert((node, input.inline_size), b);
            b
        });
        HostLayoutOutput { content_block_size: block, first_baseline: Some(px(16)), last_baseline: Some(block - px(4)) }
    }
}

/// The multicol container (node 0, or a plain block) and the grid (node 1) with `n` items
/// (nodes 2..).
fn tree(n: usize, columns: bool) -> BoxTree {
    let mut tree = BoxTree::new();
    let root = tree.add_container(if columns {
        Style { column_count: Some(4), column_gap: LengthPercentage::px(16), ..Style::default() }
    } else {
        Style::default()
    });
    let grid = tree.add_container(Style {
        display_inner: DisplayInner::Grid,
        grid_template_columns: GridTemplate::tracks(vec![TrackComponent::Repeat(RepeatCount::Count(3), vec![TrackComponent::Track(TrackSize::fr(1.0))])]),
        column_gap: LengthPercentage::px(2),
        row_gap: LengthPercentage::px(2),
        ..Style::default()
    });
    tree.append_child(root, grid);
    for _ in 0..n {
        let id = tree.add_foreign(Style { border_width: PhysicalSides::all(px(1)), ..Style::default() });
        tree.append_child(grid, id);
    }
    tree
}

fn lay(tree: &BoxTree, host: &Host, width: i32) -> LayoutResult {
    let wm = WritingMode::HORIZONTAL_TB;
    let mut space = ConstraintSpace::new(wm, px(width), None, PhysicalSize::from_px(width, 600));
    space.establishes_bfc = true;
    with_layout_host(tree, host, || layout_with_sizes(tree, NodeId(0), &space, Some(px(width)), None))
}

/// The items' border boxes (all their pieces), by node, from wherever they were put (columns or not).
fn items(r: &LayoutResult) -> HashMap<NodeId, (Au, Au)> {
    fn walk(f: &Fragment, out: &mut HashMap<NodeId, (Au, Au)>) {
        for c in &f.children {
            if c.fragment.node.index() >= 2 {
                // An item cut at a column break: its pieces' block sizes add up (each piece
                // has its borders only where it was not cut).
                let e = out.entry(c.fragment.node).or_insert((c.fragment.size.inline, Au::ZERO));
                e.1 += c.fragment.size.block;
            } else {
                walk(&c.fragment, out);
            }
        }
    }
    let mut out = HashMap::new();
    walk(&r.fragment, &mut out);
    out
}

/// A full layout, then the bridge's next one (every item changed, nothing of theirs kept):
/// the second's time and the host's (intrinsic, layout calls, layouts done) in it, and the
/// items' sizes.
fn run(n: usize, columns: bool, host: &Host) -> (f64, (u32, u32, u32), HashMap<NodeId, (Au, Au)>) {
    let tree = tree(n, columns);
    let first = lay(&tree, host, 800);
    assert_eq!(items(&first).len(), n);
    for i in 2..n + 2 {
        tree.mark_dirty(NodeId(i as u32));
    }
    host.kept.borrow_mut().clear();
    host.given.borrow_mut().clear();
    let before = host.counts();
    let start = std::time::Instant::now();
    let second = lay(&tree, host, 801);
    let took = start.elapsed().as_secs_f64();
    let after = host.counts();
    let sizes = items(&second);
    assert_eq!(sizes.len(), n);
    (took, (after.0 - before.0, after.1 - before.1, after.2 - before.2), sizes)
}

#[test]
fn a_grid_in_columns_lays_each_item_out_once() {
    for columns in [true, false] {
        let host = Host::new(usize::MAX);
        let (took, (intrinsic, asked, done), sizes) = run(6_000, columns, &host);
        eprintln!("6,000 items, columns {columns}: {took:.3} s; host {intrinsic} intrinsic, {asked} layout calls, {done} layouts");
        // Each item: its min-content contribution to the columns once, laid out once.
        assert!(intrinsic <= 6_000, "{intrinsic} intrinsic sizes asked");
        assert_eq!(asked, 6_000);
        // Every row is one line: 20 px and the borders.
        assert!(sizes.values().all(|&(_, b)| b == px(22)));
    }
}

#[test]
fn items_in_a_taller_row_are_laid_out_again_at_its_height() {
    // Every seventh item takes two lines: its row is 42 px, and the other two items in it are
    // stretched to 42 px, laid out again at that size; the rest once.
    let host = Host::new(7);
    let n = 600;
    let (_, (_, asked, _), sizes) = run(n, true, &host);
    let mut tall_rows = std::collections::HashSet::new();
    for k in (0..n).step_by(7) {
        tall_rows.insert(k / 3);
    }
    let mut again = 0;
    for i in 0..n {
        let id = NodeId(i as u32 + 2);
        let tall = tall_rows.contains(&(i / 3));
        assert_eq!(sizes[&id].1, if tall { px(42) } else { px(22) }, "item {i}");
        if tall && i % 7 != 0 {
            again += 1;
            // Laid out at its stretched size: the host was told it.
            assert_eq!(host.given.borrow()[&id], Some(px(40)), "item {i}");
        }
    }
    assert_eq!(asked as usize, n + again);
}

#[test]
fn content_that_depends_on_the_block_size_is_laid_out_at_the_row_height() {
    // A host whose layout may change when its block size is made definite (a `height: 100%`
    // inside) is given the stretched size, though the row is as tall as the item, even when
    // its content sizes do not change with it.
    let mut host = Host::new(usize::MAX);
    host.layout_depends = true;
    let (_, (_, asked, _), sizes) = run(300, true, &host);
    assert_eq!(asked, 600);
    assert!(sizes.values().all(|&(_, b)| b == px(22)));
    assert!(host.given.borrow().values().all(|&b| b == Some(px(20))));
}

#[test]
fn a_grid_in_columns_grows_linearly() {
    let small = run(1_500, true, &Host::new(usize::MAX)).0;
    let big = run(6_000, true, &Host::new(usize::MAX)).0;
    assert!(big < small * 8.0 || big < 1.0, "1,500 items {small} s, 6,000 items {big} s");
}

/// A host that tells nothing of its boxes (phai-layout's defaults), counting its layouts and
/// the block sizes it is given.
#[derive(Default)]
struct Quiet {
    asked: Cell<u32>,
    given: RefCell<Vec<Option<Au>>>,
}

impl LayoutHost for Quiet {
    fn intrinsic_sizes(&self, _node: NodeId) -> IntrinsicSizes {
        IntrinsicSizes::new(px(8), px(8))
    }
    fn layout(&self, _node: NodeId, input: &HostLayoutInput) -> HostLayoutOutput {
        self.asked.set(self.asked.get() + 1);
        self.given.borrow_mut().push(input.block_size);
        HostLayoutOutput { content_block_size: px(20), first_baseline: None, last_baseline: None }
    }
}

#[test]
fn a_host_that_does_not_tell_is_asked_again_at_the_stretched_size() {
    // For all phai-layout knows, its layouts may depend on a definite block size: each item is
    // laid out to size its row, then again at the row's height made definite.
    let tree = tree(30, false);
    let host = Quiet::default();
    let wm = WritingMode::HORIZONTAL_TB;
    let mut space = ConstraintSpace::new(wm, px(801), None, PhysicalSize::from_px(801, 600));
    space.establishes_bfc = true;
    with_layout_host(&tree, &host, || layout_with_sizes(&tree, NodeId(0), &space, Some(px(801)), None));
    assert_eq!(host.asked.get(), 60);
    assert_eq!(host.given.borrow().iter().filter(|b| **b == Some(px(20))).count(), 30);
}
