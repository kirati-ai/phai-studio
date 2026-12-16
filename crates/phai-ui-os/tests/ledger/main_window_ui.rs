// Made by Phai Studio from main_window.phf - do not change this file; change the form.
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
    "สม\u{e38}ดบ\u{e31}ญช\u{e35}",
    "&แฟ\u{e49}ม",
    "เพ\u{e34}\u{e48}มรายการ...",
    "เป\u{e34}ด...",
    "ส\u{e48}งออก...",
    "เล\u{e37}อกโฟลเดอร\u{e4c}...",
    "ออก",
    "ม\u{e38}มมอง",
    "แถบสถานะ",
    "ภาษา",
    "ไทย",
    "English",
    "บ\u{e31}ญช\u{e35}ด\u{e49}านซ\u{e49}าย",
    "เป\u{e34}ด",
    "ส\u{e48}งออก",
    "พ\u{e34}มพ\u{e4c}",
    "บ\u{e31}ญช\u{e35}",
    "ต\u{e31}\u{e49}งค\u{e48}า",
    "ยอดคงเหล\u{e37}อ 0 บาท",
    "ฝาก 100",
    "ฝาก 500",
    "ถอนค\u{e37}น",
    "ล\u{e31}บ",
    "ธ\u{e35}มม\u{e37}ด",
    "บ\u{e31}ญช\u{e35}หล\u{e31}ก",
    "เปล\u{e35}\u{e48}ยนช\u{e37}\u{e48}อ",
    "บ\u{e31}ญช\u{e35}ธนาคาร",
    "  ออมทร\u{e31}พย\u{e4c}",
    "  กระแสรายว\u{e31}น",
    "บ\u{e31}ตร",
    "  บ\u{e31}ตรเครด\u{e34}ต",
    "รายการ",
    "ว\u{e31}นท\u{e35}\u{e48}",
    "จำนวน",
    "พร\u{e49}อม",
];

const ID_ADD_ENTRY: i32 = 1000;
const ID_IMPORT_CLICKED: i32 = 1001;
const ID_EXPORT_CLICKED: i32 = 1002;
const ID_FOLDER_CLICKED: i32 = 1003;
const ID_EXIT_CLICKED: i32 = 1004;
const ID_STATUS_TOGGLED: i32 = 1005;
const ID_THAI_CLICKED: i32 = 1006;
const ID_ENGLISH_CLICKED: i32 = 1007;
const ID_ACCOUNTS_TOGGLED: i32 = 1008;
const ID_PRINT_CLICKED: i32 = 1009;
const ID_PAGE_CHANGED: i32 = 1010;
const ID_DEPOSIT_CLICKED: i32 = 1011;
const ID_DEPOSIT_500: i32 = 1012;
const ID_UNDO_DEPOSIT: i32 = 1013;
const ID_SECRET: i32 = 1014;
const ID_RENAME_CLICKED: i32 = 1015;
const ID_SETTINGS_CLICKED: i32 = 1016;
const ID_HALVES_MOVED: i32 = 1017;
const ID_ACCOUNT_CHOSEN: i32 = 1018;
const ID_ENTRY_EDITED: i32 = 1019;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_PAGES: i32 = 2000;
const CONTROL_BALANCE: i32 = 2001;
const CONTROL_DEPOSIT: i32 = 2002;
const CONTROL_DEPOSIT_MENU: i32 = 2003;
const CONTROL_DARK: i32 = 2004;
const CONTROL_ACCOUNT: i32 = 2005;
const CONTROL_RENAME: i32 = 2006;
const CONTROL_SETTINGS: i32 = 2007;
const CONTROL_HALVES: i32 = 2008;
const CONTROL_ACCOUNTS: i32 = 2009;
const CONTROL_ENTRIES: i32 = 2010;
const CONTROL_STATUS: i32 = 2011;

