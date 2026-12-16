// Made by Phai Studio from about.phf - do not change this file; change the form.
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
    "About Phai Studio",
    "สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio",
    "Version",
    "License terms",
    "Source code",
    "Report a problem",
    "A free RAD studio for Windows programs in Rust: draw the forms, style them with CSS, write what happens in Rust.",
    "Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)",
    "Works with:",
    "Tool",
    "Copy info",
    "Every version here, for a problem report",
    "Check for updates",
    "Free to use for any work, programs you sell included. Phai Studio itself is under the PolyForm Perimeter License 1.0.1: it may not be made into a product that competes with it. The libraries that go into your programs are MIT. The Phai Studio name and bamboo logo are Monrak Net's.",
    "OK",
];

const ID_SITE_CLICKED: i32 = 1000;
const ID_LICENSE_CLICKED: i32 = 1001;
const ID_SOURCE_CLICKED: i32 = 1002;
const ID_ISSUES_CLICKED: i32 = 1003;
const ID_COPY_CLICKED: i32 = 1004;
const ID_UPDATES_CLICKED: i32 = 1005;
const ID_PUMP_TICKED: i32 = 1006;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_ICON: i32 = 2000;
const CONTROL_NAME: i32 = 2001;
const CONTROL_VERSION: i32 = 2002;
const CONTROL_SITE: i32 = 2003;
const CONTROL_LICENSE: i32 = 2004;
const CONTROL_SOURCE: i32 = 2005;
const CONTROL_ISSUES: i32 = 2006;
const CONTROL_WHAT: i32 = 2007;
const CONTROL_WHO: i32 = 2008;
const CONTROL_WORKS: i32 = 2009;
const CONTROL_TOOLS: i32 = 2010;
const CONTROL_COPY: i32 = 2011;
const CONTROL_UPDATES: i32 = 2012;
const CONTROL_LICENSE_WORDS: i32 = 2013;
const CONTROL_OK: i32 = 2014;
const CONTROL_PUMP: i32 = 2015;

/// The window and every control in it, by the ids the form gives them.
pub struct AboutUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The PictureBox `icon` on this window: `ui.icon.` lists what it can do.
    /// ไทย: PictureBox ชื่อ icon บนหน้าต่างนี้ - พิมพ์ ui.icon. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub icon: phai_ui::ctl::PictureBox,
    /// The Label `name` on this window: `ui.name.` lists what it can do.
    /// ไทย: Label ชื่อ name บนหน้าต่างนี้ - พิมพ์ ui.name. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub name: phai_ui::ctl::Label,
    /// The Label `version` on this window: `ui.version.` lists what it can do.
    /// ไทย: Label ชื่อ version บนหน้าต่างนี้ - พิมพ์ ui.version. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub version: phai_ui::ctl::Label,
    /// The LinkLabel `site` on this window: `ui.site.` lists what it can do.
    /// ไทย: LinkLabel ชื่อ site บนหน้าต่างนี้ - พิมพ์ ui.site. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub site: phai_ui::ctl::LinkLabel,
    /// The LinkLabel `license` on this window: `ui.license.` lists what it can do.
    /// ไทย: LinkLabel ชื่อ license บนหน้าต่างนี้ - พิมพ์ ui.license. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub license: phai_ui::ctl::LinkLabel,
    /// The LinkLabel `source` on this window: `ui.source.` lists what it can do.
    /// ไทย: LinkLabel ชื่อ source บนหน้าต่างนี้ - พิมพ์ ui.source. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub source: phai_ui::ctl::LinkLabel,
    /// The LinkLabel `issues` on this window: `ui.issues.` lists what it can do.
    /// ไทย: LinkLabel ชื่อ issues บนหน้าต่างนี้ - พิมพ์ ui.issues. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub issues: phai_ui::ctl::LinkLabel,
    /// The Label `what` on this window: `ui.what.` lists what it can do.
    /// ไทย: Label ชื่อ what บนหน้าต่างนี้ - พิมพ์ ui.what. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub what: phai_ui::ctl::Label,
    /// The Label `who` on this window: `ui.who.` lists what it can do.
    /// ไทย: Label ชื่อ who บนหน้าต่างนี้ - พิมพ์ ui.who. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub who: phai_ui::ctl::Label,
    /// The Label `works` on this window: `ui.works.` lists what it can do.
    /// ไทย: Label ชื่อ works บนหน้าต่างนี้ - พิมพ์ ui.works. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub works: phai_ui::ctl::Label,
    /// The ListView `tools` on this window: `ui.tools.` lists what it can do.
    /// ไทย: ListView ชื่อ tools บนหน้าต่างนี้ - พิมพ์ ui.tools. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub tools: phai_ui::ctl::ListView,
    /// The Button `copy` on this window: `ui.copy.` lists what it can do.
    /// ไทย: Button ชื่อ copy บนหน้าต่างนี้ - พิมพ์ ui.copy. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub copy: phai_ui::ctl::Button,
    /// The Button `updates` on this window: `ui.updates.` lists what it can do.
    /// ไทย: Button ชื่อ updates บนหน้าต่างนี้ - พิมพ์ ui.updates. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub updates: phai_ui::ctl::Button,
    /// The Label `license_words` on this window: `ui.license_words.` lists what it can do.
    /// ไทย: Label ชื่อ license_words บนหน้าต่างนี้ - พิมพ์ ui.license_words. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub license_words: phai_ui::ctl::Label,
    /// The Button `ok` on this window: `ui.ok.` lists what it can do.
    /// ไทย: Button ชื่อ ok บนหน้าต่างนี้ - พิมพ์ ui.ok. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub ok: phai_ui::ctl::Button,
    /// The Timer `pump` on this window: `ui.pump.` lists what it can do.
    /// ไทย: Timer ชื่อ pump บนหน้าต่างนี้ - พิมพ์ ui.pump. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub pump: phai_ui::ctl::Timer,
    layout: Layout,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait AboutEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &AboutUi) {}
    fn site_clicked(&mut self, ui: &AboutUi) {}
    fn license_clicked(&mut self, ui: &AboutUi) {}
    fn source_clicked(&mut self, ui: &AboutUi) {}
    fn issues_clicked(&mut self, ui: &AboutUi) {}
    fn copy_clicked(&mut self, ui: &AboutUi) {}
    fn updates_clicked(&mut self, ui: &AboutUi) {}
    fn pump_ticked(&mut self, ui: &AboutUi) {}
    fn closed(&mut self, ui: &AboutUi) {}
}

