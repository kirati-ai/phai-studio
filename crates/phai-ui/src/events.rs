//! A control's events beyond the one Windows sends its parent - Enter and Leave, KeyDown, KeyUp,
//! KeyPress, MouseEnter, MouseLeave, MouseDown, MouseUp, MouseMove, Click, DoubleClick, Resize -
//! as WinForms raises them. [`hook`] listens to the control (a subclass) and sends each to the
//! form as [`WM_EVENT`]: which control, which event, and its arguments, which the form's
//! generated code hands to the programmer's method. Keys a method marks handled go no further.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging as wm;

/// Sent to the form: `wparam` the control's id and the event ([`decode`]), `lparam` its
/// arguments ([`args`]).
pub const WM_EVENT: u32 = wm::WM_APP + 0x3E0;
/// Posted to a form once it shows: WinForms' Shown.
pub const WM_SHOWN: u32 = wm::WM_APP + 0x3E1;

pub const ENTER: u16 = 1;
pub const LEAVE: u16 = 2;
pub const KEY_DOWN: u16 = 3;
pub const KEY_UP: u16 = 4;
pub const KEY_PRESS: u16 = 5;
pub const MOUSE_ENTER: u16 = 6;
pub const MOUSE_LEAVE: u16 = 7;
pub const MOUSE_DOWN: u16 = 8;
pub const MOUSE_UP: u16 = 9;
pub const MOUSE_MOVE: u16 = 10;
pub const CLICK: u16 = 11;
pub const DOUBLE_CLICK: u16 = 12;
pub const RESIZE: u16 = 13;
pub const DRAG_DROP: u16 = 14;
/// A PrintDocument's page to draw (`crate::print`).
pub const PRINT_PAGE: u16 = 15;
/// A BindingSource's current row changed (`crate::binding`).
pub const POSITION_CHANGED: u16 = 16;
/// A file dialog's Open or Save clicked: [`FileOkEventArgs`].
pub const FILE_OK: u16 = 17;
/// A panel or picture the program draws itself: [`crate::paint::PaintEventArgs`].
pub const PAINT: u16 = 18;
/// The mouse wheel turned over a control: [`MouseEventArgs::delta`].
pub const MOUSE_WHEEL: u16 = 19;
/// A grid's page chosen on its paging bar, when the program fills its pages
/// (`crate::grid::set_paged_by_program`): read `page()` and `page_size()`, fill, `set_total()`.
pub const PAGE_CHANGED: u16 = 20;
/// A chart's point, column or slice clicked: [`PointEventArgs`].
pub const POINT_CLICKED: u16 = 21;
/// A chart zoomed in, moved along or shown all again by the user: read `zoomed()`.
pub const ZOOM_CHANGED: u16 = 22;
/// A chart's series hidden or shown by a click on its name in the legend: [`ItemEventArgs`]
/// `index` the series; `series_shown(index)` says which.
pub const SERIES_TOGGLED: u16 = 23;

/// The bit of `event` in a [`hook`]'s mask.
pub const fn bit(event: u16) -> u32 {
    1 << event
}

/// The keys of the form's own KeyDown, KeyUp and KeyPress, sent from every control when the
/// form has KeyPreview: id 0.
pub const KEYS: u32 = bit(KEY_DOWN) | bit(KEY_UP) | bit(KEY_PRESS);

/// A key pressed or let go - WinForms' KeyEventArgs.
#[derive(Debug, Default)]
pub struct KeyEventArgs {
    /// The virtual key: `0x0D` Enter, `0x41` A, `0x70` F1 - as `Keys` in WinForms.
    pub key: u16,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    handled: Cell<bool>,
}

impl KeyEventArgs {
    /// The control does not get the key - WinForms' `e.Handled = true` (and SuppressKeyPress).
    pub fn set_handled(&self) {
        self.handled.set(true);
    }
    pub fn handled(&self) -> bool {
        self.handled.get()
    }
}

/// A letter typed - WinForms' KeyPressEventArgs.
#[derive(Debug, Default)]
pub struct KeyPressEventArgs {
    pub ch: char,
    handled: Cell<bool>,
}