/// The window and every control in it, by the ids the form gives them.
pub struct MainWindowUi {
    pub hwnd: HWND,
    pub font: HFONT,
    pub toolbar: HWND,
    /// The TabControl `pages` on this window: `ui.pages.` lists what it can do.
    /// ไทย: TabControl ชื่อ pages บนหน้าต่างนี้ - พิมพ์ ui.pages. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub pages: phai_ui::ctl::TabControl,
    /// The Label `balance` on this window: `ui.balance.` lists what it can do.
    /// ไทย: Label ชื่อ balance บนหน้าต่างนี้ - พิมพ์ ui.balance. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub balance: phai_ui::ctl::Label,
    /// The Button `deposit` on this window: `ui.deposit.` lists what it can do.
    /// ไทย: Button ชื่อ deposit บนหน้าต่างนี้ - พิมพ์ ui.deposit. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub deposit: phai_ui::ctl::Button,
    /// The ContextMenu `deposit_menu` on this window: `ui.deposit_menu.` lists what it can do.
    /// ไทย: ContextMenu ชื่อ deposit_menu บนหน้าต่างนี้ - พิมพ์ ui.deposit_menu. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub deposit_menu: phai_ui::ctl::ContextMenu,
    /// The CheckBox `dark` on this window: `ui.dark.` lists what it can do.
    /// ไทย: CheckBox ชื่อ dark บนหน้าต่างนี้ - พิมพ์ ui.dark. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub dark: phai_ui::ctl::CheckBox,
    /// The Label `account` on this window: `ui.account.` lists what it can do.
    /// ไทย: Label ชื่อ account บนหน้าต่างนี้ - พิมพ์ ui.account. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub account: phai_ui::ctl::Label,
    /// The Button `rename` on this window: `ui.rename.` lists what it can do.
    /// ไทย: Button ชื่อ rename บนหน้าต่างนี้ - พิมพ์ ui.rename. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub rename: phai_ui::ctl::Button,
    /// The Button `settings` on this window: `ui.settings.` lists what it can do.
    /// ไทย: Button ชื่อ settings บนหน้าต่างนี้ - พิมพ์ ui.settings. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub settings: phai_ui::ctl::Button,
    /// The SplitContainer `halves` on this window: `ui.halves.` lists what it can do.
    /// ไทย: SplitContainer ชื่อ halves บนหน้าต่างนี้ - พิมพ์ ui.halves. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub halves: phai_ui::ctl::SplitContainer,
    /// The TreeView `accounts` on this window: `ui.accounts.` lists what it can do.
    /// ไทย: TreeView ชื่อ accounts บนหน้าต่างนี้ - พิมพ์ ui.accounts. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub accounts: phai_ui::ctl::TreeView,
    /// The Grid `entries` on this window: `ui.entries.` lists what it can do.
    /// ไทย: Grid ชื่อ entries บนหน้าต่างนี้ - พิมพ์ ui.entries. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub entries: phai_ui::ctl::Grid,
    /// The StatusBar `status` on this window: `ui.status.` lists what it can do.
    /// ไทย: StatusBar ชื่อ status บนหน้าต่างนี้ - พิมพ์ ui.status. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub status: phai_ui::ctl::StatusBar,
    layout: Layout,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait MainWindowEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &MainWindowUi) {}
    fn add_entry(&mut self, ui: &MainWindowUi) {}
    fn import_clicked(&mut self, ui: &MainWindowUi) {}
    fn export_clicked(&mut self, ui: &MainWindowUi) {}
    fn folder_clicked(&mut self, ui: &MainWindowUi) {}
    fn exit_clicked(&mut self, ui: &MainWindowUi) {}
    fn status_toggled(&mut self, ui: &MainWindowUi) {}
    fn thai_clicked(&mut self, ui: &MainWindowUi) {}
    fn english_clicked(&mut self, ui: &MainWindowUi) {}
    fn accounts_toggled(&mut self, ui: &MainWindowUi) {}
    fn print_clicked(&mut self, ui: &MainWindowUi) {}
    fn page_changed(&mut self, ui: &MainWindowUi) {}
    fn deposit_clicked(&mut self, ui: &MainWindowUi) {}
    fn deposit_500(&mut self, ui: &MainWindowUi) {}
    fn undo_deposit(&mut self, ui: &MainWindowUi) {}
    fn secret(&mut self, ui: &MainWindowUi) {}
    fn rename_clicked(&mut self, ui: &MainWindowUi) {}
    fn settings_clicked(&mut self, ui: &MainWindowUi) {}
    fn halves_moved(&mut self, ui: &MainWindowUi) {}
    fn account_chosen(&mut self, ui: &MainWindowUi) {}
    fn entry_edited(&mut self, ui: &MainWindowUi) {}
    fn deposit_menu_opening(&mut self, ui: &MainWindowUi) {}
    fn entry_chosen(&mut self, ui: &MainWindowUi) {}
}

