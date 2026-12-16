// Made by Phai Studio from git_changes.phf - do not change this file; change the form.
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
    "Git Changes",
    "Status",
    "Staged",
    "File",
    "Message:",
    "Commit All",
    "Stage",
    "The files chosen go in the next commit",
    "Unstage",
    "The files chosen come out of the next commit",
    "Pull",
    "Push",
    "Refresh",
    "Close",
];

const ID_COMMIT_CLICKED: i32 = 1000;
const ID_STAGE_CLICKED: i32 = 1001;
const ID_UNSTAGE_CLICKED: i32 = 1002;
const ID_PULL_CLICKED: i32 = 1003;
const ID_PUSH_CLICKED: i32 = 1004;
const ID_REFRESH_CLICKED: i32 = 1005;
const ID_CLOSE_CLICKED: i32 = 1006;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_BRANCH: i32 = 2000;
const CONTROL_FILES: i32 = 2001;
const CONTROL_MESSAGE_LABEL: i32 = 2002;
const CONTROL_MESSAGE: i32 = 2003;
const CONTROL_COMMIT: i32 = 2004;
const CONTROL_STAGE: i32 = 2005;
const CONTROL_UNSTAGE: i32 = 2006;
const CONTROL_PULL: i32 = 2007;
const CONTROL_PUSH: i32 = 2008;
const CONTROL_REFRESH: i32 = 2009;
const CONTROL_CLOSE: i32 = 2010;
const CONTROL_OUTPUT: i32 = 2011;

/// The window and every control in it, by the ids the form gives them.
pub struct GitChangesUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The Label `branch` on this window: `ui.branch.` lists what it can do.
    /// ไทย: Label ชื่อ branch บนหน้าต่างนี้ - พิมพ์ ui.branch. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub branch: phai_ui::ctl::Label,
    /// The ListView `files` on this window: `ui.files.` lists what it can do.
    /// ไทย: ListView ชื่อ files บนหน้าต่างนี้ - พิมพ์ ui.files. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub files: phai_ui::ctl::ListView,
    /// The Label `message_label` on this window: `ui.message_label.` lists what it can do.
    /// ไทย: Label ชื่อ message_label บนหน้าต่างนี้ - พิมพ์ ui.message_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub message_label: phai_ui::ctl::Label,
    /// The TextBox `message` on this window: `ui.message.` lists what it can do.
    /// ไทย: TextBox ชื่อ message บนหน้าต่างนี้ - พิมพ์ ui.message. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub message: phai_ui::ctl::TextBox,
    /// The Button `commit` on this window: `ui.commit.` lists what it can do.
    /// ไทย: Button ชื่อ commit บนหน้าต่างนี้ - พิมพ์ ui.commit. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub commit: phai_ui::ctl::Button,
    /// The Button `stage` on this window: `ui.stage.` lists what it can do.
    /// ไทย: Button ชื่อ stage บนหน้าต่างนี้ - พิมพ์ ui.stage. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub stage: phai_ui::ctl::Button,
    /// The Button `unstage` on this window: `ui.unstage.` lists what it can do.
    /// ไทย: Button ชื่อ unstage บนหน้าต่างนี้ - พิมพ์ ui.unstage. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub unstage: phai_ui::ctl::Button,
    /// The Button `pull` on this window: `ui.pull.` lists what it can do.
    /// ไทย: Button ชื่อ pull บนหน้าต่างนี้ - พิมพ์ ui.pull. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub pull: phai_ui::ctl::Button,
    /// The Button `push` on this window: `ui.push.` lists what it can do.
    /// ไทย: Button ชื่อ push บนหน้าต่างนี้ - พิมพ์ ui.push. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub push: phai_ui::ctl::Button,
    /// The Button `refresh` on this window: `ui.refresh.` lists what it can do.
    /// ไทย: Button ชื่อ refresh บนหน้าต่างนี้ - พิมพ์ ui.refresh. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub refresh: phai_ui::ctl::Button,
    /// The Button `close` on this window: `ui.close.` lists what it can do.
    /// ไทย: Button ชื่อ close บนหน้าต่างนี้ - พิมพ์ ui.close. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub close: phai_ui::ctl::Button,
    /// The TextBox `output` on this window: `ui.output.` lists what it can do.
    /// ไทย: TextBox ชื่อ output บนหน้าต่างนี้ - พิมพ์ ui.output. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub output: phai_ui::ctl::TextBox,
    layout: Layout,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait GitChangesEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &GitChangesUi) {}
    fn commit_clicked(&mut self, ui: &GitChangesUi) {}
    fn stage_clicked(&mut self, ui: &GitChangesUi) {}
    fn unstage_clicked(&mut self, ui: &GitChangesUi) {}
    fn pull_clicked(&mut self, ui: &GitChangesUi) {}
    fn push_clicked(&mut self, ui: &GitChangesUi) {}
    fn refresh_clicked(&mut self, ui: &GitChangesUi) {}
    fn close_clicked(&mut self, ui: &GitChangesUi) {}
    fn closed(&mut self, ui: &GitChangesUi) {}
    fn file_opened(&mut self, ui: &GitChangesUi) {}
}