impl KeyPressEventArgs {
    /// The letter is not typed into the control.
    pub fn set_handled(&self) {
        self.handled.set(true);
    }
    pub fn handled(&self) -> bool {
        self.handled.get()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseButton {
    #[default]
    None,
    Left,
    Right,
    Middle,
}

/// The mouse - WinForms' MouseEventArgs. `x` and `y` from the control's top left, in pixels.
#[derive(Debug, Default)]
pub struct MouseEventArgs {
    pub x: i32,
    pub y: i32,
    pub button: MouseButton,
    pub ctrl: bool,
    pub shift: bool,
    /// The wheel's turn in MouseWheel: 120 a notch, more than 0 away from the person - WinForms'
    /// `Delta`; 0 for the other mouse events.
    pub delta: i32,
    /// When a pen moved it (not the mouse, not a finger): how hard, how it leans, which end -
    /// a control's MouseDown, MouseMove and MouseUp. None for the mouse.
    pub pen: Option<crate::sys::Pen>,
}

/// The program started again while this form runs (its `another_instance` event): what that copy was
/// started with. The copy has ended; this window is in front.
#[derive(Debug, Default, Clone)]
pub struct AnotherInstanceEventArgs {
    pub args: Vec<String>,
}

/// The form about to close - WinForms' FormClosingEventArgs.
#[derive(Debug, Default)]
pub struct ClosingEventArgs {
    cancel: Cell<bool>,
}

thread_local! {
    /// While a form closes because Windows signs out, restarts or shuts down (WM_ENDSESSION).
    pub(crate) static ENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl ClosingEventArgs {
    /// Windows is signing out, restarting or shutting down (WinForms' CloseReason.WindowsShutDown):
    /// save now; `cancel()` cannot keep it open then.
    pub fn windows_ending(&self) -> bool {
        ENDING.with(|e| e.get())
    }
    /// It stays open - `e.Cancel = true`.
    pub fn cancel(&self) {
        self.cancel.set(true);
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.get()
    }
}

/// The mouse's side buttons (back, forward), a keyboard's browser and media keys - Windows'
/// WM_APPCOMMAND, the same [`AppCommand`](crate::sys::AppCommand) a drawn form's program hears.
/// `e.set_handled()` says the program did it; otherwise Windows goes on with it (to the parent
/// window, then the shell: a media key reaches the player that plays).
#[derive(Debug)]
pub struct AppCommandEventArgs {
    pub command: crate::sys::AppCommand,
    handled: Cell<bool>,
}

impl AppCommandEventArgs {
    pub fn new(command: crate::sys::AppCommand) -> AppCommandEventArgs {
        AppCommandEventArgs { command, handled: Cell::new(false) }
    }
    pub fn set_handled(&self) {
        self.handled.set(true);
    }
    pub fn handled(&self) -> bool {
        self.handled.get()
    }
}

/// WM_APPCOMMAND's command (in the high word of `l`, without the device bits); None for one Phai
/// gives no name yet, left to Windows.
pub fn app_command_of(l: LPARAM) -> Option<AppCommandEventArgs> {
    crate::sys::AppCommand::from_windows(((l.0 as usize >> 16) as u32) & 0x0FFF).map(AppCommandEventArgs::new)
}

/// The files a file dialog's Open or Save was clicked on - WinForms' FileOk with its
/// CancelEventArgs: `e.cancel()` keeps the dialog open for another choice.
#[derive(Debug, Default)]
pub struct FileOkEventArgs {
    pub files: Vec<std::path::PathBuf>,
    cancel: Cell<bool>,
}

impl FileOkEventArgs {
    pub fn new(files: Vec<std::path::PathBuf>) -> FileOkEventArgs {
        FileOkEventArgs { files, cancel: Cell::new(false) }
    }
    /// The first file chosen - the one, unless several may be.
    pub fn file(&self) -> Option<&std::path::Path> {
        self.files.first().map(|p| p.as_path())
    }
    /// Not this one: the dialog stays open - `e.Cancel = true`.
    pub fn cancel(&self) {
        self.cancel.set(true);
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.get()
    }
}

/// What was dropped: files from Explorer (WinForms' `DataFormats.FileDrop`), or words dragged
/// from another control of the program (`DataFormats.Text`, [`crate::drag::do_drag_drop`]) and
/// the control they came from.
#[derive(Debug, Default)]
pub struct FileDropEventArgs {
    pub files: Vec<std::path::PathBuf>,
    pub text: Option<String>,
    pub source: Option<HWND>,
}

/// The files of a `WM_DROPFILES`, the drop then let go.
pub fn files_of(w: WPARAM) -> FileDropEventArgs {
    use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
    let drop = HDROP(w.0 as *mut _);
    let n = unsafe { DragQueryFileW(drop, u32::MAX, None) };
    let files = (0..n)
        .map(|i| {
            let len = unsafe { DragQueryFileW(drop, i, None) } as usize;
            let mut buf = vec![0u16; len + 1];
            unsafe { DragQueryFileW(drop, i, Some(&mut buf)) };
            std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len]))
        })
        .collect();
    unsafe { DragFinish(drop) };
    FileDropEventArgs { files, ..Default::default() }
}

/// An item of a list - a column clicked, a row chosen.
#[derive(Debug, Default)]
pub struct ItemEventArgs {
    pub index: usize,
}

