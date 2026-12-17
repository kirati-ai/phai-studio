// Made by Phai Studio from form_designer.phf for Linux - do not change this file; change the form.
// The same FormDesignerUi and FormDesignerEvents as form_designer_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Form Designer",
    "&File",
    "New Form",
    "Open...",
    "Save",
    "Save As...",
    "Exit",
    "&Edit",
    "Undo",
    "Redo",
    "Cut",
    "Copy",
    "Paste",
    "Delete",
    "Select All",
    "&View",
    "Zoom In",
    "Zoom Out",
    "Zoom 100%",
    "Snap to Grid",
    "Snaplines",
    "Lock Controls",
    "Search Toolbox",
    "Toolbox",
    "Properties",
    "Property",
    "Value",
    "Set",
];

/// The window and every control in it, by the ids the form gives them.
pub struct FormDesignerUi {
    pub hwnd: HWND,
    area: HWND,
    pub tool_search: phai_ui::ctl::TextBox,
    pub tools: phai_ui::ctl::ListView,
    pub surface: phai_ui::ctl::TextBox,
    pub props_title: phai_ui::ctl::Label,
    pub props: phai_ui::ctl::ListView,
    pub value_label: phai_ui::ctl::Label,
    pub value: phai_ui::ctl::TextBox,
    pub set: phai_ui::ctl::Button,
    pub choices: phai_ui::ctl::ComboBox,
    pub said: phai_ui::ctl::Label,
    pub status: phai_ui::ctl::StatusBar,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait FormDesignerEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &FormDesignerUi) {}
    fn new_form(&mut self, ui: &FormDesignerUi) {}
    fn open_form(&mut self, ui: &FormDesignerUi) {}
    fn save_form(&mut self, ui: &FormDesignerUi) {}
    fn save_form_as(&mut self, ui: &FormDesignerUi) {}
    fn exit(&mut self, ui: &FormDesignerUi) {}
    fn undo(&mut self, ui: &FormDesignerUi) {}
    fn redo(&mut self, ui: &FormDesignerUi) {}
    fn cut(&mut self, ui: &FormDesignerUi) {}
    fn copy(&mut self, ui: &FormDesignerUi) {}
    fn paste(&mut self, ui: &FormDesignerUi) {}
    fn delete(&mut self, ui: &FormDesignerUi) {}
    fn select_all(&mut self, ui: &FormDesignerUi) {}
    fn zoom_in(&mut self, ui: &FormDesignerUi) {}
    fn zoom_out(&mut self, ui: &FormDesignerUi) {}
    fn zoom_reset(&mut self, ui: &FormDesignerUi) {}
    fn grid_toggle(&mut self, ui: &FormDesignerUi) {}
    fn snaplines_toggle(&mut self, ui: &FormDesignerUi) {}
    fn lock_toggle(&mut self, ui: &FormDesignerUi) {}
    fn tool_search_changed(&mut self, ui: &FormDesignerUi) {}
    fn tool_chosen(&mut self, ui: &FormDesignerUi) {}
    fn surface_changed(&mut self, ui: &FormDesignerUi) {}
    fn prop_chosen(&mut self, ui: &FormDesignerUi) {}
    fn set_clicked(&mut self, ui: &FormDesignerUi) {}
    fn choice_made(&mut self, ui: &FormDesignerUi) {}
    fn closing(&mut self, ui: &FormDesignerUi, e: &phai_ui::events::ClosingEventArgs) {}
    fn shown(&mut self, ui: &FormDesignerUi) {}
    fn tool_added(&mut self, ui: &FormDesignerUi) {}
    fn value_key(&mut self, ui: &FormDesignerUi, e: &phai_ui::events::KeyEventArgs) {}
}

struct Host<E> {
    ui: FormDesignerUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: FormDesignerEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &FormDesignerUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: FormDesignerEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &FormDesignerUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

/// A menu item or toolbar button chosen: its method.
fn chosen<E: FormDesignerEvents + 'static>(me: &Me<E>) -> impl FnMut(&String) + 'static {
    call_with(me, |e: &mut E, ui: &FormDesignerUi, id: &String| match id.as_str() {
        "new_form" => e.new_form(ui),
        "open_form" => e.open_form(ui),
        "save_form" => e.save_form(ui),
        "save_form_as" => e.save_form_as(ui),
        "exit" => e.exit(ui),
        "undo" => e.undo(ui),
        "redo" => e.redo(ui),
        "cut" => e.cut(ui),
        "copy" => e.copy(ui),
        "paste" => e.paste(ui),
        "delete" => e.delete(ui),
        "select_all" => e.select_all(ui),
        "zoom_in" => e.zoom_in(ui),
        "zoom_out" => e.zoom_out(ui),
        "zoom_reset" => e.zoom_reset(ui),
        "grid_toggle" => e.grid_toggle(ui),
        "snaplines_toggle" => e.snaplines_toggle(ui),
        "lock_toggle" => e.lock_toggle(ui),
        _ => {}
    })
}

impl FormDesignerUi {
    /// Whether menu item (or toolbar button) `item` is ticked - its id in the form.
    pub fn item_checked(&self, item: &str) -> bool {
        phai_ui::menu::item_checked(self.hwnd, item)
    }

