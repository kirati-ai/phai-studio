//! Foreign boxes: the host lays out what is inside them (host.rs), phai-layout everything
//! around them. The fake host here behaves as a block of words would: a box of `words` words,
//! each `word` px wide, lines `line` px tall; its min-content is one word, its max-content all
//! of them on one line, and at an inline size it takes as many lines as the words need.

mod common;
use std::cell::RefCell;
use std::collections::HashMap;

use common::*;

#[derive(Clone, Copy)]
struct Words {
    words: i32,
    word: i32,
    line: i32,
}

#[derive(Default)]
struct FakeHost {
    boxes: HashMap<NodeId, Words>,
    /// Every layout asked for: (node, input).
    calls: RefCell<Vec<(NodeId, HostLayoutInput)>>,
    /// Asked for content sizes this many times.
    intrinsic_calls: RefCell<u32>,
}

impl LayoutHost for FakeHost {
    fn intrinsic_sizes(&self, node: NodeId) -> IntrinsicSizes {
        *self.intrinsic_calls.borrow_mut() += 1;
        let w = self.boxes[&node];
        IntrinsicSizes::new(px(w.word), px(w.word * w.words))
    }
    fn layout(&self, node: NodeId, input: &HostLayoutInput) -> HostLayoutOutput {
        self.calls.borrow_mut().push((node, *input));
        let w = self.boxes[&node];
        let per_line = (input.inline_size.0 / px(w.word).0).max(1);
        let lines = (w.words + per_line - 1) / per_line;
        HostLayoutOutput {
            content_block_size: px(lines * w.line),
            first_baseline: Some(px(w.line) * 4 / 5),
            last_baseline: Some(px(lines * w.line - w.line / 5)),
        }
    }
}

fn flex(dir: FlexDirection) -> Style {
    Style { display_inner: DisplayInner::Flex, flex_direction: dir, ..Style::default() }
}

struct Scene {
    tree: BoxTree,
    root: NodeId,
    host: FakeHost,
}

impl Scene {
    fn new(container: Style) -> Scene {
        let mut tree = BoxTree::new();
        let root = tree.add_container(container);
        Scene { tree, root, host: FakeHost::default() }
    }
    fn item(&mut self, style: Style, words: i32, word: i32, line: i32) -> NodeId {
        let id = self.tree.add_foreign(style);
        self.tree.append_child(self.root, id);
        self.host.boxes.insert(id, Words { words, word, line });
        id
    }
    fn layout(&self, w: i32, h: i32) -> HashMap<NodeId, Rect> {
        let doc = with_layout_host(&self.tree, &self.host, || layout_document(&self.tree, self.root, PhysicalSize::from_px(w, h)));
        doc.boxes().into_iter().map(|b| (b.node, to_px(b.border_box))).collect()
    }
}

#[test]
fn row_items_take_the_hosts_max_content_and_are_stretched() {
    // css-flexbox-1 §9.2.3.E: an auto basis with auto width is the max-content size; §9.4.11:
    // the items stretch to the line's cross size, the tallest item's.
    let mut s = Scene::new(Style { height: Size::Auto, ..flex(FlexDirection::Row) });
    let a = s.item(Style::default(), 3, 20, 10); // 60 wide, one line
    let b = s.item(Style::default(), 5, 10, 16); // 50 wide, one line
    let r = s.layout(800, 600);
    assert_eq!(r[&a], (0.0, 0.0, 60.0, 16.0));
    assert_eq!(r[&b], (60.0, 0.0, 50.0, 16.0));
    assert_eq!(r[&s.root], (0.0, 0.0, 800.0, 16.0));
    // The stretched item was laid out again with its block size fixed.
    let calls = s.host.calls.borrow();
    assert!(calls.iter().any(|(n, i)| *n == a && i.block_size == Some(px(16)) && i.inline_size == px(60)));
}

#[test]
fn a_shrunk_item_wraps_and_grows_in_the_host() {
    // Two items of 300 px max-content in 400 px: each shrinks to 200 (equal shrink factors and
    // bases), so the host wraps 15 words of 20 px into 2 lines of 10 words.
    let mut s = Scene::new(flex(FlexDirection::Row));
    let a = s.item(Style::default(), 15, 20, 10);
    let b = s.item(Style::default(), 15, 20, 10);
    let r = s.layout(400, 600);
    assert_eq!(r[&a], (0.0, 0.0, 200.0, 20.0));
    assert_eq!(r[&b], (200.0, 0.0, 200.0, 20.0));
}

#[test]
fn the_automatic_minimum_is_the_hosts_min_content() {
    // §4.5: an item does not shrink below its min-content size (one 80 px word here).
    let mut s = Scene::new(flex(FlexDirection::Row));
    let a = s.item(Style::default(), 4, 80, 10);
    let b = s.item(Style { flex_basis: FlexBasis::Size(Size::px(2000)), ..Style::default() }, 1, 10, 10);
    let r = s.layout(400, 600);
    assert_eq!(r[&a].2, 80.0);
    assert_eq!(r[&b].2, 320.0);
}

