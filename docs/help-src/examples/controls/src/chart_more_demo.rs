//! Chart: what each kind can be told in Properties alone - a line on the right-hand axis among
//! columns, a scatter with its trend, a gauge with its bands, a radar, a heat map and a doughnut
//! with its slices named outside. Nothing here is code: every setting is in the form.

use crate::chart_more_demo_ui::{ChartMoreDemoEvents, ChartMoreDemoUi};

#[derive(Default)]
pub struct ChartMoreDemo;

impl ChartMoreDemoEvents for ChartMoreDemo {
    fn loaded(&mut self, _ui: &ChartMoreDemoUi) {}
}
