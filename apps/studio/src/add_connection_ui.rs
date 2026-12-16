// Made by Phai Studio from add_connection.phf - do not change this file; change the form.
// Everything here is written again on every save.

#![allow(dead_code, unused_imports, unused_variables, clippy::all)]

use phai_ui::controls;
use phai_ui::layout::{scale, unscale, Anchor, Dock, Item, Layout, Rect};
use phai_ui::text::t;
use phai_ui::theme;
use phai_ui::win::{self, wide};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{self, HFONT};
use windows::Win32::UI::WindowsAndMessaging as wm;

/// Every English sentence this window shows - for the project's Thai table and its test.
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

const ID_BROWSE_CLICKED: i32 = 1000;
const ID_TEST_CLICKED: i32 = 1001;
const ID_OK_CLICKED: i32 = 1002;
const ID_CANCEL_CLICKED: i32 = 1003;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_PICK: i32 = 2000;
const CONTROL_CARD_MYSQL: i32 = 2001;
const CONTROL_BADGE_MYSQL: i32 = 2002;
const CONTROL_TITLE_MYSQL: i32 = 2003;
const CONTROL_WORDS_MYSQL: i32 = 2004;
const CONTROL_CARD_POSTGRES: i32 = 2005;
const CONTROL_BADGE_POSTGRES: i32 = 2006;
const CONTROL_TITLE_POSTGRES: i32 = 2007;
const CONTROL_WORDS_POSTGRES: i32 = 2008;
const CONTROL_CARD_SQLITE: i32 = 2009;
const CONTROL_BADGE_SQLITE: i32 = 2010;
const CONTROL_TITLE_SQLITE: i32 = 2011;
const CONTROL_WORDS_SQLITE: i32 = 2012;
const CONTROL_SERVER_LABEL: i32 = 2013;
const CONTROL_PORT_LABEL: i32 = 2014;
const CONTROL_USER_LABEL: i32 = 2015;
const CONTROL_PASSWORD_LABEL: i32 = 2016;
const CONTROL_DATABASE_LABEL: i32 = 2017;
const CONTROL_HOST: i32 = 2018;
const CONTROL_PORT: i32 = 2019;
const CONTROL_USER: i32 = 2020;
const CONTROL_PASSWORD: i32 = 2021;
const CONTROL_DATABASE: i32 = 2022;
const CONTROL_SSL: i32 = 2023;
const CONTROL_TRUST: i32 = 2024;
const CONTROL_FILE_LABEL: i32 = 2025;
const CONTROL_FILE: i32 = 2026;
const CONTROL_BROWSE: i32 = 2027;
const CONTROL_FILE_NOTE: i32 = 2028;
const CONTROL_SAY: i32 = 2029;
const CONTROL_TEST: i32 = 2030;
const CONTROL_OK: i32 = 2031;
const CONTROL_CANCEL: i32 = 2032;