#[test]
fn the_items_border_and_padding_are_phai_layouts() {
    // The host sees the content box; phai-layout adds the item's padding and border.
    let mut s = Scene::new(Style { align_items: SelfAlignment::new(SelfPosition::Start), ..flex(FlexDirection::Row) });
    let a = s.item(Style { padding: pad(5), border_width: border(2), margin: m4(0, 0, 0, 10), ..Style::default() }, 2, 30, 12);
    let r = s.layout(800, 600);
    assert_eq!(r[&a], (10.0, 0.0, 74.0, 26.0));
    let calls = s.host.calls.borrow();
    assert!(calls.iter().all(|(_, i)| i.inline_size == px(60)));
}

#[test]
fn baselines_come_from_the_host() {
    // §8.3: baseline-aligned items line up their first baselines (the host's, from the
    // content box, plus the item's padding and border).
    let mut s = Scene::new(Style { align_items: SelfAlignment::new(SelfPosition::Baseline), ..flex(FlexDirection::Row) });
    let a = s.item(Style::default(), 1, 10, 50); // baseline 40
    let b = s.item(Style { padding: pad(4), ..Style::default() }, 1, 10, 10); // baseline 8 + 4
    let r = s.layout(800, 600);
    assert_eq!(r[&a].1, 0.0);
    assert_eq!(r[&b].1, 28.0);
}

#[test]
fn a_column_items_flexed_main_size_is_given_to_the_host() {
    // A column container 300 px tall: the item grows from its content height (one 10 px line)
    // to fill it, and the host lays it out with that block size fixed.
    let mut s = Scene::new(Style { height: Size::px(300), ..flex(FlexDirection::Column) });
    let a = s.item(Style { flex_grow: 1.0, ..Style::default() }, 3, 20, 10);
    let r = s.layout(800, 600);
    assert_eq!(r[&a], (0.0, 0.0, 800.0, 300.0));
    let calls = s.host.calls.borrow();
    assert!(calls.iter().any(|(n, i)| *n == a && i.block_size == Some(px(300)) && i.inline_size == px(800)));
}

#[test]
fn content_sizes_are_asked_once_per_box() {
    // The cache keeps a box's content sizes: a wrapping container of 1,000 items asks each
    // once, however often the flex algorithm reads them.
    let mut s = Scene::new(Style { flex_wrap: FlexWrap::Wrap, ..flex(FlexDirection::Row) });
    for i in 0..1000 {
        s.item(Style::default(), 1 + i % 7, 10, 10);
    }
    let r = s.layout(800, 600);
    assert_eq!(*s.host.intrinsic_calls.borrow(), 1000);
    assert!(r.len() == 1001);
}

#[test]
fn without_a_host_a_foreign_box_is_empty() {
    let mut s = Scene::new(Style { align_items: SelfAlignment::new(SelfPosition::Start), ..flex(FlexDirection::Row) });
    let a = s.item(Style { padding: pad(3), ..Style::default() }, 2, 30, 12);
    let doc = layout_document(&s.tree, s.root, PhysicalSize::from_px(800, 600));
    let b = doc.boxes().into_iter().find(|b| b.node == a).unwrap();
    assert_eq!(to_px(b.border_box), (0.0, 0.0, 6.0, 6.0));
}

#[test]
fn an_orthogonal_item_is_sized_in_its_own_axes() {
    // A vertical-rl item in a horizontal row container: its own inline axis is vertical. With
    // the container 100 px tall, its content (8 words of 20 px) fits 5 to a column, so the host
    // gives 2 columns of 15 px: 30 px wide, 100 px tall.
    let mut s = Scene::new(Style { height: Size::px(100), align_items: SelfAlignment::new(SelfPosition::Start), ..flex(FlexDirection::Row) });
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let a = s.item(Style { writing_mode: vrl, ..Style::default() }, 8, 20, 15);
    let r = s.layout(800, 600);
    assert_eq!(r[&a], (0.0, 0.0, 30.0, 100.0));
    let calls = s.host.calls.borrow();
    assert!(calls.iter().all(|(_, i)| i.writing_mode == vrl && i.inline_size == px(100)));
}

#[test]
fn a_host_may_lay_out_another_tree_with_its_own_host() {
    // The outer host lays out its box by laying out an inner tree with an inner host (as Servo
    // does when a flex item is itself a flex container): each tree finds its own host.
    struct Outer {
        inner_tree: BoxTree,
        inner_root: NodeId,
        inner_host: FakeHost,
    }
    impl LayoutHost for Outer {
        fn intrinsic_sizes(&self, _: NodeId) -> IntrinsicSizes {
            IntrinsicSizes::new(px(100), px(100))
        }
        fn layout(&self, _: NodeId, input: &HostLayoutInput) -> HostLayoutOutput {
            let space = ConstraintSpace::new(input.writing_mode, input.inline_size, None, PhysicalSize::from_px(800, 600));
            let r = with_layout_host(&self.inner_tree, &self.inner_host, || layout_with_sizes(&self.inner_tree, self.inner_root, &space, Some(input.inline_size), None));
            HostLayoutOutput { content_block_size: r.fragment.size.block, ..Default::default() }
        }
    }
    let mut inner_tree = BoxTree::new();
    let inner_root = inner_tree.add_container(flex(FlexDirection::Column));
    let mut inner_host = FakeHost::default();
    for _ in 0..3 {
        let id = inner_tree.add_foreign(Style::default());
        inner_tree.append_child(inner_root, id);
        inner_host.boxes.insert(id, Words { words: 1, word: 10, line: 7 });
    }
    let outer = Outer { inner_tree, inner_root, inner_host };
    let mut tree: BoxTree = BoxTree::new();
    let root = tree.add_container(Style { align_items: SelfAlignment::new(SelfPosition::Start), ..flex(FlexDirection::Row) });
    let a = tree.add_foreign(Style::default());
    tree.append_child(root, a);
    let doc = with_layout_host(&tree, &outer, || layout_document(&tree, root, PhysicalSize::from_px(800, 600)));
    let b = doc.boxes().into_iter().find(|b| b.node == a).unwrap();
    assert_eq!(to_px(b.border_box), (0.0, 0.0, 100.0, 21.0));
}

