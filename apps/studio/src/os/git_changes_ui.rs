// Made by Phai Studio from git_changes.phf for Linux - do not change this file; change the form.
// The same GitChangesUi and GitChangesEvents as git_changes_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Git Changes",
    "Status",
    "Staged",
    "File",
    "Message:",
    "Commit All",
    "Stage",
    "The files chosen go in the next commit",
    "Unstage",
    "The files chosen come out of the next commit",
    "Pull",
    "Push",
    "Refresh",
    "Close",
];

/// The window and every control in it, by the ids the form gives them.
pub struct GitChangesUi {
    pub hwnd: HWND,
    area: HWND,
    pub branch: phai_ui::ctl::Label,
    pub files: phai_ui::ctl::ListView,
    pub message_label: phai_ui::ctl::Label,
    pub message: phai_ui::ctl::TextBox,
    pub commit: phai_ui::ctl::Button,
    pub stage: phai_ui::ctl::Button,
    pub unstage: phai_ui::ctl::Button,
    pub pull: phai_ui::ctl::Button,
    pub push: phai_ui::ctl::Button,
    pub refresh: phai_ui::ctl::Button,
    pub close: phai_ui::ctl::Button,
    pub output: phai_ui::ctl::TextBox,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait GitChangesEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &GitChangesUi) {}
    fn commit_clicked(&mut self, ui: &GitChangesUi) {}
    fn stage_clicked(&mut self, ui: &GitChangesUi) {}
    fn unstage_clicked(&mut self, ui: &GitChangesUi) {}
    fn pull_clicked(&mut self, ui: &GitChangesUi) {}
    fn push_clicked(&mut self, ui: &GitChangesUi) {}
    fn refresh_clicked(&mut self, ui: &GitChangesUi) {}
    fn close_clicked(&mut self, ui: &GitChangesUi) {}
    fn closed(&mut self, ui: &GitChangesUi) {}
    fn file_opened(&mut self, ui: &GitChangesUi) {}
}

struct Host<E> {
    ui: GitChangesUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: GitChangesEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &GitChangesUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: GitChangesEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &GitChangesUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl GitChangesUi {
    /// Runs the window until it closes.
    pub fn run<E: GitChangesEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: GitChangesEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: GitChangesEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: GitChangesEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: GitChangesEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("Git Changes"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Git Changes"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: GitChangesEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &GitChangesUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<GitChangesUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: GitChangesEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &GitChangesUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<GitChangesUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Git Changes"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.message_label.hwnd()), t("Message:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.commit.hwnd()), t("Commit All"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.stage.hwnd()), t("Stage"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.unstage.hwnd()), t("Unstage"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.pull.hwnd()), t("Pull"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.push.hwnd()), t("Push"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.refresh.hwnd()), t("Refresh"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.close.hwnd()), t("Close"));
    }

    fn make<E: GitChangesEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: GitChangesEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("GitChanges", t("Git Changes"), (800, 620), main);
        form::stack_when_narrow(area);
        let branch = form::control(area, "label", "branch", "", "", Place { x: 12, y: 12, w: 776, h: 22, anchor: "left top right", dock: "none", within: (800, 620), phone: "read" });
        form::set_font(branch, 0, true);
        let files = form::control(area, "list", "files", "", "", Place { x: 12, y: 40, w: 776, h: 262, anchor: "all", dock: "none", within: (800, 620), phone: "read" });
        form::set_columns(files, &[(t("Status"), 96), (t("Staged"), 100), (t("File"), 540)]);
        let message_label = form::control(area, "label", "message_label", "", t("Message:"), Place { x: 12, y: 308, w: 776, h: 20, anchor: "left right bottom", dock: "none", within: (800, 620), phone: "read" });
        let message = form::control(area, "textarea", "message", "", "", Place { x: 12, y: 330, w: 776, h: 64, anchor: "left right bottom", dock: "none", within: (800, 620), phone: "read" });
        let commit = form::control(area, "button", "commit", "primary", t("Commit All"), Place { x: 12, y: 402, w: 168, h: 30, anchor: "left bottom", dock: "none", within: (800, 620), phone: "read" });
        let stage = form::control(area, "button", "stage", "", t("Stage"), Place { x: 186, y: 402, w: 96, h: 30, anchor: "left bottom", dock: "none", within: (800, 620), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(stage), t("The files chosen go in the next commit"));
        let unstage = form::control(area, "button", "unstage", "", t("Unstage"), Place { x: 288, y: 402, w: 96, h: 30, anchor: "left bottom", dock: "none", within: (800, 620), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(unstage), t("The files chosen come out of the next commit"));
        let pull = form::control(area, "button", "pull", "", t("Pull"), Place { x: 390, y: 402, w: 96, h: 30, anchor: "left bottom", dock: "none", within: (800, 620), phone: "read" });
        let push = form::control(area, "button", "push", "", t("Push"), Place { x: 492, y: 402, w: 96, h: 30, anchor: "left bottom", dock: "none", within: (800, 620), phone: "read" });
        let refresh = form::control(area, "button", "refresh", "", t("Refresh"), Place { x: 594, y: 402, w: 96, h: 30, anchor: "left bottom", dock: "none", within: (800, 620), phone: "read" });
        let close = form::control(area, "button", "close", "", t("Close"), Place { x: 700, y: 402, w: 88, h: 30, anchor: "right bottom", dock: "none", within: (800, 620), phone: "read" });
        let output = form::control(area, "textarea", "output", "readonly", "", Place { x: 12, y: 440, w: 776, h: 168, anchor: "left right bottom", dock: "none", within: (800, 620), phone: "read" });
        form::set_font(output, 8, false);
        phai_ui::props::word_wrap(output, false);
        phai_ui::ctl::TextBox(output).set_read_only(true);
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = GitChangesUi {
            hwnd,
            area,
            branch: phai_ui::ctl::Label(branch),
            files: phai_ui::ctl::ListView(files),
            message_label: phai_ui::ctl::Label(message_label),
            message: phai_ui::ctl::TextBox(message),
            commit: phai_ui::ctl::Button(commit),
            stage: phai_ui::ctl::Button(stage),
            unstage: phai_ui::ctl::Button(unstage),
            pull: phai_ui::ctl::Button(pull),
            push: phai_ui::ctl::Button(push),
            refresh: phai_ui::ctl::Button(refresh),
            close: phai_ui::ctl::Button(close),
            output: phai_ui::ctl::TextBox(output),
        };
        form::on(ui.files.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &GitChangesUi| e.file_opened(ui)));
        form::on(ui.commit.hwnd(), "click", call(&me, |e: &mut E, ui: &GitChangesUi| e.commit_clicked(ui)));
        form::on(ui.stage.hwnd(), "click", call(&me, |e: &mut E, ui: &GitChangesUi| e.stage_clicked(ui)));
        form::on(ui.unstage.hwnd(), "click", call(&me, |e: &mut E, ui: &GitChangesUi| e.unstage_clicked(ui)));
        form::on(ui.pull.hwnd(), "click", call(&me, |e: &mut E, ui: &GitChangesUi| e.pull_clicked(ui)));
        form::on(ui.push.hwnd(), "click", call(&me, |e: &mut E, ui: &GitChangesUi| e.push_clicked(ui)));
        form::on(ui.refresh.hwnd(), "click", call(&me, |e: &mut E, ui: &GitChangesUi| e.refresh_clicked(ui)));
        form::on(ui.close.hwnd(), "click", call(&me, |e: &mut E, ui: &GitChangesUi| e.close_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_default_buttons(hwnd, None, Some(host.borrow().ui.close.hwnd()));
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
