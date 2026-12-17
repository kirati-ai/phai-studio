//! Trees ten thousand boxes deep lay out on a small stack (stack.rs): each test runs on a
//! thread of 1 MB, the size of a Windows program's main thread, where layout used to overflow
//! its stack after a few hundred levels.

mod common;
use common::*;
use std::time::{Duration, Instant};

const DEEP: usize = 10_000;
/// Flex and grid containers lay out each level two or three times (measuring, then laying
/// out); 4,000 levels keep the test short and are still far past the host's stack budget.
/// Measured in a debug build: 2,500 / 5,000 / 10,000 grid levels 1.2 / 2.3 / 5.3 s, flex 0.5 /
/// 1.3 / 2.3 s, blocks 0.03 / 0.15 / 0.27 s: linear.
const DEEP_FLEX_GRID: usize = 4_000;

/// Run `f` on a thread with a 1 MB stack.
fn on_small_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(1 << 20).spawn(f).unwrap().join().unwrap();
}

/// A chain of `n` boxes of style `s` under the root; returns the innermost.
fn chain(t: &mut T, n: usize, s: &Style) -> NodeId {
    let mut cur = t.root;
    for _ in 0..n {
        cur = t.add(cur, s.clone());
    }
    cur
}

#[test]
fn ten_thousand_nested_blocks_with_collapsing_margins() {
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP, &Style { margin: m4(1, 0, 1, 0), ..Style::default() });
        let leaf = t.add(inner, Style { height: Size::px(10), ..Style::default() });
        let start = Instant::now();
        let l = t.layout(3000, 600);
        let took = start.elapsed();
        // Every top margin collapses into one of 1 px, the bottoms too (CSS 2.2 §8.3.1).
        assert_eq!(l.r(leaf).1, 1.0);
        assert_eq!(l.r(t.root).3, 12.0);
        assert!(took < Duration::from_secs(20), "{DEEP} levels took {took:?}");
    });
}

#[test]
fn ten_thousand_nested_blocks_with_borders() {
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP, &Style { border_width: border(1), ..Style::default() });
        let leaf = t.add(inner, Style { height: Size::px(10), ..Style::default() });
        let l = t.layout(30_000, 600);
        assert_eq!(l.r(leaf), (DEEP as f64, DEEP as f64, 30_000.0 - 2.0 * DEEP as f64, 10.0));
        assert_eq!(l.r(t.root).3, 2.0 * DEEP as f64 + 10.0);
    });
}

#[test]
fn ten_thousand_nested_formatting_context_roots() {
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP, &Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, ..Style::default() });
        let leaf = t.add(inner, Style { height: Size::px(10), ..Style::default() });
        let l = t.layout(800, 600);
        assert_eq!(l.r(leaf), (0.0, 0.0, 800.0, 10.0));
    });
}

#[test]
fn ten_thousand_nested_floats_measure_their_content() {
    // Each float shrinks to fit its content: content sizes go all the way down.
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP, &Style { float: Float::Left, ..Style::default() });
        let leaf = t.add(inner, Style { width: Size::px(37), height: Size::px(10), ..Style::default() });
        let l = t.layout(800, 600);
        assert_eq!(l.r(leaf), (0.0, 0.0, 37.0, 10.0));
        let first = t.tree.children(t.root)[0];
        assert_eq!(l.r(first).2, 37.0);
    });
}

#[test]
fn four_thousand_nested_flex_containers() {
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP_FLEX_GRID, &Style { display_inner: DisplayInner::Flex, ..Style::default() });
        let leaf = t.add(inner, Style { width: Size::px(20), height: Size::px(10), ..Style::default() });
        let l = t.layout(800, 600);
        assert_eq!(l.r(leaf), (0.0, 0.0, 20.0, 10.0));
    });
}

#[test]
fn four_thousand_nested_grid_containers() {
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP_FLEX_GRID, &Style { display_inner: DisplayInner::Grid, ..Style::default() });
        let leaf = t.add(inner, Style { height: Size::px(10), ..Style::default() });
        let l = t.layout(800, 600);
        assert_eq!(l.r(leaf), (0.0, 0.0, 800.0, 10.0));
    });
}