#[test]
fn an_aspect_ratio_gives_the_block_size_before_the_host() {
    // css-sizing-4 §5.1: width 100 and aspect-ratio 2 make the block size 50, whatever the
    // content's (one 10 px line); the host lays it out with that block size.
    let mut s = Scene::new(Style { align_items: SelfAlignment::new(SelfPosition::Start), ..flex(FlexDirection::Row) });
    let a = s.item(Style { width: Size::px(100), aspect_ratio: AspectRatio::ratio(2.0), ..Style::default() }, 1, 10, 10);
    let r = s.layout(800, 600);
    assert_eq!(r[&a], (0.0, 0.0, 100.0, 50.0));
    assert!(s.host.calls.borrow().iter().all(|(_, i)| i.block_size == Some(px(50))));
}

#[test]
fn an_orthogonal_item_takes_part_in_baseline_alignment_with_a_synthesized_baseline() {
    // css-align-3 §9.3: every item with align-self: baseline takes part; a vertical-rl item in a
    // horizontal row has no baseline across the cross axis, so one is synthesized from its
    // line-under edge (§9.1), its border box's bottom: 40 px down. The other item's baseline
    // (8 px down) lines up with it: 32 px down.
    let mut s = Scene::new(Style { align_items: SelfAlignment::new(SelfPosition::Baseline), ..flex(FlexDirection::Row) });
    let a = s.item(Style::default(), 1, 10, 10);
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let b = s.item(Style { writing_mode: vrl, width: Size::px(40), height: Size::px(40), ..Style::default() }, 1, 10, 10);
    let r = s.layout(800, 600);
    assert_eq!(r[&b].1, 0.0);
    assert_eq!(r[&a].1, 32.0);
}

#[test]
fn a_box_whose_block_flow_runs_against_the_cross_axis_aligns_at_the_cross_end() {
    // §9.2: in a horizontal column (cross axis left to right), a vertical-rl item's block-start
    // is the right side, against the axis: its first baseline puts it in the group at the
    // cross-end. Alone in its group, it sits at the right edge (800 - 30).
    let mut s = Scene::new(Style { align_items: SelfAlignment::new(SelfPosition::Baseline), ..flex(FlexDirection::Column) });
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let a = s.item(Style { writing_mode: vrl, width: Size::px(30), height: Size::px(30), ..Style::default() }, 1, 10, 10);
    let r = s.layout(800, 600);
    assert_eq!(r[&a].0, 770.0);
}

#[test]
fn a_vertical_container_synthesizes_central_baselines() {
    // §9.1 with css-inline-3 §3.1: a vertical-rl row's dominant baseline is central, so two
    // boxes without baselines line up their middles: the 20 px box 10 px in from the 40 px one's
    // cross-start (the right edge).
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let mut s = Scene::new(Style { writing_mode: vrl, align_items: SelfAlignment::new(SelfPosition::Baseline), ..flex(FlexDirection::Row) });
    let hz = Style { writing_mode: WritingMode::HORIZONTAL_TB, ..Style::default() };
    let a = s.item(Style { width: Size::px(40), height: Size::px(10), ..hz.clone() }, 1, 10, 10);
    let b = s.item(Style { width: Size::px(20), height: Size::px(10), ..hz }, 1, 10, 10);
    let r = s.layout(800, 600);
    assert_eq!(r[&a].0 + 40.0 - (r[&b].0 + 20.0), 10.0);
}

#[test]
fn a_foreign_replaced_box_keeps_its_natural_ratio() {
    // A picture the host draws (natural 50 x 25) given width 100 in a row aligned at the start:
    // its height comes from its natural ratio (css-sizing-4 §5.1), 50.
    let mut s = Scene::new(Style { align_items: SelfAlignment::new(SelfPosition::Start), ..flex(FlexDirection::Row) });
    let a = s.tree.add_replaced(Style { width: Size::px(100), ..Style::default() }, NaturalSize::px(50, 25));
    s.tree.set_foreign(a, true);
    s.tree.append_child(s.root, a);
    s.host.boxes.insert(a, Words { words: 1, word: 50, line: 25 });
    assert!(s.tree.is_foreign(a));
    let r = s.layout(800, 600);
    assert_eq!(r[&a], (0.0, 0.0, 100.0, 50.0));
}

