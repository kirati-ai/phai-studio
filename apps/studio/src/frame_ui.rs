// Made by Phai Studio from frame.phf - do not change this file; change the form.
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

const ID_STANDARD_BAR: i32 = 1000;
const ID_TOOL_SEARCH_CHANGED: i32 = 1001;
const ID_TOOL_CHOSEN: i32 = 1002;
const ID_DOC_CHOSEN: i32 = 1003;
const ID_SURFACE_CHANGED: i32 = 1004;
const ID_CODE_CHANGED: i32 = 1005;
const ID_BOTTOM_TAB_CHOSEN: i32 = 1006;
const ID_FILE_CHOSEN: i32 = 1007;
const ID_PROP_CHOSEN: i32 = 1008;
const ID_SET_CLICKED: i32 = 1009;
const ID_CHOICE_MADE: i32 = 1010;
const ID_WATCH_TICKED: i32 = 1011;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_OUTER: i32 = 2000;
const CONTROL_TOOL_SEARCH: i32 = 2001;
const CONTROL_TOOLS: i32 = 2002;
const CONTROL_MAIN: i32 = 2003;
const CONTROL_CENTER: i32 = 2004;
const CONTROL_DOCS: i32 = 2005;
const CONTROL_WELCOME: i32 = 2006;
const CONTROL_SURFACE: i32 = 2007;
const CONTROL_CODE: i32 = 2008;
const CONTROL_BOTTOM_TABS: i32 = 2009;
const CONTROL_ERRORS_PANE: i32 = 2010;
const CONTROL_BOTTOM: i32 = 2011;
const CONTROL_FOUND_PANE: i32 = 2012;
const CONTROL_SIDE: i32 = 2013;
const CONTROL_EXPLORER_TITLE: i32 = 2014;
const CONTROL_EXPLORER: i32 = 2015;
const CONTROL_PROPS_TITLE: i32 = 2016;
const CONTROL_PROPS: i32 = 2017;
const CONTROL_VALUE_LABEL: i32 = 2018;
const CONTROL_VALUE: i32 = 2019;
const CONTROL_SET: i32 = 2020;
const CONTROL_CHOICES: i32 = 2021;
const CONTROL_SAID: i32 = 2022;
const CONTROL_STATUS: i32 = 2023;
const CONTROL_WATCH: i32 = 2024;

