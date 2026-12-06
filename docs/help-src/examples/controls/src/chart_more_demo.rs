//! Chart: what each kind can be told in Properties alone - a line on the right-hand axis among
//! columns, a scatter with its trend, a gauge with its bands, a radar, a heat map and a doughnut
//! with its slices named outside. Every setting is in the form; the code only answers a click on
//! the first chart (PointClicked) by writing what was clicked under its title.

use phai_ui::prelude::*;
use crate::chart_more_demo_ui::{ChartMoreDemoEvents, ChartMoreDemoUi};

#[derive(Default)]
pub struct ChartMoreDemo;

impl ChartMoreDemoEvents for ChartMoreDemo {
    fn loaded(&mut self, _ui: &ChartMoreDemoUi) {}

    fn sales_point_clicked(&mut self, ui: &ChartMoreDemoUi, e: &PointEventArgs) {
        let v = ui.sales.value(e.index, e.series);
        let shown = if e.series == 2 { format!("{:.0}%", v * 100.0) } else { format!("{v}") };
        ui.sales.set("subtitle", &format!("{} {}: {shown}", ui.sales.label(e.index), ui.sales.series_name(e.series)));
    }
}
