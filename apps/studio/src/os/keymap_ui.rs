// Made by Phai Studio from keymap.phf for Linux - do not change this file; change the form.
// The same KeymapUi and KeymapEvents as keymap_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Keyboard Shortcuts",
    "Search commands",
    "Command",
    "Where",
    "Shortcut",
    "Press the keys:",
    "(press keys)",
    "Assign",
    "Remove",
    "Reset All",
    "Close",
];

/// The window and every control in it, by the ids the form gives them.
pub struct KeymapUi {
    pub hwnd: HWND,
    area: HWND,
    pub find: phai_ui::ctl::TextBox,
    pub commands: phai_ui::ctl::ListView,
    pub press_label: phai_ui::ctl::Label,
    pub keys: phai_ui::ctl::TextBox,
    pub assign: phai_ui::ctl::Button,
    pub remove: phai_ui::ctl::Button,
    pub said: phai_ui::ctl::Label,
    pub reset: phai_ui::ctl::Button,
    pub close: phai_ui::ctl::Button,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait KeymapEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &KeymapUi) {}
    fn find_changed(&mut self, ui: &KeymapUi) {}
    fn command_chosen(&mut self, ui: &KeymapUi) {}
    fn assign_clicked(&mut self, ui: &KeymapUi) {}
    fn remove_clicked(&mut self, ui: &KeymapUi) {}
    fn reset_clicked(&mut self, ui: &KeymapUi) {}
    fn close_clicked(&mut self, ui: &KeymapUi) {}
    fn shown(&mut self, ui: &KeymapUi) {}
    fn keys_pressed(&mut self, ui: &KeymapUi, e: &phai_ui::events::KeyEventArgs) {}
}

struct Host<E> {
    ui: KeymapUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: KeymapEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &KeymapUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: KeymapEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &KeymapUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl KeymapUi {
    /// Runs the window until it closes.
    pub fn run<E: KeymapEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: KeymapEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: KeymapEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: KeymapEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: KeymapEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("Keyboard Shortcuts"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Keyboard Shortcuts"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: KeymapEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &KeymapUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<KeymapUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: KeymapEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &KeymapUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<KeymapUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Keyboard Shortcuts"));
        form::set_placeholder(self.find.hwnd(), t("Search commands"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.press_label.hwnd()), t("Press the keys:"));
        form::set_placeholder(self.keys.hwnd(), t("(press keys)"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.assign.hwnd()), t("Assign"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.remove.hwnd()), t("Remove"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.reset.hwnd()), t("Reset All"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.close.hwnd()), t("Close"));
    }

    fn make<E: KeymapEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: KeymapEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("Keymap", t("Keyboard Shortcuts"), (704, 481), main);
        form::stack_when_narrow(area);
        let find = form::control(area, "edit", "find", "", "", Place { x: 12, y: 12, w: 680, h: 26, anchor: "left top right", dock: "none", within: (704, 481), phone: "read" });
        form::set_placeholder(find, t("Search commands"));
        let commands = form::control(area, "list", "commands", "", "", Place { x: 12, y: 46, w: 680, h: 311, anchor: "all", dock: "none", within: (704, 481), phone: "read" });
        form::set_columns(commands, &[(t("Command"), 260), (t("Where"), 220), (t("Shortcut"), 150)]);
        let press_label = form::control(area, "label", "press_label", "", t("Press the keys:"), Place { x: 12, y: 372, w: 120, h: 26, anchor: "left bottom", dock: "none", within: (704, 481), phone: "read" });
        let keys = form::control(area, "edit", "keys", "", "", Place { x: 136, y: 369, w: 220, h: 26, anchor: "left bottom", dock: "none", within: (704, 481), phone: "read" });
        form::set_placeholder(keys, t("(press keys)"));
        phai_ui::ctl::TextBox(keys).set_read_only(true);
        let assign = form::control(area, "button", "assign", "primary", t("Assign"), Place { x: 364, y: 369, w: 90, h: 26, anchor: "left bottom", dock: "none", within: (704, 481), phone: "read" });
        let remove = form::control(area, "button", "remove", "", t("Remove"), Place { x: 460, y: 369, w: 90, h: 26, anchor: "left bottom", dock: "none", within: (704, 481), phone: "read" });
        let said = form::control(area, "label", "said", "muted", "", Place { x: 12, y: 403, w: 680, h: 26, anchor: "left right bottom", dock: "none", within: (704, 481), phone: "read" });
        let reset = form::control(area, "button", "reset", "", t("Reset All"), Place { x: 12, y: 443, w: 110, h: 26, anchor: "left bottom", dock: "none", within: (704, 481), phone: "read" });
        let close = form::control(area, "button", "close", "", t("Close"), Place { x: 602, y: 443, w: 90, h: 26, anchor: "right bottom", dock: "none", within: (704, 481), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = KeymapUi {
            hwnd,
            area,
            find: phai_ui::ctl::TextBox(find),
            commands: phai_ui::ctl::ListView(commands),
            press_label: phai_ui::ctl::Label(press_label),
            keys: phai_ui::ctl::TextBox(keys),
            assign: phai_ui::ctl::Button(assign),
            remove: phai_ui::ctl::Button(remove),
            said: phai_ui::ctl::Label(said),
            reset: phai_ui::ctl::Button(reset),
            close: phai_ui::ctl::Button(close),
        };
        form::on(ui.find.hwnd(), "input", call(&me, |e: &mut E, ui: &KeymapUi| e.find_changed(ui)));
        form::on(ui.commands.hwnd(), "click", call(&me, |e: &mut E, ui: &KeymapUi| e.command_chosen(ui)));
        form::on_key(ui.keys.hwnd(), "keydown", call_with(&me, |e: &mut E, ui: &KeymapUi, a: &phai_ui::events::KeyEventArgs| e.keys_pressed(ui, a)));
        form::on(ui.assign.hwnd(), "click", call(&me, |e: &mut E, ui: &KeymapUi| e.assign_clicked(ui)));
        form::on(ui.remove.hwnd(), "click", call(&me, |e: &mut E, ui: &KeymapUi| e.remove_clicked(ui)));
        form::on(ui.reset.hwnd(), "click", call(&me, |e: &mut E, ui: &KeymapUi| e.reset_clicked(ui)));
        form::on(ui.close.hwnd(), "click", call(&me, |e: &mut E, ui: &KeymapUi| e.close_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_default_buttons(hwnd, Some(host.borrow().ui.assign.hwnd()), Some(host.borrow().ui.close.hwnd()));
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
        let mut shown = call(&me, |e: &mut E, ui: &KeymapUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
