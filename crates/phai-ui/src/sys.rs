//! What the system gives every Phai program, whatever its forms are (Win32 or drawn), on Windows and on
//! Linux: one name for each, from the list in docs/events.md. What a system cannot give yet says so
//! (`false`), never pretends.

/// Keeps the screen on and the computer awake while `on` (a video, slides, a long copy), as the
/// system's own players do; `false` lets it sleep as set again. Windows: SetThreadExecutionState
/// (ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED), for the thread that asks - the
/// window's. Linux (Wayland's idle-inhibit): not yet, `false`.
pub fn keep_awake(on: bool) -> bool {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetThreadExecutionState(flags: u32) -> u32;
        }
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
        const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
        let flags = if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
        unsafe { SetThreadExecutionState(flags) != 0 }
    }
    #[cfg(not(windows))]
    {
        let _ = on;
        false
    }
}

/// Window `hwnd` (Windows' HWND as a number) told whenever anything is copied anywhere
/// (`on`), or no longer: Windows' AddClipboardFormatListener, then WM_CLIPBOARDUPDATE (0x031D) to
/// the window - a "Paste" button made usable at once. True when the system did it; Linux (Wayland's
/// data device): not yet, `false`.
pub fn listen_to_clipboard(hwnd: isize, on: bool) -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn AddClipboardFormatListener(hwnd: isize) -> i32;
            fn RemoveClipboardFormatListener(hwnd: isize) -> i32;
        }
        unsafe { (if on { AddClipboardFormatListener(hwnd) } else { RemoveClipboardFormatListener(hwnd) }) != 0 }
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, on);
        false
    }
}

/// Windows' message to a window that [`listen_to_clipboard`]s: something was copied.
pub const WM_CLIPBOARDUPDATE: u32 = 0x031D;

/// One copy of the program at a time (a browser, a mail program): call before the window opens.
/// True: this is the first - go on; a drawn form's window then hears the others itself
/// (`Program::another_instance`), a Win32 form calls [`listen_for_others`] with its window. False:
/// the first is running and has been given `args` and brought to the front - this copy ends.
/// `app_id` names the program (as `drawn::run`'s). If the first does not answer within 2 s (hung,
/// or still starting), true: better two than none. Linux (xdg-activation): not yet, always true.
pub fn single_instance(app_id: &str, args: &[String]) -> bool {
    #[cfg(windows)]
    {
        one::first_or_hand(app_id, args)
    }
    #[cfg(not(windows))]
    {
        let _ = (app_id, args);
        true
    }
}

