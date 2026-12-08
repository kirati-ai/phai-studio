//! The code of a Windows form for Linux (docs/linux-plan.md): `src/os/<form>_ui.rs`, the same
//! `<Form>Ui` and `<Form>Events` as `<form>_ui.rs`, on phai-ui-os - phai-surface draws the form in
//! phai-app's window. Written by the web's writer ([`crate::web`]), which calls the same `form::`
//! functions; what phai-ui-os does not have yet is left out, and [`left_out`] says what.

use crate::{FormFile, Kind};

/// Whether a control of `kind` is on the window on Linux yet (step ล1 of docs/linux-plan.md).
pub fn on_os(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Label
            | Kind::Link
            | Kind::Button
            | Kind::Edit
            | Kind::Textarea
            | Kind::Rich
            | Kind::Masked
            | Kind::Number
            | Kind::Checkbox
            | Kind::Radio
            | Kind::ListBox
            | Kind::CheckedList
            | Kind::Combo
            | Kind::Panel
            | Kind::Group
            | Kind::Flow
            | Kind::Table
            | Kind::Progress
            | Kind::Slider
            | Kind::Picture
            | Kind::Statusbar
            | Kind::Timer
    )
}

/// What of `f` is not on Linux yet: its controls (`id (kind)`), its menus and toolbar.
pub fn left_out(f: &FormFile) -> Vec<String> {
    let mut out: Vec<String> = f.control.iter().filter(|c| !on_os(c.kind)).map(|c| format!("{} ({})", c.id, c.kind.name())).collect();
    if !f.menu.is_empty() {
        out.push("menu".into());
    }
    if !f.toolbar.is_empty() {
        out.push("toolbar".into());
    }
    out
}

/// `src/os/<form>_ui.rs` for `f`.
pub fn generate(f: &FormFile) -> String {
    crate::web::generate_for(f, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORM: &str = r#"
format = 1

[form]
name = "MainWindow"
title = "My app"
size = [396, 212]

[[menu]]
label = "File"
items = [{ label = "Exit", id = "exit" }]

[[control]]
kind = "edit"
id = "name"
bounds = [16, 78, 358, 40]
anchor = "left top right"
placeholder = "Your name"

[[control]]
kind = "button"
id = "ok"
text = "OK"
bounds = [16, 128, 358, 44]
class = "primary"
on_click = "ok_clicked"

[[control]]
kind = "grid"
id = "orders"
bounds = [0, 0, 100, 100]

[[control]]
kind = "statusbar"
id = "status"
text = "Ready"
bounds = [0, 0, 0, 26]
dock = "bottom"
"#;

    /// phai-ui-os's test form: its Linux code is what this writer writes now.
    #[test]
    fn phai_ui_os_test_form_is_in_step() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../phai-ui-os/tests/coffee");
        let f = FormFile::parse(&std::fs::read_to_string(dir.join("main_window.phf")).unwrap()).unwrap();
        let kept = std::fs::read_to_string(dir.join("os/main_window_ui.rs")).unwrap().replace("\r\n", "\n");
        assert!(kept == generate(&f), "phai-ui-os/tests/coffee/os/main_window_ui.rs is not what os::generate writes: phai-studio gen crates/phai-ui-os/tests/coffee");
    }

    #[test]
    fn a_windows_form_for_linux() {
        let f = FormFile::parse(FORM).expect("the form");
        let code = generate(&f);
        assert!(code.contains("for Linux - do not change this file"));
        assert!(code.contains("form::run();"), "run waits for the window");
        assert!(code.contains("form::on(ui.ok.hwnd(), \"click\""), "the button's method");
        assert!(code.contains("form::set_placeholder(name, t(\"Your name\"));"));
        assert!(!code.contains("orders"), "a grid is not on Linux yet");
        assert!(!code.contains("phai_ui::menu"), "nor menus");
        assert!(!code.contains("phai_ui::win::el"), "nothing of a web page");
        assert_eq!(left_out(&f), ["orders (grid)", "menu"]);
        // the web's own code is as it was
        let web = crate::web::generate(&f);
        assert!(web.contains("on a web page") && !web.contains("form::run();") && web.contains("phai_ui::menu::menu_bar"));
    }
}