struct Host<E> {
    ui: GitChangesUi,
    events: E,
    /// The program's main window: the program ends with it.
    main: bool,
}

impl GitChangesUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: GitChangesEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: GitChangesEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: GitChangesEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: GitChangesEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: GitChangesEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: GitChangesEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: GitChangesEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.GitChanges", Some(proc_::<E>), None);
        let title = wide(t("Git Changes"));
        let (style, ex) = phai_ui::form::frame("sizable", false, false, true, false);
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
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 800), bottom: win::px(hwnd, 620) };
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
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/git_changes.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> GitChangesUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((800, 620));
        let branch = win::label(hwnd, t(""), CONTROL_BRANCH, font);
        win::set_css(branch, "", "branch");
        let _ = win::set_own_style(branch, "font-weight: bold");
        layout.add(branch, Item { bounds: Rect::new(12, 12, 776, 22), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let files = win::list(hwnd, CONTROL_FILES, font, &[(t("Status"), 96), (t("Staged"), 100), (t("File"), 540)]);
        win::set_css(files, "", "files");
        layout.add(files, Item { bounds: Rect::new(12, 40, 776, 262), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: true } });
        let message_label = win::label(hwnd, t("Message:"), CONTROL_MESSAGE_LABEL, font);
        win::set_css(message_label, "", "message_label");
        layout.add(message_label, Item { bounds: Rect::new(12, 308, 776, 20), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        let message = win::textarea_with(hwnd, "", CONTROL_MESSAGE, font, true, "vertical");
        win::set_css(message, "", "message");
        layout.add(message, Item { bounds: Rect::new(12, 330, 776, 64), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        let commit = win::button(hwnd, t("Commit All"), CONTROL_COMMIT, font, false);
        win::set_css(commit, "primary", "commit");
        layout.add(commit, Item { bounds: Rect::new(12, 402, 168, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let stage = win::button(hwnd, t("Stage"), CONTROL_STAGE, font, false);
        win::set_css(stage, "", "stage");
        phai_ui::props::tooltip(stage, t("The files chosen go in the next commit"));
        layout.add(stage, Item { bounds: Rect::new(186, 402, 96, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let unstage = win::button(hwnd, t("Unstage"), CONTROL_UNSTAGE, font, false);
        win::set_css(unstage, "", "unstage");
        phai_ui::props::tooltip(unstage, t("The files chosen come out of the next commit"));
        layout.add(unstage, Item { bounds: Rect::new(288, 402, 96, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let pull = win::button(hwnd, t("Pull"), CONTROL_PULL, font, false);
        win::set_css(pull, "", "pull");
        layout.add(pull, Item { bounds: Rect::new(390, 402, 96, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let push = win::button(hwnd, t("Push"), CONTROL_PUSH, font, false);
        win::set_css(push, "", "push");
        layout.add(push, Item { bounds: Rect::new(492, 402, 96, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let refresh = win::button(hwnd, t("Refresh"), CONTROL_REFRESH, font, false);
        win::set_css(refresh, "", "refresh");
        layout.add(refresh, Item { bounds: Rect::new(594, 402, 96, 30), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let close = win::button(hwnd, t("Close"), CONTROL_CLOSE, font, false);
        win::set_css(close, "", "close");
        layout.add(close, Item { bounds: Rect::new(700, 402, 88, 30), dock: Dock::None, anchor: Anchor { left: false, top: false, right: true, bottom: true } });
        let font_output = win::font(hwnd, 8, false);
        let output = win::textarea_with(hwnd, "", CONTROL_OUTPUT, font_output, false, "both");
        win::set_css(output, "readonly", "output");
        let _ = win::set_own_style(output, "font-family: Cascadia Mono");
        phai_ui::props::read_only(output, true);
        layout.add(output, Item { bounds: Rect::new(12, 440, 776, 168), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        phai_ui::events::hook(files, hwnd, 2001, phai_ui::events::bit(phai_ui::events::DOUBLE_CLICK), false);
        GitChangesUi {
            hwnd,
            font,
            branch: phai_ui::ctl::Label(branch),
            files: phai_ui::ctl::ListView(files),
            message_label: phai_ui::ctl::Label(message_label),
            message: phai_ui::ctl::TextBox(message),
            commit: phai_ui::ctl::Button(commit),
            stage: phai_ui::ctl::Button(stage),
            unstage: phai_ui::ctl::Button(unstage),
            pull: phai_ui::ctl::Button(pull),
            push: phai_ui::ctl::Button(push),
            refresh: phai_ui::ctl::Button(refresh),
            close: phai_ui::ctl::Button(close),
            output: phai_ui::ctl::TextBox(output),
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

    /// From any thread: `f` runs on the window's thread with the program's GitChanges and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: GitChangesEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &GitChangesUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<GitChangesUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: GitChangesEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &GitChangesUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<GitChangesUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("Git Changes"));
        win::set_text(self.branch, t(""));
        win::set_text(self.message_label, t("Message:"));
        win::set_text(self.commit, t("Commit All"));
        win::set_text(self.stage, t("Stage"));
        phai_ui::props::tooltip(self.stage.hwnd(), t("The files chosen go in the next commit"));
        win::set_text(self.unstage, t("Unstage"));
        phai_ui::props::tooltip(self.unstage.hwnd(), t("The files chosen come out of the next commit"));
        win::set_text(self.pull, t("Pull"));
        win::set_text(self.push, t("Push"));
        win::set_text(self.refresh, t("Refresh"));
        win::set_text(self.close, t("Close"));
    }
}

extern "system" fn proc_<E: GitChangesEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == wm::WM_GETMINMAXINFO {
        phai_ui::form::min_max(hwnd, l, Some((640, 440)), None, false);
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
                2 => phai_ui::form::click(ui.close.hwnd()), // Escape: CancelButton
                CONTROL_COMMIT if code == 0 => events.commit_clicked(ui),
                CONTROL_STAGE if code == 0 => events.stage_clicked(ui),
                CONTROL_UNSTAGE if code == 0 => events.unstage_clicked(ui),
                CONTROL_PULL if code == 0 => events.pull_clicked(ui),
                CONTROL_PUSH if code == 0 => events.push_clicked(ui),
                CONTROL_REFRESH if code == 0 => events.refresh_clicked(ui),
                CONTROL_CLOSE if code == 0 => events.close_clicked(ui),
                _ => {}
            }
            LRESULT(0)
        }
        phai_ui::events::WM_EVENT => {
            let Host { ui, events, .. } = host;
            match phai_ui::events::decode(w) {
                (CONTROL_FILES, phai_ui::events::DOUBLE_CLICK) => events.file_opened(ui),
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
