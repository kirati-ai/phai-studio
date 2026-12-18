# phai-layout against Chrome

The tests' expected numbers were written from the specifications alone. This check lays out the
same box trees in Chrome and compares every box.

## How it works

- `tests/common/html.rs` turns a `BoxTree<Style>` into an HTML page. Each box becomes an element
  with `data-n` set to its `NodeId`, and every property is written inline, so nothing inherits.
  The root is `<html>` and `<body>` is `display: contents`.
  - A text run becomes an inline-block. A zero-height float of pieces inside it gives the
    run's min-content width (`min_inline`) and max-content width (`max_inline`). A
    `min-block-size` sets its line height (`block`). One zero-width box sets both its first and
    last baselines (`baseline`). Everything uses logical properties, so the run follows its
    parent's writing mode. A container that holds measured text gets `font-size: 0`, so it has no
    strut, as in the engine's model for such runs.
  - Every other box gets the font from its style's `InlineStyle`: Ahem at its size, with
    `line-height` and `vertical-align`. The grid properties, `justify-items` and `justify-self`
    are written too.
  - An empty run becomes an empty inline.
  - Until inline layout exists, the engine gives each text run its own line. So two text runs
    side by side in a block container get a `<br>` between them.
  - A replaced box becomes an `<img>` of an SVG with the natural size and ratio.
- `T::layout` (`tests/common/mod.rs`) and the inline tests' `P::layout` (`tests/inline_util/mod.rs`,
  which includes html.rs by `#[path]`) each call `html::dump` in one line. When `PHAI_LAYOUT_DUMP=<dir>`
  is set, each layout is written as `<file>__<test>__<n>.json` holding the page, the viewport and
  every box's border box. Tests keep their assertions. Some layouts are not dumped:
  - those after the first 20 of a test
  - trees with more than 3000 boxes
  - trees more than 500 deep (the HTML parser stops nesting at 512)