#[test]
fn a_grid_gives_its_tracks_to_the_host_that_asks() {
    // Two 50 px columns with a 10 px gap, one auto row 20 px tall (the item's one line), the
    // item in the second column.
    let mut s = Scene::new(Style {
        display_inner: DisplayInner::Grid,
        grid_template_columns: GridTemplate::tracks(vec![
            TrackComponent::names(&["a"]),
            TrackComponent::Track(TrackSize::px(50)),
            TrackComponent::Track(TrackSize::px(50)),
        ]),
        column_gap: LengthPercentage::px(10),
        ..Style::default()
    });
    let a = s.item(Style { grid_column_start: GridLine::line(2), ..Style::default() }, 1, 10, 20);
    let space = ConstraintSpace::new(WritingMode::HORIZONTAL_TB, Au::from_px(800), None, PhysicalSize::new(Au::from_px(800), Au::from_px(600)));
    let (_, tracks) = with_layout_host(&s.tree, &s.host, || {
        with_grid_tracks(&s.tree, s.root, || layout_with_sizes(&s.tree, s.root, &space, Some(Au::from_px(800)), None))
    });
    let t = tracks.expect("tracks");
    assert_eq!(t.columns.tracks, vec![(Au::ZERO, Au::from_px(50)), (Au::from_px(60), Au::from_px(50))]);
    assert_eq!((t.columns.negative_implicit, t.columns.explicit, t.columns.positive_implicit), (0, 2, 0));
    assert_eq!(t.columns.names[0].len(), 1);
    assert_eq!(t.rows.tracks, vec![(Au::ZERO, Au::from_px(20))]);
    assert_eq!(t.items, vec![(a, [(1, 2), (0, 1)])]);
}

#[test]
fn a_flex_container_gives_its_gutters_to_the_host_that_asks() {
    // Three 50 px items with a 10 px gap in a 200 px row: one line, gutters 50..60 and 110..120.
    let mut s = Scene::new(Style { column_gap: LengthPercentage::px(10), ..flex(FlexDirection::Row) });
    for _ in 0..3 {
        s.item(Style { width: Size::px(50), height: Size::px(20), ..Style::default() }, 1, 10, 10);
    }
    let space = ConstraintSpace::new(WritingMode::HORIZONTAL_TB, Au::from_px(200), None, PhysicalSize::new(Au::from_px(800), Au::from_px(600)));
    let (_, gaps) = with_layout_host(&s.tree, &s.host, || {
        with_flex_gaps(&s.tree, s.root, || layout_with_sizes(&s.tree, s.root, &space, Some(Au::from_px(200)), None))
    });
    let g = gaps.expect("gaps");
    assert!(g.main_is_inline);
    assert_eq!(g.main_size, Au::from_px(200));
    assert_eq!(g.lines.len(), 1);
    assert_eq!((g.lines[0].cross_start, g.lines[0].cross_size), (Au::ZERO, Au::from_px(20)));
    assert_eq!(g.lines[0].gutters, vec![(Au::from_px(50), Au::from_px(60)), (Au::from_px(110), Au::from_px(120))]);
}

#[test]
#[ignore = "a timing, run by hand: cargo test --release --test layout_host -- --ignored --nocapture"]
fn time_ten_thousand_wrapping_items() {
    // As Phai Browser's layout-speed flex-wrap page: flex: 1 0 auto items with padding and a
    // border in a wrapping row with a 4 px gap, laid out at 800 and 801 px.
    let mut s = Scene::new(Style { flex_wrap: FlexWrap::Wrap, column_gap: LengthPercentage::px(4), row_gap: LengthPercentage::px(4), ..flex(FlexDirection::Row) });
    for i in 0..10_000 {
        s.item(
            Style { flex_grow: 1.0, flex_shrink: 0.0, padding: pad(2), border_width: border(1), ..Style::default() },
            if i % 3 == 0 { 3 } else { 1 },
            40,
            20,
        );
    }
    for w in [800, 801, 800, 801, 800] {
        let space = ConstraintSpace::new(WritingMode::HORIZONTAL_TB, Au::from_px(w), None, PhysicalSize::new(Au::from_px(w), Au::from_px(600)));
        let started = std::time::Instant::now();
        with_layout_host(&s.tree, &s.host, || layout_with_sizes(&s.tree, s.root, &space, Some(Au::from_px(w)), None));
        println!("width {w}: {:?}, host layouts {}, content sizes {}", started.elapsed(), s.host.calls.borrow().len(), s.host.intrinsic_calls.borrow());
        s.host.calls.borrow_mut().clear();
    }
}

#[test]
fn a_foreign_grid_item_takes_its_width_from_its_percentage_height_and_ratio() {
    // grid aspect-ratio-001: an empty foreign item `aspect-ratio: 1/1; height: 100%` in an
    // inline-grid with a 100 px row is 100 x 100, and the grid 100 px wide.
    let grid = Style { display_inner: DisplayInner::Grid, grid_template_rows: GridTemplate::sizes(&[TrackSize::px(100)]), ..Style::default() };
    let mut s = Scene::new(Style::default());
    let g = s.tree.add_container(grid);
    s.tree.append_child(s.root, g);
    let it = s.tree.add_foreign(Style { height: Size::percent(100.0), aspect_ratio: AspectRatio::ratio(1.0), ..Style::default() });
    s.tree.append_child(g, it);
    s.host.boxes.insert(it, Words { words: 0, word: 10, line: 10 });
    let r = s.layout(800, 600);
    assert_eq!(r[&it], (0.0, 0.0, 100.0, 100.0));
}

