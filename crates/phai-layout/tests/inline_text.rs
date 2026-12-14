//! Inline layout: where lines break (css-text-3 §5, css-text-4 `word-break: manual`), Thai
//! words from the test dictionary, spacing (§9), tabs (§4.2) and the intrinsic sizes of
//! inline content (css-sizing-3 §5). The test font at 20px: letters 10px, spaces 5px, Thai
//! marks 0.

mod inline_util;
use inline_util::*;
use phai_layout::*;

fn para(width: i32, text: &str, st: InlineStyle) -> (P, NodeId) {
    let mut p = P::with(width, block(st));
    let root = p.root;
    let t = p.text_with(root, text, st);
    (p, t)
}

/// A float holding `text` in a root `width` wide: its width is the text's shrink-to-fit size
/// (min-content when `width` is 1, max-content when it is wide).
fn float_width(width: i32, text: &str, st: InlineStyle) -> f32 {
    let mut p = P::with(width, block(st));
    let root = p.root;
    let f = p.add(root, Style { float: Float::Left, inline: st, ..Style::default() });
    p.text_with(f, text, st);
    p.layout().r(f).2
}

// --- Thai ---------------------------------------------------------------------------------

#[test]
fn thai_breaks_between_dictionary_words() {
    // สวัสดี 4 clusters (40px), ครับ 3 (30), ภาษา 4 (40), ไทย 3 (30).
    let (p, _) = para(45, "สวัสดีครับภาษาไทย", base());
    assert_eq!(p.layout().lines(), vec!["สวัสดี", "ครับ", "ภาษา", "ไทย"]);
}

#[test]
fn two_thai_words_share_a_line_when_they_fit() {
    let (p, _) = para(75, "สวัสดีครับภาษาไทย", base());
    assert_eq!(p.layout().lines(), vec!["สวัสดีครับ", "ภาษาไทย"]);
}

#[test]
fn a_thai_word_is_never_split_even_when_it_overflows() {
    let (p, _) = para(10, "เบราว์เซอร์ไผ่", base());
    assert_eq!(p.layout().lines(), vec!["เบราว์เซอร์", "ไผ่"]);
}

#[test]
fn thai_text_breaks_only_at_word_boundaries_from_the_word_list() {
    // 400 words in a fixed order; at every width each line must be whole words.
    let mut seed = 7u32;
    let mut words = Vec::new();
    for _ in 0..400 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        words.push(WORDS[(seed >> 16) as usize % WORDS.len()]);
    }
    let text: String = words.concat();
    for width in [35, 47, 73, 101, 160, 333] {
        let (p, _) = para(width, &text, base());
        let lines = p.layout().lines();
        let mut w = 0;
        for line in &lines {
            let mut rest = line.as_str();
            assert!(!rest.is_empty(), "an empty line at width {width}");
            while !rest.is_empty() {
                assert!(rest.starts_with(words[w]), "width {width}: line {line:?} splits the word {}", words[w]);
                rest = &rest[words[w].len()..];
                w += 1;
            }
        }
        assert_eq!(w, words.len(), "width {width}: every word once");
    }
}

#[test]
fn thai_min_content_is_its_widest_word() {
    // เบราว์เซอร์ is 9 clusters: 90px; never one letter.
    assert_eq!(float_width(1, "ภาษาไทยเบราว์เซอร์ไผ่", base()), 90.0);
}

#[test]
fn thai_max_content_is_the_whole_run() {
    assert_eq!(float_width(800, "ภาษาไทยเบราว์เซอร์ไผ่", base()), 180.0);
}

#[test]
fn word_break_manual_finds_no_thai_words() {
    let st = InlineStyle { word_break: WordBreak::Manual, ..base() };
    let (p, _) = para(45, "สวัสดีครับภาษาไทย", st);
    assert_eq!(p.layout().lines(), vec!["สวัสดีครับภาษาไทย"]);
}

#[test]
fn word_break_break_all_splits_thai_between_clusters_only() {
    let st = InlineStyle { word_break: WordBreak::BreakAll, ..base() };
    let (p, _) = para(25, "สวัสดี", st);
    let lines = p.layout().lines();
    assert_eq!(lines, vec!["สวั", "สดี"]);
    for l in lines {
        assert!(!is_combining(l.chars().next().unwrap()), "{l:?} starts with a mark");
    }
}

