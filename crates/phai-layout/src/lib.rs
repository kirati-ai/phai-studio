//! Phai's own CSS layout engine (docs/layout-plan.md in phai-browser), written from the CSS
//! specifications: CSS 2.2 (visual formatting model, chapters 8-10), css-sizing-3/4,
//! css-writing-modes-4, css-box-4, css-display-3.
//!
//! This is step ล0 and the start of ล4: geometry with writing modes (`geom`), the style trait
//! layout reads (`style`), the box tree (`tree`), constraint spaces (`constraint`), the
//! fragment result (`fragment`), intrinsic sizes (`sizing`), the layout cache (`cache`), and
//! block flow with margin collapsing (`block`), floats and clearance (`float`), relative,
//! absolute and fixed positioning (`positioned`); ล5, inline layout (`inline`, lines, white space,
//! line breaking with Thai words, `vertical-align`, `text-align`, with the host's shaper from
//! `text`); and ล2, flex layout (`flex`, css-flexbox-1 with
//! css-align-3) and grid layout (`grid`, css-grid-2 with subgrid); ล6, table layout (`table`, CSS 2.2
//! §17 and css-tables-3, with `fix_up_tables` for the anonymous table boxes); ล1, fragmentation
//! (`fragment_break`, css-break-3: pages and columns, multi-column layout with css-multicol-1).
//!
//! ```
//! use phai_layout::*;
//! let mut tree: BoxTree = BoxTree::new();
//! let root = tree.add_container(Style::default());
//! let child = tree.add_container(Style { height: Size::px(50), ..Style::default() });
//! tree.append_child(root, child);
//! let doc = layout_document(&tree, root, PhysicalSize::from_px(800, 600));
//! let boxes = doc.boxes();
//! assert_eq!(boxes[1].border_box, PhysicalRect::new(Au(0), Au(0), Au::from_px(800), Au::from_px(50)));
//! ```

pub mod bidi;
pub mod block;
mod break_memo;
mod cache;
mod anchor;
mod contain;
mod stack;
pub mod constraint;
pub mod flex;
pub mod float;
pub mod fragment;
pub mod fragment_break;
mod grid;
pub mod geom;
pub mod host;
pub mod inline;
pub mod positioned;
pub mod sizing;
pub mod style;
pub mod text;
mod style_grid;
mod style_table;
mod style_break;
mod style_anchor;
mod table;
pub mod tree;

pub use bidi::{BidiClass, Bracket};
pub use break_memo::BreakMemo;
pub use block::{layout_block_level, layout_document, solve_inline_margins, CollapsedMargin, DocumentLayout, LayoutResult};
pub use constraint::{ConstraintSpace, InlineSizing};
pub use float::{clear_sides, float_side, FloatContext, FloatRequest, FloatSide, PlacedFloat};
pub use fragment_break::{fragment_flow, layout_pages, FragmentedFlow};
pub use fragment::{physical_boxes, ChildFragment, Fragment, PhysicalBox};
pub use positioned::{sticky_offset, StickyInput};
pub use stack::{set_stack_budget, HOST_BUDGET};
pub use geom::*;
pub use host::{layout_with_sizes, with_flex_gaps, with_grid_tracks, with_layout_host, FlexGaps, FlexLineGaps, FloatBox, FloatSpace, GridAxisTracks, GridTracks, HostLayoutInput, HostLayoutOutput, LayoutHost};
pub use sizing::{intrinsic_content_sizes, intrinsic_contribution, IntrinsicSizes};
pub use style::*;
pub use table::{fix_up_tables, hides_empty_cell, AnonymousTableBox, TableFixupStyle};
pub use text::*;
pub use tree::{BoxTree, NaturalSize, NodeId, NodeKind, TextMetrics};
