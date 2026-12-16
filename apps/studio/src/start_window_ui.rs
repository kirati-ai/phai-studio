// Made by Phai Studio from start_window.phf - do not change this file; change the form.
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

const ID_FIND_CHANGED: i32 = 1000;
const ID_PIN: i32 = 1001;
const ID_UNPIN: i32 = 1002;
const ID_FORGET: i32 = 1003;
const ID_CLONE_CLICKED: i32 = 1004;
const ID_OPEN_FILE_CLICKED: i32 = 1005;
const ID_NEW_PROJECT_CLICKED: i32 = 1006;
const ID_GO_ON_CLICKED: i32 = 1007;
const ID_OPTIONS_CLICKED: i32 = 1008;
const ID_ABOUT_CLICKED: i32 = 1009;
const ID_OPEN_CLICKED: i32 = 1010;
const ID_NEXT_TIP_CLICKED: i32 = 1011;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_HEADING: i32 = 2000;
const CONTROL_RECENT_LABEL: i32 = 2001;
const CONTROL_FIND: i32 = 2002;
const CONTROL_RECENT: i32 = 2003;
const CONTROL_RECENT_MENU: i32 = 2004;
const CONTROL_BEGIN_LABEL: i32 = 2005;
const CONTROL_CLONE: i32 = 2006;
const CONTROL_OPEN_FILE: i32 = 2007;
const CONTROL_NEW_PROJECT: i32 = 2008;
const CONTROL_GO_ON: i32 = 2009;
const CONTROL_OPTIONS: i32 = 2010;
const CONTROL_ABOUT: i32 = 2011;
const CONTROL_OPEN: i32 = 2012;
const CONTROL_TIP: i32 = 2013;
const CONTROL_NEXT_TIP: i32 = 2014;
const CONTROL_SHOW: i32 = 2015;

/// The window and every control in it, by the ids the form gives them.
pub struct StartWindowUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The Label `heading` on this window: `ui.heading.` lists what it can do.
    /// ไทย: Label ชื่อ heading บนหน้าต่างนี้ - พิมพ์ ui.heading. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub heading: phai_ui::ctl::Label,
    /// The Label `recent_label` on this window: `ui.recent_label.` lists what it can do.
    /// ไทย: Label ชื่อ recent_label บนหน้าต่างนี้ - พิมพ์ ui.recent_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub recent_label: phai_ui::ctl::Label,
    /// The TextBox `find` on this window: `ui.find.` lists what it can do.
    /// ไทย: TextBox ชื่อ find บนหน้าต่างนี้ - พิมพ์ ui.find. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub find: phai_ui::ctl::TextBox,
    /// The ListView `recent` on this window: `ui.recent.` lists what it can do.
    /// ไทย: ListView ชื่อ recent บนหน้าต่างนี้ - พิมพ์ ui.recent. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub recent: phai_ui::ctl::ListView,
    /// The ContextMenu `recent_menu` on this window: `ui.recent_menu.` lists what it can do.
    /// ไทย: ContextMenu ชื่อ recent_menu บนหน้าต่างนี้ - พิมพ์ ui.recent_menu. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub recent_menu: phai_ui::ctl::ContextMenu,
    /// The Label `begin_label` on this window: `ui.begin_label.` lists what it can do.
    /// ไทย: Label ชื่อ begin_label บนหน้าต่างนี้ - พิมพ์ ui.begin_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub begin_label: phai_ui::ctl::Label,
    /// The Button `clone` on this window: `ui.clone.` lists what it can do.
    /// ไทย: Button ชื่อ clone บนหน้าต่างนี้ - พิมพ์ ui.clone. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub clone: phai_ui::ctl::Button,
    /// The Button `open_file` on this window: `ui.open_file.` lists what it can do.
    /// ไทย: Button ชื่อ open_file บนหน้าต่างนี้ - พิมพ์ ui.open_file. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub open_file: phai_ui::ctl::Button,
    /// The Button `new_project` on this window: `ui.new_project.` lists what it can do.
    /// ไทย: Button ชื่อ new_project บนหน้าต่างนี้ - พิมพ์ ui.new_project. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub new_project: phai_ui::ctl::Button,
    /// The Button `go_on` on this window: `ui.go_on.` lists what it can do.
    /// ไทย: Button ชื่อ go_on บนหน้าต่างนี้ - พิมพ์ ui.go_on. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub go_on: phai_ui::ctl::Button,
    /// The LinkLabel `options` on this window: `ui.options.` lists what it can do.
    /// ไทย: LinkLabel ชื่อ options บนหน้าต่างนี้ - พิมพ์ ui.options. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub options: phai_ui::ctl::LinkLabel,
    /// The LinkLabel `about` on this window: `ui.about.` lists what it can do.
    /// ไทย: LinkLabel ชื่อ about บนหน้าต่างนี้ - พิมพ์ ui.about. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub about: phai_ui::ctl::LinkLabel,
    /// The Button `open` on this window: `ui.open.` lists what it can do.
    /// ไทย: Button ชื่อ open บนหน้าต่างนี้ - พิมพ์ ui.open. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub open: phai_ui::ctl::Button,
    /// The Label `tip` on this window: `ui.tip.` lists what it can do.
    /// ไทย: Label ชื่อ tip บนหน้าต่างนี้ - พิมพ์ ui.tip. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub tip: phai_ui::ctl::Label,
    /// The Button `next_tip` on this window: `ui.next_tip.` lists what it can do.
    /// ไทย: Button ชื่อ next_tip บนหน้าต่างนี้ - พิมพ์ ui.next_tip. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub next_tip: phai_ui::ctl::Button,
    /// The CheckBox `show` on this window: `ui.show.` lists what it can do.
    /// ไทย: CheckBox ชื่อ show บนหน้าต่างนี้ - พิมพ์ ui.show. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub show: phai_ui::ctl::CheckBox,
    layout: Layout,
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
    /// The program's main window: the program ends with it.
    main: bool,
}

