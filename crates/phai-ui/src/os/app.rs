//! phai-ui's everyday calls on Linux, so a program that uses them builds there: the time now by
//! the computer's own zone, a file or web address opened with what the desktop opens it with,
//! the program's folder, the end of the program.

use std::path::PathBuf;

pub use crate::convert::DateTime;

thread_local! {
    /// What the program put on the clipboard (the desktop's own clipboard comes in a later step).
    static CLIP: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// The words on the clipboard. Until phai-app hands the desktop's clipboard to programs, what
/// this program itself put there.
pub fn clipboard_text() -> String {
    CLIP.with(|c| c.borrow().clone())
}

/// Words put on the clipboard (this program's, as [`clipboard_text`] says).
pub fn set_clipboard_text(text: &str) {
    CLIP.with(|c| *c.borrow_mut() = text.to_string());
}

/// A file, folder or web address opened as the desktop opens it (`xdg-open`; on Windows `start`).
pub fn open_with_windows(target: &str) {
    #[cfg(windows)]
    let r = std::process::Command::new("cmd").args(["/C", "start", "", target]).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(target).spawn();
    if let Err(e) = r {
        eprintln!("phai-ui-os: cannot open {target}: {e}");
    }
}

/// The folder the program is in.
pub fn app_folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

/// Ends the program: its window closes ([`crate::os::form::close`] of the main window).
pub fn exit_app() {
    crate::os::form::quit();
}

/// The local date and time now: the clock in UTC moved by the zone the computer is in
/// (`/etc/localtime`, or `TZ` naming a file under /usr/share/zoneinfo); UTC when it has none.
/// One code for every program: [`crate::sys::local_now`].
pub fn now() -> DateTime {
    crate::sys::local_now()
}

pub use crate::sys::{date_time, tzif_offset};