#[test]
fn overflow_wrap_anywhere_breaks_a_thai_word_only_when_it_must() {
    let st = InlineStyle { overflow_wrap: OverflowWrap::Anywhere, ..base() };
    let (p, _) = para(45, "ครับเบราว์เซอร์", st);
    // ครับ fits; เบราว์เซอร์ (90px) does not fit anywhere: cut after four clusters.
    assert_eq!(p.layout().lines(), vec!["ครับ", "เบรา", "ว์เซอ", "ร์"]);
}

#[test]
fn thai_and_english_break_where_each_allows() {
    let (p, _) = para(60, "Hello สวัสดีครับ world", base());
    assert_eq!(p.layout().lines(), vec!["Hello", "สวัสดี", "ครับ", "world"]);
}

// --- word-break, overflow-wrap, line-break -------------------------------------------------

#[test]
fn break_all_breaks_latin_words() {
    let st = InlineStyle { word_break: WordBreak::BreakAll, ..base() };
    let (p, _) = para(35, "abcdef", st);
    assert_eq!(p.layout().lines(), vec!["abc", "def"]);
}

#[test]
fn ideographs_break_between_each_other() {
    let (p, _) = para(45, "日本語日本語", base());
    assert_eq!(p.layout().lines(), vec!["日本", "語日", "本語"]);
}

#[test]
fn keep_all_keeps_ideographs_together() {
    let st = InlineStyle { word_break: WordBreak::KeepAll, ..base() };
    let (p, _) = para(45, "日本語日本語", st);
    assert_eq!(p.layout().lines(), vec!["日本語日本語"]);
}

#[test]
fn overflow_wrap_anywhere_cuts_a_long_word() {
    let st = InlineStyle { overflow_wrap: OverflowWrap::Anywhere, ..base() };
    let (p, _) = para(35, "abcdefgh", st);
    assert_eq!(p.layout().lines(), vec!["abc", "def", "gh"]);
}

#[test]
fn overflow_wrap_break_word_lays_out_the_same() {
    let st = InlineStyle { overflow_wrap: OverflowWrap::BreakWord, ..base() };
    let (p, _) = para(35, "abcdefgh", st);
    assert_eq!(p.layout().lines(), vec!["abc", "def", "gh"]);
}

#[test]
fn overflow_wrap_takes_a_real_opportunity_first() {
    let st = InlineStyle { overflow_wrap: OverflowWrap::BreakWord, ..base() };
    let (p, _) = para(35, "ab cdefgh", st);
    assert_eq!(p.layout().lines(), vec!["ab", "cde", "fgh"]);
}

#[test]
fn overflow_wrap_anywhere_counts_in_min_content() {
    let st = InlineStyle { overflow_wrap: OverflowWrap::Anywhere, ..base() };
    assert_eq!(float_width(1, "abcdefgh", st), 10.0);
}

#[test]
fn overflow_wrap_break_word_does_not_count_in_min_content() {
    // "soft wrap opportunities introduced by 'break-word' are not considered when calculating
    // min-content intrinsic sizes".
    let st = InlineStyle { overflow_wrap: OverflowWrap::BreakWord, ..base() };
    assert_eq!(float_width(1, "abcdefgh", st), 80.0);
}

#[test]
fn word_break_break_word_is_overflow_wrap_anywhere() {
    let st = InlineStyle { word_break: WordBreak::BreakWord, ..base() };
    assert_eq!(float_width(1, "abcdefgh", st), 10.0);
    let (p, _) = para(35, "abcdefgh", st);
    assert_eq!(p.layout().lines(), vec!["abc", "def", "gh"]);
}

#[test]
fn overflow_wrap_has_no_effect_without_wrapping() {
    let st = InlineStyle { overflow_wrap: OverflowWrap::Anywhere, ..base() }.with_white_space("nowrap");
    let (p, _) = para(35, "abcdefgh", st);
    assert_eq!(p.layout().lines(), vec!["abcdefgh"]);
}

#[test]
fn line_break_anywhere_breaks_everywhere() {
    let st = InlineStyle { line_break: LineBreak::Anywhere, ..base() };
    let (p, _) = para(25, "abc def", st);
    assert_eq!(p.layout().lines(), vec!["ab", "c d", "ef"]);
}

