//! Block fragmentation in pages (css-break-3): class A breaks between boxes, margins at breaks
//! (§5.2), boxes split across pages (§5.3), break-before/after/inside (§3), monolithic boxes
//! (§4.1), box-decoration-break (§5.4).

mod break_util;
mod common;
use break_util::*;
use common::*;

#[test]
fn blocks_that_fit_stay_on_one_page() {
    let mut t = T::root();
    let a = t.add(t.root, hb(30));
    let b = t.add(t.root, hb(40));
    let p = paged(&t, 100, 100);
    assert_eq!(p.len(), 1);
    assert_eq!(on_pages(&p, a), vec![(0, (0.0, 0.0, 100.0, 30.0))]);
    assert_eq!(on_pages(&p, b), vec![(0, (0.0, 30.0, 100.0, 40.0))]);
}

#[test]
fn a_block_that_does_not_fit_breaks_inside() {
    // A block with no children is cut where the page ends: "its content box extends to fill
    // any remaining fragmentainer extent ... before the content resumes on the next
    // fragmentainer".
    let mut t = T::root();
    t.add(t.root, hb(60));
    let b = t.add(t.root, hb(80));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, b), vec![(0, (0.0, 60.0, 100.0, 40.0)), (1, (0.0, 0.0, 100.0, 40.0))]);
}

#[test]
fn a_monolithic_box_moves_to_the_next_page() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let i = {
        let r = t.root;
        img(&mut t, r, 50, 80)
    };
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, i), vec![(1, (0.0, 0.0, 50.0, 80.0))]);
}

#[test]
fn a_monolithic_box_taller_than_a_page_overflows_it() {
    // "the UA must not break at the top of the page".
    let mut t = T::root();
    let i = {
        let r = t.root;
        img(&mut t, r, 50, 250)
    };
    let after = t.add(t.root, hb(10));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, i), vec![(0, (0.0, 0.0, 50.0, 250.0))]);
    assert_eq!(pages_of(&p, after), vec![1]);
}

#[test]
fn many_pages() {
    let mut t = T::root();
    let ids: Vec<NodeId> = (0..10).map(|_| t.add(t.root, hb(30))).collect();
    let p = paged(&t, 100, 100);
    assert_eq!(p.len(), 3);
    assert_eq!(on_pages(&p, ids[3]), vec![(0, (0.0, 90.0, 100.0, 10.0)), (1, (0.0, 0.0, 100.0, 20.0))]);
    assert_eq!(on_pages(&p, ids[9]), vec![(2, (0.0, 70.0, 100.0, 30.0))]);
}

#[test]
fn the_root_is_cut_with_its_children() {
    let mut t = T::root();
    t.add(t.root, hb(150));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, t.root), vec![(0, (0.0, 0.0, 100.0, 100.0)), (1, (0.0, 0.0, 100.0, 50.0))]);
}

#[test]
fn a_margin_at_an_unforced_break_is_truncated() {
    // "When an unforced break occurs before or after a block-level box, any margins adjoining
    // the break are truncated to zero."
    let mut t = T::root();
    t.add(t.root, hb(70));
    let i = t.add(t.root, with_margin(Style { overflow_y: Overflow::Auto, overflow_x: Overflow::Auto, ..hb(40) }, 20, 0));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, i), vec![(1, (0.0, 0.0, 100.0, 40.0))]);
}

#[test]
fn a_margin_after_a_forced_break_is_kept() {
    // "When a forced break occurs there, adjoining margins before the break are truncated, but
    // margins after the break are preserved."
    let mut t = T::root();
    t.add(t.root, with_margin(hb(20), 0, 30));
    let b = t.add(t.root, before(with_margin(hb(20), 15, 0), BreakBetween::Page));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, b), vec![(1, (0.0, 15.0, 100.0, 20.0))]);
}

#[test]
fn break_before_page_forces_a_break() {
    let mut t = T::root();
    let a = t.add(t.root, hb(20));
    let b = t.add(t.root, before(hb(20), BreakBetween::Page));
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, a), vec![0]);
    assert_eq!(on_pages(&p, b), vec![(1, (0.0, 0.0, 100.0, 20.0))]);
}

#[test]
fn break_after_page_forces_a_break() {
    let mut t = T::root();
    t.add(t.root, after(hb(20), BreakBetween::Page));
    let b = t.add(t.root, hb(20));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, b), vec![(1, (0.0, 0.0, 100.0, 20.0))]);
}