#[test]
fn a_foreign_items_own_height_is_clamped_before_its_ratio_gives_its_width() {
    // grid-automatic-minimum-intrinsic-aspect-ratio-001: `height: 25px; min-height: 30px` with
    // a 2:1 ratio is 60 x 30.
    let grid = Style { display_inner: DisplayInner::Grid, ..Style::default() };
    let mut s = Scene::new(Style::default());
    let g = s.tree.add_container(grid);
    s.tree.append_child(s.root, g);
    let it = s.tree.add_foreign(Style { height: Size::px(25), min_height: Size::px(30), aspect_ratio: AspectRatio::ratio(2.0), justify_self: SelfAlignment::new(SelfPosition::Start), ..Style::default() });
    s.tree.append_child(g, it);
    s.host.boxes.insert(it, Words { words: 0, word: 10, line: 10 });
    let r = s.layout(800, 600);
    assert_eq!(r[&it], (0.0, 0.0, 60.0, 30.0));
}

#[test]
fn an_orthogonal_foreign_grid_item_fits_its_fixed_row() {
    // grid-size-with-orthogonal-child-001: in a max-content grid with one 100 px row, a
    // vertical-rl foreign item (two 40 px words, lines 100 px across) is one line: its column
    // is 100. With `inline-size: 100%; block-size: 50%`, it is 50 x 100 in that column.
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    for (pct, w) in [(false, 100.0), (true, 50.0)] {
        let grid = Style { display_inner: DisplayInner::Grid, width: Size::MaxContent, grid_template_rows: GridTemplate::sizes(&[TrackSize::px(100)]), ..Style::default() };
        let mut s = Scene::new(Style::default());
        let g = s.tree.add_container(grid);
        s.tree.append_child(s.root, g);
        let st = if pct { Style { writing_mode: vrl, height: Size::percent(100.0), width: Size::percent(50.0), ..Style::default() } } else { Style { writing_mode: vrl, ..Style::default() } };
        let it = s.tree.add_foreign(st);
        s.tree.append_child(g, it);
        s.host.boxes.insert(it, Words { words: 2, word: 40, line: 100 });
        let r = s.layout(800, 600);
        assert_eq!((r[&g].2, r[&it].2, r[&it].3), (100.0, w, 100.0), "pct {pct}");
    }
    // Four words (160 px) do not fit the 100 px row: two lines, the column 200 (§12.1: "assume
    // the available space that it would have if any row with a definite max track sizing
    // function had that size"), not one line in the initial containing block's 600.
    let grid = Style { display_inner: DisplayInner::Grid, width: Size::MaxContent, grid_template_rows: GridTemplate::sizes(&[TrackSize::px(100)]), ..Style::default() };
    let mut s = Scene::new(Style::default());
    let g = s.tree.add_container(grid);
    s.tree.append_child(s.root, g);
    let it = s.tree.add_foreign(Style { writing_mode: vrl, ..Style::default() });
    s.tree.append_child(g, it);
    s.host.boxes.insert(it, Words { words: 4, word: 40, line: 100 });
    let r = s.layout(800, 600);
    assert_eq!((r[&g].2, r[&it].2, r[&it].3), (200.0, 200.0, 100.0));
}

#[test]
fn an_orthogonal_foreign_grid_item_sizes_itself_in_the_grids_definite_height() {
    // grid-with-orthogonal-child-within-flexbox: a grid 100 px tall with an auto row; a
    // vertical-rl item of two 100 px words (lines 50 px across) is two lines, 100 wide, not one
    // line in the initial containing block's 600.
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let grid = Style { display_inner: DisplayInner::Grid, width: Size::MaxContent, height: Size::px(100), ..Style::default() };
    let mut s = Scene::new(Style::default());
    let g = s.tree.add_container(grid);
    s.tree.append_child(s.root, g);
    let it = s.tree.add_foreign(Style { writing_mode: vrl, ..Style::default() });
    s.tree.append_child(g, it);
    s.host.boxes.insert(it, Words { words: 2, word: 100, line: 50 });
    let r = s.layout(800, 600);
    assert_eq!((r[&g].2, r[&it].2), (100.0, 100.0));
    // standalone-axis-size-010: four 1fr rows in 100 px: the item in the first, 25 px, holds one
    // 25 px word a line: four lines 25 across, 100 wide.
    let grid = Style { display_inner: DisplayInner::Grid, width: Size::MaxContent, height: Size::px(100), grid_template_rows: GridTemplate::sizes(&[TrackSize::fr(1.0); 4]), ..Style::default() };
    let mut s = Scene::new(Style::default());
    let g = s.tree.add_container(grid);
    s.tree.append_child(s.root, g);
    let it = s.tree.add_foreign(Style { writing_mode: vrl, ..Style::default() });
    s.tree.append_child(g, it);
    s.host.boxes.insert(it, Words { words: 4, word: 25, line: 25 });
    let r = s.layout(800, 600);
    assert_eq!((r[&g].2, r[&it].2), (100.0, 100.0));
}

