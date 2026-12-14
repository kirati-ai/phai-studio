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
- `T::layout` (`tests/common/mod.rs`, one line) calls `html::dump`. When `PHAI_LAYOUT_DUMP=<dir>`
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

## Run of 2026-12-14

- Chrome 158.0.8127.109, headless, device scale factor 1.
- The engine is the working tree of phai-studio after `40d5597`: inline layout, grid, flex, and the
  fixes for causes 1 and 4 below. The first run, on HEAD before those fixes, matched 402 of 413
  layouts.
- 561 layouts from 498 tests: 553 match Chrome in every box.
- 8 layouts in 7 tests differ: cause 2 (2 layouts), cause 3 (3 layouts), cause 5 (1 layout), and
  cause 6 (3 layouts, one of which is also cause 3).
- `cargo test`: every test passes.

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
| grid_tracks | 47 | 47 | 0 |
| margin_collapse | 28 | 28 | 0 |
| positioned | 40 | 40 | 0 |
| replaced | 15 | 15 | 0 |
| writing_modes | 16 | 16 | 0 |

(`cache_and_speed` counts its first 20 layouts per test only. Inline tests lay out through their
own `P` helper, not `T`, so they are not dumped yet.)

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

## What it does not cover yet

- Pages use Ahem (`PHAI_AHEM`, by default Servo's WPT copy), which has the same ascent and
  descent as the engine's `SimpleShaper`. Its glyphs are 1 em wide, not SimpleShaper's 0.5 em, so
  real text runs (`NodeKind::Run`) would not match in width. The inline tests' own `P` helper is not
  dumped yet.
- Tests that call `layout_document` without `T` (`units.rs`, the inline tests' `P`) are not dumped.
- The check compares every box of a layout, not only the boxes a test asserts. A difference in a
  box no test looks at still shows up, which is the point.