- `tools/chrome-check.py` (Python 3, standard library only):
  - puts each layout in an iframe (srcdoc, the layout's viewport size), 120 to a page
  - runs headless Chrome with `--dump-dom` and a throwaway profile under `%TEMP%`
  - measures `getBoundingClientRect` of every `[data-n]` from its iframe's viewport
  - loads Ahem into every frame and waits for it before measuring
  - compares x, y, width and height within 0.02 px
  - writes `report.md` and `results.json` in the dump folder
  - lists any inline property Chrome refused to take, so those cases are known to be not comparable

Running it:

```
set CARGO_TARGET_DIR=%TEMP%\phai-layout-check-target
set PHAI_LAYOUT_DUMP=%TEMP%\phai-layout-dump
cargo test --offline
python tools\chrome-check.py %TEMP%\phai-layout-dump
```

The run takes about 20 s for Chrome and about 1 minute for the tests, because the speed tests run with dumping on.

## Run of 2026-12-14 (third run, with inline layout)

- Chrome 158.0.8127.109, headless, device scale factor 1.
- The engine was the working tree of phai-studio after `dfabfa6`.
- 744 layouts from 651 tests: 725 match Chrome in every box.
- 19 layouts in 18 tests differ.
- `cargo test`: every test passes.
- Earlier runs: HEAD `40d5597` matched 402 of 413 layouts; the second run matched 553 of 561.

| Test file | Layouts | Same | Differ |
|---|---:|---:|---:|
| block_heights | 29 | 29 | 0 |
| block_widths | 28 | 26 | 2 |
| cache_and_speed | 37 | 37 | 0 |
| clearance | 17 | 17 | 0 |
| flex_align | 44 | 44 | 0 |
| flex_intrinsic | 12 | 9 | 3 |
| flex_nesting | 10 | 10 | 0 |
| flex_positioned | 12 | 12 | 0 |
| flex_sizing | 52 | 52 | 0 |
| flex_wrap | 29 | 27 | 2 |
| flex_writing_modes | 20 | 20 | 0 |
| floats | 39 | 38 | 1 |
| grid_align | 35 | 35 | 0 |
| grid_placement | 36 | 36 | 0 |
| grid_positioned | 15 | 15 | 0 |
| grid_speed | 4 | 3 | 1 |
| grid_subgrid | 15 | 14 | 1 |
| grid_tracks | 47 | 47 | 0 |
| inline_boxes | 70 | 64 | 6 |
| inline_lines | 38 | 37 | 1 |
| inline_text | 56 | 54 | 2 |
| margin_collapse | 28 | 28 | 0 |
| positioned | 40 | 40 | 0 |
| replaced | 15 | 15 | 0 |
| writing_modes | 16 | 16 | 0 |

- `cache_and_speed` counts only its first 20 layouts per test.
- Of the inline tests' 156, 136 were checked; the rest are skipped. A case is skipped when it uses:
  - Thai, combining marks or ideographs
  - other characters Ahem cannot draw as the test shaper measures them: format characters,
    U+2028 and the like
  - font 1 (other metrics)

The differences, by cause:

| Cause | Layouts | Who is right |
|---|---:|---|
| 2. `fit-content()` in `width` | 2 | not comparable (Chrome lacks it) |
| 3. `visibility: collapse` on flex items | 3 | Phai (spec) |
| 5. a line beside a float (measured-text stand-in) | 1 | Phai (harness limit) |
| 6. font ascent rounded to whole px | 3 (1 also cause 3) | Phai follows the text; see the proposal |
| 7. trailing preserved spaces hang (`pre-wrap`) | 2 | Phai (spec) |
| 8. letter-spacing at the end of a line | 1 | Phai (spec) |
| 9. vertical writing: the dominant baseline | 2 | Chrome (spec) |
| 10. `sub`, `super`, `middle` offsets | 3 | font data, not comparable |
| 11. `white-space-collapse: discard` | 1 | not comparable (Chrome lacks it) |
| 12. subgrid span from its line names | 1 | unclear; Phai's reading is the likelier |
| 13. 1/60 vs 1/64 px across 1900 grid items | 1 | units, not a bug |

### 1. `height: stretch` with margins that collapse through the parent: the spec agrees with Chrome; the test is wrong

`block_heights::stretch_height_in_definite_parent`: Phai (0, 10, 800, **280**), Chrome (0, 10, 800, **300**).

css-sizing-3 §"Stretch-fit Sizing" says: "if the ancestor element percentages resolve against does
not have a block-start 'border' or 'padding' and is not an independent formatting context, treat
the element's block-start margin as zero ... Do the same for the block-end margin". The example
there (`.outer { height: 200px; margin: 0 }`, `.inner { height: stretch; margin: 10px }`) gives
200. The parent here has no border or padding, so the size is 300, as Chrome has it.

**Fixed (2026-12-14):**
- In block.rs, `layout_flow` now sets `ConstraintSpace::stretch_margins_adjoin` (block-start,
  block-end) for in-flow children when the parent is not an independent formatting context and has
  no border or padding on that side. `resolve_block_constraints` leaves those margins out of the
  stretch size. Floats reset the flag. The flag is part of the cache key, so a change to the
  parent's padding cannot leave a stale size in the cache.
- The test now expects 300.
- New tests: `stretch_height_keeps_a_margin_the_parents_padding_separates` (290) and
  `stretch_height_in_an_independent_formatting_context_keeps_both_margins` (280). Both are the same
  as Chrome.

### 2. `fit-content(<length>)` in `width`: Chrome does not support it, so the cases cannot be compared

`block_widths::fit_content_function_width` (2 layouts). Chrome 158 drops `width: fit-content(250px)`
and lays the box out as `auto`. The report flags such cases as "Chrome does not take". The function
is css-sizing-4 (§3.1, `fit-content(<length-percentage>)`). The engine's numbers follow its
formula, min(max-content, max(min-content, the argument)). There is no browser to check them
against yet.

### 3. `visibility: collapse` on flex items: the spec agrees with Phai, Chrome does not implement it

- `flex_intrinsic::collapsed_items_do_not_count_in_the_main_size`
- `flex_wrap::visibility_collapse_leaves_a_strut`
- `flex_wrap::visibility_collapse_rewraps_lines`

css-flexbox-1 §4.4 says a collapsed item is "removed from rendering entirely, but leaves behind a
'strut' that keeps the flex line's cross-size stable". Chrome treats `collapse` as `hidden` for flex
items. It keeps the item's main size, so the container is 150 wide instead of 100 and later items
do not move up, and it does not re-wrap the lines. Phai follows the spec, and the tests stand.
(Phai makes no fragment for a collapsed item. Chrome still has its box, so the report says
"no box in Phai".)

### 4. A text run in a box narrower than its min-content: Chrome agrees with CSS, and the engine's text model clamps the run

- `flex_sizing::automatic_minimum_is_capped_by_the_specified_size`
- `flex_sizing::automatic_minimum_is_clamped_by_max_width`
- `flex_sizing::explicit_min_width_zero_lets_items_shrink`
- `flex_sizing::scroll_containers_have_no_automatic_minimum`

In all four, the **flex items**, which are what the tests assert, are the same as Chrome. Only the
text run inside them differs. Phai makes the run 50, 120, 100 and 100 wide. Chrome makes it 150,
its min-content width, overflowing the item. The engine's `layout_text` (block.rs) clamps the run
to the available inline size:
`max_inline.min(avail).max(min_inline.min(avail))`.
An unbreakable piece cannot be narrower than itself (css-sizing-3 §2, min-content). It overflows
the line box (css-overflow-3). The run's extent should therefore be at least `min_inline`, which
matters for scrollable overflow later.

**Fixed (2026-12-14):** `layout_text`'s lower bound is now `min_inline`. The new test
`block_widths::a_text_run_is_never_narrower_than_its_min_content` checks it, and Chrome gives the
same. All four flex_sizing layouts now match Chrome.

### 5. A line beside a float: the harness cannot model this one, and the spec agrees with Phai

`floats::a_line_box_shortens_beside_a_float`: Phai puts the run beside the float (100, 0, 700, 20).
Chrome puts the placeholder below the float at full width (0, 30, 800, 20). The placeholder is one
atomic inline. Its shrink-to-fit width is taken against the whole 800 px line, so it does not fit
beside the float and moves down. Real text would break and fill the shortened line, as CSS 2.2 §9.5
says ("line boxes created next to the float are shortened"), and that is what Phai does. Only a
real inline formatting context in the page could check this. That waits for inline layout's
own tests.

### 6. Font ascent rounded to whole pixels: Chrome rounds, Phai does not

- `flex_intrinsic::row_max_content_is_the_sum_of_items`
- `flex_intrinsic::row_max_content_includes_margins_and_gaps`
- `flex_intrinsic::collapsed_items_do_not_count_in_the_main_size` (this one also has cause 3)

These tests put an inline-flex box on a line with the initial 16px font, Ahem in the page, which
has an ascent of 0.8 em. Phai puts the box at y = 2.8: the strut's ascent of 12.8 minus the box's
baseline of 10. Chrome rounds the font's ascent to 13 and puts the box at y = 3. CSS 2.2 §10.8.1
uses the font's A and D and says nothing about rounding them, so Phai's 2.8 follows the text. The
sizes the tests assert are the same in both. Choosing a font size where 0.8 em is a whole number
would remove this noise from the check.

### 7. Trailing preserved spaces in `pre-wrap`: the spec agrees with Phai

- `inline_boxes::hanging_spaces_do_not_move_centred_text`: Phai x = 35, Chrome 27.5.
- `inline_text::hanging_spaces_do_not_count_in_intrinsic_sizes`: Phai 30 wide, Chrome 45.

css-text-3 Phase II, step 4: with `pre-wrap`, "the UA must (unconditionally) hang this sequence,
unless the sequence is followed by a forced line break". §"Hanging Glyphs" says a hanging glyph "is
not considered when measuring the line's contents for fit, alignment, or justification" and "is
also not taken into account when computing intrinsic sizes".

Chrome counts these spaces both when centring and in max-content, as if they only conditionally
hung. Phai follows the spec, and the tests stand.

### 8. Letter-spacing at the end of a line: the spec agrees with Phai

`inline_text::letter_spacing_goes_between_letters_not_at_the_line_end`: Phai 34, Chrome 36.

css-text-3 §"Tracking: the letter-spacing property" says letter-spacing "is not applied at the
beginning or end of a line". Chrome adds it after every letter, including the last.

### 9. Vertical text: Chrome agrees with the spec; Phai uses the alphabetic baseline

- `inline_boxes::vertical_lr_puts_the_line_over_side_on_the_right`: Phai x = 4, Chrome 10.
- `inline_boxes::vertical_rl_puts_the_line_over_side_on_the_right_too`: Phai x = 764, Chrome 770.

css-inline-3 `dominant-baseline: auto` is "Equivalent to 'central' in vertical writing modes when
'text-orientation' is 'mixed' or 'upright'", and `mixed` is the initial value. Chrome centres the
glyphs on the central baseline. The engine aligns on the alphabetic baseline: A over, D under. The
engine and these two tests should change to the central baseline, where the baseline sits halfway
between the over and under edges of the em box. This needs a decision from inline layout's owner.

### 10. `vertical-align: sub | super | middle`: the font data differs, so these cannot be compared

- `vertical_align_sub_lowers`
- `vertical_align_super_raises_by_the_parents_offset`
- `vertical_align_middle_centres_on_half_the_x_height`

css-inline-3 lets the UA take the sub and super offsets from "the parent's font metrics", and
`middle` uses the x-height. The test shaper says x-height 0.5 em, sub 0.2 em and super 0.25 em.
Ahem has x-height 0.8 em, and Chrome uses its own sub and super rules. Neither side is wrong.
Checking these would need a shaper whose numbers match Ahem's OS/2 table.

### 11. `white-space-collapse: discard`: Chrome does not support it

`inline_lines::discard_drops_all_white_space`: Chrome 158 drops the value, so the case cannot be
compared. Phai follows css-text-4.

### 12. A subgrid's span from its line names: the spec text is unclear

`grid_subgrid::subgrid_span_comes_from_its_line_names` uses `subgrid [a] [b] [c]` with an
automatic span. Phai spans 2 tracks, Chrome 1. css-grid-2 §9 says the span "is taken from the
number of explicit tracks specified for that axis by its 'grid-template-*' properties". The names
are "assigned to the lines of the subgrid's explicit grid, one per line": three lines make two
tracks, which is Phai's reading. Chrome takes no tracks from names. This is worth a question to
the CSSWG before either side changes.

### 13. 1/60 px against 1/64 px

`grid_speed::a_relayout_takes_the_items_from_the_cache` #1: 1900 items in fr tracks about 7.98 px
wide. Each column is off by at most 0.002 px, but the error adds up along the row to 0.14 px. These
are app units (1/60) against Chrome's LayoutUnit (1/64), not a bug.

## Proposal: round font ascent and descent as Chrome does? (cause 6)

- CSS 2.2 §10.8.1 uses "A" and "D" from the font. css-inline-3 §"Ascent and Descent Metrics" takes
  them from `sTypoAscender`/`sTypoDescender` (or HHEA). Neither text says anything about rounding.
- Chrome rounds each font's ascent and descent to whole pixels, so `line-height: normal` and
  baselines fall on whole pixels. Ahem at 16px has a 12.8 ascent, and Chrome uses 13.

**Proposal:** the engine stays exact. Rounding belongs to the host's `TextShaper::metrics`, which
already owns font data:
- Phai Browser's shaper rounds ascent and descent to whole px. Pages are built and tested
  against browsers that do this; line heights of 18.4 px instead of 18 px would drift
  paragraphs by a pixel every few lines against what authors see.
- Studio's forms can keep exact metrics or round, as their designers prefer.
- The test shapers stay exact, so the tests keep checking the spec's arithmetic.

This keeps the engine faithful to the text and lets each host match its world. No engine code
changes.

## Run of 2026-12-18: tables

- Chrome 159.0.8154.107, headless, device scale factor 1.
- `tests/common/html.rs` now writes the table display types (`display: table-row` and the
  rest) and the table properties: `table-layout`, `border-collapse`, `border-spacing`,
  `caption-side`, `empty-cells` and `border-style`.
  - Only `<td>` and `<col>` take a span, and the HTML parser drops those outside a table. So a
    spanning cell or column is written as a `<div>` with `data-` spans, and a script makes it a
    `<td>` or `<col>` once the page is parsed.
- The first pass matched 158 of 175 layouts. It found one engine difference, and that is fixed:
  - In the collapsing border model, the table's left and right borders were half of the first
    row's cells' borders (CSS 2.2 §17.6.2).
  - css-tables-3 §3.7.1.1 takes half of the widest border on that edge, as Chrome does.
- After the fix, 159 of 175 layouts matched. The 16 left were then settled: where a WPT test
  decides, the engine follows WPT; where none does, it follows Chrome. The draft is marked "Not
  Ready For Implementation", so the draft's text is noted beside each change.
- WPT's css-tables tentative tests agree with Chrome 159 throughout: every expectation of
  rowspan-height-redistribution (74), caption (29), column-widths (50),
  table-width-redistribution-fixed (93), tbody-height-redistribution (30) and
  table-height-redistribution (73) is met.
- Second pass (the table tests now hold the WPT cases too): 201 of 207 layouts match.

| Test file | Layouts | Same | Differ |
|---|---:|---:|---:|
| table_borders | 31 | 25 | 6 |
| table_height | 71 | 71 | 0 |
| table_more | 22 | 22 | 0 |
| table_structure | 33 | 33 | 0 |
| table_width | 50 | 50 | 0 |

| Cause | Decided by | Now |
|---|---|---|
| T1. collapsed tracks | WPT (spacing, height), Chrome (box places) | same, but 2 not comparable |
| T2. `border-spacing` in vertical writing modes | WPT | same |
| T3. white space kept in an otherwise empty cell | — | 4 not comparable |
| T4. a rowspan's height | WPT | same |
| T5. a table's extra height | WPT | same |
| T6. margins between captions | WPT | same |
| T7. fixed layout: col against cell widths, percentages over 100 % | WPT, Chrome (the col) | same |

- **T1. Collapsed tracks.**
  - A collapsed row takes its share of the table's height and is then taken out with it: three
    rows in a 150px table, one collapsed, leave it 100 tall (WPT visibility-collapse-row-004).
  - A row collapsed itself keeps no border-spacing (visibility-collapse-border-spacing-001). Rows
    collapsed by their row group keep theirs: no WPT test decides, Chrome does so.
  - A collapsed track's box sits where the visible track before it ends, before the spacing, or
    where the next starts when it is the first. A column box over collapsed columns only is 0
    tall. No test decides; the draft does not say ("We need a resolution on what
    visibility:collapse does", issue #478, and §3.11's "border-spacing times the amount of
    previous visible columns/rows plus one" would put it after the spacing). Chrome does this.
  - Not comparable: the harness writes a column as a `<div style="display: table-column">`, and
    Chrome puts a 0×0 one at y 0. A real `<col>` it puts at the row spacing (y 5), as the engine
    does (checked by hand with `<col>`).
- **T2. `border-spacing`.** The first value goes along the table's inline axis, the second
  along its block axis, in every writing mode (WPT css-writing-modes border-spacing-vrl-002,
  -vlr-003, -vlr-005, -vrl-004). The draft (§3.5.2.1): "the first gives the horizontal spacing
  and the second the vertical spacing".
- **T3. White space kept in an otherwise empty cell.** These are cases of
  `white_space_kept_by_white_space_is_content`.
  - Chrome lacks `white-space-collapse: preserve-breaks` (#4).
  - With `pre-wrap`, a trailing space hangs (cause 7), and the width of a kept space in Ahem
    differs from the stand-in's (#2, #3).
  - A run that collapses away entirely has no fragment in Phai (#6).
- **T4. A rowspan's height** (WPT css-tables/tentative/rowspan-height-redistribution.html):
  - Spanning cells are taken inner first: a cell whose rows lie within another's, then the one
    starting higher; over the same rows, the one that needs more.
  - What a cell needs past its rows and the spacing between them goes evenly to the rows it
    spans, other than its first, in which another rowspan starts; else to the rows that are not
    empty and have no length, by their heights; else to the rows with a length, by their
    heights; else all to its last row. So empty rows get none while others can take it.
  - A row reaches at least down to its baseline: a baseline-aligned cell with no line box over
    empty rows makes its first row as tall as it (as Chrome).
  - The draft (§3.10.2): "by running the same algorithm as the column measurement", which
    shares in proportion or equally over all the rows.
- **T5. A table's extra height** (WPT table-height-redistribution.html,
  tbody-height-redistribution.html):
  - It goes by sections. A section with a percentage height first grows to it, from the room
    the table has (a percentage never makes the table taller). The rest goes to the
    table-row-groups, not the header or footer unless there is no other section: those with
    an auto height first, else those with a length, else those with a percentage, by their
    heights or equally when all are 0. A section's length height is a minimum for its rows and
    can make the table taller. A table with sections but no rows gives its height to them.
  - A section passes what it gains to its rows: rows with a percentage (of the section) first
    grow to it; the rest goes to the auto rows (an empty one too), else the rows with a length,
    else those with a percentage, by their heights or equally.
  - Chrome also shares by heights where WPT does not say (rows that all have a length; a lone
    header and footer).
  - The draft (§3.10.5): each auto row gets "its reference size plus the missing height divided
    by the number of auto rows", equal shares, with no sections.
- **T6. Margins between captions** add (WPT tentative/caption.html: two captions with 20px
  margins at 20 and 90, the grid at 140). The draft (§3.11): "any necessary extra top margin
  remaining after collapsing margins with the previous caption".
- **T7. Fixed layout.**
  - A `<col>`'s width wins over the first row's cells. No WPT test decides; Chrome and CSS 2.2
    §17.5.2.1 ("A column element with a value other than 'auto' for the 'width' property sets
    the width for that column"). The draft (§3.8.3) takes the larger of the two.
  - Percentages are not capped at 100 % in all before they are scaled to the room: 200 %, 300 %
    and 500 % in 100px are 20, 30 and 50 (WPT table-width-redistribution-fixed.html). The
    draft caps each at "100% minus the sum of the intrinsic percentage width of all prior
    columns" first.

## What it does not cover yet

- Pages use Ahem (`PHAI_AHEM`, by default Servo's WPT copy). Its ascent and descent are those of
  the test shapers (0.8 em and 0.2 em).
  - Ahem's glyphs and space are 1 em wide, and the shapers' are 0.5 em and 0.25 em. Every box
    therefore gets `letter-spacing: calc(-0.5em + its own)` and
    `word-spacing: calc(-0.25em + its own)`.
  - A no-break space gets a span that takes back the -0.25 em, because Chrome applies
    word-spacing to it and the shapers make it a letter.
- Text runs (`NodeKind::Run`) become spans carrying the run's text style. Chrome's
  `getClientRects` for such a span gives one rect per text box. Rects on the same line are joined
  and empty ones dropped (tabs, forced breaks and hanging spaces start new ones), so they compare
  with the engine's one fragment per run per line.
- The engine labels an anonymous flex item made for bare text with the run's node. Identical
  fragments of one node are counted once.
- Tests that call `layout_document` with neither `T` nor `P` (`units.rs`) are not dumped.
- The check compares every box of a layout, not only the boxes a test asserts. A difference in a
  box no test looks at still shows up, which is the point.
