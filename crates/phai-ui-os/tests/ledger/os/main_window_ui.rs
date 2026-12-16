// Made by Phai Studio from main_window.phf for Linux - do not change this file; change the form.
// The same MainWindowUi and MainWindowEvents as main_window_ui.rs, drawn by Phai (phai-ui-os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "สม\u{e38}ดบ\u{e31}ญช\u{e35}",
    "บ\u{e31}ญช\u{e35}",
    "ต\u{e31}\u{e49}งค\u{e48}า",
    "ยอดคงเหล\u{e37}อ 0 บาท",
    "ฝาก 100",
    "ธ\u{e35}มม\u{e37}ด",
    "พร\u{e49}อม",
];

/// The window and every control in it, by the ids the form gives them.
pub struct MainWindowUi {
    pub hwnd: HWND,
    area: HWND,
    pub pages: phai_ui::ctl::TabControl,
    pub balance: phai_ui::ctl::Label,
    pub deposit: phai_ui::ctl::Button,
    pub dark: phai_ui::ctl::CheckBox,
    pub settings: phai_ui::ctl::Button,
    pub status: phai_ui::ctl::StatusBar,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait MainWindowEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &MainWindowUi) {}
    fn page_changed(&mut self, ui: &MainWindowUi) {}
    fn deposit_clicked(&mut self, ui: &MainWindowUi) {}
    fn settings_clicked(&mut self, ui: &MainWindowUi) {}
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

impl MainWindowUi {
    /// Runs the window until it closes.
    pub fn run<E: MainWindowEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: MainWindowEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window over the page - as `Show()`.
    pub fn show<E: MainWindowEvents + 'static>(_owner: HWND, events: E) -> HWND {
        Self::make(false, events)
    }

    /// Shows this window over the page. A page cannot wait for it: the answer is `None`
    /// at once, and the window's own buttons do the work.
    pub fn show_dialog<E: MainWindowEvents + 'static>(_owner: HWND, events: E) -> form::DialogResult {
        Self::make(false, events);
        form::DialogResult::None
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
        None
    }

    pub fn save_file(&self, filter: &str, name: &str) -> Option<std::path::PathBuf> {
        None
    }

    pub fn choose_folder(&self) -> Option<std::path::PathBuf> {
        None
    }

    pub fn alert(&self, text: &str) {
        form::message_box(self.hwnd, text, &t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
    }

    fn make<E: MainWindowEvents + 'static>(main: bool, events: E) -> HWND {
        form::start();
        let (hwnd, area) = form::window("MainWindow", t("สม\u{e38}ดบ\u{e31}ญช\u{e35}"), (560, 400), main);
        form::stack_when_narrow(area);
        let pages = form::control(area, "tabs", "pages", "", "", Place { x: 8, y: 8, w: 544, h: 300, anchor: "left top right bottom", dock: "none", within: (560, 400), phone: "read" });
        form::set_tabs(pages, area, &[t("บ\u{e31}ญช\u{e35}"), t("ต\u{e31}\u{e49}งค\u{e48}า")]);
        let balance = form::control(area, "label", "balance", "", t("ยอดคงเหล\u{e37}อ 0 บาท"), Place { x: 24, y: 48, w: 300, h: 28, anchor: "", dock: "none", within: (560, 400), phone: "read" });
        form::set_page(balance, "pages", 0);
        let deposit = form::control(area, "button", "deposit", "primary", t("ฝาก 100"), Place { x: 24, y: 84, w: 120, h: 34, anchor: "", dock: "none", within: (560, 400), phone: "read" });
        form::set_page(deposit, "pages", 0);
        let dark = form::control(area, "checkbox", "dark", "", t("ธ\u{e35}มม\u{e37}ด"), Place { x: 24, y: 48, w: 200, h: 26, anchor: "", dock: "none", within: (560, 400), phone: "read" });
        form::set_page(dark, "pages", 1);
        let settings = form::control(area, "button", "settings", "", t("ต\u{e31}\u{e49}งค\u{e48}า"), Place { x: 8, y: 316, w: 140, h: 34, anchor: "left bottom", dock: "none", within: (560, 400), phone: "read" });
        let status = form::control(area, "statusbar", "status", "", t("พร\u{e49}อม"), Place { x: 0, y: 0, w: 0, h: 26, anchor: "", dock: "bottom", within: (560, 400), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = MainWindowUi {
            hwnd,
            area,
            pages: phai_ui::ctl::TabControl(pages),
            balance: phai_ui::ctl::Label(balance),
            deposit: phai_ui::ctl::Button(deposit),
            dark: phai_ui::ctl::CheckBox(dark),
            settings: phai_ui::ctl::Button(settings),
            status: phai_ui::ctl::StatusBar(status),
        };
        form::on(ui.pages.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.page_changed(ui)));
        form::on(ui.deposit.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.deposit_clicked(ui)));
        form::on(ui.settings.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.settings_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        {
            let mut h = host.borrow_mut();
            let Host { ui, events } = &mut *h;
            events.loaded(ui);
        }
        // The page keeps the window's program as long as it is open.
        std::mem::forget(host);
        hwnd
    }
}
