//! MainWindow: what its controls do. The same code on Windows and on Linux.

use crate::entry_dialog::EntryDialog;
use crate::entry_dialog_ui::EntryDialogUi;
use crate::main_window_ui::{MainWindowEvents, MainWindowUi};
use phai_ui::form::DialogResult;
use phai_ui::prelude::*;

#[derive(Default)]
pub struct MainWindow {
    pub balance: i64,
}

impl MainWindowEvents for MainWindow {
    fn loaded(&mut self, ui: &MainWindowUi) {
        let rows: Vec<Vec<String>> = [["ยกมา", "2026-12-01", "1500"], ["ค่าไฟ", "2026-12-05", "-820.5"], ["เงินเดือน", "2026-12-10", "25000"]].iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect();
        ui.entries.fill(&rows);
    }

    fn account_chosen(&mut self, ui: &MainWindowUi) {
        if let Some(name) = ui.accounts.selected_text() {
            ui.account.set_text(&name);
            ui.status.set_part_text(0, &name);
        }
    }

    fn entry_chosen(&mut self, ui: &MainWindowUi) {
        if let Some(r) = ui.entries.selected_row() {
            ui.status.set_part_text(0, &ui.entries.cell(r, 0));
        }
    }

    fn entry_edited(&mut self, ui: &MainWindowUi) {
        let total: f64 = ui.entries.rows().iter().filter_map(|r| r.get(2).and_then(|v| v.trim().parse::<f64>().ok())).sum();
        ui.status.set_part_text(0, &tf("รวม {0}", &[&total]));
    }

    fn page_changed(&mut self, ui: &MainWindowUi) {
        ui.status.set_part_text(0, &tf("หน้า {0}", &[&(ui.pages.selected_index() + 1)]));
    }

    fn deposit_clicked(&mut self, ui: &MainWindowUi) {
        self.balance += 100;
        ui.balance.set_text(&tf("ยอดคงเหลือ {0} บาท", &[&self.balance]));
        ui.entries.rows_add(&["ฝาก", "2026-12-16", "100"]);
    }

    fn settings_clicked(&mut self, ui: &MainWindowUi) {
        ui.pages.select_tab(1);
    }

    fn export_clicked(&mut self, ui: &MainWindowUi) {
        let Some(path) = ui.save_file("ตาราง CSV (*.csv)|*.csv|ทุกไฟล์|*.*", "บัญชี.csv") else {
            ui.status.set_part_text(0, "ไม่ได้ส่งออก");
            return;
        };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::write(&path, format!("ยอดคงเหลือ,{}\n", self.balance)) {
            Ok(()) => ui.status.set_part_text(0, &tf("ส่งออก {0}", &[&name])),
            Err(e) => ui.alert(&tf("บันทึกไม่ได้: {0}", &[&e])),
        }
    }

    fn import_clicked(&mut self, ui: &MainWindowUi) {
        let Some(path) = ui.open_file("ตาราง CSV (*.csv)|*.csv") else { return };
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        match text.trim().split_once(',').and_then(|(_, v)| v.trim().parse::<i64>().ok()) {
            Some(v) => {
                self.balance = v;
                ui.balance.set_text(&tf("ยอดคงเหลือ {0} บาท", &[&self.balance]));
            }
            None => ui.alert("ไฟล์นี้ไม่ใช่สมุดบัญชี"),
        }
    }

    fn folder_clicked(&mut self, ui: &MainWindowUi) {
        if let Some(dir) = ui.choose_folder() {
            ui.status.set_part_text(0, &dir.display().to_string());
        }
    }

    fn exit_clicked(&mut self, ui: &MainWindowUi) {
        ui.close();
    }

    fn status_toggled(&mut self, ui: &MainWindowUi) {
        ui.status.set_visible(ui.item_checked("status_toggled"));
    }

    fn print_clicked(&mut self, ui: &MainWindowUi) {
        ui.status.set_part_text(0, "พิมพ์แล้ว");
    }

    fn accounts_toggled(&mut self, ui: &MainWindowUi) {
        ui.halves.set_panel1_collapsed(!ui.item_checked("accounts_toggled"));
    }

    fn halves_moved(&mut self, ui: &MainWindowUi) {
        ui.status.set_part_text(0, &tf("บัญชีกว้าง {0}", &[&ui.halves.splitter_distance()]));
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
        // the question waits for its answer, on Linux as on Windows
        if !ui.confirm(&tf("ถอนคืนทั้ง {0} บาท?", &[&self.balance])) {
            ui.status.set_part_text(0, "ไม่ได้ถอน");
            return;
        }
        self.balance = 0;
        ui.balance.set_text(&tf("ยอดคงเหลือ {0} บาท", &[&self.balance]));
        ui.status.set_part_text(0, "ถอนแล้ว");
    }

    fn add_entry(&mut self, ui: &MainWindowUi) {
        // a window of its own over this one: this one takes no clicks until it closes, then its answer
        match EntryDialogUi::show_dialog_for(ui.hwnd, EntryDialog::default()) {
            (DialogResult::Ok, Some(e)) => {
                ui.entries.rows_add(&[&e.what, "2026-12-17", &e.amount.to_string()]);
                ui.status.set_part_text(0, &tf("เพิ่ม {0}", &[&e.what]));
            }
            _ => ui.status.set_part_text(0, "ไม่ได้เพิ่ม"),
        }
    }

    fn rename_clicked(&mut self, ui: &MainWindowUi) {
        match ui.prompt("ชื่อบัญชี", &ui.account.text()) {
            Some(name) if !name.trim().is_empty() => ui.account.set_text(name.trim()),
            Some(_) => ui.status.set_part_text(0, "ชื่อว่างไม่ได้"),
            None => ui.status.set_part_text(0, "ไม่ได้เปลี่ยนชื่อ"),
        }
    }
}
