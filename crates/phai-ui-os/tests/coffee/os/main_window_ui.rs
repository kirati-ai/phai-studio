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
    "ส\u{e31}\u{e48}งกาแฟ",
    "สว\u{e31}สด\u{e35} เล\u{e37}อกกาแฟของค\u{e38}ณ",
    "ช\u{e37}\u{e48}อของค\u{e38}ณ",
    "ลาเต\u{e49}",
    "คาป\u{e39}ช\u{e34}โน\u{e48}",
    "อเมร\u{e34}กาโน\u{e48}",
    "เล\u{e47}ก",
    "กลาง",
    "ใหญ\u{e48}",
    "ร\u{e49}อน",
    "เย\u{e47}น",
    "หวานน\u{e49}อย",
    "ส\u{e31}\u{e48}งเลย",
    "ล\u{e49}าง",
    "พร\u{e49}อม",
];

/// The window and every control in it, by the ids the form gives them.
pub struct MainWindowUi {
    pub hwnd: HWND,
    area: HWND,
    pub hello: phai_ui::ctl::Label,
    pub name: phai_ui::ctl::TextBox,
    pub drink: phai_ui::ctl::ComboBox,
    pub size: phai_ui::ctl::ListBox,
    pub hot: phai_ui::ctl::RadioButton,
    pub iced: phai_ui::ctl::RadioButton,
    pub sweet: phai_ui::ctl::CheckBox,
    pub brew: phai_ui::ctl::ProgressBar,
    pub order: phai_ui::ctl::Button,
    pub clear: phai_ui::ctl::Button,
    pub tick: phai_ui::ctl::Timer,
    pub status: phai_ui::ctl::StatusBar,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait MainWindowEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &MainWindowUi) {}
    fn drink_changed(&mut self, ui: &MainWindowUi) {}
    fn sweet_clicked(&mut self, ui: &MainWindowUi) {}
    fn order_clicked(&mut self, ui: &MainWindowUi) {}
    fn clear_clicked(&mut self, ui: &MainWindowUi) {}
    fn brewing(&mut self, ui: &MainWindowUi) {}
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
        form::message_box(self.hwnd, text, &t("ส\u{e31}\u{e48}งกาแฟ"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("ส\u{e31}\u{e48}งกาแฟ"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
        form::set_title(self.hwnd, t("ส\u{e31}\u{e48}งกาแฟ"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.hello.hwnd()), t("สว\u{e31}สด\u{e35} เล\u{e37}อกกาแฟของค\u{e38}ณ"));
        form::set_placeholder(self.name.hwnd(), t("ช\u{e37}\u{e48}อของค\u{e38}ณ"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.hot.hwnd()), t("ร\u{e49}อน"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.iced.hwnd()), t("เย\u{e47}น"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.sweet.hwnd()), t("หวานน\u{e49}อย"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.order.hwnd()), t("ส\u{e31}\u{e48}งเลย"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.clear.hwnd()), t("ล\u{e49}าง"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.status.hwnd()), t("พร\u{e49}อม"));
    }

    fn make<E: MainWindowEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: MainWindowEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("MainWindow", t("ส\u{e31}\u{e48}งกาแฟ"), (420, 420), main);
        form::stack_when_narrow(area);
        let hello = form::control(area, "label", "hello", "", t("สว\u{e31}สด\u{e35} เล\u{e37}อกกาแฟของค\u{e38}ณ"), Place { x: 16, y: 12, w: 388, h: 28, anchor: "", dock: "none", within: (420, 420), phone: "read" });
        let name = form::control(area, "edit", "name", "", "", Place { x: 16, y: 48, w: 388, h: 36, anchor: "left top right", dock: "none", within: (420, 420), phone: "read" });
        form::set_placeholder(name, t("ช\u{e37}\u{e48}อของค\u{e38}ณ"));
        let drink = form::control(area, "combo", "drink", "", "", Place { x: 16, y: 92, w: 190, h: 36, anchor: "", dock: "none", within: (420, 420), phone: "read" });
        form::set_items(drink, &[t("ลาเต\u{e49}"), t("คาป\u{e39}ช\u{e34}โน\u{e48}"), t("อเมร\u{e34}กาโน\u{e48}")]);
        let size = form::control(area, "listbox", "size", "", "", Place { x: 214, y: 92, w: 190, h: 110, anchor: "", dock: "none", within: (420, 420), phone: "read" });
        form::set_items(size, &[t("เล\u{e47}ก"), t("กลาง"), t("ใหญ\u{e48}")]);
        let hot = form::control(area, "radio", "hot", "", t("ร\u{e49}อน"), Place { x: 16, y: 140, w: 90, h: 26, anchor: "", dock: "none", within: (420, 420), phone: "read" });
        form::set_radio_group(hot, "MainWindow", 1);
        form::set_checked(hot, true);
        let iced = form::control(area, "radio", "iced", "", t("เย\u{e47}น"), Place { x: 110, y: 140, w: 90, h: 26, anchor: "", dock: "none", within: (420, 420), phone: "read" });
        form::set_radio_group(iced, "MainWindow", 1);
        let sweet = form::control(area, "checkbox", "sweet", "", t("หวานน\u{e49}อย"), Place { x: 16, y: 176, w: 190, h: 26, anchor: "", dock: "none", within: (420, 420), phone: "read" });
        let brew = form::control(area, "progress", "brew", "", "", Place { x: 16, y: 214, w: 388, h: 18, anchor: "left top right", dock: "none", within: (420, 420), phone: "read" });
        phai_ui::ctl::ProgressBar(brew).set_value(0);
        let order = form::control(area, "button", "order", "primary", t("ส\u{e31}\u{e48}งเลย"), Place { x: 16, y: 244, w: 388, h: 44, anchor: "left right top", dock: "none", within: (420, 420), phone: "read" });
        let clear = form::control(area, "button", "clear", "", t("ล\u{e49}าง"), Place { x: 16, y: 296, w: 388, h: 40, anchor: "left right top", dock: "none", within: (420, 420), phone: "read" });
        let tick = form::control(area, "timer", "tick", "", "", Place { x: 0, y: 0, w: 0, h: 0, anchor: "", dock: "none", within: (420, 420), phone: "read" });
        phai_ui::ctl::Control::set_enabled(phai_ui::ctl::Label(tick), false);
        let status = form::control(area, "statusbar", "status", "", t("พร\u{e49}อม"), Place { x: 0, y: 0, w: 0, h: 26, anchor: "", dock: "bottom", within: (420, 420), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let tick = form::timer(100, false, call(&me, |e: &mut E, ui: &MainWindowUi| e.brewing(ui)));
        let ui = MainWindowUi {
            hwnd,
            area,
            hello: phai_ui::ctl::Label(hello),
            name: phai_ui::ctl::TextBox(name),
            drink: phai_ui::ctl::ComboBox(drink),
            size: phai_ui::ctl::ListBox(size),
            hot: phai_ui::ctl::RadioButton(hot),
            iced: phai_ui::ctl::RadioButton(iced),
            sweet: phai_ui::ctl::CheckBox(sweet),
            brew: phai_ui::ctl::ProgressBar(brew),
            order: phai_ui::ctl::Button(order),
            clear: phai_ui::ctl::Button(clear),
            tick,
            status: phai_ui::ctl::StatusBar(status),
        };
        form::on(ui.drink.hwnd(), "change", call(&me, |e: &mut E, ui: &MainWindowUi| e.drink_changed(ui)));
        form::on(ui.sweet.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.sweet_clicked(ui)));
        form::on(ui.order.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.order_clicked(ui)));
        form::on(ui.clear.hwnd(), "click", call(&me, |e: &mut E, ui: &MainWindowUi| e.clear_clicked(ui)));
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
