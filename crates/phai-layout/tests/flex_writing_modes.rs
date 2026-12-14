//! Flex directions in every writing mode and direction (css-flexbox-1 §5.1, css-writing-modes-4
//! §6): row and column, reversed, rtl, vertical-rl and vertical-lr, orthogonal items.

mod common;
mod flex_util;
use common::*;
use flex_util::*;

#[test]
fn column_stacks_items_and_stretches_their_widths() {
    let (t, c, k) = build(flex_dir(FlexDirection::Column), vec![sized(-1, 50), sized(-1, 100)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (0.0, 0.0, 800.0, 50.0));
    assert_eq!(l.r(k[1]), (0.0, 50.0, 800.0, 100.0));
    assert_eq!(l.r(c).3, 150.0);
}

#[test]
fn column_reverse_in_a_definite_height() {
    let c = Style { height: Size::px(300), ..flex_dir(FlexDirection::ColumnReverse) };
    let (t, _, k) = build(c, vec![sized(-1, 50), sized(-1, 100)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).1, l.r(k[1]).1), (250.0, 150.0));
}

#[test]
fn column_reverse_with_auto_height() {
    let (t, c, k) = build(flex_dir(FlexDirection::ColumnReverse), vec![sized(-1, 50), sized(-1, 100)]);
    let l = t.layout800();
    assert_eq!(l.r(c).3, 150.0);
    assert_eq!((l.r(k[0]).1, l.r(k[1]).1), (100.0, 0.0));
}

#[test]
fn column_grow_in_a_definite_height() {
    let c = Style { height: Size::px(300), ..flex_dir(FlexDirection::Column) };
    let (t, _, k) = build(c, vec![fx(1.0, 1.0, 0), fx(2.0, 1.0, 0)]);
    let l = t.layout800();
    assert_eq!(l.r(k[0]).3, 100.0);
    assert_eq!(l.r(k[1]), (0.0, 100.0, 800.0, 200.0));
}

#[test]
fn column_items_keep_their_content_height() {
    // min-height auto: the content size suggestion is the content's 100 (§4.5).
    let mut t = T::root();
    let c = t.add(t.root, Style { height: Size::px(50), ..flex_dir(FlexDirection::Column) });
    let item = t.add(c, Style::default());
    t.add(item, sized(-1, 100));
    let other = t.add(c, sized(-1, 30));
    let l = t.layout800();
    assert_eq!(l.r(item).3, 100.0);
    assert_eq!(l.r(other).1, 100.0);
}

#[test]
fn column_item_with_text() {
    let mut t = T::root();
    let c = t.add(t.root, flex_dir(FlexDirection::Column));
    let x = t.add_text(c, text(30, 100, 20));
    assert_eq!(t.layout800().r(x), (0.0, 0.0, 800.0, 20.0));
}

#[test]
fn column_item_fit_content_width_when_not_stretched() {
    let mut t = T::root();
    let c = t.add(t.root, Style { align_items: ai(SelfPosition::FlexStart), ..flex_dir(FlexDirection::Column) });
    let item = add_text_item(&mut t, c, Style::default(), text(30, 100, 20));
    assert_eq!(t.layout800().r(item), (0.0, 0.0, 100.0, 20.0));
}

