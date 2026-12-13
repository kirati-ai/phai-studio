// Made by Phai Studio from php_convert.phf - do not change this file; change the form.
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

const ID_SRC_CHANGED: i32 = 1000;
const ID_BROWSE_SRC_CLICKED: i32 = 1001;
const ID_BROWSE_OUT_CLICKED: i32 = 1002;
const ID_WITH_DB_CLICKED: i32 = 1003;
const ID_BROWSE_DUMP_CLICKED: i32 = 1004;
const ID_BROWSE_DB_CLICKED: i32 = 1005;
const ID_CONVERT_CLICKED: i32 = 1006;
const ID_REPORT_CLICKED: i32 = 1007;
const ID_STOP_CLICKED: i32 = 1008;
const ID_PUMP_TICKED: i32 = 1009;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_SRC_LABEL: i32 = 2000;
const CONTROL_SRC: i32 = 2001;
const CONTROL_BROWSE_SRC: i32 = 2002;
const CONTROL_PLATFORM_LABEL: i32 = 2003;
const CONTROL_PLATFORM: i32 = 2004;
const CONTROL_VENDOR: i32 = 2005;
const CONTROL_OUT_LABEL: i32 = 2006;
const CONTROL_OUT: i32 = 2007;
const CONTROL_BROWSE_OUT: i32 = 2008;
const CONTROL_WITH_DB: i32 = 2009;
const CONTROL_DB_SRC_LABEL: i32 = 2010;
const CONTROL_DB_SRC: i32 = 2011;
const CONTROL_BROWSE_DUMP: i32 = 2012;
const CONTROL_DB_PASS_LABEL: i32 = 2013;
const CONTROL_DB_PASS: i32 = 2014;
const CONTROL_DB_FILE_LABEL: i32 = 2015;
const CONTROL_DB_FILE: i32 = 2016;
const CONTROL_BROWSE_DB: i32 = 2017;
const CONTROL_LOG: i32 = 2018;
const CONTROL_CONVERT: i32 = 2019;
const CONTROL_REPORT: i32 = 2020;
const CONTROL_STOP: i32 = 2021;
const CONTROL_CLOSE: i32 = 2022;
const CONTROL_PUMP: i32 = 2023;
const CONTROL_FOLDER_DIALOG: i32 = 2024;
const CONTROL_DUMP_DIALOG: i32 = 2025;
const CONTROL_DB_DIALOG: i32 = 2026;