impl StartWindowUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: StartWindowEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: StartWindowEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: StartWindowEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: StartWindowEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: StartWindowEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: StartWindowEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: StartWindowEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.StartWindow", Some(proc_::<E>), None);
        let title = wide(t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"));
        let (style, ex) = phai_ui::form::frame("fixed_single", false, false, true, false);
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
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 860), bottom: win::px(hwnd, 520) };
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
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/start_window.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> StartWindowUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((860, 520));
        let font_heading = win::font(hwnd, 18, false);
        let heading = win::label(hwnd, t("What would you like to do?"), CONTROL_HEADING, font_heading);
        win::set_css(heading, "", "heading");
        layout.add(heading, Item { bounds: Rect::new(24, 24, 812, 40), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let recent_label = win::label(hwnd, t("Open recent"), CONTROL_RECENT_LABEL, font);
        win::set_css(recent_label, "", "recent_label");
        let _ = win::set_own_style(recent_label, "font-weight: bold");
        layout.add(recent_label, Item { bounds: Rect::new(24, 80, 488, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let find = win::edit(hwnd, "", CONTROL_FIND, font, false);
        win::set_css(find, "", "find");
        phai_ui::props::placeholder(find, t("Search recent"));
        layout.add(find, Item { bounds: Rect::new(24, 110, 488, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let recent = win::list(hwnd, CONTROL_RECENT, font, &[(t("Name"), 190), (t("Folder"), 277)]);
        win::set_css(recent, "", "recent");
        layout.add(recent, Item { bounds: Rect::new(24, 142, 488, 292), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let recent_menu = hwnd;
        let begin_label = win::label(hwnd, t("Get started"), CONTROL_BEGIN_LABEL, font);
        win::set_css(begin_label, "", "begin_label");
        let _ = win::set_own_style(begin_label, "font-weight: bold");
        layout.add(begin_label, Item { bounds: Rect::new(536, 80, 300, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let clone = win::button(hwnd, t("Clone a repository..."), CONTROL_CLONE, font, false);
        win::set_css(clone, "", "clone");
        layout.add(clone, Item { bounds: Rect::new(536, 110, 300, 48), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let open_file = win::button(hwnd, t("Open a form or code file..."), CONTROL_OPEN_FILE, font, false);
        win::set_css(open_file, "", "open_file");
        layout.add(open_file, Item { bounds: Rect::new(536, 168, 300, 48), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let new_project = win::button(hwnd, t("Create a new project..."), CONTROL_NEW_PROJECT, font, false);
        win::set_css(new_project, "", "new_project");
        layout.add(new_project, Item { bounds: Rect::new(536, 226, 300, 48), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let go_on = win::button(hwnd, t("Continue without code →"), CONTROL_GO_ON, font, false);
        win::set_css(go_on, "", "go_on");
        layout.add(go_on, Item { bounds: Rect::new(536, 284, 300, 48), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let options = phai_ui::extra::link_label(hwnd, t("Options..."), CONTROL_OPTIONS, font);
        win::set_css(options, "", "options");
        layout.add(options, Item { bounds: Rect::new(536, 350, 140, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let about = phai_ui::extra::link_label(hwnd, t("About Phai Studio"), CONTROL_ABOUT, font);
        win::set_css(about, "", "about");
        layout.add(about, Item { bounds: Rect::new(686, 350, 150, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let open = win::button(hwnd, t("Open"), CONTROL_OPEN, font, false);
        win::set_css(open, "", "open");
        win::set_held(open, true);
        layout.add(open, Item { bounds: Rect::new(536, 400, 100, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let tip = win::label(hwnd, t(""), CONTROL_TIP, font);
        win::set_css(tip, "muted", "tip");
        layout.add(tip, Item { bounds: Rect::new(24, 442, 702, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let next_tip = win::button(hwnd, t("Next tip"), CONTROL_NEXT_TIP, font, false);
        win::set_css(next_tip, "", "next_tip");
        layout.add(next_tip, Item { bounds: Rect::new(736, 442, 100, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let show = win::checkbox(hwnd, t("Show this window when Phai Studio starts"), CONTROL_SHOW, font, false);
        win::set_css(show, "", "show");
        layout.add(show, Item { bounds: Rect::new(24, 480, 812, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        phai_ui::events::hook(recent, hwnd, 2003, phai_ui::events::bit(phai_ui::events::DOUBLE_CLICK), false);
        StartWindowUi {
            hwnd,
            font,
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

    /// Context menu item `item` (its name in the form) shown, or left out the next time its menu opens - Visible. A separator
    /// left at an end of the menu, or beside another, goes too.
    pub fn set_menu_item_visible(&self, item: &str, on: bool) {
        phai_ui::popup::set_visible(self.hwnd, item, on)
    }

    /// Whether context menu item `item` is visible: as the program set it, or as the form has it.
    pub fn menu_item_visible(&self, item: &str) -> bool {
        phai_ui::popup::visible(self.hwnd, item, !matches!(item, "unpin"))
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

    /// From any thread: `f` runs on the window's thread with the program's StartWindow and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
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

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"));
        win::set_text(self.heading, t("What would you like to do?"));
        win::set_text(self.recent_label, t("Open recent"));
        phai_ui::props::placeholder(self.find.hwnd(), t("Search recent"));
        win::set_text(self.begin_label, t("Get started"));
        win::set_text(self.clone, t("Clone a repository..."));
        win::set_text(self.open_file, t("Open a form or code file..."));
        win::set_text(self.new_project, t("Create a new project..."));
        win::set_text(self.go_on, t("Continue without code →"));
        self.options.set_link_text(t("Options..."));
        self.about.set_link_text(t("About Phai Studio"));
        win::set_text(self.open, t("Open"));
        win::set_text(self.tip, t(""));
        win::set_text(self.next_tip, t("Next tip"));
        win::set_text(self.show, t("Show this window when Phai Studio starts"));
    }
}

extern "system" fn proc_<E: StartWindowEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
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
                1 => phai_ui::form::click(ui.open.hwnd()), // Enter: AcceptButton
                2 => phai_ui::form::click(ui.go_on.hwnd()), // Escape: CancelButton
                ID_PIN => events.pin(ui),
                ID_UNPIN => events.unpin(ui),
                ID_FORGET => events.forget(ui),
                CONTROL_FIND if code == 0x0300 => events.find_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_CLONE if code == 0 => events.clone_clicked(ui),
                CONTROL_OPEN_FILE if code == 0 => events.open_file_clicked(ui),
                CONTROL_NEW_PROJECT if code == 0 => events.new_project_clicked(ui),
                CONTROL_GO_ON if code == 0 => events.go_on_clicked(ui),
                CONTROL_OPEN if code == 0 => events.open_clicked(ui),
                CONTROL_NEXT_TIP if code == 0 => events.next_tip_clicked(ui),
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_CONTEXTMENU => {
            let from = w.0 as isize;
            let (x, y) = (win::loword(l.0 as usize) as i16 as i32, win::hiword(l.0 as usize) as i16 as i32);
            if from == host.ui.recent.hwnd().0 as isize {
                host.events.recent_menu_opening(&host.ui);
                phai_ui::popup::show(hwnd, x, y, &vec![phai_ui::popup::Item { name: "pin", id: ID_PIN, label: t("Pin to the top"), ..Default::default() }, phai_ui::popup::Item { name: "unpin", id: ID_UNPIN, label: t("Unpin"), hidden: true, ..Default::default() }, phai_ui::popup::Item { name: "forget", id: ID_FORGET, label: t("Remove from the list"), ..Default::default() }]);
                return LRESULT(0);
            }
            win::def(hwnd, msg, w, l)
        }
        wm::WM_NOTIFY => {
            use windows::Win32::UI::Controls as cc;
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            let Host { ui, events, .. } = host;
            if hdr.idFrom == CONTROL_OPTIONS as usize && (hdr.code == cc::NM_CLICK || hdr.code == cc::NM_RETURN) {
                events.options_clicked(ui);
            }
            if hdr.idFrom == CONTROL_ABOUT as usize && (hdr.code == cc::NM_CLICK || hdr.code == cc::NM_RETURN) {
                events.about_clicked(ui);
            }
            win::def(hwnd, msg, w, l)
        }
        phai_ui::events::WM_EVENT => {
            let Host { ui, events, .. } = host;
            match phai_ui::events::decode(w) {
                (CONTROL_RECENT, phai_ui::events::DOUBLE_CLICK) => events.open_clicked(ui),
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
            phai_ui::popup::forget(hwnd);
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
