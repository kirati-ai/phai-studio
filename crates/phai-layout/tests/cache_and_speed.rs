//! The layout cache, dirty marking, the arena's free list, and that work grows linearly:
//! 10,000 siblings and 1,000 levels of nesting.

mod common;
mod speed;
use common::*;
use std::time::{Duration, Instant};

#[test]
fn laying_out_again_with_no_change_lays_out_nothing() {
    let mut t = T::root();
    for _ in 0..100 {
        let a = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
        t.add_text(a, text(5, 50, 10));
    }
    let first = t.layout800();
    let n = t.tree.layouts_done();
    assert_eq!(n, 201);
    let again = t.layout800();
    assert_eq!(t.tree.layouts_done(), n);
    assert_eq!(first.doc, again.doc);
}

#[test]
fn a_change_lays_out_only_its_path() {
    let mut t = T::root();
    let mut leaves = Vec::new();
    for _ in 0..1000 {
        leaves.push(t.add(t.root, Style { height: Size::px(10), ..Style::default() }));
    }
    t.layout800();
    let before = t.tree.layouts_done();
    t.tree.set_style(leaves[500], Style { height: Size::px(30), ..Style::default() });
    let l = t.layout800();
    // The leaf and the root; the 999 others come from the cache.
    assert_eq!(t.tree.layouts_done() - before, 2);
    assert_eq!(l.r(leaves[501]).1, 5030.0);
    assert_eq!(l.r(t.root).3, 10020.0);
}

#[test]
fn a_deep_change_lays_out_depth_plus_one_boxes() {
    let mut t = T::root();
    let mut cur = t.root;
    let mut path = Vec::new();
    for _ in 0..100 {
        // A sibling at each level, which must stay cached.
        t.add(cur, Style { height: Size::px(1), ..Style::default() });
        cur = t.add(cur, Style::default());
        path.push(cur);
    }
    t.layout800();
    let before = t.tree.layouts_done();
    let leaf = *path.last().unwrap();
    t.tree.set_style(leaf, Style { height: Size::px(7), ..Style::default() });
    let l = t.layout800();
    assert_eq!(t.tree.layouts_done() - before, 101);
    assert_eq!(l.r(t.root).3, 107.0);
}

#[test]
fn mark_dirty_clears_ancestors_only() {
    let mut t = T::root();
    let a = t.add(t.root, Style::default());
    let b = t.add(a, Style::default());
    let sib = t.add(t.root, Style::default());
    t.layout800();
    assert!(!t.tree.is_dirty(b) && !t.tree.is_dirty(sib));
    t.tree.mark_dirty(b);
    assert!(t.tree.is_dirty(b) && t.tree.is_dirty(a) && t.tree.is_dirty(t.root));
    assert!(!t.tree.is_dirty(sib));
}

#[test]
fn another_viewport_lays_out_again() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::percent(50.0), ..Style::default() });
    assert_eq!(t.layout(800, 600).r(a).2, 400.0);
    assert_eq!(t.layout(1000, 600).r(a).2, 500.0);
    assert_eq!(t.layout(800, 600).r(a).2, 400.0);
}

#[test]
fn new_text_metrics_update_intrinsic_sizes() {
    let mut t = T::root();
    let a = t.add(t.root, Style { width: Size::FitContent(None), ..Style::default() });
    let txt = t.add_text(a, text(10, 100, 10));
    assert_eq!(t.layout800().r(a).2, 100.0);
    t.tree.set_kind(txt, NodeKind::Text(text(10, 250, 10)));
    assert_eq!(t.layout800().r(a).2, 250.0);
}

#[test]
fn cached_result_equals_a_fresh_layout() {
    // Change things in one tree step by step and compare with a tree built fresh each time.
    let build = |h: i32, extra: bool| {
        let mut t = T::root();
        let p = t.add(t.root, Style { padding: pad(3), ..Style::default() });
        let a = t.add(p, Style { height: Size::px(h), margin: mv(5, 7), ..Style::default() });
        if extra {
            t.add(p, Style { height: Size::px(9), margin: mv(11, 0), ..Style::default() });
        }
        (t, p, a)
    };
    let (mut t, p, a) = build(10, false);
    t.layout800();
    t.tree.set_style(a, Style { height: Size::px(20), margin: mv(5, 7), ..Style::default() });
    let extra = t.tree.add_container(Style { height: Size::px(9), margin: mv(11, 0), ..Style::default() });
    t.tree.append_child(p, extra);
    let (fresh, _, _) = build(20, true);
    assert_eq!(t.layout800().doc, fresh.layout800().doc);
}

