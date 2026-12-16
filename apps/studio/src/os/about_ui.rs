// Made by Phai Studio from about.phf for Linux - do not change this file; change the form.
// The same AboutUi and AboutEvents as about_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "About Phai Studio",
    "สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio",
    "Version",
    "License terms",
    "Source code",
    "Report a problem",
    "A free RAD studio for Windows programs in Rust: draw the forms, style them with CSS, write what happens in Rust.",
    "Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)",
    "Works with:",
    "Tool",
    "Copy info",
    "Every version here, for a problem report",
    "Check for updates",
    "Free to use for any work, programs you sell included. Phai Studio itself is under the PolyForm Perimeter License 1.0.1: it may not be made into a product that competes with it. The libraries that go into your programs are MIT. The Phai Studio name and bamboo logo are Monrak Net's.",
    "OK",
];

/// The window and every control in it, by the ids the form gives them.
pub struct AboutUi {
    pub hwnd: HWND,
    area: HWND,
    pub icon: phai_ui::ctl::PictureBox,
    pub name: phai_ui::ctl::Label,
    pub version: phai_ui::ctl::Label,
    pub site: phai_ui::ctl::LinkLabel,
    pub license: phai_ui::ctl::LinkLabel,
    pub source: phai_ui::ctl::LinkLabel,
    pub issues: phai_ui::ctl::LinkLabel,
    pub what: phai_ui::ctl::Label,
    pub who: phai_ui::ctl::Label,
    pub works: phai_ui::ctl::Label,
    pub tools: phai_ui::ctl::ListView,
    pub copy: phai_ui::ctl::Button,
    pub updates: phai_ui::ctl::Button,
    pub license_words: phai_ui::ctl::Label,
    pub ok: phai_ui::ctl::Button,
    pub pump: phai_ui::ctl::Timer,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait AboutEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &AboutUi) {}
    fn site_clicked(&mut self, ui: &AboutUi) {}
    fn license_clicked(&mut self, ui: &AboutUi) {}
    fn source_clicked(&mut self, ui: &AboutUi) {}
    fn issues_clicked(&mut self, ui: &AboutUi) {}
    fn copy_clicked(&mut self, ui: &AboutUi) {}
    fn updates_clicked(&mut self, ui: &AboutUi) {}
    fn pump_ticked(&mut self, ui: &AboutUi) {}
    fn closed(&mut self, ui: &AboutUi) {}
}

struct Host<E> {
    ui: AboutUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: AboutEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &AboutUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: AboutEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &AboutUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl AboutUi {
    /// Runs the window until it closes.
    pub fn run<E: AboutEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: AboutEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: AboutEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: AboutEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: AboutEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("About Phai Studio"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("About Phai Studio"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: AboutEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &AboutUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<AboutUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: AboutEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &AboutUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<AboutUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("About Phai Studio"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.name.hwnd()), t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.version.hwnd()), t("Version"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.license.hwnd()), t("License terms"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.source.hwnd()), t("Source code"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.issues.hwnd()), t("Report a problem"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.what.hwnd()), t("A free RAD studio for Windows programs in Rust: draw the forms, style them with CSS, write what happens in Rust."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.who.hwnd()), t("Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.works.hwnd()), t("Works with:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.copy.hwnd()), t("Copy info"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.updates.hwnd()), t("Check for updates"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.license_words.hwnd()), t("Free to use for any work, programs you sell included. Phai Studio itself is under the PolyForm Perimeter License 1.0.1: it may not be made into a product that competes with it. The libraries that go into your programs are MIT. The Phai Studio name and bamboo logo are Monrak Net's."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.ok.hwnd()), t("OK"));
    }

