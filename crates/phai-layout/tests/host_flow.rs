//! A foreign block container in phai-layout's block flow (`LayoutHost::layout_in_flow`): the
//! host lays out its lines and its floats through `FloatSpace`, phai-layout everything around
//! it (CSS 2.2 §9.5 floats, §9.5.2 clear, §8.3.1 margins). The fake host here lays out words
//! of fixed widths in lines of a fixed height, as a browser's inline layout would beside floats.

mod common;
mod speed;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use common::*;

#[derive(Clone, Copy)]
enum Item {
    Word(i32),
    Float(Float, i32, i32),
    /// A forced break with `clear` (`<br clear=...>`).
    Clear(Clear),
}

#[derive(Default)]
struct Host {
    content: HashMap<NodeId, Vec<Item>>,
    line: i32,
    /// What each layout found: its lines (block offset, inline start) and its floats.
    lines: RefCell<HashMap<NodeId, Vec<(Au, Au)>>>,
    floats: RefCell<HashMap<NodeId, Vec<LogicalVec>>>,
    calls: RefCell<u32>,
}

impl LayoutHost for Host {
    fn intrinsic_sizes(&self, _: NodeId) -> IntrinsicSizes {
        IntrinsicSizes::ZERO
    }
    fn layout(&self, node: NodeId, input: &HostLayoutInput) -> HostLayoutOutput {
        // Laid out with no floats around it.
        struct None_(Au);
        impl FloatSpace for None_ {
            fn is_empty(&self) -> bool {
                true
            }
            fn line_space(&self, _: Au, _: Au) -> (Au, Au, bool) {
                (Au::ZERO, self.0, false)
            }
            fn next_change(&self, _: Au) -> Option<Au> {
                None
            }
            fn place_float(&mut self, f: &FloatBox) -> LogicalVec {
                LogicalVec::new(Au::ZERO, f.not_above)
            }
            fn clearance(&self, _: Clear) -> Option<Au> {
                None
            }
        }
        self.layout_in_flow(node, input, &mut None_(input.inline_size))
    }
    fn layout_in_flow(&self, node: NodeId, _input: &HostLayoutInput, floats: &mut dyn FloatSpace) -> HostLayoutOutput {
        *self.calls.borrow_mut() += 1;
        let line = px(self.line);
        let mut lines = Vec::new();
        let mut placed = Vec::new();
        let mut y = Au::ZERO;
        // The current line: its start, its end, how much is used.
        let mut cur: Option<(Au, Au, Au)> = None;
        for item in self.content.get(&node).cloned().unwrap_or_default() {
            match item {
                Item::Float(float, w, h) => {
                    placed.push(floats.place_float(&FloatBox { float, clear: Clear::None, size: LogicalSize::new(px(w), px(h)), not_above: y }));
                    // The line it was met in is shortened by it (CSS 2.2 §9.5).
                    if let Some((_, _, used)) = cur {
                        let (s2, e2, _) = floats.line_space(y, line);
                        cur = Some((s2, e2, used));
                    }
                }
                Item::Clear(c) => {
                    if cur.take().is_some() {
                        y += line;
                    }
                    if let Some(c) = floats.clearance(c) {
                        y = y.max(c);
                    }
                }
                Item::Word(w) => {
                    let w = px(w);
                    loop {
                        let (s, e, used) = match cur {
                            Some(c) => c,
                            None => {
                                let (s, e, _) = floats.line_space(y, line);
                                if e - s < w {
                                    if let Some(n) = floats.next_change(y) {
                                        y = n;
                                        continue;
                                    }
                                }
                                lines.push((y, s));
                                (s, e, Au::ZERO)
                            }
                        };
                        if used.is_zero() || used + w <= e - s {
                            cur = Some((s, e, used + w));
                            break;
                        }
                        cur = None;
                        y += line;
                    }
                }
            }
        }
        if cur.is_some() {
            y += line;
        }
        let first = if lines.is_empty() { None } else { Some(line * 4 / 5) };
        self.lines.borrow_mut().insert(node, lines);
        self.floats.borrow_mut().insert(node, placed);
        HostLayoutOutput { content_block_size: y, first_baseline: first, last_baseline: first.map(|_| y - line / 5) }
    }
}

struct Scene {
    t: T,
    host: Host,
}

