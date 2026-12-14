# phai-layout

Phai's own CSS layout engine, written from the CSS specifications (CSS 2.2 chapters 8-10,
css-sizing-3/4, css-writing-modes-4, css-box-4, css-display-3), never translated from another
engine. The plan it follows is `docs/layout-plan.md` in phai-browser: this crate is step ล0
(geometry, the `PhaiStyle` trait, constraint spaces, fragments, intrinsic sizes, the cache)
and the start of ล4 (block flow and margin collapsing).

- `geom`: app units (`Au`, 1/60 px), logical and physical sizes, rectangles and sides,
  writing modes (horizontal-tb, vertical-rl/lr, sideways-rl/lr, ltr/rtl) and the mappings.
- `style`: the `PhaiStyle` trait layout reads styles through, and a plain `Style`.
- `tree`: the box tree, an arena (`NodeId`) with a free list.
- `constraint`: the constraint space a box is laid out under (also the cache key).
- `fragment`: the result; `physical_boxes` gives page coordinates.
- `sizing`: min-content / max-content, fit-content, stretch, min/max, box-sizing, replaced sizes.
- `cache`: each box's last result; `BoxTree::mark_dirty` clears a box and its ancestors.
- `block`: block formatting contexts, widths and heights, margin collapsing.

Not yet: floats and clearance, positioned layout, inline and text (ล5), flex, grid, tables.
Each has a hook and a TODO in `block.rs`.

It is its own Cargo workspace with no dependencies:

```
cd crates/phai-layout
cargo test --offline
```

Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). MIT licence (`LICENSE`).
