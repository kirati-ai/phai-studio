//! Handles. A control is `Copy` on Windows (a window handle); here it is its number among the
//! form's controls, so a program's code copies controls the same way.

/// A control or a window - Windows' HWND, as the code Studio writes and the program's code pass
/// it around. 0 is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HWND(pub u32);

impl HWND {
    /// No control.
    pub fn is_invalid(self) -> bool {
        self.0 == 0
    }
}

/// Shows a message with OK - WinForms' MessageBox.Show.
pub fn message(text: &str) {
    crate::os::form::message_box(HWND(0), text, "", crate::os::form::MessageBoxButtons::Ok, crate::os::form::MessageBoxIcon::Information);
}