/// The first copy's window (Windows' HWND as a number) told of the others: brought to the front
/// (restored when minimized), their arguments kept for [`others`], and the message
/// [`WM_ANOTHER`] posted to it. Only after [`single_instance`] said true; false otherwise.
pub fn listen_for_others(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        one::listen(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// The arguments each later copy gave, oldest first, taken (at most the last 64 are kept).
pub fn others() -> Vec<Vec<String>> {
    std::mem::take(&mut *OTHERS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Posted to the window of [`listen_for_others`] when another copy has handed over.
pub const WM_ANOTHER: u32 = 0x8000 + 0x50;

static OTHERS: std::sync::Mutex<Vec<Vec<String>>> = std::sync::Mutex::new(Vec::new());

/// Tests that press a pen on the screen take turns for all of their run (each one's window could lie
/// over the other's spot).
#[cfg(test)]
pub(crate) static ONE_PEN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Tests of one copy at a time take turns: the first copy's name is one for the whole process.
#[cfg(test)]
pub(crate) static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Arguments as WM_COPYDATA carries them: UTF-8, each ended by a NUL.
#[cfg_attr(not(windows), allow(dead_code))]
fn pack_args(args: &[String]) -> Vec<u8> {
    let mut b = Vec::new();
    for a in args {
        b.extend(a.replace('\0', "").as_bytes());
        b.push(0);
    }
    b
}

#[cfg_attr(not(windows), allow(dead_code))]
fn unpack_args(b: &[u8]) -> Vec<String> {
    if b.is_empty() {
        return Vec::new();
    }
    let b = b.strip_suffix(&[0]).unwrap_or(b);
    b.split(|&c| c == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect()
}

#[cfg(windows)]
mod one {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::Mutex;

    /// The first copy's name (its mutex's and its listening window's), once it is the first.
    static NAME: Mutex<Option<Vec<u16>>> = Mutex::new(None);
    static MAIN: AtomicIsize = AtomicIsize::new(0);
    /// WM_COPYDATA's mark of ours ("PHAI").
    const MARK: usize = 0x5048_4149;
    /// More than this is not arguments.
    const MOST: usize = 1 << 20;

    #[repr(C)]
    struct CopyData {
        mark: usize,
        n: u32,
        data: *const u8,
    }
    #[repr(C)]
    struct WndClass {
        size: u32,
        style: u32,
        proc_: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
        cls: i32,
        wnd: i32,
        inst: isize,
        icon: isize,
        cursor: isize,
        bg: isize,
        menu: *const u16,
        name: *const u16,
        small: isize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attr: *const std::ffi::c_void, own: i32, name: *const u16) -> isize;
        fn GetLastError() -> u32;
        fn GetModuleHandleW(name: *const u16) -> isize;
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowExW(parent: isize, after: isize, class: *const u16, title: *const u16) -> isize;
        fn SendMessageTimeoutW(h: isize, m: u32, w: usize, l: isize, flags: u32, ms: u32, out: *mut usize) -> isize;
        fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
        fn AllowSetForegroundWindow(pid: u32) -> i32;
        fn RegisterClassExW(c: *const WndClass) -> u16;
        fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, p: *mut std::ffi::c_void) -> isize;
        fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize;
        fn IsIconic(h: isize) -> i32;
        fn ShowWindow(h: isize, cmd: i32) -> i32;
        fn SetForegroundWindow(h: isize) -> i32;
        fn PostMessageW(h: isize, m: u32, w: usize, l: isize) -> i32;
    }
    const HWND_MESSAGE: isize = -3;
    const WM_COPYDATA: u32 = 0x004A;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    fn class() -> Vec<u16> {
        wide("PhaiOneInstance")
    }

    pub fn first_or_hand(app_id: &str, args: &[String]) -> bool {
        // a mutex name has no backslash; the same for every user's own session (Local\)
        let id: String = app_id.chars().map(|c| if c.is_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
        let name = wide(&format!("Local\\phai-one-{id}"));
        let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        let another = h != 0 && unsafe { GetLastError() } == 183; // ERROR_ALREADY_EXISTS
        if h == 0 {
            return true;
        }
        if !another {
            // kept open while the program runs: Windows closes it when the process ends
            *NAME.lock().unwrap_or_else(|e| e.into_inner()) = Some(name);
            return true;
        }
        let data = super::pack_args(args);
        if data.len() > MOST {
            return true;
        }
        let (cls, title) = (class(), name);
        for _ in 0..40 {
            let w = unsafe { FindWindowExW(HWND_MESSAGE, 0, cls.as_ptr(), title.as_ptr()) };
            if w != 0 {
                let mut pid = 0;
                unsafe {
                    GetWindowThreadProcessId(w, &mut pid);
                    // this copy was started by the person: it may let the first come forward
                    AllowSetForegroundWindow(pid);
                }
                let cd = CopyData { mark: MARK, n: data.len() as u32, data: data.as_ptr() };
                let mut answer = 0usize;
                // SMTO_ABORTIFHUNG
                let sent = unsafe { SendMessageTimeoutW(w, WM_COPYDATA, 0, &cd as *const CopyData as isize, 0x0002, 2000, &mut answer) };
                return !(sent != 0 && answer == 1);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        true
    }

    pub fn listen(main: isize) -> bool {
        let Some(name) = NAME.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return false };
        MAIN.store(main, Ordering::SeqCst);
        let cls = class();
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let wc = WndClass { size: std::mem::size_of::<WndClass>() as u32, style: 0, proc_: proc_, cls: 0, wnd: 0, inst, icon: 0, cursor: 0, bg: 0, menu: std::ptr::null(), name: cls.as_ptr(), small: 0 };
            // a second call finds it registered: fine
            RegisterClassExW(&wc);
            CreateWindowExW(0, cls.as_ptr(), name.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, 0, inst, std::ptr::null_mut()) != 0
        }
    }

    unsafe extern "system" fn proc_(h: isize, m: u32, w: usize, l: isize) -> isize {
        if m == WM_COPYDATA && l != 0 {
            let cd = unsafe { &*(l as *const CopyData) };
            if cd.mark != MARK || cd.n as usize > MOST || (cd.n > 0 && cd.data.is_null()) {
                return 0;
            }
            let bytes = if cd.n == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(cd.data, cd.n as usize) } };
            {
                let mut o = super::OTHERS.lock().unwrap_or_else(|e| e.into_inner());
                // a burst of launches keeps only the last 64: nothing grows without end
                if o.len() >= 64 {
                    o.remove(0);
                }
                o.push(super::unpack_args(bytes));
            }
            let main = MAIN.load(Ordering::SeqCst);
            if main != 0 {
                unsafe {
                    if IsIconic(main) != 0 {
                        ShowWindow(main, 9); // SW_RESTORE
                    }
                    SetForegroundWindow(main);
                    PostMessageW(main, super::WM_ANOTHER, 0, 0);
                }
            }
            return 1;
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
}

/// A pen on a tablet or a pen screen, as it is now: how hard it presses, how it leans, which
/// end touches. Windows also makes mouse messages of a pen, so a program that knows nothing of
/// pens still works; one that draws reads this beside the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pen {
    /// 0 (not touching) to 1 (as hard as it goes); None when the pen cannot tell.
    pub pressure: Option<f32>,
    /// Leaning left (-) or right (+), and away (-) or towards the person (+), -90 to 90 degrees;
    /// None when the pen cannot tell.
    pub tilt: Option<(i32, i32)>,
    /// The eraser end touches (or the pen is turned over).
    pub eraser: bool,
    /// The button on its side is held.
    pub barrel: bool,
    /// Touching the screen, not only over it.
    pub touching: bool,
}

/// Windows' pointer `id` read as a pen (GetPointerPenInfo); None when it is not a pen.
#[cfg(windows)]
pub fn pen_of_pointer(id: u32) -> Option<Pen> {
    #[link(name = "user32")]
    extern "system" {
        fn GetPointerPenInfo(id: u32, info: *mut u8) -> i32;
    }
    // POINTER_PEN_INFO: 120 bytes, 8-aligned
    let mut buf = [0u64; 15];
    let got = unsafe { GetPointerPenInfo(id, buf.as_mut_ptr() as *mut u8) };
    if got == 0 {
        return None;
    }
    let bytes: Vec<u8> = buf.iter().flat_map(|v| v.to_le_bytes()).collect();
    pen_from_info(&bytes)
}

/// POINTER_PEN_INFO's bytes read: the pointer's flags at 12 (INCONTACT 0x4), the pen's flags at 96
/// (BARREL 1, INVERTED 2, ERASER 4), its mask at 100 (PRESSURE 1, TILT_X 4, TILT_Y 8), pressure
/// (0-1024) at 104, tilt x and y at 112 and 116. Short or odd values are taken as unknown.
pub fn pen_from_info(b: &[u8]) -> Option<Pen> {
    if b.len() < 120 {
        return None;
    }
    let u = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let (pointer_flags, pen_flags, mask) = (u(12), u(96), u(100));
    let pressure = (mask & 1 != 0).then(|| (u(104).min(1024) as f32) / 1024.0);
    let tilt = (mask & 0xC != 0).then(|| ((u(112) as i32).clamp(-90, 90), (u(116) as i32).clamp(-90, 90)));
    Some(Pen { pressure, tilt, eraser: pen_flags & 0x6 != 0, barrel: pen_flags & 1 != 0, touching: pointer_flags & 0x4 != 0 })
}

/// A pen Windows makes for a test (CreateSyntheticPointerDevice, Windows 10 1809 and later):
/// pressed at (`x`, `y`) on the screen with `pressure` (0-1024), leaning (-30, 20), then lifted.
/// The real pointer moves there. False when Windows cannot make one. `eraser`: Windows takes it
/// but gives the window neither the eraser nor the pressure back (tried 2026-12-13, Windows 11).
#[cfg(all(windows, test))]
pub(crate) fn press_a_pen(x: i32, y: i32, pressure: u32, eraser: bool, between: &mut dyn FnMut()) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn CreateSyntheticPointerDevice(kind: u32, most: u32, feedback: u32) -> isize;
        fn InjectSyntheticPointerInput(dev: isize, info: *const u8, n: u32) -> i32;
        fn DestroySyntheticPointerDevice(dev: isize);
    }
    let dev = unsafe { CreateSyntheticPointerDevice(3, 1, 1) }; // PT_PEN, one, POINTER_FEEDBACK_DEFAULT
    if dev == 0 {
        return false;
    }
    // POINTER_TYPE_INFO: its type, then POINTER_PEN_INFO at 8 (152 bytes in all)
    let send = |flags: u32, pressure: u32| {
        let mut b = [0u64; 19];
        let p = b.as_mut_ptr() as *mut u8;
        let put = |i: usize, v: u32| unsafe { std::ptr::copy_nonoverlapping(v.to_le_bytes().as_ptr(), p.add(8 + i), 4) };
        unsafe { std::ptr::copy_nonoverlapping(3u32.to_le_bytes().as_ptr(), p, 4) };
        put(0, 3); // pointerType PT_PEN
        put(12, flags);
        put(32, x as u32);
        put(36, y as u32);
        // the eraser end: the pen turned over (INVERTED) and its eraser touching (ERASER)
        put(96, if eraser { 0x2 | 0x4 } else { 0 });
        put(100, 0x1 | 0x4 | 0x8);
        put(104, pressure);
        put(112, (-30i32) as u32);
        put(116, 20);
        unsafe { InjectSyntheticPointerInput(dev, p, 1) != 0 }
    };
    // INRANGE 0x2, INCONTACT 0x4, FIRSTBUTTON 0x10, DOWN 0x10000, UPDATE 0x20000, UP 0x40000
    let mut ok = send(0x2 | 0x20000, 0);
    between();
    ok &= send(0x2 | 0x4 | 0x10 | 0x10000, pressure);
    between();
    ok &= send(0x2 | 0x4 | 0x10 | 0x20000, pressure);
    between();
    ok &= send(0x2 | 0x40000, 0);
    between();
    unsafe { DestroySyntheticPointerDevice(dev) };
    ok
}

/// Files on the clipboard (copied or cut in File Explorer, or by [`set_clipboard_files`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardFiles {
    pub files: Vec<std::path::PathBuf>,
    /// Cut, not copied: pasting moves them (Explorer's "Preferred DropEffect" says move).
    pub cut: bool,
}

