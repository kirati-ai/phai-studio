//! The code of a Windows form for Linux (docs/linux-plan.md): `src/os/<form>_ui.rs`, the same
//! `<Form>Ui` and `<Form>Events` as `<form>_ui.rs`, on phai-ui-os - phai-surface draws the form in
//! phai-app's window. Written by the web's writer ([`crate::web`]), which calls the same `form::`
//! functions; what phai-ui-os does not have yet is left out, and [`left_out`] says what.

use crate::{FormFile, Kind};

/// Whether a control of `kind` is on the window on Linux yet (steps ล1 and ล2 of docs/linux-plan.md).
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
            | Kind::Tabs
            | Kind::ContextMenu
            | Kind::OpenFile
            | Kind::SaveFile
            | Kind::FolderDialog
            | Kind::Grid
            | Kind::Tree
            | Kind::Split
    )
}

/// What of `f` is not on Linux yet: its controls (`id (kind)`).
pub fn left_out(f: &FormFile) -> Vec<String> {
    f.control.iter().filter(|c| !on_os(c.kind)).map(|c| format!("{} ({})", c.id, c.kind.name())).collect()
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
items = [{ label = "Exit", id = "exit" }, { label = "Wrap", id = "wrap", checked = true, check_on_click = true }]

[[toolbar]]
id = "save"
label = "Save"
glyph = "SAVE"
disabled = true

[[toolbar]]
id = "wrap"
label = "Wrap"
glyph = "SEARCH"
toggle = true
checked = true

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
columns = [["Item", 160], ["Qty", 60]]
page_size = 25
on_change = "order_edited"
events = { selection_changed = "order_chosen" }

[[control]]
kind = "tree"
id = "folders"
bounds = [0, 0, 100, 100]
items = ["งาน", "  เอกสาร", "ตลาด"]
expand_all = true
on_select = "folder_chosen"

[[control]]
kind = "split"
id = "halves"
bounds = [0, 0, 300, 130]
on_change = "halves_moved"

[[control]]
kind = "statusbar"
id = "status"
text = "Ready"
bounds = [0, 0, 0, 26]
dock = "bottom"
"#;

    /// phai-ui-os's test forms: their Linux code is what this writer writes now. `PHAI_BLESS=1` writes it
    /// (the writer is Studio's: the same as `phai-studio gen`, without building Studio).
    #[test]
    fn phai_ui_os_test_forms_are_in_step() {
        for name in ["coffee", "ledger"] {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../phai-ui-os/tests").join(name);
            let f = FormFile::parse(&std::fs::read_to_string(dir.join("main_window.phf")).unwrap()).unwrap();
            let path = dir.join("os/main_window_ui.rs");
            if std::env::var_os("PHAI_BLESS").is_some() {
                std::fs::write(&path, generate(&f)).unwrap();
            }
            let kept = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
            assert!(kept == generate(&f), "phai-ui-os/tests/{name}/os/main_window_ui.rs is not what os::generate writes: PHAI_BLESS=1 cargo test -p phai-form --lib in_step");
        }
    }

    #[test]
    fn a_windows_form_for_linux() {
        let f = FormFile::parse(FORM).expect("the form");
        let code = generate(&f);
        assert!(code.contains("for Linux - do not change this file"));
        assert!(code.contains("form::run();"), "run waits for the window");
        assert!(code.contains("form::on(ui.ok.hwnd(), \"click\""), "the button's method");
        assert!(code.contains("form::set_placeholder(name, t(\"Your name\"));"));
        // a grid: its columns, its pages, a cell changed and a row chosen
        assert!(code.contains("pub orders: phai_ui::ctl::Grid,"), "{code}");
        assert!(code.contains("form::set_columns(orders, &[(t(\"Item\"), 160), (t(\"Qty\"), 60)]);"), "{code}");
        assert!(code.contains("phai_ui::ctl::Grid(orders).set_page_size(25);"));
        assert!(code.contains("form::on(ui.orders.hwnd(), \"input\", call(&me, |e: &mut E, ui: &MainWindowUi| e.order_edited(ui)));"), "{code}");
        assert!(code.contains("form::on(ui.orders.hwnd(), \"select\", call(&me, |e: &mut E, ui: &MainWindowUi| e.order_chosen(ui)));"), "{code}");
        // a tree: its nodes from the form's lines, opened, a node chosen
        assert!(code.contains("pub folders: phai_ui::ctl::TreeView,"));
        assert!(code.contains("phai_ui::tree::set_lines(folders, &[\"งาน\", \"  เอกสาร\", \"ตลาด\"]);"), "{code}");
        assert!(code.contains("phai_ui::ctl::TreeView(folders).expand_all();"));
        assert!(code.contains("form::on(ui.folders.hwnd(), \"change\", call(&me, |e: &mut E, ui: &MainWindowUi| e.folder_chosen(ui)));"), "{code}");
        // a split container: its way, its bar and the controls in each pane
        assert!(code.contains("pub halves: phai_ui::ctl::SplitContainer,"));
        assert!(code.contains("form::set_split(halves, true, 148, &[\"orders\", \"folders\"], &[]);"), "{code}");
        assert!(code.contains("form::on(ui.halves.hwnd(), \"change\", call(&me, |e: &mut E, ui: &MainWindowUi| e.halves_moved(ui)));"), "{code}");
        assert!(code.contains("phai_ui::menu::menu_bar(hwnd, menus, chosen(&me));"), "the menu bar, drawn by Phai");
        assert!(code.contains("\"exit\" => e.exit(ui),"), "its item's method");
        assert!(!code.contains("phai_ui::win::el"), "nothing of a web page");
        // the toolbar: its buttons, one down and one greyed from the start
        assert!(code.contains("let toolbar = phai_ui::menu::toolbar(hwnd, area, vec![phai_ui::menu::Tool { id: \"save\", label: t(\"Save\"), glyph: 59214, toggle: false }, phai_ui::menu::Tool { id: \"wrap\", label: t(\"Wrap\"), glyph: 59169, toggle: true }], 34, chosen(&me));"), "{code}");
        assert!(code.contains("phai_ui::menu::set_item_checked(hwnd, \"wrap\", true);") && code.contains("phai_ui::menu::set_item_enabled(hwnd, \"save\", false);"), "{code}");
        assert!(code.contains("            toolbar,"));
        assert!(code.contains("\"save\" => e.save(ui),"), "its button's method");
        assert!(left_out(&f).is_empty());
        // the web's own code is as it was
        let web = crate::web::generate(&f);
        assert!(web.contains("on a web page") && !web.contains("form::run();") && web.contains("phai_ui::menu::menu_bar"));
    }
}
