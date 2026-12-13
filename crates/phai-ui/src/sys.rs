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