/// The window and every control in it, by the ids the form gives them.
pub struct PhpConvertUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The Label `src_label` on this window: `ui.src_label.` lists what it can do.
    /// ไทย: Label ชื่อ src_label บนหน้าต่างนี้ - พิมพ์ ui.src_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub src_label: phai_ui::ctl::Label,
    /// The TextBox `src` on this window: `ui.src.` lists what it can do.
    /// ไทย: TextBox ชื่อ src บนหน้าต่างนี้ - พิมพ์ ui.src. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub src: phai_ui::ctl::TextBox,
    /// The Button `browse_src` on this window: `ui.browse_src.` lists what it can do.
    /// ไทย: Button ชื่อ browse_src บนหน้าต่างนี้ - พิมพ์ ui.browse_src. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub browse_src: phai_ui::ctl::Button,
    /// The Label `platform_label` on this window: `ui.platform_label.` lists what it can do.
    /// ไทย: Label ชื่อ platform_label บนหน้าต่างนี้ - พิมพ์ ui.platform_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub platform_label: phai_ui::ctl::Label,
    /// The ComboBox `platform` on this window: `ui.platform.` lists what it can do.
    /// ไทย: ComboBox ชื่อ platform บนหน้าต่างนี้ - พิมพ์ ui.platform. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub platform: phai_ui::ctl::ComboBox,
    /// The CheckBox `vendor` on this window: `ui.vendor.` lists what it can do.
    /// ไทย: CheckBox ชื่อ vendor บนหน้าต่างนี้ - พิมพ์ ui.vendor. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub vendor: phai_ui::ctl::CheckBox,
    /// The Label `out_label` on this window: `ui.out_label.` lists what it can do.
    /// ไทย: Label ชื่อ out_label บนหน้าต่างนี้ - พิมพ์ ui.out_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub out_label: phai_ui::ctl::Label,
    /// The TextBox `out` on this window: `ui.out.` lists what it can do.
    /// ไทย: TextBox ชื่อ out บนหน้าต่างนี้ - พิมพ์ ui.out. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub out: phai_ui::ctl::TextBox,
    /// The Button `browse_out` on this window: `ui.browse_out.` lists what it can do.
    /// ไทย: Button ชื่อ browse_out บนหน้าต่างนี้ - พิมพ์ ui.browse_out. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub browse_out: phai_ui::ctl::Button,
    /// The CheckBox `with_db` on this window: `ui.with_db.` lists what it can do.
    /// ไทย: CheckBox ชื่อ with_db บนหน้าต่างนี้ - พิมพ์ ui.with_db. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub with_db: phai_ui::ctl::CheckBox,
    /// The Label `db_src_label` on this window: `ui.db_src_label.` lists what it can do.
    /// ไทย: Label ชื่อ db_src_label บนหน้าต่างนี้ - พิมพ์ ui.db_src_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub db_src_label: phai_ui::ctl::Label,
    /// The TextBox `db_src` on this window: `ui.db_src.` lists what it can do.
    /// ไทย: TextBox ชื่อ db_src บนหน้าต่างนี้ - พิมพ์ ui.db_src. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub db_src: phai_ui::ctl::TextBox,
    /// The Button `browse_dump` on this window: `ui.browse_dump.` lists what it can do.
    /// ไทย: Button ชื่อ browse_dump บนหน้าต่างนี้ - พิมพ์ ui.browse_dump. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub browse_dump: phai_ui::ctl::Button,
    /// The Label `db_pass_label` on this window: `ui.db_pass_label.` lists what it can do.
    /// ไทย: Label ชื่อ db_pass_label บนหน้าต่างนี้ - พิมพ์ ui.db_pass_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub db_pass_label: phai_ui::ctl::Label,
    /// The TextBox `db_pass` on this window: `ui.db_pass.` lists what it can do.
    /// ไทย: TextBox ชื่อ db_pass บนหน้าต่างนี้ - พิมพ์ ui.db_pass. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub db_pass: phai_ui::ctl::TextBox,
    /// The Label `db_file_label` on this window: `ui.db_file_label.` lists what it can do.
    /// ไทย: Label ชื่อ db_file_label บนหน้าต่างนี้ - พิมพ์ ui.db_file_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub db_file_label: phai_ui::ctl::Label,
    /// The TextBox `db_file` on this window: `ui.db_file.` lists what it can do.
    /// ไทย: TextBox ชื่อ db_file บนหน้าต่างนี้ - พิมพ์ ui.db_file. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub db_file: phai_ui::ctl::TextBox,
    /// The Button `browse_db` on this window: `ui.browse_db.` lists what it can do.
    /// ไทย: Button ชื่อ browse_db บนหน้าต่างนี้ - พิมพ์ ui.browse_db. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub browse_db: phai_ui::ctl::Button,
    /// The TextBox `log` on this window: `ui.log.` lists what it can do.
    /// ไทย: TextBox ชื่อ log บนหน้าต่างนี้ - พิมพ์ ui.log. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub log: phai_ui::ctl::TextBox,
    /// The Button `convert` on this window: `ui.convert.` lists what it can do.
    /// ไทย: Button ชื่อ convert บนหน้าต่างนี้ - พิมพ์ ui.convert. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub convert: phai_ui::ctl::Button,
    /// The Button `report` on this window: `ui.report.` lists what it can do.
    /// ไทย: Button ชื่อ report บนหน้าต่างนี้ - พิมพ์ ui.report. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub report: phai_ui::ctl::Button,
    /// The Button `stop` on this window: `ui.stop.` lists what it can do.
    /// ไทย: Button ชื่อ stop บนหน้าต่างนี้ - พิมพ์ ui.stop. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub stop: phai_ui::ctl::Button,
    /// The Button `close` on this window: `ui.close.` lists what it can do.
    /// ไทย: Button ชื่อ close บนหน้าต่างนี้ - พิมพ์ ui.close. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub close: phai_ui::ctl::Button,
    /// The Timer `pump` on this window: `ui.pump.` lists what it can do.
    /// ไทย: Timer ชื่อ pump บนหน้าต่างนี้ - พิมพ์ ui.pump. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub pump: phai_ui::ctl::Timer,
    /// The FolderBrowserDialog `folder_dialog` on this window: `ui.folder_dialog.` lists what it can do.
    /// ไทย: FolderBrowserDialog ชื่อ folder_dialog บนหน้าต่างนี้ - พิมพ์ ui.folder_dialog. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub folder_dialog: phai_ui::ctl::FolderBrowserDialog,
    /// The OpenFileDialog `dump_dialog` on this window: `ui.dump_dialog.` lists what it can do.
    /// ไทย: OpenFileDialog ชื่อ dump_dialog บนหน้าต่างนี้ - พิมพ์ ui.dump_dialog. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub dump_dialog: phai_ui::ctl::OpenFileDialog,
    /// The SaveFileDialog `db_dialog` on this window: `ui.db_dialog.` lists what it can do.
    /// ไทย: SaveFileDialog ชื่อ db_dialog บนหน้าต่างนี้ - พิมพ์ ui.db_dialog. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub db_dialog: phai_ui::ctl::SaveFileDialog,
    layout: Layout,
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
    /// The program's main window: the program ends with it.
    main: bool,
}