#[test]
fn removed_boxes_give_their_slots_back() {
    let mut t = T::root();
    for _ in 0..10_000 {
        let a = t.add(t.root, Style::default());
        t.add(a, Style::default());
        t.layout800();
        t.tree.remove_subtree(a);
    }
    assert_eq!(t.tree.capacity(), 3);
    assert_eq!(t.tree.len(), 1);
}

#[test]
fn detach_and_reattach_moves_a_box() {
    let mut t = T::root();
    let a = t.add(t.root, Style { height: Size::px(10), ..Style::default() });
    let b = t.add(t.root, Style { height: Size::px(20), ..Style::default() });
    assert_eq!(t.layout800().r(b).1, 10.0);
    t.tree.detach(a);
    t.tree.append_child(t.root, a);
    let l = t.layout800();
    assert_eq!(l.r(b).1, 0.0);
    assert_eq!(l.r(a).1, 20.0);
}

#[test]
fn ten_thousand_siblings_in_linear_time() {
    speed::grows_linearly(10_000, |n| {
        let mut t = T::root();
        let mut last = t.root;
        for i in 0..n {
            // Alternating margins, all collapsing: 10px boxes, 5/8px margins: the gap is 8.
            last = t.add(t.root, Style { height: Size::px(10), margin: mv(if i % 2 == 0 { 5 } else { 8 }, 8), ..Style::default() });
        }
        let start = Instant::now();
        let l = t.layout800();
        let took = start.elapsed().as_secs_f64();
        // First box at 5, then n - 1 steps of 18.
        assert_eq!(l.r(last).1, 5.0 + (n - 1) as f64 * 18.0);
        // One change: the root and one child are laid out again, the rest kept.
        let before = t.tree.layouts_done();
        t.tree.set_style(last, Style { height: Size::px(11), ..Style::default() });
        t.layout800();
        assert_eq!(t.tree.layouts_done() - before, 2);
        took
    });
}

#[test]
fn ten_thousand_siblings_shrink_to_fit_in_linear_time() {
    // Intrinsic sizes are computed once per box and kept.
    speed::grows_linearly(10_000, |n| {
        let mut t = T::root();
        let p = t.add(t.root, Style { width: Size::FitContent(None), ..Style::default() });
        for i in 0..n {
            let a = t.add(p, Style::default());
            t.add_text(a, text(10, 100 + (i % 300) as i32, 10));
        }
        let start = Instant::now();
        let l = t.layout800();
        let took = start.elapsed().as_secs_f64();
        assert_eq!(l.r(p).2, 399.0);
        took
    });
}

/// 1,000 levels on a large stack, all on that one thread (within its budget it never moves:
/// stack.rs; deep_trees.rs has 10,000 levels on a small one).
#[test]
fn a_thousand_levels_deep_in_linear_time() {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let mut t = T::root();
            let mut cur = t.root;
            for _ in 0..1000 {
                cur = t.add(cur, Style { padding: PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::px(0)), margin: m4(1, 0, 1, 0), ..Style::default() });
            }
            let leaf = t.add(cur, Style { height: Size::px(10), margin: m4(0, 0, 0, 0), ..Style::default() });
            let start = Instant::now();
            let l = t.layout(3000, 600);
            let took = start.elapsed();
            // Every top margin collapses into one of 1px: the leaf is at y 1; the bottoms too:
            // the root's height is 10 + 1 (inside the root, which is a BFC: 1 + 10 + 1).
            assert_eq!(l.r(leaf).1, 1.0);
            assert_eq!(l.r(t.root).3, 12.0);
            assert!(took < Duration::from_secs(2), "1,000 levels took {took:?}");
            // With borders, nothing collapses: each level adds 1 + 1 of border.
            let mut t = T::root();
            let mut cur = t.root;
            for _ in 0..1000 {
                cur = t.add(cur, Style { border_width: border(1), ..Style::default() });
            }
            let leaf = t.add(cur, Style { height: Size::px(10), ..Style::default() });
            let l = t.layout(3000, 600);
            assert_eq!(l.r(leaf), (1000.0, 1000.0, 1000.0, 10.0));
            assert_eq!(l.r(t.root).3, 2010.0);
        })
        .unwrap()
        .join()
        .unwrap();
}
