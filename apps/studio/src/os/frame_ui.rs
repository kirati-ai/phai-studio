// Made by Phai Studio from frame.phf for Linux - do not change this file; change the form.
// The same FrameUi and FrameEvents as frame_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Phai Studio",
    "Standard",
    "Search Toolbox",
    "Toolbox",
    "Start",
    "Open a form or a file from Explorer, or File > Open.",
    "Error List",
    "Output",
    "Find Results",
    "Explorer",
    "Properties",
    "Property",
    "Value",
    "Set",
];

/// The window and every control in it, by the ids the form gives them.
pub struct FrameUi {
    pub hwnd: HWND,
    area: HWND,
    pub toolbar: HWND,
    pub outer: phai_ui::ctl::SplitContainer,
    pub tool_search: phai_ui::ctl::TextBox,
    pub tools: phai_ui::ctl::ListView,
    pub main: phai_ui::ctl::SplitContainer,
    pub center: phai_ui::ctl::SplitContainer,
    pub docs: phai_ui::ctl::TabControl,
    pub welcome: phai_ui::ctl::Label,
    pub surface: phai_ui::ctl::TextBox,
    pub code: phai_ui::ctl::TextBox,
    pub bottom_tabs: phai_ui::ctl::TabControl,
    pub errors_pane: phai_ui::ctl::Panel,
    pub bottom: phai_ui::ctl::Panel,
    pub found_pane: phai_ui::ctl::Panel,
    pub side: phai_ui::ctl::SplitContainer,
    pub explorer_title: phai_ui::ctl::Label,
    pub explorer: phai_ui::ctl::TreeView,
    pub props_title: phai_ui::ctl::Label,
    pub props: phai_ui::ctl::ListView,
    pub value_label: phai_ui::ctl::Label,
    pub value: phai_ui::ctl::TextBox,
    pub set: phai_ui::ctl::Button,
    pub choices: phai_ui::ctl::ComboBox,
    pub said: phai_ui::ctl::Label,
    pub status: phai_ui::ctl::StatusBar,
    pub watch: phai_ui::ctl::Timer,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait FrameEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &FrameUi) {}
    fn standard_bar(&mut self, ui: &FrameUi) {}
    fn tool_search_changed(&mut self, ui: &FrameUi) {}
    fn tool_chosen(&mut self, ui: &FrameUi) {}
    fn doc_chosen(&mut self, ui: &FrameUi) {}
    fn surface_changed(&mut self, ui: &FrameUi) {}
    fn code_changed(&mut self, ui: &FrameUi) {}
    fn bottom_tab_chosen(&mut self, ui: &FrameUi) {}
    fn file_chosen(&mut self, ui: &FrameUi) {}
    fn prop_chosen(&mut self, ui: &FrameUi) {}
    fn set_clicked(&mut self, ui: &FrameUi) {}
    fn choice_made(&mut self, ui: &FrameUi) {}
    fn watch_ticked(&mut self, ui: &FrameUi) {}
    fn closing(&mut self, ui: &FrameUi, e: &phai_ui::events::ClosingEventArgs) {}
    fn shown(&mut self, ui: &FrameUi) {}
    fn tool_added(&mut self, ui: &FrameUi) {}
    fn file_opened(&mut self, ui: &FrameUi) {}
    fn value_key(&mut self, ui: &FrameUi, e: &phai_ui::events::KeyEventArgs) {}
}

