// Made by Phai Studio from php_convert.phf for Linux - do not change this file; change the form.
// The same PhpConvertUi and PhpConvertEvents as php_convert_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Convert a PHP Site to ภาษาไผ\u{e48}",
    "PHP site folder:",
    "The folder of the site, as it is on the web server",
    "Browse...",
    "Platform:",
    "Find it from the site",
    "Pure PHP",
    "Yii 2 framework",
    "Read vendor/ too",
    "Write the new site to:",
    "Empty: only read the site and tell what it has",
    "Move its database into phai-sql too",
    "Database:",
    "mysql://user@host:3306/database, or a .sql dump",
    "A dump...",
    "Password:",
    "Given to the converter only while it runs; never written down",
    "phai-sql file:",
    "Save as...",
    "Convert",
    "Open the report",
    "CONVERT.md: every place to look at, with its code",
    "Stop",
    "Close",
    "Which folder?",
    "A dump of the database",
    "SQL dumps|*.sql|All files|*.*",
    "The phai-sql file to write",
    "phai-sql files|*.phdb",
];

/// The window and every control in it, by the ids the form gives them.
pub struct PhpConvertUi {
    pub hwnd: HWND,
    area: HWND,
    pub src_label: phai_ui::ctl::Label,
    pub src: phai_ui::ctl::TextBox,
    pub browse_src: phai_ui::ctl::Button,
    pub platform_label: phai_ui::ctl::Label,
    pub platform: phai_ui::ctl::ComboBox,
    pub vendor: phai_ui::ctl::CheckBox,
    pub out_label: phai_ui::ctl::Label,
    pub out: phai_ui::ctl::TextBox,
    pub browse_out: phai_ui::ctl::Button,
    pub with_db: phai_ui::ctl::CheckBox,
    pub db_src_label: phai_ui::ctl::Label,
    pub db_src: phai_ui::ctl::TextBox,
    pub browse_dump: phai_ui::ctl::Button,
    pub db_pass_label: phai_ui::ctl::Label,
    pub db_pass: phai_ui::ctl::TextBox,
    pub db_file_label: phai_ui::ctl::Label,
    pub db_file: phai_ui::ctl::TextBox,
    pub browse_db: phai_ui::ctl::Button,
    pub log: phai_ui::ctl::TextBox,
    pub convert: phai_ui::ctl::Button,
    pub report: phai_ui::ctl::Button,
    pub stop: phai_ui::ctl::Button,
    pub close: phai_ui::ctl::Button,
    pub pump: phai_ui::ctl::Timer,
    pub folder_dialog: phai_ui::ctl::FolderBrowserDialog,
    pub dump_dialog: phai_ui::ctl::OpenFileDialog,
    pub db_dialog: phai_ui::ctl::SaveFileDialog,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait PhpConvertEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &PhpConvertUi) {}
    fn src_changed(&mut self, ui: &PhpConvertUi) {}
    fn browse_src_clicked(&mut self, ui: &PhpConvertUi) {}
    fn browse_out_clicked(&mut self, ui: &PhpConvertUi) {}
    fn with_db_clicked(&mut self, ui: &PhpConvertUi) {}
    fn browse_dump_clicked(&mut self, ui: &PhpConvertUi) {}
    fn browse_db_clicked(&mut self, ui: &PhpConvertUi) {}
    fn convert_clicked(&mut self, ui: &PhpConvertUi) {}
    fn report_clicked(&mut self, ui: &PhpConvertUi) {}
    fn stop_clicked(&mut self, ui: &PhpConvertUi) {}
    fn pump_ticked(&mut self, ui: &PhpConvertUi) {}
    fn closed(&mut self, ui: &PhpConvertUi) {}
}

