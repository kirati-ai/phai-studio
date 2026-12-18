//! Anchor positioning (css-anchor-position-1): anchor names and scopes (§2), `anchor()` in the
//! insets (§3.2), `anchor-size()` in the sizing properties (§3.3), `position-area` (§3.1),
//! `anchor-center` (§3.4), position fallback with `position-try-order` (§5) and
//! `position-visibility` (§6), in every kind of containing block.

mod common;
mod speed;
mod grid_util;
mod inline_util;
use common::*;

const A: AnchorName = AnchorName(1);
const B: AnchorName = AnchorName(2);

/// A relatively positioned 400 x 300 containing block holding a 50 px spacer, then the anchor:
/// 80 x 40 at (100, 50) of the containing block, named `A`. Returns (containing block, anchor).
fn setup(t: &mut T) -> (NodeId, NodeId) {
    let cb = t.add(t.root, Style { position: Position::Relative, width: Size::px(400), height: Size::px(300), ..Style::default() });
    t.add(cb, Style { height: Size::px(50), ..Style::default() });
    let a = t.add(cb, named(Style { margin: m4(0, 0, 0, 100), width: Size::px(80), height: Size::px(40), ..Style::default() }, A));
    (cb, a)
}

fn named(mut s: Style, n: AnchorName) -> Style {
    s.anchor.names = vec![n];
    s
}

fn abs(w: i32, h: i32) -> Style {
    Style { position: Position::Absolute, width: Size::px(w), height: Size::px(h), ..Style::default() }
}

/// `anchor(name side)` in the insets top, right, bottom, left.
fn insets(mut s: Style, top: Option<AnchorFn>, right: Option<AnchorFn>, bottom: Option<AnchorFn>, left: Option<AnchorFn>) -> Style {
    let v = |f: Option<AnchorFn>| f.map(AnchorValue::from);
    s.anchor.insets = PhysicalSides { top: v(top), right: v(right), bottom: v(bottom), left: v(left) };
    s
}

fn left_is(mut s: Style, v: AnchorValue) -> Style {
    s.anchor.insets.left = Some(v);
    s
}

fn f(side: AnchorSide) -> Option<AnchorFn> {
    Some(AnchorFn::new(Some(A), side))
}

/// The place of `x` in the containing block `cb` (both from layout's border boxes).
fn rel(l: &Laid, cb: NodeId, x: NodeId) -> Rect {
    let (cx, cy, _, _) = l.r(cb);
    let (x0, y0, w, h) = l.r(x);
    (x0 - cx, y0 - cy, w, h)
}

// --- anchor() ----------------------------------------------------------------------------------

#[test]
fn anchor_sides_in_the_insets() {
    // "top: anchor(--a bottom); left: anchor(--a left)": below the anchor, its left edges in line.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let x = t.add(cb, insets(abs(20, 10), f(AnchorSide::Bottom), None, None, f(AnchorSide::Left)));
    // "right: anchor(--a left); bottom: anchor(--a top)": the box's bottom right corner on the
    // anchor's top left one (the insets are measured from the right and bottom edges).
    let y = t.add(cb, insets(abs(20, 10), None, f(AnchorSide::Left), f(AnchorSide::Top), None));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (100.0, 90.0, 20.0, 10.0));
    assert_eq!(rel(&l, cb, y), (80.0, 40.0, 20.0, 10.0));
}

#[test]
fn inside_and_outside_follow_the_inset() {
    // "inside refers to the same side as the inset property ... while outside refers to the
    // opposite": left: anchor(inside) is the anchor's left edge, right: anchor(outside) its
    // left edge seen from the right.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let x = t.add(cb, insets(abs(20, 10), f(AnchorSide::Outside), None, None, f(AnchorSide::Inside)));
    let y = t.add(cb, insets(abs(20, 10), f(AnchorSide::Inside), f(AnchorSide::Outside), None, None));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (100.0, 90.0, 20.0, 10.0));
    assert_eq!(rel(&l, cb, y), (80.0, 50.0, 20.0, 10.0));
}