/// The window and every control in it, by the ids the form gives them.
pub struct FrameUi {
    pub hwnd: HWND,
    pub font: HFONT,
    pub toolbar: HWND,
    /// The SplitContainer `outer` on this window: `ui.outer.` lists what it can do.
    /// ไทย: SplitContainer ชื่อ outer บนหน้าต่างนี้ - พิมพ์ ui.outer. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub outer: phai_ui::ctl::SplitContainer,
    /// The TextBox `tool_search` on this window: `ui.tool_search.` lists what it can do.
    /// ไทย: TextBox ชื่อ tool_search บนหน้าต่างนี้ - พิมพ์ ui.tool_search. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub tool_search: phai_ui::ctl::TextBox,
    /// The ListView `tools` on this window: `ui.tools.` lists what it can do.
    /// ไทย: ListView ชื่อ tools บนหน้าต่างนี้ - พิมพ์ ui.tools. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub tools: phai_ui::ctl::ListView,
    /// The SplitContainer `main` on this window: `ui.main.` lists what it can do.
    /// ไทย: SplitContainer ชื่อ main บนหน้าต่างนี้ - พิมพ์ ui.main. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub main: phai_ui::ctl::SplitContainer,
    /// The SplitContainer `center` on this window: `ui.center.` lists what it can do.
    /// ไทย: SplitContainer ชื่อ center บนหน้าต่างนี้ - พิมพ์ ui.center. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub center: phai_ui::ctl::SplitContainer,
    /// The TabControl `docs` on this window: `ui.docs.` lists what it can do.
    /// ไทย: TabControl ชื่อ docs บนหน้าต่างนี้ - พิมพ์ ui.docs. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub docs: phai_ui::ctl::TabControl,
    /// The Label `welcome` on this window: `ui.welcome.` lists what it can do.
    /// ไทย: Label ชื่อ welcome บนหน้าต่างนี้ - พิมพ์ ui.welcome. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub welcome: phai_ui::ctl::Label,
    /// The TextBox `surface` on this window: `ui.surface.` lists what it can do.
    /// ไทย: TextBox ชื่อ surface บนหน้าต่างนี้ - พิมพ์ ui.surface. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub surface: phai_ui::ctl::TextBox,
    /// The TextBox `code` on this window: `ui.code.` lists what it can do.
    /// ไทย: TextBox ชื่อ code บนหน้าต่างนี้ - พิมพ์ ui.code. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub code: phai_ui::ctl::TextBox,
    /// The TabControl `bottom_tabs` on this window: `ui.bottom_tabs.` lists what it can do.
    /// ไทย: TabControl ชื่อ bottom_tabs บนหน้าต่างนี้ - พิมพ์ ui.bottom_tabs. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub bottom_tabs: phai_ui::ctl::TabControl,
    /// The Panel `errors_pane` on this window: `ui.errors_pane.` lists what it can do.
    /// ไทย: Panel ชื่อ errors_pane บนหน้าต่างนี้ - พิมพ์ ui.errors_pane. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub errors_pane: phai_ui::ctl::Panel,
    /// The Panel `bottom` on this window: `ui.bottom.` lists what it can do.
    /// ไทย: Panel ชื่อ bottom บนหน้าต่างนี้ - พิมพ์ ui.bottom. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub bottom: phai_ui::ctl::Panel,
    /// The Panel `found_pane` on this window: `ui.found_pane.` lists what it can do.
    /// ไทย: Panel ชื่อ found_pane บนหน้าต่างนี้ - พิมพ์ ui.found_pane. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub found_pane: phai_ui::ctl::Panel,
    /// The SplitContainer `side` on this window: `ui.side.` lists what it can do.
    /// ไทย: SplitContainer ชื่อ side บนหน้าต่างนี้ - พิมพ์ ui.side. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub side: phai_ui::ctl::SplitContainer,
    /// The Label `explorer_title` on this window: `ui.explorer_title.` lists what it can do.
    /// ไทย: Label ชื่อ explorer_title บนหน้าต่างนี้ - พิมพ์ ui.explorer_title. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub explorer_title: phai_ui::ctl::Label,
    /// The TreeView `explorer` on this window: `ui.explorer.` lists what it can do.
    /// ไทย: TreeView ชื่อ explorer บนหน้าต่างนี้ - พิมพ์ ui.explorer. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub explorer: phai_ui::ctl::TreeView,
    /// The Label `props_title` on this window: `ui.props_title.` lists what it can do.
    /// ไทย: Label ชื่อ props_title บนหน้าต่างนี้ - พิมพ์ ui.props_title. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub props_title: phai_ui::ctl::Label,
    /// The ListView `props` on this window: `ui.props.` lists what it can do.
    /// ไทย: ListView ชื่อ props บนหน้าต่างนี้ - พิมพ์ ui.props. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub props: phai_ui::ctl::ListView,
    /// The Label `value_label` on this window: `ui.value_label.` lists what it can do.
    /// ไทย: Label ชื่อ value_label บนหน้าต่างนี้ - พิมพ์ ui.value_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub value_label: phai_ui::ctl::Label,
    /// The TextBox `value` on this window: `ui.value.` lists what it can do.
    /// ไทย: TextBox ชื่อ value บนหน้าต่างนี้ - พิมพ์ ui.value. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub value: phai_ui::ctl::TextBox,
    /// The Button `set` on this window: `ui.set.` lists what it can do.
    /// ไทย: Button ชื่อ set บนหน้าต่างนี้ - พิมพ์ ui.set. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub set: phai_ui::ctl::Button,
    /// The ComboBox `choices` on this window: `ui.choices.` lists what it can do.
    /// ไทย: ComboBox ชื่อ choices บนหน้าต่างนี้ - พิมพ์ ui.choices. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub choices: phai_ui::ctl::ComboBox,
    /// The Label `said` on this window: `ui.said.` lists what it can do.
    /// ไทย: Label ชื่อ said บนหน้าต่างนี้ - พิมพ์ ui.said. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub said: phai_ui::ctl::Label,
    /// The StatusBar `status` on this window: `ui.status.` lists what it can do.
    /// ไทย: StatusBar ชื่อ status บนหน้าต่างนี้ - พิมพ์ ui.status. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub status: phai_ui::ctl::StatusBar,
    /// The Timer `watch` on this window: `ui.watch.` lists what it can do.
    /// ไทย: Timer ชื่อ watch บนหน้าต่างนี้ - พิมพ์ ui.watch. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub watch: phai_ui::ctl::Timer,
    layout: Layout,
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
    /// The program's main window: the program ends with it.
    main: bool,
}