#[test]
fn row_reverse_starts_at_the_right() {
    let (t, _, k) = build(flex_dir(FlexDirection::RowReverse), vec![sized(100, 10), sized(200, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (700.0, 500.0));
}

#[test]
fn rtl_row_starts_at_the_right() {
    let c = Style { writing_mode: RTL, ..flex() };
    let (t, _, k) = build(c, vec![sized(100, 10), sized(200, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (700.0, 500.0));
}

#[test]
fn rtl_row_reverse_starts_at_the_left() {
    let c = Style { writing_mode: RTL, ..flex_dir(FlexDirection::RowReverse) };
    let (t, _, k) = build(c, vec![sized(100, 10), sized(200, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (0.0, 100.0));
}

#[test]
fn rtl_row_reverse_justify_flex_end() {
    let c = Style { writing_mode: RTL, justify_content: jc(ContentPosition::FlexEnd), ..flex_dir(FlexDirection::RowReverse) };
    let (t, _, k) = build(c, vec![sized(100, 10), sized(200, 10)]);
    let l = t.layout800();
    assert_eq!((l.r(k[0]).0, l.r(k[1]).0), (500.0, 600.0));
}

#[test]
fn rtl_auto_margin_start() {
    // In rtl the item's margin-left is its main-end margin.
    let c = Style { writing_mode: RTL, ..flex() };
    let s = Style { margin: PhysicalSides::new(Margin::px(0), Margin::px(0), Margin::px(0), Margin::Auto), ..sized(100, 10) };
    let (t, _, k) = build(c, vec![s]);
    assert_eq!(t.layout800().r(k[0]).0, 700.0);
}

#[test]
fn vertical_rl_row_runs_top_to_bottom() {
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let c = t.add(t.root, Style { writing_mode: VRL, width: Size::px(300), ..flex() });
    let a = t.add(c, Style { writing_mode: VRL, ..sized(-1, 100) });
    let b = t.add(c, Style { writing_mode: VRL, ..sized(-1, 50) });
    let l = t.layout800();
    assert_eq!(l.r(a), (500.0, 0.0, 300.0, 100.0));
    assert_eq!(l.r(b), (500.0, 100.0, 300.0, 50.0));
}

#[test]
fn vertical_rl_column_runs_right_to_left() {
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let c = t.add(t.root, Style { writing_mode: VRL, ..flex_dir(FlexDirection::Column) });
    let a = t.add(c, Style { writing_mode: VRL, ..sized(100, -1) });
    let b = t.add(c, Style { writing_mode: VRL, ..sized(50, -1) });
    let l = t.layout800();
    assert_eq!(l.r(c), (650.0, 0.0, 150.0, 600.0));
    assert_eq!(l.r(a), (700.0, 0.0, 100.0, 600.0));
    assert_eq!(l.r(b), (650.0, 0.0, 50.0, 600.0));
}

#[test]
fn vertical_rl_column_reverse_starts_at_the_left() {
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let c = t.add(t.root, Style { writing_mode: VRL, width: Size::px(300), ..flex_dir(FlexDirection::ColumnReverse) });
    let a = t.add(c, Style { writing_mode: VRL, ..sized(100, -1) });
    let b = t.add(c, Style { writing_mode: VRL, ..sized(50, -1) });
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(b).0), (500.0, 600.0));
}

#[test]
fn vertical_rl_column_wrap_reverse_with_align_content() {
    // Column in vertical-rl: main is horizontal (right to left), cross is vertical; wrap-
    // reverse puts cross-start at the bottom: the first line at the bottom of 200.
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let c = t.add(
        t.root,
        Style {
            writing_mode: VRL,
            width: Size::px(250),
            height: Size::px(200),
            flex_wrap: FlexWrap::WrapReverse,
            align_content: jc(ContentPosition::FlexStart),
            ..flex_dir(FlexDirection::Column)
        },
    );
    let k: Vec<NodeId> = (0..3).map(|_| t.add(c, Style { writing_mode: VRL, ..sized(100, 30) })).collect();
    let l = t.layout800();
    assert_eq!(l.r(k[0]), (700.0, 170.0, 100.0, 30.0));
    assert_eq!(l.r(k[1]), (600.0, 170.0, 100.0, 30.0));
    assert_eq!(l.r(k[2]), (700.0, 140.0, 100.0, 30.0));
}

#[test]
fn vertical_rl_rtl_row_starts_at_the_bottom() {
    let wm = WritingMode::new(BlockFlow::VerticalRl, Direction::Rtl);
    let mut t = T::new(Style { writing_mode: wm, ..Style::default() });
    let c = t.add(t.root, Style { writing_mode: wm, width: Size::px(300), ..flex() });
    let a = t.add(c, Style { writing_mode: wm, ..sized(-1, 100) });
    let b = t.add(c, Style { writing_mode: wm, ..sized(-1, 50) });
    let l = t.layout800();
    assert_eq!((l.r(a).1, l.r(b).1), (500.0, 450.0));
}

#[test]
fn vertical_lr_column_runs_left_to_right() {
    let mut t = T::new(Style { writing_mode: VLR, ..Style::default() });
    let c = t.add(t.root, Style { writing_mode: VLR, ..flex_dir(FlexDirection::Column) });
    let a = t.add(c, Style { writing_mode: VLR, ..sized(100, -1) });
    let b = t.add(c, Style { writing_mode: VLR, ..sized(50, -1) });
    let l = t.layout800();
    assert_eq!((l.r(a).0, l.r(b).0), (0.0, 100.0));
}

#[test]
fn orthogonal_item_in_a_row() {
    // A vertical-rl item in a horizontal row: its width is its block size and the main
    // size; its height (its inline size) is stretched to the line.
    let c = Style { height: Size::px(200), ..flex() };
    let (t, _, k) = build(c, vec![Style { writing_mode: VRL, ..sized(50, -1) }]);
    assert_eq!(t.layout800().r(k[0]), (0.0, 0.0, 50.0, 200.0));
}

#[test]
fn horizontal_flex_container_in_a_vertical_parent() {
    // An orthogonal flex container: its inline size (width) fits its items, its height is
    // the vertical-rl parent's inline size.
    let mut t = T::new(Style { writing_mode: VRL, ..Style::default() });
    let c = t.add(t.root, flex());
    let a = t.add(c, sized(100, -1));
    let b = t.add(c, sized(60, -1));
    let l = t.layout800();
    assert_eq!(l.r(c).2, 160.0);
    assert_eq!(l.r(a).3, l.r(c).3);
    assert_eq!(l.r(b).0 - l.r(a).0, 100.0);
}