#[test]
fn center_and_percentages_lie_between_the_edges() {
    // "center is equivalent to 50%"; 25% a quarter of the way from the start; plus an offset
    // (calc(anchor(--a center) + 5px)).
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let x = t.add(cb, insets(abs(20, 10), f(AnchorSide::Center), None, None, f(AnchorSide::Center)));
    let y = t.add(cb, insets(abs(20, 10), f(AnchorSide::Percent(25.0)), None, None, f(AnchorSide::Percent(25.0))));
    let plus = AnchorValue::from(AnchorFn::new(Some(A), AnchorSide::Center)).plus(LengthPercentage::px(5));
    let z = t.add(cb, left_is(abs(20, 10), plus));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (140.0, 70.0, 20.0, 10.0));
    assert_eq!(rel(&l, cb, y), (120.0, 60.0, 20.0, 10.0));
    assert_eq!(rel(&l, cb, z).0, 145.0);
}

#[test]
fn a_physical_side_in_the_other_axis_is_invalid() {
    // "If its <anchor-side> specifies a physical keyword, it's specified in an inset property
    // applicable to that axis": left: anchor(--a top) is invalid, so its fallback (7px), or
    // `auto` without one.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut wrong = AnchorFn::new(Some(A), AnchorSide::Top);
    wrong.fallback = Some(LengthPercentage::px(7));
    let x = t.add(cb, insets(Style { inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::Auto, Inset::Auto), ..abs(20, 10) }, None, None, None, Some(wrong)));
    let y = t.add(cb, insets(Style { inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::Auto, Inset::Auto), ..abs(20, 10) }, None, None, None, f(AnchorSide::Top)));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x).0, 7.0);
    // Auto: the static position (after the anchor, at the start of the line).
    assert_eq!(rel(&l, cb, y).0, 0.0);
}

#[test]
fn start_and_end_follow_the_containing_blocks_direction_self_ones_the_boxs_own() {
    // In a right-to-left containing block, start is the right edge; self-start is the box's own
    // start (left, its direction being ltr).
    let mut t = T::root();
    let cb = t.add(t.root, Style { position: Position::Relative, writing_mode: RTL, width: Size::px(400), height: Size::px(300), ..Style::default() });
    t.add(cb, Style { height: Size::px(50), ..Style::default() });
    // Margin-right 100 in rtl: the anchor at 220..300.
    t.add(cb, named(Style { margin: m4(0, 100, 0, 0), width: Size::px(80), height: Size::px(40), ..Style::default() }, A));
    let x = t.add(cb, insets(abs(20, 10), None, None, None, f(AnchorSide::Start)));
    let y = t.add(cb, insets(abs(20, 10), None, None, None, f(AnchorSide::SelfStart)));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x).0, 300.0);
    assert_eq!(rel(&l, cb, y).0, 220.0);
}

#[test]
fn in_a_vertical_containing_block() {
    // vertical-rl: the block axis runs right to left. The anchor is the first block (40 wide
    // at the right edge, 80 high from the top); top: anchor(--a bottom) puts the box under it.
    let mut t = T::root();
    let cb = t.add(t.root, Style { position: Position::Relative, writing_mode: VRL, width: Size::px(400), height: Size::px(300), ..Style::default() });
    t.add(cb, named(Style { width: Size::px(40), height: Size::px(80), ..Style::default() }, A));
    let x = t.add(cb, insets(abs(20, 10), f(AnchorSide::Bottom), f(AnchorSide::Left), None, None));
    let l = t.layout800();
    // right: anchor(--a left): its right edge on the anchor's left (360).
    assert_eq!(rel(&l, cb, x), (340.0, 80.0, 20.0, 10.0));
}

// --- which anchor ------------------------------------------------------------------------------

