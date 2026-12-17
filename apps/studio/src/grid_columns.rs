//! The Data grid's column editor, as DevExpress's Grid Designer has its Columns page: the columns
//! down the left - add, remove, move, or retrieve them from the bound table - and the chosen
//! one's properties beside them: caption, field, width, shown, alignment, read only, how a cell
//! is edited (text, number, date, check box, drop-down and its items), sorting and sizing, how
//! its values are shown, its footer total and its format rules.
//!
//! The window is grid_columns.phf (grid_columns_ui.rs on Windows, os/grid_columns_ui.rs on Linux, both written by
//! Studio), the same on both systems: the IDE opens it over itself (a grid's Edit Columns...), Linux alone with
//! `phai-studio --grid-columns [FORM.phf [N]]`. Its Format Rules are format_rules.phf.
//!
//! What if: no column at all (the boxes greyed, Remove and the moves do nothing); hundreds of columns (the list
//! filled once, a change rewrites its one row); a width typed that is no number (the last one kept) or out of
//! reason (kept within 10 to 2,000); a grid not bound (Field name and Retrieve Fields greyed); the table not
//! reached (said, nothing changed); Cancel, Escape or the window's × (nothing of it reaches the form);
//! Thai captions and fields (as written). `PHAI_COLUMNS_SHOT=FILE.png`: photographed as it opens, then the
//! program ends (Windows); `PHAI_COLUMNS_TEST=1`: a column added, changed, moved, removed, each step printed.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use crate::format_rules_ui::FormatRulesUi;
use crate::grid_columns_ui::{GridColumnsEvents, GridColumnsUi};
use phai_form::ColumnProps;
use phai_ui::form::{DialogResult, MessageBoxButtons, MessageBoxIcon};
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};

/// A grid column as the editor holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Col {
    pub caption: String,
    pub width: i32,
    /// Its field in the bound table (empty when the grid is not bound).
    pub field: String,
    pub props: ColumnProps,
}

/// The bound table's fields, read when asked for (Retrieve Fields).
pub type Fields = Box<dyn Fn() -> Result<Vec<String>, String>>;

const ALIGNS: [&str; 3] = ["left", "center", "right"];
const EDITORS: [&str; 5] = ["text", "number", "date", "check", "combo"];
const SORTS: [&str; 3] = ["", "asc", "desc"];
const SUMMARIES: [&str; 6] = ["", "sum", "count", "avg", "min", "max"];
/// The formats offered (others may be typed): none, numbers, baht, percent, dates.
const FORMATS: [&str; 9] = ["", "n0", "n2", "c0", "c2", "p0", "p2", "d", "dt"];

/// The editor: the columns as they are now; `ok` once OK was pressed.
pub struct GridColumns {
    pub cols: Vec<Col>,
    bound: bool,
    fields: Option<Fields>,
    /// The fields the Field box offers.
    known: Vec<String>,
    /// The boxes being filled: their changes are not the person's.
    loading: bool,
    pub ok: bool,
    /// Alone (`--grid-columns`): the form file, the form and its grid OK writes the columns into.
    save_to: Option<(std::path::PathBuf, phai_form::FormFile, usize)>,
}

/// Edits `cols` over `owner`; the columns as they are when OK is pressed, `None` when it was left. `fields` reads
/// the bound table's fields - `None` for a grid that is not bound.
#[cfg(windows)]
pub fn edit(owner: windows::Win32::Foundation::HWND, cols: Vec<Col>, fields: Option<Fields>) -> Option<Vec<Col>> {
    match GridColumnsUi::show_dialog_for(owner, GridColumns::new(cols, fields)) {
        (_, Some(g)) if g.ok => Some(g.cols),
        _ => None,
    }
}

/// Grid `c`'s columns as the editor holds them: each one's caption, width, field (a bound grid's) and properties.
pub fn cols_of(c: &phai_form::Control) -> Vec<Col> {
    c.columns
        .iter()
        .enumerate()
        .map(|(k, (caption, width))| Col { caption: caption.clone(), width: *width, field: c.bind.as_ref().and_then(|b| b.columns.get(k).cloned()).unwrap_or_default(), props: c.column_props.get(k).cloned().unwrap_or_default() })
        .collect()
}

