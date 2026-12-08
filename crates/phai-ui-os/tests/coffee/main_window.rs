//! MainWindow: what its controls do. The same code on Windows and on Linux.

use crate::main_window_ui::{MainWindowEvents, MainWindowUi};
use phai_ui::prelude::*;

#[derive(Default)]
pub struct MainWindow {
    brewed: i32,
    cups: u32,
}

impl MainWindowEvents for MainWindow {
    fn loaded(&mut self, ui: &MainWindowUi) {
        ui.drink.set_selected_index(Some(0));
        ui.size.set_selected_index(Some(1));
        ui.size.items_add("ใหญ่พิเศษ");
    }

    fn drink_changed(&mut self, ui: &MainWindowUi) {
        ui.status.set_part_text(0, &tf("เลือก {0}", &[&ui.drink.text()]));
    }

    fn sweet_clicked(&mut self, ui: &MainWindowUi) {
        ui.status.set_part_text(0, if ui.sweet.checked() { "หวานน้อย" } else { "หวานปกติ" });
    }

    fn order_clicked(&mut self, ui: &MainWindowUi) {
        let name = ui.name.text();
        if name.trim().is_empty() {
            ui.alert("กรุณาใส่ชื่อก่อนนะ");
            ui.name.focus();
            return;
        }
        self.cups += 1;
        self.brewed = 0;
        ui.order.set_enabled(false);
        ui.tick.start();
        let temp = if ui.iced.checked() { "เย็น" } else { "ร้อน" };
        let size = ui.size.selected_item().unwrap_or_default();
        ui.status.set_part_text(0, &tf("กำลังชง {0} {1} {2} ให้ {3}", &[&ui.drink.text(), &temp, &size, &name]));
    }

    fn brewing(&mut self, ui: &MainWindowUi) {
        self.brewed += 10;
        ui.brew.set_value(self.brewed);
        if self.brewed >= 100 {
            ui.tick.stop();
            ui.order.set_enabled(true);
            ui.hello.set_text(&tf("ได้แล้ว แก้วที่ {0}", &[&self.cups]));
        }
    }

    fn clear_clicked(&mut self, ui: &MainWindowUi) {
        ui.name.clear();
        ui.sweet.set_checked(false);
        ui.hot.set_checked(true);
        ui.brew.set_value(0);
        ui.hello.set_text("สวัสดี เลือกกาแฟของคุณ");
    }
}
