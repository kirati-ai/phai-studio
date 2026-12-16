// Made by Phai Studio from add_connection.phf for Linux - do not change this file; change the form.
// The same AddConnectionUi and AddConnectionEvents as add_connection_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Add Connection",
    "Which database?",
    "My",
    "MySQL / MariaDB",
    "A database server - port 3306",
    "Pg",
    "PostgreSQL",
    "A database server - port 5432",
    "Lite",
    "SQLite",
    "A file on this computer, no server",
    "Server",
    "Port",
    "User",
    "Password",
    "Database",
    "Empty: none to start in",
    "Encrypt the connection (TLS)",
    "Trust the server's own certificate",
    "File",
    "A .db file - a new name makes a new database",
    "Browse...",
    "SQLite keeps the whole database in this one file. Nothing to install, no password.",
    "Test connection",
    "Connect once, to see that it answers",
    "OK",
    "Cancel",
];

/// The window and every control in it, by the ids the form gives them.
pub struct AddConnectionUi {
    pub hwnd: HWND,
    area: HWND,
    pub pick: phai_ui::ctl::Label,
    pub card_mysql: phai_ui::ctl::Panel,
    pub badge_mysql: phai_ui::ctl::Label,
    pub title_mysql: phai_ui::ctl::Label,
    pub words_mysql: phai_ui::ctl::Label,
    pub card_postgres: phai_ui::ctl::Panel,
    pub badge_postgres: phai_ui::ctl::Label,
    pub title_postgres: phai_ui::ctl::Label,
    pub words_postgres: phai_ui::ctl::Label,
    pub card_sqlite: phai_ui::ctl::Panel,
    pub badge_sqlite: phai_ui::ctl::Label,
    pub title_sqlite: phai_ui::ctl::Label,
    pub words_sqlite: phai_ui::ctl::Label,
    pub server_label: phai_ui::ctl::Label,
    pub port_label: phai_ui::ctl::Label,
    pub user_label: phai_ui::ctl::Label,
    pub password_label: phai_ui::ctl::Label,
    pub database_label: phai_ui::ctl::Label,
    pub host: phai_ui::ctl::TextBox,
    pub port: phai_ui::ctl::TextBox,
    pub user: phai_ui::ctl::TextBox,
    pub password: phai_ui::ctl::TextBox,
    pub database: phai_ui::ctl::TextBox,
    pub ssl: phai_ui::ctl::CheckBox,
    pub trust: phai_ui::ctl::CheckBox,
    pub file_label: phai_ui::ctl::Label,
    pub file: phai_ui::ctl::TextBox,
    pub browse: phai_ui::ctl::Button,
    pub file_note: phai_ui::ctl::Label,
    pub say: phai_ui::ctl::Label,
    pub test: phai_ui::ctl::Button,
    pub ok: phai_ui::ctl::Button,
    pub cancel: phai_ui::ctl::Button,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait AddConnectionEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &AddConnectionUi) {}
    fn browse_clicked(&mut self, ui: &AddConnectionUi) {}
    fn test_clicked(&mut self, ui: &AddConnectionUi) {}
    fn ok_clicked(&mut self, ui: &AddConnectionUi) {}
    fn cancel_clicked(&mut self, ui: &AddConnectionUi) {}
    fn shown(&mut self, ui: &AddConnectionUi) {}
    fn mysql_clicked(&mut self, ui: &AddConnectionUi) {}
    fn postgres_clicked(&mut self, ui: &AddConnectionUi) {}
    fn sqlite_clicked(&mut self, ui: &AddConnectionUi) {}
}

