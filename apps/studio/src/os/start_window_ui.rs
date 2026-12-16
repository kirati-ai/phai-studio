// Made by Phai Studio from start_window.phf for Linux - do not change this file; change the form.
// The same StartWindowUi and StartWindowEvents as start_window_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio",
    "What would you like to do?",
    "Open recent",
    "Search recent",
    "Name",
    "Folder",
    "Pin to the top",
    "Unpin",
    "Remove from the list",
    "Get started",
    "Clone a repository...",
    "Open a form or code file...",
    "Create a new project...",
    "Continue without code →",
    "Options...",
    "About Phai Studio",
    "Open",
    "Next tip",
    "Show this window when Phai Studio starts",
];

/// The window and every control in it, by the ids the form gives them.
pub struct StartWindowUi {
    pub hwnd: HWND,
    area: HWND,
    pub heading: phai_ui::ctl::Label,
    pub recent_label: phai_ui::ctl::Label,
    pub find: phai_ui::ctl::TextBox,
    pub recent: phai_ui::ctl::ListView,
    pub recent_menu: phai_ui::ctl::ContextMenu,
    pub begin_label: phai_ui::ctl::Label,
    pub clone: phai_ui::ctl::Button,
    pub open_file: phai_ui::ctl::Button,
    pub new_project: phai_ui::ctl::Button,
    pub go_on: phai_ui::ctl::Button,
    pub options: phai_ui::ctl::LinkLabel,
    pub about: phai_ui::ctl::LinkLabel,
    pub open: phai_ui::ctl::Button,
    pub tip: phai_ui::ctl::Label,
    pub next_tip: phai_ui::ctl::Button,
    pub show: phai_ui::ctl::CheckBox,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait StartWindowEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &StartWindowUi) {}
    fn find_changed(&mut self, ui: &StartWindowUi) {}
    fn pin(&mut self, ui: &StartWindowUi) {}
    fn unpin(&mut self, ui: &StartWindowUi) {}
    fn forget(&mut self, ui: &StartWindowUi) {}
    fn clone_clicked(&mut self, ui: &StartWindowUi) {}
    fn open_file_clicked(&mut self, ui: &StartWindowUi) {}
    fn new_project_clicked(&mut self, ui: &StartWindowUi) {}
    fn go_on_clicked(&mut self, ui: &StartWindowUi) {}
    fn options_clicked(&mut self, ui: &StartWindowUi) {}
    fn about_clicked(&mut self, ui: &StartWindowUi) {}
    fn open_clicked(&mut self, ui: &StartWindowUi) {}
    fn next_tip_clicked(&mut self, ui: &StartWindowUi) {}
    fn closed(&mut self, ui: &StartWindowUi) {}
    fn shown(&mut self, ui: &StartWindowUi) {}
    fn recent_menu_opening(&mut self, ui: &StartWindowUi) {}
}