/// The window and every control in it, by the ids the form gives them.
pub struct AddConnectionUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The Label `pick` on this window: `ui.pick.` lists what it can do.
    /// ไทย: Label ชื่อ pick บนหน้าต่างนี้ - พิมพ์ ui.pick. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub pick: phai_ui::ctl::Label,
    /// The Panel `card_mysql` on this window: `ui.card_mysql.` lists what it can do.
    /// ไทย: Panel ชื่อ card_mysql บนหน้าต่างนี้ - พิมพ์ ui.card_mysql. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub card_mysql: phai_ui::ctl::Panel,
    /// The Label `badge_mysql` on this window: `ui.badge_mysql.` lists what it can do.
    /// ไทย: Label ชื่อ badge_mysql บนหน้าต่างนี้ - พิมพ์ ui.badge_mysql. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub badge_mysql: phai_ui::ctl::Label,
    /// The Label `title_mysql` on this window: `ui.title_mysql.` lists what it can do.
    /// ไทย: Label ชื่อ title_mysql บนหน้าต่างนี้ - พิมพ์ ui.title_mysql. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub title_mysql: phai_ui::ctl::Label,
    /// The Label `words_mysql` on this window: `ui.words_mysql.` lists what it can do.
    /// ไทย: Label ชื่อ words_mysql บนหน้าต่างนี้ - พิมพ์ ui.words_mysql. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub words_mysql: phai_ui::ctl::Label,
    /// The Panel `card_postgres` on this window: `ui.card_postgres.` lists what it can do.
    /// ไทย: Panel ชื่อ card_postgres บนหน้าต่างนี้ - พิมพ์ ui.card_postgres. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub card_postgres: phai_ui::ctl::Panel,
    /// The Label `badge_postgres` on this window: `ui.badge_postgres.` lists what it can do.
    /// ไทย: Label ชื่อ badge_postgres บนหน้าต่างนี้ - พิมพ์ ui.badge_postgres. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub badge_postgres: phai_ui::ctl::Label,
    /// The Label `title_postgres` on this window: `ui.title_postgres.` lists what it can do.
    /// ไทย: Label ชื่อ title_postgres บนหน้าต่างนี้ - พิมพ์ ui.title_postgres. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub title_postgres: phai_ui::ctl::Label,
    /// The Label `words_postgres` on this window: `ui.words_postgres.` lists what it can do.
    /// ไทย: Label ชื่อ words_postgres บนหน้าต่างนี้ - พิมพ์ ui.words_postgres. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub words_postgres: phai_ui::ctl::Label,
    /// The Panel `card_sqlite` on this window: `ui.card_sqlite.` lists what it can do.
    /// ไทย: Panel ชื่อ card_sqlite บนหน้าต่างนี้ - พิมพ์ ui.card_sqlite. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub card_sqlite: phai_ui::ctl::Panel,
    /// The Label `badge_sqlite` on this window: `ui.badge_sqlite.` lists what it can do.
    /// ไทย: Label ชื่อ badge_sqlite บนหน้าต่างนี้ - พิมพ์ ui.badge_sqlite. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub badge_sqlite: phai_ui::ctl::Label,
    /// The Label `title_sqlite` on this window: `ui.title_sqlite.` lists what it can do.
    /// ไทย: Label ชื่อ title_sqlite บนหน้าต่างนี้ - พิมพ์ ui.title_sqlite. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub title_sqlite: phai_ui::ctl::Label,
    /// The Label `words_sqlite` on this window: `ui.words_sqlite.` lists what it can do.
    /// ไทย: Label ชื่อ words_sqlite บนหน้าต่างนี้ - พิมพ์ ui.words_sqlite. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub words_sqlite: phai_ui::ctl::Label,
    /// The Label `server_label` on this window: `ui.server_label.` lists what it can do.
    /// ไทย: Label ชื่อ server_label บนหน้าต่างนี้ - พิมพ์ ui.server_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub server_label: phai_ui::ctl::Label,
    /// The Label `port_label` on this window: `ui.port_label.` lists what it can do.
    /// ไทย: Label ชื่อ port_label บนหน้าต่างนี้ - พิมพ์ ui.port_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub port_label: phai_ui::ctl::Label,
    /// The Label `user_label` on this window: `ui.user_label.` lists what it can do.
    /// ไทย: Label ชื่อ user_label บนหน้าต่างนี้ - พิมพ์ ui.user_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub user_label: phai_ui::ctl::Label,
    /// The Label `password_label` on this window: `ui.password_label.` lists what it can do.
    /// ไทย: Label ชื่อ password_label บนหน้าต่างนี้ - พิมพ์ ui.password_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub password_label: phai_ui::ctl::Label,
    /// The Label `database_label` on this window: `ui.database_label.` lists what it can do.
    /// ไทย: Label ชื่อ database_label บนหน้าต่างนี้ - พิมพ์ ui.database_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub database_label: phai_ui::ctl::Label,
    /// The TextBox `host` on this window: `ui.host.` lists what it can do.
    /// ไทย: TextBox ชื่อ host บนหน้าต่างนี้ - พิมพ์ ui.host. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub host: phai_ui::ctl::TextBox,
    /// The TextBox `port` on this window: `ui.port.` lists what it can do.
    /// ไทย: TextBox ชื่อ port บนหน้าต่างนี้ - พิมพ์ ui.port. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub port: phai_ui::ctl::TextBox,
    /// The TextBox `user` on this window: `ui.user.` lists what it can do.
    /// ไทย: TextBox ชื่อ user บนหน้าต่างนี้ - พิมพ์ ui.user. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub user: phai_ui::ctl::TextBox,
    /// The TextBox `password` on this window: `ui.password.` lists what it can do.
    /// ไทย: TextBox ชื่อ password บนหน้าต่างนี้ - พิมพ์ ui.password. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub password: phai_ui::ctl::TextBox,
    /// The TextBox `database` on this window: `ui.database.` lists what it can do.
    /// ไทย: TextBox ชื่อ database บนหน้าต่างนี้ - พิมพ์ ui.database. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub database: phai_ui::ctl::TextBox,
    /// The CheckBox `ssl` on this window: `ui.ssl.` lists what it can do.
    /// ไทย: CheckBox ชื่อ ssl บนหน้าต่างนี้ - พิมพ์ ui.ssl. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub ssl: phai_ui::ctl::CheckBox,
    /// The CheckBox `trust` on this window: `ui.trust.` lists what it can do.
    /// ไทย: CheckBox ชื่อ trust บนหน้าต่างนี้ - พิมพ์ ui.trust. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub trust: phai_ui::ctl::CheckBox,
    /// The Label `file_label` on this window: `ui.file_label.` lists what it can do.
    /// ไทย: Label ชื่อ file_label บนหน้าต่างนี้ - พิมพ์ ui.file_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub file_label: phai_ui::ctl::Label,
    /// The TextBox `file` on this window: `ui.file.` lists what it can do.
    /// ไทย: TextBox ชื่อ file บนหน้าต่างนี้ - พิมพ์ ui.file. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub file: phai_ui::ctl::TextBox,
    /// The Button `browse` on this window: `ui.browse.` lists what it can do.
    /// ไทย: Button ชื่อ browse บนหน้าต่างนี้ - พิมพ์ ui.browse. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub browse: phai_ui::ctl::Button,
    /// The Label `file_note` on this window: `ui.file_note.` lists what it can do.
    /// ไทย: Label ชื่อ file_note บนหน้าต่างนี้ - พิมพ์ ui.file_note. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub file_note: phai_ui::ctl::Label,
    /// The Label `say` on this window: `ui.say.` lists what it can do.
    /// ไทย: Label ชื่อ say บนหน้าต่างนี้ - พิมพ์ ui.say. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub say: phai_ui::ctl::Label,
    /// The Button `test` on this window: `ui.test.` lists what it can do.
    /// ไทย: Button ชื่อ test บนหน้าต่างนี้ - พิมพ์ ui.test. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub test: phai_ui::ctl::Button,
    /// The Button `ok` on this window: `ui.ok.` lists what it can do.
    /// ไทย: Button ชื่อ ok บนหน้าต่างนี้ - พิมพ์ ui.ok. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub ok: phai_ui::ctl::Button,
    /// The Button `cancel` on this window: `ui.cancel.` lists what it can do.
    /// ไทย: Button ชื่อ cancel บนหน้าต่างนี้ - พิมพ์ ui.cancel. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub cancel: phai_ui::ctl::Button,
    layout: Layout,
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
    /// The program's main window: the program ends with it.
    main: bool,
}