#[test]
fn ten_thousand_nested_absolute_boxes() {
    on_small_stack(|| {
        let mut t = T::root();
        let abs = Style {
            position: Position::Absolute,
            inset: PhysicalSides::new(Inset::px(1), Inset::Auto, Inset::Auto, Inset::px(0)),
            width: Size::px(50),
            height: Size::px(50),
            ..Style::default()
        };
        let inner = chain(&mut t, DEEP, &abs);
        let l = t.layout(800, 600);
        assert_eq!(l.r(inner), (0.0, DEEP as f64, 50.0, 50.0));
    });
}

#[test]
fn ten_thousand_nested_inline_boxes() {
    on_small_stack(|| {
        let mut t = T::root();
        let block = t.add(t.root, Style::default());
        let span = Style { display_outer: DisplayOuter::Inline, ..Style::default() };
        let mut cur = block;
        for _ in 0..DEEP {
            cur = t.add(cur, span.clone());
        }
        let r = t.tree.add_text_run(span.clone(), "deep");
        t.tree.append_child(cur, r);
        let l = t.layout(800, 600);
        assert!(l.r(block).3 > 0.0);
    });
}

#[test]
fn a_deep_tree_laid_out_twice_takes_the_cache() {
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP, &Style { border_width: border(1), ..Style::default() });
        let leaf = t.add(inner, Style { height: Size::px(10), ..Style::default() });
        let a = t.layout(30_000, 600).r(leaf);
        let b = t.layout(30_000, 600).r(leaf);
        assert_eq!(a, b);
    });
}

/// A host whose foreign boxes are 33 px tall.
struct Host;

impl LayoutHost for Host {
    fn intrinsic_sizes(&self, _: NodeId) -> IntrinsicSizes {
        IntrinsicSizes::new(Au::from_px(5), Au::from_px(5))
    }
    fn layout(&self, _: NodeId, _: &HostLayoutInput) -> HostLayoutOutput {
        HostLayoutOutput { content_block_size: Au::from_px(33), first_baseline: None, last_baseline: None }
    }
}

#[test]
fn the_host_is_found_deep_down() {
    // The host lent to layout goes with the work to the thread that carries it on.
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP, &Style::default());
        let f = t.tree.add_foreign(Style::default());
        t.tree.append_child(inner, f);
        let doc = with_layout_host(&t.tree, &Host, || layout_document(&t.tree, t.root, PhysicalSize::from_px(800, 600)));
        let b = doc.boxes().into_iter().find(|b| b.node == f).unwrap();
        assert_eq!(b.border_box.height(), Au::from_px(33));
    });
}

#[test]
fn a_panic_deep_down_reaches_the_caller() {
    struct Panics;
    impl LayoutHost for Panics {
        fn intrinsic_sizes(&self, _: NodeId) -> IntrinsicSizes {
            IntrinsicSizes::ZERO
        }
        fn layout(&self, _: NodeId, _: &HostLayoutInput) -> HostLayoutOutput {
            panic!("the host failed");
        }
    }
    on_small_stack(|| {
        let mut t = T::root();
        let inner = chain(&mut t, DEEP, &Style::default());
        let f = t.tree.add_foreign(Style::default());
        t.tree.append_child(inner, f);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_layout_host(&t.tree, &Panics, || layout_document(&t.tree, t.root, PhysicalSize::from_px(800, 600)))
        }));
        let msg = r.err().and_then(|p| p.downcast_ref::<&str>().map(|s| s.to_string()));
        assert_eq!(msg.as_deref(), Some("the host failed"));
        // The thread's state came back: the host lent here is gone again, layout goes on.
        let doc = with_layout_host(&t.tree, &Host, || layout_document(&t.tree, t.root, PhysicalSize::from_px(800, 600)));
        let b = doc.boxes().into_iter().find(|b| b.node == f).unwrap();
        assert_eq!(b.border_box.height(), Au::from_px(33));
    });
}
