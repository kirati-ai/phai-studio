// Made by Phai Studio from grid_columns.phf for Linux - do not change this file; change the form.
// The same GridColumnsUi and GridColumnsEvents as grid_columns_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Grid Columns",
    "Column",
    "Field",
    "Add",
    "Remove",
    "Move Up",
    "Move Down",
    "Retrieve Fields",
    "Caption",
    "Field name",
    "Width",
    "Visible",
    "Alignment",
    "Left",
    "Center",
    "Right",
    "Read only",
    "Edited as",
    "Text",
    "Number",
    "Date",
    "Check box",
    "Drop-down",
    "Drop-down items",
    "Sorted",
    "No",
    "Ascending",
    "Descending",
    "A click on its heading sorts",
    "Its width can be dragged",
    "Display format",
    "Footer total",
    "None",
    "Sum",
    "Count",
    "Average",
    "Min",
    "Max",
    "Format rules",
    "Format Rules...",
    "Group the rows by this column",
    "OK",
    "Cancel",
];

/// The window and every control in it, by the ids the form gives them.
pub struct GridColumnsUi {
    pub hwnd: HWND,
    area: HWND,
    pub columns: phai_ui::ctl::ListView,
    pub add: phai_ui::ctl::Button,
    pub remove: phai_ui::ctl::Button,
    pub move_up: phai_ui::ctl::Button,
    pub move_down: phai_ui::ctl::Button,
    pub retrieve: phai_ui::ctl::Button,
    pub caption_label: phai_ui::ctl::Label,
    pub caption: phai_ui::ctl::TextBox,
    pub field_label: phai_ui::ctl::Label,
    pub field: phai_ui::ctl::ComboBox,
    pub width_label: phai_ui::ctl::Label,
    pub width: phai_ui::ctl::TextBox,
    pub shown: phai_ui::ctl::CheckBox,
    pub align_label: phai_ui::ctl::Label,
    pub align: phai_ui::ctl::ComboBox,
    pub read_only: phai_ui::ctl::CheckBox,
    pub editor_label: phai_ui::ctl::Label,
    pub editor: phai_ui::ctl::ComboBox,
    pub items_label: phai_ui::ctl::Label,
    pub items: phai_ui::ctl::TextBox,
    pub sort_label: phai_ui::ctl::Label,
    pub sort: phai_ui::ctl::ComboBox,
    pub allow_sort: phai_ui::ctl::CheckBox,
    pub allow_size: phai_ui::ctl::CheckBox,
    pub format_label: phai_ui::ctl::Label,
    pub format: phai_ui::ctl::ComboBox,
    pub summary_label: phai_ui::ctl::Label,
    pub summary: phai_ui::ctl::ComboBox,
    pub rules_label: phai_ui::ctl::Label,
    pub rules: phai_ui::ctl::Button,
    pub group: phai_ui::ctl::CheckBox,
    pub ok: phai_ui::ctl::Button,
    pub cancel: phai_ui::ctl::Button,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait GridColumnsEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &GridColumnsUi) {}
    fn column_chosen(&mut self, ui: &GridColumnsUi) {}
    fn add_clicked(&mut self, ui: &GridColumnsUi) {}
    fn remove_clicked(&mut self, ui: &GridColumnsUi) {}
    fn move_up_clicked(&mut self, ui: &GridColumnsUi) {}
    fn move_down_clicked(&mut self, ui: &GridColumnsUi) {}
    fn retrieve_clicked(&mut self, ui: &GridColumnsUi) {}
    fn changed(&mut self, ui: &GridColumnsUi) {}
    fn field_chosen(&mut self, ui: &GridColumnsUi) {}
    fn format_chosen(&mut self, ui: &GridColumnsUi) {}
    fn rules_clicked(&mut self, ui: &GridColumnsUi) {}
    fn ok_clicked(&mut self, ui: &GridColumnsUi) {}
    fn cancel_clicked(&mut self, ui: &GridColumnsUi) {}
    fn closed(&mut self, ui: &GridColumnsUi) {}
    fn shown(&mut self, ui: &GridColumnsUi) {}
}

struct Host<E> {
    ui: GridColumnsUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: GridColumnsEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &GridColumnsUi) + 'static) -> impl FnMut() + 'static {
    let me = me.clone();
    move || {
        if let Some(h) = me.get().and_then(|w| w.upgrade()) {
            if let Ok(mut h) = h.try_borrow_mut() {
                let Host { ui, events } = &mut *h;
                f(events, ui);
            }
        }
    }
}

