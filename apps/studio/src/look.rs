//! Phai Studio's own look: blue, so Studio stands apart from the programs it makes, which are
//! Phai green (the owner, 2026-12-05: "อยาก เปลี่ยน theme ของ phai studio เป็นสีน้ำเงิน จะได้ดู
//! แตกต่างจาก phai อื่นๆ"). It is phai-ui's light or dark theme with Studio's blue in its
//! variables, set as the program's own (`theme::set_program`), so a form's theme never takes
//! Studio's windows. The form being designed draws in its project's theme, or Phai's standard
//! green when the project has none: `theme::set_for_window` on the canvas's surface.

use phai_ui::theme::{self, Theme};

/// Studio's blue over phai-ui's light theme: the accent, its hover and pressed shades, the light
/// tint behind what is hovered or chosen, and the pressed primary button's words.
pub const LIGHT_CSS: &str = r#"@import "phai:light";
:root {
  --accent: #1a64c8;
  --accent-hover: #1557b0;
  --accent-pressed: #114690;
  --accent-tint: #e8f0fb;
  --accent-tint-pressed: #d2e2f7;
}
button.primary:pressed { color: #e3edfa; }
"#;

/// The same over the dark theme: the blue lifted so it reads on dark grey, dark words on it.
pub const DARK_CSS: &str = r#"@import "phai:dark";
:root {
  --accent: #4c9be8;
  --accent-hover: #63aaf0;
  --accent-pressed: #3a86d4;
  --accent-tint: #1d2d42;
  --accent-tint-pressed: #233a56;
}
button.primary, button.primary:hover, button.primary:pressed { color: #0b1726; }
button.pager, button.pager:hover, button.pager:pressed, button.pager:disabled, button.pager-current, button.pager-current:disabled { color: #0b1726; }
checkbox, radio { accent-color: #0b1726; }
"#;

/// Studio's theme, light or dark.
pub fn studio(dark: bool) -> Theme {
    Theme::parse(if dark { DARK_CSS } else { LIGHT_CSS }).expect("Studio's own theme reads")
}

/// The theme of a form with no theme of its own: Phai's standard, as the program will show it.
pub fn form_default(dark: bool) -> Theme {
    if dark {
        Theme::dark()
    } else {
        Theme::light()
    }
}

/// Makes Studio's own look light or dark (its windows repaint after `win::retheme`).
pub fn apply(dark: bool) {
    theme::set_program(studio(dark));
}

/// The window the form being designed is drawn in: the canvas's surface.
pub fn form_window() -> Option<windows::Win32::Foundation::HWND> {
    crate::studio()?.canvas.as_ref().map(|c| c.surface)
}

/// The theme the form being designed draws with (its project's, or Phai's standard).
pub fn form_theme() -> std::sync::Arc<Theme> {
    match form_window() {
        Some(h) => phai_ui::win::theme_of(h),
        None => theme::current(),
    }
}

/// Gives the form being designed theme `th` (the Theme Editor's changes as they are made);
/// Studio's own windows keep Studio's look.
pub fn set_form(th: Theme) {
    match form_window() {
        Some(h) => {
            theme::set_for_window(h.0 as isize, Some(th));
            if let Some(s) = crate::studio() {
                phai_ui::win::retheme(s.hwnd);
            }
        }
        None => theme::set(th),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use phai_ui::theme::Color;

    /// Studio is blue, light and dark, and the forms it makes keep Phai green.
    #[test]
    fn studio_is_blue_and_forms_stay_green() {
        let light = studio(false);
        assert_eq!(light.var_color("--accent"), Some(Color::rgb(0x1a, 0x64, 0xc8)));
        assert!(!light.is_dark());
        let dark = studio(true);
        assert_eq!(dark.var_color("--accent"), Some(Color::rgb(0x4c, 0x9b, 0xe8)));
        assert!(dark.is_dark());
        assert_eq!(form_default(false).var_color("--accent"), Some(Color::rgb(0x12, 0x85, 0x5f)), "a form's own: Phai green");
        // every place that took the green now takes the blue: no green variable left in Studio's look
        for t in [&light, &dark] {
            for v in ["--accent", "--accent-hover", "--accent-pressed", "--accent-tint", "--accent-tint-pressed"] {
                let c = t.var_color(v).unwrap();
                assert!(c.b > c.g, "{v} is blue: {c:?}");
            }
        }
    }
}