struct Host<E> {
    ui: StartWindowUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: StartWindowEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &StartWindowUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: StartWindowEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &StartWindowUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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
fn chosen<E: StartWindowEvents + 'static>(me: &Me<E>) -> impl FnMut(&String) + 'static {
    call_with(me, |e: &mut E, ui: &StartWindowUi, id: &String| match id.as_str() {
        "pin" => e.pin(ui),
        "unpin" => e.unpin(ui),
        "forget" => e.forget(ui),
        _ => {}
    })
}

impl StartWindowUi {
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
        phai_ui::popup::visible(self.hwnd, item, !matches!(item, "unpin"))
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
    pub fn run<E: StartWindowEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: StartWindowEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: StartWindowEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: StartWindowEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: StartWindowEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: StartWindowEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &StartWindowUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<StartWindowUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: StartWindowEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &StartWindowUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<StartWindowUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.heading.hwnd()), t("What would you like to do?"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.recent_label.hwnd()), t("Open recent"));
        form::set_placeholder(self.find.hwnd(), t("Search recent"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.begin_label.hwnd()), t("Get started"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.clone.hwnd()), t("Clone a repository..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.open_file.hwnd()), t("Open a form or code file..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.new_project.hwnd()), t("Create a new project..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.go_on.hwnd()), t("Continue without code →"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.options.hwnd()), t("Options..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.about.hwnd()), t("About Phai Studio"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.open.hwnd()), t("Open"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.next_tip.hwnd()), t("Next tip"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.show.hwnd()), t("Show this window when Phai Studio starts"));
    }

    fn make<E: StartWindowEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: StartWindowEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("StartWindow", t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"), (860, 520), main);
        form::stack_when_narrow(area);
        let heading = form::control(area, "label", "heading", "", t("What would you like to do?"), Place { x: 24, y: 24, w: 812, h: 40, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        form::set_font(heading, 18, false);
        let recent_label = form::control(area, "label", "recent_label", "", t("Open recent"), Place { x: 24, y: 80, w: 488, h: 24, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        form::set_font(recent_label, 0, true);
        let find = form::control(area, "edit", "find", "", "", Place { x: 24, y: 110, w: 488, h: 26, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        form::set_placeholder(find, t("Search recent"));
        let recent = form::control(area, "list", "recent", "", "", Place { x: 24, y: 142, w: 488, h: 292, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        form::set_columns(recent, &[(t("Name"), 190), (t("Folder"), 277)]);
        let recent_menu = HWND::default();
        let begin_label = form::control(area, "label", "begin_label", "", t("Get started"), Place { x: 536, y: 80, w: 300, h: 24, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        form::set_font(begin_label, 0, true);
        let clone = form::control(area, "button", "clone", "", t("Clone a repository..."), Place { x: 536, y: 110, w: 300, h: 48, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let open_file = form::control(area, "button", "open_file", "", t("Open a form or code file..."), Place { x: 536, y: 168, w: 300, h: 48, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let new_project = form::control(area, "button", "new_project", "", t("Create a new project..."), Place { x: 536, y: 226, w: 300, h: 48, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let go_on = form::control(area, "button", "go_on", "", t("Continue without code →"), Place { x: 536, y: 284, w: 300, h: 48, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let options = form::control(area, "link", "options", "", t("Options..."), Place { x: 536, y: 350, w: 140, h: 22, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let about = form::control(area, "link", "about", "", t("About Phai Studio"), Place { x: 686, y: 350, w: 150, h: 22, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let open = form::control(area, "button", "open", "", t("Open"), Place { x: 536, y: 400, w: 100, h: 26, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        phai_ui::ctl::Control::set_visible(phai_ui::ctl::Label(open), false);
        let tip = form::control(area, "label", "tip", "muted", "", Place { x: 24, y: 442, w: 702, h: 24, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let next_tip = form::control(area, "button", "next_tip", "", t("Next tip"), Place { x: 736, y: 442, w: 100, h: 24, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let show = form::control(area, "checkbox", "show", "", t("Show this window when Phai Studio starts"), Place { x: 24, y: 480, w: 812, h: 24, anchor: "", dock: "none", within: (860, 520), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = StartWindowUi {
            hwnd,
            area,
            heading: phai_ui::ctl::Label(heading),
            recent_label: phai_ui::ctl::Label(recent_label),
            find: phai_ui::ctl::TextBox(find),
            recent: phai_ui::ctl::ListView(recent),
            recent_menu: phai_ui::ctl::ContextMenu(recent_menu),
            begin_label: phai_ui::ctl::Label(begin_label),
            clone: phai_ui::ctl::Button(clone),
            open_file: phai_ui::ctl::Button(open_file),
            new_project: phai_ui::ctl::Button(new_project),
            go_on: phai_ui::ctl::Button(go_on),
            options: phai_ui::ctl::LinkLabel(options),
            about: phai_ui::ctl::LinkLabel(about),
            open: phai_ui::ctl::Button(open),
            tip: phai_ui::ctl::Label(tip),
            next_tip: phai_ui::ctl::Button(next_tip),
            show: phai_ui::ctl::CheckBox(show),
        };
        form::on(ui.find.hwnd(), "input", call(&me, |e: &mut E, ui: &StartWindowUi| e.find_changed(ui)));
        form::on(ui.recent.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &StartWindowUi| e.open_clicked(ui)));
        form::on(ui.clone.hwnd(), "click", call(&me, |e: &mut E, ui: &StartWindowUi| e.clone_clicked(ui)));
        form::on(ui.open_file.hwnd(), "click", call(&me, |e: &mut E, ui: &StartWindowUi| e.open_file_clicked(ui)));
        form::on(ui.new_project.hwnd(), "click", call(&me, |e: &mut E, ui: &StartWindowUi| e.new_project_clicked(ui)));
        form::on(ui.go_on.hwnd(), "click", call(&me, |e: &mut E, ui: &StartWindowUi| e.go_on_clicked(ui)));
        form::on_link(ui.options.hwnd(), call(&me, |e: &mut E, ui: &StartWindowUi| e.options_clicked(ui)));
        form::on_link(ui.about.hwnd(), call(&me, |e: &mut E, ui: &StartWindowUi| e.about_clicked(ui)));
        form::on(ui.open.hwnd(), "click", call(&me, |e: &mut E, ui: &StartWindowUi| e.open_clicked(ui)));
        form::on(ui.next_tip.hwnd(), "click", call(&me, |e: &mut E, ui: &StartWindowUi| e.next_tip_clicked(ui)));
        phai_ui::menu::context_menu(hwnd, ui.recent.hwnd(), vec![phai_ui::menu::Item { id: "pin", label: t("Pin to the top"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { id: "unpin", label: t("Unpin"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: true, separator: false, items: vec![] }, phai_ui::menu::Item { id: "forget", label: t("Remove from the list"), key: "", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }], call(&me, |e: &mut E, ui: &StartWindowUi| e.recent_menu_opening(ui)), chosen(&me));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_default_buttons(hwnd, Some(host.borrow().ui.open.hwnd()), Some(host.borrow().ui.go_on.hwnd()));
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
        let mut shown = call(&me, |e: &mut E, ui: &StartWindowUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