/// A chart's point an event is about - PointClicked's: its series and its category, from 0.
pub struct PointEventArgs {
    pub series: usize,
    pub index: usize,
}

/// A tree's node an event is about - BeforeExpand's: the node about to open.
pub struct NodeEventArgs {
    pub node: crate::ctl::Node,
}

/// The control's id and the event of a [`WM_EVENT`].
pub fn decode(w: WPARAM) -> (i32, u16) {
    ((w.0 >> 16) as i32, (w.0 & 0xFFFF) as u16)
}

/// The arguments a [`WM_EVENT`] carries.
///
/// # Safety
/// `l` must be the `lparam` of a `WM_EVENT` for an event whose arguments are a `T`, read while
/// the message is being handled.
pub unsafe fn args<'a, T>(l: LPARAM) -> &'a T {
    unsafe { &*(l.0 as *const T) }
}

/// Sends event `event` of the control with `id` to `form`, with `a`; the form's answer returned.
pub fn raise<T>(form: HWND, id: i32, event: u16, a: &T) {
    unsafe {
        wm::SendMessageW(form, WM_EVENT, Some(WPARAM(((id as usize) << 16) | event as usize)), Some(LPARAM(a as *const T as isize)));
    }
}

#[derive(Clone, Copy)]
struct Hook {
    form: isize,
    id: i32,
    mask: u32,
    /// The form's KeyPreview: keys to the form first, as id 0.
    preview: bool,
    inside: bool,
    last_down: (u32, i32, i32),
    /// A panel or picture made to take the focus, as it hears keys.
    focusable: bool,
}

/// A panel or picture: windows of Phai's own that Windows never gives the focus by itself.
fn drawn_by_program(h: HWND) -> bool {
    let mut buf = [0u16; 32];
    let n = unsafe { wm::GetClassNameW(h, &mut buf) } as usize;
    matches!(String::from_utf16_lossy(&buf[..n]).as_str(), "PhaiPanel" | "PhaiPanelOutlined" | "PhaiPicture")
}

static HOOKS: Mutex<Option<HashMap<isize, Hook>>> = Mutex::new(None);

fn hook_of(h: HWND) -> Option<Hook> {
    HOOKS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&(h.0 as isize)).copied())
}

/// Event `event` of control `h` raised to its form, when the form hears it.
pub fn fire(h: HWND, event: u16) {
    if let Some(k) = hook_of(h).filter(|k| k.mask & bit(event) != 0) {
        raise(HWND(k.form as *mut _), k.id, event, &());
    }
}

/// Event `event` of control `h` with its arguments, to its form when it hears it.
pub fn fire_with<T>(h: HWND, event: u16, a: &T) {
    if let Some(k) = hook_of(h).filter(|k| k.mask & bit(event) != 0) {
        raise(HWND(k.form as *mut _), k.id, event, a);
    }
}

/// The form and id a drop on control `h` goes to, when it hears its DragDrop event.
pub fn drop_target(h: HWND) -> Option<(HWND, i32)> {
    hook_of(h).filter(|k| k.mask & bit(DRAG_DROP) != 0).map(|k| (HWND(k.form as *mut _), k.id))
}

fn update(h: HWND, f: impl FnOnce(&mut Hook)) {
    if let Some(k) = HOOKS.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|m| m.get_mut(&(h.0 as isize))) {
        f(k);
    }
}