#[test]
fn the_last_box_with_the_name_in_tree_order_wins() {
    // §2.3: "the last element in tree order".
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let second = t.add(cb, named(Style { margin: m4(0, 0, 0, 200), width: Size::px(10), height: Size::px(10), ..Style::default() }, A));
    let x = t.add(cb, insets(abs(20, 10), None, None, None, f(AnchorSide::Left)));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x).0, rel(&l, cb, second).0);
    assert_eq!(rel(&l, cb, x).0, 200.0);
}

#[test]
fn an_anchor_deep_in_the_containing_block_is_found() {
    // A descendant at any depth, through other positioned boxes' containing blocks.
    let mut t = T::root();
    let cb = t.add(t.root, Style { position: Position::Relative, width: Size::px(400), height: Size::px(300), ..Style::default() });
    let mut p = t.add(cb, Style { padding: pad(5), ..Style::default() });
    for _ in 0..20 {
        p = t.add(p, Style { padding: pad(1), ..Style::default() });
    }
    let inner = t.add(p, Style { position: Position::Relative, height: Size::px(30), ..Style::default() });
    let a = t.add(inner, named(Style { inset: PhysicalSides::new(Inset::px(3), Inset::Auto, Inset::Auto, Inset::px(4)), ..abs(10, 10) }, A));
    let x = t.add(cb, insets(abs(20, 10), f(AnchorSide::Bottom), None, None, f(AnchorSide::Right)));
    let l = t.layout800();
    let (ax, ay, aw, ah) = rel(&l, cb, a);
    assert_eq!((ax, ay), (5.0 + 20.0 + 4.0, 5.0 + 20.0 + 3.0));
    assert_eq!(rel(&l, cb, x), (ax + aw, ay + ah, 20.0, 10.0));
}

#[test]
fn what_is_inside_a_positioned_box_of_the_same_containing_block_is_not_an_anchor() {
    // §2.3: "the last containing block in el's containing block chain before reaching query
    // el's containing block is not absolutely positioned"; the positioned box itself is one,
    // laid out before.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let p = t.add(cb, named(Style { inset: PhysicalSides::new(Inset::px(200), Inset::Auto, Inset::Auto, Inset::px(300)), ..abs(30, 30) }, B));
    t.add(p, named(Style { width: Size::px(5), height: Size::px(5), ..Style::default() }, A));
    let x = t.add(cb, insets(abs(20, 10), Some(AnchorFn::new(Some(B), AnchorSide::Top)), None, None, f(AnchorSide::Left)));
    let l = t.layout800();
    // Left: `A` inside `p` is not taken, the in-flow `A` is (100). Top: `p` itself (200).
    assert_eq!(rel(&l, cb, x).0, 100.0);
    assert_eq!(rel(&l, cb, x).1, 200.0);
}

#[test]
fn a_box_is_not_its_own_anchor_nor_its_descendants() {
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let x = t.add(cb, named(insets(abs(20, 10), None, None, None, f(AnchorSide::Right)), A));
    t.add(x, named(Style { width: Size::px(5), height: Size::px(5), ..Style::default() }, A));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x).0, 180.0);
}

#[test]
fn anchor_scope_hides_names_both_ways() {
    // §2.3 anchor-scope: "scopes the specified anchor names, and lookups for these anchor
    // names, to this element's subtree".
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut scoped = Style::default();
    scoped.anchor.scope = AnchorScopeValue::Names(vec![A]);
    let s = t.add(cb, scoped);
    // A later `A` inside the scope: outside boxes do not see it.
    t.add(s, named(Style { margin: m4(0, 0, 0, 300), width: Size::px(10), height: Size::px(10), ..Style::default() }, A));
    // A box in the scope sees only it.
    let inner = t.add(s, insets(abs(20, 10), None, None, None, f(AnchorSide::Left)));
    let outer = t.add(cb, insets(abs(20, 10), None, None, None, f(AnchorSide::Left)));
    // anchor-scope: all scopes every name.
    let mut all = Style::default();
    all.anchor.scope = AnchorScopeValue::All;
    let s2 = t.add(cb, all);
    let lost = t.add(s2, insets(Style { inset: PhysicalSides::new(Inset::Auto, Inset::Auto, Inset::Auto, Inset::Auto), ..abs(20, 10) }, None, None, None, f(AnchorSide::Left)));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, inner).0, 300.0);
    assert_eq!(rel(&l, cb, outer).0, 100.0);
    // No `A` in its scope: auto, the static position.
    assert_eq!(rel(&l, cb, lost).0, 0.0);
}