struct Host<E> {
    ui: PhpConvertUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: PhpConvertEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &PhpConvertUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: PhpConvertEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &PhpConvertUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl PhpConvertUi {
    /// Runs the window until it closes.
    pub fn run<E: PhpConvertEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: PhpConvertEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: PhpConvertEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: PhpConvertEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: PhpConvertEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("Convert a PHP Site to ภาษาไผ\u{e48}"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Convert a PHP Site to ภาษาไผ\u{e48}"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: PhpConvertEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &PhpConvertUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<PhpConvertUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: PhpConvertEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &PhpConvertUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<PhpConvertUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Convert a PHP Site to ภาษาไผ\u{e48}"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.src_label.hwnd()), t("PHP site folder:"));
        form::set_placeholder(self.src.hwnd(), t("The folder of the site, as it is on the web server"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.browse_src.hwnd()), t("Browse..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.platform_label.hwnd()), t("Platform:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.vendor.hwnd()), t("Read vendor/ too"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.out_label.hwnd()), t("Write the new site to:"));
        form::set_placeholder(self.out.hwnd(), t("Empty: only read the site and tell what it has"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.browse_out.hwnd()), t("Browse..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.with_db.hwnd()), t("Move its database into phai-sql too"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.db_src_label.hwnd()), t("Database:"));
        form::set_placeholder(self.db_src.hwnd(), t("mysql://user@host:3306/database, or a .sql dump"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.browse_dump.hwnd()), t("A dump..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.db_pass_label.hwnd()), t("Password:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.db_file_label.hwnd()), t("phai-sql file:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.browse_db.hwnd()), t("Save as..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.convert.hwnd()), t("Convert"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.report.hwnd()), t("Open the report"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.stop.hwnd()), t("Stop"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.close.hwnd()), t("Close"));
    }

    fn make<E: PhpConvertEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: PhpConvertEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("PhpConvert", t("Convert a PHP Site to ภาษาไผ\u{e48}"), (660, 560), main);
        form::stack_when_narrow(area);
        let src_label = form::control(area, "label", "src_label", "", t("PHP site folder:"), Place { x: 16, y: 19, w: 140, h: 20, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        let src = form::control(area, "edit", "src", "", "", Place { x: 160, y: 16, w: 384, h: 24, anchor: "left top right", dock: "none", within: (660, 560), phone: "read" });
        form::set_placeholder(src, t("The folder of the site, as it is on the web server"));
        let browse_src = form::control(area, "button", "browse_src", "", t("Browse..."), Place { x: 552, y: 15, w: 92, h: 26, anchor: "top right", dock: "none", within: (660, 560), phone: "read" });
        let platform_label = form::control(area, "label", "platform_label", "", t("Platform:"), Place { x: 16, y: 51, w: 140, h: 20, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        let platform = form::control(area, "combo", "platform", "", "", Place { x: 160, y: 48, w: 220, h: 24, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        form::set_items(platform, &[t("Find it from the site"), t("Pure PHP"), t("Yii 2 framework")]);
        let vendor = form::control(area, "checkbox", "vendor", "", t("Read vendor/ too"), Place { x: 396, y: 48, w: 248, h: 24, anchor: "left top right", dock: "none", within: (660, 560), phone: "read" });
        let out_label = form::control(area, "label", "out_label", "", t("Write the new site to:"), Place { x: 16, y: 83, w: 140, h: 20, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        let out = form::control(area, "edit", "out", "", "", Place { x: 160, y: 80, w: 384, h: 24, anchor: "left top right", dock: "none", within: (660, 560), phone: "read" });
        form::set_placeholder(out, t("Empty: only read the site and tell what it has"));
        let browse_out = form::control(area, "button", "browse_out", "", t("Browse..."), Place { x: 552, y: 79, w: 92, h: 26, anchor: "top right", dock: "none", within: (660, 560), phone: "read" });
        let with_db = form::control(area, "checkbox", "with_db", "", t("Move its database into phai-sql too"), Place { x: 16, y: 116, w: 528, h: 24, anchor: "left top right", dock: "none", within: (660, 560), phone: "read" });
        let db_src_label = form::control(area, "label", "db_src_label", "", t("Database:"), Place { x: 16, y: 151, w: 140, h: 20, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        let db_src = form::control(area, "edit", "db_src", "", "", Place { x: 160, y: 148, w: 384, h: 24, anchor: "left top right", dock: "none", within: (660, 560), phone: "read" });
        form::set_placeholder(db_src, t("mysql://user@host:3306/database, or a .sql dump"));
        let browse_dump = form::control(area, "button", "browse_dump", "", t("A dump..."), Place { x: 552, y: 147, w: 92, h: 26, anchor: "top right", dock: "none", within: (660, 560), phone: "read" });
        let db_pass_label = form::control(area, "label", "db_pass_label", "", t("Password:"), Place { x: 16, y: 183, w: 140, h: 20, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        let db_pass = form::control(area, "edit", "db_pass", "", "", Place { x: 160, y: 180, w: 220, h: 24, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        form::set_password(db_pass);
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(db_pass), t("Given to the converter only while it runs; never written down"));
        let db_file_label = form::control(area, "label", "db_file_label", "", t("phai-sql file:"), Place { x: 16, y: 215, w: 140, h: 20, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        let db_file = form::control(area, "edit", "db_file", "", "", Place { x: 160, y: 212, w: 384, h: 24, anchor: "left top right", dock: "none", within: (660, 560), phone: "read" });
        let browse_db = form::control(area, "button", "browse_db", "", t("Save as..."), Place { x: 552, y: 211, w: 92, h: 26, anchor: "top right", dock: "none", within: (660, 560), phone: "read" });
        let log = form::control(area, "textarea", "log", "readonly", "", Place { x: 16, y: 250, w: 628, h: 250, anchor: "all", dock: "none", within: (660, 560), phone: "read" });
        phai_ui::ctl::TextBox(log).set_read_only(true);
        let convert = form::control(area, "button", "convert", "primary", t("Convert"), Place { x: 16, y: 514, w: 110, h: 30, anchor: "left bottom", dock: "none", within: (660, 560), phone: "read" });
        let report = form::control(area, "button", "report", "", t("Open the report"), Place { x: 134, y: 514, w: 150, h: 30, anchor: "left bottom", dock: "none", within: (660, 560), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(report), t("CONVERT.md: every place to look at, with its code"));
        phai_ui::ctl::Control::set_enabled(phai_ui::ctl::Label(report), false);
        let stop = form::control(area, "button", "stop", "", t("Stop"), Place { x: 292, y: 514, w: 90, h: 30, anchor: "left bottom", dock: "none", within: (660, 560), phone: "read" });
        phai_ui::ctl::Control::set_enabled(phai_ui::ctl::Label(stop), false);
        let close = form::control(area, "button", "close", "", t("Close"), Place { x: 534, y: 514, w: 110, h: 30, anchor: "right bottom", dock: "none", within: (660, 560), phone: "read" });
        let pump = form::control(area, "timer", "pump", "", "", Place { x: 0, y: 0, w: 0, h: 0, anchor: "", dock: "none", within: (660, 560), phone: "read" });
        let folder_dialog = phai_ui::ctl::FolderBrowserDialog::new(hwnd, t("Which folder?"), "");
        let dump_dialog = phai_ui::ctl::OpenFileDialog::new(hwnd, t("A dump of the database"), t("SQL dumps|*.sql|All files|*.*"), "", "", false);
        let db_dialog = phai_ui::ctl::SaveFileDialog::new(hwnd, t("The phai-sql file to write"), t("phai-sql files|*.phdb"), "", "phdb");
        let me: Me<E> = Rc::new(OnceCell::new());
        let pump = form::timer(150, true, call(&me, |e: &mut E, ui: &PhpConvertUi| e.pump_ticked(ui)));
        let ui = PhpConvertUi {
            hwnd,
            area,
            src_label: phai_ui::ctl::Label(src_label),
            src: phai_ui::ctl::TextBox(src),
            browse_src: phai_ui::ctl::Button(browse_src),
            platform_label: phai_ui::ctl::Label(platform_label),
            platform: phai_ui::ctl::ComboBox(platform),
            vendor: phai_ui::ctl::CheckBox(vendor),
            out_label: phai_ui::ctl::Label(out_label),
            out: phai_ui::ctl::TextBox(out),
            browse_out: phai_ui::ctl::Button(browse_out),
            with_db: phai_ui::ctl::CheckBox(with_db),
            db_src_label: phai_ui::ctl::Label(db_src_label),
            db_src: phai_ui::ctl::TextBox(db_src),
            browse_dump: phai_ui::ctl::Button(browse_dump),
            db_pass_label: phai_ui::ctl::Label(db_pass_label),
            db_pass: phai_ui::ctl::TextBox(db_pass),
            db_file_label: phai_ui::ctl::Label(db_file_label),
            db_file: phai_ui::ctl::TextBox(db_file),
            browse_db: phai_ui::ctl::Button(browse_db),
            log: phai_ui::ctl::TextBox(log),
            convert: phai_ui::ctl::Button(convert),
            report: phai_ui::ctl::Button(report),
            stop: phai_ui::ctl::Button(stop),
            close: phai_ui::ctl::Button(close),
            pump,
            folder_dialog,
            dump_dialog,
            db_dialog,
        };
        form::on(ui.src.hwnd(), "input", call(&me, |e: &mut E, ui: &PhpConvertUi| e.src_changed(ui)));
        form::on(ui.browse_src.hwnd(), "click", call(&me, |e: &mut E, ui: &PhpConvertUi| e.browse_src_clicked(ui)));
        form::on(ui.browse_out.hwnd(), "click", call(&me, |e: &mut E, ui: &PhpConvertUi| e.browse_out_clicked(ui)));
        form::on(ui.with_db.hwnd(), "click", call(&me, |e: &mut E, ui: &PhpConvertUi| e.with_db_clicked(ui)));
        form::on(ui.browse_dump.hwnd(), "click", call(&me, |e: &mut E, ui: &PhpConvertUi| e.browse_dump_clicked(ui)));
        form::on(ui.browse_db.hwnd(), "click", call(&me, |e: &mut E, ui: &PhpConvertUi| e.browse_db_clicked(ui)));
        form::on(ui.convert.hwnd(), "click", call(&me, |e: &mut E, ui: &PhpConvertUi| e.convert_clicked(ui)));
        form::on(ui.report.hwnd(), "click", call(&me, |e: &mut E, ui: &PhpConvertUi| e.report_clicked(ui)));
        form::on(ui.stop.hwnd(), "click", call(&me, |e: &mut E, ui: &PhpConvertUi| e.stop_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_dialog_result(host.borrow().ui.close.hwnd(), form::DialogResult::Cancel);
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