/// The columns the editor gave back into grid `c`: their captions and widths, their properties (none written past
/// the last that has any), a bound grid's fields (a column with none takes its caption) and its keys still among them.
pub fn apply(c: &mut phai_form::Control, out: &[Col]) {
    c.columns = out.iter().map(|x| (x.caption.clone(), x.width)).collect();
    c.column_props = out.iter().map(|x| x.props.clone()).collect();
    while c.column_props.last().is_some_and(|p| p.is_default()) {
        c.column_props.pop();
    }
    if let Some(b) = c.bind.as_mut() {
        b.columns = out.iter().map(|x| if x.field.is_empty() { x.caption.clone() } else { x.field.clone() }).collect();
        let cols = b.columns.clone();
        b.keys.retain(|k| cols.contains(k));
    }
}

#[cfg_attr(windows, allow(dead_code))]
/// `phai-studio --grid-columns FORM.phf [N]` (Linux): Grid Columns alone for grid N of the form (its first grid when
/// none is named); OK writes the columns into the form and its code again, as the IDE does when it saves.
pub fn alone(form: &std::path::Path, n: Option<usize>) {
    let words = match std::fs::read_to_string(form) {
        Ok(w) => w,
        Err(e) => return println!("{}", tf("{0} could not be read: {1}", &[&form.display(), &e])),
    };
    let f = match phai_form::FormFile::parse(&words) {
        Ok(f) => f,
        Err(e) => return println!("{}: {e}", form.display()),
    };
    let grids: Vec<usize> = f.control.iter().enumerate().filter(|(_, c)| c.kind == phai_form::Kind::Grid).map(|(i, _)| i).collect();
    let Some(&at) = (match n {
        Some(n) => grids.iter().find(|i| **i == n),
        None => grids.first(),
    }) else {
        return println!("{}", tf("{0} has no grid there.", &[&form.display()]));
    };
    let cols = cols_of(&f.control[at]);
    GridColumnsUi::run(GridColumns { save_to: Some((form.to_path_buf(), f, at)), ..GridColumns::new(cols, None) });
}

/// Alone (`--grid-columns`): the columns written into grid `at` of the form, saved, its code written again.
fn save(form: &std::path::Path, f: &mut phai_form::FormFile, at: usize, out: &[Col]) -> Result<(), String> {
    apply(&mut f.control[at], out);
    std::fs::write(form, f.to_toml()).map_err(|e| tf("{0} could not be saved: {1}", &[&form.display(), &e]))?;
    crate::gen::run(&[form.to_path_buf()], false);
    Ok(())
}

/// A row's words in the list: its caption, marked when it is hidden, and its field.
fn row_of(c: &Col) -> [String; 2] {
    let caption = if c.props.visible == Some(false) { tf("{0} (hidden)", &[&c.caption]) } else { c.caption.clone() };
    [caption, c.field.clone()]
}

/// The word of `words` at the place chosen (the first, "none", left empty).
fn pick(at: Option<usize>, words: &[&str]) -> Option<String> {
    let k = at.unwrap_or(0);
    words.get(k).filter(|w| !w.is_empty() && k > 0).map(|w| w.to_string())
}

/// The format rules that read as rules, and the lines that do not.
pub fn rules_of(text: &str) -> (Vec<String>, Vec<String>) {
    let mut kept = Vec::new();
    let mut bad = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match phai_ui::gridcol::Rule::parse(line) {
            Some(r) => kept.push(r.text()),
            None => bad.push(line.to_string()),
        }
    }
    (kept, bad)
}

impl GridColumns {
    pub fn new(cols: Vec<Col>, fields: Option<Fields>) -> GridColumns {
        let known = cols.iter().map(|c| c.field.clone()).filter(|f| !f.is_empty()).collect();
        GridColumns { bound: fields.is_some(), cols, fields, known, loading: false, ok: false, save_to: None }
    }

    fn chosen(&self, ui: &GridColumnsUi) -> Option<usize> {
        ui.columns.selected_index().filter(|i| *i < self.cols.len())
    }

    /// The list again, row `at` chosen and its properties shown.
    fn fill_list(&mut self, ui: &GridColumnsUi, at: usize) {
        ui.columns.begin_update();
        ui.columns.items_clear();
        for c in &self.cols {
            let [a, b] = row_of(c);
            ui.columns.items_add(&[&a, &b]);
        }
        ui.columns.end_update();
        if !self.cols.is_empty() {
            ui.columns.select(at.min(self.cols.len() - 1));
        }
        self.load(ui);
    }

