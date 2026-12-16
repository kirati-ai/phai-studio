//! EntryDialog: an entry asked for over the ledger's main window. The same code on Windows and on Linux.

use crate::entry_dialog_ui::{EntryDialogEvents, EntryDialogUi};
use phai_ui::form::{close_with, DialogResult};

/// What OK kept; read after the window closes (`show_dialog_for`).
#[derive(Default)]
pub struct EntryDialog {
    pub what: String,
    pub amount: f64,
}

impl EntryDialogEvents for EntryDialog {
    fn ok_clicked(&mut self, ui: &EntryDialogUi) {
        let Ok(amount) = ui.amount.text().trim().parse::<f64>() else {
            // a box over this window, waited on as on Windows; the window stays open
            ui.alert("จำนวนต้องเป็นตัวเลข");
            return;
        };
        self.what = ui.what.text().trim().to_string();
        self.amount = amount;
        close_with(ui.hwnd, DialogResult::Ok);
    }
}