#[test]
fn a_nowrap_inline_box_moves_whole() {
    let mut p = P::new(60);
    let r = p.root;
    p.text(r, "aaa ");
    let s = p.span(r, base().with_white_space("nowrap"));
    p.text_with(s, "bbb ccc", base().with_white_space("nowrap"));
    p.text(r, " ddd");
    assert_eq!(p.layout().lines(), vec!["aaa", "bbb ccc", "ddd"]);
}

#[test]
fn a_word_runs_across_inline_boxes() {
    // No break between "ab" and "cd": inline box boundaries "do not introduce a forced line
    // break or soft wrap opportunity".
    let mut p = P::new(30);
    let r = p.root;
    p.text(r, "xx ab");
    let s = p.span(r, base());
    let cd = p.text(s, "cd");
    let l = p.layout();
    assert_eq!(l.lines(), vec!["xx", "abcd"]);
    assert_eq!(l.r(cd).0, 20.0);
}

#[test]
fn the_break_before_an_inline_box_is_at_its_margin_edge() {
    // "For soft wrap opportunities before the first ... character of a box, the break occurs
    // immediately before ... the box (at its margin edge)": the box's padding goes with it.
    let mut p = P::new(40);
    let r = p.root;
    p.text(r, "aaa ");
    let s = p.add(r, Style { padding: PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::px(8)), ..span_style(base()) });
    let b = p.text(s, "bb");
    let l = p.layout();
    assert_eq!(l.r(s).1, 20.0);
    assert_eq!(l.r(b), (8.0, 20.0, 20.0, 20.0));
}

#[test]
fn a_hyphen_is_a_break_opportunity() {
    let (p, _) = para(50, "abc-def", base());
    assert_eq!(p.layout().lines(), vec!["abc-", "def"]);
}

#[test]
fn zero_width_space_is_a_break_opportunity() {
    let (p, _) = para(40, "abc\u{200B}def", base());
    assert_eq!(p.layout().lines().len(), 2);
}

#[test]
fn no_break_space_does_not_break() {
    let (p, _) = para(30, "aa\u{A0}bb", base());
    assert_eq!(p.layout().lines(), vec!["aa\u{A0}bb"]);
}

// --- spacing and tabs -----------------------------------------------------------------------

#[test]
fn letter_spacing_goes_between_letters_not_at_the_line_end() {
    let st = InlineStyle { letter_spacing: px(2), ..base() };
    let (p, t) = para(800, "abc", st);
    assert_eq!(p.layout().r(t).2, 34.0);
}

#[test]
fn letter_spacing_is_per_character_unit_not_per_mark() {
    let st = InlineStyle { letter_spacing: px(2), ..base() };
    let (p, t) = para(800, "สวัสดี", st);
    assert_eq!(p.layout().r(t).2, 46.0);
}

#[test]
fn word_spacing_goes_on_each_space() {
    let st = InlineStyle { word_spacing: px(4), ..base() };
    let (p, t) = para(800, "a b c", st);
    assert_eq!(p.layout().r(t).2, 48.0);
}

#[test]
fn word_spacing_goes_on_no_break_space_too() {
    let st = InlineStyle { word_spacing: px(4), ..base() };
    let (p, t) = para(800, "a\u{A0}b", st);
    assert_eq!(p.layout().r(t).2, 34.0);
}

#[test]
fn word_spacing_not_on_zero_width_space() {
    let st = InlineStyle { word_spacing: px(4), ..base() };
    let (p, t) = para(800, "a\u{200B}b", st);
    assert_eq!(p.layout().r(t).2, 20.0);
}

#[test]
fn a_tab_goes_to_the_next_stop() {
    // tab-size 8 spaces of 5px: stops every 40px.
    let (p, t) = para(800, "a\tb", base().with_white_space("pre"));
    assert_eq!(p.layout().r(t).2, 50.0);
}

#[test]
fn a_tab_closer_than_half_a_ch_goes_one_stop_further() {
    let st = InlineStyle { tab_size: TabSize::Length(px(23)), ..base().with_white_space("pre") };
    let (p, t) = para(800, "aa\tb", st);
    // At 20 the next stop, 23, is 3px away (less than 5): the one after, 46.
    assert_eq!(p.layout().r(t).2, 56.0);
}