impl AddConnectionUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: AddConnectionEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: AddConnectionEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: AddConnectionEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: AddConnectionEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: AddConnectionEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: AddConnectionEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: AddConnectionEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.AddConnection", Some(proc_::<E>), None);
        let title = wide(t("Add Connection"));
        let (style, ex) = phai_ui::form::frame("fixed_dialog", false, false, true, false);
        let main = owner.is_none();
        let over = owner;
        // ShowInTaskbar = false: owned by a hidden window, which Windows gives no button.
        let owner = owner.or_else(|| Some(phai_ui::form::hidden_owner()));
        unsafe {
            // Inside an MDI container when show_mdi_child asked; a window of its own otherwise.
            let mdi_frame = phai_ui::mdi::take_next();
            let hwnd = match mdi_frame {
                Some(frame) => phai_ui::mdi::create_child(frame, &class, &title, style),
                None => wm::CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), style, wm::CW_USEDEFAULT, wm::CW_USEDEFAULT, 100, 100, owner, None, Some(win::instance()), None).unwrap_or_default(),
            };
            let ui = Self::build(hwnd);
            let mut host = Box::new(Host { ui, events, main });
            host.events.loaded(&host.ui);
            win::set_state(hwnd, host);
            win::theme_frame(hwnd);
            let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;
            let ex = wm::GetWindowLongW(hwnd, wm::GWL_EXSTYLE) as u32;
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 640), bottom: win::px(hwnd, 468) };
            let _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, wm::WINDOW_STYLE(style), false, wm::WINDOW_EX_STYLE(ex), win::dpi(hwnd) as u32);
            let _ = wm::SetWindowPos(hwnd, None, 0, 0, r.right - r.left, r.bottom - r.top, wm::SWP_NOMOVE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);
            if mdi_frame.is_some() {
                // Windows places a child form inside its container.
            } else if let Some(o) = over {
                win::center_on(hwnd, o);
            } else {
                win::center_on_screen(hwnd);
            }
            if mdi_frame.is_some() {
                win::show(hwnd, true);
            } else {
                win::show_top(hwnd);
            }
            let _ = wm::PostMessageW(Some(hwnd), phai_ui::events::WM_SHOWN, WPARAM(0), LPARAM(0));
            // F12 in a debug build: the Live Inspector, which saves into the form.
            #[cfg(debug_assertions)]
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/add_connection.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> AddConnectionUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((640, 468));
        let pick = win::label(hwnd, t("Which database?"), CONTROL_PICK, font);
        win::set_css(pick, "", "pick");
        let _ = win::set_own_style(pick, "font-weight: bold");
        layout.add(pick, Item { bounds: Rect::new(16, 16, 608, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let card_mysql = win::panel(hwnd, CONTROL_CARD_MYSQL, false);
        win::set_css(card_mysql, "card", "card_mysql");
        layout.add(card_mysql, Item { bounds: Rect::new(16, 42, 194, 76), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let badge_mysql = win::label(hwnd, t("My"), CONTROL_BADGE_MYSQL, font);
        win::set_css(badge_mysql, "", "badge_mysql");
        let _ = win::set_own_style(badge_mysql, "background: #00758f; color: #ffffff; font-weight: bold");
        phai_ui::props::text_align(badge_mysql, "center");
        layout.add(badge_mysql, Item { bounds: Rect::new(26, 54, 40, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let title_mysql = win::label(hwnd, t("MySQL / MariaDB"), CONTROL_TITLE_MYSQL, font);
        win::set_css(title_mysql, "", "title_mysql");
        let _ = win::set_own_style(title_mysql, "font-weight: bold");
        layout.add(title_mysql, Item { bounds: Rect::new(76, 50, 128, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let words_mysql = win::label(hwnd, t("A database server - port 3306"), CONTROL_WORDS_MYSQL, font);
        win::set_css(words_mysql, "muted wrap", "words_mysql");
        layout.add(words_mysql, Item { bounds: Rect::new(76, 72, 128, 44), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let card_postgres = win::panel(hwnd, CONTROL_CARD_POSTGRES, false);
        win::set_css(card_postgres, "card", "card_postgres");
        layout.add(card_postgres, Item { bounds: Rect::new(223, 42, 194, 76), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let badge_postgres = win::label(hwnd, t("Pg"), CONTROL_BADGE_POSTGRES, font);
        win::set_css(badge_postgres, "", "badge_postgres");
        let _ = win::set_own_style(badge_postgres, "background: #336791; color: #ffffff; font-weight: bold");
        phai_ui::props::text_align(badge_postgres, "center");
        layout.add(badge_postgres, Item { bounds: Rect::new(233, 54, 40, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let title_postgres = win::label(hwnd, t("PostgreSQL"), CONTROL_TITLE_POSTGRES, font);
        win::set_css(title_postgres, "", "title_postgres");
        let _ = win::set_own_style(title_postgres, "font-weight: bold");
        layout.add(title_postgres, Item { bounds: Rect::new(283, 50, 128, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let words_postgres = win::label(hwnd, t("A database server - port 5432"), CONTROL_WORDS_POSTGRES, font);
        win::set_css(words_postgres, "muted wrap", "words_postgres");
        layout.add(words_postgres, Item { bounds: Rect::new(283, 72, 128, 44), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let card_sqlite = win::panel(hwnd, CONTROL_CARD_SQLITE, false);
        win::set_css(card_sqlite, "card", "card_sqlite");
        layout.add(card_sqlite, Item { bounds: Rect::new(430, 42, 194, 76), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let badge_sqlite = win::label(hwnd, t("Lite"), CONTROL_BADGE_SQLITE, font);
        win::set_css(badge_sqlite, "", "badge_sqlite");
        let _ = win::set_own_style(badge_sqlite, "background: #0f80cc; color: #ffffff; font-weight: bold");
        phai_ui::props::text_align(badge_sqlite, "center");
        layout.add(badge_sqlite, Item { bounds: Rect::new(440, 54, 40, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let title_sqlite = win::label(hwnd, t("SQLite"), CONTROL_TITLE_SQLITE, font);
        win::set_css(title_sqlite, "", "title_sqlite");
        let _ = win::set_own_style(title_sqlite, "font-weight: bold");
        layout.add(title_sqlite, Item { bounds: Rect::new(490, 50, 128, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let words_sqlite = win::label(hwnd, t("A file on this computer, no server"), CONTROL_WORDS_SQLITE, font);
        win::set_css(words_sqlite, "muted wrap", "words_sqlite");
        layout.add(words_sqlite, Item { bounds: Rect::new(490, 72, 128, 44), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let server_label = win::label(hwnd, t("Server"), CONTROL_SERVER_LABEL, font);
        win::set_css(server_label, "", "server_label");
        layout.add(server_label, Item { bounds: Rect::new(16, 136, 150, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let port_label = win::label(hwnd, t("Port"), CONTROL_PORT_LABEL, font);
        win::set_css(port_label, "", "port_label");
        layout.add(port_label, Item { bounds: Rect::new(16, 172, 150, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let user_label = win::label(hwnd, t("User"), CONTROL_USER_LABEL, font);
        win::set_css(user_label, "", "user_label");
        layout.add(user_label, Item { bounds: Rect::new(16, 208, 150, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let password_label = win::label(hwnd, t("Password"), CONTROL_PASSWORD_LABEL, font);
        win::set_css(password_label, "", "password_label");
        layout.add(password_label, Item { bounds: Rect::new(16, 244, 150, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let database_label = win::label(hwnd, t("Database"), CONTROL_DATABASE_LABEL, font);
        win::set_css(database_label, "", "database_label");
        layout.add(database_label, Item { bounds: Rect::new(16, 280, 150, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let host = win::edit(hwnd, "", CONTROL_HOST, font, false);
        win::set_css(host, "", "host");
        layout.add(host, Item { bounds: Rect::new(176, 136, 448, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let port = win::edit(hwnd, "", CONTROL_PORT, font, false);
        win::set_css(port, "", "port");
        layout.add(port, Item { bounds: Rect::new(176, 172, 120, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let user = win::edit(hwnd, "", CONTROL_USER, font, false);
        win::set_css(user, "", "user");
        layout.add(user, Item { bounds: Rect::new(176, 208, 448, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let password = win::edit(hwnd, "", CONTROL_PASSWORD, font, true);
        win::set_css(password, "", "password");
        layout.add(password, Item { bounds: Rect::new(176, 244, 448, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let database = win::edit(hwnd, "", CONTROL_DATABASE, font, false);
        win::set_css(database, "", "database");
        phai_ui::props::placeholder(database, t("Empty: none to start in"));
        layout.add(database, Item { bounds: Rect::new(176, 280, 448, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let ssl = win::checkbox(hwnd, t("Encrypt the connection (TLS)"), CONTROL_SSL, font, false);
        win::set_css(ssl, "", "ssl");
        layout.add(ssl, Item { bounds: Rect::new(176, 316, 448, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let trust = win::checkbox(hwnd, t("Trust the server's own certificate"), CONTROL_TRUST, font, false);
        win::set_css(trust, "", "trust");
        layout.add(trust, Item { bounds: Rect::new(176, 352, 448, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let file_label = win::label(hwnd, t("File"), CONTROL_FILE_LABEL, font);
        win::set_css(file_label, "", "file_label");
        win::set_held(file_label, true);
        layout.add(file_label, Item { bounds: Rect::new(16, 136, 150, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let file = win::edit(hwnd, "", CONTROL_FILE, font, false);
        win::set_css(file, "", "file");
        phai_ui::props::placeholder(file, t("A .db file - a new name makes a new database"));
        win::set_held(file, true);
        layout.add(file, Item { bounds: Rect::new(176, 136, 338, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let browse = win::button(hwnd, t("Browse..."), CONTROL_BROWSE, font, false);
        win::set_css(browse, "", "browse");
        win::set_held(browse, true);
        layout.add(browse, Item { bounds: Rect::new(524, 136, 100, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let file_note = win::label(hwnd, t("SQLite keeps the whole database in this one file. Nothing to install, no password."), CONTROL_FILE_NOTE, font);
        win::set_css(file_note, "muted wrap", "file_note");
        win::set_held(file_note, true);
        layout.add(file_note, Item { bounds: Rect::new(176, 172, 448, 52), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let say = win::label(hwnd, t(""), CONTROL_SAY, font);
        win::set_css(say, "", "say");
        layout.add(say, Item { bounds: Rect::new(16, 390, 608, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let test = win::button(hwnd, t("Test connection"), CONTROL_TEST, font, false);
        win::set_css(test, "", "test");
        phai_ui::props::tooltip(test, t("Connect once, to see that it answers"));
        layout.add(test, Item { bounds: Rect::new(16, 422, 150, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let ok = win::button(hwnd, t("OK"), CONTROL_OK, font, false);
        win::set_css(ok, "primary", "ok");
        layout.add(ok, Item { bounds: Rect::new(424, 422, 96, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let cancel = win::button(hwnd, t("Cancel"), CONTROL_CANCEL, font, false);
        win::set_css(cancel, "", "cancel");
        layout.add(cancel, Item { bounds: Rect::new(528, 422, 96, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        phai_ui::events::hook(card_mysql, hwnd, 2001, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(badge_mysql, hwnd, 2002, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(title_mysql, hwnd, 2003, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(words_mysql, hwnd, 2004, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(card_postgres, hwnd, 2005, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(badge_postgres, hwnd, 2006, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(title_postgres, hwnd, 2007, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(words_postgres, hwnd, 2008, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(card_sqlite, hwnd, 2009, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(badge_sqlite, hwnd, 2010, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(title_sqlite, hwnd, 2011, phai_ui::events::bit(phai_ui::events::CLICK), false);
        phai_ui::events::hook(words_sqlite, hwnd, 2012, phai_ui::events::bit(phai_ui::events::CLICK), false);
        AddConnectionUi {
            hwnd,
            font,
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
            layout,
        }
    }

    /// Closes the window, as its close box would - its FormClosing comes first.
    ///
    /// ไทย: ปิดหน้าต่าง เหมือนกดปุ่มปิด - FormClosing ทำงานก่อน
    /// Example: `ui.close();`
    pub fn close(&self) {
        unsafe {
            let _ = wm::PostMessageW(Some(self.hwnd), wm::WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    /// Hides the window; the program keeps running and `ui.show_window()` brings it back.
    ///
    /// ไทย: ซ่อนหน้าต่าง โปรแกรมยังทำงานอยู่ ui.show_window() เรียกกลับมาได้
    /// Example: `ui.hide();`
    pub fn hide(&self) {
        win::show(self.hwnd, false);
    }

    /// Shows the window again after `ui.hide()`.
    ///
    /// ไทย: แสดงหน้าต่างอีกครั้งหลัง ui.hide()
    /// Example: `ui.show_window();`
    pub fn show_window(&self) {
        win::show(self.hwnd, true);
    }

    /// Brings the window to the front, the keyboard on it.
    ///
    /// ไทย: ยกหน้าต่างขึ้นมาข้างหน้า ให้แป้นพิมพ์อยู่ที่มัน
    /// Example: `ui.activate();`
    pub fn activate(&self) {
        unsafe {
            let _ = wm::SetForegroundWindow(self.hwnd);
        }
    }

    /// A message box with the buttons and the icon you choose, its title `caption`; the button
    /// pressed comes back - DialogResult::Yes, No, Ok, Cancel... For a plain notice `ui.alert` is
    /// shorter, for Yes or No `ui.confirm`.
    ///
    /// ไทย: กล่องข้อความที่เลือกปุ่มและไอคอนเองได้ หัวเรื่องคือ caption ได้ปุ่มที่ถูกกดกลับมา (DialogResult::Yes, No, Ok, Cancel...) - แค่แจ้งเฉย ๆ ใช้ ui.alert สั้นกว่า ถามใช่/ไม่ใช่ใช้ ui.confirm
    /// Example: `if ui.message_box("Delete it?", "Files", MessageBoxButtons::YesNo, MessageBoxIcon::Question) == DialogResult::Yes { ... }`
    pub fn message_box(&self, text: &str, caption: &str, buttons: phai_ui::form::MessageBoxButtons, icon: phai_ui::form::MessageBoxIcon) -> phai_ui::form::DialogResult {
        phai_ui::form::message_box(self.hwnd, text, caption, buttons, icon)
    }

    /// Shows a message with an OK button and waits until it is pressed; the title is the
    /// window's - as JavaScript's alert.
    ///
    /// ไทย: แสดงข้อความพร้อมปุ่ม OK แล้วรอจนกด หัวเรื่องเป็นชื่อหน้าต่าง - เหมือน alert ของ JavaScript
    /// Example: `ui.alert("Saved");`
    pub fn alert(&self, text: &str) {
        phai_ui::form::message_box(self.hwnd, text, &self.title(), phai_ui::form::MessageBoxButtons::Ok, phai_ui::form::MessageBoxIcon::Information);
    }

    /// Asks a question with Yes and No buttons: `true` when Yes is pressed - as JavaScript's
    /// confirm.
    ///
    /// ไทย: ถามคำถามที่มีปุ่ม Yes กับ No ได้ true เมื่อกด Yes - เหมือน confirm ของ JavaScript
    /// Example: `if ui.confirm("Delete it?") { ... }`
    pub fn confirm(&self, text: &str) -> bool {
        phai_ui::form::message_box(self.hwnd, text, &self.title(), phai_ui::form::MessageBoxButtons::YesNo, phai_ui::form::MessageBoxIcon::Question) == phai_ui::form::DialogResult::Yes
    }

    /// Asks for words in a small window with a box to type in: what was typed, or `None` when
    /// Cancel is pressed; `default` is in the box at first - as JavaScript's prompt.
    ///
    /// ไทย: ถามให้พิมพ์ในหน้าต่างเล็ก ได้สิ่งที่พิมพ์ หรือ None เมื่อกด Cancel - default คือคำที่ใส่ไว้ให้ก่อน เหมือน prompt ของ JavaScript
    /// Example: `if let Some(name) = ui.prompt("Your name?", "") { ui.alert(&name); }`
    pub fn prompt(&self, prompt: &str, default: &str) -> Option<String> {
        phai_ui::dialogs::ask_fields(Some(self.hwnd), &self.title(), &[phai_ui::dialogs::Field::Text(prompt, default)]).and_then(|a| a.into_iter().next())
    }

    /// Lets the user choose a file to open: its path, or `None` when Cancel is pressed. The
    /// filter is name|pattern - empty for every file.
    ///
    /// ไทย: ให้ผู้ใช้เลือกไฟล์ที่จะเปิด ได้ที่อยู่ไฟล์ หรือ None เมื่อกด Cancel - filter เขียนแบบ ชื่อ|รูปแบบ ว่างไว้คือทุกไฟล์
    /// Example: `if let Some(path) = ui.open_file("Text files|*.txt") { ... }`
    pub fn open_file(&self, filter: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::OpenFileDialog::new(self.hwnd, "", filter, "", "", false).show_dialog()
    }

    /// Lets the user choose where to save a file: its path, or `None` when Cancel is pressed;
    /// `name` is the file name offered at first.
    ///
    /// ไทย: ให้ผู้ใช้เลือกว่าจะบันทึกไฟล์ที่ไหน ได้ที่อยู่ไฟล์ หรือ None เมื่อกด Cancel - name คือชื่อไฟล์ที่เสนอให้ก่อน
    /// Example: `if let Some(path) = ui.save_file("Text files|*.txt", "notes.txt") { ... }`
    pub fn save_file(&self, filter: &str, name: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::SaveFileDialog::new(self.hwnd, "", filter, "", "").show_dialog_named(name)
    }

    /// Lets the user choose a folder: its path, or `None` when Cancel is pressed.
    ///
    /// ไทย: ให้ผู้ใช้เลือกโฟลเดอร์ ได้ที่อยู่โฟลเดอร์ หรือ None เมื่อกด Cancel
    /// Example: `if let Some(folder) = ui.choose_folder() { ... }`
    pub fn choose_folder(&self) -> Option<std::path::PathBuf> {
        phai_ui::components::FolderBrowserDialog::new(self.hwnd, "", "").show_dialog()
    }

    /// Moves the window to the middle of the screen.
    ///
    /// ไทย: ย้ายหน้าต่างไปกลางจอ
    /// Example: `ui.center_to_screen();`
    pub fn center_to_screen(&self) {
        win::center_on_screen(self.hwnd);
    }

    /// The words in the window's title bar.
    ///
    /// ไทย: ข้อความบนแถบชื่อหน้าต่าง
    /// Example: `let t = ui.title();`
    pub fn title(&self) -> String {
        win::text_of(self.hwnd)
    }

    /// Changes the words in the window's title bar.
    ///
    /// ไทย: เปลี่ยนข้อความบนแถบชื่อหน้าต่าง
    /// Example: `ui.set_title("Score book - 2026");`
    pub fn set_title(&self, s: &str) {
        win::set_text(self.hwnd, s);
    }

    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].
    pub fn invoker(&self) -> phai_ui::invoke::Invoker {
        phai_ui::invoke::Invoker::new(self.hwnd)
    }

    /// From any thread: `f` runs on the window's thread with the program's AddConnection and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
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

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("Add Connection"));
        win::set_text(self.pick, t("Which database?"));
        win::set_text(self.badge_mysql, t("My"));
        win::set_text(self.title_mysql, t("MySQL / MariaDB"));
        win::set_text(self.words_mysql, t("A database server - port 3306"));
        win::set_text(self.badge_postgres, t("Pg"));
        win::set_text(self.title_postgres, t("PostgreSQL"));
        win::set_text(self.words_postgres, t("A database server - port 5432"));
        win::set_text(self.badge_sqlite, t("Lite"));
        win::set_text(self.title_sqlite, t("SQLite"));
        win::set_text(self.words_sqlite, t("A file on this computer, no server"));
        win::set_text(self.server_label, t("Server"));
        win::set_text(self.port_label, t("Port"));
        win::set_text(self.user_label, t("User"));
        win::set_text(self.password_label, t("Password"));
        win::set_text(self.database_label, t("Database"));
        phai_ui::props::placeholder(self.database.hwnd(), t("Empty: none to start in"));
        win::set_text(self.ssl, t("Encrypt the connection (TLS)"));
        win::set_text(self.trust, t("Trust the server's own certificate"));
        win::set_text(self.file_label, t("File"));
        phai_ui::props::placeholder(self.file.hwnd(), t("A .db file - a new name makes a new database"));
        win::set_text(self.browse, t("Browse..."));
        win::set_text(self.file_note, t("SQLite keeps the whole database in this one file. Nothing to install, no password."));
        win::set_text(self.say, t(""));
        win::set_text(self.test, t("Test connection"));
        phai_ui::props::tooltip(self.test.hwnd(), t("Connect once, to see that it answers"));
        win::set_text(self.ok, t("OK"));
        win::set_text(self.cancel, t("Cancel"));
    }
}

extern "system" fn proc_<E: AddConnectionEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(host) = (unsafe { win::state::<Host<E>>(hwnd) }) else { return win::def(hwnd, msg, w, l) };
    match msg {
        wm::WM_SIZE => {
            host.ui.layout.apply(hwnd);
            LRESULT(0)
        }
        wm::WM_COMMAND => {
            let (id, code) = (win::loword(w.0) as i32, win::hiword(w.0));
            let Host { ui, events, .. } = host;
            match id {
                1 => phai_ui::form::click(ui.ok.hwnd()), // Enter: AcceptButton
                2 => phai_ui::form::click(ui.cancel.hwnd()), // Escape: CancelButton
                CONTROL_BROWSE if code == 0 => events.browse_clicked(ui),
                CONTROL_TEST if code == 0 => events.test_clicked(ui),
                CONTROL_OK if code == 0 => events.ok_clicked(ui),
                CONTROL_CANCEL if code == 0 => events.cancel_clicked(ui),
                _ => {}
            }
            LRESULT(0)
        }
        phai_ui::events::WM_EVENT => {
            let Host { ui, events, .. } = host;
            match phai_ui::events::decode(w) {
                (CONTROL_CARD_MYSQL, phai_ui::events::CLICK) => events.mysql_clicked(ui),
                (CONTROL_BADGE_MYSQL, phai_ui::events::CLICK) => events.mysql_clicked(ui),
                (CONTROL_TITLE_MYSQL, phai_ui::events::CLICK) => events.mysql_clicked(ui),
                (CONTROL_WORDS_MYSQL, phai_ui::events::CLICK) => events.mysql_clicked(ui),
                (CONTROL_CARD_POSTGRES, phai_ui::events::CLICK) => events.postgres_clicked(ui),
                (CONTROL_BADGE_POSTGRES, phai_ui::events::CLICK) => events.postgres_clicked(ui),
                (CONTROL_TITLE_POSTGRES, phai_ui::events::CLICK) => events.postgres_clicked(ui),
                (CONTROL_WORDS_POSTGRES, phai_ui::events::CLICK) => events.postgres_clicked(ui),
                (CONTROL_CARD_SQLITE, phai_ui::events::CLICK) => events.sqlite_clicked(ui),
                (CONTROL_BADGE_SQLITE, phai_ui::events::CLICK) => events.sqlite_clicked(ui),
                (CONTROL_TITLE_SQLITE, phai_ui::events::CLICK) => events.sqlite_clicked(ui),
                (CONTROL_WORDS_SQLITE, phai_ui::events::CLICK) => events.sqlite_clicked(ui),
                _ => {}
            }
            LRESULT(0)
        }
        phai_ui::events::WM_SHOWN => {
            host.events.shown(&host.ui);
            LRESULT(0)
        }
        phai_ui::invoke::WM_INVOKE => {
            // Work handed over from another thread (begin_invoke, invoke).
            LRESULT(unsafe { phai_ui::invoke::run(l, &mut host.events, &host.ui) })
        }
        0x02E0 => {
            // WM_DPICHANGED: the window, its font and its icons at the new scale.
            let r = unsafe { &*(l.0 as *const RECT) };
            unsafe {
                let _ = wm::SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);
                let _ = Gdi::DeleteObject(host.ui.font.into());
            }
            host.ui.font = win::font(hwnd, 0, false);
            win::set_font_all(hwnd, host.ui.font);
            win::retheme(hwnd);
            host.ui.layout.apply(hwnd);
            LRESULT(0)
        }
        wm::WM_DESTROY => {
            // The program ends with its main window; a window shown over another only closes.
            if host.main {
                unsafe { wm::PostQuitMessage(0) };
            }
            LRESULT(0)
        }
        wm::WM_NCDESTROY => {
            if let Some(host) = unsafe { win::take_state::<Host<E>>(hwnd) } {
                unsafe {
                    let _ = Gdi::DeleteObject(host.ui.font.into());
                }
                // Given back to show_dialog_for, when it asked.
                phai_ui::form::keep(hwnd, Box::new(host.events));
            }
            win::def(hwnd, msg, w, l)
        }
        _ => win::def(hwnd, msg, w, l),
    }
}
