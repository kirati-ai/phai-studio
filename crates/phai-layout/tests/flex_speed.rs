//! Flex layout must not do square work: 10,000 items in a wrapped container.

mod common;
mod flex_util;
use common::*;
use flex_util::*;

#[test]
fn ten_thousand_wrapped_items_stay_fast() {
    let mut t = T::root();
    let c = t.add(t.root, Style { flex_wrap: FlexWrap::Wrap, width: Size::px(1000), ..flex() });
    let mut last = c;
    for i in 0..10_000 {
        // A few reordered, a few growing, to exercise the sort and the freeze loop.
        let mut s = sized(10, 10);
        if i % 97 == 0 {
            s.order = 0;
        }
        if i % 101 == 0 {
            s.flex_grow = 1.0;
        }
        last = t.add(c, s);
    }
    let start = std::time::Instant::now();
    let l = t.layout(1200, 800);
    let took = start.elapsed();
    // 100 items per line, 100 lines of 10 px.
    assert_eq!(l.r(c).3, 1000.0);
    assert_eq!(l.r(last), (990.0, 990.0, 10.0, 10.0));
    assert!(took.as_secs_f64() < 2.0, "10,000 flex items took {:?}", took);
}

#[test]
fn ten_thousand_items_in_one_line_shrink_fast() {
    let mut t = T::root();
    let c = t.add(t.root, Style { width: Size::px(1000), ..flex() });
    let mut ids = Vec::new();
    for i in 0..10_000 {
        let mut s = fx(0.0, 1.0, 1);
        s.min_width = Size::px(0);
        if i % 2 == 0 {
            s.max_width = Size::Length(Au(30));
        }
        ids.push(t.add(c, s));
    }
    let start = std::time::Instant::now();
    let l = t.layout800();
    assert!(start.elapsed().as_secs_f64() < 2.0);
    // 10,000 px of bases in 1,000: each shrinks to 0.1 px (6 au).
    assert_eq!(l.r(ids[1]).2, 0.1);
}