impl PhpConvertUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: PhpConvertEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: PhpConvertEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: PhpConvertEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: PhpConvertEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: PhpConvertEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: PhpConvertEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: PhpConvertEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.PhpConvert", Some(proc_::<E>), None);
        let title = wide(t("Convert a PHP Site to ภาษาไผ\u{e48}"));
        let (style, ex) = phai_ui::form::frame("sizable", true, false, true, false);
        let main = owner.is_none();
        let over = owner;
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
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 660), bottom: win::px(hwnd, 560) };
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
            // F12 in a debug build: the Live Inspector, which saves into the form.
            #[cfg(debug_assertions)]
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/php_convert.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> PhpConvertUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((660, 560));
        let src_label = win::label(hwnd, t("PHP site folder:"), CONTROL_SRC_LABEL, font);
        win::set_css(src_label, "", "src_label");
        layout.add(src_label, Item { bounds: Rect::new(16, 19, 140, 20), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let src = win::edit(hwnd, "", CONTROL_SRC, font, false);
        win::set_css(src, "", "src");
        phai_ui::props::placeholder(src, t("The folder of the site, as it is on the web server"));
        layout.add(src, Item { bounds: Rect::new(160, 16, 384, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let browse_src = win::button(hwnd, t("Browse..."), CONTROL_BROWSE_SRC, font, false);
        win::set_css(browse_src, "", "browse_src");
        layout.add(browse_src, Item { bounds: Rect::new(552, 15, 92, 26), dock: Dock::None, anchor: Anchor { left: false, top: true, right: true, bottom: false } });
        let platform_label = win::label(hwnd, t("Platform:"), CONTROL_PLATFORM_LABEL, font);
        win::set_css(platform_label, "", "platform_label");
        layout.add(platform_label, Item { bounds: Rect::new(16, 51, 140, 20), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let platform = win::combo_with(hwnd, CONTROL_PLATFORM, font, &[t("Find it from the site"), t("Pure PHP"), t("Yii 2 framework")], false);
        win::set_css(platform, "", "platform");
        layout.add(platform, Item { bounds: Rect::new(160, 48, 220, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let vendor = win::checkbox(hwnd, t("Read vendor/ too"), CONTROL_VENDOR, font, false);
        win::set_css(vendor, "", "vendor");
        layout.add(vendor, Item { bounds: Rect::new(396, 48, 248, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let out_label = win::label(hwnd, t("Write the new site to:"), CONTROL_OUT_LABEL, font);
        win::set_css(out_label, "", "out_label");
        layout.add(out_label, Item { bounds: Rect::new(16, 83, 140, 20), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let out = win::edit(hwnd, "", CONTROL_OUT, font, false);
        win::set_css(out, "", "out");
        phai_ui::props::placeholder(out, t("Empty: only read the site and tell what it has"));
        layout.add(out, Item { bounds: Rect::new(160, 80, 384, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let browse_out = win::button(hwnd, t("Browse..."), CONTROL_BROWSE_OUT, font, false);
        win::set_css(browse_out, "", "browse_out");
        layout.add(browse_out, Item { bounds: Rect::new(552, 79, 92, 26), dock: Dock::None, anchor: Anchor { left: false, top: true, right: true, bottom: false } });
        let with_db = win::checkbox(hwnd, t("Move its database into phai-sql too"), CONTROL_WITH_DB, font, false);
        win::set_css(with_db, "", "with_db");
        layout.add(with_db, Item { bounds: Rect::new(16, 116, 528, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let db_src_label = win::label(hwnd, t("Database:"), CONTROL_DB_SRC_LABEL, font);
        win::set_css(db_src_label, "", "db_src_label");
        layout.add(db_src_label, Item { bounds: Rect::new(16, 151, 140, 20), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let db_src = win::edit(hwnd, "", CONTROL_DB_SRC, font, false);
        win::set_css(db_src, "", "db_src");
        phai_ui::props::placeholder(db_src, t("mysql://user@host:3306/database, or a .sql dump"));
        layout.add(db_src, Item { bounds: Rect::new(160, 148, 384, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let browse_dump = win::button(hwnd, t("A dump..."), CONTROL_BROWSE_DUMP, font, false);
        win::set_css(browse_dump, "", "browse_dump");
        layout.add(browse_dump, Item { bounds: Rect::new(552, 147, 92, 26), dock: Dock::None, anchor: Anchor { left: false, top: true, right: true, bottom: false } });
        let db_pass_label = win::label(hwnd, t("Password:"), CONTROL_DB_PASS_LABEL, font);
        win::set_css(db_pass_label, "", "db_pass_label");
        layout.add(db_pass_label, Item { bounds: Rect::new(16, 183, 140, 20), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let db_pass = win::edit(hwnd, "", CONTROL_DB_PASS, font, true);
        win::set_css(db_pass, "", "db_pass");
        phai_ui::props::tooltip(db_pass, t("Given to the converter only while it runs; never written down"));
        layout.add(db_pass, Item { bounds: Rect::new(160, 180, 220, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let db_file_label = win::label(hwnd, t("phai-sql file:"), CONTROL_DB_FILE_LABEL, font);
        win::set_css(db_file_label, "", "db_file_label");
        layout.add(db_file_label, Item { bounds: Rect::new(16, 215, 140, 20), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let db_file = win::edit(hwnd, "", CONTROL_DB_FILE, font, false);
        win::set_css(db_file, "", "db_file");
        layout.add(db_file, Item { bounds: Rect::new(160, 212, 384, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let browse_db = win::button(hwnd, t("Save as..."), CONTROL_BROWSE_DB, font, false);
        win::set_css(browse_db, "", "browse_db");
        layout.add(browse_db, Item { bounds: Rect::new(552, 211, 92, 26), dock: Dock::None, anchor: Anchor { left: false, top: true, right: true, bottom: false } });
        let log = win::textarea_with(hwnd, "", CONTROL_LOG, font, true, "vertical");
        win::set_css(log, "readonly", "log");
        phai_ui::props::read_only(log, true);
        layout.add(log, Item { bounds: Rect::new(16, 250, 628, 250), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let convert = win::button(hwnd, t("Convert"), CONTROL_CONVERT, font, false);
        win::set_css(convert, "primary", "convert");
        layout.add(convert, Item { bounds: Rect::new(16, 514, 110, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let report = win::button(hwnd, t("Open the report"), CONTROL_REPORT, font, false);
        win::set_css(report, "", "report");
        phai_ui::props::tooltip(report, t("CONVERT.md: every place to look at, with its code"));
        win::enable(report, false);
        layout.add(report, Item { bounds: Rect::new(134, 514, 150, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let stop = win::button(hwnd, t("Stop"), CONTROL_STOP, font, false);
        win::set_css(stop, "", "stop");
        win::enable(stop, false);
        layout.add(stop, Item { bounds: Rect::new(292, 514, 90, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let close = win::button(hwnd, t("Close"), CONTROL_CLOSE, font, false);
        win::set_css(close, "", "close");
        layout.add(close, Item { bounds: Rect::new(534, 514, 110, 30), dock: Dock::None, anchor: Anchor { left: false, top: false, right: true, bottom: true } });
        let pump = phai_ui::ctl::Timer::new(hwnd, CONTROL_PUMP, 150, true);
        let folder_dialog = phai_ui::ctl::FolderBrowserDialog::new(hwnd, t("Which folder?"), "");
        let dump_dialog = phai_ui::ctl::OpenFileDialog::new(hwnd, t("A dump of the database"), t("SQL dumps|*.sql|All files|*.*"), "", "", false);
        let db_dialog = phai_ui::ctl::SaveFileDialog::new(hwnd, t("The phai-sql file to write"), t("phai-sql files|*.phdb"), "", "phdb");
        PhpConvertUi {
            hwnd,
            font,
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

    /// From any thread: `f` runs on the window's thread with the program's PhpConvert and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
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

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("Convert a PHP Site to ภาษาไผ\u{e48}"));
        win::set_text(self.src_label, t("PHP site folder:"));
        phai_ui::props::placeholder(self.src.hwnd(), t("The folder of the site, as it is on the web server"));
        win::set_text(self.browse_src, t("Browse..."));
        win::set_text(self.platform_label, t("Platform:"));
        win::set_text(self.vendor, t("Read vendor/ too"));
        win::set_text(self.out_label, t("Write the new site to:"));
        phai_ui::props::placeholder(self.out.hwnd(), t("Empty: only read the site and tell what it has"));
        win::set_text(self.browse_out, t("Browse..."));
        win::set_text(self.with_db, t("Move its database into phai-sql too"));
        win::set_text(self.db_src_label, t("Database:"));
        phai_ui::props::placeholder(self.db_src.hwnd(), t("mysql://user@host:3306/database, or a .sql dump"));
        win::set_text(self.browse_dump, t("A dump..."));
        win::set_text(self.db_pass_label, t("Password:"));
        phai_ui::props::tooltip(self.db_pass.hwnd(), t("Given to the converter only while it runs; never written down"));
        win::set_text(self.db_file_label, t("phai-sql file:"));
        win::set_text(self.browse_db, t("Save as..."));
        win::set_text(self.convert, t("Convert"));
        win::set_text(self.report, t("Open the report"));
        phai_ui::props::tooltip(self.report.hwnd(), t("CONVERT.md: every place to look at, with its code"));
        win::set_text(self.stop, t("Stop"));
        win::set_text(self.close, t("Close"));
    }
}

extern "system" fn proc_<E: PhpConvertEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == wm::WM_GETMINMAXINFO {
        phai_ui::form::min_max(hwnd, l, Some((560, 480)), None, false);
        return LRESULT(0);
    }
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
                2 => phai_ui::form::click(ui.close.hwnd()), // Escape: CancelButton
                CONTROL_SRC if code == 0x0300 => events.src_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_BROWSE_SRC if code == 0 => events.browse_src_clicked(ui),
                CONTROL_BROWSE_OUT if code == 0 => events.browse_out_clicked(ui),
                CONTROL_WITH_DB if code == 0 => events.with_db_clicked(ui),
                CONTROL_BROWSE_DUMP if code == 0 => events.browse_dump_clicked(ui),
                CONTROL_BROWSE_DB if code == 0 => events.browse_db_clicked(ui),
                CONTROL_CONVERT if code == 0 => events.convert_clicked(ui),
                CONTROL_REPORT if code == 0 => events.report_clicked(ui),
                CONTROL_STOP if code == 0 => events.stop_clicked(ui),
                CONTROL_CLOSE if code == 0 => { phai_ui::form::close_with(hwnd, phai_ui::form::DialogResult::Cancel); }
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_TIMER => {
            let Host { ui, events, .. } = host;
            match w.0 as i32 {
                CONTROL_PUMP => events.pump_ticked(ui),
                _ => {}
            }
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
            host.events.closed(&host.ui);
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
