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