    fn make<E: AboutEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: AboutEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("About", t("About Phai Studio"), (640, 562), main);
        form::stack_when_narrow(area);
        let icon = form::control(area, "picture", "icon", "", "", Place { x: 20, y: 20, w: 48, h: 48, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let name = form::control(area, "label", "name", "", t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"), Place { x: 84, y: 16, w: 320, h: 36, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        form::set_font(name, 16, false);
        let version = form::control(area, "label", "version", "", t("Version"), Place { x: 84, y: 52, w: 300, h: 22, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let site = form::control(area, "link", "site", "", "", Place { x: 430, y: 18, w: 190, h: 22, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let license = form::control(area, "link", "license", "", t("License terms"), Place { x: 430, y: 40, w: 190, h: 22, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let source = form::control(area, "link", "source", "", t("Source code"), Place { x: 430, y: 62, w: 190, h: 22, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let issues = form::control(area, "link", "issues", "", t("Report a problem"), Place { x: 430, y: 84, w: 190, h: 22, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let what = form::control(area, "label", "what", "", t("A free RAD studio for Windows programs in Rust: draw the forms, style them with CSS, write what happens in Rust."), Place { x: 20, y: 104, w: 600, h: 44, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let who = form::control(area, "label", "who", "", t("Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)"), Place { x: 20, y: 156, w: 600, h: 22, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let works = form::control(area, "label", "works", "", t("Works with:"), Place { x: 20, y: 186, w: 300, h: 22, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        form::set_font(works, 0, true);
        let tools = form::control(area, "list", "tools", "", "", Place { x: 20, y: 210, w: 600, h: 172, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        form::set_columns(tools, &[(t("Tool"), 180), (t("Version"), 414)]);
        let copy = form::control(area, "button", "copy", "", t("Copy info"), Place { x: 20, y: 392, w: 160, h: 30, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(copy), t("Every version here, for a problem report"));
        let updates = form::control(area, "button", "updates", "", t("Check for updates"), Place { x: 190, y: 392, w: 160, h: 30, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let license_words = form::control(area, "label", "license_words", "muted", t("Free to use for any work, programs you sell included. Phai Studio itself is under the PolyForm Perimeter License 1.0.1: it may not be made into a product that competes with it. The libraries that go into your programs are MIT. The Phai Studio name and bamboo logo are Monrak Net's."), Place { x: 20, y: 436, w: 600, h: 66, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let ok = form::control(area, "button", "ok", "primary", t("OK"), Place { x: 520, y: 512, w: 100, h: 30, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let pump = form::control(area, "timer", "pump", "", "", Place { x: 0, y: 0, w: 0, h: 0, anchor: "", dock: "none", within: (640, 562), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let pump = form::timer(100, true, call(&me, |e: &mut E, ui: &AboutUi| e.pump_ticked(ui)));
        let ui = AboutUi {
            hwnd,
            area,
            icon: phai_ui::ctl::PictureBox(icon),
            name: phai_ui::ctl::Label(name),
            version: phai_ui::ctl::Label(version),
            site: phai_ui::ctl::LinkLabel(site),
            license: phai_ui::ctl::LinkLabel(license),
            source: phai_ui::ctl::LinkLabel(source),
            issues: phai_ui::ctl::LinkLabel(issues),
            what: phai_ui::ctl::Label(what),
            who: phai_ui::ctl::Label(who),
            works: phai_ui::ctl::Label(works),
            tools: phai_ui::ctl::ListView(tools),
            copy: phai_ui::ctl::Button(copy),
            updates: phai_ui::ctl::Button(updates),
            license_words: phai_ui::ctl::Label(license_words),
            ok: phai_ui::ctl::Button(ok),
            pump,
        };
        form::on_link(ui.site.hwnd(), call(&me, |e: &mut E, ui: &AboutUi| e.site_clicked(ui)));
        form::on_link(ui.license.hwnd(), call(&me, |e: &mut E, ui: &AboutUi| e.license_clicked(ui)));
        form::on_link(ui.source.hwnd(), call(&me, |e: &mut E, ui: &AboutUi| e.source_clicked(ui)));
        form::on_link(ui.issues.hwnd(), call(&me, |e: &mut E, ui: &AboutUi| e.issues_clicked(ui)));
        form::on(ui.copy.hwnd(), "click", call(&me, |e: &mut E, ui: &AboutUi| e.copy_clicked(ui)));
        form::on(ui.updates.hwnd(), "click", call(&me, |e: &mut E, ui: &AboutUi| e.updates_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_dialog_result(host.borrow().ui.ok.hwnd(), form::DialogResult::Ok);
        form::set_default_buttons(hwnd, Some(host.borrow().ui.ok.hwnd()), Some(host.borrow().ui.ok.hwnd()));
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