    /// The chosen column's properties into the boxes.
    fn load(&mut self, ui: &GridColumnsUi) {
        self.loading = true;
        let at = self.chosen(ui);
        let c = at.and_then(|i| self.cols.get(i)).cloned().unwrap_or_default();
        let on = at.is_some();
        for b in [ui.caption.hwnd(), ui.width.hwnd(), ui.items.hwnd()] {
            phai_ui::ctl::TextBox(b).set_enabled(on);
        }
        for b in [&ui.align, &ui.editor, &ui.sort, &ui.format, &ui.summary] {
            b.set_enabled(on);
        }
        for b in [&ui.shown, &ui.read_only, &ui.allow_sort, &ui.allow_size, &ui.group] {
            b.set_enabled(on);
        }
        ui.rules.set_enabled(on);
        ui.field.set_enabled(on && self.bound);
        ui.caption.set_text(&c.caption);
        ui.field.set_text(&c.field);
        ui.width.set_text(&c.width.to_string());
        ui.shown.set_checked(c.props.visible != Some(false));
        ui.align.set_selected_index(Some(ALIGNS.iter().position(|a| Some(*a) == c.props.align.as_deref()).unwrap_or(0)));
        ui.read_only.set_checked(c.props.read_only == Some(true));
        let ed = EDITORS.iter().position(|a| Some(*a) == c.props.editor.as_deref()).unwrap_or(0);
        ui.editor.set_selected_index(Some(ed));
        ui.items.set_text(&c.props.items.join(", "));
        ui.items.set_enabled(on && ed == 4);
        ui.sort.set_selected_index(Some(SORTS.iter().position(|a| Some(*a) == c.props.sort.as_deref()).unwrap_or(0)));
        ui.allow_sort.set_checked(c.props.allow_sort != Some(false));
        ui.allow_size.set_checked(c.props.allow_size != Some(false));
        ui.format.set_text(c.props.format.as_deref().unwrap_or(""));
        ui.group.set_checked(c.props.group == Some(true));
        ui.summary.set_selected_index(Some(SUMMARIES.iter().position(|a| Some(*a) == c.props.summary.as_deref()).unwrap_or(0)));
        ui.rules.set_text(&if c.props.rules.is_empty() { t("Format Rules...").to_string() } else { tf("Format Rules ({0})...", &[&c.props.rules.len()]) });
        self.loading = false;
    }

    /// The boxes into the chosen column.
    fn store(&mut self, ui: &GridColumnsUi) {
        if self.loading {
            return;
        }
        let Some(i) = self.chosen(ui) else { return };
        let c = &mut self.cols[i];
        c.caption = ui.caption.text().trim().to_string();
        c.field = ui.field.text().trim().to_string();
        if let Ok(w) = ui.width.text().trim().parse::<i32>() {
            c.width = w.clamp(10, 2000);
        }
        c.props.visible = (!ui.shown.checked()).then_some(false);
        c.props.align = pick(ui.align.selected_index(), &ALIGNS);
        c.props.read_only = ui.read_only.checked().then_some(true);
        c.props.editor = pick(ui.editor.selected_index(), &EDITORS);
        c.props.items = if c.props.editor.as_deref() == Some("combo") { ui.items.text().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect() } else { vec![] };
        c.props.sort = pick(ui.sort.selected_index(), &SORTS);
        c.props.allow_sort = (!ui.allow_sort.checked()).then_some(false);
        c.props.allow_size = (!ui.allow_size.checked()).then_some(false);
        let f = ui.format.text().trim().to_string();
        c.props.format = (!f.is_empty()).then_some(f);
        c.props.summary = pick(ui.summary.selected_index(), &SUMMARIES);
        c.props.group = ui.group.checked().then_some(true);
        let [caption, field] = row_of(c);
        let combo = c.props.editor.as_deref() == Some("combo");
        // One column groups: the others let go.
        if c.props.group == Some(true) {
            for (k, other) in self.cols.iter_mut().enumerate() {
                if k != i {
                    other.props.group = None;
                }
            }
        }
        ui.items.set_enabled(combo);
        if ui.columns.cell(i, 0) != caption {
            ui.columns.set_cell(i, 0, &caption);
        }
        if ui.columns.cell(i, 1) != field {
            ui.columns.set_cell(i, 1, &field);
        }
    }