    /// Ticks menu item (and toolbar button) `item`, or takes the tick away - Checked.
    pub fn set_item_checked(&self, item: &str, on: bool) {
        phai_ui::menu::set_item_checked(self.hwnd, item, on)
    }

    /// Menu item (and toolbar button) `item` usable or greyed - Enabled.
    pub fn set_item_enabled(&self, item: &str, on: bool) {
        phai_ui::menu::set_item_enabled(self.hwnd, item, on)
    }

    /// Runs the window until it closes.
    pub fn run<E: FormDesignerEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: FormDesignerEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: FormDesignerEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: FormDesignerEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: FormDesignerEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("Form Designer"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Form Designer"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
    }

    /// The words in the window's title bar.
    pub fn title(&self) -> String {
        form::title(self.hwnd)
    }

    /// Changes the words in the window's title bar.
    pub fn set_title(&self, s: &str) {
        form::set_title(self.hwnd, s)
    }

    /// Changes the words of menu item (and toolbar button) `item`.
    pub fn set_item_text(&self, item: &str, text: &str) {
        phai_ui::menu::set_item_text(self.hwnd, item, text)
    }

    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].
    pub fn invoker(&self) -> phai_ui::invoke::Invoker {
        phai_ui::invoke::Invoker::new(self.hwnd)
    }

