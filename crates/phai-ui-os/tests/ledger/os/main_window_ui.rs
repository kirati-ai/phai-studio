// Made by Phai Studio from main_window.phf for Linux - do not change this file; change the form.
// The same MainWindowUi and MainWindowEvents as main_window_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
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

/// The window and every control in it, by the ids the form gives them.
pub struct MainWindowUi {
    pub hwnd: HWND,
    area: HWND,
    pub toolbar: HWND,
    pub pages: phai_ui::ctl::TabControl,
    pub balance: phai_ui::ctl::Label,
    pub deposit: phai_ui::ctl::Button,
    pub deposit_menu: phai_ui::ctl::ContextMenu,
    pub dark: phai_ui::ctl::CheckBox,
    pub account: phai_ui::ctl::Label,
    pub rename: phai_ui::ctl::Button,
    pub settings: phai_ui::ctl::Button,
    pub halves: phai_ui::ctl::SplitContainer,
    pub accounts: phai_ui::ctl::TreeView,
    pub entries: phai_ui::ctl::Grid,
    pub status: phai_ui::ctl::StatusBar,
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
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: MainWindowEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &MainWindowUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: MainWindowEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &MainWindowUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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

/// A menu item or toolbar button chosen: its method.
fn chosen<E: MainWindowEvents + 'static>(me: &Me<E>) -> impl FnMut(&String) + 'static {
    call_with(me, |e: &mut E, ui: &MainWindowUi, id: &String| match id.as_str() {
        "add_entry" => e.add_entry(ui),
        "import_clicked" => e.import_clicked(ui),
        "export_clicked" => e.export_clicked(ui),
        "folder_clicked" => e.folder_clicked(ui),
        "exit_clicked" => e.exit_clicked(ui),
        "status_toggled" => e.status_toggled(ui),
        "thai_clicked" => e.thai_clicked(ui),
        "english_clicked" => e.english_clicked(ui),
        "accounts_toggled" => e.accounts_toggled(ui),
        "print_clicked" => e.print_clicked(ui),
        "deposit_500" => e.deposit_500(ui),
        "undo_deposit" => e.undo_deposit(ui),
        "secret" => e.secret(ui),
        _ => {}
    })
}

impl MainWindowUi {
    /// Whether menu item (or toolbar button) `item` is ticked - its id in the form.
    pub fn item_checked(&self, item: &str) -> bool {
        phai_ui::menu::item_checked(self.hwnd, item)
    }

    /// Ticks menu item (and toolbar button) `item`, or takes the tick away - Checked.
    pub fn set_item_checked(&self, item: &str, on: bool) {
        phai_ui::menu::set_item_checked(self.hwnd, item, on)
    }

    /// Menu item (and toolbar button) `item` usable or greyed - Enabled.
    pub fn set_item_enabled(&self, item: &str, on: bool) {
        phai_ui::menu::set_item_enabled(self.hwnd, item, on)
    }

    /// Context menu item `item` visible or not, the next time its menu opens.
    pub fn set_menu_item_visible(&self, item: &str, on: bool) {
        phai_ui::popup::set_visible(self.hwnd, item, on)
    }

    /// Whether context menu item `item` is visible.
    pub fn menu_item_visible(&self, item: &str) -> bool {
        phai_ui::popup::visible(self.hwnd, item, !matches!(item, "secret"))
    }

    /// Context menu item `item` checked or not, the next time its menu opens.
    pub fn set_menu_item_checked(&self, item: &str, on: bool) {
        phai_ui::popup::set_checked(self.hwnd, item, on)
    }

    /// Whether context menu item `item` is checked.
    pub fn menu_item_checked(&self, item: &str) -> bool {
        phai_ui::popup::checked(self.hwnd, item, false)
    }

    /// Context menu item `item` enabled or not, the next time its menu opens.
    pub fn set_menu_item_enabled(&self, item: &str, on: bool) {
        phai_ui::popup::set_enabled(self.hwnd, item, on)
    }

    /// Whether context menu item `item` is enabled.
    pub fn menu_item_enabled(&self, item: &str) -> bool {
        phai_ui::popup::enabled(self.hwnd, item, !false)
    }

    /// Runs the window until it closes.
    pub fn run<E: MainWindowEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: MainWindowEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: MainWindowEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: MainWindowEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: MainWindowEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
    }

    /// The words in the window's title bar.
    pub fn title(&self) -> String {
        form::title(self.hwnd)
    }

    /// Changes the words in the window's title bar.
    pub fn set_title(&self, s: &str) {
        form::set_title(self.hwnd, s)
    }