    /// The Field box's items: the fields known.
    fn fill_fields(&mut self, ui: &GridColumnsUi) {
        self.loading = true;
        let now = ui.field.text();
        ui.field.items_clear();
        for f in &self.known {
            ui.field.items_add(f);
        }
        ui.field.set_text(&now);
        self.loading = false;
    }

    /// `PHAI_COLUMNS_TEST`: a column added, changed, moved and removed as a person would, each step printed.
    fn self_test(&mut self, ui: &GridColumnsUi) {
        let names = |g: &GridColumns| g.cols.iter().map(|c| c.caption.clone()).collect::<Vec<_>>().join(",");
        println!("columns: {}", names(self));
        self.add_clicked(ui);
        ui.caption.set_text("ราคา");
        ui.width.set_text("88");
        ui.editor.set_selected_index(Some(4));
        ui.items.set_text("a, b");
        ui.summary.set_selected_index(Some(1));
        ui.group.set_checked(true);
        self.changed(ui);
        let last = self.cols.last().cloned().unwrap_or_default();
        println!("added: {} {} {:?} {:?} {:?} group={:?}", last.caption, last.width, last.props.editor, last.props.items, last.props.summary, last.props.group);
        self.move_up_clicked(ui);
        println!("moved up: {}", names(self));
        self.remove_clicked(ui);
        println!("removed: {}", names(self));
    }
}

impl GridColumnsEvents for GridColumns {
    fn loaded(&mut self, ui: &GridColumnsUi) {
        ui.format.items_clear();
        for f in FORMATS {
            ui.format.items_add(f);
        }
        self.fill_fields(ui);
        ui.retrieve.set_enabled(self.bound);
        self.fill_list(ui, 0);
        if std::env::var_os("PHAI_COLUMNS_TEST").is_some() {
            self.self_test(ui);
        }
    }

