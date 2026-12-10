//! MainWindow: every value of the machine in a list, read again when it changes, and a log of
//! what changed and when. Nothing here lays out or paints the page: main_window.phf does.

use crate::main_window_ui::{MainWindowEvents, MainWindowUi};
use phai_ui::device::{self, Device, What};
use phai_ui::prelude::*;

#[derive(Default)]
pub struct MainWindow;

/// The list filled with `d`'s values, as people read them ("ไม่ทราบ" when unknown).
fn show(values: phai_ui::ctl::ListView, d: &Device) {
    values.begin_update();
    values.items_clear();
    for (_, label, value) in device::rows(d) {
        values.items_add(&[&label, &value]);
    }
    values.end_update();
}

/// How many values are known, of all.
fn known(d: &Device) -> (usize, usize) {
    let r = device::rows(d);
    let unknown = device::unknown();
    (r.iter().filter(|x| x.2 != unknown).count(), r.len())
}

impl MainWindowEvents for MainWindow {
    fn loaded(&mut self, ui: &MainWindowUi) {
        let d = device::now();
        show(ui.values, &d);
        let (k, all) = known(&d);
        ui.status.set_part_text(0, &tf("{0} of {1} values known", &[&k, &all]));
        ui.install.set_enabled(d.installable == Some(true));
        let (values, log, status, install) = (ui.values, ui.log, ui.status, ui.install);
        let mut count = 0u32;
        device::on_change(move |d: &Device, what: &[What]| {
            count += 1;
            show(values, d);
            let names: Vec<&str> = what.iter().map(|w| w.name()).collect();
            let at = device::rows(d).first().map(|r| r.2.clone()).unwrap_or_default();
            log.append_text(&format!("{count}. {at}  {}\r\n", names.join(", ")));
            let (k, all) = known(d);
            status.set_part_text(0, &tf("{0} of {1} values known", &[&k, &all]));
            install.set_enabled(d.installable == Some(true));
        });
    }

    fn refresh_clicked(&mut self, ui: &MainWindowUi) {
        let d = device::now();
        show(ui.values, &d);
        let (k, all) = known(&d);
        ui.status.set_part_text(0, &tf("{0} of {1} values known", &[&k, &all]));
        ui.install.set_enabled(d.installable == Some(true));
    }

    fn install_clicked(&mut self, _ui: &MainWindowUi) {
        device::install();
    }
}
