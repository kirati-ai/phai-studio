// Made by Phai Studio from new_project.phf - do not change this file; change the form.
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
    "New Project",
    "What kind of project?",
    "Search templates",
    "Template",
    "Next...",
    "Cancel",
];

const ID_SEARCH_CHANGED: i32 = 1000;
const ID_LANGUAGE_CHANGED: i32 = 1001;
const ID_TEMPLATE_CHOSEN: i32 = 1002;
const ID_NEXT_CLICKED: i32 = 1003;
const ID_CANCEL_CLICKED: i32 = 1004;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_HEAD: i32 = 2000;
const CONTROL_SEARCH: i32 = 2001;
const CONTROL_LANGUAGE: i32 = 2002;
const CONTROL_TEMPLATES: i32 = 2003;
const CONTROL_CARD: i32 = 2004;
const CONTROL_BIG: i32 = 2005;
const CONTROL_GROUP: i32 = 2006;
const CONTROL_NAME: i32 = 2007;
const CONTROL_ABOUT: i32 = 2008;
const CONTROL_RULE: i32 = 2009;
const CONTROL_NEXT: i32 = 2010;
const CONTROL_CANCEL: i32 = 2011;

/// The window and every control in it, by the ids the form gives them.
pub struct NewProjectUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The Label `head` on this window: `ui.head.` lists what it can do.
    /// ไทย: Label ชื่อ head บนหน้าต่างนี้ - พิมพ์ ui.head. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub head: phai_ui::ctl::Label,
    /// The TextBox `search` on this window: `ui.search.` lists what it can do.
    /// ไทย: TextBox ชื่อ search บนหน้าต่างนี้ - พิมพ์ ui.search. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub search: phai_ui::ctl::TextBox,
    /// The ComboBox `language` on this window: `ui.language.` lists what it can do.
    /// ไทย: ComboBox ชื่อ language บนหน้าต่างนี้ - พิมพ์ ui.language. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub language: phai_ui::ctl::ComboBox,
    /// The ListView `templates` on this window: `ui.templates.` lists what it can do.
    /// ไทย: ListView ชื่อ templates บนหน้าต่างนี้ - พิมพ์ ui.templates. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub templates: phai_ui::ctl::ListView,
    /// The Panel `card` on this window: `ui.card.` lists what it can do.
    /// ไทย: Panel ชื่อ card บนหน้าต่างนี้ - พิมพ์ ui.card. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub card: phai_ui::ctl::Panel,
    /// The PictureBox `big` on this window: `ui.big.` lists what it can do.
    /// ไทย: PictureBox ชื่อ big บนหน้าต่างนี้ - พิมพ์ ui.big. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub big: phai_ui::ctl::PictureBox,
    /// The Label `group` on this window: `ui.group.` lists what it can do.
    /// ไทย: Label ชื่อ group บนหน้าต่างนี้ - พิมพ์ ui.group. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub group: phai_ui::ctl::Label,
    /// The Label `name` on this window: `ui.name.` lists what it can do.
    /// ไทย: Label ชื่อ name บนหน้าต่างนี้ - พิมพ์ ui.name. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub name: phai_ui::ctl::Label,
    /// The Label `about` on this window: `ui.about.` lists what it can do.
    /// ไทย: Label ชื่อ about บนหน้าต่างนี้ - พิมพ์ ui.about. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub about: phai_ui::ctl::Label,
    /// The Panel `rule` on this window: `ui.rule.` lists what it can do.
    /// ไทย: Panel ชื่อ rule บนหน้าต่างนี้ - พิมพ์ ui.rule. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub rule: phai_ui::ctl::Panel,
    /// The Button `next` on this window: `ui.next.` lists what it can do.
    /// ไทย: Button ชื่อ next บนหน้าต่างนี้ - พิมพ์ ui.next. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub next: phai_ui::ctl::Button,
    /// The Button `cancel` on this window: `ui.cancel.` lists what it can do.
    /// ไทย: Button ชื่อ cancel บนหน้าต่างนี้ - พิมพ์ ui.cancel. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub cancel: phai_ui::ctl::Button,
    layout: Layout,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait NewProjectEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &NewProjectUi) {}
    fn search_changed(&mut self, ui: &NewProjectUi) {}
    fn language_changed(&mut self, ui: &NewProjectUi) {}
    fn template_chosen(&mut self, ui: &NewProjectUi) {}
    fn next_clicked(&mut self, ui: &NewProjectUi) {}
    fn cancel_clicked(&mut self, ui: &NewProjectUi) {}
    fn shown(&mut self, ui: &NewProjectUi) {}
}

struct Host<E> {
    ui: NewProjectUi,
    events: E,
    /// The program's main window: the program ends with it.
    main: bool,
}

