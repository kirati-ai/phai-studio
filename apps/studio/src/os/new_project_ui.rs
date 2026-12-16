// Made by Phai Studio from new_project.phf for Linux - do not change this file; change the form.
// The same NewProjectUi and NewProjectEvents as new_project_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "New Project",
    "What kind of project?",
    "Search templates",
    "Template",
    "Next...",
    "Cancel",
];

/// The window and every control in it, by the ids the form gives them.
pub struct NewProjectUi {
    pub hwnd: HWND,
    area: HWND,
    pub head: phai_ui::ctl::Label,
    pub search: phai_ui::ctl::TextBox,
    pub language: phai_ui::ctl::ComboBox,
    pub templates: phai_ui::ctl::ListView,
    pub card: phai_ui::ctl::Panel,
    pub big: phai_ui::ctl::PictureBox,
    pub group: phai_ui::ctl::Label,
    pub name: phai_ui::ctl::Label,
    pub about: phai_ui::ctl::Label,
    pub rule: phai_ui::ctl::Panel,
    pub next: phai_ui::ctl::Button,
    pub cancel: phai_ui::ctl::Button,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait NewProjectEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &NewProjectUi) {}
    fn search_changed(&mut self, ui: &NewProjectUi) {}
    fn language_changed(&mut self, ui: &NewProjectUi) {}
    fn template_chosen(&mut self, ui: &NewProjectUi) {}
    fn next_clicked(&mut self, ui: &NewProjectUi) {}
    fn cancel_clicked(&mut self, ui: &NewProjectUi) {}
    fn shown(&mut self, ui: &NewProjectUi) {}
}

struct Host<E> {
    ui: NewProjectUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: NewProjectEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &NewProjectUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: NewProjectEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &NewProjectUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl NewProjectUi {
    /// Runs the window until it closes.
    pub fn run<E: NewProjectEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: NewProjectEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: NewProjectEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: NewProjectEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: NewProjectEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("New Project"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("New Project"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: NewProjectEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &NewProjectUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<NewProjectUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: NewProjectEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &NewProjectUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<NewProjectUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("New Project"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.head.hwnd()), t("What kind of project?"));
        form::set_placeholder(self.search.hwnd(), t("Search templates"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.next.hwnd()), t("Next..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.cancel.hwnd()), t("Cancel"));
    }

    fn make<E: NewProjectEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: NewProjectEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("NewProject", t("New Project"), (1040, 640), main);
        form::stack_when_narrow(area);
        let head = form::control(area, "label", "head", "", t("What kind of project?"), Place { x: 20, y: 14, w: 480, h: 24, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        form::set_font(head, 0, true);
        let search = form::control(area, "edit", "search", "", "", Place { x: 20, y: 44, w: 256, h: 30, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        form::set_placeholder(search, t("Search templates"));
        let language = form::control(area, "combo", "language", "", "", Place { x: 284, y: 44, w: 216, h: 30, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        form::set_items(language, &[]);
        let templates = form::control(area, "list", "templates", "", "", Place { x: 12, y: 82, w: 496, h: 490, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        form::set_columns(templates, &[(t("Template"), 200)]);
        let card = form::control(area, "panel", "card", "card", "", Place { x: 520, y: 16, w: 500, h: 556, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        let big = form::control(area, "picture", "big", "", "", Place { x: 536, y: 32, w: 468, h: 320, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        let group = form::control(area, "label", "group", "muted", "", Place { x: 540, y: 372, w: 460, h: 22, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        form::set_font(group, 0, true);
        let name = form::control(area, "label", "name", "", "", Place { x: 540, y: 396, w: 460, h: 34, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        form::set_font(name, 14, true);
        let about = form::control(area, "label", "about", "wrap", "", Place { x: 540, y: 436, w: 460, h: 116, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        let rule = form::control(area, "panel", "rule", "line", "", Place { x: 0, y: 581, w: 1040, h: 1, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        let next = form::control(area, "button", "next", "primary", t("Next..."), Place { x: 804, y: 594, w: 104, h: 30, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        let cancel = form::control(area, "button", "cancel", "", t("Cancel"), Place { x: 916, y: 594, w: 104, h: 30, anchor: "", dock: "none", within: (1040, 640), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = NewProjectUi {
            hwnd,
            area,
            head: phai_ui::ctl::Label(head),
            search: phai_ui::ctl::TextBox(search),
            language: phai_ui::ctl::ComboBox(language),
            templates: phai_ui::ctl::ListView(templates),
            card: phai_ui::ctl::Panel(card),
            big: phai_ui::ctl::PictureBox(big),
            group: phai_ui::ctl::Label(group),
            name: phai_ui::ctl::Label(name),
            about: phai_ui::ctl::Label(about),
            rule: phai_ui::ctl::Panel(rule),
            next: phai_ui::ctl::Button(next),
            cancel: phai_ui::ctl::Button(cancel),
        };
        form::on(ui.search.hwnd(), "input", call(&me, |e: &mut E, ui: &NewProjectUi| e.search_changed(ui)));
        form::on(ui.language.hwnd(), "change", call(&me, |e: &mut E, ui: &NewProjectUi| e.language_changed(ui)));
        form::on(ui.templates.hwnd(), "click", call(&me, |e: &mut E, ui: &NewProjectUi| e.template_chosen(ui)));
        form::on(ui.templates.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &NewProjectUi| e.next_clicked(ui)));
        form::on(ui.next.hwnd(), "click", call(&me, |e: &mut E, ui: &NewProjectUi| e.next_clicked(ui)));
        form::on(ui.cancel.hwnd(), "click", call(&me, |e: &mut E, ui: &NewProjectUi| e.cancel_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_default_buttons(hwnd, Some(host.borrow().ui.next.hwnd()), Some(host.borrow().ui.cancel.hwnd()));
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
        let mut shown = call(&me, |e: &mut E, ui: &NewProjectUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