/// The files on the clipboard, if it holds files (Windows' CF_HDROP; C#'s
/// `Clipboard.GetFileDropList()`). Linux (Wayland's data device, text/uri-list): not yet, None.
pub fn clipboard_files() -> Option<ClipboardFiles> {
    #[cfg(windows)]
    {
        use win_clip::*;
        unsafe {
            if OpenClipboard(0) == 0 {
                return None;
            }
            let h = GetClipboardData(CF_HDROP);
            let mut files = Vec::new();
            if h != 0 {
                let n = DragQueryFileW(h, 0xFFFF_FFFF, std::ptr::null_mut(), 0);
                for i in 0..n {
                    let len = DragQueryFileW(h, i, std::ptr::null_mut(), 0);
                    let mut buf = vec![0u16; len as usize + 1];
                    let got = DragQueryFileW(h, i, buf.as_mut_ptr(), buf.len() as u32);
                    buf.truncate(got as usize);
                    use std::os::windows::ffi::OsStringExt;
                    files.push(std::path::PathBuf::from(std::ffi::OsString::from_wide(&buf)));
                }
            }
            let mut cut = false;
            let effect = GetClipboardData(drop_effect());
            if effect != 0 {
                let p = GlobalLock(effect) as *const u32;
                if !p.is_null() && GlobalSize(effect) >= 4 {
                    cut = *p & 2 != 0; // DROPEFFECT_MOVE
                }
                if !p.is_null() {
                    GlobalUnlock(effect);
                }
            }
            CloseClipboard();
            (h != 0).then_some(ClipboardFiles { files, cut })
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Puts `files` on the clipboard, for Ctrl+V in File Explorer or any program that takes files
/// (CF_HDROP, and "Preferred DropEffect": move when `cut`, else copy; C#'s
/// `Clipboard.SetFileDropList`). False and the clipboard left alone when there are none, a path
/// cannot be one (a NUL in it), or the clipboard is held by another program. Linux: not yet, false.
pub fn set_clipboard_files(files: &[std::path::PathBuf], cut: bool) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use win_clip::*;
        if files.is_empty() {
            return false;
        }
        // DROPFILES (offset of the names 20, a point, not non-client, wide), then each name and a
        // NUL, and a NUL after the last
        let mut words: Vec<u16> = Vec::new();
        for f in files {
            let w: Vec<u16> = f.as_os_str().encode_wide().collect();
            if w.is_empty() || w.contains(&0) {
                return false;
            }
            words.extend(w);
            words.push(0);
        }
        words.push(0);
        let mut bytes = Vec::with_capacity(20 + words.len() * 2);
        for v in [20u32, 0, 0, 0, 1] {
            bytes.extend(v.to_le_bytes());
        }
        bytes.extend(words.iter().flat_map(|w| w.to_le_bytes()));
        let effect = (if cut { 2u32 } else { 1u32 }).to_le_bytes();
        unsafe {
            if OpenClipboard(0) == 0 {
                return false;
            }
            EmptyClipboard();
            let mut ok = true;
            for (format, data) in [(CF_HDROP, &bytes[..]), (drop_effect(), &effect[..])] {
                // GMEM_MOVEABLE: the clipboard owns it once set
                let h = GlobalAlloc(0x0002, data.len());
                let p = if h != 0 { GlobalLock(h) as *mut u8 } else { std::ptr::null_mut() };
                if p.is_null() {
                    ok = false;
                    continue;
                }
                std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
                GlobalUnlock(h);
                ok &= SetClipboardData(format, h) != 0;
            }
            CloseClipboard();
            ok
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (files, cut);
        false
    }
}

#[cfg(windows)]
mod win_clip {
    pub const CF_HDROP: u32 = 15;
    /// Explorer's format that says whether files on the clipboard were cut or copied.
    pub fn drop_effect() -> u32 {
        let name: Vec<u16> = "Preferred DropEffect".encode_utf16().chain([0]).collect();
        unsafe { RegisterClipboardFormatW(name.as_ptr()) }
    }
    #[link(name = "user32")]
    extern "system" {
        pub fn OpenClipboard(h: isize) -> i32;
        pub fn CloseClipboard() -> i32;
        pub fn EmptyClipboard() -> i32;
        pub fn GetClipboardData(format: u32) -> isize;
        pub fn SetClipboardData(format: u32, h: isize) -> isize;
        pub fn RegisterClipboardFormatW(name: *const u16) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GlobalAlloc(flags: u32, n: usize) -> isize;
        pub fn GlobalLock(h: isize) -> *mut std::ffi::c_void;
        pub fn GlobalUnlock(h: isize) -> i32;
        pub fn GlobalSize(h: isize) -> usize;
    }
    #[link(name = "shell32")]
    extern "system" {
        pub fn DragQueryFileW(drop: isize, i: u32, buf: *mut u16, n: u32) -> u32;
    }
}

/// Whether the system shows animations: false when the person turned them off (Windows: Settings >
/// Accessibility > Visual effects > Animation effects, SPI_GETCLIENTAREAANIMATION) - then what
/// springs or slides goes straight to where it ends. Asked again when the settings change. Linux
/// (the desktop portal's reduce-motion): not yet, `true`.
pub fn motion_on() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SystemParametersInfoW(action: u32, param: u32, pv: *mut std::ffi::c_void, ini: u32) -> i32;
        }
        const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
        let mut on: i32 = 1;
        // a system that cannot say: animations on, as Windows' own default
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut _, 0) };
        on != 0
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// How soon a second click must follow the first to be a double click, as the person set it
/// (Windows: GetDoubleClickTime, 200 to 900 ms in its settings). Linux: 450 ms (GNOME's and KDE's
/// own 400-500).
pub fn double_click_time() -> std::time::Duration {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetDoubleClickTime() -> u32;
        }
        // kept to what a person can do: never 0 (no double clicks), never seconds
        let ms = unsafe { GetDoubleClickTime() }.clamp(100, 5000);
        std::time::Duration::from_millis(ms as u64)
    }
    #[cfg(not(windows))]
    {
        std::time::Duration::from_millis(450)
    }
}

