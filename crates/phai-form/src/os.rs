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
            | Kind::List
            | Kind::Browser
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

[[control]]
kind = "tabs"
id = "pages"
bounds = [320, 140, 70, 60]
tabs = ["Browse", "SQL"]

[[control]]
kind = "list"
id = "slots"
bounds = [320, 0, 70, 60]
columns = [["Name", 120], ["Kind", 80]]

[[control]]
kind = "browser"
id = "page"
bounds = [320, 70, 70, 60]
"#;

    /// phai-ui-os's test forms: their Linux code is what this writer writes now. `PHAI_BLESS=1` writes it
    /// (the writer is Studio's: the same as `phai-studio gen`, without building Studio).
    #[test]
    fn phai_ui_os_test_forms_are_in_step() {
        // every form of each (the ledger's second window too)
        for (name, form) in [("coffee", "main_window"), ("ledger", "main_window"), ("ledger", "entry_dialog")] {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../phai-ui-os/tests").join(name);
            let f = FormFile::parse(&std::fs::read_to_string(dir.join(format!("{form}.phf"))).unwrap()).unwrap();
            let path = dir.join(format!("os/{form}_ui.rs"));
            if std::env::var_os("PHAI_BLESS").is_some() {
                std::fs::write(&path, generate(&f)).unwrap();
            }
            let kept = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
            assert!(kept == generate(&f), "phai-ui-os/tests/{name}/os/{form}_ui.rs is not what os::generate writes: PHAI_BLESS=1 cargo test -p phai-form --lib in_step");
        }
    }

    #[test]
    fn a_link_and_a_label_s_own_font_on_linux() {
        let f = FormFile::parse("format = 1\n[form]\nname = \"About\"\ntitle = \"About\"\nsize = [300, 100]\n\n[[control]]\nkind = \"link\"\nid = \"site\"\ntext = \"Site\"\nbounds = [0, 0, 100, 22]\non_click = \"site_clicked\"\n\n[[control]]\nkind = \"label\"\nid = \"name\"\ntext = \"Name\"\nbounds = [0, 30, 200, 36]\nfont_size = 16\nbold = true\n\n[[control]]\nkind = \"label\"\nid = \"plain\"\ntext = \"Plain\"\nbounds = [0, 70, 200, 22]\n").expect("the form");
        let code = generate(&f);
        assert!(code.contains("pub site: phai_ui::ctl::LinkLabel,"), "{code}");
        assert!(code.contains("form::on_link(ui.site.hwnd(), call(&me, |e: &mut E, ui: &AboutUi| e.site_clicked(ui)));"), "{code}");
        assert!(code.contains("form::set_font(name, 16, true);"), "{code}");
        assert!(!code.contains("form::set_font(plain"), "a label of the form's font says nothing: {code}");
    }

    /// A label's own colours (BackColor, ForeColor) and its TextAlign go to Linux as on Windows.
    #[test]
    fn a_label_s_own_colours_on_linux() {
        let f = FormFile::parse("format = 1\n[form]\nname = \"Pick\"\ntitle = \"Pick\"\nsize = [300, 100]\n\n[[control]]\nkind = \"label\"\nid = \"badge\"\ntext = \"My\"\nbounds = [0, 0, 40, 26]\ntext_align = \"center\"\nback_color = \"#00758f\"\nfore_color = \"#ffffff\"\n\n[[control]]\nkind = \"label\"\nid = \"plain\"\ntext = \"Plain\"\nbounds = [0, 30, 200, 22]\nbold = true\n\n[[control]]\nkind = \"panel\"\nid = \"pane\"\nbounds = [0, 60, 200, 30]\nback_color = \"#fbeeee\"\n").expect("the form");
        let code = generate(&f);
        assert!(code.contains("let _ = phai_ui::win::set_own_style(badge, \"background: #00758f; color: #ffffff\");"), "{code}");
        // boldness is set_font's; a pane's colour made for Windows' light theme stays the theme's on Linux
        assert!(!code.contains("set_own_style(pane"), "{code}");
        assert!(code.contains("phai_ui::props::text_align(badge, \"center\");"), "{code}");
        assert!(!code.contains("set_own_style(plain") && !code.contains("text_align(plain"), "{code}");
    }

    /// A row of a list double-clicked is heard on Linux (New Project's template opened); a button's DoubleClick
    /// is not yet (phai-ui-os has no double-click on a button).
    /// A button's icon by its glyph's name (Button.Image), the same call on Windows and Linux; the web leaves it out.
    #[test]
    fn a_button_s_glyph_on_both_systems() {
        let f = FormFile::parse("format = 1\n[form]\nname = \"Pick\"\ntitle = \"Pick\"\nsize = [300, 100]\n\n[[control]]\nkind = \"button\"\nid = \"add\"\ntext = \"Add\"\nglyph = \"NEW\"\nbounds = [0, 0, 150, 24]\n\n[[control]]\nkind = \"button\"\nid = \"ok\"\ntext = \"OK\"\nbounds = [0, 30, 90, 24]\n").expect("the form");
        let code = generate(&f);
        assert!(code.contains("phai_ui::props::glyph(add, \"NEW\");"), "{code}");
        assert_eq!(code.matches("props::glyph(").count(), 1, "{code}");
        let windows = crate::codegen::generate(&f, &crate::codegen::Options::default());
        assert!(windows.contains("phai_ui::props::glyph(add, \"NEW\");"), "{windows}");
        assert!(!crate::web::generate_for(&f, false).contains("props::glyph("));
    }

    #[test]
    fn a_list_s_double_click_on_linux() {
        let f = FormFile::parse("format = 1\n[form]\nname = \"Pick\"\ntitle = \"Pick\"\nsize = [300, 200]\n\n[[control]]\nkind = \"list\"\nid = \"rows\"\nbounds = [0, 0, 300, 150]\n[control.events]\ndouble_click = \"row_opened\"\n\n[[control]]\nkind = \"button\"\nid = \"ok\"\ntext = \"OK\"\nbounds = [0, 160, 80, 30]\n[control.events]\ndouble_click = \"ok_twice\"\n").expect("the form");
        let code = generate(&f);
        assert!(code.contains("form::on(ui.rows.hwnd(), \"dblclick\", call(&me, |e: &mut E, ui: &PickUi| e.row_opened(ui)));"), "{code}");
        assert!(!code.contains("e.ok_twice(ui)"), "{code}");
    }

    /// A log's text area (Studio's Output) on Linux: WordWrap off and its DoubleClick heard, as on Windows.
    /// A text area with a `language` is the code editor on Linux too (phai-editor's, drawn), as on Windows.
    #[test]
    fn a_code_editor_on_linux() {
        let f = FormFile::parse("format = 1\n[form]\nname = \"Q\"\ntitle = \"Q\"\nsize = [300, 200]\n\n[[control]]\nkind = \"textarea\"\nid = \"sql\"\nlanguage = \"sql\"\nbounds = [0, 0, 300, 200]\n\n[[control]]\nkind = \"textarea\"\nid = \"notes\"\nbounds = [0, 0, 300, 200]\n").expect("the form");
        let code = generate(&f);
        assert!(code.contains("phai_editor::view::attach(sql, \"\"); phai_editor::view::set_language(sql, phai_editor::syntax::Language::named(\"sql\"));"), "{code}");
        assert_eq!(code.matches("phai_editor::view::attach(").count(), 1, "a plain text area stays one: {code}");
    }

    #[test]
    fn a_text_area_s_word_wrap_and_double_click_on_linux() {
        let f = FormFile::parse("format = 1\n[form]\nname = \"Out\"\ntitle = \"Out\"\nsize = [300, 200]\n\n[[control]]\nkind = \"textarea\"\nid = \"text\"\nbounds = [0, 0, 300, 200]\nword_wrap = false\nread_only = true\n[control.events]\ndouble_click = \"line_opened\"\n\n[[control]]\nkind = \"textarea\"\nid = \"notes\"\nbounds = [0, 0, 300, 200]\n").expect("the form");
        let code = generate(&f);
        assert!(code.contains("phai_ui::props::word_wrap(text, false);"), "{code}");
        assert!(!code.contains("word_wrap(notes"), "a text area wraps unless it says not: {code}");
        assert!(code.contains("form::on(ui.text.hwnd(), \"dblclick\", call(&me, |e: &mut E, ui: &OutUi| e.line_opened(ui)));"), "{code}");
    }

    /// A combo whose words can be typed (`editable`, Windows' DropDown) is one on Linux too; one only chosen from is not.
    #[test]
    fn an_editable_combo_on_linux() {
        let f = FormFile::parse("format = 1\n[form]\nname = \"P\"\ntitle = \"P\"\nsize = [300, 200]\n\n[[control]]\nkind = \"combo\"\nid = \"field\"\nbounds = [0, 0, 300, 24]\neditable = true\n\n[[control]]\nkind = \"combo\"\nid = \"align\"\nbounds = [0, 30, 300, 24]\nitems = [\"Left\", \"Right\"]\n").expect("the form");
        let code = generate(&f);
        assert!(code.contains("phai_ui::props::editable(field, true);"), "{code}");
        assert!(!code.contains("editable(align"), "{code}");
    }

    /// A text box's KeyDown on Linux (Search's arrows in its box move the choice in the list), as on Windows; its
    /// KeyUp and KeyPress are not heard there yet, so they are not wired.
    #[test]
    fn a_text_box_s_key_down_on_linux() {
        let f = FormFile::parse("format = 1\n[form]\nname = \"Find\"\ntitle = \"Find\"\nsize = [300, 200]\n\n[[control]]\nkind = \"edit\"\nid = \"query\"\nbounds = [0, 0, 300, 26]\n[control.events]\nkey_down = \"query_key_down\"\nkey_up = \"query_key_up\"\nkey_press = \"query_key_press\"\n").expect("the form");
        let code = generate(&f);
        assert!(code.contains("form::on_key(ui.query.hwnd(), \"keydown\", call_with(&me, |e: &mut E, ui: &FindUi, a: &phai_ui::events::KeyEventArgs| e.query_key_down(ui, a)));"), "{code}");
        assert!(!code.contains("\"keyup\"") && !code.contains("on_key_press"), "{code}");
        assert!(code.contains("fn query_key_up(&mut self, ui: &FindUi, e: &phai_ui::events::KeyEventArgs) {}"), "the method is there, for the code to build on both: {code}");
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
        assert!(!code.contains("fixed_panel"), "the first pane keeps its size unless the form says");
        let kept = FormFile::parse("format = 1\n[form]\nname = \"W\"\ntitle = \"W\"\nsize = [400, 300]\n[[control]]\nkind = \"split\"\nid = \"panes\"\nbounds = [0, 0, 400, 300]\nfixed_panel = \"panel2\"\n").expect("a form");
        assert!(generate(&kept).contains("phai_ui::props::fixed_panel(panes, \"panel2\");"));
        assert!(crate::codegen::generate(&kept, &crate::codegen::Options::default()).contains("phai_ui::props::fixed_panel(panes, \"panel2\");"), "Windows' too");
        assert!(code.contains("form::on(ui.halves.hwnd(), \"change\", call(&me, |e: &mut E, ui: &MainWindowUi| e.halves_moved(ui)));"), "{code}");
        assert!(code.contains("phai_ui::menu::menu_bar(hwnd, menus, chosen(&me));"), "the menu bar, drawn by Phai");
        assert!(code.contains("\"exit\" => e.exit(ui),"), "its item's method");
        assert!(!code.contains("phai_ui::win::el"), "nothing of a web page");
        // the toolbar: its buttons, one down and one greyed from the start
        assert!(code.contains("let toolbar = phai_ui::menu::toolbar(hwnd, area, vec![phai_ui::menu::Tool { id: \"save\", label: t(\"Save\"), glyph: 59214, toggle: false }, phai_ui::menu::Tool { id: \"wrap\", label: t(\"Wrap\"), glyph: 59169, toggle: true }], 34, chosen(&me));"), "{code}");
        assert!(code.contains("phai_ui::menu::set_item_checked(hwnd, \"wrap\", true);") && code.contains("phai_ui::menu::set_item_enabled(hwnd, \"save\", false);"), "{code}");
        assert!(code.contains("            toolbar,"));
        assert!(code.contains("\"save\" => e.save(ui),"), "its button's method");
        assert!(left_out(&f).is_empty(), "a ListView and a web page too: {:?}", left_out(&f));
        // what a Windows form's Ui has beyond the web's, the same on Linux (Phai DB Studio's windows, 2026-12-17)
        for has in [
            "pub fn title(&self) -> String {",
            "pub fn set_title(&self, s: &str) {",
            "pub fn set_item_text(&self, item: &str, text: &str) {",
            "pub fn invoker(&self) -> phai_ui::invoke::Invoker {",
            "pub fn begin_invoke<E: MainWindowEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &MainWindowUi) + Send + 'static) -> bool {",
            "pub fn invoke<E: MainWindowEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &MainWindowUi) + Send + 'static) {",
            "phai_ui::invoke::serve(hwnd, move |work: phai_ui::invoke::Work| {",
            "pub fn relabel(&self) {",
            "form::set_tab_names(self.pages.hwnd(), &[t(\"Browse\"), t(\"SQL\")]);",
            "phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.ok.hwnd()), t(\"OK\"));",
            "pub fn show_tabs_pages(&self, on: bool) {",
            "pub fn show_dialog_for<E: MainWindowEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {",
            "pub slots: phai_ui::ctl::ListView,",
            "pub page: phai_ui::ctl::WebBrowser,",
        ] {
            assert!(code.contains(has), "{has}\n{code}");
        }
        // a second window: a window of its own, its program kept while it is open, given back after a dialog
        assert!(!code.contains("second_window"), "{code}");
        assert!(code.contains("let (hwnd, host) = Self::make_host(false, events);\n        form::show(owner, hwnd, Box::new(host));"), "{code}");
        assert!(code.contains("let answer = form::show_dialog(owner, hwnd);\n        (answer, Rc::try_unwrap(host).ok().map(|h| h.into_inner().events))"), "{code}");
        assert!(code.contains("fn make_host<E: MainWindowEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {"), "{code}");
        // a button's DialogResult and the form's AcceptButton/CancelButton, as on Windows
        use crate::HasProps;
        let mut d = FormFile::parse(FORM).expect("the form");
        d.form.set_prop("accept_button", Some(toml::Value::String("ok".into())));
        d.control.iter_mut().find(|c| c.id == "ok").unwrap().set_prop("dialog_result", Some(toml::Value::String("ok".into())));
        d.control.iter_mut().find(|c| c.id == "pages").unwrap().set_prop("tab_strip", Some(toml::Value::Boolean(false)));
        let dc = generate(&d);
        assert!(dc.contains("phai_ui::props::tab_strip(pages, false);"), "TabStrip off: {dc}");
        assert!(dc.contains("form::set_dialog_result(host.borrow().ui.ok.hwnd(), form::DialogResult::Ok);"), "{dc}");
        assert!(dc.contains("form::set_default_buttons(hwnd, Some(host.borrow().ui.ok.hwnd()), None);"), "{dc}");
        // a user control: put in a panel of another window on Linux too (create_in), its controls given to the
        // form's code (with), its own event raised (notify_parent); a form that is none has none of it
        assert!(!code.contains("create_in") && !code.contains("PLACED"), "{code}");
        let mut u = FormFile::parse(FORM).expect("the form");
        u.form.set_prop("user_control", Some(toml::Value::Boolean(true)));
        let uc = generate(&u);
        for has in [
            "pub fn create_in<E: MainWindowEvents + 'static>(parent: HWND, id: i32, events: E) -> HWND {",
            "form::set_next_parent(parent);\n        let (hwnd, host) = Self::make_host(false, events);",
            "form::keep_in(hwnd, Box::new(host));",
            "pub fn with<R>(h: impl Into<HWND>, f: impl FnOnce(&MainWindowUi) -> R) -> Option<R> {",
            "pub fn notify_parent(&self) {\n        form::notify_parent(self.hwnd);",
            "static PLACED: RefCell<std::collections::HashMap<u32, Rc<dyn Fn(&mut dyn FnMut(&MainWindowUi)) -> bool>>>",
        ] {
            assert!(uc.contains(has), "{has}\n{uc}");
        }
        assert!(!crate::web::generate(&u).contains("create_in"), "the web's has none yet");
        // the web's own code is as it was
        let web = crate::web::generate(&f);
        assert!(web.contains("on a web page") && !web.contains("form::run();") && web.contains("phai_ui::menu::menu_bar"));
    }
}