impl Scene {
    fn new(root: Style) -> Scene {
        Scene { t: T::new(root), host: Host { line: 20, ..Host::default() } }
    }
    fn ifc(&mut self, style: Style, items: &[Item]) -> NodeId {
        let id = self.t.tree.add_foreign(style);
        self.t.tree.append_child(self.t.root, id);
        self.host.content.insert(id, items.to_vec());
        id
    }
    fn layout(&self) -> HashMap<NodeId, Rect> {
        let doc = with_layout_host(&self.t.tree, &self.host, || layout_document(&self.t.tree, self.t.root, PhysicalSize::from_px(300, 600)));
        doc.boxes().into_iter().map(|b| (b.node, to_px(b.border_box))).collect()
    }
    fn lines(&self, id: NodeId) -> Vec<(f64, f64)> {
        self.host.lines.borrow()[&id].iter().map(|(y, s)| (y.to_f64_px(), s.to_f64_px())).collect()
    }
    fn floats(&self, id: NodeId) -> Vec<(f64, f64)> {
        self.host.floats.borrow()[&id].iter().map(|v| (v.inline.to_f64_px(), v.block.to_f64_px())).collect()
    }
}

fn words(n: usize, w: i32) -> Vec<Item> {
    vec![Item::Word(w); n]
}

#[test]
fn lines_go_beside_a_float_before_the_box() {
    let mut s = Scene::new(Style::default());
    let f = s.t.add(s.t.root, Style { float: Float::Left, width: Size::px(100), height: Size::px(50), ..Style::default() });
    let a = s.ifc(Style::default(), &words(10, 50));
    let r = s.layout();
    assert_eq!(r[&f], (0.0, 0.0, 100.0, 50.0));
    // 200 px beside the float until 50: four words a line; the third line (40..60) still
    // touches it.
    assert_eq!(s.lines(a), vec![(0.0, 100.0), (20.0, 100.0), (40.0, 100.0)]);
    assert_eq!(r[&a], (0.0, 0.0, 300.0, 60.0));
}

#[test]
fn a_word_too_wide_beside_the_float_goes_below_it() {
    let mut s = Scene::new(Style::default());
    s.t.add(s.t.root, Style { float: Float::Left, width: Size::px(200), height: Size::px(50), ..Style::default() });
    let a = s.ifc(Style::default(), &words(1, 150));
    s.layout();
    assert_eq!(s.lines(a), vec![(50.0, 0.0)]);
}

#[test]
fn a_float_in_the_content_is_placed_in_the_formatting_context() {
    let mut s = Scene::new(Style::default());
    let a = s.ifc(Style::default(), &[Item::Word(50), Item::Float(Float::Right, 80, 30), Item::Word(50), Item::Word(100), Item::Word(50)]);
    // A box after it that avoids floats sits beside the host's float while it lasts.
    let b = s.t.add(s.t.root, Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, height: Size::px(10), ..Style::default() });
    let r = s.layout();
    // The float at the right of the first line; lines 220 wide: 50 + 50 + 100, then 50.
    assert_eq!(s.floats(a), vec![(220.0, 0.0)]);
    assert_eq!(s.lines(a), vec![(0.0, 0.0), (20.0, 0.0)]);
    assert_eq!(r[&a].3, 40.0);
    // The float reaches 30 < 40: the next box is below it, at full width.
    assert_eq!(r[&b], (0.0, 40.0, 300.0, 10.0));
}

#[test]
fn a_later_box_sees_the_hosts_float() {
    let mut s = Scene::new(Style::default());
    let a = s.ifc(Style::default(), &[Item::Float(Float::Left, 100, 200), Item::Word(10)]);
    let b = s.t.add(s.t.root, Style { overflow_x: Overflow::Hidden, overflow_y: Overflow::Hidden, height: Size::px(10), ..Style::default() });
    let c = s.ifc(Style::default(), &words(1, 10));
    let r = s.layout();
    assert_eq!(s.floats(a), vec![(0.0, 0.0)]);
    assert_eq!(s.lines(a), vec![(0.0, 100.0)]);
    assert_eq!(r[&b], (100.0, 20.0, 200.0, 10.0));
    // The next host box's line starts beside the same float.
    assert_eq!(s.lines(c), vec![(0.0, 100.0)]);
    assert_eq!(r[&c].1, 30.0);
}