/// Windows' message when the power changes, and its word that the computer woke from sleep by itself
/// or by a person (PBT_APMRESUMEAUTOMATIC: sent on every wake).
pub const WM_POWERBROADCAST: u32 = 0x0218;
pub const PBT_APMRESUMEAUTOMATIC: usize = 0x12;

/// A command the system gives a program, whatever pressed it: the mouse's side buttons (back and
/// forward, Windows sends them as these), a keyboard's browser keys. Phai Browser's batch 1 of
/// Windows' functions (the owner, 2026-12-10: "function ต่างๆ บน windows ... ตอบรับหมดไหม").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    Back,
    Forward,
    Refresh,
    Stop,
    Search,
    Favorites,
    Home,
    /// A keyboard's media keys: for what plays in the program (a page's video or song).
    PlayPause,
    Play,
    Pause,
    MediaStop,
    NextTrack,
    PreviousTrack,
}

impl AppCommand {
    /// Windows' APPCOMMAND_BROWSER_* number (1 to 7) as a command; None for any other.
    pub fn from_windows(n: u32) -> Option<AppCommand> {
        use AppCommand::*;
        Some(match n {
            1 => Back,
            2 => Forward,
            3 => Refresh,
            4 => Stop,
            5 => Search,
            6 => Favorites,
            7 => Home,
            11 => NextTrack,
            12 => PreviousTrack,
            13 => MediaStop,
            14 => PlayPause,
            46 => Play,
            47 => Pause,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn keep_awake_on_and_off() {
        #[cfg(windows)]
        {
            assert!(super::keep_awake(true));
            assert!(super::keep_awake(false));
            assert!(super::keep_awake(false), "off twice is still off");
        }
        #[cfg(not(windows))]
        assert!(!super::keep_awake(true), "says it cannot yet");
    }

    /// A pen's bytes as Windows gives them: pressed half, leaning, eraser, side button; a pen
    /// that cannot tell pressure or tilt says so; wild numbers kept in range.
    #[test]
    fn a_pen_is_read() {
        let mut b = vec![0u8; 120];
        let put = |b: &mut Vec<u8>, i: usize, v: u32| b[i..i + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut b, 12, 0x4);
        put(&mut b, 96, 0x4 | 0x1);
        put(&mut b, 100, 0x1 | 0x4 | 0x8);
        put(&mut b, 104, 512);
        put(&mut b, 112, (-30i32) as u32);
        put(&mut b, 116, 45);
        let p = super::pen_from_info(&b).unwrap();
        assert_eq!(p, super::Pen { pressure: Some(0.5), tilt: Some((-30, 45)), eraser: true, barrel: true, touching: true });
        put(&mut b, 100, 0);
        put(&mut b, 96, 0);
        put(&mut b, 12, 0);
        assert_eq!(super::pen_from_info(&b).unwrap(), super::Pen::default(), "hovering, cannot tell");
        put(&mut b, 100, 0xD);
        put(&mut b, 104, 99999);
        put(&mut b, 112, 500);
        let p = super::pen_from_info(&b).unwrap();
        assert_eq!((p.pressure, p.tilt), (Some(1.0), Some((90, 45))));
        assert!(super::pen_from_info(&b[..100]).is_none());
    }

    /// The first copy hears a second: its arguments (Thai, spaces, empty) kept, in order; the
    /// second is told to end. Arguments packed and read back whole.
    #[cfg(windows)]
    #[test]
    fn a_second_copy_hands_over_to_the_first() {
        let _turn = super::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("phai.test.one.{}", std::process::id());
        assert!(super::single_instance(&id, &[]), "the first");
        assert!(super::listen_for_others(0), "listening (no window to bring forward in a test)");
        let args = vec!["--open".to_string(), r"C:\งาน\ไฟล์ ใหม่.txt".to_string(), String::new()];
        assert!(!super::single_instance(&id, &args), "the second: handed over, ends");
        assert!(!super::single_instance(&id, &[]), "a third");
        assert_eq!(super::others(), vec![args.clone(), vec![]]);
        assert!(super::others().is_empty(), "taken");
        assert_eq!(super::unpack_args(&super::pack_args(&args)), args);
        assert_eq!(super::unpack_args(&super::pack_args(&[String::new()])), [String::new()], "one empty argument stays one");
    }

    /// Files put on the clipboard read back, copied or cut, Thai names and spaces whole; nothing
    /// to put changes nothing. The person's words on the clipboard are put back after.
    #[cfg(windows)]
    #[test]
    fn files_on_the_clipboard() {
        use std::path::PathBuf;
        let before = crate::grid::clipboard_words();
        let files = vec![PathBuf::from(r"C:\งาน\รายงาน ปี 2569.docx"), PathBuf::from(r"D:\a b\c.txt")];
        // another program may hold the clipboard a moment: tried again
        let put = |cut| (0..20).any(|_| super::set_clipboard_files(&files, cut) || { std::thread::sleep(std::time::Duration::from_millis(50)); false });
        assert!(put(false));
        assert_eq!(super::clipboard_files(), Some(super::ClipboardFiles { files: files.clone(), cut: false }));
        assert!(put(true));
        assert_eq!(super::clipboard_files().map(|c| c.cut), Some(true));
        assert!(!super::set_clipboard_files(&[], false), "none: nothing put");
        assert!(!super::set_clipboard_files(&[PathBuf::from("a\0b")], false), "a NUL: not a path");
        assert_eq!(super::clipboard_files().map(|c| c.files.len()), Some(2), "left alone");
        crate::grid::put_on_clipboard(&before.unwrap_or_default());
        assert_eq!(super::clipboard_files(), None, "words: no files");
    }
}