#[test]
fn a_tab_size_of_zero_renders_no_tab() {
    let st = InlineStyle { tab_size: TabSize::Spaces(0.0), ..base().with_white_space("pre") };
    let (p, t) = para(800, "a\tb", st);
    assert_eq!(p.layout().r(t).2, 20.0);
}

// --- intrinsic sizes ---------------------------------------------------------------------

#[test]
fn max_content_is_the_longest_forced_line() {
    assert_eq!(float_width(800, "aaa\nbbbbb\ncc", base().with_white_space("pre")), 50.0);
}

#[test]
fn min_content_is_the_longest_word() {
    assert_eq!(float_width(1, "aaa bbbbb cc", base()), 50.0);
}

#[test]
fn max_content_puts_all_on_one_line() {
    assert_eq!(float_width(800, "aaa bbbbb cc", base()), 110.0);
}

#[test]
fn text_indent_counts_in_intrinsic_sizes() {
    let st = InlineStyle { text_indent: TextIndent { length: LengthPercentage::px(20), ..TextIndent::default() }, ..base() };
    assert_eq!(float_width(800, "aaa bbbbb", st), 105.0);
    assert_eq!(float_width(1, "aaa bbbbb", st), 50.0);
}

#[test]
fn a_percentage_text_indent_is_zero_in_intrinsic_sizes() {
    let st = InlineStyle { text_indent: TextIndent { length: LengthPercentage::percent(50.0), ..TextIndent::default() }, ..base() };
    assert_eq!(float_width(800, "aaa bbbbb", st), 85.0);
}

#[test]
fn inline_box_padding_counts_in_intrinsic_sizes() {
    let mut p = P::new(1);
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, inline: base(), ..Style::default() });
    let s = p.add(f, Style { padding: PhysicalSides::new(LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::ZERO, LengthPercentage::px(15)), ..span_style(base()) });
    p.text(s, "abc de");
    // The padding sticks to "abc": 45.
    assert_eq!(p.layout().r(f).2, 45.0);
}

#[test]
fn atomic_inlines_count_in_intrinsic_sizes() {
    let mut p = P::new(1);
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, inline: base(), ..Style::default() });
    p.text(f, "ab ");
    p.image(f, 60, 10, Style::default());
    p.text(f, " cd");
    assert_eq!(p.layout().r(f).2, 60.0);
    let mut p = P::new(800);
    let r = p.root;
    let f = p.add(r, Style { float: Float::Left, inline: base(), ..Style::default() });
    p.text(f, "ab ");
    p.image(f, 60, 10, Style::default());
    p.text(f, " cd");
    assert_eq!(p.layout().r(f).2, 110.0);
}

#[test]
fn hanging_spaces_do_not_count_in_intrinsic_sizes() {
    assert_eq!(float_width(800, "abc   ", base().with_white_space("pre-wrap")), 30.0);
}

#[test]
fn a_text_run_on_its_own_is_a_flex_item() {
    let mut p = P::new(800);
    let r = p.root;
    let flex = p.add(r, Style { display_inner: DisplayInner::Flex, inline: base(), ..Style::default() });
    let t = p.text(flex, "aa bb");
    let l = p.layout();
    assert_eq!(l.r(t).2, 45.0);
    assert_eq!(l.lines(), vec!["aa bb"]);
}

// --- text pieces ---------------------------------------------------------------------------

#[test]
fn a_piece_knows_where_its_text_came_from() {
    let (p, t) = para(800, "  hello   world ", base());
    let l = p.layout();
    let it = l.of(t);
    assert_eq!(it.text.as_deref(), Some("hello world"));
    assert_eq!(it.source, Some(2..15));
}

#[test]
fn non_text_fragments_have_no_piece() {
    let (p, _) = para(800, "abc", base());
    let l = p.layout();
    assert_eq!(l.items[0].text, None);
    assert_eq!(p.tree.text_piece(&l.doc.root.fragment), None);
}

#[test]
fn the_piece_table_does_not_grow_with_relayouts() {
    let (mut p, t) = para(100, "aaaa bbbb cccc dddd eeee ffff", base());
    for i in 0..300 {
        p.tree.set_text(t, if i % 2 == 0 { "aaaa bbbb cccc dddd eeee" } else { "aaaa bbbb cccc dddd eeee ffff" });
        let _ = p.layout();
    }
    assert!(p.tree.text_pieces_kept() < 200, "kept {}", p.tree.text_pieces_kept());
}