/// The same, given what happened.
fn call_with<E: GridColumnsEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &GridColumnsUi, &A) + 'static) -> impl FnMut(&A) + 'static {
    let me = me.clone();
    move |a: &A| {
        if let Some(h) = me.get().and_then(|w| w.upgrade()) {
            if let Ok(mut h) = h.try_borrow_mut() {
                let Host { ui, events } = &mut *h;
                f(events, ui, a);
            }
        }
    }
}

impl GridColumnsUi {
    /// Runs the window until it closes.
    pub fn run<E: GridColumnsEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: GridColumnsEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: GridColumnsEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: GridColumnsEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: GridColumnsEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
        let (hwnd, host) = Self::make_host(false, events);
        let answer = form::show_dialog(owner, hwnd);
        (answer, Rc::try_unwrap(host).ok().map(|h| h.into_inner().events))
    }

    /// Closes the window.
    pub fn close(&self) {
        form::close(self.hwnd);
    }

    pub fn message_box(&self, text: &str, caption: &str, buttons: form::MessageBoxButtons, icon: form::MessageBoxIcon) -> form::DialogResult {
        form::message_box(self.hwnd, text, caption, buttons, icon)
    }

    pub fn prompt(&self, prompt: &str, default: &str) -> Option<String> {
        form::input_box(prompt, default)
    }

    pub fn open_file(&self, filter: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::OpenFileDialog::new(self.hwnd, "", filter, "", "", false).show_dialog()
    }

    pub fn save_file(&self, filter: &str, name: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::SaveFileDialog::new(self.hwnd, "", filter, "", "").show_dialog_named(name)
    }

    pub fn choose_folder(&self) -> Option<std::path::PathBuf> {
        phai_ui::components::FolderBrowserDialog::new(self.hwnd, "", "").show_dialog()
    }

    pub fn alert(&self, text: &str) {
        form::message_box(self.hwnd, text, &t("Grid Columns"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Grid Columns"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
    }

    /// The words in the window's title bar.
    pub fn title(&self) -> String {
        form::title(self.hwnd)
    }

    /// Changes the words in the window's title bar.
    pub fn set_title(&self, s: &str) {
        form::set_title(self.hwnd, s)
    }

    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].
    pub fn invoker(&self) -> phai_ui::invoke::Invoker {
        phai_ui::invoke::Invoker::new(self.hwnd)
    }

    /// From any thread: `f` runs on the window's thread with the program and the controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: GridColumnsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &GridColumnsUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<GridColumnsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: GridColumnsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &GridColumnsUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<GridColumnsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Grid Columns"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.add.hwnd()), t("Add"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.remove.hwnd()), t("Remove"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.move_up.hwnd()), t("Move Up"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.move_down.hwnd()), t("Move Down"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.retrieve.hwnd()), t("Retrieve Fields"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.caption_label.hwnd()), t("Caption"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.field_label.hwnd()), t("Field name"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.width_label.hwnd()), t("Width"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.shown.hwnd()), t("Visible"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.align_label.hwnd()), t("Alignment"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.read_only.hwnd()), t("Read only"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.editor_label.hwnd()), t("Edited as"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.items_label.hwnd()), t("Drop-down items"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.sort_label.hwnd()), t("Sorted"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.allow_sort.hwnd()), t("A click on its heading sorts"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.allow_size.hwnd()), t("Its width can be dragged"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.format_label.hwnd()), t("Display format"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.summary_label.hwnd()), t("Footer total"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.rules_label.hwnd()), t("Format rules"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.rules.hwnd()), t("Format Rules..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.group.hwnd()), t("Group the rows by this column"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.ok.hwnd()), t("OK"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.cancel.hwnd()), t("Cancel"));
    }

    fn make<E: GridColumnsEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: GridColumnsEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("GridColumns", t("Grid Columns"), (924, 520), main);
        form::stack_when_narrow(area);
        let columns = form::control(area, "list", "columns", "", "", Place { x: 12, y: 12, w: 300, h: 454, anchor: "left top bottom", dock: "none", within: (924, 520), phone: "read" });
        form::set_columns(columns, &[(t("Column"), 150), (t("Field"), 130)]);
        let add = form::control(area, "button", "add", "", t("Add"), Place { x: 318, y: 12, w: 150, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        phai_ui::props::glyph(add, "NEW");
        let remove = form::control(area, "button", "remove", "", t("Remove"), Place { x: 318, y: 42, w: 150, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        phai_ui::props::glyph(remove, "DELETE");
        let move_up = form::control(area, "button", "move_up", "", t("Move Up"), Place { x: 318, y: 72, w: 150, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        phai_ui::props::glyph(move_up, "UP");
        let move_down = form::control(area, "button", "move_down", "", t("Move Down"), Place { x: 318, y: 102, w: 150, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        phai_ui::props::glyph(move_down, "DOWN");
        let retrieve = form::control(area, "button", "retrieve", "", t("Retrieve Fields"), Place { x: 318, y: 144, w: 150, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        phai_ui::props::glyph(retrieve, "REFRESH");
        let caption_label = form::control(area, "label", "caption_label", "", t("Caption"), Place { x: 484, y: 15, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let caption = form::control(area, "edit", "caption", "", "", Place { x: 620, y: 12, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        let field_label = form::control(area, "label", "field_label", "", t("Field name"), Place { x: 484, y: 45, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let field = form::control(area, "combo", "field", "", "", Place { x: 620, y: 42, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        phai_ui::props::editable(field, true);
        form::set_items(field, &[]);
        let width_label = form::control(area, "label", "width_label", "", t("Width"), Place { x: 484, y: 75, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let width = form::control(area, "edit", "width", "", "", Place { x: 620, y: 72, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        let shown = form::control(area, "checkbox", "shown", "", t("Visible"), Place { x: 620, y: 102, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        form::set_checked(shown, true);
        let align_label = form::control(area, "label", "align_label", "", t("Alignment"), Place { x: 484, y: 135, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let align = form::control(area, "combo", "align", "", "", Place { x: 620, y: 132, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        form::set_items(align, &[t("Left"), t("Center"), t("Right")]);
        let read_only = form::control(area, "checkbox", "read_only", "", t("Read only"), Place { x: 620, y: 162, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        let editor_label = form::control(area, "label", "editor_label", "", t("Edited as"), Place { x: 484, y: 195, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let editor = form::control(area, "combo", "editor", "", "", Place { x: 620, y: 192, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        form::set_items(editor, &[t("Text"), t("Number"), t("Date"), t("Check box"), t("Drop-down")]);
        let items_label = form::control(area, "label", "items_label", "", t("Drop-down items"), Place { x: 484, y: 225, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let items = form::control(area, "edit", "items", "", "", Place { x: 620, y: 222, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        let sort_label = form::control(area, "label", "sort_label", "", t("Sorted"), Place { x: 484, y: 255, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let sort = form::control(area, "combo", "sort", "", "", Place { x: 620, y: 252, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        form::set_items(sort, &[t("No"), t("Ascending"), t("Descending")]);
        let allow_sort = form::control(area, "checkbox", "allow_sort", "", t("A click on its heading sorts"), Place { x: 620, y: 282, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        form::set_checked(allow_sort, true);
        let allow_size = form::control(area, "checkbox", "allow_size", "", t("Its width can be dragged"), Place { x: 620, y: 312, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        form::set_checked(allow_size, true);
        let format_label = form::control(area, "label", "format_label", "", t("Display format"), Place { x: 484, y: 345, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let format = form::control(area, "combo", "format", "", "", Place { x: 620, y: 342, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        phai_ui::props::editable(format, true);
        form::set_items(format, &[]);
        let summary_label = form::control(area, "label", "summary_label", "", t("Footer total"), Place { x: 484, y: 375, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let summary = form::control(area, "combo", "summary", "", "", Place { x: 620, y: 372, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        form::set_items(summary, &[t("None"), t("Sum"), t("Count"), t("Average"), t("Min"), t("Max")]);
        let rules_label = form::control(area, "label", "rules_label", "", t("Format rules"), Place { x: 484, y: 405, w: 130, h: 24, anchor: "", dock: "none", within: (924, 520), phone: "read" });
        let rules = form::control(area, "button", "rules", "", t("Format Rules..."), Place { x: 620, y: 402, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        let group = form::control(area, "checkbox", "group", "", t("Group the rows by this column"), Place { x: 620, y: 432, w: 292, h: 24, anchor: "left top right", dock: "none", within: (924, 520), phone: "read" });
        let ok = form::control(area, "button", "ok", "primary", t("OK"), Place { x: 726, y: 484, w: 90, h: 24, anchor: "right bottom", dock: "none", within: (924, 520), phone: "read" });
        let cancel = form::control(area, "button", "cancel", "", t("Cancel"), Place { x: 822, y: 484, w: 90, h: 24, anchor: "right bottom", dock: "none", within: (924, 520), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = GridColumnsUi {
            hwnd,
            area,
            columns: phai_ui::ctl::ListView(columns),
            add: phai_ui::ctl::Button(add),
            remove: phai_ui::ctl::Button(remove),
            move_up: phai_ui::ctl::Button(move_up),
            move_down: phai_ui::ctl::Button(move_down),
            retrieve: phai_ui::ctl::Button(retrieve),
            caption_label: phai_ui::ctl::Label(caption_label),
            caption: phai_ui::ctl::TextBox(caption),
            field_label: phai_ui::ctl::Label(field_label),
            field: phai_ui::ctl::ComboBox(field),
            width_label: phai_ui::ctl::Label(width_label),
            width: phai_ui::ctl::TextBox(width),
            shown: phai_ui::ctl::CheckBox(shown),
            align_label: phai_ui::ctl::Label(align_label),
            align: phai_ui::ctl::ComboBox(align),
            read_only: phai_ui::ctl::CheckBox(read_only),
            editor_label: phai_ui::ctl::Label(editor_label),
            editor: phai_ui::ctl::ComboBox(editor),
            items_label: phai_ui::ctl::Label(items_label),
            items: phai_ui::ctl::TextBox(items),
            sort_label: phai_ui::ctl::Label(sort_label),
            sort: phai_ui::ctl::ComboBox(sort),
            allow_sort: phai_ui::ctl::CheckBox(allow_sort),
            allow_size: phai_ui::ctl::CheckBox(allow_size),
            format_label: phai_ui::ctl::Label(format_label),
            format: phai_ui::ctl::ComboBox(format),
            summary_label: phai_ui::ctl::Label(summary_label),
            summary: phai_ui::ctl::ComboBox(summary),
            rules_label: phai_ui::ctl::Label(rules_label),
            rules: phai_ui::ctl::Button(rules),
            group: phai_ui::ctl::CheckBox(group),
            ok: phai_ui::ctl::Button(ok),
            cancel: phai_ui::ctl::Button(cancel),
        };
        form::on(ui.columns.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.column_chosen(ui)));
        form::on(ui.add.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.add_clicked(ui)));
        form::on(ui.remove.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.remove_clicked(ui)));
        form::on(ui.move_up.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.move_up_clicked(ui)));
        form::on(ui.move_down.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.move_down_clicked(ui)));
        form::on(ui.retrieve.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.retrieve_clicked(ui)));
        form::on(ui.caption.hwnd(), "input", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.field.hwnd(), "change", call(&me, |e: &mut E, ui: &GridColumnsUi| e.field_chosen(ui)));
        form::on(ui.field.hwnd(), "input", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.width.hwnd(), "input", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.shown.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.align.hwnd(), "change", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.read_only.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.editor.hwnd(), "change", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.items.hwnd(), "input", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.sort.hwnd(), "change", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.allow_sort.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.allow_size.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.format.hwnd(), "change", call(&me, |e: &mut E, ui: &GridColumnsUi| e.format_chosen(ui)));
        form::on(ui.format.hwnd(), "input", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.summary.hwnd(), "change", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.rules.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.rules_clicked(ui)));
        form::on(ui.group.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.changed(ui)));
        form::on(ui.ok.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.ok_clicked(ui)));
        form::on(ui.cancel.hwnd(), "click", call(&me, |e: &mut E, ui: &GridColumnsUi| e.cancel_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_default_buttons(hwnd, Some(host.borrow().ui.ok.hwnd()), Some(host.borrow().ui.cancel.hwnd()));
        {
            let me = me.clone();
            phai_ui::invoke::serve(hwnd, move |work: phai_ui::invoke::Work| {
                let Some(h) = me.get().and_then(|w| w.upgrade()) else { return None };
                let Ok(mut h) = h.try_borrow_mut() else { return Some(work) };
                let Host { ui, events } = &mut *h;
                work(events, ui);
                None
            });
        }
        {
            let mut h = host.borrow_mut();
            let Host { ui, events } = &mut *h;
            events.loaded(ui);
        }
        let mut shown = call(&me, |e: &mut E, ui: &GridColumnsUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