#[test]
fn a_positioned_box_placed_before_is_an_anchor_of_those_after() {
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    t.add(cb, named(Style { inset: PhysicalSides::new(Inset::px(150), Inset::Auto, Inset::Auto, Inset::px(250)), ..abs(30, 30) }, B));
    let x = t.add(cb, insets(abs(20, 10), Some(AnchorFn::new(Some(B), AnchorSide::Bottom)), None, None, Some(AnchorFn::new(Some(B), AnchorSide::Right))));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (280.0, 180.0, 20.0, 10.0));
}

#[test]
fn an_inline_box_on_two_lines_anchors_by_its_bounding_rectangle() {
    use inline_util::*;
    // "aaaa bb|bb cc" in 70 px: the named inline box holds "bbbb cc"... broken over two lines.
    let mut p = P::new(70);
    let r = p.root;
    let cb = p.add(r, Style { position: Position::Relative, ..block(base()) });
    p.text(cb, "aaaa ");
    let s = p.add(cb, named(span_style(base()), A));
    p.text(s, "bb cccc");
    let x = p.add(cb, insets(abs(5, 5), f(AnchorSide::Bottom), None, None, f(AnchorSide::Left)));
    let l = p.layout();
    let parts = l.all(s);
    assert!(parts.len() >= 2, "the box is on two lines");
    let left = parts.iter().map(|i| i.x).fold(f32::MAX, f32::min);
    let bottom = parts.iter().map(|i| i.y + i.h).fold(f32::MIN, f32::max);
    let (bx, by, _, _) = l.r(x);
    assert_eq!((bx, by), (left, bottom));
}

// --- anchor-size() -----------------------------------------------------------------------------

#[test]
fn anchor_size_takes_the_anchors_size() {
    // "If the <anchor-size> keyword is omitted, it defaults to ... the axis of the property";
    // the default anchor when no name is given (position-anchor).
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut s = Style { position: Position::Absolute, inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::Auto, Inset::px(0)), ..Style::default() };
    s.anchor.position_anchor = Some(A);
    s.anchor.sizes.width = Some(AnchorSizeFn::new(None, AnchorDim::Same).into());
    s.anchor.sizes.height = Some(AnchorSizeFn::new(None, AnchorDim::Width).into());
    let x = t.add(cb, s.clone());
    // max-width: anchor-size(height) caps a wider box; min-height lifts it.
    let mut c = Style { width: Size::px(200), height: Size::px(5), ..s.clone() };
    c.anchor.sizes = AnchorSizes { max_width: Some(AnchorSizeFn::new(None, AnchorDim::Height).into()), min_height: Some(AnchorSizeFn::new(None, AnchorDim::Block).into()), ..AnchorSizes::default() };
    let y = t.add(cb, c);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (0.0, 0.0, 80.0, 80.0));
    assert_eq!(rel(&l, cb, y), (0.0, 0.0, 40.0, 40.0));
}

#[test]
fn anchor_size_without_an_anchor_takes_its_fallback() {
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut s = Style { position: Position::Absolute, inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::Auto, Inset::px(0)), height: Size::px(10), ..Style::default() };
    let mut w = AnchorSizeFn::new(Some(B), AnchorDim::Width);
    w.fallback = Some(LengthPercentage::px(33));
    s.anchor.sizes.width = Some(w.into());
    let x = t.add(cb, s);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x).2, 33.0);
}

