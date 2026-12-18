//! Flex layout must not do square work: 10,000 items in a wrapped container.

mod common;
mod flex_util;
mod speed;
use common::*;
use flex_util::*;
use speed::grows_linearly;

/// `n` items of 10 x 10 wrapped in a container 1,000 wide, 100 to a line: the layout's time.
fn wrapped(n: usize) -> f64 {
    let mut t = T::root();
    let c = t.add(t.root, Style { flex_wrap: FlexWrap::Wrap, width: Size::px(1000), ..flex() });
    let mut last = c;
    for i in 0..n {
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
    let took = start.elapsed().as_secs_f64();
    // 100 items per line, n / 100 lines of 10 px.
    let lines = n.div_ceil(100) as f64;
    assert_eq!(l.r(c).3, lines * 10.0);
    assert_eq!(l.r(last), (990.0, (lines - 1.0) * 10.0, 10.0, 10.0));
    took
}

#[test]
fn ten_thousand_wrapped_items_stay_fast() {
    grows_linearly(10_000, wrapped);
}

#[test]
fn ten_thousand_items_in_one_line_shrink_fast() {
    grows_linearly(10_000, |n| {
        let mut t = T::root();
        let c = t.add(t.root, Style { width: Size::px(1000), ..flex() });
        let mut ids = Vec::new();
        for i in 0..n {
            let mut s = fx(0.0, 1.0, 1);
            s.min_width = Size::px(0);
            if i % 2 == 0 {
                s.max_width = Size::Length(Au(30));
            }
            ids.push(t.add(c, s));
        }
        let start = std::time::Instant::now();
        let l = t.layout800();
        let took = start.elapsed().as_secs_f64();
        if n == 10_000 {
            // 10,000 px of bases in 1,000: each shrinks to 0.1 px (6 au).
            assert_eq!(l.r(ids[1]).2, 0.1);
        }
        took
    });
}