#[test]
fn left_right_recto_verso_are_page_breaks() {
    // "left: Force one or two page breaks ... so that the next page is formatted as a left
    // page". Pages progress left to right: the first page is a right page (recto), the
    // second a left page; a break to a right page from the first leaves the second blank.
    for (v, page) in [(BreakBetween::Left, 1), (BreakBetween::Right, 2), (BreakBetween::Recto, 2), (BreakBetween::Verso, 1)] {
        let mut t = T::root();
        t.add(t.root, hb(20));
        let b = t.add(t.root, before(hb(20), v));
        let p = paged(&t, 100, 100);
        assert_eq!(pages_of(&p, b), vec![page], "{v:?}");
        assert_eq!(p.len(), page + 1, "{v:?}");
    }
}

#[test]
fn a_blank_page_holds_only_the_root() {
    let mut t = T::root();
    let a = t.add(t.root, hb(20));
    t.add(t.root, before(hb(20), BreakBetween::Right));
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, a), vec![0]);
    assert_eq!(p[1].boxes().len(), 1);
}

#[test]
fn pages_progress_right_to_left_in_rtl() {
    // In a right-to-left progression the first page is a left page.
    let mut t = T::new(Style { writing_mode: RTL, ..Style::default() });
    t.add(t.root, Style { writing_mode: RTL, ..hb(20) });
    let b = t.add(t.root, before(Style { writing_mode: RTL, ..hb(20) }, BreakBetween::Left));
    assert_eq!(pages_of(&paged(&t, 100, 100), b), vec![2]);
}

#[test]
fn the_later_side_wins() {
    // "When left, right, recto, and/or verso are combined, the value specified on the latest
    // element in the flow wins."
    let mut t = T::root();
    t.add(t.root, after(hb(20), BreakBetween::Right));
    let b = t.add(t.root, before(hb(20), BreakBetween::Left));
    assert_eq!(pages_of(&paged(&t, 100, 100), b), vec![1]);
}

#[test]
fn max_height_counts_the_break_as_progress() {
    // "The extra block size contributed by fragmenting the box ... contributes progress towards
    // any specified limits on the box's block size": 20 and a 50px image (70, under the
    // max-height of 75) start at 70; the image is pushed past the 10 left, making 80 of
    // progress, so the box stops at 75 (45 on page 2) and the image overflows it.
    let mut t = T::root();
    t.add(t.root, hb(70));
    let b = t.add(t.root, Style { max_height: Size::px(75), ..Style::default() });
    t.add(b, hb(20));
    let i = { img(&mut t, b, 10, 50) };
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, i), vec![(1, (0.0, 0.0, 10.0, 50.0))]);
    assert_eq!(on_pages(&p, b), vec![(0, (0.0, 70.0, 100.0, 30.0)), (1, (0.0, 0.0, 100.0, 45.0))]);
    // Without max-height it holds all 80.
    let mut t = T::root();
    t.add(t.root, hb(70));
    let b = t.add(t.root, Style::default());
    t.add(b, hb(20));
    img(&mut t, b, 10, 50);
    assert_eq!(on_pages(&paged(&t, 100, 100), b)[1], (1, (0.0, 0.0, 100.0, 50.0)));
}

#[test]
fn a_column_break_does_nothing_in_pages() {
    // "If the forced break is not contained within a matching type of fragmentation context,
    // then the forced break has no effect."
    let mut t = T::root();
    t.add(t.root, hb(20));
    let b = t.add(t.root, before(hb(20), BreakBetween::Column));
    assert_eq!(pages_of(&paged(&t, 100, 100), b), vec![0]);
}

#[test]
fn a_forced_break_at_the_start_of_the_flow_does_nothing() {
    // "breaks are only allowed between siblings": none before the first box.
    let mut t = T::root();
    let a = t.add(t.root, before(hb(20), BreakBetween::Page));
    let p = paged(&t, 100, 100);
    assert_eq!(p.len(), 1);
    assert_eq!(pages_of(&p, a), vec![0]);
}

#[test]
fn break_before_propagates_from_a_first_child() {
    // "a 'break-before' value on a first in-flow child box is propagated to its container".
    let mut t = T::root();
    t.add(t.root, hb(20));
    let wrap = t.add(t.root, Style::default());
    let inner = t.add(wrap, before(hb(20), BreakBetween::Page));
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, wrap), vec![1]);
    assert_eq!(on_pages(&p, inner), vec![(1, (0.0, 0.0, 100.0, 20.0))]);
}

#[test]
fn break_after_propagates_from_a_last_child() {
    let mut t = T::root();
    let wrap = t.add(t.root, Style::default());
    t.add(wrap, after(hb(20), BreakBetween::Page));
    let b = t.add(t.root, hb(20));
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, wrap), vec![0]);
    assert_eq!(pages_of(&p, b), vec![1]);
}

