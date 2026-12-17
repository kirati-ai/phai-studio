// Made by Phai Studio from find_results.phf for Linux - do not change this file; change the form.
// The same FindResultsUi and FindResultsEvents as find_results_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Find Results",
    "Find what:",
    "Words to find in the project's files",
    "Match case",
    "Find All",
    "File",
    "Line",
    "Code",
];

/// The window and every control in it, by the ids the form gives them.
pub struct FindResultsUi {
    pub hwnd: HWND,
    area: HWND,
    pub what_label: phai_ui::ctl::Label,
    pub what: phai_ui::ctl::TextBox,
    pub match_case: phai_ui::ctl::CheckBox,
    pub find: phai_ui::ctl::Button,
    pub said: phai_ui::ctl::Label,
    pub rows: phai_ui::ctl::ListView,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait FindResultsEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &FindResultsUi) {}
    fn find_clicked(&mut self, ui: &FindResultsUi) {}
    fn what_key(&mut self, ui: &FindResultsUi, e: &phai_ui::events::KeyEventArgs) {}
    fn row_opened(&mut self, ui: &FindResultsUi) {}
    fn rows_key(&mut self, ui: &FindResultsUi, e: &phai_ui::events::KeyEventArgs) {}
}

thread_local! {
    /// Each FindResults put on a form ([`FindResultsUi::create_in`]): what gives its controls to the form's code ([`FindResultsUi::with`]).
    static PLACED: RefCell<std::collections::HashMap<u32, Rc<dyn Fn(&mut dyn FnMut(&FindResultsUi)) -> bool>>> = RefCell::new(std::collections::HashMap::new());
}

struct Host<E> {
    ui: FindResultsUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: FindResultsEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &FindResultsUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: FindResultsEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &FindResultsUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl FindResultsUi {
    /// Runs the window until it closes.
    pub fn run<E: FindResultsEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: FindResultsEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: FindResultsEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: FindResultsEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: FindResultsEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
        let (hwnd, host) = Self::make_host(false, events);
        let answer = form::show_dialog(owner, hwnd);
        (answer, Rc::try_unwrap(host).ok().map(|h| h.into_inner().events))
    }

    /// Puts this user control on `parent` - a panel of another window, or a window's inside - which it
    /// fills, laid out again as it is resized; its controls are its own (the same ids elsewhere are other
    /// controls) and answer to `events`, its own code. `id` is Windows' control id (not used here).
    pub fn create_in<E: FindResultsEvents + 'static>(parent: HWND, id: i32, events: E) -> HWND {
        let _ = id;
        form::set_next_parent(parent);
        let (hwnd, host) = Self::make_host(false, events);
        let weak = Rc::downgrade(&host);
        // gives its controls while it is there (not while its own method runs); false once it is gone
        let give: Rc<dyn Fn(&mut dyn FnMut(&FindResultsUi)) -> bool> = Rc::new(move |f: &mut dyn FnMut(&FindResultsUi)| {
            let Some(h) = weak.upgrade() else { return false };
            if let Ok(h) = h.try_borrow() {
                f(&h.ui);
            }
            true
        });
        PLACED.with(|m| m.borrow_mut().insert(hwnd.0, give));
        // kept while it is there: let go when it is closed or its window is
        form::keep_in(hwnd, Box::new(host));
        hwnd
    }

    /// The controls of the FindResults that is window `h`, for the form it is on: `f` given them.
    /// None when `h` is not one, or it has closed.
    pub fn with<R>(h: impl Into<HWND>, f: impl FnOnce(&FindResultsUi) -> R) -> Option<R> {
        let h: HWND = h.into();
        let give = PLACED.with(|m| m.borrow().get(&h.0).cloned())?;
        let mut f = Some(f);
        let mut out = None;
        if !give(&mut |ui: &FindResultsUi| out = f.take().map(|f| f(ui))) {
            // closed: nothing kept of it
            PLACED.with(|m| m.borrow_mut().remove(&h.0));
        }
        out
    }

    /// Tells the form it is on that it changed: the form's `on_change` for it runs - as a
    /// UserControl raising its own event.
    pub fn notify_parent(&self) {
        form::notify_parent(self.hwnd);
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
        form::message_box(self.hwnd, text, &t("Find Results"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Find Results"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: FindResultsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &FindResultsUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<FindResultsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: FindResultsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &FindResultsUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<FindResultsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Find Results"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.what_label.hwnd()), t("Find what:"));
        form::set_placeholder(self.what.hwnd(), t("Words to find in the project's files"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.match_case.hwnd()), t("Match case"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.find.hwnd()), t("Find All"));
    }

    fn make<E: FindResultsEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: FindResultsEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("FindResults", t("Find Results"), (800, 300), main);
        form::stack_when_narrow(area);
        let what_label = form::control(area, "label", "what_label", "", t("Find what:"), Place { x: 6, y: 6, w: 84, h: 20, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        let what = form::control(area, "edit", "what", "", "", Place { x: 92, y: 2, w: 260, h: 24, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        form::set_placeholder(what, t("Words to find in the project's files"));
        let match_case = form::control(area, "checkbox", "match_case", "", t("Match case"), Place { x: 360, y: 2, w: 120, h: 24, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        let find = form::control(area, "button", "find", "primary", t("Find All"), Place { x: 484, y: 2, w: 100, h: 24, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        let said = form::control(area, "label", "said", "muted", "", Place { x: 592, y: 4, w: 204, h: 20, anchor: "left top right", dock: "none", within: (800, 300), phone: "read" });
        let rows = form::control(area, "list", "rows", "", "", Place { x: 0, y: 28, w: 800, h: 272, anchor: "all", dock: "none", within: (800, 300), phone: "read" });
        form::set_columns(rows, &[(t("File"), 220), (t("Line"), 60), (t("Code"), 500)]);
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = FindResultsUi {
            hwnd,
            area,
            what_label: phai_ui::ctl::Label(what_label),
            what: phai_ui::ctl::TextBox(what),
            match_case: phai_ui::ctl::CheckBox(match_case),
            find: phai_ui::ctl::Button(find),
            said: phai_ui::ctl::Label(said),
            rows: phai_ui::ctl::ListView(rows),
        };
        form::on_key(ui.what.hwnd(), "keydown", call_with(&me, |e: &mut E, ui: &FindResultsUi, a: &phai_ui::events::KeyEventArgs| e.what_key(ui, a)));
        form::on(ui.find.hwnd(), "click", call(&me, |e: &mut E, ui: &FindResultsUi| e.find_clicked(ui)));
        form::on(ui.rows.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &FindResultsUi| e.row_opened(ui)));
        form::on_key(ui.rows.hwnd(), "keydown", call_with(&me, |e: &mut E, ui: &FindResultsUi, a: &phai_ui::events::KeyEventArgs| e.rows_key(ui, a)));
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
        (hwnd, host)
    }
}