struct Host<E> {
    ui: FrameUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: FrameEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &FrameUi) + 'static) -> impl FnMut() + 'static {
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
fn call_with<E: FrameEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &FrameUi, &A) + 'static) -> impl FnMut(&A) + 'static {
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
fn chosen<E: FrameEvents + 'static>(me: &Me<E>) -> impl FnMut(&String) + 'static {
    call_with(me, |e: &mut E, ui: &FrameUi, id: &String| match id.as_str() {
        "standard_bar" => e.standard_bar(ui),
        _ => {}
    })
}

impl FrameUi {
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

    /// Runs the window until it closes.
    pub fn run<E: FrameEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: FrameEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: FrameEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: FrameEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: FrameEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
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
        form::message_box(self.hwnd, text, &t("Phai Studio"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Phai Studio"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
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
    pub fn begin_invoke<E: FrameEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &FrameUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<FrameUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: FrameEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &FrameUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<FrameUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Phai Studio"));
        form::set_placeholder(self.tool_search.hwnd(), t("Search Toolbox"));
        form::set_tab_names(self.docs.hwnd(), &[t("Start")]);
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.welcome.hwnd()), t("Open a form or a file from Explorer, or File > Open."));
        form::set_tab_names(self.bottom_tabs.hwnd(), &[t("Error List"), t("Output"), t("Find Results")]);
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.explorer_title.hwnd()), t("Explorer"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.props_title.hwnd()), t("Properties"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.value_label.hwnd()), t("Value"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.set.hwnd()), t("Set"));
    }

    /// docs and its chosen page shown - or it and every page of it hidden.
    pub fn show_tabs_docs(&self, on: bool) {
        phai_ui::ctl::Control::set_visible(self.docs, on)
    }

    /// bottom_tabs and its chosen page shown - or it and every page of it hidden.
    pub fn show_tabs_bottom_tabs(&self, on: bool) {
        phai_ui::ctl::Control::set_visible(self.bottom_tabs, on)
    }

    fn make<E: FrameEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: FrameEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("Frame", t("Phai Studio"), (1280, 800), main);
        form::stack_when_narrow(area);
        let outer = form::control(area, "split", "outer", "", "", Place { x: 0, y: 34, w: 1280, h: 740, anchor: "", dock: "fill", within: (1280, 800), phone: "read" });
        form::set_split(outer, true, 226, &["tool_search", "tools"], &["main", "center", "docs", "welcome", "surface", "code", "bottom_tabs", "errors_pane", "bottom", "found_pane", "side", "explorer_title", "explorer", "props_title", "props", "value_label", "value", "set", "choices", "said"]);
        let tool_search = form::control(area, "edit", "tool_search", "", "", Place { x: 4, y: 38, w: 218, h: 26, anchor: "left top right", dock: "none", within: (1280, 800), phone: "read" });
        form::set_placeholder(tool_search, t("Search Toolbox"));
        let tools = form::control(area, "list", "tools", "", "", Place { x: 4, y: 68, w: 218, h: 702, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        form::set_columns(tools, &[(t("Toolbox"), 196)]);
        let main = form::control(area, "split", "main", "", "", Place { x: 230, y: 34, w: 1050, h: 740, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        form::set_split(main, true, 740, &["center", "docs", "welcome", "surface", "code", "bottom_tabs", "errors_pane", "bottom", "found_pane"], &["side", "explorer_title", "explorer", "props_title", "props", "value_label", "value", "set", "choices", "said"]);
        phai_ui::props::fixed_panel(main, "panel2");
        let center = form::control(area, "split", "center", "", "", Place { x: 230, y: 34, w: 740, h: 740, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        form::set_split(center, false, 526, &["docs", "welcome", "surface", "code"], &["bottom_tabs", "errors_pane", "bottom", "found_pane"]);
        phai_ui::props::fixed_panel(center, "panel2");
        let docs = form::control(area, "tabs", "docs", "documents", "", Place { x: 230, y: 34, w: 740, h: 32, anchor: "left top right", dock: "none", within: (1280, 800), phone: "read" });
        form::set_tabs(docs, area, &[t("Start")]);
        let welcome = form::control(area, "label", "welcome", "muted", t("Open a form or a file from Explorer, or File > Open."), Place { x: 250, y: 94, w: 700, h: 40, anchor: "left top right", dock: "none", within: (1280, 800), phone: "read" });
        let surface = form::control(area, "textarea", "surface", "", "", Place { x: 230, y: 66, w: 740, h: 492, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        phai_ui::ctl::TextBox(surface).set_read_only(true);
        let code = form::control(area, "textarea", "code", "", "", Place { x: 230, y: 66, w: 740, h: 492, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        phai_editor::view::attach(code, ""); phai_editor::view::set_language(code, phai_editor::syntax::Language::named("rust"));
        let bottom_tabs = form::control(area, "tabs", "bottom_tabs", "", "", Place { x: 230, y: 564, w: 740, h: 26, anchor: "left top right", dock: "none", within: (1280, 800), phone: "read" });
        form::set_tabs(bottom_tabs, area, &[t("Error List"), t("Output"), t("Find Results")]);
        let errors_pane = form::control(area, "panel", "errors_pane", "", "", Place { x: 230, y: 590, w: 740, h: 184, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        form::set_page(errors_pane, "bottom_tabs", 0);
        let bottom = form::control(area, "panel", "bottom", "", "", Place { x: 230, y: 590, w: 740, h: 184, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        form::set_page(bottom, "bottom_tabs", 1);
        let found_pane = form::control(area, "panel", "found_pane", "", "", Place { x: 230, y: 590, w: 740, h: 184, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        form::set_page(found_pane, "bottom_tabs", 2);
        let side = form::control(area, "split", "side", "", "", Place { x: 974, y: 34, w: 306, h: 740, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        form::set_split(side, false, 300, &["explorer_title", "explorer"], &["props_title", "props", "value_label", "value", "set", "choices", "said"]);
        let explorer_title = form::control(area, "label", "explorer_title", "", t("Explorer"), Place { x: 978, y: 38, w: 298, h: 22, anchor: "left top right", dock: "none", within: (1280, 800), phone: "read" });
        form::set_font(explorer_title, 0, true);
        let explorer = form::control(area, "tree", "explorer", "", "", Place { x: 978, y: 62, w: 298, h: 268, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        phai_ui::tree::set_lines(explorer, &[]);
        let props_title = form::control(area, "label", "props_title", "", t("Properties"), Place { x: 978, y: 340, w: 298, h: 22, anchor: "left top right", dock: "none", within: (1280, 800), phone: "read" });
        form::set_font(props_title, 0, true);
        let props = form::control(area, "list", "props", "", "", Place { x: 978, y: 364, w: 298, h: 274, anchor: "all", dock: "none", within: (1280, 800), phone: "read" });
        form::set_columns(props, &[(t("Property"), 130), (t("Value"), 150)]);
        let value_label = form::control(area, "label", "value_label", "", t("Value"), Place { x: 978, y: 644, w: 298, h: 20, anchor: "left right bottom", dock: "none", within: (1280, 800), phone: "read" });
        let value = form::control(area, "edit", "value", "", "", Place { x: 978, y: 666, w: 226, h: 26, anchor: "left right bottom", dock: "none", within: (1280, 800), phone: "read" });
        let set = form::control(area, "button", "set", "primary", t("Set"), Place { x: 1210, y: 666, w: 66, h: 26, anchor: "right bottom", dock: "none", within: (1280, 800), phone: "read" });
        let choices = form::control(area, "combo", "choices", "", "", Place { x: 978, y: 698, w: 298, h: 26, anchor: "left right bottom", dock: "none", within: (1280, 800), phone: "read" });
        phai_ui::props::editable(choices, true);
        form::set_items(choices, &[]);
        let said = form::control(area, "label", "said", "muted", "", Place { x: 978, y: 730, w: 298, h: 40, anchor: "left right bottom", dock: "none", within: (1280, 800), phone: "read" });
        let status = form::control(area, "statusbar", "status", "", "", Place { x: 0, y: 774, w: 1280, h: 26, anchor: "", dock: "bottom", within: (1280, 800), phone: "read" });
        let watch = form::control(area, "timer", "watch", "", "", Place { x: 0, y: 0, w: 0, h: 0, anchor: "", dock: "none", within: (1280, 800), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let toolbar = phai_ui::menu::toolbar(hwnd, area, vec![phai_ui::menu::Tool { id: "standard_bar", label: t("Standard"), glyph: 60538, toggle: false }], 34, chosen(&me));
        let watch = form::timer(250, true, call(&me, |e: &mut E, ui: &FrameUi| e.watch_ticked(ui)));
        let ui = FrameUi {
            hwnd,
            area,
            toolbar,
            outer: phai_ui::ctl::SplitContainer(outer),
            tool_search: phai_ui::ctl::TextBox(tool_search),
            tools: phai_ui::ctl::ListView(tools),
            main: phai_ui::ctl::SplitContainer(main),
            center: phai_ui::ctl::SplitContainer(center),
            docs: phai_ui::ctl::TabControl(docs),
            welcome: phai_ui::ctl::Label(welcome),
            surface: phai_ui::ctl::TextBox(surface),
            code: phai_ui::ctl::TextBox(code),
            bottom_tabs: phai_ui::ctl::TabControl(bottom_tabs),
            errors_pane: phai_ui::ctl::Panel(errors_pane),
            bottom: phai_ui::ctl::Panel(bottom),
            found_pane: phai_ui::ctl::Panel(found_pane),
            side: phai_ui::ctl::SplitContainer(side),
            explorer_title: phai_ui::ctl::Label(explorer_title),
            explorer: phai_ui::ctl::TreeView(explorer),
            props_title: phai_ui::ctl::Label(props_title),
            props: phai_ui::ctl::ListView(props),
            value_label: phai_ui::ctl::Label(value_label),
            value: phai_ui::ctl::TextBox(value),
            set: phai_ui::ctl::Button(set),
            choices: phai_ui::ctl::ComboBox(choices),
            said: phai_ui::ctl::Label(said),
            status: phai_ui::ctl::StatusBar(status),
            watch,
        };
        form::on(ui.tool_search.hwnd(), "input", call(&me, |e: &mut E, ui: &FrameUi| e.tool_search_changed(ui)));
        form::on(ui.tools.hwnd(), "click", call(&me, |e: &mut E, ui: &FrameUi| e.tool_chosen(ui)));
        form::on(ui.tools.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &FrameUi| e.tool_added(ui)));
        form::on(ui.docs.hwnd(), "click", call(&me, |e: &mut E, ui: &FrameUi| e.doc_chosen(ui)));
        form::on(ui.surface.hwnd(), "input", call(&me, |e: &mut E, ui: &FrameUi| e.surface_changed(ui)));
        form::on(ui.code.hwnd(), "input", call(&me, |e: &mut E, ui: &FrameUi| e.code_changed(ui)));
        form::on(ui.bottom_tabs.hwnd(), "click", call(&me, |e: &mut E, ui: &FrameUi| e.bottom_tab_chosen(ui)));
        form::on(ui.explorer.hwnd(), "change", call(&me, |e: &mut E, ui: &FrameUi| e.file_chosen(ui)));
        form::on(ui.explorer.hwnd(), "dblclick", call(&me, |e: &mut E, ui: &FrameUi| e.file_opened(ui)));
        form::on(ui.props.hwnd(), "click", call(&me, |e: &mut E, ui: &FrameUi| e.prop_chosen(ui)));
        form::on_key(ui.value.hwnd(), "keydown", call_with(&me, |e: &mut E, ui: &FrameUi, a: &phai_ui::events::KeyEventArgs| e.value_key(ui, a)));
        form::on(ui.set.hwnd(), "click", call(&me, |e: &mut E, ui: &FrameUi| e.set_clicked(ui)));
        form::on(ui.choices.hwnd(), "change", call(&me, |e: &mut E, ui: &FrameUi| e.choice_made(ui)));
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
        let mut shown = call(&me, |e: &mut E, ui: &FrameUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