struct Host<E> {
    ui: AddConnectionUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: AddConnectionEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &AddConnectionUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: AddConnectionEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &AddConnectionUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

impl AddConnectionUi {
    /// Runs the window until it closes.
    pub fn run<E: AddConnectionEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: AddConnectionEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: AddConnectionEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: AddConnectionEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: AddConnectionEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("Add Connection"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Add Connection"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: AddConnectionEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &AddConnectionUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<AddConnectionUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: AddConnectionEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &AddConnectionUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<AddConnectionUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Add Connection"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.pick.hwnd()), t("Which database?"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.badge_mysql.hwnd()), t("My"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.title_mysql.hwnd()), t("MySQL / MariaDB"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.words_mysql.hwnd()), t("A database server - port 3306"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.badge_postgres.hwnd()), t("Pg"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.title_postgres.hwnd()), t("PostgreSQL"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.words_postgres.hwnd()), t("A database server - port 5432"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.badge_sqlite.hwnd()), t("Lite"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.title_sqlite.hwnd()), t("SQLite"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.words_sqlite.hwnd()), t("A file on this computer, no server"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.server_label.hwnd()), t("Server"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.port_label.hwnd()), t("Port"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.user_label.hwnd()), t("User"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.password_label.hwnd()), t("Password"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.database_label.hwnd()), t("Database"));
        form::set_placeholder(self.database.hwnd(), t("Empty: none to start in"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.ssl.hwnd()), t("Encrypt the connection (TLS)"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.trust.hwnd()), t("Trust the server's own certificate"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.file_label.hwnd()), t("File"));
        form::set_placeholder(self.file.hwnd(), t("A .db file - a new name makes a new database"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.browse.hwnd()), t("Browse..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.file_note.hwnd()), t("SQLite keeps the whole database in this one file. Nothing to install, no password."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.test.hwnd()), t("Test connection"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.ok.hwnd()), t("OK"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.cancel.hwnd()), t("Cancel"));
    }

    fn make<E: AddConnectionEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: AddConnectionEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("AddConnection", t("Add Connection"), (640, 468), main);
        form::stack_when_narrow(area);
        let pick = form::control(area, "label", "pick", "", t("Which database?"), Place { x: 16, y: 16, w: 608, h: 22, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_font(pick, 0, true);
        let card_mysql = form::control(area, "panel", "card_mysql", "card", "", Place { x: 16, y: 42, w: 194, h: 76, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let badge_mysql = form::control(area, "label", "badge_mysql", "", t("My"), Place { x: 26, y: 54, w: 40, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_font(badge_mysql, 0, true);
        let _ = phai_ui::win::set_own_style(badge_mysql, "background: #00758f; color: #ffffff");
        phai_ui::props::text_align(badge_mysql, "center");
        let title_mysql = form::control(area, "label", "title_mysql", "", t("MySQL / MariaDB"), Place { x: 76, y: 50, w: 128, h: 22, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_font(title_mysql, 0, true);
        let words_mysql = form::control(area, "label", "words_mysql", "muted wrap", t("A database server - port 3306"), Place { x: 76, y: 72, w: 128, h: 44, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let card_postgres = form::control(area, "panel", "card_postgres", "card", "", Place { x: 223, y: 42, w: 194, h: 76, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let badge_postgres = form::control(area, "label", "badge_postgres", "", t("Pg"), Place { x: 233, y: 54, w: 40, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_font(badge_postgres, 0, true);
        let _ = phai_ui::win::set_own_style(badge_postgres, "background: #336791; color: #ffffff");
        phai_ui::props::text_align(badge_postgres, "center");
        let title_postgres = form::control(area, "label", "title_postgres", "", t("PostgreSQL"), Place { x: 283, y: 50, w: 128, h: 22, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_font(title_postgres, 0, true);
        let words_postgres = form::control(area, "label", "words_postgres", "muted wrap", t("A database server - port 5432"), Place { x: 283, y: 72, w: 128, h: 44, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let card_sqlite = form::control(area, "panel", "card_sqlite", "card", "", Place { x: 430, y: 42, w: 194, h: 76, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let badge_sqlite = form::control(area, "label", "badge_sqlite", "", t("Lite"), Place { x: 440, y: 54, w: 40, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_font(badge_sqlite, 0, true);
        let _ = phai_ui::win::set_own_style(badge_sqlite, "background: #0f80cc; color: #ffffff");
        phai_ui::props::text_align(badge_sqlite, "center");
        let title_sqlite = form::control(area, "label", "title_sqlite", "", t("SQLite"), Place { x: 490, y: 50, w: 128, h: 22, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_font(title_sqlite, 0, true);
        let words_sqlite = form::control(area, "label", "words_sqlite", "muted wrap", t("A file on this computer, no server"), Place { x: 490, y: 72, w: 128, h: 44, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let server_label = form::control(area, "label", "server_label", "", t("Server"), Place { x: 16, y: 136, w: 150, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let port_label = form::control(area, "label", "port_label", "", t("Port"), Place { x: 16, y: 172, w: 150, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let user_label = form::control(area, "label", "user_label", "", t("User"), Place { x: 16, y: 208, w: 150, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let password_label = form::control(area, "label", "password_label", "", t("Password"), Place { x: 16, y: 244, w: 150, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let database_label = form::control(area, "label", "database_label", "", t("Database"), Place { x: 16, y: 280, w: 150, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let host = form::control(area, "edit", "host", "", "", Place { x: 176, y: 136, w: 448, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let port = form::control(area, "edit", "port", "", "", Place { x: 176, y: 172, w: 120, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let user = form::control(area, "edit", "user", "", "", Place { x: 176, y: 208, w: 448, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let password = form::control(area, "edit", "password", "", "", Place { x: 176, y: 244, w: 448, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_password(password);
        let database = form::control(area, "edit", "database", "", "", Place { x: 176, y: 280, w: 448, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_placeholder(database, t("Empty: none to start in"));
        let ssl = form::control(area, "checkbox", "ssl", "", t("Encrypt the connection (TLS)"), Place { x: 176, y: 316, w: 448, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let trust = form::control(area, "checkbox", "trust", "", t("Trust the server's own certificate"), Place { x: 176, y: 352, w: 448, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let file_label = form::control(area, "label", "file_label", "", t("File"), Place { x: 16, y: 136, w: 150, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        phai_ui::ctl::Control::set_visible(phai_ui::ctl::Label(file_label), false);
        let file = form::control(area, "edit", "file", "", "", Place { x: 176, y: 136, w: 338, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        form::set_placeholder(file, t("A .db file - a new name makes a new database"));
        phai_ui::ctl::Control::set_visible(phai_ui::ctl::Label(file), false);
        let browse = form::control(area, "button", "browse", "", t("Browse..."), Place { x: 524, y: 136, w: 100, h: 26, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        phai_ui::ctl::Control::set_visible(phai_ui::ctl::Label(browse), false);
        let file_note = form::control(area, "label", "file_note", "muted wrap", t("SQLite keeps the whole database in this one file. Nothing to install, no password."), Place { x: 176, y: 172, w: 448, h: 52, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        phai_ui::ctl::Control::set_visible(phai_ui::ctl::Label(file_note), false);
        let say = form::control(area, "label", "say", "", "", Place { x: 16, y: 390, w: 608, h: 24, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let test = form::control(area, "button", "test", "", t("Test connection"), Place { x: 16, y: 422, w: 150, h: 30, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label(test), t("Connect once, to see that it answers"));
        let ok = form::control(area, "button", "ok", "primary", t("OK"), Place { x: 424, y: 422, w: 96, h: 30, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let cancel = form::control(area, "button", "cancel", "", t("Cancel"), Place { x: 528, y: 422, w: 96, h: 30, anchor: "", dock: "none", within: (640, 468), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = AddConnectionUi {
            hwnd,
            area,
            pick: phai_ui::ctl::Label(pick),
            card_mysql: phai_ui::ctl::Panel(card_mysql),
            badge_mysql: phai_ui::ctl::Label(badge_mysql),
            title_mysql: phai_ui::ctl::Label(title_mysql),
            words_mysql: phai_ui::ctl::Label(words_mysql),
            card_postgres: phai_ui::ctl::Panel(card_postgres),
            badge_postgres: phai_ui::ctl::Label(badge_postgres),
            title_postgres: phai_ui::ctl::Label(title_postgres),
            words_postgres: phai_ui::ctl::Label(words_postgres),
            card_sqlite: phai_ui::ctl::Panel(card_sqlite),
            badge_sqlite: phai_ui::ctl::Label(badge_sqlite),
            title_sqlite: phai_ui::ctl::Label(title_sqlite),
            words_sqlite: phai_ui::ctl::Label(words_sqlite),
            server_label: phai_ui::ctl::Label(server_label),
            port_label: phai_ui::ctl::Label(port_label),
            user_label: phai_ui::ctl::Label(user_label),
            password_label: phai_ui::ctl::Label(password_label),
            database_label: phai_ui::ctl::Label(database_label),
            host: phai_ui::ctl::TextBox(host),
            port: phai_ui::ctl::TextBox(port),
            user: phai_ui::ctl::TextBox(user),
            password: phai_ui::ctl::TextBox(password),
            database: phai_ui::ctl::TextBox(database),
            ssl: phai_ui::ctl::CheckBox(ssl),
            trust: phai_ui::ctl::CheckBox(trust),
            file_label: phai_ui::ctl::Label(file_label),
            file: phai_ui::ctl::TextBox(file),
            browse: phai_ui::ctl::Button(browse),
            file_note: phai_ui::ctl::Label(file_note),
            say: phai_ui::ctl::Label(say),
            test: phai_ui::ctl::Button(test),
            ok: phai_ui::ctl::Button(ok),
            cancel: phai_ui::ctl::Button(cancel),
        };
        form::on(ui.card_mysql.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.mysql_clicked(ui)));
        form::on(ui.badge_mysql.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.mysql_clicked(ui)));
        form::on(ui.title_mysql.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.mysql_clicked(ui)));
        form::on(ui.words_mysql.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.mysql_clicked(ui)));
        form::on(ui.card_postgres.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.postgres_clicked(ui)));
        form::on(ui.badge_postgres.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.postgres_clicked(ui)));
        form::on(ui.title_postgres.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.postgres_clicked(ui)));
        form::on(ui.words_postgres.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.postgres_clicked(ui)));
        form::on(ui.card_sqlite.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.sqlite_clicked(ui)));
        form::on(ui.badge_sqlite.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.sqlite_clicked(ui)));
        form::on(ui.title_sqlite.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.sqlite_clicked(ui)));
        form::on(ui.words_sqlite.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.sqlite_clicked(ui)));
        form::on(ui.browse.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.browse_clicked(ui)));
        form::on(ui.test.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.test_clicked(ui)));
        form::on(ui.ok.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.ok_clicked(ui)));
        form::on(ui.cancel.hwnd(), "click", call(&me, |e: &mut E, ui: &AddConnectionUi| e.cancel_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_default_buttons(hwnd, Some(host.borrow().ui.ok.hwnd()), Some(host.borrow().ui.cancel.hwnd()));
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
        let mut shown = call(&me, |e: &mut E, ui: &AddConnectionUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