#[test]
fn two_forced_breaks_at_one_point_make_one_break() {
    let mut t = T::root();
    t.add(t.root, after(hb(20), BreakBetween::Page));
    let b = t.add(t.root, before(hb(20), BreakBetween::Page));
    let p = paged(&t, 100, 100);
    assert_eq!(p.len(), 2);
    assert_eq!(pages_of(&p, b), vec![1]);
}

#[test]
fn break_inside_avoid_moves_a_box_on_whole() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let b = t.add(t.root, inside(Style::default(), BreakInside::Avoid));
    t.add(b, hb(25));
    t.add(b, hb(25));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, b), vec![(1, (0.0, 0.0, 100.0, 50.0))]);
}

#[test]
fn break_inside_avoid_page_is_honoured_in_pages() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let b = t.add(t.root, inside(Style::default(), BreakInside::AvoidPage));
    t.add(b, hb(25));
    t.add(b, hb(25));
    assert_eq!(pages_of(&paged(&t, 100, 100), b), vec![1]);
}

#[test]
fn break_inside_avoid_column_is_ignored_in_pages() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let b = t.add(t.root, inside(Style::default(), BreakInside::AvoidColumn));
    t.add(b, hb(25));
    t.add(b, hb(25));
    assert_eq!(pages_of(&paged(&t, 100, 100), b), vec![0, 1]);
}

#[test]
fn break_inside_avoid_on_a_box_taller_than_a_page_breaks_anyway() {
    // "If that still does not lead to sufficient break points, then rules 1, 2 and 4 are
    // dropped".
    let mut t = T::root();
    let b = t.add(t.root, inside(Style::default(), BreakInside::Avoid));
    let c: Vec<NodeId> = (0..3).map(|_| t.add(b, hb(50))).collect();
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, b), vec![0, 1]);
    assert_eq!(on_pages(&p, c[2]), vec![(1, (0.0, 0.0, 100.0, 50.0))]);
}

#[test]
fn break_before_avoid_moves_the_break_earlier() {
    // Rule 1: a break between a and b is not allowed; the break goes before a.
    let mut t = T::root();
    t.add(t.root, hb(40));
    let a = t.add(t.root, Style { overflow_y: Overflow::Auto, ..hb(40) });
    let b = t.add(t.root, before(Style { overflow_y: Overflow::Auto, ..hb(40) }, BreakBetween::Avoid));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, a), vec![(1, (0.0, 0.0, 100.0, 40.0))]);
    assert_eq!(on_pages(&p, b), vec![(1, (0.0, 40.0, 100.0, 40.0))]);
}

#[test]
fn break_after_avoid_moves_the_break_earlier() {
    let mut t = T::root();
    t.add(t.root, hb(40));
    let a = t.add(t.root, after(Style { overflow_y: Overflow::Auto, ..hb(40) }, BreakBetween::Avoid));
    t.add(t.root, Style { overflow_y: Overflow::Auto, ..hb(40) });
    assert_eq!(pages_of(&paged(&t, 100, 100), a), vec![1]);
}

#[test]
fn avoid_that_cannot_be_kept_is_dropped() {
    // Every break is avoided: the content still breaks where it must.
    let mut t = T::root();
    let ids: Vec<NodeId> = (0..3)
        .map(|_| t.add(t.root, after(before(Style { overflow_y: Overflow::Auto, ..hb(40) }, BreakBetween::Avoid), BreakBetween::Avoid)))
        .collect();
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, ids[1]), vec![0]);
    assert_eq!(on_pages(&p, ids[2]), vec![(1, (0.0, 0.0, 100.0, 40.0))]);
}

#[test]
fn a_nested_box_splits_with_its_parent() {
    let mut t = T::root();
    let outer = t.add(t.root, Style { padding: pad(5), ..Style::default() });
    let inner = t.add(outer, hb(150));
    let p = paged(&t, 100, 100);
    // slice: the top padding on the first piece, the bottom on the last.
    assert_eq!(on_pages(&p, outer), vec![(0, (0.0, 0.0, 100.0, 100.0)), (1, (0.0, 0.0, 100.0, 60.0))]);
    assert_eq!(on_pages(&p, inner), vec![(0, (5.0, 5.0, 90.0, 95.0)), (1, (5.0, 0.0, 90.0, 55.0))]);
}

#[test]
fn box_decoration_break_clone_wraps_each_piece() {
    // "Each box fragment is independently wrapped with the border, padding, and margin."
    let mut t = T::root();
    let outer = t.add(t.root, Style { padding: pad(5), box_decoration_break: BoxDecorationBreak::Clone, ..Style::default() });
    let inner = t.add(outer, hb(150));
    let p = paged(&t, 100, 100);
    // 90 of the inner box on the first page (5 kept at its end for the padding), the 60 left
    // on the second below the cloned 5.
    assert_eq!(on_pages(&p, outer), vec![(0, (0.0, 0.0, 100.0, 100.0)), (1, (0.0, 0.0, 100.0, 70.0))]);
    assert_eq!(on_pages(&p, inner), vec![(0, (5.0, 5.0, 90.0, 90.0)), (1, (5.0, 5.0, 90.0, 60.0))]);
}

