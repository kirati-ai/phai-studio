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
}