#[test]
fn an_orthogonal_item_in_a_nested_subgrid_sizes_itself_in_the_parents_rows() {
    // standalone-axis-size-012: grid (min-content) > subgrid (columns subgridded, 100 px tall,
    // four 1fr rows) > subgrid (rows subgridded) > a vertical item of four 25 px words: the
    // first row is 25, four lines 25 across, the grid 100 wide.
    let vrl = WritingMode::new(BlockFlow::VerticalLr, Direction::Ltr);
    let grid = |s: Style| Style { display_inner: DisplayInner::Grid, ..s };
    let mut s = Scene::new(Style::default());
    let g = s.tree.add_container(grid(Style { width: Size::MinContent, ..Style::default() }));
    s.tree.append_child(s.root, g);
    let a = s.tree.add_container(grid(Style { height: Size::px(100), grid_template_columns: GridTemplate::subgrid(vec![]), grid_template_rows: GridTemplate::sizes(&[TrackSize::fr(1.0); 4]), ..Style::default() }));
    s.tree.append_child(g, a);
    let b = s.tree.add_container(grid(Style { grid_template_rows: GridTemplate::subgrid(vec![]), ..Style::default() }));
    s.tree.append_child(a, b);
    let it = s.tree.add_foreign(Style { writing_mode: vrl, ..Style::default() });
    s.tree.append_child(b, it);
    s.host.boxes.insert(it, Words { words: 4, word: 25, line: 25 });
    let r = s.layout(800, 600);
    assert_eq!((r[&g].2, r[&it].2), (100.0, 100.0));
}

#[test]
fn an_orthogonal_subgrid_with_foreign_items_lays_out() {
    // WPT column-subgrid-grid-gap-007-ref: a grid (100px auto, gap 20) > a vertical-rl subgrid
    // of its rows (gap 100) > a horizontal subgrid of its columns, with foreign items. Sizing
    // the vertical one's own columns measured the horizontal one, which asked for those columns
    // again: the stack overflowed.
    let vrl = WritingMode::new(BlockFlow::VerticalRl, Direction::Ltr);
    let grid = |s: Style| Style { display_inner: DisplayInner::Grid, column_gap: LengthPercentage::px(100), row_gap: LengthPercentage::px(100), ..s };
    let mut s = Scene::new(Style::default());
    // The reference: the outer box a grid (100px auto, gap 20) of which the vertical one is a
    // subgrid of its rows (its rows run along the outer columns).
    let outer = s.tree.add_container(Style { display_inner: DisplayInner::Grid, column_gap: LengthPercentage::px(20), row_gap: LengthPercentage::px(20), grid_template_columns: GridTemplate::sizes(&[TrackSize::px(100), TrackSize::AUTO]), ..Style::default() });
    s.tree.append_child(s.root, outer);
    let root = s.tree.add_container(grid(Style { writing_mode: vrl, grid_template_rows: GridTemplate::subgrid(vec![]), grid_column_end: GridLine::span(2), ..Style::default() }));
    s.tree.append_child(outer, root);
    let sub = s.tree.add_container(grid(Style { grid_template_columns: GridTemplate::subgrid(vec![]), grid_column_end: GridLine::span(2), ..Style::default() }));
    s.tree.append_child(root, sub);
    let mut ids = vec![root, sub];
    for _ in 0..2 {
        let it = s.tree.add_foreign(Style::default());
        s.tree.append_child(sub, it);
        s.host.boxes.insert(it, Words { words: 1, word: 24, line: 24 });
        ids.push(it);
    }
    let c = s.tree.add_foreign(Style { writing_mode: vrl, grid_row_start: GridLine::line(1), grid_column_start: GridLine::line(2), ..Style::default() });
    s.tree.append_child(root, c);
    s.host.boxes.insert(c, Words { words: 3, word: 24, line: 24 });
    ids.push(c);
    let r = s.layout(800, 600);
    for id in ids {
        assert!(r[&id].2.is_finite() && r[&id].3.is_finite());
    }
}

#[test]
fn an_orthogonal_items_row_estimate_takes_in_align_contents_distribution() {
    // WPT grid-content-distribution-must-account-for-track-sizing-002: rows 50px 50px in a
    // 200px-high max-content grid with `align-content: space-between`; a vertical item over both
    // rows has 200px (the rows spread apart), so four 40px words are one 20px line, not two.
    let vrl = WritingMode::new(BlockFlow::VerticalLr, Direction::Ltr);
    let grid = Style {
        display_inner: DisplayInner::Grid,
        width: Size::MaxContent,
        height: Size::px(200),
        align_content: ContentAlignment::new(ContentPosition::SpaceBetween),
        justify_content: ContentAlignment::new(ContentPosition::Start),
        grid_template_rows: GridTemplate::sizes(&[TrackSize::px(50), TrackSize::px(50)]),
        ..Style::default()
    };
    let mut s = Scene::new(Style::default());
    let g = s.tree.add_container(grid);
    s.tree.append_child(s.root, g);
    let it = s.tree.add_foreign(Style { writing_mode: vrl, grid_row_end: GridLine::span(2), ..Style::default() });
    s.tree.append_child(g, it);
    s.host.boxes.insert(it, Words { words: 4, word: 40, line: 20 });
    let r = s.layout(800, 600);
    assert_eq!((r[&g].2, r[&it].2, r[&it].3), (20.0, 20.0, 200.0));
}