/// Listens to control `h` for the events in `mask` ([`bit`]s), sending them to `form` as the
/// control with `id`; `preview`, its keys go to the form first (KeyPreview). Hooking again
/// adds to what it listens for.
pub fn hook(h: HWND, form: HWND, id: i32, mask: u32, preview: bool) {
    {
        let mut m = HOOKS.lock().unwrap_or_else(|e| e.into_inner());
        let map = m.get_or_insert_with(HashMap::new);
        let k = map.entry(h.0 as isize).or_insert(Hook { form: form.0 as isize, id, mask: 0, preview: false, inside: false, last_down: (0, 0, 0), focusable: false });
        k.mask |= mask;
        k.preview |= preview;
    }
    // A label hears the mouse only when it asks to: SS_NOTIFY.
    if crate::win::kind_of(h) == Some(crate::win::Kind::Label) && mask & (bit(CLICK) | bit(DOUBLE_CLICK) | bit(MOUSE_DOWN) | bit(MOUSE_UP) | bit(MOUSE_MOVE) | bit(MOUSE_ENTER) | bit(MOUSE_LEAVE)) != 0 {
        unsafe {
            let s = wm::GetWindowLongW(h, wm::GWL_STYLE) as u32;
            wm::SetWindowLongW(h, wm::GWL_STYLE, (s | 0x0100) as i32);
        }
    }
    // A panel or picture that hears keys takes the focus: clicked, or by Tab.
    if mask & (KEYS | bit(ENTER) | bit(LEAVE)) != 0 && drawn_by_program(h) {
        update(h, |k| k.focusable = true);
        unsafe {
            let s = wm::GetWindowLongW(h, wm::GWL_STYLE) as u32;
            wm::SetWindowLongW(h, wm::GWL_STYLE, (s | wm::WS_TABSTOP.0) as i32);
        }
    }
    // A panel or picture the program draws on with the mouse: a finger dragged on it is a mouse
    // drag (MouseDown, MouseMove, MouseUp), not Windows' pan; a long press is still a right-click.
    if mask & (bit(MOUSE_DOWN) | bit(MOUSE_MOVE)) != 0 && drawn_by_program(h) {
        fingers_as_mouse(h);
    }
    // A grid that tells its program a page was chosen leaves its pages to the program.
    if mask & bit(PAGE_CHANGED) != 0 {
        crate::grid::set_paged_by_program(h, true);
    }
    // Files, words and links from other programs can be dropped on a control that hears its
    // DragDrop (Windows' OLE drop); files alone by WM_DROPFILES when Windows will not
    if mask & bit(DRAG_DROP) != 0 {
        take_drops(h);
    }
    unsafe {
        let _ = SetWindowSubclass(h, Some(proc_), 0x4556, 0);
    }
}

/// Control `h` takes files, words and links dropped from other programs, as its DragDrop event
/// (`files`, or `text` for words and a link's address; `source` None: another program).
pub fn take_drops(h: HWND) {
    let takes = crate::drag::Takes { files: true, words: true };
    let ok = crate::drag::take_drops(h, takes, move |d, _x, _y| {
        let a = match d {
            crate::drag::Dropped::Files(files) => FileDropEventArgs { files, ..Default::default() },
            crate::drag::Dropped::Words(w) => FileDropEventArgs { text: Some(w), ..Default::default() },
        };
        fire_with(h, DRAG_DROP, &a);
    });
    if !ok {
        unsafe { windows::Win32::UI::Shell::DragAcceptFiles(h, true) };
    }
}

/// Windows' pan gesture off on `h` (SetGestureConfig): fingers dragged come as the mouse.
fn fingers_as_mouse(h: HWND) {
    use windows::Win32::UI::Input::Touch::{SetGestureConfig, GESTURECONFIG, GESTURECONFIG_ID};
    const GID_PAN: u32 = 4;
    const GC_PAN: u32 = 1;
    let config = [GESTURECONFIG { dwID: GESTURECONFIG_ID(GID_PAN), dwWant: 0, dwBlock: GC_PAN }];
    unsafe {
        let _ = SetGestureConfig(h, 0, &config, std::mem::size_of::<GESTURECONFIG>() as u32);
    }
}

/// Whether Windows' pan gesture is off on `h`: fingers come as the mouse.
pub fn fingers_come_as_mouse(h: HWND) -> bool {
    use windows::Win32::UI::Input::Touch::{GetGestureConfig, GESTURECONFIG, GESTURECONFIG_ID};
    const GID_PAN: u32 = 4;
    const GC_PAN: u32 = 1;
    let mut config = [GESTURECONFIG { dwID: GESTURECONFIG_ID(GID_PAN), dwWant: 0, dwBlock: 0 }];
    let mut n = 1u32;
    unsafe { GetGestureConfig(h, 0, 0, &mut n, config.as_mut_ptr(), std::mem::size_of::<GESTURECONFIG>() as u32) }.is_ok() && config[0].dwBlock & GC_PAN != 0
}

fn mods() -> (bool, bool, bool) {
    let down = |vk: u16| unsafe { km::GetKeyState(vk as i32) } < 0;
    (down(0x11), down(0x10), down(0x12))
}

fn mouse(l: LPARAM, button: MouseButton) -> MouseEventArgs {
    mouse_touching(l, button, None)
}

/// The mouse's arguments; a press (`Some(true)`) takes the pen touching, a release the pen lifted.
fn mouse_touching(l: LPARAM, button: MouseButton, touching: Option<bool>) -> MouseEventArgs {
    let (ctrl, shift, _) = mods();
    MouseEventArgs { x: (l.0 & 0xFFFF) as i16 as i32, y: ((l.0 >> 16) & 0xFFFF) as i16 as i32, button, ctrl, shift, delta: 0, pen: pen_now(touching) }
}