#[test]
fn anchor_functions_inside_math_functions() {
    // css-values-4 §10 over anchor(): calc(anchor(--a right) - 10px), max() and min() of two
    // anchors, clamp(), a product (calc(anchor(--a center) * 0.5)).
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    t.add(cb, named(Style { margin: m4(0, 0, 0, 250), width: Size::px(20), height: Size::px(10), ..Style::default() }, B));
    let ar = || AnchorValue::from(AnchorFn::new(Some(A), AnchorSide::Right));
    let br = || AnchorValue::from(AnchorFn::new(Some(B), AnchorSide::Right));
    let minus = t.add(cb, left_is(abs(5, 5), ar().plus(AnchorValue::Product(Box::new(LengthPercentage::px(10).into()), -1.0))));
    let max = t.add(cb, left_is(abs(5, 5), AnchorValue::Max(vec![ar(), br()])));
    let min = t.add(cb, left_is(abs(5, 5), AnchorValue::Min(vec![ar(), br()])));
    let clamp = t.add(cb, left_is(abs(5, 5), AnchorValue::Clamp(Box::new([LengthPercentage::px(0).into(), br(), LengthPercentage::percent(50.0).into()]))));
    let half = t.add(cb, left_is(abs(5, 5), AnchorValue::Product(Box::new(AnchorFn::new(Some(A), AnchorSide::Center).into()), 0.5)));
    // One anchor() without its anchor and without a fallback: the whole value is invalid
    // (auto: the static position, 0).
    let lost = t.add(cb, left_is(abs(5, 5), AnchorValue::Max(vec![ar(), AnchorFn::new(Some(AnchorName(9)), AnchorSide::Right).into()])));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, minus).0, 170.0);
    assert_eq!(rel(&l, cb, max).0, 270.0);
    assert_eq!(rel(&l, cb, min).0, 180.0);
    assert_eq!(rel(&l, cb, clamp).0, 200.0);
    assert_eq!(rel(&l, cb, half).0, 70.0);
    assert_eq!(rel(&l, cb, lost).0, 0.0);
}

#[test]
fn anchor_size_in_insets_and_margins() {
    // §3.3: anchor-size() is valid in the insets and margins too: top: anchor-size(height)
    // (40), margin-left: calc(anchor-size(width) / 2) (40).
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut s = Style { inset: PhysicalSides::new(Inset::Auto, Inset::Auto, Inset::Auto, Inset::px(0)), ..abs(20, 10) };
    s.anchor.position_anchor = Some(A);
    s.anchor.insets.top = Some(AnchorSizeFn::new(None, AnchorDim::Same).into());
    s.anchor.margins.left = Some(AnchorValue::Product(Box::new(AnchorSizeFn::new(None, AnchorDim::Width).into()), 0.5));
    let x = t.add(cb, s);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (40.0, 40.0, 20.0, 10.0));
    let f = l.child_of(cb, x);
    assert_eq!(f.margin.inline_start, px(40));
}

// --- position-area -----------------------------------------------------------------------------

fn area(first: (AreaAxis, AreaRegion), second: Option<(AreaAxis, AreaRegion)>) -> Style {
    let mut s = abs(20, 10);
    s.anchor.position_anchor = Some(A);
    s.anchor.area = PositionArea::new(first, second);
    s
}

#[test]
fn position_area_top_spans_the_columns_and_centers_on_the_anchor() {
    // "top": the row above the anchor, span-all across; normal alignment toward the anchor
    // (the end, below) and, over all three columns, anchor-center.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let x = t.add(cb, area((AreaAxis::Top, AreaRegion::Start), None));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (130.0, 40.0, 20.0, 10.0));
}

#[test]
fn position_area_bottom_right_starts_at_the_anchors_corner() {
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let x = t.add(cb, area((AreaAxis::Y, AreaRegion::End), Some((AreaAxis::X, AreaRegion::End))));
    let y = t.add(cb, area((AreaAxis::Left, AreaRegion::Start), Some((AreaAxis::Top, AreaRegion::Start))));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (180.0, 90.0, 20.0, 10.0));
    // "left top": toward the anchor, its bottom right corner on the anchor's top left.
    assert_eq!(rel(&l, cb, y), (80.0, 40.0, 20.0, 10.0));
}