struct Host<E> {
    ui: MainWindowUi,
    events: E,
    /// The program's main window: the program ends with it.
    main: bool,
}

impl MainWindowUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: MainWindowEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: MainWindowEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: MainWindowEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: MainWindowEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: MainWindowEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: MainWindowEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: MainWindowEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.MainWindow", Some(proc_::<E>), None);
        let title = wide(t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"));
        let (style, ex) = phai_ui::form::frame("sizable", true, true, true, false);
        let main = owner.is_none();
        let over = owner;
        unsafe {
            // Inside an MDI container when show_mdi_child asked; a window of its own otherwise.
            let mdi_frame = phai_ui::mdi::take_next();
            let hwnd = match mdi_frame {
                Some(frame) => phai_ui::mdi::create_child(frame, &class, &title, style),
                None => wm::CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), style, wm::CW_USEDEFAULT, wm::CW_USEDEFAULT, 100, 100, owner, Some(Self::menu()), Some(win::instance()), None).unwrap_or_default(),
            };
            let ui = Self::build(hwnd);
            let mut host = Box::new(Host { ui, events, main });
            host.events.loaded(&host.ui);
            let shown = win::visible_flag(host.ui.pages.hwnd());
            host.ui.show_page(if shown { host.ui.pages.selected_index() } else { usize::MAX });
            win::set_state(hwnd, host);
            win::theme_frame(hwnd);
            let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;
            let ex = wm::GetWindowLongW(hwnd, wm::GWL_EXSTYLE) as u32;
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 640), bottom: win::px(hwnd, 594) };
            let _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, wm::WINDOW_STYLE(style), true, wm::WINDOW_EX_STYLE(ex), win::dpi(hwnd) as u32);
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
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ledger/main_window.phf")));
            hwnd
        }
    }

    fn menu() -> wm::HMENU {
        unsafe {
            let bar = wm::CreateMenu().unwrap_or_default();
            let m1 = wm::CreatePopupMenu().unwrap_or_default();
            let s = wide(&format!("{}{}", t("เพ\u{e34}\u{e48}มรายการ..."), "\tCtrl+N"));
            let _ = wm::AppendMenuW(m1, wm::MF_STRING, ID_ADD_ENTRY as usize, PCWSTR(s.as_ptr()));
            let s = wide(&format!("{}{}", t("เป\u{e34}ด..."), "\tCtrl+O"));
            let _ = wm::AppendMenuW(m1, wm::MF_STRING, ID_IMPORT_CLICKED as usize, PCWSTR(s.as_ptr()));
            let s = wide(&format!("{}{}", t("ส\u{e48}งออก..."), "\tCtrl+E"));
            let _ = wm::AppendMenuW(m1, wm::MF_STRING, ID_EXPORT_CLICKED as usize, PCWSTR(s.as_ptr()));
            let s = wide(t("เล\u{e37}อกโฟลเดอร\u{e4c}..."));
            let _ = wm::AppendMenuW(m1, wm::MF_STRING, ID_FOLDER_CLICKED as usize, PCWSTR(s.as_ptr()));
            let _ = wm::AppendMenuW(m1, wm::MF_SEPARATOR, 0, None);
            let s = wide(t("ออก"));
            let _ = wm::AppendMenuW(m1, wm::MF_STRING, ID_EXIT_CLICKED as usize, PCWSTR(s.as_ptr()));
            let s = wide(t("&แฟ\u{e49}ม"));
            let _ = wm::AppendMenuW(bar, wm::MF_POPUP, m1.0 as usize, PCWSTR(s.as_ptr()));
            let m2 = wm::CreatePopupMenu().unwrap_or_default();
            let s = wide(t("แถบสถานะ"));
            let _ = wm::AppendMenuW(m2, wm::MF_STRING | wm::MF_CHECKED, ID_STATUS_TOGGLED as usize, PCWSTR(s.as_ptr()));
            let m3 = wm::CreatePopupMenu().unwrap_or_default();
            let s = wide(t("ไทย"));
            let _ = wm::AppendMenuW(m3, wm::MF_STRING, ID_THAI_CLICKED as usize, PCWSTR(s.as_ptr()));
            let s = wide(t("English"));
            let _ = wm::AppendMenuW(m3, wm::MF_STRING, ID_ENGLISH_CLICKED as usize, PCWSTR(s.as_ptr()));
            let s = wide(t("ภาษา"));
            let _ = wm::AppendMenuW(m2, wm::MF_POPUP, m3.0 as usize, PCWSTR(s.as_ptr()));
            let s = wide(t("บ\u{e31}ญช\u{e35}ด\u{e49}านซ\u{e49}าย"));
            let _ = wm::AppendMenuW(m2, wm::MF_STRING | wm::MF_CHECKED, ID_ACCOUNTS_TOGGLED as usize, PCWSTR(s.as_ptr()));
            let s = wide(t("ม\u{e38}มมอง"));
            let _ = wm::AppendMenuW(bar, wm::MF_POPUP, m2.0 as usize, PCWSTR(s.as_ptr()));
            bar
        }
    }

    fn toolbar_items() -> Vec<(i32, &'static str, u16)> {
        vec![
            (ID_IMPORT_CLICKED, t("เป\u{e34}ด"), phai_ui::icon::glyph::OPEN),
            (ID_EXPORT_CLICKED, t("ส\u{e48}งออก"), phai_ui::icon::glyph::SAVE),
            (ID_PRINT_CLICKED, t("พ\u{e34}มพ\u{e4c}"), phai_ui::icon::glyph::PRINT),
            (ID_STATUS_TOGGLED, t("แถบสถานะ"), phai_ui::icon::glyph::STATUS),
        ]
    }

    fn build(hwnd: HWND) -> MainWindowUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((640, 594));
        let toolbar = win::toolbar(hwnd, ID_TOOLBAR, &Self::toolbar_items());
        layout.add(toolbar, Item { bounds: Rect::new(0, 0, 0, win::TOOLBAR_HEIGHT), dock: Dock::Top, anchor: Anchor::default() });
        phai_ui::form::set_item_enabled(hwnd, Some(toolbar), ID_PRINT_CLICKED, false);
        win::toolbar_toggle_style(toolbar, ID_STATUS_TOGGLED);
        phai_ui::form::set_item_checked(hwnd, Some(toolbar), ID_STATUS_TOGGLED, true);
        let pages = controls::tabs(hwnd, CONTROL_PAGES, font, &[t("บ\u{e31}ญช\u{e35}"), t("ต\u{e31}\u{e49}งค\u{e48}า")]);
        win::set_css(pages, "", "pages");
        layout.add(pages, Item { bounds: Rect::new(8, 42, 544, 300), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let balance = win::label(hwnd, t("ยอดคงเหล\u{e37}อ 0 บาท"), CONTROL_BALANCE, font);
        win::set_css(balance, "", "balance");
        layout.add(balance, Item { bounds: Rect::new(24, 82, 300, 28), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let deposit = win::button(hwnd, t("ฝาก 100"), CONTROL_DEPOSIT, font, false);
        win::set_css(deposit, "primary", "deposit");
        layout.add(deposit, Item { bounds: Rect::new(24, 118, 120, 34), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let deposit_menu = hwnd;
        let dark = win::checkbox(hwnd, t("ธ\u{e35}มม\u{e37}ด"), CONTROL_DARK, font, false);
        win::set_css(dark, "", "dark");
        win::show_on_page(dark, false);
        layout.add(dark, Item { bounds: Rect::new(24, 82, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let account = win::label(hwnd, t("บ\u{e31}ญช\u{e35}หล\u{e31}ก"), CONTROL_ACCOUNT, font);
        win::set_css(account, "", "account");
        win::show_on_page(account, false);
        layout.add(account, Item { bounds: Rect::new(24, 118, 300, 28), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let rename = win::button(hwnd, t("เปล\u{e35}\u{e48}ยนช\u{e37}\u{e48}อ"), CONTROL_RENAME, font, false);
        win::set_css(rename, "", "rename");
        win::show_on_page(rename, false);
        layout.add(rename, Item { bounds: Rect::new(24, 154, 140, 34), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let settings = win::button(hwnd, t("ต\u{e31}\u{e49}งค\u{e48}า"), CONTROL_SETTINGS, font, false);
        win::set_css(settings, "", "settings");
        layout.add(settings, Item { bounds: Rect::new(8, 350, 140, 34), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let halves = phai_ui::split::split(hwnd, CONTROL_HALVES, true, 180);
        win::set_css(halves, "", "halves");
        layout.add(halves, Item { bounds: Rect::new(8, 392, 624, 168), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        let accounts = { let h = win::tree(hwnd, CONTROL_ACCOUNTS, font); win::tree_items(h, &["บ\u{e31}ญช\u{e35}ธนาคาร", "  ออมทร\u{e31}พย\u{e4c}", "  กระแสรายว\u{e31}น", "บ\u{e31}ตร", "  บ\u{e31}ตรเครด\u{e34}ต"]); h };
        win::set_css(accounts, "", "accounts");
        phai_ui::props::expand_all(accounts, true);
        layout.add(accounts, Item { bounds: Rect::new(8, 392, 180, 168), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let entries = phai_ui::grid::grid(hwnd, CONTROL_ENTRIES, font, &[(t("รายการ"), 160), (t("ว\u{e31}นท\u{e35}\u{e48}"), 110), (t("จำนวน"), 110)]);
        win::set_css(entries, "", "entries");
        phai_ui::grid::set_column(entries, 1, phai_ui::grid::Column { read_only: true, ..phai_ui::grid::Column::new() });
        phai_ui::grid::set_column(entries, 2, phai_ui::grid::Column { align: phai_ui::grid::Align::Right, format: "n2".to_string(), ..phai_ui::grid::Column::new() });
        layout.add(entries, Item { bounds: Rect::new(192, 392, 440, 168), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let status = controls::status_bar(hwnd, CONTROL_STATUS, font);
        win::set_css(status, "", "status");
        controls::status_text(status, 0, t("พร\u{e49}อม"));
        layout.add(status, Item { bounds: Rect::new(0, 0, 0, unscale(controls::status_height(status), dpi)), dock: Dock::Bottom, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        layout.add_split(halves, &[accounts], &[entries]);
        MainWindowUi {
            hwnd,
            font,
            toolbar,
            pages: phai_ui::ctl::TabControl(pages),
            balance: phai_ui::ctl::Label(balance),
            deposit: phai_ui::ctl::Button(deposit),
            deposit_menu: phai_ui::ctl::ContextMenu(deposit_menu),
            dark: phai_ui::ctl::CheckBox(dark),
            account: phai_ui::ctl::Label(account),
            rename: phai_ui::ctl::Button(rename),
            settings: phai_ui::ctl::Button(settings),
            halves: phai_ui::ctl::SplitContainer(halves),
            accounts: phai_ui::ctl::TreeView(accounts),
            entries: phai_ui::ctl::Grid(entries),
            status: phai_ui::ctl::StatusBar(status),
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

    fn item_id(item: &str) -> i32 {
        match item { "add_entry" => ID_ADD_ENTRY, "import_clicked" => ID_IMPORT_CLICKED, "export_clicked" => ID_EXPORT_CLICKED, "folder_clicked" => ID_FOLDER_CLICKED, "exit_clicked" => ID_EXIT_CLICKED, "status_toggled" => ID_STATUS_TOGGLED, "thai_clicked" => ID_THAI_CLICKED, "english_clicked" => ID_ENGLISH_CLICKED, "accounts_toggled" => ID_ACCOUNTS_TOGGLED, "print_clicked" => ID_PRINT_CLICKED, _ => 0 }
    }

    /// Whether menu item (or toolbar button) `item` is ticked - its id in the form.
    pub fn item_checked(&self, item: &str) -> bool {
        phai_ui::form::item_checked(self.hwnd, Some(self.toolbar), Self::item_id(item))
    }

    /// Ticks menu item (and toolbar button) `item`, or takes the tick away - Checked.
    pub fn set_item_checked(&self, item: &str, on: bool) {
        phai_ui::form::set_item_checked(self.hwnd, Some(self.toolbar), Self::item_id(item), on)
    }

    /// Menu bar item `item`'s words now `text`, its shortcut kept - Text. (A relabel makes the menu
    /// again from the form: set it again after one.)
    pub fn set_item_text(&self, item: &str, text: &str) {
        phai_ui::form::set_item_text(self.hwnd, Self::item_id(item), text)
    }

    /// Menu item (and toolbar button) `item` usable or greyed - Enabled.
    pub fn set_item_enabled(&self, item: &str, on: bool) {
        phai_ui::form::set_item_enabled(self.hwnd, Some(self.toolbar), Self::item_id(item), on)
    }

    fn toolbar_handle(&self) -> isize {
        self.toolbar.0 as isize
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

    /// Context menu item `item` (its name in the form) shown, or left out the next time its menu opens - Visible. A separator
    /// left at an end of the menu, or beside another, goes too.
    pub fn set_menu_item_visible(&self, item: &str, on: bool) {
        phai_ui::popup::set_visible(self.hwnd, item, on)
    }

    /// Whether context menu item `item` is visible: as the program set it, or as the form has it.
    pub fn menu_item_visible(&self, item: &str) -> bool {
        phai_ui::popup::visible(self.hwnd, item, !matches!(item, "secret"))
    }

    /// Context menu item `item` (its name in the form) ticked or not - Checked.
    pub fn set_menu_item_checked(&self, item: &str, on: bool) {
        phai_ui::popup::set_checked(self.hwnd, item, on)
    }

    /// Whether context menu item `item` is checked: as the program set it, or as the form has it.
    pub fn menu_item_checked(&self, item: &str) -> bool {
        phai_ui::popup::checked(self.hwnd, item, false)
    }

    /// Context menu item `item` (its name in the form) usable or greyed - Enabled.
    pub fn set_menu_item_enabled(&self, item: &str, on: bool) {
        phai_ui::popup::set_enabled(self.hwnd, item, on)
    }

    /// Whether context menu item `item` is enabled: as the program set it, or as the form has it.
    pub fn menu_item_enabled(&self, item: &str) -> bool {
        phai_ui::popup::enabled(self.hwnd, item, !false)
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

    /// From any thread: `f` runs on the window's thread with the program's MainWindow and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: MainWindowEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &MainWindowUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<MainWindowUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: MainWindowEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &MainWindowUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<MainWindowUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"));
        unsafe {
            let old = wm::GetMenu(self.hwnd);
            let _ = wm::SetMenu(self.hwnd, Some(Self::menu()));
            let _ = wm::DestroyMenu(old);
        }
        win::set_toolbar(self.toolbar, &Self::toolbar_items());
        controls::tabs_relabel(self.pages.hwnd(), &[t("บ\u{e31}ญช\u{e35}"), t("ต\u{e31}\u{e49}งค\u{e48}า")]);
        win::set_text(self.balance, t("ยอดคงเหล\u{e37}อ 0 บาท"));
        win::set_text(self.deposit, t("ฝาก 100"));
        win::set_text(self.dark, t("ธ\u{e35}มม\u{e37}ด"));
        win::set_text(self.account, t("บ\u{e31}ญช\u{e35}หล\u{e31}ก"));
        win::set_text(self.rename, t("เปล\u{e35}\u{e48}ยนช\u{e37}\u{e48}อ"));
        win::set_text(self.settings, t("ต\u{e31}\u{e49}งค\u{e48}า"));
        controls::status_text(self.status, 0, t("พร\u{e49}อม"));
    }

    /// Shows the controls of pages's chosen page and hides its others.
    /// Drawn once when all have changed, so the page does not flicker.
    fn show_page(&self, page: usize) {
        win::without_flicker(self.hwnd, || {
            win::show_on_page(self.balance, page == 0);
            win::show_on_page(self.deposit, page == 0);
            win::show_on_page(self.dark, page == 1);
            win::show_on_page(self.account, page == 1);
            win::show_on_page(self.rename, page == 1);
        });
    }
}

extern "system" fn proc_<E: MainWindowEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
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
                ID_ADD_ENTRY => events.add_entry(ui),
                ID_IMPORT_CLICKED => events.import_clicked(ui),
                ID_EXPORT_CLICKED => events.export_clicked(ui),
                ID_FOLDER_CLICKED => events.folder_clicked(ui),
                ID_EXIT_CLICKED => events.exit_clicked(ui),
                ID_STATUS_TOGGLED => { phai_ui::form::toggle_item(hwnd, Some(ui.toolbar), ID_STATUS_TOGGLED, l.0 != 0 && l.0 == ui.toolbar_handle()); events.status_toggled(ui); }
                ID_THAI_CLICKED => events.thai_clicked(ui),
                ID_ENGLISH_CLICKED => events.english_clicked(ui),
                ID_ACCOUNTS_TOGGLED => { phai_ui::form::toggle_item(hwnd, Some(ui.toolbar), ID_ACCOUNTS_TOGGLED, l.0 != 0 && l.0 == ui.toolbar_handle()); events.accounts_toggled(ui); }
                ID_PRINT_CLICKED => events.print_clicked(ui),
                ID_DEPOSIT_500 => events.deposit_500(ui),
                ID_UNDO_DEPOSIT => events.undo_deposit(ui),
                ID_SECRET => events.secret(ui),
                CONTROL_PAGES => { ui.show_page(code as usize); events.page_changed(ui); }
                CONTROL_DEPOSIT if code == 0 => events.deposit_clicked(ui),
                CONTROL_RENAME if code == 0 => events.rename_clicked(ui),
                CONTROL_SETTINGS if code == 0 => events.settings_clicked(ui),
                CONTROL_ENTRIES if code == 0x0300 => events.entry_edited(ui), // EN_CHANGE, win::VALUE_CHANGED
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_CONTEXTMENU => {
            let from = w.0 as isize;
            let (x, y) = (win::loword(l.0 as usize) as i16 as i32, win::hiword(l.0 as usize) as i16 as i32);
            if from == host.ui.deposit.hwnd().0 as isize {
                host.events.deposit_menu_opening(&host.ui);
                phai_ui::popup::show(hwnd, x, y, &vec![phai_ui::popup::Item { name: "deposit_500", id: ID_DEPOSIT_500, label: t("ฝาก 500"), ..Default::default() }, phai_ui::popup::Item::separator(), phai_ui::popup::Item { name: "undo_deposit", id: ID_UNDO_DEPOSIT, label: t("ถอนค\u{e37}น"), ..Default::default() }, phai_ui::popup::Item { name: "secret", id: ID_SECRET, label: t("ล\u{e31}บ"), hidden: true, ..Default::default() }]);
                return LRESULT(0);
            }
            win::def(hwnd, msg, w, l)
        }
        wm::WM_NOTIFY => {
            use windows::Win32::UI::Controls as cc;
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            let Host { ui, events, .. } = host;
            if hdr.idFrom == CONTROL_ACCOUNTS as usize && hdr.code == (-451i32) as u32 { // TVN_SELCHANGEDW
                events.account_chosen(ui);
            }
            if hdr.idFrom == CONTROL_ENTRIES as usize && hdr.code == cc::LVN_ITEMCHANGED {
                let it = unsafe { &*(l.0 as *const cc::NMLISTVIEW) };
                if it.uNewState & cc::LVIS_SELECTED.0 != 0 && it.uOldState & cc::LVIS_SELECTED.0 == 0 {
                    events.entry_chosen(ui);
                }
            }
            win::def(hwnd, msg, w, l)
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
            phai_ui::popup::forget(hwnd);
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
