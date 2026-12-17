// Made by Phai Studio from find_results.phf - do not change this file; change the form.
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
    "Find Results",
    "Find what:",
    "Words to find in the project's files",
    "Match case",
    "Find All",
    "File",
    "Line",
    "Code",
];

const ID_FIND_CLICKED: i32 = 1000;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_WHAT_LABEL: i32 = 2000;
const CONTROL_WHAT: i32 = 2001;
const CONTROL_MATCH_CASE: i32 = 2002;
const CONTROL_FIND: i32 = 2003;
const CONTROL_SAID: i32 = 2004;
const CONTROL_ROWS: i32 = 2005;

/// The window and every control in it, by the ids the form gives them.
pub struct FindResultsUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The Label `what_label` on this window: `ui.what_label.` lists what it can do.
    /// ไทย: Label ชื่อ what_label บนหน้าต่างนี้ - พิมพ์ ui.what_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub what_label: phai_ui::ctl::Label,
    /// The TextBox `what` on this window: `ui.what.` lists what it can do.
    /// ไทย: TextBox ชื่อ what บนหน้าต่างนี้ - พิมพ์ ui.what. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub what: phai_ui::ctl::TextBox,
    /// The CheckBox `match_case` on this window: `ui.match_case.` lists what it can do.
    /// ไทย: CheckBox ชื่อ match_case บนหน้าต่างนี้ - พิมพ์ ui.match_case. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub match_case: phai_ui::ctl::CheckBox,
    /// The Button `find` on this window: `ui.find.` lists what it can do.
    /// ไทย: Button ชื่อ find บนหน้าต่างนี้ - พิมพ์ ui.find. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub find: phai_ui::ctl::Button,
    /// The Label `said` on this window: `ui.said.` lists what it can do.
    /// ไทย: Label ชื่อ said บนหน้าต่างนี้ - พิมพ์ ui.said. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub said: phai_ui::ctl::Label,
    /// The ListView `rows` on this window: `ui.rows.` lists what it can do.
    /// ไทย: ListView ชื่อ rows บนหน้าต่างนี้ - พิมพ์ ui.rows. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub rows: phai_ui::ctl::ListView,
    layout: Layout,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait FindResultsEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &FindResultsUi) {}
    fn find_clicked(&mut self, ui: &FindResultsUi) {}
    fn what_key(&mut self, ui: &FindResultsUi, e: &phai_ui::events::KeyEventArgs) {}
    fn row_opened(&mut self, ui: &FindResultsUi) {}
    fn rows_key(&mut self, ui: &FindResultsUi, e: &phai_ui::events::KeyEventArgs) {}
}

