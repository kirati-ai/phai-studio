// Made by Phai Studio from output.phf for Linux - do not change this file; change the form.
// The same OutputUi and OutputEvents as output_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Output",
    "Show output from:",
    "All output",
    "Build",
    "Debug",
    "Tests",
    "Data",
    "Tools",
    "Go to",
    "Open the file and line the line at the caret names - a double-click on it does the same",
    "Copy all",
    "Every line shown, to the clipboard",
    "Clear all",
];

/// The window and every control in it, by the ids the form gives them.
pub struct OutputUi {
    pub hwnd: HWND,
    area: HWND,
    pub from: phai_ui::ctl::Label,
    pub source: phai_ui::ctl::ComboBox,
    pub go_to: phai_ui::ctl::Button,
    pub copy_all: phai_ui::ctl::Button,
    pub clear_all: phai_ui::ctl::Button,
    pub text: phai_ui::ctl::TextBox,
    pub flush: phai_ui::ctl::Timer,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait OutputEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &OutputUi) {}
    fn source_changed(&mut self, ui: &OutputUi) {}
    fn go_to_clicked(&mut self, ui: &OutputUi) {}
    fn copy_all_clicked(&mut self, ui: &OutputUi) {}
    fn clear_all_clicked(&mut self, ui: &OutputUi) {}
    fn flush_ticked(&mut self, ui: &OutputUi) {}
    fn line_opened(&mut self, ui: &OutputUi) {}
}

thread_local! {
    /// Each Output put on a form ([`OutputUi::create_in`]): what gives its controls to the form's code ([`OutputUi::with`]).
    static PLACED: RefCell<std::collections::HashMap<u32, Rc<dyn Fn(&mut dyn FnMut(&OutputUi)) -> bool>>> = RefCell::new(std::collections::HashMap::new());
}

struct Host<E> {
    ui: OutputUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: OutputEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &OutputUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: OutputEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &OutputUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl OutputUi {
    /// Runs the window until it closes.
    pub fn run<E: OutputEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: OutputEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: OutputEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: OutputEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: OutputEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
        let (hwnd, host) = Self::make_host(false, events);
        let answer = form::show_dialog(owner, hwnd);
        (answer, Rc::try_unwrap(host).ok().map(|h| h.into_inner().events))
    }

    /// Puts this user control on `parent` - a panel of another window, or a window's inside - which it
    /// fills, laid out again as it is resized; its controls are its own (the same ids elsewhere are other
    /// controls) and answer to `events`, its own code. `id` is Windows' control id (not used here).
    pub fn create_in<E: OutputEvents + 'static>(parent: HWND, id: i32, events: E) -> HWND {
        let _ = id;
        form::set_next_parent(parent);
        let (hwnd, host) = Self::make_host(false, events);
        let weak = Rc::downgrade(&host);
        // gives its controls while it is there (not while its own method runs); false once it is gone
        let give: Rc<dyn Fn(&mut dyn FnMut(&OutputUi)) -> bool> = Rc::new(move |f: &mut dyn FnMut(&OutputUi)| {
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

    /// The controls of the Output that is window `h`, for the form it is on: `f` given them.
    /// None when `h` is not one, or it has closed.
    pub fn with<R>(h: impl Into<HWND>, f: impl FnOnce(&OutputUi) -> R) -> Option<R> {
        let h: HWND = h.into();
        let give = PLACED.with(|m| m.borrow().get(&h.0).cloned())?;
        let mut f = Some(f);
        let mut out = None;
        if !give(&mut |ui: &OutputUi| out = f.take().map(|f| f(ui))) {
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
        form::message_box(self.hwnd, text, &t("Output"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Output"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: OutputEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &OutputUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<OutputUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: OutputEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &OutputUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<OutputUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Output"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.from.hwnd()), t("Show output from:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.go_to.hwnd()), t("Go to"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.copy_all.hwnd()), t("Copy all"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.clear_all.hwnd()), t("Clear all"));
    }

    fn make<E: OutputEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: OutputEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("Output", t("Output"), (800, 300), main);
        form::stack_when_narrow(area);
        let from = form::control(area, "label", "from", "", t("Show output from:"), Place { x: 8, y: 6, w: 118, h: 20, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        let source = form::control(area, "combo", "source", "", "", Place { x: 128, y: 2, w: 180, h: 24, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        form::set_items(source, &[t("All output"), t("Build"), t("Debug"), t("Tests"), t("Data"), t("Tools")]);
        let go_to = form::control(area, "button", "go_to", "", t("Go to"), Place { x: 316, y: 2, w: 90, h: 24, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(go_to), t("Open the file and line the line at the caret names - a double-click on it does the same"));
        let copy_all = form::control(area, "button", "copy_all", "", t("Copy all"), Place { x: 412, y: 2, w: 120, h: 24, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(copy_all), t("Every line shown, to the clipboard"));
        let clear_all = form::control(area, "button", "clear_all", "", t("Clear all"), Place { x: 538, y: 2, w: 110, h: 24, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        let text = form::control(area, "textarea", "text", "readonly", "", Place { x: 0, y: 28, w: 800, h: 272, anchor: "all", dock: "none", within: (800, 300), phone: "read" });
        form::set_font(text, 7, false);
        phai_ui::props::word_wrap(text, false);
        phai_ui::ctl::TextBox(text).set_read_only(true);
        let flush = form::control(area, "timer", "flush", "", "", Place { x: 0, y: 0, w: 0, h: 0, anchor: "", dock: "none", within: (800, 300), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let flush = form::timer(50, true, call(&me, |e: &mut E, ui: &OutputUi| e.flush_ticked(ui)));
        let ui = OutputUi {
            hwnd,
            area,
            from: phai_ui::ctl::Label(from),
            source: phai_ui::ctl::ComboBox(source),
            go_to: phai_ui::ctl::Button(go_to),
            copy_all: phai_ui::ctl::Button(copy_all),
            clear_all: phai_ui::ctl::Button(clear_all),
            text: phai_ui::ctl::TextBox(text),
            flush,
        };
        form::on(ui.source.hwnd(), "change", call(&me, |e: &mut E, ui: &OutputUi| e.source_changed(ui)));
        form::on(ui.go_to.hwnd(), "click", call(&me, |e: &mut E, ui: &OutputUi| e.go_to_clicked(ui)));
        form::on(ui.copy_all.hwnd(), "click", call(&me, |e: &mut E, ui: &OutputUi| e.copy_all_clicked(ui)));
        form::on(ui.clear_all.hwnd(), "click", call(&me, |e: &mut E, ui: &OutputUi| e.clear_all_clicked(ui)));
        form::on(ui.text.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &OutputUi| e.line_opened(ui)));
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
