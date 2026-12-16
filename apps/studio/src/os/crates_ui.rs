// Made by Phai Studio from crates.phf for Linux - do not change this file; change the form.
// The same CratesUi and CratesEvents as crates_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Manage Crates",
    "Browse crates.io",
    "Installed",
    "Search",
    "Crate",
    "Version",
    "Downloads",
    "Description",
    "Add",
    "cargo add: the crate chosen on the left joins the project",
    "Remove",
    "cargo remove: the crate chosen on the right leaves the project",
    "Close",
];

/// The window and every control in it, by the ids the form gives them.
pub struct CratesUi {
    pub hwnd: HWND,
    area: HWND,
    pub browse_label: phai_ui::ctl::Label,
    pub installed_label: phai_ui::ctl::Label,
    pub query: phai_ui::ctl::TextBox,
    pub search: phai_ui::ctl::Button,
    pub found: phai_ui::ctl::ListView,
    pub installed: phai_ui::ctl::ListView,
    pub add: phai_ui::ctl::Button,
    pub remove: phai_ui::ctl::Button,
    pub say: phai_ui::ctl::Label,
    pub close: phai_ui::ctl::Button,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait CratesEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &CratesUi) {}
    fn search_clicked(&mut self, ui: &CratesUi) {}
    fn add_clicked(&mut self, ui: &CratesUi) {}
    fn remove_clicked(&mut self, ui: &CratesUi) {}
    fn close_clicked(&mut self, ui: &CratesUi) {}
    fn closed(&mut self, ui: &CratesUi) {}
    fn shown(&mut self, ui: &CratesUi) {}
}

struct Host<E> {
    ui: CratesUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: CratesEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &CratesUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: CratesEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &CratesUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl CratesUi {
    /// Runs the window until it closes.
    pub fn run<E: CratesEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: CratesEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: CratesEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: CratesEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: CratesEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("Manage Crates"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Manage Crates"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: CratesEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &CratesUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<CratesUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: CratesEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &CratesUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<CratesUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Manage Crates"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.browse_label.hwnd()), t("Browse crates.io"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.installed_label.hwnd()), t("Installed"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.search.hwnd()), t("Search"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.add.hwnd()), t("Add"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.remove.hwnd()), t("Remove"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.close.hwnd()), t("Close"));
    }

    fn make<E: CratesEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: CratesEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("Crates", t("Manage Crates"), (900, 600), main);
        form::stack_when_narrow(area);
        let browse_label = form::control(area, "label", "browse_label", "", t("Browse crates.io"), Place { x: 11, y: 11, w: 554, h: 24, anchor: "left top right", dock: "none", within: (900, 600), phone: "read" });
        form::set_font(browse_label, 0, true);
        let installed_label = form::control(area, "label", "installed_label", "", t("Installed"), Place { x: 576, y: 11, w: 313, h: 24, anchor: "top right", dock: "none", within: (900, 600), phone: "read" });
        form::set_font(installed_label, 0, true);
        let query = form::control(area, "edit", "query", "", "", Place { x: 11, y: 37, w: 452, h: 28, anchor: "left top right", dock: "none", within: (900, 600), phone: "read" });
        let search = form::control(area, "button", "search", "primary", t("Search"), Place { x: 469, y: 37, w: 96, h: 28, anchor: "top right", dock: "none", within: (900, 600), phone: "read" });
        let found = form::control(area, "list", "found", "", "", Place { x: 11, y: 71, w: 554, h: 455, anchor: "all", dock: "none", within: (900, 600), phone: "read" });
        form::set_columns(found, &[(t("Crate"), 170), (t("Version"), 80), (t("Downloads"), 90), (t("Description"), 420)]);
        let installed = form::control(area, "list", "installed", "", "", Place { x: 576, y: 37, w: 313, h: 489, anchor: "top right bottom", dock: "none", within: (900, 600), phone: "read" });
        form::set_columns(installed, &[(t("Crate"), 170), (t("Version"), 140)]);
        let add = form::control(area, "button", "add", "", t("Add"), Place { x: 11, y: 532, w: 96, h: 28, anchor: "left bottom", dock: "none", within: (900, 600), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(add), t("cargo add: the crate chosen on the left joins the project"));
        let remove = form::control(area, "button", "remove", "", t("Remove"), Place { x: 576, y: 532, w: 96, h: 28, anchor: "right bottom", dock: "none", within: (900, 600), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(remove), t("cargo remove: the crate chosen on the right leaves the project"));
        let say = form::control(area, "label", "say", "muted", "", Place { x: 11, y: 566, w: 770, h: 24, anchor: "left right bottom", dock: "none", within: (900, 600), phone: "read" });
        let close = form::control(area, "button", "close", "", t("Close"), Place { x: 793, y: 564, w: 96, h: 28, anchor: "right bottom", dock: "none", within: (900, 600), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = CratesUi {
            hwnd,
            area,
            browse_label: phai_ui::ctl::Label(browse_label),
            installed_label: phai_ui::ctl::Label(installed_label),
            query: phai_ui::ctl::TextBox(query),
            search: phai_ui::ctl::Button(search),
            found: phai_ui::ctl::ListView(found),
            installed: phai_ui::ctl::ListView(installed),
            add: phai_ui::ctl::Button(add),
            remove: phai_ui::ctl::Button(remove),
            say: phai_ui::ctl::Label(say),
            close: phai_ui::ctl::Button(close),
        };
        form::on(ui.search.hwnd(), "click", call(&me, |e: &mut E, ui: &CratesUi| e.search_clicked(ui)));
        form::on(ui.found.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &CratesUi| e.add_clicked(ui)));
        form::on(ui.add.hwnd(), "click", call(&me, |e: &mut E, ui: &CratesUi| e.add_clicked(ui)));
        form::on(ui.remove.hwnd(), "click", call(&me, |e: &mut E, ui: &CratesUi| e.remove_clicked(ui)));
        form::on(ui.close.hwnd(), "click", call(&me, |e: &mut E, ui: &CratesUi| e.close_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_default_buttons(hwnd, Some(host.borrow().ui.search.hwnd()), Some(host.borrow().ui.close.hwnd()));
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
        let mut shown = call(&me, |e: &mut E, ui: &CratesUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