#[test]
fn clear_in_the_content_goes_below_the_floats() {
    let mut s = Scene::new(Style::default());
    s.t.add(s.t.root, Style { float: Float::Left, width: Size::px(100), height: Size::px(50), ..Style::default() });
    let a = s.ifc(Style::default(), &[Item::Word(10), Item::Clear(Clear::Left), Item::Word(10)]);
    s.layout();
    assert_eq!(s.lines(a), vec![(0.0, 100.0), (50.0, 0.0)]);
}

#[test]
fn margins_and_floats_waiting_for_a_position() {
    // A float in a box whose top margin still collapses waits for its position (float.rs);
    // the host's box settles it at its own border edge.
    let mut s = Scene::new(Style::default());
    let p = s.t.add(s.t.root, Style { margin: mv(0, 20), height: Size::px(10), ..Style::default() });
    let a = s.ifc(Style { margin: mv(10, 0), ..Style::default() }, &[Item::Float(Float::Left, 50, 50), Item::Word(10)]);
    let r = s.layout();
    // max(20, 10) after p's 10: the box at 30, its float at its top, its line beside it.
    assert_eq!(r[&p].1, 0.0);
    assert_eq!(r[&a].1, 30.0);
    assert_eq!(s.floats(a), vec![(0.0, 0.0)]);
    assert_eq!(s.lines(a), vec![(0.0, 50.0)]);
}

#[test]
fn an_empty_host_box_lets_margins_collapse_through_it() {
    let mut s = Scene::new(Style::default());
    let x = s.t.add(s.t.root, Style { margin: mv(0, 20), height: Size::px(10), ..Style::default() });
    s.ifc(Style::default(), &[]);
    let y = s.t.add(s.t.root, Style { margin: mv(30, 0), height: Size::px(10), ..Style::default() });
    let r = s.layout();
    assert_eq!(r[&x].1, 0.0);
    assert_eq!(r[&y].1, 40.0);
}

#[test]
fn rtl_offsets_are_from_the_inline_start() {
    let mut s = Scene::new(Style { writing_mode: RTL, ..Style::default() });
    s.t.add(s.t.root, Style { writing_mode: RTL, float: Float::Left, width: Size::px(100), height: Size::px(50), ..Style::default() });
    let a = s.ifc(Style { writing_mode: RTL, ..Style::default() }, &[Item::Word(50), Item::Float(Float::InlineStart, 60, 10)]);
    s.layout();
    // The left float is at the line's end in rtl: lines start at the right edge (offset 0).
    assert_eq!(s.lines(a), vec![(0.0, 0.0)]);
    // inline-start in rtl is the right: the float's margin box at the inline start.
    assert_eq!(s.floats(a), vec![(0.0, 0.0)]);
}

#[test]
fn a_host_box_is_kept_until_the_floats_around_it_change() {
    // No float around it: a change after it leaves it as it was.
    let mut s = Scene::new(Style::default());
    s.ifc(Style::default(), &words(3, 10));
    let b = s.t.add(s.t.root, Style { height: Size::px(10), ..Style::default() });
    s.layout();
    let calls = *s.host.calls.borrow();
    s.t.tree.set_style(b, Style { height: Size::px(20), ..Style::default() });
    s.layout();
    assert_eq!(*s.host.calls.borrow(), calls, "kept");
    // A float before it grows: its lines move.
    let mut s = Scene::new(Style::default());
    let f = s.t.add(s.t.root, Style { float: Float::Left, width: Size::px(100), height: Size::px(50), ..Style::default() });
    let a = s.ifc(Style::default(), &words(3, 10));
    s.layout();
    assert_eq!(s.lines(a), vec![(0.0, 100.0)]);
    s.t.tree.set_style(f, Style { float: Float::Left, width: Size::px(150), height: Size::px(50), ..Style::default() });
    s.layout();
    assert_eq!(s.lines(a), vec![(0.0, 150.0)]);
}

#[test]
fn two_thousand_host_boxes_with_floats_stay_linear() {
    speed::grows_linearly(2_000, |n| {
        let mut s = Scene::new(Style::default());
        for i in 0..n {
            s.ifc(Style::default(), &[Item::Float(if i % 2 == 0 { Float::Left } else { Float::Right }, 30, 25), Item::Word(40), Item::Word(40)]);
        }
        let start = Instant::now();
        let r = s.layout();
        let took = start.elapsed().as_secs_f64();
        // The root holds its floats: the last one reaches 5 px below the last line (CSS 2.2 §10.6.7).
        assert_eq!(r[&s.t.root].3, n as f64 * 20.0 + 5.0);
        took
    });
}