    fn shown(&mut self, ui: &GridColumnsUi) {
        // `PHAI_COLUMNS_RULES=<file.png>` (Windows): the first column's Format Rules opened and photographed
        if let Some(to) = std::env::var_os("PHAI_COLUMNS_RULES") {
            std::env::remove_var("PHAI_COLUMNS_RULES");
            std::env::set_var("PHAI_ASK_SHOT", to);
            self.rules_clicked(ui);
        }
        // `PHAI_COLUMNS_SHOT=<file.png>` (Windows): photographed as it opens, and the end
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_COLUMNS_SHOT") {
            let _ = phai_ui::shot::save(ui.hwnd, std::path::Path::new(&to));
            std::process::exit(0);
        }
    }

    fn closed(&mut self, ui: &GridColumnsUi) {}

    fn column_chosen(&mut self, ui: &GridColumnsUi) {
        if !self.loading {
            self.load(ui);
        }
    }

    fn changed(&mut self, ui: &GridColumnsUi) {
        self.store(ui);
    }

    fn field_chosen(&mut self, ui: &GridColumnsUi) {
        if self.loading {
            return;
        }
        // The text follows the choice only after this message: the choice itself is taken.
        let Some(f) = ui.field.selected_index().and_then(|k| self.known.get(k)).cloned() else { return };
        self.loading = true;
        ui.field.set_text(&f);
        // A caption still the old field's name follows the new one.
        if let Some(i) = self.chosen(ui) {
            if self.cols[i].caption.is_empty() || self.cols[i].caption == self.cols[i].field {
                ui.caption.set_text(&f);
            }
        }
        self.loading = false;
        self.store(ui);
    }

    fn format_chosen(&mut self, ui: &GridColumnsUi) {
        if self.loading {
            return;
        }
        let Some(f) = ui.format.selected_index().and_then(|k| FORMATS.get(k)) else { return };
        self.loading = true;
        ui.format.set_text(f);
        self.loading = false;
        self.store(ui);
    }

    fn add_clicked(&mut self, ui: &GridColumnsUi) {
        let n = self.cols.len() + 1;
        self.cols.push(Col { caption: tf("Column{0}", &[&n]), width: 120, ..Default::default() });
        let last = self.cols.len() - 1;
        self.fill_list(ui, last);
        ui.caption.focus();
    }

    fn remove_clicked(&mut self, ui: &GridColumnsUi) {
        if let Some(i) = self.chosen(ui) {
            self.cols.remove(i);
            self.fill_list(ui, i.saturating_sub(usize::from(i == self.cols.len())));
        }
    }

    fn move_up_clicked(&mut self, ui: &GridColumnsUi) {
        if let Some(i) = self.chosen(ui).filter(|i| *i > 0) {
            self.cols.swap(i, i - 1);
            self.fill_list(ui, i - 1);
        }
    }

    fn move_down_clicked(&mut self, ui: &GridColumnsUi) {
        if let Some(i) = self.chosen(ui).filter(|i| i + 1 < self.cols.len()) {
            self.cols.swap(i, i + 1);
            self.fill_list(ui, i + 1);
        }
    }

    fn retrieve_clicked(&mut self, ui: &GridColumnsUi) {
        let Some(read) = self.fields.as_ref() else { return };
        match read() {
            Ok(fields) => {
                // Every field of the table: those already there kept as they are, the rest added.
                let mut added = 0;
                for f in &fields {
                    if !self.cols.iter().any(|c| c.field == *f) {
                        self.cols.push(Col { caption: f.clone(), width: 120, field: f.clone(), ..Default::default() });
                        added += 1;
                    }
                }
                self.known = fields;
                self.fill_fields(ui);
                let at = self.chosen(ui).unwrap_or(0);
                self.fill_list(ui, at);
                phai_ui::form::message_box(ui.hwnd, &tf("{0} fields added", &[&added]), t("Grid Columns"), MessageBoxButtons::Ok, MessageBoxIcon::Information);
            }
            Err(e) => {
                phai_ui::form::message_box(ui.hwnd, &e, t("Grid Columns"), MessageBoxButtons::Ok, MessageBoxIcon::Warning);
            }
        }
    }

    fn rules_clicked(&mut self, ui: &GridColumnsUi) {
        let Some(i) = self.chosen(ui) else { return };
        let now = self.cols[i].props.rules.join("\n");
        let (_, asked) = FormatRulesUi::show_dialog_for(ui.hwnd, crate::format_rules::FormatRules::new(&now));
        let Some(text) = asked.and_then(|a| a.answer) else { return };
        let (kept, bad) = rules_of(&text);
        if !bad.is_empty() {
            phai_ui::form::message_box(ui.hwnd, &tf("Not rules, left out:\n{0}", &[&bad.join("\n")]), t("Format Rules"), MessageBoxButtons::Ok, MessageBoxIcon::Warning);
        }
        self.cols[i].props.rules = kept;
        self.load(ui);
    }

    fn ok_clicked(&mut self, ui: &GridColumnsUi) {
        self.store(ui);
        self.ok = true;
        if let Some((form, f, at)) = self.save_to.as_mut() {
            match save(form, f, *at, &self.cols) {
                Ok(()) => println!("{}", tf("{0} saved.", &[&form.display()])),
                Err(e) => {
                    phai_ui::form::message_box(ui.hwnd, &e, t("Grid Columns"), MessageBoxButtons::Ok, MessageBoxIcon::Warning);
                    return;
                }
            }
        }
        ui.close();
    }

    fn cancel_clicked(&mut self, ui: &GridColumnsUi) {
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_read_and_the_rest_said() {
        let (kept, bad) = rules_of("> 1000 back=#ffe4e4 fore=#b00020 row\n\nnot a rule at all\n= ไทย back=#eeeeee\n");
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert_eq!(bad, vec!["not a rule at all".to_string()]);
        assert_eq!(pick(Some(0), &SORTS), None, "the first is none");
        assert_eq!(pick(Some(2), &SORTS).as_deref(), Some("desc"));
        assert_eq!(pick(None, &SUMMARIES), None);
        let hidden = Col { caption: "ราคา".into(), props: ColumnProps { visible: Some(false), ..Default::default() }, ..Default::default() };
        assert!(row_of(&hidden)[0].contains("ราคา") && row_of(&hidden)[0] != "ราคา");
    }
}