#[test]
fn position_area_center_alone_is_the_anchor_box() {
    // An ambiguous keyword alone is repeated: "center center", the anchor's own box, centered.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let x = t.add(cb, area((AreaAxis::Either, AreaRegion::Center), None));
    // Auto size: fit-content, as `normal` is center here and not stretch (empty: 0 x 0,
    // at the center).
    let mut s = area((AreaAxis::Either, AreaRegion::Center), None);
    s.width = Size::Auto;
    s.height = Size::Auto;
    let y = t.add(cb, s);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (130.0, 65.0, 20.0, 10.0));
    assert_eq!(rel(&l, cb, y), (140.0, 70.0, 0.0, 0.0));
}

#[test]
fn position_area_spans_and_logical_keywords() {
    // "span-inline-end block-start" (block-start = top, span from the anchor's start to the
    // containing block's end across): the row above, columns 100..400, aligned to the start.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let x = t.add(cb, area((AreaAxis::Inline, AreaRegion::SpanEnd), Some((AreaAxis::Block, AreaRegion::Start))));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (100.0, 40.0, 20.0, 10.0));
}

#[test]
fn position_area_in_right_to_left_flips_inline_keywords() {
    let mut t = T::root();
    let cb = t.add(t.root, Style { position: Position::Relative, writing_mode: RTL, width: Size::px(400), height: Size::px(300), ..Style::default() });
    t.add(cb, Style { height: Size::px(50), ..Style::default() });
    t.add(cb, named(Style { margin: m4(0, 100, 0, 0), width: Size::px(80), height: Size::px(40), ..Style::default() }, A));
    // "inline-end block-end": left of the anchor (220..300) and below it.
    let x = t.add(cb, area((AreaAxis::Inline, AreaRegion::End), Some((AreaAxis::Block, AreaRegion::End))));
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (200.0, 90.0, 20.0, 10.0));
}

#[test]
fn position_area_without_a_default_anchor_does_nothing() {
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut s = area((AreaAxis::Y, AreaRegion::End), Some((AreaAxis::X, AreaRegion::End)));
    s.anchor.position_anchor = Some(B);
    s.inset = PhysicalSides::new(Inset::px(3), Inset::Auto, Inset::Auto, Inset::px(4));
    let x = t.add(cb, s);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (4.0, 3.0, 20.0, 10.0));
}

#[test]
fn a_box_too_big_for_its_area_shifts_to_stay_in_the_containing_block() {
    // §3.1.3: "If the box overflows its inset-modified containing block, but would still fit
    // within its original containing block, by default it will shift to stay within its
    // original containing block". "right" (columns 180..400) for a 300 px box: moved to 100.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut s = area((AreaAxis::X, AreaRegion::End), Some((AreaAxis::Y, AreaRegion::Center)));
    s.width = Size::px(300);
    let x = t.add(cb, s);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x).0, 100.0);
}

// --- anchor-center -----------------------------------------------------------------------------

#[test]
fn anchor_center_centers_over_the_anchor() {
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut s = Style { inset: PhysicalSides::new(Inset::px(0), Inset::Auto, Inset::Auto, Inset::Auto), ..abs(20, 10) };
    s.anchor.position_anchor = Some(A);
    s.anchor.center = (true, false);
    let x = t.add(cb, s.clone());
    // Near the edge: centred "insofar as possible", kept in the containing block.
    let mut wide = s.clone();
    wide.width = Size::px(300);
    let y = t.add(cb, wide);
    // No default anchor: it behaves as center.
    let mut none = s;
    none.anchor.position_anchor = None;
    let z = t.add(cb, none);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x).0, 130.0);
    assert_eq!(rel(&l, cb, y).0, 0.0);
    assert_eq!(rel(&l, cb, z).0, 190.0);
}

// --- position fallback -------------------------------------------------------------------------