thread_local! {
    /// The pen as its last pointer messages said (time, place on the screen, pen), for the mouse
    /// messages Windows makes of them - which come after all of a quick stroke's pointer
    /// messages, so each is matched by its own time and place. The last 64: nothing grows.
    static PENS: std::cell::RefCell<std::collections::VecDeque<(u32, i32, i32, crate::sys::Pen)>> = const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

/// A pointer message's pen kept, with its time and its place on the screen (its lParam).
fn keep_pen(pen: crate::sys::Pen, l: LPARAM) {
    let (t, x, y) = (unsafe { wm::GetMessageTime() } as u32, (l.0 & 0xFFFF) as i16 as i32, ((l.0 >> 16) & 0xFFFF) as i16 as i32);
    PENS.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() >= 64 {
            p.pop_front();
        }
        p.push_back((t, x, y, pen));
    });
}

/// Where on the screen the message being handled happened.
fn message_pos() -> (i32, i32) {
    let p = unsafe { wm::GetMessagePos() };
    ((p & 0xFFFF) as i16 as i32, ((p >> 16) & 0xFFFF) as i16 as i32)
}

/// The pen, when the mouse message being handled was made by Windows from a pen (its extra
/// information is MI_WP_SIGNATURE 0xFF515700, not touch 0x80). Windows sends a quick stroke's
/// pointer messages before the mouse messages it makes of them, each with a later time: so the
/// latest pen no later than this message, touching (a press) or lifted (a release) as `touching`
/// says, at this place when one was; else touching or lifted anywhere; else the latest.
fn pen_now(touching: Option<bool>) -> Option<crate::sys::Pen> {
    let extra = unsafe { wm::GetMessageExtraInfo() }.0 as u32;
    if extra & 0xFFFF_FF00 != 0xFF51_5700 || extra & 0x80 != 0 {
        return None;
    }
    let (t, (x, y)) = (unsafe { wm::GetMessageTime() } as u32, message_pos());
    PENS.with(|p| {
        let p = p.borrow();
        // Windows' message clock wraps after 49 days: "no later" read across the wrap
        let same = |e: &&(u32, i32, i32, crate::sys::Pen)| t.wrapping_sub(e.0) < 0x8000_0000;
        let fits = |e: &&(u32, i32, i32, crate::sys::Pen)| touching.is_none_or(|on| e.3.touching == on);
        let here = |e: &&(u32, i32, i32, crate::sys::Pen)| (e.1, e.2) == (x, y);
        let find = |f: &dyn Fn(&&(u32, i32, i32, crate::sys::Pen)) -> bool| p.iter().rev().find(|e| f(e)).map(|e| e.3);
        find(&|e| same(e) && here(e) && fits(e)).or_else(|| find(&|e| same(e) && fits(e))).or_else(|| p.back().map(|e| e.3))
    })
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    let Some(k) = hook_of(h) else { return unsafe { DefSubclassProc(h, msg, w, l) } };
    let form = HWND(k.form as *mut _);
    let wants = |e: u16| k.mask & bit(e) != 0;
    let send = |e: u16, a: &dyn std::any::Any| {
        // The form's own first, when it previews keys; then the control's.
        if let Some(a) = a.downcast_ref::<KeyEventArgs>() {
            if k.preview && matches!(e, KEY_DOWN | KEY_UP) {
                raise(form, 0, e, a);
            }
            if wants(e) && !a.handled() {
                raise(form, k.id, e, a);
            }
        } else if let Some(a) = a.downcast_ref::<KeyPressEventArgs>() {
            if k.preview {
                raise(form, 0, e, a);
            }
            if wants(e) && !a.handled() {
                raise(form, k.id, e, a);
            }
        } else if let Some(a) = a.downcast_ref::<MouseEventArgs>() {
            if wants(e) {
                raise(form, k.id, e, a);
            }
        } else if let Some(a) = a.downcast_ref::<FileDropEventArgs>() {
            if wants(e) {
                raise(form, k.id, e, a);
            }
        } else if wants(e) {
            raise(form, k.id, e, &());
        }
    };
    match msg {
        // Drawn by the program's Paint: into memory, then onto the screen - nothing erased first.
        wm::WM_ERASEBKGND if wants(PAINT) => return LRESULT(1),
        wm::WM_PAINT if wants(PAINT) => {
            crate::paint::paint(h, |e| raise(form, k.id, PAINT, e));
            return LRESULT(0);
        }
        // The wheel over it - its place from the screen's to its own, as the other mouse events.
        wm::WM_MOUSEWHEEL if wants(MOUSE_WHEEL) => {
            let mut p = windows::Win32::Foundation::POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: ((l.0 >> 16) & 0xFFFF) as i16 as i32 };
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p);
            }
            let (ctrl, shift, _) = mods();
            send(MOUSE_WHEEL, &MouseEventArgs { x: p.x, y: p.y, button: MouseButton::None, ctrl, shift, delta: ((w.0 >> 16) & 0xFFFF) as i16 as i32, pen: None });
            return LRESULT(0);
        }
        // Arrows and letters for it, not for moving between controls; Tab still moves on.
        wm::WM_GETDLGCODE if k.focusable => return LRESULT((wm::DLGC_WANTARROWS | wm::DLGC_WANTCHARS) as isize),
        wm::WM_LBUTTONDOWN | wm::WM_RBUTTONDOWN | wm::WM_MBUTTONDOWN if k.focusable && unsafe { km::GetFocus() } != h => {
            let _ = unsafe { km::SetFocus(Some(h)) };
            return unsafe { proc_(h, msg, w, l, 0, 0) };
        }
        wm::WM_SETFOCUS => send(ENTER, &()),
        wm::WM_KILLFOCUS => send(LEAVE, &()),
        wm::WM_KEYDOWN | wm::WM_SYSKEYDOWN | wm::WM_KEYUP | wm::WM_SYSKEYUP => {
            let (ctrl, shift, alt) = mods();
            let a = KeyEventArgs { key: w.0 as u16, ctrl, shift, alt, ..Default::default() };
            send(if matches!(msg, wm::WM_KEYDOWN | wm::WM_SYSKEYDOWN) { KEY_DOWN } else { KEY_UP }, &a);
            if a.handled() {
                return LRESULT(0);
            }
        }
        wm::WM_CHAR => {
            // A letter beyond the first 65536 (an emoji) comes in two halves: the first kept until
            // the second, then the letter raised once and both halves typed - or neither.
            let unit = w.0 as u16;
            if is_high(unit) {
                HIGH.with(|c| c.set(unit));
                return LRESULT(0);
            }
            let high = HIGH.with(|c| c.replace(0));
            let Some(ch) = letter(high, unit) else { return unsafe { DefSubclassProc(h, msg, w, l) } };
            let a = KeyPressEventArgs { ch, ..Default::default() };
            send(KEY_PRESS, &a);
            if a.handled() {
                return LRESULT(0);
            }
            if high != 0 {
                unsafe { DefSubclassProc(h, msg, WPARAM(high as usize), l) };
            }
        }
        // a pen over a control: kept for the mouse messages Windows makes of it next
        0x0245 | 0x0246 | 0x0247 /* WM_POINTERUPDATE, DOWN, UP */ => {
            if let Some(pen) = crate::sys::pen_of_pointer((w.0 & 0xFFFF) as u32) {
                keep_pen(pen, l);
            }
        }
        wm::WM_MOUSEMOVE => {
            if !k.inside {
                update(h, |k| k.inside = true);
                let mut t = km::TRACKMOUSEEVENT { cbSize: std::mem::size_of::<km::TRACKMOUSEEVENT>() as u32, dwFlags: km::TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = unsafe { km::TrackMouseEvent(&mut t) };
                send(MOUSE_ENTER, &());
            }
            send(MOUSE_MOVE, &mouse_touching(l, MouseButton::None, None));
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            update(h, |k| k.inside = false);
            send(MOUSE_LEAVE, &());
        }
        wm::WM_LBUTTONDOWN | wm::WM_RBUTTONDOWN | wm::WM_MBUTTONDOWN => {
            let button = match msg {
                wm::WM_LBUTTONDOWN => MouseButton::Left,
                wm::WM_RBUTTONDOWN => MouseButton::Right,
                _ => MouseButton::Middle,
            };
            send(MOUSE_DOWN, &mouse_touching(l, button, Some(true)));
            if msg == wm::WM_LBUTTONDOWN {
                // A class without double-clicks of its own: two downs close in time and place are one.
                let now = unsafe { wm::GetMessageTime() } as u32;
                let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, ((l.0 >> 16) & 0xFFFF) as i16 as i32);
                let (t, lx, ly) = k.last_down;
                let near = (x - lx).abs() <= unsafe { wm::GetSystemMetrics(wm::SM_CXDOUBLECLK) } && (y - ly).abs() <= unsafe { wm::GetSystemMetrics(wm::SM_CYDOUBLECLK) };
                if t != 0 && now.wrapping_sub(t) <= unsafe { km::GetDoubleClickTime() } && near {
                    update(h, |k| k.last_down = (0, 0, 0));
                    send(DOUBLE_CLICK, &());
                } else {
                    update(h, |k| k.last_down = (now, x, y));
                }
            }
        }
        wm::WM_LBUTTONDBLCLK => {
            update(h, |k| k.last_down = (0, 0, 0));
            send(MOUSE_DOWN, &mouse_touching(l, MouseButton::Left, Some(true)));
            send(DOUBLE_CLICK, &());
        }
        wm::WM_LBUTTONUP | wm::WM_RBUTTONUP | wm::WM_MBUTTONUP => {
            let button = match msg {
                wm::WM_LBUTTONUP => MouseButton::Left,
                wm::WM_RBUTTONUP => MouseButton::Right,
                _ => MouseButton::Middle,
            };
            send(MOUSE_UP, &mouse_touching(l, button, Some(false)));
            if msg == wm::WM_LBUTTONUP {
                let mut r = RECT::default();
                let _ = unsafe { wm::GetClientRect(h, &mut r) };
                let p = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: ((l.0 >> 16) & 0xFFFF) as i16 as i32 };
                if p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom {
                    send(CLICK, &());
                }
            }
        }
        wm::WM_SIZE => send(RESIZE, &()),
        0x0233 /* WM_DROPFILES */ if wants(DRAG_DROP) => {
            send(DRAG_DROP, &files_of(w));
            return LRESULT(0);
        }
        wm::WM_NCDESTROY => {
            crate::drag::stop_taking_drops(h);
            if let Some(m) = HOOKS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                m.remove(&(h.0 as isize));
            }
        }
        _ => {}
    }
    unsafe { DefSubclassProc(h, msg, w, l) }
}