thread_local! {
    /// Each FindResults on a form: its window and its controls, for the form's code ([`FindResultsUi::with`]).
    static PLACED: std::cell::RefCell<std::collections::HashMap<isize, *const FindResultsUi>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

struct Host<E> {
    ui: FindResultsUi,
    events: E,
    /// The program's main window: the program ends with it.
    main: bool,
}

impl FindResultsUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: FindResultsEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: FindResultsEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: FindResultsEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: FindResultsEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: FindResultsEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: FindResultsEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    /// Puts this user control on `parent` - a form, or a panel on it - as control `id`, at its
    /// own size; the form places it. Its controls answer to `events`, its own code.
    pub fn create_in<E: FindResultsEvents + 'static>(parent: HWND, id: i32, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.FindResults", Some(proc_::<E>), None);
        unsafe {
            let style = wm::WS_CHILD | wm::WS_VISIBLE | wm::WS_CLIPCHILDREN | wm::WS_CLIPSIBLINGS | wm::WS_TABSTOP;
            let hwnd = wm::CreateWindowExW(wm::WS_EX_CONTROLPARENT, PCWSTR(class.as_ptr()), PCWSTR::null(), style, 0, 0, win::px(parent, 800), win::px(parent, 300), Some(parent), Some(wm::HMENU(id as isize as *mut _)), Some(win::instance()), None).unwrap_or_default();
            let ui = Self::build(hwnd);
            let host = Box::new(Host { ui, events, main: false });
            let at: *const FindResultsUi = &host.ui;
            PLACED.with(|m| m.borrow_mut().insert(hwnd.0 as isize, at));
            let mut host = host;
            // Its first WM_SIZE came before it had its controls: laid out now.
            host.ui.layout.apply(hwnd);
            host.events.loaded(&host.ui);
            win::set_state(hwnd, host);
            hwnd
        }
    }

    /// The controls of the FindResults that is window `h`, for the form it is on: `f` given them.
    /// None when `h` is not one.
    pub fn with<R>(h: impl Into<HWND>, f: impl FnOnce(&FindResultsUi) -> R) -> Option<R> {
        let h: HWND = h.into();
        let at = PLACED.with(|m| m.borrow().get(&(h.0 as isize)).copied())?;
        // Its window's state holds it until the window is gone, and it leaves the map then.
        Some(f(unsafe { &*at }))
    }

    /// Tells the form it is on that it changed: the form's `on_change` for it runs - as a
    /// UserControl raising its own event.
    pub fn notify_parent(&self) {
        unsafe {
            let id = wm::GetDlgCtrlID(self.hwnd) as usize & 0xFFFF;
            if let Ok(parent) = wm::GetParent(self.hwnd) {
                wm::SendMessageW(parent, wm::WM_COMMAND, Some(WPARAM(id | (0x0300 << 16))), Some(LPARAM(self.hwnd.0 as isize)));
            }
        }
    }

    fn make<E: FindResultsEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.FindResults", Some(proc_::<E>), None);
        let title = wide(t("Find Results"));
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
            win::set_state(hwnd, host);
            win::theme_frame(hwnd);
            let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;
            let ex = wm::GetWindowLongW(hwnd, wm::GWL_EXSTYLE) as u32;
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 800), bottom: win::px(hwnd, 300) };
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
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/find_results.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> FindResultsUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((800, 300));
        let what_label = win::label(hwnd, t("Find what:"), CONTROL_WHAT_LABEL, font);
        win::set_css(what_label, "", "what_label");
        layout.add(what_label, Item { bounds: Rect::new(6, 6, 84, 20), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let what = win::edit(hwnd, "", CONTROL_WHAT, font, false);
        win::set_css(what, "", "what");
        phai_ui::props::placeholder(what, t("Words to find in the project's files"));
        layout.add(what, Item { bounds: Rect::new(92, 2, 260, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let match_case = win::checkbox(hwnd, t("Match case"), CONTROL_MATCH_CASE, font, false);
        win::set_css(match_case, "", "match_case");
        layout.add(match_case, Item { bounds: Rect::new(360, 2, 120, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let find = win::button(hwnd, t("Find All"), CONTROL_FIND, font, false);
        win::set_css(find, "primary", "find");
        layout.add(find, Item { bounds: Rect::new(484, 2, 100, 24), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let said = win::label(hwnd, t(""), CONTROL_SAID, font);
        win::set_css(said, "muted", "said");
        layout.add(said, Item { bounds: Rect::new(592, 4, 204, 20), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let rows = win::list(hwnd, CONTROL_ROWS, font, &[(t("File"), 220), (t("Line"), 60), (t("Code"), 500)]);
        win::set_css(rows, "", "rows");
        phai_ui::props::multi_select(rows, false);
        layout.add(rows, Item { bounds: Rect::new(0, 28, 800, 272), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        phai_ui::events::hook(what, hwnd, 2001, phai_ui::events::bit(phai_ui::events::KEY_DOWN), false);
        phai_ui::events::hook(rows, hwnd, 2005, phai_ui::events::bit(phai_ui::events::DOUBLE_CLICK) | phai_ui::events::bit(phai_ui::events::KEY_DOWN), false);
        FindResultsUi {
            hwnd,
            font,
            what_label: phai_ui::ctl::Label(what_label),
            what: phai_ui::ctl::TextBox(what),
            match_case: phai_ui::ctl::CheckBox(match_case),
            find: phai_ui::ctl::Button(find),
            said: phai_ui::ctl::Label(said),
            rows: phai_ui::ctl::ListView(rows),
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

    /// From any thread: `f` runs on the window's thread with the program's FindResults and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: FindResultsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &FindResultsUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<FindResultsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: FindResultsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &FindResultsUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<FindResultsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("Find Results"));
        win::set_text(self.what_label, t("Find what:"));
        phai_ui::props::placeholder(self.what.hwnd(), t("Words to find in the project's files"));
        win::set_text(self.match_case, t("Match case"));
        win::set_text(self.find, t("Find All"));
        win::set_text(self.said, t(""));
    }
}

extern "system" fn proc_<E: FindResultsEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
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
                CONTROL_FIND if code == 0 => events.find_clicked(ui),
                _ => {}
            }
            LRESULT(0)
        }
        phai_ui::events::WM_EVENT => {
            let Host { ui, events, .. } = host;
            match phai_ui::events::decode(w) {
                (CONTROL_WHAT, phai_ui::events::KEY_DOWN) => events.what_key(ui, unsafe { phai_ui::events::args::<phai_ui::events::KeyEventArgs>(l) }),
                (CONTROL_ROWS, phai_ui::events::DOUBLE_CLICK) => events.row_opened(ui),
                (CONTROL_ROWS, phai_ui::events::KEY_DOWN) => events.rows_key(ui, unsafe { phai_ui::events::args::<phai_ui::events::KeyEventArgs>(l) }),
                _ => {}
            }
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
            PLACED.with(|m| m.borrow_mut().remove(&(hwnd.0 as isize)));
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