#[test]
fn a_fixed_height_box_counts_the_break_as_progress() {
    // "The extra block size contributed by fragmenting the box ... contributes progress towards
    // any specified limits on the box's block size."
    let mut t = T::root();
    t.add(t.root, hb(70));
    let b = t.add(t.root, hb(50));
    t.add(b, Style { overflow_y: Overflow::Auto, ..hb(20) });
    let after = t.add(t.root, hb(10));
    let p = paged(&t, 100, 100);
    // b starts at 70 with 30 left: its 50 run to 20 on page 2; its child (20, monolithic, at
    // its top) fits on page 1.
    assert_eq!(on_pages(&p, b), vec![(0, (0.0, 70.0, 100.0, 30.0)), (1, (0.0, 0.0, 100.0, 20.0))]);
    assert_eq!(on_pages(&p, after), vec![(1, (0.0, 20.0, 100.0, 10.0))]);
}

#[test]
fn an_auto_height_box_grows_by_what_its_break_pushed() {
    // "A fragmentation break that pushes content to the next fragmentainer effectively
    // increases the block size of a box's contents."
    let mut t = T::root();
    let b = t.add(t.root, Style::default());
    t.add(b, hb(70));
    let i = img(&mut t, b, 10, 50);
    let after = t.add(t.root, hb(10));
    let p = paged(&t, 100, 100);
    assert_eq!(on_pages(&p, i), vec![(1, (0.0, 0.0, 10.0, 50.0))]);
    assert_eq!(on_pages(&p, b), vec![(0, (0.0, 0.0, 100.0, 100.0)), (1, (0.0, 0.0, 100.0, 50.0))]);
    assert_eq!(on_pages(&p, after), vec![(1, (0.0, 50.0, 100.0, 10.0))]);
}

#[test]
fn a_zero_height_box_stays_before_the_break() {
    // "a zero-sized box fragment ... must appear on the earlier side of a fragmentation break if
    // it is able to fit within the fragmentainer".
    let mut t = T::root();
    t.add(t.root, hb(100));
    let z = t.add(t.root, hb(0));
    t.add(t.root, hb(10));
    assert_eq!(on_pages(&paged(&t, 100, 100), z), vec![(0, (0.0, 100.0, 100.0, 0.0))]);
}

#[test]
fn a_scroll_container_is_monolithic() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let s = t.add(t.root, Style { overflow_y: Overflow::Scroll, ..hb(60) });
    assert_eq!(pages_of(&paged(&t, 100, 100), s), vec![1]);
}

#[test]
fn overflow_hidden_with_auto_height_still_breaks() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let s = t.add(t.root, Style { overflow_y: Overflow::Hidden, ..Style::default() });
    t.add(s, hb(60));
    assert_eq!(pages_of(&paged(&t, 100, 100), s), vec![0, 1]);
}

#[test]
fn a_box_in_another_writing_mode_is_monolithic() {
    let mut t = T::root();
    t.add(t.root, hb(60));
    let v = t.add(t.root, Style { writing_mode: VRL, width: Size::px(30), height: Size::px(60), ..Style::default() });
    assert_eq!(pages_of(&paged(&t, 100, 100), v), vec![1]);
}

#[test]
fn pages_of_different_sizes() {
    let mut t = T::root();
    t.add(t.root, hb(250));
    let doc = layout_document(&t.tree, t.root, PhysicalSize::from_px(100, 100));
    let f = fragment_flow(&t.tree, &doc.root, doc.writing_mode, BreakKind::Page, &[Au::from_px(100), Au::from_px(50)]);
    let sizes: Vec<f64> = f.iter().map(|p| p[0].fragment.size.block.to_f64_px()).collect();
    assert_eq!(sizes, vec![100.0, 50.0, 50.0, 50.0]);
}

#[test]
fn page_rows_in_a_vertical_writing_mode() {
    // The fragmentation direction is the root's block axis: right to left in vertical-rl.
    let v = |s: Style| Style { writing_mode: VRL, ..s };
    let mut t = T::new(v(Style::default()));
    let a = t.add(t.root, v(Style { width: Size::px(60), ..Style::default() }));
    let b = t.add(t.root, v(Style { width: Size::px(60), overflow_x: Overflow::Auto, ..Style::default() }));
    let p = paged(&t, 100, 100);
    assert_eq!(pages_of(&p, a), vec![0]);
    assert_eq!(on_pages(&p, b), vec![(1, (40.0, 0.0, 60.0, 100.0))]);
}