/// The mouse arguments of a form's own mouse message.
pub fn mouse_of(msg: u32, l: LPARAM) -> MouseEventArgs {
    let button = match msg {
        wm::WM_LBUTTONDOWN | wm::WM_LBUTTONUP | wm::WM_LBUTTONDBLCLK => MouseButton::Left,
        wm::WM_RBUTTONDOWN | wm::WM_RBUTTONUP => MouseButton::Right,
        wm::WM_MBUTTONDOWN | wm::WM_MBUTTONUP => MouseButton::Middle,
        _ => MouseButton::None,
    };
    mouse(l, button)
}

/// The key arguments of a form's own key message.
pub fn key_of(w: WPARAM) -> KeyEventArgs {
    let (ctrl, shift, alt) = mods();
    KeyEventArgs { key: w.0 as u16, ctrl, shift, alt, ..Default::default() }
}

/// The letter of a form's own `WM_CHAR` - `'\0'` for the first half of an emoji, which
/// [`key_press`] skips.
pub fn key_press_of(w: WPARAM) -> KeyPressEventArgs {
    KeyPressEventArgs { ch: key_press(w).map(|a| a.ch).unwrap_or('\0'), ..Default::default() }
}

/// The letter of a form's own `WM_CHAR`, or nothing for the first half of a letter beyond the
/// first 65536 (an emoji), which comes whole with the second.
pub fn key_press(w: WPARAM) -> Option<KeyPressEventArgs> {
    let unit = w.0 as u16;
    if is_high(unit) {
        HIGH.with(|c| c.set(unit));
        return None;
    }
    let ch = letter(HIGH.with(|c| c.replace(0)), unit)?;
    Some(KeyPressEventArgs { ch, ..Default::default() })
}