#[test]
fn a_box_that_overflows_tries_its_position_options() {
    // Below the anchor 300 px tall overflows (90 + 300 > 300); the option above it fits.
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let base = insets(abs(20, 30), f(AnchorSide::Bottom), None, None, f(AnchorSide::Left));
    let mut s = Style { height: Size::px(300), ..base.clone() };
    let above = insets(abs(20, 30), None, None, f(AnchorSide::Top), f(AnchorSide::Left));
    s.position_try = vec![above];
    let x = t.add(cb, s.clone());
    // One that fits as it is stays.
    let mut fits = base;
    fits.position_try = s.position_try.clone();
    let y = t.add(cb, fits);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (100.0, 20.0, 20.0, 30.0));
    assert_eq!(rel(&l, cb, y), (100.0, 90.0, 20.0, 30.0));
}

#[test]
fn when_no_option_fits_the_first_is_kept() {
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut s = insets(abs(20, 300), f(AnchorSide::Bottom), None, None, f(AnchorSide::Left));
    s.position_try = vec![insets(abs(20, 300), None, None, f(AnchorSide::Top), f(AnchorSide::Left))];
    let x = t.add(cb, s);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (100.0, 90.0, 20.0, 300.0));
}

#[test]
fn position_try_order_takes_the_largest_area_first() {
    // most-height: the option above (50 high) before the base below (210 high)? No: below is
    // 300 - 90 = 210, above 50: the base first; most-width with left/right options picks the
    // right side (220 wide) over the left (100).
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let left_of = insets(abs(20, 10), Some(AnchorFn::new(Some(A), AnchorSide::Top)), f(AnchorSide::Left), None, None);
    let right_of = insets(abs(20, 10), Some(AnchorFn::new(Some(A), AnchorSide::Top)), None, None, f(AnchorSide::Right));
    let mut s = left_of.clone();
    s.position_try = vec![right_of];
    s.anchor.try_order = PositionTryOrder::MostWidth;
    let x = t.add(cb, s.clone());
    let mut n = s;
    n.anchor.try_order = PositionTryOrder::Normal;
    let y = t.add(cb, n);
    let l = t.layout800();
    assert_eq!(rel(&l, cb, x), (180.0, 50.0, 20.0, 10.0));
    assert_eq!(rel(&l, cb, y), (80.0, 50.0, 20.0, 10.0));
}

// --- position-visibility -----------------------------------------------------------------------

#[test]
fn position_visibility_hides_a_box_without_its_anchors_or_that_overflows() {
    let mut t = T::root();
    let (cb, _) = setup(&mut t);
    let mut missing = insets(abs(20, 10), Some(AnchorFn::new(Some(AnchorName(3)), AnchorSide::Bottom)), None, None, None);
    missing.anchor.visibility = PositionVisibility { anchors_valid: true, ..PositionVisibility::default() };
    let x = t.add(cb, missing.clone());
    let mut found = insets(abs(20, 10), f(AnchorSide::Bottom), None, None, None);
    found.anchor.visibility = missing.anchor.visibility;
    let y = t.add(cb, found);
    let mut over = insets(abs(20, 300), f(AnchorSide::Bottom), None, None, None);
    over.anchor.visibility = PositionVisibility { no_overflow: true, ..PositionVisibility::default() };
    let z = t.add(cb, over);
    let mut hidden_anchor = Style::default();
    hidden_anchor.visibility = Visibility::Hidden;
    t.add(cb, named(Style { height: Size::px(5), ..hidden_anchor }, B));
    let mut av = insets(abs(20, 10), None, None, None, None);
    av.anchor.position_anchor = Some(B);
    av.anchor.visibility = PositionVisibility { anchors_visible: true, ..PositionVisibility::default() };
    let w = t.add(cb, av);
    let _ = t.layout800();
    assert!(t.tree.is_force_hidden(x));
    assert!(!t.tree.is_force_hidden(y));
    assert!(t.tree.is_force_hidden(z));
    assert!(t.tree.is_force_hidden(w));
}

// --- other containing blocks -------------------------------------------------------------------