    /// Changes the words of menu item (and toolbar button) `item`.
    pub fn set_item_text(&self, item: &str, text: &str) {
        phai_ui::menu::set_item_text(self.hwnd, item, text)
    }

    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].
    pub fn invoker(&self) -> phai_ui::invoke::Invoker {
        phai_ui::invoke::Invoker::new(self.hwnd)
    }

    /// From any thread: `f` runs on the window's thread with the program and the controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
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

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"));
        form::set_tab_names(self.pages.hwnd(), &[t("บ\u{e31}ญช\u{e35}"), t("ต\u{e31}\u{e49}งค\u{e48}า")]);
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.balance.hwnd()), t("ยอดคงเหล\u{e37}อ 0 บาท"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.deposit.hwnd()), t("ฝาก 100"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.dark.hwnd()), t("ธ\u{e35}มม\u{e37}ด"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.account.hwnd()), t("บ\u{e31}ญช\u{e35}หล\u{e31}ก"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.rename.hwnd()), t("เปล\u{e35}\u{e48}ยนช\u{e37}\u{e48}อ"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.settings.hwnd()), t("ต\u{e31}\u{e49}งค\u{e48}า"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.status.hwnd()), t("พร\u{e49}อม"));
    }

    /// pages and its chosen page shown - or it and every page of it hidden.
    pub fn show_tabs_pages(&self, on: bool) {
        phai_ui::ctl::Control::set_visible(self.pages, on)
    }

    fn make<E: MainWindowEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: MainWindowEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("MainWindow", t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"), (640, 594), main);
        form::stack_when_narrow(area);
        let pages = form::control(area, "tabs", "pages", "", "", Place { x: 8, y: 42, w: 544, h: 300, anchor: "left top right bottom", dock: "none", within: (640, 594), phone: "read" });
        form::set_tabs(pages, area, &[t("บ\u{e31}ญช\u{e35}"), t("ต\u{e31}\u{e49}งค\u{e48}า")]);
        let balance = form::control(area, "label", "balance", "", t("ยอดคงเหล\u{e37}อ 0 บาท"), Place { x: 24, y: 82, w: 300, h: 28, anchor: "", dock: "none", within: (640, 594), phone: "read" });
        form::set_page(balance, "pages", 0);
        let deposit = form::control(area, "button", "deposit", "primary", t("ฝาก 100"), Place { x: 24, y: 118, w: 120, h: 34, anchor: "", dock: "none", within: (640, 594), phone: "read" });
        form::set_page(deposit, "pages", 0);
        let deposit_menu = HWND::default();
        let dark = form::control(area, "checkbox", "dark", "", t("ธ\u{e35}มม\u{e37}ด"), Place { x: 24, y: 82, w: 200, h: 26, anchor: "", dock: "none", within: (640, 594), phone: "read" });
        form::set_page(dark, "pages", 1);
        let account = form::control(area, "label", "account", "", t("บ\u{e31}ญช\u{e35}หล\u{e31}ก"), Place { x: 24, y: 118, w: 300, h: 28, anchor: "", dock: "none", within: (640, 594), phone: "read" });
        form::set_page(account, "pages", 1);
        let rename = form::control(area, "button", "rename", "", t("เปล\u{e35}\u{e48}ยนช\u{e37}\u{e48}อ"), Place { x: 24, y: 154, w: 140, h: 34, anchor: "", dock: "none", within: (640, 594), phone: "read" });
        form::set_page(rename, "pages", 1);
        let settings = form::control(area, "button", "settings", "", t("ต\u{e31}\u{e49}งค\u{e48}า"), Place { x: 8, y: 350, w: 140, h: 34, anchor: "left bottom", dock: "none", within: (640, 594), phone: "read" });
        let halves = form::control(area, "split", "halves", "", "", Place { x: 8, y: 392, w: 624, h: 168, anchor: "left right bottom", dock: "none", within: (640, 594), phone: "read" });
        form::set_split(halves, true, 180, &["accounts"], &["entries"]);
        let accounts = form::control(area, "tree", "accounts", "", "", Place { x: 8, y: 392, w: 180, h: 168, anchor: "left top right bottom", dock: "none", within: (640, 594), phone: "read" });
        phai_ui::tree::set_lines(accounts, &["บ\u{e31}ญช\u{e35}ธนาคาร", "  ออมทร\u{e31}พย\u{e4c}", "  กระแสรายว\u{e31}น", "บ\u{e31}ตร", "  บ\u{e31}ตรเครด\u{e34}ต"]);
        phai_ui::ctl::TreeView(accounts).expand_all();
        let entries = form::control(area, "grid", "entries", "", "", Place { x: 192, y: 392, w: 440, h: 168, anchor: "left top right bottom", dock: "none", within: (640, 594), phone: "read" });
        form::set_columns(entries, &[(t("รายการ"), 160), (t("ว\u{e31}นท\u{e35}\u{e48}"), 110), (t("จำนวน"), 110)]);
        phai_ui::grid::set_column(entries, 1, phai_ui::grid::Column { read_only: true, ..phai_ui::grid::Column::new() });
        phai_ui::grid::set_column(entries, 2, phai_ui::grid::Column { align: phai_ui::grid::Align::Right, format: "n2".to_string(), ..phai_ui::grid::Column::new() });
        let status = form::control(area, "statusbar", "status", "", t("พร\u{e49}อม"), Place { x: 0, y: 0, w: 0, h: 26, anchor: "", dock: "bottom", within: (640, 594), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let menus = vec![phai_ui::menu::Menu { label: t("&แฟ\u{e49}ม"), items: vec![phai_ui::menu::Item { id: "add_entry", label: t("เพ\u{e34}\u{e48}มรายการ..."), key: "Ctrl+N", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "import_clicked", label: t("เป\u{e34}ด..."), key: "Ctrl+O", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "export_clicked", label: t("ส\u{e48}งออก..."), key: "Ctrl+E", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "folder_clicked", label: t("เล\u{e37}อกโฟลเดอร\u{e4c}..."), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { separator: true, ..Default::default() }, phai_ui::menu::Item { id: "exit_clicked", label: t("ออก"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }] }, phai_ui::menu::Menu { label: t("ม\u{e38}มมอง"), items: vec![phai_ui::menu::Item { id: "status_toggled", label: t("แถบสถานะ"), key: "", glyph: 0, checked: true, check_on_click: true, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "", label: t("ภาษา"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![phai_ui::menu::Item { id: "thai_clicked", label: t("ไทย"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "english_clicked", label: t("English"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }] }, phai_ui::menu::Item { id: "accounts_toggled", label: t("บ\u{e31}ญช\u{e35}ด\u{e49}านซ\u{e49}าย"), key: "", glyph: 0, checked: true, check_on_click: true, disabled: false, hidden: false, separator: false, items: vec![] }] }];
        phai_ui::menu::shortcuts(hwnd, &menus, chosen(&me));
        phai_ui::menu::menu_bar(hwnd, menus, chosen(&me));
        let toolbar = phai_ui::menu::toolbar(hwnd, area, vec![phai_ui::menu::Tool { id: "import_clicked", label: t("เป\u{e34}ด"), glyph: 59621, toggle: false }, phai_ui::menu::Tool { id: "export_clicked", label: t("ส\u{e48}งออก"), glyph: 59214, toggle: false }, phai_ui::menu::Tool { id: "print_clicked", label: t("พ\u{e34}มพ\u{e4c}"), glyph: 59209, toggle: false }, phai_ui::menu::Tool { id: "status_toggled", label: t("แถบสถานะ"), glyph: 59553, toggle: true }], 34, chosen(&me));
        phai_ui::menu::set_item_enabled(hwnd, "print_clicked", false);
        phai_ui::menu::set_item_checked(hwnd, "status_toggled", true);
        let ui = MainWindowUi {
            hwnd,
            area,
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
        };
        form::on(ui.pages.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.page_changed(ui)));
        form::on(ui.deposit.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.deposit_clicked(ui)));
        form::on(ui.rename.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.rename_clicked(ui)));
        form::on(ui.settings.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.settings_clicked(ui)));
        form::on(ui.halves.hwnd(), "change", call(&me, |e: &mut E, ui: &MainWindowUi| e.halves_moved(ui)));
        form::on(ui.accounts.hwnd(), "change", call(&me, |e: &mut E, ui: &MainWindowUi| e.account_chosen(ui)));
        form::on(ui.entries.hwnd(), "input", call(&me, |e: &mut E, ui: &MainWindowUi| e.entry_edited(ui)));
        form::on(ui.entries.hwnd(), "select", call(&me, |e: &mut E, ui: &MainWindowUi| e.entry_chosen(ui)));
        phai_ui::menu::context_menu(hwnd, ui.deposit.hwnd(), vec![phai_ui::menu::Item { id: "deposit_500", label: t("ฝาก 500"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { separator: true, ..Default::default() }, phai_ui::menu::Item { id: "undo_deposit", label: t("ถอนค\u{e37}น"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "secret", label: t("ล\u{e31}บ"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: true, separator: false, items: vec![] }], call(&me, |e: &mut E, ui: &MainWindowUi| e.deposit_menu_opening(ui)), chosen(&me));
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
