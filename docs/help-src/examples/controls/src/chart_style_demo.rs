//! Chart: a bubble chart (each series' next column is its circles' size), a legend in three
//! columns in the middle, one beside the chart in the middle of its side, the values under the
//! mouse in their own format (TooltipFormat), and a chart's box from CSS - its padding, a line
//! round it with round corners, its own font, and growing in as it is first shown (Transition).
//! Every setting is in the form; there is no code.

use crate::chart_style_demo_ui::{ChartStyleDemoEvents, ChartStyleDemoUi};

#[derive(Default)]
pub struct ChartStyleDemo;

impl ChartStyleDemoEvents for ChartStyleDemo {
    fn loaded(&mut self, _ui: &ChartStyleDemoUi) {}
}
