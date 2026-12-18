# phai-layout

Phai's own CSS layout engine, written from the CSS specifications (CSS 2.2 chapters 8-10,
css-sizing-3/4, css-writing-modes-4, css-box-4, css-display-3), never translated from another
engine. The plan it follows is `docs/layout-plan.md` in phai-browser: this crate is step ล0
(geometry, the `StyleSource` trait, constraint spaces, fragments, intrinsic sizes, the cache)
and the start of ล4 (block flow and margin collapsing).

- `geom`: app units (`Au`, 1/60 px), logical and physical sizes, rectangles and sides,
  writing modes (horizontal-tb, vertical-rl/lr, sideways-rl/lr, ltr/rtl) and the mappings.
- `style`: the `StyleSource` trait layout reads styles through, and a plain `Style`.
- `tree`: the box tree, an arena (`NodeId`) with a free list.
- `constraint`: the constraint space a box is laid out under (also the cache key).
- `fragment`: the result; `physical_boxes` gives page coordinates.
- `sizing`: min-content / max-content, fit-content, stretch, min/max, box-sizing, replaced sizes.
- `cache`: each box's last few results (up to 4, least recently used goes), keyed by the
  constraint space and the size a flex container imposes; `BoxTree::mark_dirty` clears a box
  and its ancestors.
- `block`: block formatting contexts, widths and heights, margin collapsing, `align-content`
  on block containers (css-align-3 §5.4).
- `float`: floats and clearance (CSS 2.2 §9.5) in bands, O(log n) a float; floats side by side
  add up in a container's max-content.
- `positioned`: relative, absolute and fixed boxes (CSS 2.2 §9.3, §10.3.7-§10.6.5,
  css-position-3 §4: the inset-modified containing block, `justify-self`/`align-self`, with
  both insets auto against the static-position rectangle);
  `sticky_offset` for sticky boxes (§3.4), found by the painter at a scroll position.
- `contain`: containment (css-contain-2 §3: size, inline-size, layout, paint, with
  `contain-intrinsic-*`), and which boxes contain absolute and fixed boxes (a transform, given
  by the host as `StyleSource::contains_fixed`).
- `host`: foreign boxes a host lays out itself (`LayoutHost`); a foreign block container in
  block flow sees the floats around it through `FloatSpace` (`LayoutHost::layout_in_flow`).
- `flex`: flex layout (css-flexbox-1 §9 as written: base sizes, the automatic minimum, the
  freeze loop in O(n log n), lines, alignment with css-align-3, baselines, intrinsic sizes,
  `visibility: collapse`, the static position of positioned children; fragmentation §10 in
  `fragment_break`). Not yet: `align-content: baseline`.
- `grid`: grid layout (css-grid-2 with subgrid: explicit and implicit tracks, line names,
  `grid-template-areas`, auto-placement sparse and dense with an occupancy structure, track
  sizing §11 as written, `minmax()`, `fit-content()`, `repeat(auto-fill | auto-fit)`, gaps,
  alignment and baselines, grid areas as containing blocks, intrinsic sizes; fragmentation in
  `fragment_break`). Not yet: baseline alignment in the inline axis, masonry.
- `table`: table layout (CSS 2.2 §17 and css-tables-3: `fix_up_tables` makes the anonymous
  table, row and cell boxes; the HTML slot model with rowspans kept in their group, track
  merging, captions, column measures and the width distribution in auto and fixed mode,
  rowspans, the height distribution, vertical-align and baselines, `border-spacing`,
  collapsed borders with conflict resolution, `empty-cells` for painters, `visibility:
  collapse`, column boxes, positioned cells, intrinsic sizes; rows across breaks in
  `fragment_break`, header and footer rows repeated on each page and in each column).
- `fragment_break`: fragmentation (ล1, css-break-3/4 and css-multicol-1): a laid-out tree cut
  into pages or columns of any block sizes (`fragment_flow`, `layout_pages`); breaks between
  boxes, lines and rows (classes A, B, C), `break-before/after/inside` with avoid and forced
  values and their propagation, the rules relaxed in the spec's order, `orphans`/`widows`,
  monolithic boxes, `box-decoration-break`, margins truncated at breaks, flex, grid and table
  rows as parallel flows (rows pushed whole, gaps left out at breaks); multicol containers
  (`column-count`/`column-width`, gaps, balancing with `column-fill`, `column-span: all`,
  nested multicol and multicol across pages as rows of columns). Each column looks only at what
  lies in it: 12,000 items in 4 balanced columns in 0.4 s (debug). A grid of 6,000 foreign
  items in 4 balanced columns lays each item out once (when the host says their layouts do not
  depend on a definite block size, `LayoutHost::layout_depends_on_block`) and is balanced in 3
  passes.

- `inline` and `text`: inline layout (ล5: CSS 2.2 §9.4.2 and §10.8, css-inline-3,
  css-text-3/4, css-writing-modes-4): white space, line breaking with the host's
  `TextShaper` (Thai words by its dictionary), bidi (UAX #9 in `bidi`), alignment and
  justification (Thai and CJK stretched between clusters), vertical text and
  `text-combine-upright`; caret stops on each text fragment (`TextPiece::carets`,
  `offset_at`, `next_caret`: never inside a typographic character unit, so never between a
  Thai letter and its marks); `text-box-trim` and `text-box-edge` (the first and last
  formatted lines, reaching into the first and last in-flow children, and inline boxes);
  `initial-letter` (drop, raise and sunken initials beside their lines, in either direction
  and vertical text, below earlier ones, after the first line's indentation; an image or an
  inline-block as the initial too); hyphenation (`hyphens`: soft hyphens, and `auto` by the
  host's `TextShaper::hyphenate` for the content's language; Thai needs none);
  `hanging-punctuation` (first, last, force-end, allow-end); ruby (bases paired with
  annotations by index, spanning annotations, several levels over and under by
  `ruby-position`, each column as wide as its widest part and spread by `ruby-align`,
  `ruby-merge`, bases' and annotations' own margins, borders and padding, overhang over the
  text beside, lines broken between columns and inside a base too wide for the line, floats
  and positioned boxes inside going to the containing block).

- `stack`: any depth on any stack: past a budget of the host's stack (`set_stack_budget`,
  512 KB by default) a deeper subtree is laid out on a thread of its own while the caller
  waits; 10,000 nested blocks on a 1 MB thread in 0.3 s (debug). Fragments drop without
  recursion; building a tree before its first layout is linear however deep.

- `anchor`: anchor positioning (css-anchor-position-1): anchor names and `anchor-scope`, the
  target anchor among the boxes laid out in the containing block (block, inline, grid area or
  the initial one) and the positioned boxes placed there before, the last in tree order;
  `anchor()` in the insets (inside/outside, physical, logical and self sides, center,
  percentages, fallbacks), `anchor-size()` in the sizing properties, insets and margins, both
  inside calc(), min(), max() and clamp() (`AnchorValue`), `position-area` (its 3 x 3
  grid, every keyword form, alignment toward the anchor, shifting back into the containing
  block), `anchor-center`, position fallback through `position_try_options` with
  `position-try-order`, and `position-visibility` (`BoxTree::is_force_hidden`). One map of the
  named boxes per containing block, built when a box first needs it: 3,000 anchored boxes in
  0.4 s (debug).

Block flow and positioning (ล4) are complete.

It is its own Cargo workspace with no dependencies:

```
cd crates/phai-layout
cargo test --offline
```

Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). ใบอนุญาตไผ่ 1.1 · Phai License 1.1 (`LICENSE`).