    /// From any thread: `f` runs on the window's thread with the program and the controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: FormDesignerEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &FormDesignerUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<FormDesignerUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: FormDesignerEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &FormDesignerUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<FormDesignerUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Form Designer"));
        form::set_placeholder(self.tool_search.hwnd(), t("Search Toolbox"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.props_title.hwnd()), t("Properties"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.value_label.hwnd()), t("Value"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.set.hwnd()), t("Set"));
    }

    fn make<E: FormDesignerEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: FormDesignerEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("FormDesigner", t("Form Designer"), (1180, 740), main);
        form::stack_when_narrow(area);
        let tool_search = form::control(area, "edit", "tool_search", "", "", Place { x: 8, y: 8, w: 200, h: 26, anchor: "", dock: "none", within: (1180, 740), phone: "read" });
        form::set_placeholder(tool_search, t("Search Toolbox"));
        let tools = form::control(area, "list", "tools", "", "", Place { x: 8, y: 40, w: 200, h: 666, anchor: "left top bottom", dock: "none", within: (1180, 740), phone: "read" });
        form::set_columns(tools, &[(t("Toolbox"), 180)]);
        let surface = form::control(area, "textarea", "surface", "", "", Place { x: 216, y: 8, w: 664, h: 698, anchor: "all", dock: "none", within: (1180, 740), phone: "read" });
        phai_ui::ctl::TextBox(surface).set_read_only(true);
        let props_title = form::control(area, "label", "props_title", "", t("Properties"), Place { x: 888, y: 8, w: 284, h: 22, anchor: "top right", dock: "none", within: (1180, 740), phone: "read" });
        form::set_font(props_title, 0, true);
        let props = form::control(area, "list", "props", "", "", Place { x: 888, y: 34, w: 284, h: 540, anchor: "top right bottom", dock: "none", within: (1180, 740), phone: "read" });
        form::set_columns(props, &[(t("Property"), 130), (t("Value"), 140)]);
        let value_label = form::control(area, "label", "value_label", "", t("Value"), Place { x: 888, y: 582, w: 284, h: 20, anchor: "right bottom", dock: "none", within: (1180, 740), phone: "read" });
        let value = form::control(area, "edit", "value", "", "", Place { x: 888, y: 604, w: 212, h: 26, anchor: "right bottom", dock: "none", within: (1180, 740), phone: "read" });
        let set = form::control(area, "button", "set", "primary", t("Set"), Place { x: 1106, y: 604, w: 66, h: 26, anchor: "right bottom", dock: "none", within: (1180, 740), phone: "read" });
        let choices = form::control(area, "combo", "choices", "", "", Place { x: 888, y: 638, w: 284, h: 26, anchor: "right bottom", dock: "none", within: (1180, 740), phone: "read" });
        phai_ui::props::editable(choices, true);
        form::set_items(choices, &[]);
        let said = form::control(area, "label", "said", "muted", "", Place { x: 888, y: 670, w: 284, h: 36, anchor: "right bottom", dock: "none", within: (1180, 740), phone: "read" });
        let status = form::control(area, "statusbar", "status", "", "", Place { x: 0, y: 714, w: 1180, h: 26, anchor: "", dock: "bottom", within: (1180, 740), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let menus = vec![phai_ui::menu::Menu { label: t("&File"), items: vec![phai_ui::menu::Item { id: "new_form", label: t("New Form"), key: "Ctrl+N", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "open_form", label: t("Open..."), key: "Ctrl+O", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "save_form", label: t("Save"), key: "Ctrl+S", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "save_form_as", label: t("Save As..."), key: "Ctrl+Shift+S", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { separator: true, ..Default::default() }, phai_ui::menu::Item { id: "exit", label: t("Exit"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }] }, phai_ui::menu::Menu { label: t("&Edit"), items: vec![phai_ui::menu::Item { id: "undo", label: t("Undo"), key: "Ctrl+Z", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "redo", label: t("Redo"), key: "Ctrl+Y", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { separator: true, ..Default::default() }, phai_ui::menu::Item { id: "cut", label: t("Cut"), key: "Ctrl+X", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "copy", label: t("Copy"), key: "Ctrl+C", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "paste", label: t("Paste"), key: "Ctrl+V", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "delete", label: t("Delete"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { separator: true, ..Default::default() }, phai_ui::menu::Item { id: "select_all", label: t("Select All"), key: "Ctrl+A", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }] }, phai_ui::menu::Menu { label: t("&View"), items: vec![phai_ui::menu::Item { id: "zoom_in", label: t("Zoom In"), key: "Ctrl+Shift+.", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "zoom_out", label: t("Zoom Out"), key: "Ctrl+Shift+,", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "zoom_reset", label: t("Zoom 100%"), key: "Ctrl+0", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { separator: true, ..Default::default() }, phai_ui::menu::Item { id: "grid_toggle", label: t("Snap to Grid"), key: "", glyph: 0, checked: true, check_on_click: true, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "snaplines_toggle", label: t("Snaplines"), key: "", glyph: 0, checked: true, check_on_click: true, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "lock_toggle", label: t("Lock Controls"), key: "", glyph: 0, checked: false, check_on_click: true, disabled: false, hidden: false, separator: false, items: vec![] }] }];
        phai_ui::menu::shortcuts(hwnd, &menus, chosen(&me));
        phai_ui::menu::menu_bar(hwnd, menus, chosen(&me));
        let ui = FormDesignerUi {
            hwnd,
            area,
            tool_search: phai_ui::ctl::TextBox(tool_search),
            tools: phai_ui::ctl::ListView(tools),
            surface: phai_ui::ctl::TextBox(surface),
            props_title: phai_ui::ctl::Label(props_title),
            props: phai_ui::ctl::ListView(props),
            value_label: phai_ui::ctl::Label(value_label),
            value: phai_ui::ctl::TextBox(value),
            set: phai_ui::ctl::Button(set),
            choices: phai_ui::ctl::ComboBox(choices),
            said: phai_ui::ctl::Label(said),
            status: phai_ui::ctl::StatusBar(status),
        };
        form::on(ui.tool_search.hwnd(), "input", call(&me, |e: &mut E, ui: &FormDesignerUi| e.tool_search_changed(ui)));
        form::on(ui.tools.hwnd(), "click", call(&me, |e: &mut E, ui: &FormDesignerUi| e.tool_chosen(ui)));
        form::on(ui.tools.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &FormDesignerUi| e.tool_added(ui)));
        form::on(ui.surface.hwnd(), "input", call(&me, |e: &mut E, ui: &FormDesignerUi| e.surface_changed(ui)));
        form::on(ui.props.hwnd(), "click", call(&me, |e: &mut E, ui: &FormDesignerUi| e.prop_chosen(ui)));
        form::on_key(ui.value.hwnd(), "keydown", call_with(&me, |e: &mut E, ui: &FormDesignerUi, a: &phai_ui::events::KeyEventArgs| e.value_key(ui, a)));
        form::on(ui.set.hwnd(), "click", call(&me, |e: &mut E, ui: &FormDesignerUi| e.set_clicked(ui)));
        form::on(ui.choices.hwnd(), "change", call(&me, |e: &mut E, ui: &FormDesignerUi| e.choice_made(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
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
        let mut shown = call(&me, |e: &mut E, ui: &FormDesignerUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
