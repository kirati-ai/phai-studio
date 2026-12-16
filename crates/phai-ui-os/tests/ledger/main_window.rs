//! MainWindow: what its controls do. The same code on Windows and on Linux.

use crate::main_window_ui::{MainWindowEvents, MainWindowUi};
use phai_ui::prelude::*;

#[derive(Default)]
pub struct MainWindow {
    pub balance: i64,
}

impl MainWindowEvents for MainWindow {
    fn page_changed(&mut self, ui: &MainWindowUi) {
        ui.status.set_part_text(0, &tf("หน้า {0}", &[&(ui.pages.selected_index() + 1)]));
    }

    fn deposit_clicked(&mut self, ui: &MainWindowUi) {
        self.balance += 100;
        ui.balance.set_text(&tf("ยอดคงเหลือ {0} บาท", &[&self.balance]));
    }

    fn settings_clicked(&mut self, ui: &MainWindowUi) {
        ui.pages.select_tab(1);
    }

    fn export_clicked(&mut self, ui: &MainWindowUi) {
        ui.status.set_part_text(0, "ส่งออก");
    }

    fn exit_clicked(&mut self, ui: &MainWindowUi) {
        ui.close();
    }

    fn status_toggled(&mut self, ui: &MainWindowUi) {
        ui.status.set_visible(ui.item_checked("status_toggled"));
    }

    fn thai_clicked(&mut self, ui: &MainWindowUi) {
        ui.status.set_part_text(0, "ไทย");
    }

    fn deposit_menu_opening(&mut self, ui: &MainWindowUi) {
        // nothing to take back until something was put in
        ui.set_menu_item_enabled("undo_deposit", self.balance > 0);
    }

    fn deposit_500(&mut self, ui: &MainWindowUi) {
        self.balance += 500;
        ui.balance.set_text(&tf("ยอดคงเหลือ {0} บาท", &[&self.balance]));
    }

    fn undo_deposit(&mut self, ui: &MainWindowUi) {
        self.balance = 0;
        ui.balance.set_text(&tf("ยอดคงเหลือ {0} บาท", &[&self.balance]));
    }
}