impl NewProjectUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: NewProjectEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: NewProjectEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: NewProjectEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: NewProjectEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: NewProjectEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: NewProjectEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: NewProjectEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.NewProject", Some(proc_::<E>), None);
        let title = wide(t("New Project"));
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
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 1040), bottom: win::px(hwnd, 640) };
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
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/new_project.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> NewProjectUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((1040, 640));
        let head = win::label(hwnd, t("What kind of project?"), CONTROL_HEAD, font);
        win::set_css(head, "", "head");
        let _ = win::set_own_style(head, "font-weight: bold");
        layout.add(head, Item { bounds: Rect::new(20, 14, 480, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let search = win::edit(hwnd, "", CONTROL_SEARCH, font, false);
        win::set_css(search, "", "search");
        phai_ui::props::placeholder(search, t("Search templates"));
        layout.add(search, Item { bounds: Rect::new(20, 44, 256, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let language = win::combo_with(hwnd, CONTROL_LANGUAGE, font, &[], false);
        win::set_css(language, "", "language");
        layout.add(language, Item { bounds: Rect::new(284, 44, 216, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let templates = win::list(hwnd, CONTROL_TEMPLATES, font, &[(t("Template"), 200)]);
        win::set_css(templates, "", "templates");
        layout.add(templates, Item { bounds: Rect::new(12, 82, 496, 490), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let card = win::panel(hwnd, CONTROL_CARD, false);
        win::set_css(card, "card", "card");
        layout.add(card, Item { bounds: Rect::new(520, 16, 500, 556), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let big = phai_ui::picture::picture(hwnd, CONTROL_BIG, "");
        win::set_css(big, "", "big");
        phai_ui::props::size_mode(big, "zoom");
        layout.add(big, Item { bounds: Rect::new(536, 32, 468, 320), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let group = win::label(hwnd, t(""), CONTROL_GROUP, font);
        win::set_css(group, "muted", "group");
        let _ = win::set_own_style(group, "font-weight: bold");
        layout.add(group, Item { bounds: Rect::new(540, 372, 460, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let font_name = win::font(hwnd, 14, false);
        let name = win::label(hwnd, t(""), CONTROL_NAME, font_name);
        win::set_css(name, "", "name");
        let _ = win::set_own_style(name, "font-weight: bold");
        layout.add(name, Item { bounds: Rect::new(540, 396, 460, 34), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let about = win::label(hwnd, t(""), CONTROL_ABOUT, font);
        win::set_css(about, "wrap", "about");
        layout.add(about, Item { bounds: Rect::new(540, 436, 460, 116), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let rule = win::panel(hwnd, CONTROL_RULE, false);
        win::set_css(rule, "line", "rule");
        layout.add(rule, Item { bounds: Rect::new(0, 581, 1040, 1), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let next = win::button(hwnd, t("Next..."), CONTROL_NEXT, font, false);
        win::set_css(next, "primary", "next");
        layout.add(next, Item { bounds: Rect::new(804, 594, 104, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let cancel = win::button(hwnd, t("Cancel"), CONTROL_CANCEL, font, false);
        win::set_css(cancel, "", "cancel");
        layout.add(cancel, Item { bounds: Rect::new(916, 594, 104, 30), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        phai_ui::events::hook(templates, hwnd, 2003, phai_ui::events::bit(phai_ui::events::DOUBLE_CLICK), false);
        NewProjectUi {
            hwnd,
            font,
            head: phai_ui::ctl::Label(head),
            search: phai_ui::ctl::TextBox(search),
            language: phai_ui::ctl::ComboBox(language),
            templates: phai_ui::ctl::ListView(templates),
            card: phai_ui::ctl::Panel(card),
            big: phai_ui::ctl::PictureBox(big),
            group: phai_ui::ctl::Label(group),
            name: phai_ui::ctl::Label(name),
            about: phai_ui::ctl::Label(about),
            rule: phai_ui::ctl::Panel(rule),
            next: phai_ui::ctl::Button(next),
            cancel: phai_ui::ctl::Button(cancel),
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

    /// From any thread: `f` runs on the window's thread with the program's NewProject and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: NewProjectEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &NewProjectUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<NewProjectUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: NewProjectEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &NewProjectUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<NewProjectUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("New Project"));
        win::set_text(self.head, t("What kind of project?"));
        phai_ui::props::placeholder(self.search.hwnd(), t("Search templates"));
        win::set_text(self.group, t(""));
        win::set_text(self.name, t(""));
        win::set_text(self.about, t(""));
        win::set_text(self.next, t("Next..."));
        win::set_text(self.cancel, t("Cancel"));
    }
}

extern "system" fn proc_<E: NewProjectEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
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
                1 => phai_ui::form::click(ui.next.hwnd()), // Enter: AcceptButton
                2 => phai_ui::form::click(ui.cancel.hwnd()), // Escape: CancelButton
                CONTROL_SEARCH if code == 0x0300 => events.search_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_LANGUAGE if code == 1 => events.language_changed(ui), // CBN_SELCHANGE
                CONTROL_NEXT if code == 0 => events.next_clicked(ui),
                CONTROL_CANCEL if code == 0 => events.cancel_clicked(ui),
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_NOTIFY => {
            use windows::Win32::UI::Controls as cc;
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            let Host { ui, events, .. } = host;
            if hdr.idFrom == CONTROL_TEMPLATES as usize && hdr.code == cc::LVN_ITEMCHANGED {
                let it = unsafe { &*(l.0 as *const cc::NMLISTVIEW) };
                if it.uNewState & cc::LVIS_SELECTED.0 != 0 && it.uOldState & cc::LVIS_SELECTED.0 == 0 {
                    events.template_chosen(ui);
                }
            }
            win::def(hwnd, msg, w, l)
        }
        phai_ui::events::WM_EVENT => {
            let Host { ui, events, .. } = host;
            match phai_ui::events::decode(w) {
                (CONTROL_TEMPLATES, phai_ui::events::DOUBLE_CLICK) => events.next_clicked(ui),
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
