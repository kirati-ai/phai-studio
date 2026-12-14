//! Flex containers nested deep: each flex container lays its items out more than once (to
//! measure them, then at their final size); the cache keeps a few results per box, keyed by
//! the constraint space and the imposed size, so the work grows linearly with the depth
//! instead of doubling at each level.

mod common;
mod flex_util;
use common::*;
use flex_util::*;

/// `depth` flex containers each holding the next and a sibling; returns the layouts done and
/// the innermost box.
fn nested(depth: usize, dir: FlexDirection) -> (u64, T, NodeId) {
    let mut t = T::root();
    let mut parent = t.root;
    for _ in 0..depth {
        let c = t.add(parent, Style { flex_grow: 1.0, ..flex_dir(dir) });
        t.add(parent, sized(10, 10));
        parent = c;
    }
    let leaf = t.add(parent, sized(20, 20));
    let before = t.tree.layouts_done();
    t.layout800();
    (t.tree.layouts_done() - before, t, leaf)
}

#[test]
fn nested_rows_grow_linearly() {
    let (d10, _, _) = nested(10, FlexDirection::Row);
    let (d20, t, leaf) = nested(20, FlexDirection::Row);
    // Each level adds the same few layouts: 20 levels cost about twice 10, never 2^10 more.
    assert!(d20 <= 2 * d10 + 10, "10 deep: {d10}, 20 deep: {d20}");
    assert!(d20 < 20 * 12, "20 deep: {d20}");
    let l = t.layout800();
    assert_eq!(l.r(leaf).2, 20.0);
}

#[test]
fn nested_columns_grow_linearly() {
    let (d10, _, _) = nested(10, FlexDirection::Column);
    let (d20, t, leaf) = nested(20, FlexDirection::Column);
    assert!(d20 <= 2 * d10 + 10, "10 deep: {d10}, 20 deep: {d20}");
    assert!(d20 < 20 * 12, "20 deep: {d20}");
    assert_eq!(t.layout800().r(leaf).3, 20.0);
}

#[test]
fn laying_out_again_takes_everything_from_the_cache() {
    let (_, t, _) = nested(20, FlexDirection::Row);
    let before = t.tree.layouts_done();
    t.layout800();
    assert_eq!(t.tree.layouts_done(), before);
}

#[test]
fn a_change_deep_inside_lays_out_only_its_path() {
    let (_, mut t, leaf) = nested(20, FlexDirection::Column);
    t.tree.set_style(leaf, sized(20, 40));
    let before = t.tree.layouts_done();
    let l = t.layout800();
    let done = t.tree.layouts_done() - before;
    assert_eq!(l.r(leaf).3, 40.0);
    assert!(done < 20 * 12, "{done}");
}