impl FrameUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: FrameEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: FrameEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: FrameEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: FrameEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: FrameEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: FrameEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: FrameEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.Frame", Some(proc_::<E>), None);
        let title = wide(t("Phai Studio"));
        let (style, ex) = phai_ui::form::frame("sizable", true, true, true, false);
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
            let shown = win::visible_flag(host.ui.docs.hwnd());
            host.ui.show_page(if shown { host.ui.docs.selected_index() } else { usize::MAX });
            let shown = win::visible_flag(host.ui.bottom_tabs.hwnd());
            host.ui.show_page_bottom_tabs(if shown { host.ui.bottom_tabs.selected_index() } else { usize::MAX });
            win::set_state(hwnd, host);
            win::theme_frame(hwnd);
            let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;
            let ex = wm::GetWindowLongW(hwnd, wm::GWL_EXSTYLE) as u32;
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 1280), bottom: win::px(hwnd, 800) };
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
                win::show_maximized(hwnd);
            }
            let _ = wm::PostMessageW(Some(hwnd), phai_ui::events::WM_SHOWN, WPARAM(0), LPARAM(0));
            // F12 in a debug build: the Live Inspector, which saves into the form.
            #[cfg(debug_assertions)]
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/frame.phf")));
            hwnd
        }
    }

    fn toolbar_items() -> Vec<(i32, &'static str, u16)> {
        vec![
            (ID_STANDARD_BAR, t("Standard"), phai_ui::icon::glyph::TOOLBAR),
        ]
    }

    fn build(hwnd: HWND) -> FrameUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((1280, 800));
        let toolbar = win::toolbar(hwnd, ID_TOOLBAR, &Self::toolbar_items());
        layout.add(toolbar, Item { bounds: Rect::new(0, 0, 0, win::TOOLBAR_HEIGHT), dock: Dock::Top, anchor: Anchor::default() });
        let outer = phai_ui::split::split(hwnd, CONTROL_OUTER, true, 226);
        win::set_css(outer, "", "outer");
        layout.add(outer, Item { bounds: Rect::new(0, 34, 1280, 740), dock: Dock::Fill, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let tool_search = win::edit(hwnd, "", CONTROL_TOOL_SEARCH, font, false);
        win::set_css(tool_search, "", "tool_search");
        phai_ui::props::placeholder(tool_search, t("Search Toolbox"));
        layout.add(tool_search, Item { bounds: Rect::new(4, 38, 218, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let tools = win::list(hwnd, CONTROL_TOOLS, font, &[(t("Toolbox"), 196)]);
        win::set_css(tools, "", "tools");
        phai_ui::props::multi_select(tools, false);
        layout.add(tools, Item { bounds: Rect::new(4, 68, 218, 702), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let main = phai_ui::split::split(hwnd, CONTROL_MAIN, true, 740);
        win::set_css(main, "", "main");
        phai_ui::props::fixed_panel(main, "panel2");
        layout.add(main, Item { bounds: Rect::new(230, 34, 1050, 740), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let center = phai_ui::split::split(hwnd, CONTROL_CENTER, false, 526);
        win::set_css(center, "", "center");
        phai_ui::props::fixed_panel(center, "panel2");
        layout.add(center, Item { bounds: Rect::new(230, 34, 740, 740), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let docs = controls::tabs(hwnd, CONTROL_DOCS, font, &[t("Start")]);
        win::set_css(docs, "documents", "docs");
        layout.add(docs, Item { bounds: Rect::new(230, 34, 740, 32), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let welcome = win::label(hwnd, t("Open a form or a file from Explorer, or File > Open."), CONTROL_WELCOME, font);
        win::set_css(welcome, "muted", "welcome");
        layout.add(welcome, Item { bounds: Rect::new(250, 94, 700, 40), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let surface = win::textarea_with(hwnd, "", CONTROL_SURFACE, font, true, "vertical");
        win::set_css(surface, "", "surface");
        phai_ui::props::read_only(surface, true);
        layout.add(surface, Item { bounds: Rect::new(230, 66, 740, 492), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let code = { let e = phai_editor::view::create(hwnd, CONTROL_CODE, "", ""); phai_editor::view::set_language(e, phai_editor::syntax::Language::named("rust")); phai_editor::view::set_framed(e, true); e };
        win::set_css(code, "", "code");
        layout.add(code, Item { bounds: Rect::new(230, 66, 740, 492), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let bottom_tabs = controls::tabs(hwnd, CONTROL_BOTTOM_TABS, font, &[t("Error List"), t("Output"), t("Find Results")]);
        win::set_css(bottom_tabs, "", "bottom_tabs");
        layout.add(bottom_tabs, Item { bounds: Rect::new(230, 564, 740, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let errors_pane = win::panel(hwnd, CONTROL_ERRORS_PANE, false);
        win::set_css(errors_pane, "", "errors_pane");
        layout.add(errors_pane, Item { bounds: Rect::new(230, 590, 740, 184), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let bottom = win::panel(hwnd, CONTROL_BOTTOM, false);
        win::set_css(bottom, "", "bottom");
        win::show_on_page(bottom, false);
        layout.add(bottom, Item { bounds: Rect::new(230, 590, 740, 184), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let found_pane = win::panel(hwnd, CONTROL_FOUND_PANE, false);
        win::set_css(found_pane, "", "found_pane");
        win::show_on_page(found_pane, false);
        layout.add(found_pane, Item { bounds: Rect::new(230, 590, 740, 184), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let side = phai_ui::split::split(hwnd, CONTROL_SIDE, false, 300);
        win::set_css(side, "", "side");
        layout.add(side, Item { bounds: Rect::new(974, 34, 306, 740), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let explorer_title = win::label(hwnd, t("Explorer"), CONTROL_EXPLORER_TITLE, font);
        win::set_css(explorer_title, "", "explorer_title");
        let _ = win::set_own_style(explorer_title, "font-weight: bold");
        layout.add(explorer_title, Item { bounds: Rect::new(978, 38, 298, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let explorer = { let h = win::tree(hwnd, CONTROL_EXPLORER, font); win::tree_items(h, &[]); h };
        win::set_css(explorer, "", "explorer");
        layout.add(explorer, Item { bounds: Rect::new(978, 62, 298, 268), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let props_title = win::label(hwnd, t("Properties"), CONTROL_PROPS_TITLE, font);
        win::set_css(props_title, "", "props_title");
        let _ = win::set_own_style(props_title, "font-weight: bold");
        layout.add(props_title, Item { bounds: Rect::new(978, 340, 298, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let props = win::list(hwnd, CONTROL_PROPS, font, &[(t("Property"), 130), (t("Value"), 150)]);
        win::set_css(props, "", "props");
        phai_ui::props::multi_select(props, false);
        layout.add(props, Item { bounds: Rect::new(978, 364, 298, 274), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let value_label = win::label(hwnd, t("Value"), CONTROL_VALUE_LABEL, font);
        win::set_css(value_label, "", "value_label");
        layout.add(value_label, Item { bounds: Rect::new(978, 644, 298, 20), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        let value = win::edit(hwnd, "", CONTROL_VALUE, font, false);
        win::set_css(value, "", "value");
        layout.add(value, Item { bounds: Rect::new(978, 666, 226, 26), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        let set = win::button(hwnd, t("Set"), CONTROL_SET, font, false);
        win::set_css(set, "primary", "set");
        layout.add(set, Item { bounds: Rect::new(1210, 666, 66, 26), dock: Dock::None, anchor: Anchor { left: false, top: false, right: true, bottom: true } });
        let choices = win::combo_with(hwnd, CONTROL_CHOICES, font, &[], true);
        win::set_css(choices, "", "choices");
        layout.add(choices, Item { bounds: Rect::new(978, 698, 298, 26), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        let said = win::label(hwnd, t(""), CONTROL_SAID, font);
        win::set_css(said, "muted", "said");
        layout.add(said, Item { bounds: Rect::new(978, 730, 298, 40), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        let status = controls::status_bar(hwnd, CONTROL_STATUS, font);
        win::set_css(status, "", "status");
        layout.add(status, Item { bounds: Rect::new(0, 774, 1280, unscale(controls::status_height(status), dpi)), dock: Dock::Bottom, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let watch = phai_ui::ctl::Timer::new(hwnd, CONTROL_WATCH, 250, true);
        phai_ui::events::hook(tools, hwnd, 2002, phai_ui::events::bit(phai_ui::events::DOUBLE_CLICK), false);
        phai_ui::events::hook(explorer, hwnd, 2015, phai_ui::events::bit(phai_ui::events::DOUBLE_CLICK), false);
        phai_ui::events::hook(value, hwnd, 2019, phai_ui::events::bit(phai_ui::events::KEY_DOWN), false);
        layout.add_split(outer, &[tool_search, tools], &[main, center, docs, welcome, surface, code, bottom_tabs, errors_pane, bottom, found_pane, side, explorer_title, explorer, props_title, props, value_label, value, set, choices, said]);
        layout.add_split(main, &[center, docs, welcome, surface, code, bottom_tabs, errors_pane, bottom, found_pane], &[side, explorer_title, explorer, props_title, props, value_label, value, set, choices, said]);
        layout.add_split(center, &[docs, welcome, surface, code], &[bottom_tabs, errors_pane, bottom, found_pane]);
        layout.add_split(side, &[explorer_title, explorer], &[props_title, props, value_label, value, set, choices, said]);
        FrameUi {
            hwnd,
            font,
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
        match item { "standard_bar" => ID_STANDARD_BAR, _ => 0 }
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

    /// From any thread: `f` runs on the window's thread with the program's Frame and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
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

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("Phai Studio"));
        win::set_toolbar(self.toolbar, &Self::toolbar_items());
        phai_ui::props::placeholder(self.tool_search.hwnd(), t("Search Toolbox"));
        controls::tabs_relabel(self.docs.hwnd(), &[t("Start")]);
        win::set_text(self.welcome, t("Open a form or a file from Explorer, or File > Open."));
        controls::tabs_relabel(self.bottom_tabs.hwnd(), &[t("Error List"), t("Output"), t("Find Results")]);
        win::set_text(self.explorer_title, t("Explorer"));
        win::set_text(self.props_title, t("Properties"));
        win::set_text(self.value_label, t("Value"));
        win::set_text(self.set, t("Set"));
        win::set_text(self.said, t(""));
    }

    /// Shows the controls of docs's chosen page and hides its others.
    /// Drawn once when all have changed, so the page does not flicker.
    fn show_page(&self, page: usize) {
        win::without_flicker(self.hwnd, || {
        });
    }

    /// docs and its chosen page shown - or it and every page of it hidden.
    #[allow(dead_code)]
    pub fn show_tabs_docs(&self, on: bool) {
        win::without_flicker(self.hwnd, || {
            win::show(self.docs, on);
            let page = if on { self.docs.selected_index() } else { usize::MAX };
        });
    }
    /// Shows the controls of bottom_tabs's chosen page and hides its others.
    /// Drawn once when all have changed, so the page does not flicker.
    fn show_page_bottom_tabs(&self, page: usize) {
        win::without_flicker(self.hwnd, || {
            win::show_on_page(self.errors_pane, page == 0);
            win::show_on_page(self.bottom, page == 1);
            win::show_on_page(self.found_pane, page == 2);
        });
    }

    /// bottom_tabs and its chosen page shown - or it and every page of it hidden.
    #[allow(dead_code)]
    pub fn show_tabs_bottom_tabs(&self, on: bool) {
        win::without_flicker(self.hwnd, || {
            win::show(self.bottom_tabs, on);
            let page = if on { self.bottom_tabs.selected_index() } else { usize::MAX };
            win::show_on_page(self.errors_pane, page == 0);
            win::show_on_page(self.bottom, page == 1);
            win::show_on_page(self.found_pane, page == 2);
        });
    }
}

extern "system" fn proc_<E: FrameEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == wm::WM_GETMINMAXINFO {
        phai_ui::form::min_max(hwnd, l, Some((640, 420)), None, false);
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
                ID_STANDARD_BAR => events.standard_bar(ui),
                CONTROL_TOOL_SEARCH if code == 0x0300 => events.tool_search_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_DOCS => { ui.show_page(code as usize); events.doc_chosen(ui); }
                CONTROL_SURFACE if code == 0x0300 => events.surface_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_CODE if code == 0x0300 => events.code_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_BOTTOM_TABS => { ui.show_page_bottom_tabs(code as usize); events.bottom_tab_chosen(ui); }
                CONTROL_SET if code == 0 => events.set_clicked(ui),
                CONTROL_CHOICES if code == 1 => events.choice_made(ui), // CBN_SELCHANGE
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_TIMER => {
            let Host { ui, events, .. } = host;
            match w.0 as i32 {
                CONTROL_WATCH => events.watch_ticked(ui),
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_NOTIFY => {
            use windows::Win32::UI::Controls as cc;
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            let Host { ui, events, .. } = host;
            if hdr.idFrom == CONTROL_TOOLS as usize && hdr.code == cc::LVN_ITEMCHANGED {
                let it = unsafe { &*(l.0 as *const cc::NMLISTVIEW) };
                if it.uNewState & cc::LVIS_SELECTED.0 != 0 && it.uOldState & cc::LVIS_SELECTED.0 == 0 {
                    events.tool_chosen(ui);
                }
            }
            if hdr.idFrom == CONTROL_EXPLORER as usize && hdr.code == (-451i32) as u32 { // TVN_SELCHANGEDW
                events.file_chosen(ui);
            }
            if hdr.idFrom == CONTROL_PROPS as usize && hdr.code == cc::LVN_ITEMCHANGED {
                let it = unsafe { &*(l.0 as *const cc::NMLISTVIEW) };
                if it.uNewState & cc::LVIS_SELECTED.0 != 0 && it.uOldState & cc::LVIS_SELECTED.0 == 0 {
                    events.prop_chosen(ui);
                }
            }
            win::def(hwnd, msg, w, l)
        }
        phai_ui::events::WM_EVENT => {
            let Host { ui, events, .. } = host;
            match phai_ui::events::decode(w) {
                (CONTROL_TOOLS, phai_ui::events::DOUBLE_CLICK) => events.tool_added(ui),
                (CONTROL_EXPLORER, phai_ui::events::DOUBLE_CLICK) => events.file_opened(ui),
                (CONTROL_VALUE, phai_ui::events::KEY_DOWN) => events.value_key(ui, unsafe { phai_ui::events::args::<phai_ui::events::KeyEventArgs>(l) }),
                _ => {}
            }
            LRESULT(0)
        }
        phai_ui::events::WM_SHOWN => {
            host.events.shown(&host.ui);
            LRESULT(0)
        }
        wm::WM_CLOSE => {
            let e = phai_ui::events::ClosingEventArgs::default();
            host.events.closing(&host.ui, &e);
            if e.cancelled() {
                return LRESULT(0);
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