struct Host<E> {
    ui: AboutUi,
    events: E,
    /// The program's main window: the program ends with it.
    main: bool,
}

impl AboutUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: AboutEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: AboutEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: AboutEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: AboutEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: AboutEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: AboutEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: AboutEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.About", Some(proc_::<E>), None);
        let title = wide(t("About Phai Studio"));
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
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 640), bottom: win::px(hwnd, 562) };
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
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/about.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> AboutUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((640, 562));
        let icon = phai_ui::picture::picture(hwnd, CONTROL_ICON, "");
        win::set_css(icon, "", "icon");
        layout.add(icon, Item { bounds: Rect::new(20, 20, 48, 48), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let font_name = win::font(hwnd, 16, false);
        let name = win::label(hwnd, t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"), CONTROL_NAME, font_name);
        win::set_css(name, "", "name");
        layout.add(name, Item { bounds: Rect::new(84, 16, 320, 36), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let version = win::label(hwnd, t("Version"), CONTROL_VERSION, font);
        win::set_css(version, "", "version");
        layout.add(version, Item { bounds: Rect::new(84, 52, 300, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let site = phai_ui::extra::link_label(hwnd, t(""), CONTROL_SITE, font);
        win::set_css(site, "", "site");
        layout.add(site, Item { bounds: Rect::new(430, 18, 190, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let license = phai_ui::extra::link_label(hwnd, t("License terms"), CONTROL_LICENSE, font);
        win::set_css(license, "", "license");
        layout.add(license, Item { bounds: Rect::new(430, 40, 190, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let source = phai_ui::extra::link_label(hwnd, t("Source code"), CONTROL_SOURCE, font);
        win::set_css(source, "", "source");
        layout.add(source, Item { bounds: Rect::new(430, 62, 190, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let issues = phai_ui::extra::link_label(hwnd, t("Report a problem"), CONTROL_ISSUES, font);
        win::set_css(issues, "", "issues");
        layout.add(issues, Item { bounds: Rect::new(430, 84, 190, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let what = win::label(hwnd, t("A free RAD studio for Windows programs in Rust: draw the forms, style them with CSS, write what happens in Rust."), CONTROL_WHAT, font);
        win::set_css(what, "", "what");
        layout.add(what, Item { bounds: Rect::new(20, 104, 600, 44), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let who = win::label(hwnd, t("Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)"), CONTROL_WHO, font);
        win::set_css(who, "", "who");
        layout.add(who, Item { bounds: Rect::new(20, 156, 600, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let works = win::label(hwnd, t("Works with:"), CONTROL_WORKS, font);
        win::set_css(works, "", "works");
        let _ = win::set_own_style(works, "font-weight: bold");
        layout.add(works, Item { bounds: Rect::new(20, 186, 300, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let tools = win::list(hwnd, CONTROL_TOOLS, font, &[(t("Tool"), 180), (t("Version"), 414)]);
        win::set_css(tools, "", "tools");
        layout.add(tools, Item { bounds: Rect::new(20, 210, 600, 172), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let copy = win::button(hwnd, t("Copy info"), CONTROL_COPY, font, false);
        win::set_css(copy, "", "copy");
        phai_ui::props::tooltip(copy, t("Every version here, for a problem report"));
        layout.add(copy, Item { bounds: Rect::new(20, 392, 160, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let updates = win::button(hwnd, t("Check for updates"), CONTROL_UPDATES, font, false);
        win::set_css(updates, "", "updates");
        layout.add(updates, Item { bounds: Rect::new(190, 392, 160, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let license_words = win::label(hwnd, t("Free to use for any work, programs you sell included. Phai Studio itself is under the PolyForm Perimeter License 1.0.1: it may not be made into a product that competes with it. The libraries that go into your programs are MIT. The Phai Studio name and bamboo logo are Monrak Net's."), CONTROL_LICENSE_WORDS, font);
        win::set_css(license_words, "muted", "license_words");
        layout.add(license_words, Item { bounds: Rect::new(20, 436, 600, 66), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let ok = win::button(hwnd, t("OK"), CONTROL_OK, font, false);
        win::set_css(ok, "primary", "ok");
        layout.add(ok, Item { bounds: Rect::new(520, 512, 100, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let pump = phai_ui::ctl::Timer::new(hwnd, CONTROL_PUMP, 100, true);
        AboutUi {
            hwnd,
            font,
            icon: phai_ui::ctl::PictureBox(icon),
            name: phai_ui::ctl::Label(name),
            version: phai_ui::ctl::Label(version),
            site: phai_ui::ctl::LinkLabel(site),
            license: phai_ui::ctl::LinkLabel(license),
            source: phai_ui::ctl::LinkLabel(source),
            issues: phai_ui::ctl::LinkLabel(issues),
            what: phai_ui::ctl::Label(what),
            who: phai_ui::ctl::Label(who),
            works: phai_ui::ctl::Label(works),
            tools: phai_ui::ctl::ListView(tools),
            copy: phai_ui::ctl::Button(copy),
            updates: phai_ui::ctl::Button(updates),
            license_words: phai_ui::ctl::Label(license_words),
            ok: phai_ui::ctl::Button(ok),
            pump,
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

    /// From any thread: `f` runs on the window's thread with the program's About and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: AboutEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &AboutUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<AboutUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: AboutEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &AboutUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<AboutUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("About Phai Studio"));
        win::set_text(self.name, t("สต\u{e39}ด\u{e34}โอไผ\u{e48} · Phai Studio"));
        win::set_text(self.version, t("Version"));
        self.site.set_link_text(t(""));
        self.license.set_link_text(t("License terms"));
        self.source.set_link_text(t("Source code"));
        self.issues.set_link_text(t("Report a problem"));
        win::set_text(self.what, t("A free RAD studio for Windows programs in Rust: draw the forms, style them with CSS, write what happens in Rust."));
        win::set_text(self.who, t("Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)"));
        win::set_text(self.works, t("Works with:"));
        win::set_text(self.copy, t("Copy info"));
        phai_ui::props::tooltip(self.copy.hwnd(), t("Every version here, for a problem report"));
        win::set_text(self.updates, t("Check for updates"));
        win::set_text(self.license_words, t("Free to use for any work, programs you sell included. Phai Studio itself is under the PolyForm Perimeter License 1.0.1: it may not be made into a product that competes with it. The libraries that go into your programs are MIT. The Phai Studio name and bamboo logo are Monrak Net's."));
        win::set_text(self.ok, t("OK"));
    }
}

extern "system" fn proc_<E: AboutEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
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
                2 => phai_ui::form::click(ui.ok.hwnd()), // Escape: CancelButton
                CONTROL_COPY if code == 0 => events.copy_clicked(ui),
                CONTROL_UPDATES if code == 0 => events.updates_clicked(ui),
                CONTROL_OK if code == 0 => { phai_ui::form::close_with(hwnd, phai_ui::form::DialogResult::Ok); }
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
        wm::WM_NOTIFY => {
            use windows::Win32::UI::Controls as cc;
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            let Host { ui, events, .. } = host;
            if hdr.idFrom == CONTROL_SITE as usize && (hdr.code == cc::NM_CLICK || hdr.code == cc::NM_RETURN) {
                events.site_clicked(ui);
            }
            if hdr.idFrom == CONTROL_LICENSE as usize && (hdr.code == cc::NM_CLICK || hdr.code == cc::NM_RETURN) {
                events.license_clicked(ui);
            }
            if hdr.idFrom == CONTROL_SOURCE as usize && (hdr.code == cc::NM_CLICK || hdr.code == cc::NM_RETURN) {
                events.source_clicked(ui);
            }
            if hdr.idFrom == CONTROL_ISSUES as usize && (hdr.code == cc::NM_CLICK || hdr.code == cc::NM_RETURN) {
                events.issues_clicked(ui);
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