#[test]
fn a_grid_sizes_its_columns_again_when_a_foreign_items_sizes_follow_its_row() {
    // WPT grid-item-inline-contribution-003: columns auto auto in a 0px-wide grid; the first item
    // holds a square as high as the item (a canvas `height: 100%`: its width follows the row),
    // the second is 100px high. Once the row is 100px, the first column is re-sized to 100.
    struct Square {
        tall: NodeId,
    }
    impl LayoutHost for Square {
        fn intrinsic_sizes(&self, node: NodeId) -> IntrinsicSizes {
            if node == self.tall { IntrinsicSizes::ZERO } else { IntrinsicSizes::new(px(10), px(10)) }
        }
        fn intrinsic_sizes_in(&self, node: NodeId, cb_block: Au) -> IntrinsicSizes {
            if node == self.tall { IntrinsicSizes::ZERO } else { IntrinsicSizes::new(cb_block, cb_block) }
        }
        fn sizes_depend_on_block(&self, node: NodeId) -> bool {
            node != self.tall
        }
        fn layout(&self, node: NodeId, input: &HostLayoutInput) -> HostLayoutOutput {
            let h = if node == self.tall { px(100) } else { input.block_size.unwrap_or(px(10)) };
            let _ = input;
            HostLayoutOutput { content_block_size: h, first_baseline: None, last_baseline: None }
        }
    }
    let mut tree = BoxTree::new();
    let root = tree.add_container(Style::default());
    let g = tree.add_container(Style { display_inner: DisplayInner::Grid, width: Size::px(0), grid_template_columns: GridTemplate::sizes(&[TrackSize::AUTO, TrackSize::AUTO]), ..Style::default() });
    tree.append_child(root, g);
    let a = tree.add_foreign(Style::default());
    tree.append_child(g, a);
    let b = tree.add_foreign(Style::default());
    tree.append_child(g, b);
    let host = Square { tall: b };
    let doc = with_layout_host(&tree, &host, || layout_document(&tree, root, PhysicalSize::from_px(800, 600)));
    let r: HashMap<NodeId, Rect> = doc.boxes().into_iter().map(|x| (x.node, to_px(x.border_box))).collect();
    assert_eq!((r[&a].2, r[&b].0), (100.0, 100.0));
}

#[test]
fn a_fit_content_grid_sizes_its_columns_again_for_a_vertical_item_in_its_rows() {
    // WPT grid-change-fit-content-argument-001: `width: fit-content`, a row `fit-content(100px)`,
    // a vertical-lr item of four 100-long words on 25-thick lines. The row is 100, one word a
    // line: the item is four lines across, and the grid's own width (§12.1: columns, rows, then
    // the columns again) is 100, not the 25 of one long line.
    let vlr = WritingMode::new(BlockFlow::VerticalLr, Direction::Ltr);
    let grid = Style {
        display_inner: DisplayInner::Grid,
        width: Size::FitContent(None),
        justify_content: ContentAlignment::new(ContentPosition::Start),
        align_content: ContentAlignment::new(ContentPosition::Start),
        grid_template_rows: GridTemplate::sizes(&[TrackSize::FitContent(LengthPercentage::px(100))]),
        ..Style::default()
    };
    let mut s = Scene::new(Style::default());
    let g = s.tree.add_container(grid);
    s.tree.append_child(s.root, g);
    let it = s.tree.add_foreign(Style { writing_mode: vlr, ..Style::default() });
    s.tree.append_child(g, it);
    s.host.boxes.insert(it, Words { words: 4, word: 100, line: 25 });
    let r = s.layout(800, 600);
    assert_eq!((r[&g].2, r[&it].2, r[&it].3), (100.0, 100.0, 100.0));
}

/// A block container with `n` foreign blocks of one 20 px line each and margins of 10 px, an
/// absolutely positioned foreign box after the first `at` of them.
fn out_of_flow_scene(n: usize, at: usize, host_places: bool) -> (Scene, NodeId, NodeId) {
    let mut s = Scene::new(Style { padding: pad(5), ..Style::default() });
    s.tree.set_host_places_out_of_flow(host_places);
    let mut abs = None;
    for i in 0..n {
        if i == at {
            let a = s.item(Style { position: Position::Absolute, width: Size::px(40), ..Style::default() }, 1, 10, 20);
            abs = Some(a);
        }
        s.item(Style { margin: mv(10, 10), ..Style::default() }, 1, 10, 20);
    }
    let block = s.tree.add_container(Style { margin: mv(10, 10), ..Style::default() });
    s.tree.append_child(s.root, block);
    (s, abs.unwrap(), block)
}