thread_local! {
    /// The first half of an emoji typed, until its second.
    static HIGH: Cell<u16> = const { Cell::new(0) };
}

fn is_high(unit: u16) -> bool {
    (0xD800..0xDC00).contains(&unit)
}

/// The letter of UTF-16 `unit`, after `high` (0 when there was none).
fn letter(high: u16, unit: u16) -> Option<char> {
    if high != 0 && (0xDC00..0xE000).contains(&unit) {
        return char::decode_utf16([high, unit]).next()?.ok();
    }
    char::from_u32(unit as u32).filter(|_| !(0xDC00..0xE000).contains(&unit))
}

#[cfg(test)]
mod tests {
    /// A panel the program draws on with the mouse takes fingers as the mouse (no pan); one
    /// that hears only a click keeps Windows' pan (the form under it scrolls).
    #[test]
    fn a_drawing_panel_takes_fingers_as_the_mouse() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging as wm;
        crate::win::init();
        extern "system" fn host_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            crate::win::def(h, msg, w, l)
        }
        let class = crate::win::register("PhaiFingersTestHost", Some(host_proc), None);
        let top = unsafe { wm::CreateWindowExW(Default::default(), windows::core::PCWSTR(class.as_ptr()), windows::core::PCWSTR::null(), wm::WS_OVERLAPPEDWINDOW, 0, 0, 300, 200, None, None, Some(crate::win::instance()), None).unwrap_or_default() };
        let draw = crate::win::panel(top, 1, false);
        let click = crate::win::panel(top, 2, false);
        super::hook(draw, top, 1, super::bit(super::MOUSE_DOWN) | super::bit(super::MOUSE_MOVE), false);
        super::hook(click, top, 2, super::bit(super::CLICK), false);
        assert!(super::fingers_come_as_mouse(draw));
        assert!(!super::fingers_come_as_mouse(click));
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(top);
        }
    }

    /// A pen pressed on a drawing panel of a Win32 form: its MouseDown carries how hard and how it
    /// leans (a pen Windows makes for the test; the real pointer moves).
    #[test]
    #[ignore = "a pen on the screen: moves the pointer, needs the window in front"]
    fn a_pen_on_a_panel_says_how_hard() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging as wm;
        static GOT: std::sync::Mutex<Vec<(u16, Option<crate::sys::Pen>)>> = std::sync::Mutex::new(Vec::new());
        let _turn = crate::sys::ONE_PEN.lock().unwrap_or_else(|e| e.into_inner());
        crate::win::init();
        extern "system" fn host_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            if msg == super::WM_EVENT {
                let event = (w.0 & 0xFFFF) as u16;
                if event == super::MOUSE_DOWN || event == super::MOUSE_MOVE {
                    let a = unsafe { &*(l.0 as *const super::MouseEventArgs) };
                    GOT.lock().unwrap().push((event, a.pen));
                }
                return LRESULT(0);
            }
            crate::win::def(h, msg, w, l)
        }
        let class = crate::win::register("PhaiPenTestHost", Some(host_proc), None);
        let top = unsafe { wm::CreateWindowExW(Default::default(), windows::core::PCWSTR(class.as_ptr()), windows::core::PCWSTR::null(), wm::WS_OVERLAPPEDWINDOW | wm::WS_VISIBLE, 100, 100, 400, 300, None, None, Some(crate::win::instance()), None).unwrap_or_default() };
        let draw = crate::win::panel(top, 1, false);
        unsafe {
            let _ = wm::MoveWindow(draw, 0, 0, 380, 260, true);
            let _ = wm::ShowWindow(draw, wm::SW_SHOW);
            let _ = wm::SetForegroundWindow(top);
        }
        super::hook(draw, top, 1, super::bit(super::MOUSE_DOWN) | super::bit(super::MOUSE_MOVE), false);
        let mut p = windows::Win32::Foundation::POINT { x: 150, y: 120 };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(draw, &mut p);
        }
        let mut pump = || {
            for _ in 0..10 {
                let mut m = wm::MSG::default();
                while unsafe { wm::PeekMessageW(&mut m, None, 0, 0, wm::PM_REMOVE) }.as_bool() {
                    unsafe {
                        let _ = wm::TranslateMessage(&m);
                        wm::DispatchMessageW(&m);
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        };
        assert!(crate::sys::press_a_pen(p.x, p.y, 768, false, &mut pump), "Windows made the pen");
        unsafe {
            let _ = wm::DestroyWindow(top);
        }
        let got = GOT.lock().unwrap().clone();
        let down = got.iter().find(|(e, _)| *e == super::MOUSE_DOWN).expect("a MouseDown from the pen");
        let pen = down.1.expect("the pen came with it");
        assert_eq!(pen.pressure, Some(0.75));
        assert_eq!(pen.tilt, Some((-30, 20)));
        assert!(!pen.eraser);
    }

    /// WM_APPCOMMAND's word: the command without the device bits (a mouse's side button sends
    /// FAPPCOMMAND_MOUSE with it); a command Phai has no name for is left to Windows.
    #[test]
    fn side_buttons_and_media_keys_are_read_from_the_message() {
        use crate::sys::AppCommand;
        let msg = |cmd: isize, device: isize| windows::Win32::Foundation::LPARAM((cmd | device) << 16);
        assert_eq!(super::app_command_of(msg(1, 0x8000)).map(|e| e.command), Some(AppCommand::Back));
        assert_eq!(super::app_command_of(msg(2, 0x8000)).map(|e| e.command), Some(AppCommand::Forward));
        assert_eq!(super::app_command_of(msg(14, 0)).map(|e| e.command), Some(AppCommand::PlayPause));
        assert_eq!(super::app_command_of(msg(11, 0x1000)).map(|e| e.command), Some(AppCommand::NextTrack));
        assert!(super::app_command_of(msg(8, 0)).is_none(), "volume mute: Windows' own");
        let e = super::app_command_of(msg(1, 0)).unwrap();
        assert!(!e.handled());
        e.set_handled();
        assert!(e.handled());
    }

    use super::*;

    #[test]
    fn an_emoji_typed_in_two_halves_is_one_letter() {
        assert!(key_press(WPARAM(0xD83D)).is_none());
        assert_eq!(key_press(WPARAM(0xDE00)).map(|a| a.ch), Some('\u{1F600}'));
        assert_eq!(key_press(WPARAM('ก' as usize)).map(|a| a.ch), Some('ก'));
        // A second half alone is no letter.
        assert!(key_press(WPARAM(0xDE00)).is_none());
    }
}
