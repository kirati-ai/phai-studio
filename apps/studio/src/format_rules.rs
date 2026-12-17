//! Format Rules of a grid's column, asked from Grid Columns (grid_columns.rs): the rules one a line, as they are;
//! OK gives the words back, Cancel, Escape or the window's × leave them as they were. The window is
//! format_rules.phf (format_rules_ui.rs on Windows, os/format_rules_ui.rs on Linux, both written by Studio).

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use crate::format_rules_ui::{FormatRulesEvents, FormatRulesUi};
use phai_ui::prelude::*;

pub struct FormatRules {
    start: String,
    /// The words when OK was pressed; `None` when it was left.
    pub answer: Option<String>,
}

impl FormatRules {
    pub fn new(rules: &str) -> FormatRules {
        FormatRules { start: rules.to_string(), answer: None }
    }
}

impl FormatRulesEvents for FormatRules {
    fn loaded(&mut self, ui: &FormatRulesUi) {
        ui.rules.set_text(&self.start);
        ui.rules.focus();
    }

    fn shown(&mut self, ui: &FormatRulesUi) {
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed as it opens, then closed - checked by picture
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            std::env::remove_var("PHAI_ASK_SHOT");
            let _ = phai_ui::shot::save(ui.hwnd, std::path::Path::new(&to));
            ui.close();
        }
    }

    fn ok_clicked(&mut self, ui: &FormatRulesUi) {
        // the lines as typed, whichever line ends the system gives them
        self.answer = Some(ui.rules.text().replace("\r\n", "\n"));
        ui.close();
    }

    fn cancel_clicked(&mut self, ui: &FormatRulesUi) {
        ui.close();
    }
}
