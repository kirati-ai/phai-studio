//! Breaks between lines (css-break-3 §3.3 'orphans', 'widows'; §4.4 rule 3), class B breaks,
//! and lines with blocks.

mod break_util;
mod common;
use break_util::*;
use common::*;

/// A paragraph 40px wide of `n` lines under a block `pre` px tall.
fn para(n: usize, pre: i32, style: Style) -> (T, NodeId, NodeId) {
    let mut t = T::root();
    if pre > 0 {
        t.add(t.root, hb(pre));
    }
    let p = t.add(t.root, Style { width: Size::px(40), ..style });
    let r = lines(&mut t, p, n);
    (t, p, r)
}

fn count(pages: &[DocumentLayout], run: NodeId) -> Vec<usize> {
    let mut c = vec![0; pages.len()];
    for (p, _) in on_pages(pages, run) {
        c[p] += 1;
    }
    c
}

#[test]
fn a_paragraph_breaks_between_lines() {
    let (t, p, r) = para(10, 0, Style::default());
    let pg = paged(&t, 100, 100);
    // Six lines of 16 fit in 100.
    assert_eq!(count(&pg, r), vec![6, 4]);
    let tops = line_tops(&pg, r);
    assert_eq!(tops[5], (0, 80.0));
    assert_eq!(tops[6], (1, 0.0));
    assert_eq!(on_pages(&pg, p), vec![(0, (0.0, 0.0, 40.0, 100.0)), (1, (0.0, 0.0, 40.0, 64.0))]);
}

#[test]
fn widows_move_lines_to_the_next_page() {
    // "The 'widows' property specifies the minimum number of line boxes of a block container
    // that must be left in a fragment after a break."
    let (t, _, r) = para(10, 0, ow(Style::default(), 2, 5));
    assert_eq!(count(&paged(&t, 100, 100), r), vec![5, 5]);
}

#[test]
fn orphans_move_the_paragraph_on_whole() {
    // "The 'orphans' property specifies the minimum number of line boxes in a block container
    // that must be left in a fragment before a fragmentation break." Five lines fit under the
    // 10px block, orphans 7 asks for more: the break goes before the paragraph.
    let (t, p, r) = para(10, 10, ow(Style::default(), 7, 2));
    let pg = paged(&t, 100, 100);
    assert_eq!(pages_of(&pg, p), vec![1, 2]);
    // On its own page six lines fit, fewer than 7: rule 3 "is dropped to provide more break
    // points".
    assert_eq!(count(&pg, r), vec![0, 6, 4]);
}

#[test]
fn the_specs_example_with_four_and_two() {
    // "Suppose ... 'orphans : 4', 'widows : 2', and there is space for 20 lines ... If the block
    // contains 21 or 22 line boxes, the second fragment ... must contain at least two line boxes".
    let (t, _, r) = para(21, 0, ow(Style::default(), 4, 2));
    assert_eq!(count(&paged(&t, 100, 320), r), vec![19, 2]);
    let (t, _, r) = para(20, 0, ow(Style::default(), 4, 2));
    assert_eq!(count(&paged(&t, 100, 320), r), vec![20]);
    let (t, _, r) = para(30, 0, ow(Style::default(), 4, 2));
    assert_eq!(count(&paged(&t, 100, 320), r), vec![20, 10]);
}

#[test]
fn the_specs_example_with_ten_and_twenty() {
    // "Now suppose that 'orphans' is 10, 'widows' is 20, and there are 8 lines available ...
    // If the block contains 9 lines or more, it must NOT be split ..., so it must move as a block
    // to the next page."
    let (t, p, r) = para(9, 192, ow(Style::default(), 10, 20));
    let pg = paged(&t, 100, 320);
    assert_eq!(pages_of(&pg, p), vec![1]);
    assert_eq!(count(&pg, r), vec![0, 9]);
    // "If the block contains 8 lines or fewer, it should be placed on the current page."
    let (t, _, r) = para(8, 192, ow(Style::default(), 10, 20));
    assert_eq!(count(&paged(&t, 100, 320), r), vec![8]);
}

#[test]
fn orphans_and_widows_count_the_lines_of_this_fragment() {
    // A paragraph across three pages: each break leaves at least 2 lines either side.
    let (t, _, r) = para(14, 0, Style::default());
    assert_eq!(count(&paged(&t, 100, 100), r), vec![6, 6, 2]);
    let (t, _, r) = para(13, 0, Style::default());
    assert_eq!(count(&paged(&t, 100, 100), r), vec![6, 5, 2]);
}

#[test]
fn orphans_of_one_and_widows_of_one() {
    let (t, _, r) = para(7, 0, ow(Style::default(), 1, 1));
    assert_eq!(count(&paged(&t, 100, 100), r), vec![6, 1]);
}

#[test]
fn widows_bigger_than_the_paragraph_move_it_on() {
    // Under a 40px block, 3 lines fit; 4 lines with widows 2 leave 1: the break goes before the
    // third line (2 and 2).
    let (t, _, r) = para(5, 40, Style::default());
    assert_eq!(count(&paged(&t, 100, 100), r), vec![3, 2]);
    let (t, _, r) = para(4, 52, Style::default());
    assert_eq!(count(&paged(&t, 100, 100), r), vec![2, 2]);
}

#[test]
fn a_line_is_never_cut() {
    // Lines are monolithic: a line that would cross the page edge moves whole.
    let (t, _, r) = para(3, 90, ow(Style::default(), 1, 1));
    let pg = paged(&t, 100, 100);
    assert_eq!(line_tops(&pg, r), vec![(1, 0.0), (1, 16.0), (1, 32.0)]);
}

#[test]
fn a_block_between_lines_is_a_class_a_break() {
    let mut t = T::root();
    let p = t.add(t.root, Style { width: Size::px(40), ..Style::default() });
    let r1 = lines(&mut t, p, 5);
    let blk = t.add(p, hb(30));
    let r2 = lines(&mut t, p, 3);
    let pg = paged(&t, 100, 100);
    // 80 of lines, the 30px block breaks inside (it has no content: it fills the page and goes
    // on), then the lines.
    assert_eq!(pages_of(&pg, r1), vec![0, 0, 0, 0, 0]);
    assert_eq!(on_pages(&pg, blk), vec![(0, (0.0, 80.0, 40.0, 20.0)), (1, (0.0, 0.0, 40.0, 10.0))]);
    assert_eq!(line_tops(&pg, r2), vec![(1, 10.0), (1, 26.0), (1, 42.0)]);
}

#[test]
fn break_inside_avoid_keeps_a_paragraph_together() {
    let (t, p, r) = para(5, 40, inside(Style::default(), BreakInside::Avoid));
    let pg = paged(&t, 100, 100);
    assert_eq!(pages_of(&pg, p), vec![1]);
    assert_eq!(count(&pg, r), vec![0, 5]);
}

#[test]
fn lines_in_nested_boxes() {
    let mut t = T::root();
    let outer = t.add(t.root, Style { padding: pad(4), width: Size::px(48), ..Style::default() });
    let p = t.add(outer, Style::default());
    let r = lines(&mut t, p, 8);
    let pg = paged(&t, 100, 100);
    // 4 + 6 lines (96) = 100: six on the first page.
    assert_eq!(count(&pg, r), vec![6, 2]);
    assert_eq!(on_pages(&pg, outer)[1], (1, (0.0, 0.0, 56.0, 36.0)));
}
