// Made by Phai Studio from search.phf for Linux - do not change this file; change the form.
// The same SearchUi and SearchEvents as search_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Search",
    "Name",
    "Where",
    "Shortcut",
    "Go",
    "Close",
];

/// The window and every control in it, by the ids the form gives them.
pub struct SearchUi {
    pub hwnd: HWND,
    area: HWND,
    pub query: phai_ui::ctl::TextBox,
    pub found: phai_ui::ctl::ListView,
    pub go: phai_ui::ctl::Button,
    pub cancel: phai_ui::ctl::Button,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait SearchEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &SearchUi) {}
    fn query_changed(&mut self, ui: &SearchUi) {}
    fn go_clicked(&mut self, ui: &SearchUi) {}
    fn cancel_clicked(&mut self, ui: &SearchUi) {}
    fn shown(&mut self, ui: &SearchUi) {}
    fn query_key_down(&mut self, ui: &SearchUi, e: &phai_ui::events::KeyEventArgs) {}
}

struct Host<E> {
    ui: SearchUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: SearchEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &SearchUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: SearchEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &SearchUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl SearchUi {
    /// Runs the window until it closes.
    pub fn run<E: SearchEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: SearchEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: SearchEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: SearchEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: SearchEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("Search"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Search"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: SearchEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &SearchUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<SearchUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: SearchEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &SearchUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<SearchUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Search"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.go.hwnd()), t("Go"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.cancel.hwnd()), t("Close"));
    }

    fn make<E: SearchEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: SearchEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("Search", t("Search"), (704, 401), main);
        form::stack_when_narrow(area);
        let query = form::control(area, "edit", "query", "", "", Place { x: 8, y: 8, w: 688, h: 26, anchor: "left top right", dock: "none", within: (704, 401), phone: "read" });
        let found = form::control(area, "list", "found", "", "", Place { x: 8, y: 42, w: 688, h: 351, anchor: "all", dock: "none", within: (704, 401), phone: "read" });
        form::set_columns(found, &[(t("Name"), 260), (t("Where"), 300), (t("Shortcut"), 110)]);
        let go = form::control(area, "button", "go", "", t("Go"), Place { x: 0, y: 0, w: 1, h: 1, anchor: "", dock: "none", within: (704, 401), phone: "read" });
        phai_ui::ctl::Control::set_visible(phai_ui::ctl::Label(go), false);
        let cancel = form::control(area, "button", "cancel", "", t("Close"), Place { x: 0, y: 0, w: 1, h: 1, anchor: "", dock: "none", within: (704, 401), phone: "read" });
        phai_ui::ctl::Control::set_visible(phai_ui::ctl::Label(cancel), false);
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = SearchUi {
            hwnd,
            area,
            query: phai_ui::ctl::TextBox(query),
            found: phai_ui::ctl::ListView(found),
            go: phai_ui::ctl::Button(go),
            cancel: phai_ui::ctl::Button(cancel),
        };
        form::on(ui.query.hwnd(), "input", call(&me, |e: &mut E, ui: &SearchUi| e.query_changed(ui)));
        form::on_key(ui.query.hwnd(), "keydown", call_with(&me, |e: &mut E, ui: &SearchUi, a: &phai_ui::events::KeyEventArgs| e.query_key_down(ui, a)));
        form::on(ui.found.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &SearchUi| e.go_clicked(ui)));
        form::on(ui.go.hwnd(), "click", call(&me, |e: &mut E, ui: &SearchUi| e.go_clicked(ui)));
        form::on(ui.cancel.hwnd(), "click", call(&me, |e: &mut E, ui: &SearchUi| e.cancel_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_default_buttons(hwnd, Some(host.borrow().ui.go.hwnd()), Some(host.borrow().ui.cancel.hwnd()));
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
        let mut shown = call(&me, |e: &mut E, ui: &SearchUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