#[test]
fn the_initial_containing_block_finds_anchors_anywhere() {
    // No positioned ancestor: the anchor may be anywhere in the document.
    let mut t = T::root();
    let p = t.add(t.root, Style { padding: pad(10), ..Style::default() });
    let a = t.add(p, named(Style { margin: m4(0, 0, 0, 50), width: Size::px(30), height: Size::px(20), ..Style::default() }, A));
    let x = t.add(p, insets(abs(20, 10), f(AnchorSide::Bottom), None, None, f(AnchorSide::Right)));
    let l = t.layout800();
    let (ax, ay, aw, ah) = l.r(a);
    assert_eq!(l.r(x), (ax + aw, ay + ah, 20.0, 10.0));
}

#[test]
fn a_grid_areas_box_finds_the_grids_items() {
    use grid_util::*;
    // Three 100 px columns, two 50 px rows; the item in column 2 row 2 is the anchor; the
    // positioned box's containing block is column 3 (its area), yet anchor() measures from it.
    let pg = Style { position: Position::Relative, ..g(&[tp(100), tp(100), tp(100)], &[tp(50), tp(50)]) };
    let item = named(Style::default(), A);
    let mut abs_box = insets(abs(20, 10), f(AnchorSide::Top), None, None, f(AnchorSide::Left));
    abs_box.position = Position::Absolute;
    let (t, c, k) = build(pg, vec![at(item, 2, 3, 2, 3), at(abs_box, 3, 4, 1, 2)]);
    let l = t.layout800();
    let (cx, cy, _, _) = l.r(c);
    let (x, y, _, _) = l.r(k[1]);
    assert_eq!((x - cx, y - cy), (100.0, 50.0));
}

#[test]
fn a_positioned_inline_boxs_boxes_find_anchors_inside_it() {
    use inline_util::*;
    let mut p = P::new(400);
    let r = p.root;
    p.text(r, "aa ");
    let s = p.add(r, Style { position: Position::Relative, ..span_style(base()) });
    p.text(s, "bb ");
    let img = p.image(s, 20, 10, named(Style::default(), A));
    // An `A` outside the inline box is not its descendant: not taken.
    p.image(r, 7, 7, named(Style::default(), A));
    let x = p.add(s, insets(abs(5, 5), f(AnchorSide::Bottom), None, None, f(AnchorSide::Right)));
    let l = p.layout();
    let (ix, iy, iw, ih) = l.r(img);
    let (bx, by, _, _) = l.r(x);
    assert_eq!((bx, by), (ix + iw, iy + ih));
}

// --- many --------------------------------------------------------------------------------------

#[test]
fn three_thousand_boxes_each_with_its_anchor() {
    // Each anchored box looks its anchor up in a map built once: linear in the boxes.
    speed::grows_linearly(3_000, |n| {
        let n = n as u64;
        let mut t = T::root();
        let cb = t.add(t.root, Style { position: Position::Relative, width: Size::px(400), ..Style::default() });
        for i in 0..n {
            t.add(cb, named(Style { height: Size::px(2), width: Size::px(10 + (i % 7) as i32), ..Style::default() }, AnchorName(100 + i)));
        }
        let mut xs = Vec::new();
        for i in 0..n {
            let mut s = insets(abs(5, 2), Some(AnchorFn::new(Some(AnchorName(100 + i)), AnchorSide::Top)), None, None, Some(AnchorFn::new(Some(AnchorName(100 + i)), AnchorSide::Right)));
            if i % 2 == 0 {
                s.anchor.area = PositionArea::new((AreaAxis::X, AreaRegion::End), None);
                s.anchor.position_anchor = Some(AnchorName(100 + i));
                s.anchor.insets = PhysicalSides::default();
            }
            xs.push(t.add(cb, s));
        }
        let start = std::time::Instant::now();
        let l = t.layout800();
        let took = start.elapsed().as_secs_f64();
        for (i, &x) in xs.iter().enumerate() {
            let (px_, py, _, _) = rel(&l, cb, x);
            let w = 10.0 + (i % 7) as f64;
            assert_eq!(px_, w, "box {i}");
            assert_eq!(py, 2.0 * i as f64, "box {i}");
        }
        took
    });
}