#[test]
fn the_host_places_out_of_flow_boxes_from_their_static_position() {
    // Two blocks before it: 10 + 20 + max(10, 10) + 20 + 10 = 70 below the content edge (the
    // root's padding keeps the first margin in), at the block-start margin edge of a
    // hypothetical box after the second (CSS 2.2 §10.6.4): the second block's end margin
    // collapses with that box's, which has none.
    let (s, abs, _) = out_of_flow_scene(3, 2, true);
    let doc = with_layout_host(&s.tree, &s.host, || layout_document(&s.tree, s.root, PhysicalSize::from_px(800, 600)));
    let root = &doc.root.fragment;
    let c = root.children.iter().find(|c| c.fragment.node == abs).expect("a placeholder child");
    assert!(!c.in_flow);
    assert_eq!((c.offset.inline, c.offset.block), (px(0), px(70)));
    assert_eq!((c.fragment.size.inline, c.fragment.size.block), (px(0), px(0)));
    // Not laid out here: the host was never asked for it.
    assert!(s.host.calls.borrow().iter().all(|(n, _)| *n != abs));
    // It takes no room: the third block is where it is without the out-of-flow box.
    let (t, _, _) = out_of_flow_scene(3, 2, false);
    let a = s.layout(800, 600);
    let b = t.layout(800, 600);
    let blocks = |m: &HashMap<NodeId, Rect>, skip: NodeId| {
        let mut v: Vec<Rect> = m.iter().filter(|(n, _)| **n != skip && **n != s.root).map(|(_, r)| *r).collect();
        v.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap());
        v
    };
    assert_eq!(blocks(&a, abs), blocks(&b, abs));
}

#[test]
fn at_the_start_the_static_position_is_the_content_edge() {
    // First in a box whose margin collapses with its first child's: at the start (§10.6.4).
    let mut s = Scene::new(Style::default());
    s.tree.set_host_places_out_of_flow(true);
    let a = s.item(Style { position: Position::Absolute, ..Style::default() }, 1, 10, 20);
    s.item(Style { margin: mv(10, 10), ..Style::default() }, 1, 10, 20);
    let doc = with_layout_host(&s.tree, &s.host, || layout_document(&s.tree, s.root, PhysicalSize::from_px(800, 600)));
    let c = doc.root.fragment.children.iter().find(|c| c.fragment.node == a).unwrap().clone();
    assert_eq!((c.offset.inline, c.offset.block), (px(0), px(0)));
}

#[test]
fn without_the_setting_phai_layout_places_them() {
    let (s, abs, _) = out_of_flow_scene(3, 2, false);
    let r = s.layout(800, 600);
    // Placed by phai-layout at its static position in the initial containing block: the root's
    // padding (5) and the 70 of the blocks before it: the same static position.
    assert_eq!(r[&abs], (5.0, 75.0, 40.0, 20.0));
}

#[test]
fn ten_thousand_host_placed_boxes_stay_linear() {
    // Every other child out of flow: the placeholders cost what a child costs.
    let mut s = Scene::new(Style::default());
    s.tree.set_host_places_out_of_flow(true);
    for _ in 0..10_000 {
        s.item(Style { position: Position::Absolute, ..Style::default() }, 1, 10, 20);
        s.item(Style::default(), 1, 10, 20);
    }
    let t = std::time::Instant::now();
    let doc = with_layout_host(&s.tree, &s.host, || layout_document(&s.tree, s.root, PhysicalSize::from_px(800, 600)));
    let took = t.elapsed();
    let kids = &doc.root.fragment.children;
    assert_eq!(kids.len(), 20_000);
    assert_eq!(kids[19_998].offset.block, px(9_999 * 20));
    assert!(took.as_secs_f64() < 5.0, "{took:?}");
}

/// Inline content: an inline-block of three 10 px words, an inline-level and a block-level
/// absolutely positioned box, another inline-block.
fn in_a_line(host_places: bool) -> (Scene, NodeId, NodeId) {
    let mut s = Scene::new(Style::default());
    s.tree.set_host_places_out_of_flow(host_places);
    let ib = Style { display_outer: DisplayOuter::Inline, display_inner: DisplayInner::FlowRoot, ..Style::default() };
    s.item(ib.clone(), 3, 10, 20);
    let abs = |outer| Style { position: Position::Absolute, display_outer: outer, width: Size::px(40), ..Style::default() };
    let i = s.item(abs(DisplayOuter::Inline), 1, 10, 20);
    let b = s.item(abs(DisplayOuter::Block), 1, 10, 20);
    s.item(ib, 3, 10, 20);
    (s, i, b)
}

#[test]
fn in_a_line_the_host_gets_the_same_static_position() {
    // Without the setting phai-layout places them at their static positions (all insets
    // auto); with it, the placeholders are there: where the inline-level one would have been
    // in the line, and after the line for the one that was block-level (CSS 2.2 §10.3.7).
    let (own, oi, ob) = in_a_line(false);
    let r = own.layout(800, 600);
    let (s, i, b) = in_a_line(true);
    let doc = with_layout_host(&s.tree, &s.host, || layout_document(&s.tree, s.root, PhysicalSize::from_px(800, 600)));
    let at = |n: NodeId| {
        let c = doc.root.fragment.children.iter().find(|c| c.fragment.node == n).expect("a placeholder child");
        assert!(!c.in_flow);
        (c.offset.inline.to_f64_px(), c.offset.block.to_f64_px())
    };
    assert_eq!(at(i), (r[&oi].0, r[&oi].1));
    assert_eq!(at(b), (r[&ob].0, r[&ob].1));
    assert_eq!(at(i).0, 30.0);
    assert!(at(b).1 > 0.0);
    assert!(s.host.calls.borrow().iter().all(|(n, _)| *n != i && *n != b));
}
