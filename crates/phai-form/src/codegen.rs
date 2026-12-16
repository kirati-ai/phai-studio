//! Rust from a form: `<name>_ui.rs`, which Phai Studio writes whole on every save, and the first
//! `<name>.rs`, which is the programmer's from then on (see `docs/phaiform.md`).
//!
//! The generated file builds the window with phai-ui - the same calls the designer's canvas makes
//! (`live.rs`) - so what is designed is what runs. Handlers are methods of a trait whose default
//! bodies do nothing: a handler added in the form never breaks the programmer's code, and the
//! designer never has to read that code back.

use std::fmt::Write;

use crate::model::{parse_anchor, snake, Control, FormFile, HasProps, Kind};
use crate::events::{self as ev, Args, Source};
use crate::props;

/// Where the theme is, if the form has one.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// For `include_str!`, relative to the generated file: the theme built into the program.
    pub theme_include: Option<String>,
    /// Relative to the crate's `Cargo.toml`: the file a debug build watches, so a saved change to
    /// the theme shows in the running program.
    pub theme_watch: Option<String>,
    /// Relative to the crate's `Cargo.toml`: the form file itself, which a debug build's Live
    /// Inspector (F12) saves into.
    pub form_file: Option<String>,
    /// The files the theme imports - a theme pack the project carries (`@import
    /// "themes/ocean/theme.css";`), as deep as they go: the name the sheet asks for, and its
    /// `include_str!` path. Built into the program with the theme, so it reads them where it runs.
    pub theme_files: Vec<(String, String)>,
    /// The form's string tables, read from beside it (`topbar.en.phs`): each language and the
    /// table's text, built into a form for Phai OS (`strings::tables_beside`).
    pub words: Vec<(String, String)>,
}

/// The theme's imported files as a closure the program reads them through (`parse_with`,
/// `flatten`): each name its `include_str!`.
pub(crate) fn theme_files_fn(files: &[(String, String)]) -> String {
    let mut s = String::from("&|n: &str| match n { ");
    for (name, path) in files {
        s += &format!("{} => Ok(include_str!({}).to_string()), ", lit(name), lit(path));
    }
    s += "_ => Err(format!(\"@import {n:?}: not built into the program\")) }";
    s
}

/// The id a control's window gets: 2000 and up, in form order.
fn control_id(i: usize) -> i32 {
    2000 + i as i32
}

fn const_name(s: &str) -> String {
    format!("ID_{}", s.to_ascii_uppercase())
}

fn lit(s: &str) -> String {
    format!("{s:?}")
}

fn anchor_code(c: &Control) -> String {
    let a = parse_anchor(c.anchor.as_deref()).unwrap_or_default();
    format!("Anchor {{ left: {}, top: {}, right: {}, bottom: {} }}", a.left, a.top, a.right, a.bottom)
}

fn dock_code(c: &Control) -> &'static str {
    match c.dock.as_deref() {
        Some("top") => "Dock::Top",
        Some("bottom") => "Dock::Bottom",
        Some("left") => "Dock::Left",
        Some("right") => "Dock::Right",
        Some("fill") => "Dock::Fill",
        _ => "Dock::None",
    }
}

/// A property of words as the generated code has it: `t("...")`, or `""` for none.
/// A file dialog component's making (`phai_ui::ctl::OpenFileDialog::new(hwnd, ...)`), the same for Windows and
/// Linux; `id`: its number on the form, for its FileOk (None: no FileOk). None for any other kind.
pub(crate) fn file_dialog(c: &Control, id: Option<&str>) -> Option<String> {
    let with_id = match id {
        Some(id) if c.events.contains_key("file_ok") => format!(".with_id({id})"),
        _ => String::new(),
    };
    Some(match c.kind {
        Kind::OpenFile => format!("phai_ui::ctl::OpenFileDialog::new(hwnd, {}, {}, {}, {}, {}){with_id}", words(c, "title"), words(c, "filter"), lit(c.word("initial_directory").unwrap_or("")), lit(c.word("default_ext").unwrap_or("")), c.flag("multiselect", false)),
        Kind::SaveFile => format!("phai_ui::ctl::SaveFileDialog::new(hwnd, {}, {}, {}, {}){with_id}", words(c, "title"), words(c, "filter"), lit(c.word("initial_directory").unwrap_or("")), lit(c.word("default_ext").unwrap_or(""))),
        Kind::FolderDialog => format!("phai_ui::ctl::FolderBrowserDialog::new(hwnd, {}, {})", words(c, "title"), lit(c.word("initial_directory").unwrap_or(""))),
        _ => return None,
    })
}

fn words(c: &Control, name: &str) -> String {
    match c.word(name).filter(|s| !s.is_empty()) {
        Some(s) => format!("t({})", lit(s)),
        None => "\"\"".to_string(),
    }
}

fn text_of(c: &Control) -> String {
    c.text.clone().unwrap_or_default()
}

/// The calls that give control `c` its table properties (`props::CONTROL`) - `ui.` before its
/// name when `on_ui` - only those of words when `words_only` (the Thai or English again).
fn prop_calls(c: &Control, on_ui: bool, words_only: bool) -> Vec<String> {
    let name = if on_ui { format!("self.{}.hwnd()", c.id) } else { c.id.clone() };
    let mut out: Vec<String> = props::of_kind(c.kind)
        .filter(|s| matches!(s.how, props::How::Call | props::How::Chart) && (!words_only || s.ty == props::Ty::Words))
        .filter_map(|s| {
            c.prop(s.name).map(|v| match s.how {
                props::How::Chart => format!("phai_ui::chart::set({name}, {:?}, {});", s.name, props::chart_literal(s, v)),
                _ => format!("phai_ui::props::{}({name}, {});", s.name, props::rust_literal(s, v)),
            })
        })
        .collect();
    // a chart's series, each its own settings
    if c.kind == Kind::Chart && !words_only {
        for (k, p) in c.series_props.iter().enumerate() {
            for (key, v) in p {
                out.push(format!("phai_ui::chart::set_series({name}, {k}, {key:?}, {v:?});"));
            }
        }
    }
    if c.kind == Kind::Chart && words_only {
        for (k, p) in c.series_props.iter().enumerate() {
            if let Some(v) = p.get("legend_text").filter(|v| !v.is_empty()) {
                out.push(format!("phai_ui::chart::set_series({name}, {k}, \"legend_text\", t({v:?}));"));
            }
        }
    }
    out
}

/// A combo's items in the order shown: sorted when it is `sorted`.
pub fn combo_items(c: &Control) -> Vec<String> {
    let mut items = c.items.clone();
    if c.flag("sorted", false) {
        items.sort_by_key(|s| s.to_lowercase());
    }
    items
}

/// The page of the tabs shown first: the first tabs control's SelectedIndex.
pub fn first_page(f: &FormFile) -> usize {
    f.control.iter().find(|c| c.kind == Kind::Tabs).map(selected_page).unwrap_or(0)
}

/// The page tab control `tabs` opens on.
pub fn selected_page(tabs: &Control) -> usize {
    tabs.int("selected_index").unwrap_or(0).max(0) as usize
}

/// The tab control whose page control `c` is on: the one its `page_of` names, else the form's
/// first. `None` for a control on no page.
pub fn tabs_of<'a>(f: &'a FormFile, c: &Control) -> Option<&'a Control> {
    c.page?;
    match &c.page_of {
        Some(id) => f.control.iter().find(|x| x.kind == Kind::Tabs && &x.id == id),
        None => f.control.iter().find(|x| x.kind == Kind::Tabs),
    }
}

/// The generated method that shows tab control `tabs`'s page: `show_page` for the form's first,
/// `show_page_<id>` for another.
fn page_fn(f: &FormFile, tabs: &Control) -> String {
    let first = f.control.iter().find(|x| x.kind == Kind::Tabs).is_some_and(|x| x.id == tabs.id);
    if first {
        "show_page".into()
    } else {
        format!("show_page_{}", tabs.id)
    }
}

/// The controls Tab goes through, in its order, when any has a TabIndex; empty otherwise.
pub fn tab_order(f: &FormFile) -> Vec<usize> {
    let focusable = |c: &Control| props::find(c.kind, "tab_index").is_some();
    if !f.control.iter().any(|c| focusable(c) && c.int("tab_index").is_some()) {
        return vec![];
    }
    let mut v: Vec<usize> = (0..f.control.len()).filter(|i| focusable(&f.control[*i])).collect();
    v.sort_by_key(|i| (f.control[*i].int("tab_index").unwrap_or(i32::MAX), *i));
    v
}

/// The controls in a split container's first pane and in its second, by index.
pub type Panes = (Vec<usize>, Vec<usize>);

/// Each split container (its index) with the controls in its first pane and in its second: every
/// control laid out inside it, in the pane its middle is in.
pub fn split_panes(f: &FormFile) -> Vec<(usize, Panes)> {
    let mut out = Vec::new();
    for (s, sc) in f.control.iter().enumerate().filter(|(_, c)| c.kind == Kind::Split) {
        let [sx, sy, sw, sh] = sc.rect();
        let (vertical, d) = sc.split_bar();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for (i, c) in f.control.iter().enumerate() {
            if i == s || c.kind.is_component() || c.dock.as_deref().is_some_and(|d| d != "none") {
                continue;
            }
            let [x, y, w, h] = c.rect();
            if x < sx || y < sy || x + w > sx + sw || y + h > sy + sh {
                continue;
            }
            let first = if vertical { x + w / 2 < sx + d } else { y + h / 2 < sy + d };
            if first {
                a.push(i);
            } else {
                b.push(i);
            }
        }
        out.push((s, (a, b)));
    }
    out
}

/// A menu of `items` called `label`, put into `parent`: its items' ticks, greyed ones, pictures,
/// and its menus within it the same way.
fn menu_items(w: &mut String, items: &[crate::model::MenuItem], label: &str, parent: &str, n: &mut usize) {
    *n += 1;
    let me = format!("m{n}");
    let _ = writeln!(w, "            let {me} = wm::CreatePopupMenu().unwrap_or_default();");
    for it in items.iter().filter(|it| !it.hidden) {
        if it.separator {
            let _ = writeln!(w, "            let _ = wm::AppendMenuW({me}, wm::MF_SEPARATOR, 0, None);");
        } else if !it.items.is_empty() {
            menu_items(w, &it.items, it.label.as_deref().unwrap_or(""), &me, n);
        } else if let (None, Some(label)) = (&it.id, &it.label) {
            // words alone: a heading, greyed (Win32's menus have no heading of their own)
            let _ = writeln!(w, "            let s = wide(t({}));", lit(label));
            let _ = writeln!(w, "            let _ = wm::AppendMenuW({me}, wm::MF_STRING | wm::MF_GRAYED, 0, PCWSTR(s.as_ptr()));");
        } else if let (Some(id), Some(label)) = (&it.id, &it.label) {
            let key = it.key.as_deref().map(|k| format!(", {}", lit(&format!("\t{k}")))).unwrap_or_default();
            let text = if key.is_empty() { format!("t({})", lit(label)) } else { format!("&format!(\"{{}}{{}}\", t({}){key})", lit(label)) };
            let mut flags = vec!["wm::MF_STRING"];
            if it.checked {
                flags.push("wm::MF_CHECKED");
            }
            if it.disabled {
                flags.push("wm::MF_GRAYED");
            }
            let _ = writeln!(w, "            let s = wide({text});");
            let _ = writeln!(w, "            let _ = wm::AppendMenuW({me}, {}, {} as usize, PCWSTR(s.as_ptr()));", flags.join(" | "), const_name(id));
            if let Some(g) = &it.glyph {
                let _ = writeln!(w, "            phai_ui::icon::set_menu_glyph({me}, {} as u32, phai_ui::icon::glyph::{g});", const_name(id));
            }
        }
    }
    let _ = writeln!(w, "            let s = wide(t({}));", lit(label));
    let _ = writeln!(w, "            let _ = wm::AppendMenuW({parent}, wm::MF_POPUP, {me}.0 as usize, PCWSTR(s.as_ptr()));");
}

/// A context menu's items as `phai_ui::popup::Item` literals, its menus within it inside them.
fn popup_items(items: &[crate::model::MenuItem]) -> String {
    let all: Vec<String> = items
        .iter()
        .map(|it| {
            if it.separator {
                return "phai_ui::popup::Item::separator()".to_string();
            }
            let mut fields = Vec::new();
            if let Some(id) = &it.id {
                fields.push(format!("name: {}", lit(id)));
                if it.items.is_empty() {
                    fields.push(format!("id: {}", const_name(id)));
                }
            }
            fields.push(format!("label: t({})", lit(it.label.as_deref().unwrap_or(""))));
            if let Some(k) = &it.key {
                fields.push(format!("key: {}", lit(k)));
            }
            if let Some(g) = &it.glyph {
                fields.push(format!("glyph: phai_ui::icon::glyph::{g}"));
            }
            for (on, name) in [(it.checked, "checked"), (it.disabled, "disabled"), (it.hidden, "hidden")] {
                if on {
                    fields.push(format!("{name}: true"));
                }
            }
            if !it.items.is_empty() {
                fields.push(format!("items: {}", popup_items(&it.items)));
            }
            format!("phai_ui::popup::Item {{ {}, ..Default::default() }}", fields.join(", "))
        })
        .collect();
    format!("vec![{}]", all.join(", "))
}

/// Every item of the form's context menus, those in menus within them too, in order.
fn context_items(f: &FormFile) -> Vec<crate::model::MenuItem> {
    let mut out = Vec::new();
    for c in f.control.iter().filter(|c| c.kind == Kind::ContextMenu) {
        for it in c.context_items() {
            out.extend(it.all().into_iter().cloned());
        }
    }
    out
}

/// The `phai_ui::ctl` type of a control of `kind` - its field's type in the generated struct.
/// A textarea's code language (`language = "sql"`), when it is one: it is a code editor then.
pub fn code_language(c: &Control) -> Option<&str> {
    (c.kind == Kind::Textarea).then(|| c.word("language")).flatten().filter(|l| !l.is_empty() && *l != "text")
}

/// Whether a form has a code editor - its project needs phai-editor.
pub fn needs_editor(f: &FormFile) -> bool {
    f.control.iter().any(|c| code_language(c).is_some())
}

pub fn ctl_type(kind: Kind) -> &'static str {
    match kind {
        Kind::Label => "Label",
        Kind::Edit | Kind::Textarea => "TextBox",
        Kind::Rich => "RichTextBox",
        Kind::Button => "Button",
        Kind::Checkbox => "CheckBox",
        Kind::Radio => "RadioButton",
        Kind::Combo => "ComboBox",
        Kind::List => "ListView",
        Kind::Grid => "Grid",
        Kind::Tree => "TreeView",
        Kind::Picture => "PictureBox",
        Kind::Browser => "WebBrowser",
        Kind::Chart => "Chart",
        Kind::Date => "DateTimePicker",
        Kind::Number => "NumericUpDown",
        Kind::Slider => "TrackBar",
        Kind::Progress => "ProgressBar",
        Kind::Group => "GroupBox",
        Kind::Tabs => "TabControl",
        Kind::Flow => "FlowPanel",
        Kind::Table => "TablePanel",
        Kind::Statusbar => "StatusBar",
        Kind::Timer => "Timer",
        Kind::ContextMenu => "ContextMenu",
        Kind::Panel => "Panel",
        Kind::ListBox => "ListBox",
        Kind::CheckedList => "CheckedListBox",
        Kind::Link => "LinkLabel",
        Kind::Masked => "MaskedTextBox",
        Kind::Calendar => "MonthCalendar",
        Kind::OpenFile => "OpenFileDialog",
        Kind::SaveFile => "SaveFileDialog",
        Kind::FolderDialog => "FolderBrowserDialog",
        Kind::ColorDialog => "ColorDialog",
        Kind::FontDialog => "FontDialog",
        Kind::ErrorProvider => "ErrorProvider",
        Kind::NotifyIcon => "NotifyIcon",
        Kind::Split => "SplitContainer",
        Kind::PrintDocument => "PrintDocument",
        Kind::BindingSource => "BindingSource",
        Kind::UserControl => "UserControl",
    }
}

/// Which of a control's values `data_binding` binds - `phai_ui::binding::Bound`'s name.
pub fn bound_as(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Edit | Kind::Textarea | Kind::Rich | Kind::Label | Kind::Button | Kind::Masked | Kind::Link | Kind::Group => "Text",
        Kind::Checkbox | Kind::Radio => "Checked",
        Kind::Number => "Number",
        Kind::Slider | Kind::Progress => "Value",
        Kind::Date => "Date",
        Kind::Calendar => "Calendar",
        Kind::Combo => "Combo",
        Kind::ListBox => "ListBox",
        _ => return None,
    })
}

/// `phai_ui::events`' name for an event code.
fn event_const(code: u16) -> &'static str {
    use phai_ui::events as e;
    match code {
        e::ENTER => "ENTER",
        e::LEAVE => "LEAVE",
        e::KEY_DOWN => "KEY_DOWN",
        e::KEY_UP => "KEY_UP",
        e::KEY_PRESS => "KEY_PRESS",
        e::MOUSE_ENTER => "MOUSE_ENTER",
        e::MOUSE_LEAVE => "MOUSE_LEAVE",
        e::MOUSE_DOWN => "MOUSE_DOWN",
        e::MOUSE_UP => "MOUSE_UP",
        e::MOUSE_MOVE => "MOUSE_MOVE",
        e::CLICK => "CLICK",
        e::DOUBLE_CLICK => "DOUBLE_CLICK",
        e::DRAG_DROP => "DRAG_DROP",
        e::PRINT_PAGE => "PRINT_PAGE",
        e::POSITION_CHANGED => "POSITION_CHANGED",
        e::FILE_OK => "FILE_OK",
        e::PAINT => "PAINT",
        e::MOUSE_WHEEL => "MOUSE_WHEEL",
        e::PAGE_CHANGED => "PAGE_CHANGED",
        e::POINT_CLICKED => "POINT_CLICKED",
        e::ZOOM_CHANGED => "ZOOM_CHANGED",
        e::SERIES_TOGGLED => "SERIES_TOGGLED",
        _ => "RESIZE",
    }
}

/// The call of a method given the event's arguments from `l` (a `WM_EVENT`'s) - or none.
fn event_call(h: &str, a: Args) -> String {
    match a.param() {
        Some(p) => format!("events.{h}(ui, unsafe {{ phai_ui::events::args::<{p}>(l) }})"),
        None => format!("events.{h}(ui)"),
    }
}

/// `<name>_ui.rs`.
pub fn generate(f: &FormFile, opts: &Options) -> String {
    let name = &f.form.name;
    let file = snake(name);
    let ui = format!("{name}Ui");
    let events = format!("{name}Events");
    let handlers = f.handlers();
    let mut o = String::new();
    let w = &mut o;

    let from = opts.form_file.as_deref().and_then(|p| p.rsplit('/').next()).map(str::to_string).unwrap_or_else(|| format!("{file}.{}", crate::FORM_EXT));
    if crate::phs::is_phs(f) {
        return crate::phs::generate(f, &from);
    }
    if crate::surface::is_phai(f) {
        return crate::surface::generate_with(f, &from, &opts.theme_files, &opts.words);
    }
    let _ = writeln!(w, "// Made by Phai Studio from {from} - do not change this file; change the form.");
    let _ = writeln!(w, "// Everything here is written again on every save.");
    let _ = writeln!(w);
    let _ = writeln!(w, "#![allow(dead_code, unused_imports, unused_variables, clippy::all)]");
    let _ = writeln!(w);
    for u in [
        "phai_ui::controls",
        "phai_ui::layout::{scale, unscale, Anchor, Dock, Item, Layout, Rect}",
        "phai_ui::text::t",
        "phai_ui::theme",
        "phai_ui::win::{self, wide}",
        "windows::core::PCWSTR",
        "windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM}",
        "windows::Win32::Graphics::Gdi::{self, HFONT}",
        "windows::Win32::UI::WindowsAndMessaging as wm",
    ] {
        let _ = writeln!(w, "use {u};");
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "/// Every English sentence this window shows - for the project's Thai table and its test.");
    let _ = writeln!(w, "pub const TEXTS: &[&str] = &[");
    for t in f.texts() {
        let _ = writeln!(w, "    {},", lit(&t));
    }
    let _ = writeln!(w, "];");
    let _ = writeln!(w);

    // Ids.
    for (i, h) in handlers.iter().enumerate() {
        let _ = writeln!(w, "const {}: i32 = {};", const_name(h), 1000 + i);
    }
    let _ = writeln!(w, "const ID_TOOLBAR: i32 = 1999;");
    for (i, c) in f.control.iter().enumerate() {
        let _ = writeln!(w, "const CONTROL_{}: i32 = {};", c.id.to_ascii_uppercase(), control_id(i));
    }
    let _ = writeln!(w);

    // The struct.
    let _ = writeln!(w, "/// The window and every control in it, by the ids the form gives them.");
    let _ = writeln!(w, "pub struct {ui} {{");
    let _ = writeln!(w, "    pub hwnd: HWND,");
    let _ = writeln!(w, "    pub font: HFONT,");
    if !f.toolbar.is_empty() {
        let _ = writeln!(w, "    pub toolbar: HWND,");
    }
    for c in &f.control {
        // What the list beside `ui.` says of it: a beginner is shown where its methods are.
        let _ = writeln!(w, "    /// The {} `{}` on this window: `ui.{}.` lists what it can do.", ctl_type(c.kind), c.id, c.id);
        let _ = writeln!(w, "    /// ไทย: {} ชื่อ {} บนหน้าต่างนี้ - พิมพ์ ui.{}. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง", ctl_type(c.kind), c.id, c.id);
        let _ = writeln!(w, "    pub {}: phai_ui::ctl::{},", c.id, ctl_type(c.kind));
    }
    for c in f.control.iter().filter(|c| c.bind.is_some()) {
        let _ = writeln!(w, "    /// The table {} shows, and what it held when last read.", c.id);
        let _ = writeln!(w, "    pub {}_data: phai_data::Binding,", c.id);
    }
    let _ = writeln!(w, "    layout: Layout,");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);

    // The trait.
    let _ = writeln!(w, "/// What the window tells the program. Every method does nothing until the program says otherwise.");
    let _ = writeln!(w, "pub trait {events} {{");
    let _ = writeln!(w, "    /// The window is made and about to show.");
    let _ = writeln!(w, "    fn loaded(&mut self, ui: &{ui}) {{}}");
    for h in &handlers {
        let _ = writeln!(w, "    fn {h}(&mut self, ui: &{ui}) {{}}");
    }
    for (h, a) in f.event_methods().into_iter().filter(|(h, _)| !handlers.contains(h)) {
        let _ = writeln!(w, "    fn {h}(&mut self, ui: &{ui}{}) {{}}", a.param().map(|p| format!(", e: &{p}")).unwrap_or_default());
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let user_control = f.form.flag("user_control", false);
    if user_control {
        let _ = writeln!(w, "thread_local! {{");
        let _ = writeln!(w, "    /// Each {name} on a form: its window and its controls, for the form's code ([`{ui}::with`]).");
        let _ = writeln!(w, "    static PLACED: std::cell::RefCell<std::collections::HashMap<isize, *const {ui}>> = std::cell::RefCell::new(std::collections::HashMap::new());");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "struct Host<E> {{");
    let _ = writeln!(w, "    ui: {ui},");
    let _ = writeln!(w, "    events: E,");
    let _ = writeln!(w, "    /// The program's main window: the program ends with it.");
    let _ = writeln!(w, "    main: bool,");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);

    // impl
    let _ = writeln!(w, "impl {ui} {{");
    let _ = writeln!(w, "    /// Makes the window and runs it until it is closed.");
    let _ = writeln!(w, "    pub fn run<E: {events} + 'static>(events: E) {{");
    if f.form.events.contains_key("another_instance") {
        let _ = writeln!(w, "        // AnotherInstance: one copy at a time; a second gives this one its arguments and ends");
        let _ = writeln!(w, "        let args: Vec<String> = std::env::args().skip(1).collect();");
        let _ = writeln!(w, "        if !phai_ui::sys::single_instance(concat!(env!(\"CARGO_PKG_NAME\"), \".{}\"), &args) {{", f.form.name);
        let _ = writeln!(w, "            return;");
        let _ = writeln!(w, "        }}");
    }
    let _ = writeln!(w, "        let hwnd = Self::create(events);");
    let _ = writeln!(w, "        win::run_loop(Some(hwnd));");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Makes the window and shows it; the caller runs the message loop.");
    let _ = writeln!(w, "    pub fn create<E: {events} + 'static>(events: E) -> HWND {{");
    let _ = writeln!(w, "        Self::make(None, events)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'");
    let _ = writeln!(w, "    /// `MdiParent` and `Show()`; it closes with it.");
    let _ = writeln!(w, "    pub fn show_mdi_child<E: {events} + 'static>(parent: HWND, events: E) -> HWND {{");
    let _ = writeln!(w, "        phai_ui::mdi::set_next_parent(parent);");
    let _ = writeln!(w, "        Self::make(Some(parent), events)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Shows this window beside `owner` (another window of the program) and returns at once,");
    let _ = writeln!(w, "    /// as `Show()` in WinForms. Closing it leaves the program running.");
    let _ = writeln!(w, "    pub fn show<E: {events} + 'static>(owner: HWND, events: E) -> HWND {{");
    let _ = writeln!(w, "        Self::make(Some(owner), events)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input");
    let _ = writeln!(w, "    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the");
    let _ = writeln!(w, "    /// button that closed it, or `Cancel`.");
    let _ = writeln!(w, "    pub fn show_dialog<E: {events} + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {{");
    let _ = writeln!(w, "        let hwnd = Self::make(Some(owner), events);");
    let starts_hidden = f.form.flag("start_hidden", false);
    if starts_hidden {
        let _ = writeln!(w, "        Self::first_shown(hwnd);");
    }
    let _ = writeln!(w, "        win::modal_loop(hwnd, owner);");
    let _ = writeln!(w, "        phai_ui::form::take_result(hwnd)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what");
    let _ = writeln!(w, "    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:");
    let _ = writeln!(w, "    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) {{ f.answer }}`.");
    let _ = writeln!(w, "    pub fn show_dialog_for<E: {events} + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {{");
    let _ = writeln!(w, "        let hwnd = Self::make(Some(owner), events);");
    if starts_hidden {
        let _ = writeln!(w, "        Self::first_shown(hwnd);");
    }
    let _ = writeln!(w, "        phai_ui::form::want_back(hwnd);");
    let _ = writeln!(w, "        win::modal_loop(hwnd, owner);");
    let _ = writeln!(w, "        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    if user_control {
        let fm = &f.form;
        let _ = writeln!(w, "    /// Puts this user control on `parent` - a form, or a panel on it - as control `id`, at its");
        let _ = writeln!(w, "    /// own size; the form places it. Its controls answer to `events`, its own code.");
        let _ = writeln!(w, "    pub fn create_in<E: {events} + 'static>(parent: HWND, id: i32, events: E) -> HWND {{");
        let _ = writeln!(w, "        win::init();");
        let _ = writeln!(w, "        let class = win::register({}, Some(proc_::<E>), None);", lit(&format!("Phai.{name}")));
        let _ = writeln!(w, "        unsafe {{");
        let _ = writeln!(w, "            let style = wm::WS_CHILD | wm::WS_VISIBLE | wm::WS_CLIPCHILDREN | wm::WS_CLIPSIBLINGS | wm::WS_TABSTOP;");
        let _ = writeln!(w, "            let hwnd = wm::CreateWindowExW(wm::WS_EX_CONTROLPARENT, PCWSTR(class.as_ptr()), PCWSTR::null(), style, 0, 0, win::px(parent, {}), win::px(parent, {}), Some(parent), Some(wm::HMENU(id as isize as *mut _)), Some(win::instance()), None).unwrap_or_default();", fm.size[0], fm.size[1]);
        let (back, fore) = (fm.word("back_color"), fm.word("fore_color"));
        if back.is_some() || fore.is_some() {
            let opt = |v: Option<&str>| v.map(|s| format!("Some({})", lit(s))).unwrap_or_else(|| "None".into());
            let _ = writeln!(w, "            phai_ui::form::set_colors(hwnd, {}, {});", opt(back), opt(fore));
        }
        if let Some(img) = fm.word("background_image") {
            let _ = writeln!(w, "            phai_ui::form::set_background_image(hwnd, {}, {});", lit(img), lit(fm.word("background_image_layout").unwrap_or("tile")));
        }
        let _ = writeln!(w, "            let ui = Self::build(hwnd);");
        for c in f.control.iter().filter(|c| c.bind.is_some()) {
            let _ = writeln!(w, "            if let Err(e) = ui.reload_{}() {{", c.id);
            let _ = writeln!(w, "                win::message(Some(hwnd), &e, t({}), wm::MB_ICONWARNING);", lit(&f.form.title));
            let _ = writeln!(w, "            }}");
        }
        let _ = writeln!(w, "            let host = Box::new(Host {{ ui, events, main: false }});");
        let _ = writeln!(w, "            let at: *const {ui} = &host.ui;");
        let _ = writeln!(w, "            PLACED.with(|m| m.borrow_mut().insert(hwnd.0 as isize, at));");
        let _ = writeln!(w, "            let mut host = host;");
        let _ = writeln!(w, "            // Its first WM_SIZE came before it had its controls: laid out now.");
        let _ = writeln!(w, "            host.ui.layout.apply(hwnd);");
        let _ = writeln!(w, "            host.events.loaded(&host.ui);");
        for tabs in f.control.iter().filter(|c| c.kind == Kind::Tabs) {
            // A tab chosen in Loaded (select_tab) came before the window had its state: its page shown now.
            // Only a tab control left shown: one hidden in Loaded (show_tabs_..(false)) keeps its pages hidden.
            let _ = writeln!(w, "            let shown = win::visible_flag(host.ui.{}.hwnd());", tabs.id);
            let _ = writeln!(w, "            host.ui.{}(if shown {{ host.ui.{}.selected_index() }} else {{ usize::MAX }});", page_fn(f, tabs), tabs.id);
        }
        let _ = writeln!(w, "            win::set_state(hwnd, host);");
        if f.form.events.contains_key("shown") {
            let _ = writeln!(w, "            let _ = wm::PostMessageW(Some(hwnd), phai_ui::events::WM_SHOWN, WPARAM(0), LPARAM(0));");
        }
        let _ = writeln!(w, "            hwnd");
        let _ = writeln!(w, "        }}");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// The controls of the {name} that is window `h`, for the form it is on: `f` given them.");
        let _ = writeln!(w, "    /// None when `h` is not one.");
        let _ = writeln!(w, "    pub fn with<R>(h: impl Into<HWND>, f: impl FnOnce(&{ui}) -> R) -> Option<R> {{");
        let _ = writeln!(w, "        let h: HWND = h.into();");
        let _ = writeln!(w, "        let at = PLACED.with(|m| m.borrow().get(&(h.0 as isize)).copied())?;");
        let _ = writeln!(w, "        // Its window's state holds it until the window is gone, and it leaves the map then.");
        let _ = writeln!(w, "        Some(f(unsafe {{ &*at }}))");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Tells the form it is on that it changed: the form's `on_change` for it runs - as a");
        let _ = writeln!(w, "    /// UserControl raising its own event.");
        let _ = writeln!(w, "    pub fn notify_parent(&self) {{");
        let _ = writeln!(w, "        unsafe {{");
        let _ = writeln!(w, "            let id = wm::GetDlgCtrlID(self.hwnd) as usize & 0xFFFF;");
        let _ = writeln!(w, "            if let Ok(parent) = wm::GetParent(self.hwnd) {{");
        let _ = writeln!(w, "                wm::SendMessageW(parent, wm::WM_COMMAND, Some(WPARAM(id | (0x0300 << 16))), Some(LPARAM(self.hwnd.0 as isize)));");
        let _ = writeln!(w, "            }}");
        let _ = writeln!(w, "        }}");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "    fn make<E: {events} + 'static>(owner: Option<HWND>, events: E) -> HWND {{");
    let _ = writeln!(w, "        win::init();");
    if let Some(inc) = &opts.theme_include {
        if opts.theme_files.is_empty() {
            let _ = writeln!(w, "        if let Ok(sheet) = theme::Theme::parse(include_str!({})) {{", lit(inc));
        } else {
            // a theme pack the project carries: its files built in beside the theme
            let _ = writeln!(w, "        if let Ok(sheet) = theme::Theme::parse_with(include_str!({}), {}) {{", lit(inc), theme_files_fn(&opts.theme_files));
        }
        let _ = writeln!(w, "            theme::set_from_form(sheet);");
        let _ = writeln!(w, "        }}");
    }
    let states = f.state_css();
    if !states.is_empty() {
        let _ = writeln!(w, "        // The controls' own looks in their states (the designer's Style tab).");
        let _ = writeln!(w, "        let _ = theme::set_state_rules({});", lit(&states));
    }
    if f.form.events.contains_key("double_click") {
        let _ = writeln!(w, "        let class = win::register_with(win::ClassStyle::DoubleClicks, {}, Some(proc_::<E>), None);", lit(&format!("Phai.{name}")));
    } else {
        let _ = writeln!(w, "        let class = win::register({}, Some(proc_::<E>), None);", lit(&format!("Phai.{name}")));
    }
    let _ = writeln!(w, "        let title = wide(t({}));", lit(&f.form.title));
    let menu = if f.menu.is_empty() { "None" } else { "Some(Self::menu())" };
    let fm = &f.form;
    let _ = writeln!(w, "        let (style, ex) = phai_ui::form::frame({}, {}, {}, {}, {});", lit(fm.word("border").unwrap_or("sizable")), fm.flag("maximize_box", true), fm.flag("minimize_box", true), fm.flag("control_box", true), fm.flag("top_most", false));
    let _ = writeln!(w, "        let main = owner.is_none();");
    let _ = writeln!(w, "        let over = owner;");
    if !fm.flag("show_in_taskbar", true) {
        let _ = writeln!(w, "        // ShowInTaskbar = false: owned by a hidden window, which Windows gives no button.");
        let _ = writeln!(w, "        let owner = owner.or_else(|| Some(phai_ui::form::hidden_owner()));");
    }
    let _ = writeln!(w, "        unsafe {{");
    let _ = writeln!(w, "            // Inside an MDI container when show_mdi_child asked; a window of its own otherwise.");
    let _ = writeln!(w, "            let mdi_frame = phai_ui::mdi::take_next();");
    let _ = writeln!(w, "            let hwnd = match mdi_frame {{");
    let _ = writeln!(w, "                Some(frame) => phai_ui::mdi::create_child(frame, &class, &title, style),");
    let _ = writeln!(w, "                None => wm::CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), style, wm::CW_USEDEFAULT, wm::CW_USEDEFAULT, 100, 100, owner, {menu}, Some(win::instance()), None).unwrap_or_default(),");
    let _ = writeln!(w, "            }};");
    let (back, fore) = (fm.word("back_color"), fm.word("fore_color"));
    if back.is_some() || fore.is_some() {
        let opt = |v: Option<&str>| v.map(|s| format!("Some({})", lit(s))).unwrap_or_else(|| "None".into());
        let _ = writeln!(w, "            phai_ui::form::set_colors(hwnd, {}, {});", opt(back), opt(fore));
    }
    if let Some(img) = fm.word("background_image") {
        let _ = writeln!(w, "            phai_ui::form::set_background_image(hwnd, {}, {});", lit(img), lit(fm.word("background_image_layout").unwrap_or("tile")));
    }
    if fm.flag("auto_scroll", false) {
        let _ = writeln!(w, "            phai_ui::form::set_auto_scroll(hwnd, true);");
    }
    if fm.events.contains_key("clipboard_changed") {
        let _ = writeln!(w, "            phai_ui::sys::listen_to_clipboard(hwnd.0 as isize, true);");
    }
    if fm.events.contains_key("another_instance") {
        let _ = writeln!(w, "            phai_ui::sys::listen_for_others(hwnd.0 as isize);");
    }
    if fm.flag("allow_drop", false) || fm.events.contains_key("drag_drop") {
        let _ = writeln!(w, "            phai_ui::props::allow_drop(hwnd, true);");
    }
    let _ = writeln!(w, "            let ui = Self::build(hwnd);");
    for c in f.control.iter().filter(|c| c.bind.is_some()) {
        let _ = writeln!(w, "            if let Err(e) = ui.reload_{}() {{", c.id);
        let _ = writeln!(w, "                win::message(Some(hwnd), &e, t({}), wm::MB_ICONWARNING);", lit(&f.form.title));
        let _ = writeln!(w, "            }}");
    }
    let _ = writeln!(w, "            let mut host = Box::new(Host {{ ui, events, main }});");
    let _ = writeln!(w, "            host.events.loaded(&host.ui);");
    for tabs in f.control.iter().filter(|c| c.kind == Kind::Tabs) {
        // A tab chosen in Loaded (select_tab) came before the window had its state: its page shown now.
        // Only a tab control left shown: one hidden in Loaded (show_tabs_..(false)) keeps its pages hidden.
        let _ = writeln!(w, "            let shown = win::visible_flag(host.ui.{}.hwnd());", tabs.id);
        let _ = writeln!(w, "            host.ui.{}(if shown {{ host.ui.{}.selected_index() }} else {{ usize::MAX }});", page_fn(f, tabs), tabs.id);
    }
    let _ = writeln!(w, "            win::set_state(hwnd, host);");
    let _ = writeln!(w, "            win::theme_frame(hwnd);");
    if let Some(icon) = fm.word("icon") {
        let _ = writeln!(w, "            phai_ui::form::set_icon(hwnd, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {})));", lit(&format!("/{}", icon.trim_start_matches(['/', '\\']).replace('\\', "/"))));
    }
    if let Some(o) = fm.int("opacity") {
        let _ = writeln!(w, "            phai_ui::form::set_opacity(hwnd, {o});");
    }
    let _ = writeln!(w, "            let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;");
    let _ = writeln!(w, "            let ex = wm::GetWindowLongW(hwnd, wm::GWL_EXSTYLE) as u32;");
    let _ = writeln!(w, "            let mut r = RECT {{ left: 0, top: 0, right: win::px(hwnd, {}), bottom: win::px(hwnd, {}) }};", f.form.size[0], f.form.size[1]);
    let _ = writeln!(w, "            let _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, wm::WINDOW_STYLE(style), {}, wm::WINDOW_EX_STYLE(ex), win::dpi(hwnd) as u32);", !f.menu.is_empty());
    let _ = writeln!(w, "            let _ = wm::SetWindowPos(hwnd, None, 0, 0, r.right - r.left, r.bottom - r.top, wm::SWP_NOMOVE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);");
    let _ = writeln!(w, "            if mdi_frame.is_some() {{");
    let _ = writeln!(w, "                // Windows places a child form inside its container.");
    let _ = writeln!(w, "            }} else if let Some(o) = over {{");
    let _ = writeln!(w, "                win::center_on(hwnd, o);");
    if f.form.start.as_deref() != Some("windows") {
        let _ = writeln!(w, "            }} else {{");
        let _ = writeln!(w, "                win::center_on_screen(hwnd);");
    }
    let _ = writeln!(w, "            }}");
    let hidden = f.form.flag("start_hidden", false);
    let _ = writeln!(w, "            if mdi_frame.is_some() {{");
    let _ = writeln!(w, "                win::show(hwnd, true);");
    if hidden {
        // StartHidden: made, its Loaded raised, not shown - no taskbar button, nothing on the
        // screen; show_window brings it up, show_dialog shows it itself.
        let _ = writeln!(w, "            }}");
    } else {
        let _ = writeln!(w, "            }} else {{");
        if f.form.maximized == Some(true) {
            let _ = writeln!(w, "                win::show_maximized(hwnd);");
        } else {
            let _ = writeln!(w, "                win::show_top(hwnd);");
        }
        let _ = writeln!(w, "            }}");
    }
    if f.form.events.contains_key("shown") && !hidden {
        let _ = writeln!(w, "            let _ = wm::PostMessageW(Some(hwnd), phai_ui::events::WM_SHOWN, WPARAM(0), LPARAM(0));");
    }
    if let Some(watch) = &opts.theme_watch {
        let _ = writeln!(w, "            // A debug build follows the theme file as it is saved.");
        let _ = writeln!(w, "            #[cfg(debug_assertions)]");
        let _ = writeln!(w, "            win::watch_theme(hwnd, std::path::Path::new(concat!(env!(\"CARGO_MANIFEST_DIR\"), {})));", lit(&format!("/{watch}")));
    }
    if let Some(form) = &opts.form_file {
        let _ = writeln!(w, "            // F12 in a debug build: the Live Inspector, which saves into the form.");
        let _ = writeln!(w, "            #[cfg(debug_assertions)]");
        let _ = writeln!(w, "            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!(\"CARGO_MANIFEST_DIR\"), {})));", lit(&format!("/{form}")));
    }
    let _ = writeln!(w, "            hwnd");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);

    if !f.menu.is_empty() {
        let _ = writeln!(w, "    fn menu() -> wm::HMENU {{");
        let _ = writeln!(w, "        unsafe {{");
        let _ = writeln!(w, "            let bar = wm::CreateMenu().unwrap_or_default();");
        let mut n = 0;
        for m in &f.menu {
            menu_items(w, &m.items, &m.label, "bar", &mut n);
        }
        let _ = writeln!(w, "            bar");
        let _ = writeln!(w, "        }}");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    if !f.toolbar.is_empty() {
        let _ = writeln!(w, "    fn toolbar_items() -> Vec<(i32, &'static str, u16)> {{");
        let _ = writeln!(w, "        vec![");
        for tool in &f.toolbar {
            if tool.separator {
                let _ = writeln!(w, "            (0, \"\", 0),");
            } else {
                let _ = writeln!(w, "            ({}, t({}), phai_ui::icon::glyph::{}),", const_name(&tool.id), lit(&tool.label), tool.glyph);
            }
        }
        let _ = writeln!(w, "        ]");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }

    // build
    let _ = writeln!(w, "    fn build(hwnd: HWND) -> {ui} {{");
    let _ = writeln!(w, "        let font = win::font(hwnd, {}, false);", f.form.font_size.unwrap_or(0));
    let _ = writeln!(w, "        let dpi = win::dpi(hwnd);");
    // A form with nothing laid out yet (a new one, or only timers) changes nothing in it.
    let _ = writeln!(w, "        #[allow(unused_mut)]");
    let _ = writeln!(w, "        let mut layout = Layout::new(({}, {}));", f.form.size[0], f.form.size[1]);
    if let Some(p) = f.form.int("padding") {
        let _ = writeln!(w, "        layout.padding = {p};");
    }
    if !f.toolbar.is_empty() {
        let _ = writeln!(w, "        let toolbar = win::toolbar(hwnd, ID_TOOLBAR, &Self::toolbar_items());");
        // ToolbarText below: each button's words under its icon, the toolbar taller for them.
        let below = f.form.word("toolbar_text") == Some("below");
        if below {
            let _ = writeln!(w, "        win::toolbar_text_below(toolbar);");
        }
        let height = if below { "win::TOOLBAR_HEIGHT_TEXT" } else { "win::TOOLBAR_HEIGHT" };
        let _ = writeln!(w, "        layout.add(toolbar, Item {{ bounds: Rect::new(0, 0, 0, {height}), dock: Dock::Top, anchor: Anchor::default() }});");
        for t in f.toolbar.iter().filter(|t| !t.separator && t.disabled) {
            let _ = writeln!(w, "        phai_ui::form::set_item_enabled(hwnd, Some(toolbar), {}, false);", const_name(&t.id));
        }
        for t in f.toolbar.iter().filter(|t| t.toggle && !t.separator) {
            let _ = writeln!(w, "        win::toolbar_toggle_style(toolbar, {});", const_name(&t.id));
            if t.checked || f.menu.iter().flat_map(|m| m.all_items()).any(|it| it.id.as_deref() == Some(&t.id) && it.checked) {
                let _ = writeln!(w, "        phai_ui::form::set_item_checked(hwnd, Some(toolbar), {}, true);", const_name(&t.id));
            }
        }
    }
    for c in &f.control {
        let id = format!("CONTROL_{}", c.id.to_ascii_uppercase());
        let text = format!("t({})", lit(&text_of(c)));
        // A control with its own size gets a font of its own; the form's otherwise.
        let font = match c.font_size {
            Some(pt) => {
                let _ = writeln!(w, "        let font_{} = win::font(hwnd, {pt}, false);", c.id);
                format!("font_{}", c.id)
            }
            None => "font".to_string(),
        };
        let make = match c.kind {
            Kind::Label => format!("win::label(hwnd, {text}, {id}, {font})"),
            Kind::Edit => format!("win::edit(hwnd, {}, {id}, {font}, {})", lit(&text_of(c)), c.password.unwrap_or(false)),
            Kind::Button => format!("win::button(hwnd, {text}, {id}, {font}, false)"),
            Kind::Checkbox => format!("win::checkbox(hwnd, {text}, {id}, {font}, {})", c.checked.unwrap_or(false)),
            Kind::Radio => format!("win::radio(hwnd, {text}, {id}, {font}, {}, {})", c.group.unwrap_or(0), c.checked.unwrap_or(false)),
            Kind::Combo => format!("win::combo_with(hwnd, {id}, {font}, &[{}], {})", combo_items(c).iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", "), c.flag("editable", false)),
            Kind::List => format!("win::list(hwnd, {id}, {font}, &[{}])", c.columns.iter().map(|(s, n)| format!("(t({}), {n})", lit(s))).collect::<Vec<_>>().join(", ")),
            Kind::Group => format!("controls::group(hwnd, {text}, {id}, {font})"),
            Kind::Tabs => format!("controls::tabs(hwnd, {id}, {font}, &[{}])", c.tabs.iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", ")),
            Kind::Statusbar => format!("controls::status_bar(hwnd, {id}, {font})"),
            // Language: a code editor (phai-editor) - it answers as an edit box does, so the
            // control is still a TextBox.
            Kind::Textarea if code_language(c).is_some() => format!("{{ let e = phai_editor::view::create(hwnd, {id}, {}, \"\"); phai_editor::view::set_language(e, phai_editor::syntax::Language::named({})); phai_editor::view::set_framed(e, true); e }}", lit(&text_of(c)), lit(code_language(c).unwrap_or("text"))),
            Kind::Textarea => format!("win::textarea_with(hwnd, {}, {id}, {font}, {}, {})", lit(&text_of(c)), c.flag("word_wrap", true), lit(c.word("scroll_bars").unwrap_or("vertical"))),
            Kind::Date => format!("win::date_with(hwnd, {id}, {font}, {}, {})", c.flag("show_check_box", false), c.flag("show_up_down", false)),
            Kind::Number => format!("win::number(hwnd, {id}, {font}, {}, {}, {})", c.min.unwrap_or(0), c.max.unwrap_or(100), c.value.unwrap_or(0)),
            Kind::Progress => format!("win::progress(hwnd, {id}, {}, {}, {})", c.min.unwrap_or(0), c.max.unwrap_or(100), c.value.unwrap_or(0)),
            Kind::Slider => format!("win::slider(hwnd, {id}, {}, {}, {})", c.min.unwrap_or(0), c.max.unwrap_or(100), c.value.unwrap_or(0)),
            Kind::Tree => format!("{{ let h = win::tree(hwnd, {id}, {font}); win::tree_items(h, &[{}]); h }}", c.items.iter().map(|s| lit(s)).collect::<Vec<_>>().join(", ")),
            Kind::Picture => format!("phai_ui::picture::picture(hwnd, {id}, {})", lit(c.image.as_deref().unwrap_or(""))),
            Kind::Browser => format!("phai_ui::browser::browser(hwnd, {id}, {})", lit(c.word("url").unwrap_or(""))),
            Kind::Chart => format!("{{ let h = phai_ui::chart::chart(hwnd, {id}, {font}); phai_ui::chart::set_title(h, {text}); {}; h }}", chart_data("h", c)),
            Kind::Flow | Kind::Table => format!("win::panel(hwnd, {id}, false)"),
            Kind::Rich => format!("phai_ui::grid::richtext(hwnd, {id}, {font}, {})", lit(&text_of(c))),
            Kind::Grid => {
                // A bound grid's headings that are its columns' own names: shown as they are.
                let raw = |i: usize, s: &String| c.bind.as_ref().is_some_and(|b| b.columns.get(i) == Some(s));
                format!("phai_ui::grid::grid(hwnd, {id}, {font}, &[{}])", c.columns.iter().enumerate().map(|(i, (s, n))| if raw(i, s) { format!("({}, {n})", lit(s)) } else { format!("(t({}), {n})", lit(s)) }).collect::<Vec<_>>().join(", "))
            }
            // A context menu is the window's own too: made when a right-click asks for it.
            Kind::ContextMenu => "hwnd".to_string(),
            Kind::Panel => format!("win::panel(hwnd, {id}, false)"),
            Kind::ListBox => format!("phai_ui::extra::list_box(hwnd, {id}, {font}, &[{}], {}, {})", c.items.iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", "), c.word("selection_mode") == Some("multi"), c.flag("sorted", false)),
            Kind::CheckedList => format!("phai_ui::extra::checked_list(hwnd, {id}, {font}, &[{}])", c.items.iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", ")),
            Kind::Link => format!("phai_ui::extra::link_label(hwnd, {text}, {id}, {font})"),
            Kind::Masked => format!("phai_ui::extra::masked(hwnd, {}, {}, {id}, {font})", lit(c.word("mask").unwrap_or("")), lit(&text_of(c))),
            Kind::Calendar => format!("phai_ui::extra::calendar(hwnd, {id}, {font})"),
            Kind::OpenFile | Kind::SaveFile | Kind::FolderDialog => file_dialog(c, Some(&id.to_string())).unwrap_or_default(),
            Kind::Split => {
                let (vertical, d) = c.split_bar();
                format!("phai_ui::split::split(hwnd, {id}, {vertical}, {d})")
            }
            Kind::ColorDialog => "phai_ui::ctl::ColorDialog::new(hwnd)".to_string(),
            Kind::FontDialog => "phai_ui::ctl::FontDialog::new(hwnd)".to_string(),
            Kind::UserControl => {
                let ty = c.word("control_type").unwrap_or("");
                let file = snake(ty);
                format!("crate::{file}_ui::{ty}Ui::create_in(hwnd, {id}, crate::{file}::{ty}::default())")
            }
            Kind::BindingSource => format!("phai_ui::ctl::BindingSource::new(hwnd, {id}, &[{}])", c.data_columns().iter().map(|s| lit(s)).collect::<Vec<_>>().join(", ")),
            Kind::PrintDocument => format!("phai_ui::ctl::PrintDocument::new(hwnd, {id}, {}, {})", words(c, "document_name"), c.flag("landscape", false)),
            Kind::ErrorProvider => "phai_ui::ctl::ErrorProvider::new(hwnd)".to_string(),
            Kind::NotifyIcon => format!("phai_ui::ctl::NotifyIcon::new(hwnd, {id} as u32, {}, {})", if text_of(c).is_empty() { "\"\"".to_string() } else { text.clone() }, c.visible != Some(false)),
            // A timer is the window's own: its field is the window, its ticks come as WM_TIMER.
            Kind::Timer => format!("phai_ui::ctl::Timer::new(hwnd, {id}, {}, {})", c.value.unwrap_or(1000).max(1), c.enabled != Some(false)),
        };
        if c.kind.is_component() {
            let _ = writeln!(w, "        let {} = {make};", c.id);
            continue;
        }
        let _ = writeln!(w, "        let {} = {make};", c.id);
        let _ = writeln!(w, "        win::set_css({}, {}, {});", c.id, lit(c.class.as_deref().unwrap_or("")), lit(&c.id));
        if let Some(own) = c.own_css() {
            let _ = writeln!(w, "        let _ = win::set_own_style({}, {});", c.id, lit(&own));
        }
        if c.kind == Kind::Statusbar {
            if !c.parts.is_empty() {
                let _ = writeln!(w, "        controls::status_parts({}, &[{}]);", c.id, c.parts.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", "));
            }
            if !text_of(c).is_empty() {
                let _ = writeln!(w, "        controls::status_text({}, 0, {text});", c.id);
            }
        }
        for call in prop_calls(c, false, false) {
            let _ = writeln!(w, "        {call}");
        }
        // A grid's columns' own properties.
        if c.kind == Kind::Grid {
            for (i, p) in c.column_props.iter().enumerate().filter(|(i, p)| !p.is_default() && *i < c.columns.len()) {
                let _ = writeln!(w, "        phai_ui::grid::set_column({}, {i}, {});", c.id, p.rust());
            }
        }
        if c.kind == Kind::Tabs && selected_page(c) > 0 {
            let _ = writeln!(w, "        controls::tabs_select({}, {});", c.id, selected_page(c));
        }
        if c.enabled == Some(false) {
            let _ = writeln!(w, "        win::enable({}, false);", c.id);
        }
        // Visible = false is the program's (it stays hidden when its tab page comes); another tab
        // page than the one shown is the page's.
        if c.visible == Some(false) {
            let _ = writeln!(w, "        win::set_held({}, true);", c.id);
        }
        if c.page.is_some_and(|p| Some(p) != tabs_of(f, c).map(selected_page)) {
            let _ = writeln!(w, "        win::show_on_page({}, false);", c.id);
        }
        let [x, y, cw, ch] = c.rect();
        let ch = if c.kind == Kind::Statusbar { format!("unscale(controls::status_height({}), dpi)", c.id) } else { ch.to_string() };
        let _ = writeln!(w, "        layout.add({}, Item {{ bounds: Rect::new({x}, {y}, {cw}, {ch}), dock: {}, anchor: {} }});", c.id, dock_code(c), anchor_code(c));
    }
    for c in &f.control {
        if let Some(b) = &c.bind {
            let list = |v: &[String]| v.iter().map(|x| lit(x)).collect::<Vec<_>>().join(", ");
            let _ = writeln!(w, "        let {}_data = phai_data::Binding::new(crate::data_sources::connection(), {}, {}, &[{}], &[{}]);", c.id, lit(&b.database), lit(&b.table), list(&b.columns), list(&b.keys));
        }
    }
    let preview = f.form.flag("key_preview", false) && ["key_down", "key_up", "key_press"].iter().any(|e| f.form.events.contains_key(*e));
    for (i, c) in f.control.iter().enumerate() {
        let hooked: Vec<&str> = c.events.keys().filter_map(|e| ev::find(c.kind, e)).filter_map(|s| if let Source::Hook(code) = s.source { Some(event_const(code)) } else { None }).collect();
        let keys = preview && props::find(c.kind, "tab_index").is_some();
        // A component has no window to listen to: it raises its events itself.
        if (hooked.is_empty() && !keys) || c.kind.is_component() {
            continue;
        }
        let mask = if hooked.is_empty() { "0".to_string() } else { hooked.iter().map(|k| format!("phai_ui::events::bit(phai_ui::events::{k})")).collect::<Vec<_>>().join(" | ") };
        let _ = writeln!(w, "        phai_ui::events::hook({}, hwnd, {}, {mask}, {keys});", c.id, control_id(i));
    }
    // DataBindings: each control showing a column of its binding source's current row.
    for c in &f.control {
        if let Some((s, col)) = c.word("data_binding").and_then(|d| d.split_once('.')) {
            if let Some(how) = bound_as(c.kind) {
                let _ = writeln!(w, "        {s}.bind({}, phai_ui::binding::Bound::{how}, {});", c.id, lit(col));
            }
        }
    }
    // MasterDetail: a grid following another's chosen row.
    for c in &f.control {
        if let Some((mi, mc, dc)) = f.master_detail(c) {
            let _ = writeln!(w, "        phai_ui::grid::set_master({}, {}, {mc}, {dc});", c.id, f.control[mi].id);
        }
    }
    if f.form.flag("is_mdi_container", false) {
        let _ = writeln!(w, "        // IsMdiContainer: the area child forms open in, what docking leaves.");
        let _ = writeln!(w, "        let mdi_client = phai_ui::mdi::client(hwnd);");
        let _ = writeln!(w, "        layout.add(mdi_client, Item {{ bounds: Rect::new(0, 0, 0, 0), dock: Dock::Fill, anchor: Anchor::default() }});");
    }
    // The controls in each split container's panes, which keep their anchors to their pane.
    for (s, (a, b)) in split_panes(f) {
        let ids = |v: &Vec<usize>| v.iter().map(|i| f.control[*i].id.clone()).collect::<Vec<_>>().join(", ");
        let _ = writeln!(w, "        layout.add_split({}, &[{}], &[{}]);", f.control[s].id, ids(&a), ids(&b));
    }
    let order = tab_order(f);
    if !order.is_empty() {
        let _ = writeln!(w, "        phai_ui::form::tab_order(&[{}]);", order.iter().map(|i| f.control[*i].id.clone()).collect::<Vec<_>>().join(", "));
    }
    let _ = writeln!(w, "        {ui} {{");
    let _ = writeln!(w, "            hwnd,");
    let _ = writeln!(w, "            font,");
    if !f.toolbar.is_empty() {
        let _ = writeln!(w, "            toolbar,");
    }
    for c in &f.control {
        if c.kind == Kind::Timer || (c.kind.is_component() && c.kind != Kind::ContextMenu) {
            let _ = writeln!(w, "            {},", c.id);
        } else {
            let _ = writeln!(w, "            {}: phai_ui::ctl::{}({}),", c.id, ctl_type(c.kind), c.id);
        }
    }
    for c in f.control.iter().filter(|c| c.bind.is_some()) {
        let _ = writeln!(w, "            {}_data,", c.id);
    }
    let _ = writeln!(w, "            layout,");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);

    // bound grids
    for c in f.control.iter().filter(|c| c.bind.is_some()) {
        let id = &c.id;
        let table = &c.bind.as_ref().map(|b| b.table.clone()).unwrap_or_default();
        let _ = writeln!(w, "    /// {id}'s rows read again from {table}.");
        let _ = writeln!(w, "    pub fn reload_{id}(&self) -> Result<(), String> {{");
        let _ = writeln!(w, "        let rows = self.{id}_data.load()?;");
        if c.kind == Kind::BindingSource {
            let _ = writeln!(w, "        self.{id}.set_rows(rows);");
        } else {
            let _ = writeln!(w, "        phai_ui::grid::grid_fill(self.{id}, &rows);");
        }
        let _ = writeln!(w, "        Ok(())");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// What {id} holds written back to {table} - changed cells, new rows, rows taken out -");
        let _ = writeln!(w, "    /// then read again. How many changes were made.");
        let _ = writeln!(w, "    pub fn save_{id}(&self) -> Result<usize, String> {{");
        if c.kind == Kind::BindingSource {
            let _ = writeln!(w, "        let n = self.{id}_data.save(&self.{id}.tagged_rows()).map_err(|e| phai_ui::text::lines(&e))?;");
        } else {
            let _ = writeln!(w, "        let n = self.{id}_data.save(&phai_ui::grid::grid_tagged_rows(self.{id})).map_err(|e| phai_ui::text::lines(&e))?;");
        }
        let _ = writeln!(w, "        self.reload_{id}()?;");
        let _ = writeln!(w, "        Ok(n)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }

    // the form's methods, as a WinForms Form's
    let _ = writeln!(w, "    /// Closes the window, as its close box would - its FormClosing comes first.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ปิดหน้าต่าง เหมือนกดปุ่มปิด - FormClosing ทำงานก่อน");
    let _ = writeln!(w, "    /// Example: `ui.close();`");
    let _ = writeln!(w, "    pub fn close(&self) {{");
    let _ = writeln!(w, "        unsafe {{");
    let _ = writeln!(w, "            let _ = wm::PostMessageW(Some(self.hwnd), wm::WM_CLOSE, WPARAM(0), LPARAM(0));");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    if f.form.flag("is_mdi_container", false) {
        let _ = writeln!(w, "    /// The child forms arranged: `cascade`, `tile_horizontal`, `tile_vertical` or `arrange_icons` - LayoutMdi.");
        let _ = writeln!(w, "    pub fn layout_mdi(&self, how: &str) {{");
        let _ = writeln!(w, "        match how {{");
        let _ = writeln!(w, "            \"tile_horizontal\" => phai_ui::mdi::tile(self.hwnd, false),");
        let _ = writeln!(w, "            \"tile_vertical\" => phai_ui::mdi::tile(self.hwnd, true),");
        let _ = writeln!(w, "            \"arrange_icons\" => phai_ui::mdi::arrange_icons(self.hwnd),");
        let _ = writeln!(w, "            _ => phai_ui::mdi::cascade(self.hwnd),");
        let _ = writeln!(w, "        }}");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// The child form in front - ActiveMdiChild.");
        let _ = writeln!(w, "    pub fn active_mdi_child(&self) -> Option<HWND> {{");
        let _ = writeln!(w, "        phai_ui::mdi::active_child(self.hwnd)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Every child form open in it - MdiChildren.");
        let _ = writeln!(w, "    pub fn mdi_children(&self) -> Vec<HWND> {{");
        let _ = writeln!(w, "        phai_ui::mdi::children(self.hwnd)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    let item_ids: Vec<String> = {
        // one command in two menus is one id
        let mut v: Vec<String> = Vec::new();
        for id in f.menu.iter().flat_map(|m| m.all_items()).filter_map(|it| it.id.clone()).chain(f.toolbar.iter().filter(|t| !t.separator).map(|t| t.id.clone())) {
            if !v.contains(&id) {
                v.push(id);
            }
        }
        v
    };
    if !item_ids.is_empty() {
        let bar = if f.toolbar.is_empty() { "None" } else { "Some(self.toolbar)" };
        let arms = item_ids.iter().map(|id| format!("{:?} => {}", id, const_name(id))).collect::<Vec<_>>().join(", ");
        let _ = writeln!(w, "    fn item_id(item: &str) -> i32 {{");
        let _ = writeln!(w, "        match item {{ {arms}, _ => 0 }}");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Whether menu item (or toolbar button) `item` is ticked - its id in the form.");
        let _ = writeln!(w, "    pub fn item_checked(&self, item: &str) -> bool {{");
        let _ = writeln!(w, "        phai_ui::form::item_checked(self.hwnd, {bar}, Self::item_id(item))");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Ticks menu item (and toolbar button) `item`, or takes the tick away - Checked.");
        let _ = writeln!(w, "    pub fn set_item_checked(&self, item: &str, on: bool) {{");
        let _ = writeln!(w, "        phai_ui::form::set_item_checked(self.hwnd, {bar}, Self::item_id(item), on)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Menu bar item `item`'s words now `text`, its shortcut kept - Text. (A relabel makes the menu");
        let _ = writeln!(w, "    /// again from the form: set it again after one.)");
        let _ = writeln!(w, "    pub fn set_item_text(&self, item: &str, text: &str) {{");
        let _ = writeln!(w, "        phai_ui::form::set_item_text(self.hwnd, Self::item_id(item), text)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Menu item (and toolbar button) `item` usable or greyed - Enabled.");
        let _ = writeln!(w, "    pub fn set_item_enabled(&self, item: &str, on: bool) {{");
        let _ = writeln!(w, "        phai_ui::form::set_item_enabled(self.hwnd, {bar}, Self::item_id(item), on)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    fn toolbar_handle(&self) -> isize {{");
        let _ = writeln!(w, "        {}", if f.toolbar.is_empty() { "0" } else { "self.toolbar.0 as isize" });
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "    /// Hides the window; the program keeps running and `ui.show_window()` brings it back.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ซ่อนหน้าต่าง โปรแกรมยังทำงานอยู่ ui.show_window() เรียกกลับมาได้");
    let _ = writeln!(w, "    /// Example: `ui.hide();`");
    let _ = writeln!(w, "    pub fn hide(&self) {{");
    let _ = writeln!(w, "        win::show(self.hwnd, false);");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    if f.form.flag("start_hidden", false) {
        let _ = writeln!(w, "    /// Shows the window again after `ui.hide()`; the first time (the form starts hidden), as the form says, its Shown raised.");
        let _ = writeln!(w, "    ///");
        let _ = writeln!(w, "    /// ไทย: แสดงหน้าต่างอีกครั้งหลัง ui.hide() - ครั้งแรก (ฟอร์มเริ่มแบบซ่อน) แสดงตามที่ฟอร์มตั้งไว้");
        let _ = writeln!(w, "    /// Example: `ui.show_window();`");
        let _ = writeln!(w, "    pub fn show_window(&self) {{");
        let _ = writeln!(w, "        Self::first_shown(self.hwnd);");
        let _ = writeln!(w, "        win::show(self.hwnd, true);");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Its first showing, as the form says, then its Shown; later ones do nothing here.");
        let _ = writeln!(w, "    fn first_shown(hwnd: HWND) {{");
        let _ = writeln!(w, "        if !phai_ui::form::first_show(hwnd) {{");
        let _ = writeln!(w, "            return;");
        let _ = writeln!(w, "        }}");
        if f.form.maximized == Some(true) {
            let _ = writeln!(w, "        win::show_maximized(hwnd);");
        } else {
            let _ = writeln!(w, "        win::show_top(hwnd);");
        }
        if f.form.events.contains_key("shown") {
            let _ = writeln!(w, "        unsafe {{");
            let _ = writeln!(w, "            let _ = wm::PostMessageW(Some(hwnd), phai_ui::events::WM_SHOWN, WPARAM(0), LPARAM(0));");
            let _ = writeln!(w, "        }}");
        }
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    } else {
        let _ = writeln!(w, "    /// Shows the window again after `ui.hide()`.");
        let _ = writeln!(w, "    ///");
        let _ = writeln!(w, "    /// ไทย: แสดงหน้าต่างอีกครั้งหลัง ui.hide()");
        let _ = writeln!(w, "    /// Example: `ui.show_window();`");
        let _ = writeln!(w, "    pub fn show_window(&self) {{");
        let _ = writeln!(w, "        win::show(self.hwnd, true);");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    // Context menus' items, changed by the program before a menu opens - in its Opening, say.
    let named: Vec<crate::model::MenuItem> = context_items(f).into_iter().filter(|it| it.id.is_some()).collect();
    if !named.is_empty() {
        let from_form = |pick: &dyn Fn(&crate::model::MenuItem) -> bool| {
            let mut names: Vec<String> = named.iter().filter(|it| pick(it)).filter_map(|it| it.id.as_deref().map(lit)).collect();
            names.dedup();
            if names.is_empty() { "false".to_string() } else { format!("matches!(item, {})", names.join(" | ")) }
        };
        let methods = [
            ("visible", "shown, or left out the next time its menu opens - Visible. A separator\n    /// left at an end of the menu, or beside another, goes too.", format!("!{}", from_form(&|it| it.hidden))),
            ("checked", "ticked or not - Checked.", from_form(&|it| it.checked)),
            ("enabled", "usable or greyed - Enabled.", format!("!{}", from_form(&|it| it.disabled))),
        ];
        for (what, doc, default) in methods {
            let _ = writeln!(w, "    /// Context menu item `item` (its name in the form) {doc}");
            let _ = writeln!(w, "    pub fn set_menu_item_{what}(&self, item: &str, on: bool) {{");
            let _ = writeln!(w, "        phai_ui::popup::set_{what}(self.hwnd, item, on)");
            let _ = writeln!(w, "    }}");
            let _ = writeln!(w);
            let _ = writeln!(w, "    /// Whether context menu item `item` is {what}: as the program set it, or as the form has it.");
            let _ = writeln!(w, "    pub fn menu_item_{what}(&self, item: &str) -> bool {{");
            let _ = writeln!(w, "        phai_ui::popup::{what}(self.hwnd, item, {default})");
            let _ = writeln!(w, "    }}");
            let _ = writeln!(w);
        }
    }
    let _ = writeln!(w, "    /// Brings the window to the front, the keyboard on it.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ยกหน้าต่างขึ้นมาข้างหน้า ให้แป้นพิมพ์อยู่ที่มัน");
    let _ = writeln!(w, "    /// Example: `ui.activate();`");
    let _ = writeln!(w, "    pub fn activate(&self) {{");
    let _ = writeln!(w, "        unsafe {{");
    let _ = writeln!(w, "            let _ = wm::SetForegroundWindow(self.hwnd);");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// A message box with the buttons and the icon you choose, its title `caption`; the button");
    let _ = writeln!(w, "    /// pressed comes back - DialogResult::Yes, No, Ok, Cancel... For a plain notice `ui.alert` is");
    let _ = writeln!(w, "    /// shorter, for Yes or No `ui.confirm`.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: กล่องข้อความที่เลือกปุ่มและไอคอนเองได้ หัวเรื่องคือ caption ได้ปุ่มที่ถูกกดกลับมา (DialogResult::Yes, No, Ok, Cancel...) - แค่แจ้งเฉย ๆ ใช้ ui.alert สั้นกว่า ถามใช่/ไม่ใช่ใช้ ui.confirm");
    let _ = writeln!(w, "    /// Example: `if ui.message_box(\"Delete it?\", \"Files\", MessageBoxButtons::YesNo, MessageBoxIcon::Question) == DialogResult::Yes {{ ... }}`");
    let _ = writeln!(w, "    pub fn message_box(&self, text: &str, caption: &str, buttons: phai_ui::form::MessageBoxButtons, icon: phai_ui::form::MessageBoxIcon) -> phai_ui::form::DialogResult {{");
    let _ = writeln!(w, "        phai_ui::form::message_box(self.hwnd, text, caption, buttons, icon)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Shows a message with an OK button and waits until it is pressed; the title is the");
    let _ = writeln!(w, "    /// window's - as JavaScript's alert.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: แสดงข้อความพร้อมปุ่ม OK แล้วรอจนกด หัวเรื่องเป็นชื่อหน้าต่าง - เหมือน alert ของ JavaScript");
    let _ = writeln!(w, "    /// Example: `ui.alert(\"Saved\");`");
    let _ = writeln!(w, "    pub fn alert(&self, text: &str) {{");
    let _ = writeln!(w, "        phai_ui::form::message_box(self.hwnd, text, &self.title(), phai_ui::form::MessageBoxButtons::Ok, phai_ui::form::MessageBoxIcon::Information);");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Asks a question with Yes and No buttons: `true` when Yes is pressed - as JavaScript's");
    let _ = writeln!(w, "    /// confirm.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ถามคำถามที่มีปุ่ม Yes กับ No ได้ true เมื่อกด Yes - เหมือน confirm ของ JavaScript");
    let _ = writeln!(w, "    /// Example: `if ui.confirm(\"Delete it?\") {{ ... }}`");
    let _ = writeln!(w, "    pub fn confirm(&self, text: &str) -> bool {{");
    let _ = writeln!(w, "        phai_ui::form::message_box(self.hwnd, text, &self.title(), phai_ui::form::MessageBoxButtons::YesNo, phai_ui::form::MessageBoxIcon::Question) == phai_ui::form::DialogResult::Yes");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Asks for words in a small window with a box to type in: what was typed, or `None` when");
    let _ = writeln!(w, "    /// Cancel is pressed; `default` is in the box at first - as JavaScript's prompt.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ถามให้พิมพ์ในหน้าต่างเล็ก ได้สิ่งที่พิมพ์ หรือ None เมื่อกด Cancel - default คือคำที่ใส่ไว้ให้ก่อน เหมือน prompt ของ JavaScript");
    let _ = writeln!(w, "    /// Example: `if let Some(name) = ui.prompt(\"Your name?\", \"\") {{ ui.alert(&name); }}`");
    let _ = writeln!(w, "    pub fn prompt(&self, prompt: &str, default: &str) -> Option<String> {{");
    let _ = writeln!(w, "        phai_ui::dialogs::ask_fields(Some(self.hwnd), &self.title(), &[phai_ui::dialogs::Field::Text(prompt, default)]).and_then(|a| a.into_iter().next())");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Lets the user choose a file to open: its path, or `None` when Cancel is pressed. The");
    let _ = writeln!(w, "    /// filter is name|pattern - empty for every file.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ให้ผู้ใช้เลือกไฟล์ที่จะเปิด ได้ที่อยู่ไฟล์ หรือ None เมื่อกด Cancel - filter เขียนแบบ ชื่อ|รูปแบบ ว่างไว้คือทุกไฟล์");
    let _ = writeln!(w, "    /// Example: `if let Some(path) = ui.open_file(\"Text files|*.txt\") {{ ... }}`");
    let _ = writeln!(w, "    pub fn open_file(&self, filter: &str) -> Option<std::path::PathBuf> {{");
    let _ = writeln!(w, "        phai_ui::components::OpenFileDialog::new(self.hwnd, \"\", filter, \"\", \"\", false).show_dialog()");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Lets the user choose where to save a file: its path, or `None` when Cancel is pressed;");
    let _ = writeln!(w, "    /// `name` is the file name offered at first.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ให้ผู้ใช้เลือกว่าจะบันทึกไฟล์ที่ไหน ได้ที่อยู่ไฟล์ หรือ None เมื่อกด Cancel - name คือชื่อไฟล์ที่เสนอให้ก่อน");
    let _ = writeln!(w, "    /// Example: `if let Some(path) = ui.save_file(\"Text files|*.txt\", \"notes.txt\") {{ ... }}`");
    let _ = writeln!(w, "    pub fn save_file(&self, filter: &str, name: &str) -> Option<std::path::PathBuf> {{");
    let _ = writeln!(w, "        phai_ui::components::SaveFileDialog::new(self.hwnd, \"\", filter, \"\", \"\").show_dialog_named(name)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Lets the user choose a folder: its path, or `None` when Cancel is pressed.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ให้ผู้ใช้เลือกโฟลเดอร์ ได้ที่อยู่โฟลเดอร์ หรือ None เมื่อกด Cancel");
    let _ = writeln!(w, "    /// Example: `if let Some(folder) = ui.choose_folder() {{ ... }}`");
    let _ = writeln!(w, "    pub fn choose_folder(&self) -> Option<std::path::PathBuf> {{");
    let _ = writeln!(w, "        phai_ui::components::FolderBrowserDialog::new(self.hwnd, \"\", \"\").show_dialog()");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Moves the window to the middle of the screen.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ย้ายหน้าต่างไปกลางจอ");
    let _ = writeln!(w, "    /// Example: `ui.center_to_screen();`");
    let _ = writeln!(w, "    pub fn center_to_screen(&self) {{");
    let _ = writeln!(w, "        win::center_on_screen(self.hwnd);");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// The words in the window's title bar.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: ข้อความบนแถบชื่อหน้าต่าง");
    let _ = writeln!(w, "    /// Example: `let t = ui.title();`");
    let _ = writeln!(w, "    pub fn title(&self) -> String {{");
    let _ = writeln!(w, "        win::text_of(self.hwnd)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Changes the words in the window's title bar.");
    let _ = writeln!(w, "    ///");
    let _ = writeln!(w, "    /// ไทย: เปลี่ยนข้อความบนแถบชื่อหน้าต่าง");
    let _ = writeln!(w, "    /// Example: `ui.set_title(\"Score book - 2026\");`");
    let _ = writeln!(w, "    pub fn set_title(&self, s: &str) {{");
    let _ = writeln!(w, "        win::set_text(self.hwnd, s);");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].");
    let _ = writeln!(w, "    pub fn invoker(&self) -> phai_ui::invoke::Invoker {{");
    let _ = writeln!(w, "        phai_ui::invoke::Invoker::new(self.hwnd)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// From any thread: `f` runs on the window's thread with the program's {name} and the");
    let _ = writeln!(w, "    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.");
    let _ = writeln!(w, "    pub fn begin_invoke<E: {events} + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &{ui}) + Send + 'static) -> bool {{");
    let _ = writeln!(w, "        inv.post(Box::new(move |e, ui| {{");
    let _ = writeln!(w, "            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<{ui}>()) {{");
    let _ = writeln!(w, "                f(e, ui);");
    let _ = writeln!(w, "            }}");
    let _ = writeln!(w, "        }}))");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.");
    let _ = writeln!(w, "    pub fn invoke<E: {events} + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &{ui}) + Send + 'static) {{");
    let _ = writeln!(w, "        inv.send(Box::new(move |e, ui| {{");
    let _ = writeln!(w, "            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<{ui}>()) {{");
    let _ = writeln!(w, "                f(e, ui);");
    let _ = writeln!(w, "            }}");
    let _ = writeln!(w, "        }}))");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    // relabel
    let _ = writeln!(w, "    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.");
    let _ = writeln!(w, "    pub fn relabel(&self) {{");
    let _ = writeln!(w, "        win::set_text(self.hwnd, t({}));", lit(&f.form.title));
    if !f.menu.is_empty() {
        let _ = writeln!(w, "        unsafe {{");
        let _ = writeln!(w, "            let old = wm::GetMenu(self.hwnd);");
        let _ = writeln!(w, "            let _ = wm::SetMenu(self.hwnd, Some(Self::menu()));");
        let _ = writeln!(w, "            let _ = wm::DestroyMenu(old);");
        let _ = writeln!(w, "        }}");
    }
    if !f.toolbar.is_empty() {
        let _ = writeln!(w, "        win::set_toolbar(self.toolbar, &Self::toolbar_items());");
    }
    for c in &f.control {
        match c.kind {
            Kind::Label | Kind::Button | Kind::Checkbox | Kind::Radio | Kind::Group => {
                let _ = writeln!(w, "        win::set_text(self.{}, t({}));", c.id, lit(&text_of(c)));
            }
            Kind::Link => {
                let _ = writeln!(w, "        self.{}.set_link_text(t({}));", c.id, lit(&text_of(c)));
            }
            Kind::Tabs => {
                let _ = writeln!(w, "        controls::tabs_relabel(self.{}.hwnd(), &[{}]);", c.id, c.tabs.iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", "));
            }
            Kind::Statusbar if !text_of(c).is_empty() => {
                let _ = writeln!(w, "        controls::status_text(self.{}, 0, t({}));", c.id, lit(&text_of(c)));
            }
            _ => {}
        }
        for call in prop_calls(c, true, true) {
            let _ = writeln!(w, "        {call}");
        }
    }
    let _ = writeln!(w, "    }}");

    // flow and table panels
    let panels: Vec<usize> = f.control.iter().enumerate().filter(|(_, c)| c.kind.arranges()).map(|(i, _)| i).collect();
    if !panels.is_empty() {
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Flow and table panels place the controls in them - after the layout placed the panels.");
        let _ = writeln!(w, "    pub fn arrange(&self) {{");
        let _ = writeln!(w, "        let dpi = win::dpi(self.hwnd);");
        let _ = writeln!(w, "        let px = |v: i32| phai_ui::layout::scale(v, dpi);");
        for p in panels {
            let c = &f.control[p];
            let kids = f.arranged_in(p);
            if kids.is_empty() {
                continue;
            }
            let _ = writeln!(w, "        {{");
            let _ = writeln!(w, "            let r = win::rect_in_parent(self.{});", c.id);
            let _ = writeln!(w, "            let area = Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);");
            let sizes: Vec<String> = kids.iter().map(|k| {
                let [_, _, cw, ch] = f.control[*k].rect();
                format!("(px({cw}), px({ch}))")
            }).collect();
            let _ = writeln!(w, "            let sizes = [{}];", sizes.join(", "));
            let names: Vec<String> = kids.iter().map(|k| format!("self.{}.hwnd()", f.control[*k].id)).collect();
            let gap = c.int("gap").unwrap_or(6);
            if c.kind == Kind::Flow {
                let _ = writeln!(w, "            let places = phai_ui::layout::flow_with(area, &sizes, px({gap}), {}, {});", c.word("direction") == Some("top_down"), c.flag("wrap", true));
                let _ = writeln!(w, "            for (k, h) in [{}].into_iter().enumerate() {{", names.join(", "));
                let _ = writeln!(w, "                win::move_to(h, places[k].0, places[k].1, sizes[k].0, sizes[k].1);");
            } else {
                let _ = writeln!(w, "            let cells = phai_ui::layout::table(area, &sizes, {}, px({gap}));", c.cols.unwrap_or(2).max(1));
                let _ = writeln!(w, "            for (k, h) in [{}].into_iter().enumerate() {{", names.join(", "));
                let _ = writeln!(w, "                win::move_to(h, cells[k].x, cells[k].y, cells[k].w, cells[k].h);");
            }
            let _ = writeln!(w, "            }}");
            let _ = writeln!(w, "        }}");
        }
        let _ = writeln!(w, "    }}");
    }

    // tabs pages
    let tabs: Vec<&Control> = f.control.iter().filter(|c| c.kind == Kind::Tabs).collect();
    if !tabs.is_empty() {
        let _ = writeln!(w);
        for t in &tabs {
            let on_it: Vec<&Control> = f.control.iter().filter(|c| tabs_of(f, c).is_some_and(|x| x.id == t.id)).collect();
            let _ = writeln!(w, "    /// Shows the controls of {}'s chosen page and hides its others.", t.id);
            let _ = writeln!(w, "    /// Drawn once when all have changed, so the page does not flicker.");
            let _ = writeln!(w, "    fn {}(&self, page: usize) {{", page_fn(f, t));
            let _ = writeln!(w, "        win::without_flicker(self.hwnd, || {{");
            for c in &on_it {
                let _ = writeln!(w, "            win::show_on_page(self.{}, page == {});", c.id, c.page.unwrap_or(0));
            }
            let _ = writeln!(w, "        }});");
            let _ = writeln!(w, "    }}");
            if tabs.len() > 1 {
                // Two sets of tabs in one place: one shown, the other hidden with all its pages.
                let _ = writeln!(w);
                let _ = writeln!(w, "    /// {} and its chosen page shown - or it and every page of it hidden.", t.id);
                let _ = writeln!(w, "    #[allow(dead_code)]");
                let _ = writeln!(w, "    pub fn show_tabs_{}(&self, on: bool) {{", t.id);
                let _ = writeln!(w, "        win::without_flicker(self.hwnd, || {{");
                let _ = writeln!(w, "            win::show(self.{}, on);", t.id);
                let _ = writeln!(w, "            let page = if on {{ self.{}.selected_index() }} else {{ usize::MAX }};", t.id);
                for c in &on_it {
                    let _ = writeln!(w, "            win::show_on_page(self.{}, page == {});", c.id, c.page.unwrap_or(0));
                }
                let _ = writeln!(w, "        }});");
                let _ = writeln!(w, "    }}");
            }
        }
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);

    // proc
    let _ = writeln!(w, "extern \"system\" fn proc_<E: {events} + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {{");
    let (min, max) = (f.form.size_of("min_size"), f.form.size_of("max_size"));
    if min.is_some() || max.is_some() {
        let pair = |s: Option<[i32; 2]>| s.map(|[a, b]| format!("Some(({a}, {b}))")).unwrap_or_else(|| "None".into());
        let _ = writeln!(w, "    if msg == wm::WM_GETMINMAXINFO {{");
        let _ = writeln!(w, "        phai_ui::form::min_max(hwnd, l, {}, {}, {});", pair(min), pair(max), !f.menu.is_empty());
        let _ = writeln!(w, "        return LRESULT(0);");
        let _ = writeln!(w, "    }}");
    }
    let _ = writeln!(w, "    let Some(host) = (unsafe {{ win::state::<Host<E>>(hwnd) }}) else {{ return win::def(hwnd, msg, w, l) }};");
    let _ = writeln!(w, "    match msg {{");
    let form_ev = |e: &str| f.form.events.get(e).cloned();
    let _ = writeln!(w, "        wm::WM_SIZE => {{");
    let _ = writeln!(w, "            host.ui.layout.apply(hwnd);");
    if let Some(h) = form_ev("resize") {
        let _ = writeln!(w, "            host.events.{h}(&host.ui);");
    }
    if f.control.iter().any(|c| c.kind.arranges() && !f.arranged_in(f.control.iter().position(|x| std::ptr::eq(x, c)).unwrap_or(0)).is_empty()) {
        let _ = writeln!(w, "            host.ui.arrange();");
    }
    let _ = writeln!(w, "            LRESULT(0)");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "        wm::WM_COMMAND => {{");
    let _ = writeln!(w, "            let (id, code) = (win::loword(w.0) as i32, win::hiword(w.0));");
    let _ = writeln!(w, "            let Host {{ ui, events, .. }} = host;");
    let _ = writeln!(w, "            match id {{");
    for (which, idc) in [("accept_button", 1), ("cancel_button", 2)] {
        if let Some(b) = f.form.word(which) {
            let what = if idc == 1 { "Enter" } else { "Escape" };
            let _ = writeln!(w, "                {idc} => phai_ui::form::click(ui.{b}.hwnd()), // {what}: {}", props::find_form(which).map(|s| s.label).unwrap_or_default());
        }
    }
    let in_context = |h: &str| f.control.iter().filter(|c| c.kind == Kind::ContextMenu).any(|c| c.menu_items().iter().any(|(id, _)| id == h));
    let menu_item = |h: &str| f.menu.iter().flat_map(|m| m.all_items()).find(|it| it.id.as_deref() == Some(h)).cloned();
    let toggles = |h: &str| menu_item(h).is_some_and(|it| it.check_on_click) || f.toolbar.iter().any(|t| t.id == h && t.toggle);
    let in_menus = context_items(f);
    for h in handlers.iter().filter(|h| menu_item(h).is_some() || f.toolbar.iter().any(|t| &t.id == *h) || in_context(h)) {
        let mut calls = Vec::new();
        if let Some(it) = in_menus.iter().find(|it| it.id.as_deref() == Some(h.as_str()) && it.items.is_empty() && it.check_on_click) {
            // A context menu's CheckOnClick item: its tick turned over, then its method.
            calls.push(format!("phai_ui::popup::toggle(hwnd, {}, {});", lit(h), it.checked));
        }
        if toggles(h) {
            // CheckOnClick: the tick turns over, in the menu and on the toolbar, then its method.
            let bar = if f.toolbar.is_empty() { "None".to_string() } else { "Some(ui.toolbar)".to_string() };
            calls.push(format!("phai_ui::form::toggle_item(hwnd, {bar}, {}, l.0 != 0 && l.0 == ui.toolbar_handle());", const_name(h)));
        }
        calls.push(format!("events.{h}(ui);"));
        // CheckedChanged: the menu item's, or the toolbar button's, after its Click.
        let changed = menu_item(h).and_then(|it| it.events.get("checked_changed").cloned()).or_else(|| f.toolbar.iter().find(|t| t.id == *h).and_then(|t| t.events.get("checked_changed").cloned()));
        if let Some(c) = changed.filter(|_| toggles(h)) {
            calls.push(format!("events.{c}(ui);"));
        }
        // The toolbar's ItemClicked, from the toolbar only: the button's place.
        if let (Some(ic), Some(k)) = (f.form.events.get("toolbar_item_clicked"), f.toolbar.iter().position(|t| t.id == *h)) {
            calls.push(format!("if l.0 != 0 && l.0 == ui.toolbar_handle() {{ events.{ic}(ui, &phai_ui::events::ItemEventArgs {{ index: {k} }}); }}"));
        }
        if calls.len() == 1 {
            let _ = writeln!(w, "                {} => events.{h}(ui),", const_name(h));
        } else {
            let _ = writeln!(w, "                {} => {{ {} }}", const_name(h), calls.join(" "));
        }
    }
    for c in &f.control {
        let id = format!("CONTROL_{}", c.id.to_ascii_uppercase());
        let call = c.handler().map(|h| format!("events.{h}(ui)"));
        match c.kind {
            Kind::Button if c.bind_action.is_some() => {
                // Save or Reload for a bound grid, then the button's own handler if it has one.
                let (grid, what) = c.bind_action.as_deref().and_then(|a| a.split_once(':')).unwrap_or(("", "reload"));
                let run = if what == "save" { format!("ui.save_{grid}().map(|_| ())") } else { format!("ui.reload_{grid}()") };
                let after = call.map(|c| format!(" {c};")).unwrap_or_default();
                let _ = writeln!(w, "                {id} if code == 0 => {{");
                let _ = writeln!(w, "                    if let Err(e) = {run} {{");
                let _ = writeln!(w, "                        win::message(Some(hwnd), &e, t({}), wm::MB_ICONWARNING);", lit(&f.form.title));
                let _ = writeln!(w, "                    }}{after}");
                let _ = writeln!(w, "                }}");
            }
            Kind::Button if c.word("dialog_result").is_some() => {
                // Clicked: its handler, then the window closes with its answer.
                let r = c.word("dialog_result").unwrap_or("none");
                let answer = format!("phai_ui::form::DialogResult::{}", r[..1].to_uppercase() + &r[1..]);
                let before = call.map(|c| format!("{c}; ")).unwrap_or_default();
                let _ = writeln!(w, "                {id} if code == 0 => {{ {before}phai_ui::form::close_with(hwnd, {answer}); }}");
            }
            Kind::Checkbox | Kind::Radio if c.events.contains_key("checked_changed") => {
                let changed = format!("events.{}(ui);", c.events["checked_changed"]);
                let first = call.map(|c| format!("{c}; ")).unwrap_or_default();
                let _ = writeln!(w, "                {id} if code == 0 => {{ {first}{changed} }}");
            }
            Kind::Button | Kind::Checkbox | Kind::Radio => {
                if let Some(call) = call {
                    let _ = writeln!(w, "                {id} if code == 0 => {call},");
                }
            }
            Kind::Edit | Kind::Textarea | Kind::Number | Kind::Date | Kind::Slider | Kind::Rich | Kind::Grid | Kind::UserControl => {
                if let Some(call) = call {
                    let _ = writeln!(w, "                {id} if code == 0x0300 => {call}, // EN_CHANGE, win::VALUE_CHANGED");
                }
            }
            Kind::Masked => {
                if let Some(call) = call {
                    let _ = writeln!(w, "                {id} if code == 0x0300 => {call}, // EN_CHANGE");
                }
            }
            Kind::ListBox => {
                if let Some(call) = call {
                    let _ = writeln!(w, "                {id} if code == phai_ui::extra::LBN_SELCHANGE => {call},");
                }
            }
            Kind::Browser => {
                if let Some(call) = call {
                    let _ = writeln!(w, "                {id} if code == phai_ui::browser::MESSAGE_RECEIVED => {call}, // the page's postMessage");
                }
            }
            Kind::Combo => {
                if let Some(call) = call {
                    let _ = writeln!(w, "                {id} if code == 1 => {call}, // CBN_SELCHANGE");
                }
                if let Some(h) = c.events.get("text_changed") {
                    let _ = writeln!(w, "                {id} if code == 5 => events.{h}(ui), // CBN_EDITCHANGE");
                }
            }
            Kind::Tabs => {
                let after = call.map(|c| format!(" {c};")).unwrap_or_default();
                let _ = writeln!(w, "                {id} => {{ ui.{}(code as usize);{after} }}", page_fn(f, c));
            }
            _ => {}
        }
    }
    let _ = writeln!(w, "                _ => {{}}");
    let _ = writeln!(w, "            }}");
    let _ = writeln!(w, "            LRESULT(0)");
    let _ = writeln!(w, "        }}");
    // DropDownOpening and DropDownClosed: a menu (or the menu within an item) about to open, or
    // closed - known by its handle, found as the menu bar's own are.
    let mut drops: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    fn item_drops(items: &[crate::MenuItem], parent: &str, out: &mut Vec<(String, Option<String>, Option<String>)>) {
        for (k, it) in items.iter().enumerate() {
            if !it.items.is_empty() {
                let chain = format!("wm::GetSubMenu({parent}, {k})");
                out.push((chain.clone(), it.events.get("drop_down_opening").cloned(), it.events.get("drop_down_closed").cloned()));
                item_drops(&it.items, &chain, out);
            }
        }
    }
    for (i, m) in f.menu.iter().enumerate() {
        let chain = format!("wm::GetSubMenu(bar, {i})");
        drops.push((chain.clone(), m.events.get("drop_down_opening").cloned(), m.events.get("drop_down_closed").cloned()));
        item_drops(&m.items, &chain, &mut drops);
    }
    drops.retain(|(_, o, c)| o.is_some() || c.is_some());
    if !drops.is_empty() {
        let _ = writeln!(w, "        wm::WM_INITMENUPOPUP | 0x0125 /* WM_UNINITMENUPOPUP */ => {{");
        let _ = writeln!(w, "            let Host {{ ui, events, .. }} = host;");
        let _ = writeln!(w, "            let (m, opening) = (w.0 as isize, msg == wm::WM_INITMENUPOPUP);");
        let _ = writeln!(w, "            let bar = unsafe {{ wm::GetMenu(hwnd) }};");
        for (chain, o, c) in &drops {
            let open = o.as_ref().map(|h| format!("events.{h}(ui);")).unwrap_or_default();
            let close = c.as_ref().map(|h| format!("events.{h}(ui);")).unwrap_or_default();
            let _ = writeln!(w, "            if m == unsafe {{ {chain} }}.0 as isize {{ if opening {{ {open} }} else {{ {close} }} }}");
        }
        let _ = writeln!(w, "            let _ = bar;");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    // MenuStart and MenuComplete: the menu bar taken up and let go (not a pop-up menu's loop).
    let (start, complete) = (form_ev("menu_start"), form_ev("menu_complete"));
    if start.is_some() || complete.is_some() {
        let _ = writeln!(w, "        wm::WM_ENTERMENULOOP | wm::WM_EXITMENULOOP if w.0 == 0 => {{");
        let _ = writeln!(w, "            let Host {{ ui, events, .. }} = host;");
        let s = start.map(|h| format!("events.{h}(ui);")).unwrap_or_default();
        let c = complete.map(|h| format!("events.{h}(ui);")).unwrap_or_default();
        let _ = writeln!(w, "            if msg == wm::WM_ENTERMENULOOP {{ {s} }} else {{ {c} }}");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    // A right-click on a control with a context menu: the menu, its choice coming as WM_COMMAND.
    let menu_of = |c: &Control| f.control.iter().find(|m| m.kind == Kind::ContextMenu && Some(&m.id) == c.context_menu.as_ref());
    // A context menu at (x, y), its choices coming as WM_COMMAND.
    // `call` runs the menu's Opening first: `events` and `ui` as they are where it opens.
    // Built as it opens (`phai_ui::popup`): as the program hid, ticked or greyed its items - in
    // its Opening too.
    let popup = |w: &mut String, menu: &Control, pad: &str, opening: &dyn Fn(&str) -> String| {
        if let Some(h) = menu.events.get("opening") {
            let _ = writeln!(w, "{pad}{}", opening(h));
        }
        let _ = writeln!(w, "{pad}phai_ui::popup::show(hwnd, x, y, &{});", popup_items(&menu.context_items()));
    };
    // The icon in the corner: a click, a double-click, its menu on a right-click.
    let trays: Vec<&Control> = f.control.iter().filter(|c| c.kind == Kind::NotifyIcon).collect();
    if !trays.is_empty() {
        let _ = writeln!(w, "        phai_ui::components::WM_TRAY => {{");
        let _ = writeln!(w, "            let Host {{ ui, events, .. }} = host;");
        let _ = writeln!(w, "            let what = (l.0 & 0xFFFF) as u32;");
        for c in &trays {
            let _ = writeln!(w, "            if w.0 == CONTROL_{} as usize {{", c.id.to_ascii_uppercase());
            if let Some(h) = &c.on_click {
                let _ = writeln!(w, "                if what == wm::WM_LBUTTONUP {{ events.{h}(ui); }}");
            }
            if let Some(h) = c.events.get("double_click") {
                let _ = writeln!(w, "                if what == wm::WM_LBUTTONDBLCLK {{ events.{h}(ui); }}");
            }
            if let Some(h) = c.events.get("balloon_click") {
                let _ = writeln!(w, "                if what == phai_ui::components::NIN_BALLOONUSERCLICK {{ events.{h}(ui); }}");
            }
            if let Some(h) = c.events.get("balloon_closed") {
                let _ = writeln!(w, "                if what == phai_ui::components::NIN_BALLOONTIMEOUT {{ events.{h}(ui); }}");
            }
            if let Some(menu) = menu_of(c) {
                let _ = writeln!(w, "                if what == wm::WM_RBUTTONUP {{");
                let _ = writeln!(w, "                    let mut p = windows::Win32::Foundation::POINT::default();");
                let _ = writeln!(w, "                    unsafe {{ let _ = wm::GetCursorPos(&mut p); let _ = wm::SetForegroundWindow(hwnd); }}");
                let _ = writeln!(w, "                    let (x, y) = (p.x, p.y);");
                popup(w, menu, "                    ", &|h| format!("events.{h}(ui);"));
                let _ = writeln!(w, "                }}");
            }
            let _ = writeln!(w, "            }}");
        }
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
        // Explorer started again (after a crash, say): the icons in the corner are gone, put back
        // as they are now. A broadcast: a top-level window hears it, hidden or owned.
        let _ = writeln!(w, "        m if m == phai_ui::components::taskbar_created() => {{");
        let _ = writeln!(w, "            phai_ui::components::add_all_again();");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    let with_menu: Vec<&Control> = f.control.iter().filter(|c| c.context_menu.is_some() && c.kind != Kind::NotifyIcon).collect();
    if !with_menu.is_empty() {
        let _ = writeln!(w, "        wm::WM_CONTEXTMENU => {{");
        let _ = writeln!(w, "            let from = w.0 as isize;");
        let _ = writeln!(w, "            let (x, y) = (win::loword(l.0 as usize) as i16 as i32, win::hiword(l.0 as usize) as i16 as i32);");
        for c in with_menu {
            let Some(menu) = menu_of(c) else { continue };
            let _ = writeln!(w, "            if from == host.ui.{}.hwnd().0 as isize {{", c.id);
            if c.kind == Kind::Tree {
                // A right-click chooses the node under it first, as Explorer and Visual Studio do
                // (not from the keyboard, which gives -1, -1: the chosen node stays).
                let _ = writeln!(w, "                if (x, y) != (-1, -1) && host.ui.{}.select_at(x, y).is_none() {{", c.id);
                let _ = writeln!(w, "                    return LRESULT(0);");
                let _ = writeln!(w, "                }}");
            }
            popup(w, menu, "                ", &|h| format!("host.events.{h}(&host.ui);"));
            let _ = writeln!(w, "                return LRESULT(0);");
            let _ = writeln!(w, "            }}");
        }
        let _ = writeln!(w, "            win::def(hwnd, msg, w, l)");
        let _ = writeln!(w, "        }}");
    }
    let timers: Vec<&Control> = f.control.iter().filter(|c| c.kind == Kind::Timer && c.on_tick.is_some()).collect();
    if !timers.is_empty() {
        let _ = writeln!(w, "        wm::WM_TIMER => {{");
        let _ = writeln!(w, "            let Host {{ ui, events, .. }} = host;");
        let _ = writeln!(w, "            match w.0 as i32 {{");
        for c in timers {
            let _ = writeln!(w, "                CONTROL_{} => events.{}(ui),", c.id.to_ascii_uppercase(), c.on_tick.as_deref().unwrap_or_default());
        }
        let _ = writeln!(w, "                _ => {{}}");
        let _ = writeln!(w, "            }}");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    // WM_NOTIFY: a tree's item chosen, a list's row chosen, a heading clicked, a grid's row changed.
    let notify: Vec<&Control> = f.control.iter().filter(|c| (matches!(c.kind, Kind::Tree | Kind::List) && c.on_select.is_some()) || (matches!(c.kind, Kind::CheckedList | Kind::Link | Kind::Calendar) && c.handler().is_some()) || c.events.contains_key("column_click") || c.events.contains_key("selection_changed") || c.events.contains_key("before_expand")).collect();
    if !notify.is_empty() {
        let _ = writeln!(w, "        wm::WM_NOTIFY => {{");
        let _ = writeln!(w, "            use windows::Win32::UI::Controls as cc;");
        let _ = writeln!(w, "            let hdr = unsafe {{ &*(l.0 as *const cc::NMHDR) }};");
        let _ = writeln!(w, "            let Host {{ ui, events, .. }} = host;");
        for c in notify {
            let idc = format!("CONTROL_{}", c.id.to_ascii_uppercase());
            if c.kind == Kind::Tree {
                if let Some(h) = &c.on_select {
                    let _ = writeln!(w, "            if hdr.idFrom == {idc} as usize && hdr.code == (-451i32) as u32 {{ // TVN_SELCHANGEDW");
                    let _ = writeln!(w, "                events.{h}(ui);");
                    let _ = writeln!(w, "            }}");
                }
                if let Some(h) = c.events.get("before_expand") {
                    // TVN_ITEMEXPANDINGW opening (TVE_EXPAND): the node about to show what is under it.
                    let _ = writeln!(w, "            if hdr.idFrom == {idc} as usize && hdr.code == (-454i32) as u32 {{ // TVN_ITEMEXPANDINGW");
                    let _ = writeln!(w, "                let it = unsafe {{ &*(l.0 as *const cc::NMTREEVIEWW) }};");
                    let _ = writeln!(w, "                if it.action.0 & 0x3 == 0x2 {{");
                    let _ = writeln!(w, "                    events.{h}(ui, &phai_ui::events::NodeEventArgs {{ node: phai_ui::ctl::Node(it.itemNew.hItem.0) }});");
                    let _ = writeln!(w, "                }}");
                    let _ = writeln!(w, "            }}");
                }
                continue;
            }
            match (c.kind, c.handler()) {
                (Kind::CheckedList, Some(h)) => {
                    // A tick put or taken away - WinForms' ItemCheck.
                    let _ = writeln!(w, "            if hdr.idFrom == {idc} as usize && hdr.code == cc::LVN_ITEMCHANGED && unsafe {{ phai_ui::extra::is_check_change(l) }}.is_some() {{");
                    let _ = writeln!(w, "                events.{h}(ui);");
                    let _ = writeln!(w, "            }}");
                }
                (Kind::Link, Some(h)) => {
                    let _ = writeln!(w, "            if hdr.idFrom == {idc} as usize && (hdr.code == cc::NM_CLICK || hdr.code == cc::NM_RETURN) {{");
                    let _ = writeln!(w, "                events.{h}(ui);");
                    let _ = writeln!(w, "            }}");
                }
                (Kind::Calendar, Some(h)) => {
                    let _ = writeln!(w, "            if hdr.idFrom == {idc} as usize && hdr.code == cc::MCN_SELCHANGE {{");
                    let _ = writeln!(w, "                events.{h}(ui);");
                    let _ = writeln!(w, "            }}");
                }
                _ => {}
            }
            let row_chosen = |h: &str| {
                format!("            if hdr.idFrom == {idc} as usize && hdr.code == cc::LVN_ITEMCHANGED {{\n                let it = unsafe {{ &*(l.0 as *const cc::NMLISTVIEW) }};\n                if it.uNewState & cc::LVIS_SELECTED.0 != 0 && it.uOldState & cc::LVIS_SELECTED.0 == 0 {{\n                    events.{h}(ui);\n                }}\n            }}")
            };
            if c.kind == Kind::List {
                if let Some(h) = &c.on_select {
                    let _ = writeln!(w, "{}", row_chosen(h));
                }
            }
            if let Some(h) = c.events.get("selection_changed") {
                let _ = writeln!(w, "{}", row_chosen(h));
            }
            if let Some(h) = c.events.get("column_click") {
                let _ = writeln!(w, "            if hdr.idFrom == {idc} as usize && hdr.code == cc::LVN_COLUMNCLICK {{");
                let _ = writeln!(w, "                let it = unsafe {{ &*(l.0 as *const cc::NMLISTVIEW) }};");
                let _ = writeln!(w, "                events.{h}(ui, &phai_ui::events::ItemEventArgs {{ index: it.iSubItem as usize }});");
                let _ = writeln!(w, "            }}");
            }
        }
        let _ = writeln!(w, "            win::def(hwnd, msg, w, l)");
        let _ = writeln!(w, "        }}");
    }
    // The controls' own events, and the form's keys first when it previews them.
    let mut arms: Vec<String> = Vec::new();
    for c in &f.control {
        for (e, h) in &c.events {
            if let Some(s) = ev::find(c.kind, e) {
                if let Source::Hook(code) = s.source {
                    arms.push(format!("                (CONTROL_{}, phai_ui::events::{}) => {},", c.id.to_ascii_uppercase(), event_const(code), event_call(h, s.args)));
                }
            }
        }
    }
    for k in ["key_down", "key_up", "key_press"] {
        if let (Some(h), Some(s)) = (form_ev(k), ev::find_form(k)) {
            arms.push(format!("                (0, phai_ui::events::{}) => {},", k.to_ascii_uppercase(), event_call(&h, s.args)));
        }
    }
    if !arms.is_empty() {
        let _ = writeln!(w, "        phai_ui::events::WM_EVENT => {{");
        let _ = writeln!(w, "            let Host {{ ui, events, .. }} = host;");
        let _ = writeln!(w, "            match phai_ui::events::decode(w) {{");
        for a in arms {
            let _ = writeln!(w, "{a}");
        }
        let _ = writeln!(w, "                _ => {{}}");
        let _ = writeln!(w, "            }}");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    // The form's own.
    if let Some(h) = form_ev("shown") {
        let _ = writeln!(w, "        phai_ui::events::WM_SHOWN => {{");
        let _ = writeln!(w, "            host.events.{h}(&host.ui);");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    if let Some(h) = form_ev("closing") {
        let _ = writeln!(w, "        wm::WM_CLOSE => {{");
        let _ = writeln!(w, "            let e = phai_ui::events::ClosingEventArgs::default();");
        let _ = writeln!(w, "            host.events.{h}(&host.ui, &e);");
        let _ = writeln!(w, "            if e.cancelled() {{");
        let _ = writeln!(w, "                return LRESULT(0);");
        let _ = writeln!(w, "            }}");
        let _ = writeln!(w, "            win::def(hwnd, msg, w, l)");
        let _ = writeln!(w, "        }}");
    }
    let (act, deact) = (form_ev("activated"), form_ev("deactivate"));
    if act.is_some() || deact.is_some() {
        let _ = writeln!(w, "        wm::WM_ACTIVATE => {{");
        if let Some(h) = act {
            let _ = writeln!(w, "            if win::loword(w.0) != 0 {{");
            let _ = writeln!(w, "                host.events.{h}(&host.ui);");
            let _ = writeln!(w, "            }}");
        }
        if let Some(h) = deact {
            let _ = writeln!(w, "            if win::loword(w.0) == 0 {{");
            let _ = writeln!(w, "                host.events.{h}(&host.ui);");
            let _ = writeln!(w, "            }}");
        }
        let _ = writeln!(w, "            win::def(hwnd, msg, w, l)");
        let _ = writeln!(w, "        }}");
    }
    // The form's own mouse: messages on the window itself, not on a control.
    let down = form_ev("mouse_down");
    let up = form_ev("mouse_up");
    let click = form_ev("click");
    if down.is_some() {
        let _ = writeln!(w, "        wm::WM_LBUTTONDOWN | wm::WM_RBUTTONDOWN | wm::WM_MBUTTONDOWN => {{");
        let _ = writeln!(w, "            host.events.{}(&host.ui, &phai_ui::events::mouse_of(msg, l));", down.as_deref().unwrap_or_default());
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    if up.is_some() || click.is_some() {
        let _ = writeln!(w, "        wm::WM_LBUTTONUP | wm::WM_RBUTTONUP | wm::WM_MBUTTONUP => {{");
        if let Some(h) = &up {
            let _ = writeln!(w, "            host.events.{h}(&host.ui, &phai_ui::events::mouse_of(msg, l));");
        }
        if let Some(h) = &click {
            let _ = writeln!(w, "            if msg == wm::WM_LBUTTONUP {{");
            let _ = writeln!(w, "                host.events.{h}(&host.ui);");
            let _ = writeln!(w, "            }}");
        }
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    if let Some(h) = form_ev("double_click") {
        let _ = writeln!(w, "        wm::WM_LBUTTONDBLCLK => {{");
        let _ = writeln!(w, "            host.events.{h}(&host.ui);");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    if let Some(h) = form_ev("mouse_move") {
        let _ = writeln!(w, "        wm::WM_MOUSEMOVE => {{");
        let _ = writeln!(w, "            host.events.{h}(&host.ui, &phai_ui::events::mouse_of(msg, l));");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    if f.form.flag("auto_scroll", false) {
        let _ = writeln!(w, "        wm::WM_VSCROLL | wm::WM_HSCROLL | wm::WM_MOUSEWHEEL if phai_ui::form::scroll(hwnd, msg, w) => {{");
        let _ = writeln!(w, "            // AutoScroll: the controls where the bars now say.");
        let _ = writeln!(w, "            host.ui.layout.apply(hwnd);");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    if let Some(h) = form_ev("clipboard_changed") {
        let _ = writeln!(w, "        phai_ui::sys::WM_CLIPBOARDUPDATE => {{");
        let _ = writeln!(w, "            host.events.{h}(&host.ui);");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    if let Some(h) = form_ev("another_instance") {
        let _ = writeln!(w, "        phai_ui::sys::WM_ANOTHER => {{");
        let _ = writeln!(w, "            // the program started again: each later copy's arguments, oldest first");
        let _ = writeln!(w, "            for args in phai_ui::sys::others() {{");
        let _ = writeln!(w, "                host.events.{h}(&host.ui, &phai_ui::events::AnotherInstanceEventArgs {{ args }});");
        let _ = writeln!(w, "            }}");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    if let Some(h) = form_ev("app_command") {
        let _ = writeln!(w, "        0x0319 => {{");
        let _ = writeln!(w, "            // WM_APPCOMMAND: side buttons, browser and media keys, from any control in the window.");
        let _ = writeln!(w, "            match phai_ui::events::app_command_of(l) {{");
        let _ = writeln!(w, "                Some(e) => {{");
        let _ = writeln!(w, "                    host.events.{h}(&host.ui, &e);");
        let _ = writeln!(w, "                    if e.handled() {{ LRESULT(1) }} else {{ win::def(hwnd, msg, w, l) }}");
        let _ = writeln!(w, "                }}");
        let _ = writeln!(w, "                None => win::def(hwnd, msg, w, l),");
        let _ = writeln!(w, "            }}");
        let _ = writeln!(w, "        }}");
    }
    if let Some(h) = form_ev("drag_drop") {
        let _ = writeln!(w, "        0x0233 => {{");
        let _ = writeln!(w, "            // WM_DROPFILES: files dropped on the window itself.");
        let _ = writeln!(w, "            host.events.{h}(&host.ui, &phai_ui::events::files_of(w));");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    // The form's own keys, when it has the focus itself.
    // Alt with a key comes as WM_SYSKEYDOWN: the method hears it too, and Windows then does what
    // it does (Alt+F4, the menu) unless the method marked it handled.
    for (k, m, sys) in [("key_down", "wm::WM_KEYDOWN", "wm::WM_SYSKEYDOWN"), ("key_up", "wm::WM_KEYUP", "wm::WM_SYSKEYUP")] {
        if let Some(h) = form_ev(k) {
            let _ = writeln!(w, "        {m} | {sys} => {{");
            let _ = writeln!(w, "            let e = phai_ui::events::key_of(w);");
            let _ = writeln!(w, "            host.events.{h}(&host.ui, &e);");
            let _ = writeln!(w, "            if msg == {sys} && !e.handled() {{ win::def(hwnd, msg, w, l) }} else {{ LRESULT(0) }}");
            let _ = writeln!(w, "        }}");
        }
    }
    if let Some(h) = form_ev("key_press") {
        let _ = writeln!(w, "        wm::WM_CHAR => {{");
        let _ = writeln!(w, "            // An emoji comes in two halves: heard once, whole, with the second.");
        let _ = writeln!(w, "            if let Some(e) = phai_ui::events::key_press(w) {{");
        let _ = writeln!(w, "                host.events.{h}(&host.ui, &e);");
        let _ = writeln!(w, "            }}");
        let _ = writeln!(w, "            LRESULT(0)");
        let _ = writeln!(w, "        }}");
    }
    let _ = writeln!(w, "        phai_ui::invoke::WM_INVOKE => {{");
    let _ = writeln!(w, "            // Work handed over from another thread (begin_invoke, invoke).");
    let _ = writeln!(w, "            LRESULT(unsafe {{ phai_ui::invoke::run(l, &mut host.events, &host.ui) }})");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "        0x02E0 => {{");
    let _ = writeln!(w, "            // WM_DPICHANGED: the window, its font and its icons at the new scale.");
    let _ = writeln!(w, "            let r = unsafe {{ &*(l.0 as *const RECT) }};");
    let _ = writeln!(w, "            unsafe {{");
    let _ = writeln!(w, "                let _ = wm::SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);");
    let _ = writeln!(w, "                let _ = Gdi::DeleteObject(host.ui.font.into());");
    let _ = writeln!(w, "            }}");
    let _ = writeln!(w, "            host.ui.font = win::font(hwnd, 0, false);");
    let _ = writeln!(w, "            win::set_font_all(hwnd, host.ui.font);");
    let _ = writeln!(w, "            win::retheme(hwnd);");
    let _ = writeln!(w, "            host.ui.layout.apply(hwnd);");
    let _ = writeln!(w, "            LRESULT(0)");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "        wm::WM_DESTROY => {{");
    for c in f.control.iter().filter(|c| c.kind == Kind::NotifyIcon) {
        let _ = writeln!(w, "            host.ui.{}.remove();", c.id);
    }
    if f.control.iter().any(|c| c.kind == Kind::ContextMenu) {
        let _ = writeln!(w, "            phai_ui::popup::forget(hwnd);");
    }
    if f.form.flag("start_hidden", false) {
        let _ = writeln!(w, "            phai_ui::form::forget_shown(hwnd);");
    }
    if f.form.events.contains_key("clipboard_changed") {
        let _ = writeln!(w, "            phai_ui::sys::listen_to_clipboard(hwnd.0 as isize, false);");
    }
    if let Some(h) = form_ev("closed") {
        let _ = writeln!(w, "            host.events.{h}(&host.ui);");
    }
    let _ = writeln!(w, "            // The program ends with its main window; a window shown over another only closes.");
    let _ = writeln!(w, "            if host.main {{");
    let _ = writeln!(w, "                unsafe {{ wm::PostQuitMessage(0) }};");
    let _ = writeln!(w, "            }}");
    let _ = writeln!(w, "            LRESULT(0)");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "        wm::WM_NCDESTROY => {{");
    if f.form.flag("user_control", false) {
        let _ = writeln!(w, "            PLACED.with(|m| m.borrow_mut().remove(&(hwnd.0 as isize)));");
    }
    let _ = writeln!(w, "            if let Some(host) = unsafe {{ win::take_state::<Host<E>>(hwnd) }} {{");
    let _ = writeln!(w, "                unsafe {{");
    let _ = writeln!(w, "                    let _ = Gdi::DeleteObject(host.ui.font.into());");
    let _ = writeln!(w, "                }}");
    let _ = writeln!(w, "                // Given back to show_dialog_for, when it asked.");
    let _ = writeln!(w, "                phai_ui::form::keep(hwnd, Box::new(host.events));");
    let _ = writeln!(w, "            }}");
    let _ = writeln!(w, "            win::def(hwnd, msg, w, l)");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "        _ => win::def(hwnd, msg, w, l),");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w, "}}");
    o
}

/// The first `<name>.rs`: the programmer's from then on. Phai Studio writes it once.
/// What the programmer's file says once at its top: an event's method is given the window (`ui`)
/// and what happened (`e`), and need not use them - the names stay plain, with no warning.
pub const ALLOW_UNUSED: &str = "#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings";

/// The line that brings what a form's code uses most - `message_box`, `tf`, `KeyEventArgs`...
pub const PRELUDE: &str = "use phai_ui::prelude::*;";

/// An event argument's type as the code file writes it: by its short name, which the prelude
/// brings (`phai_ui::events::KeyEventArgs` -> `KeyEventArgs`).
pub fn short_type(param: &str) -> &str {
    match param.rsplit_once("::") {
        Some(("phai_ui::events" | "phai_ui::paint" | "phai_ui::print", name)) => name,
        _ => param,
    }
}

/// The file with [`PRELUDE`] before its first `use`, when it has not got it.
pub fn with_prelude(src: &str) -> String {
    if src.contains("phai_ui::prelude::*") {
        return src.to_string();
    }
    let nl = if src.contains("\r\n") { "\r\n" } else { "\n" };
    let mut at = None;
    let mut pos = 0;
    for line in src.split_inclusive('\n') {
        if line.starts_with("use ") {
            at = Some(pos);
            break;
        }
        pos += line.len();
    }
    match at {
        Some(i) => format!("{}{PRELUDE}{nl}{}", &src[..i], &src[i..]),
        // No `use` yet: after the doc lines and inner attributes.
        None => {
            let mut i = 0;
            for line in src.split_inclusive('\n') {
                let l = line.trim_start();
                if l.starts_with("//!") || l.starts_with("#![") {
                    i += line.len();
                } else {
                    break;
                }
            }
            format!("{}{PRELUDE}{nl}{}", &src[..i], &src[i..])
        }
    }
}

/// The file with [`ALLOW_UNUSED`] after its `//!` lines, when it has not got it.
pub fn with_allow_unused(src: &str) -> String {
    if src.contains(ALLOW_UNUSED.split(']').next().unwrap_or(ALLOW_UNUSED)) {
        return src.to_string();
    }
    // The line of 0.2.10's days, which said only the first: said whole now.
    if let Some(i) = src.find("#![allow(unused_variables)]") {
        let end = src[i..].find('\n').map(|n| i + n).unwrap_or(src.len());
        let end = if src[..end].ends_with('\r') { end - 1 } else { end };
        return format!("{}{ALLOW_UNUSED}{}", &src[..i], &src[end..]);
    }
    // After the leading doc lines - inner attributes go before any item.
    let mut at = 0;
    for line in src.split_inclusive('\n') {
        if line.trim_start().starts_with("//!") {
            at += line.len();
        } else {
            break;
        }
    }
    let nl = if src.contains("\r\n") { "\r\n" } else { "\n" };
    format!("{}{ALLOW_UNUSED}{nl}{}", &src[..at], &src[at..])
}

pub fn user_stub(f: &FormFile) -> String {
    if crate::phs::is_phs(f) {
        return crate::phs::user_stub(f);
    }
    if crate::surface::is_phai(f) {
        return crate::surface::user_stub(f);
    }
    let name = &f.form.name;
    let file = snake(name);
    let mut o = String::new();
    let w = &mut o;
    let _ = writeln!(w, "//! {name}: what its controls do. Phai Studio made this file once; it is yours.");
    let _ = writeln!(w, "//! The window itself is in {file}_ui.rs, which Phai Studio writes from {file}.phf.");
    let _ = writeln!(w);
    let _ = writeln!(w, "{ALLOW_UNUSED}");
    let _ = writeln!(w);
    let _ = writeln!(w, "use crate::{file}_ui::{{{name}Events, {name}Ui}};");
    let _ = writeln!(w, "{PRELUDE}");
    let _ = writeln!(w);
    let _ = writeln!(w, "#[derive(Default)]");
    let _ = writeln!(w, "pub struct {name} {{}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "impl {name}Events for {name} {{");
    if f.handlers().is_empty() && f.event_methods().is_empty() {
        // A form with no events yet: the one every window has, so there is a place to start.
        let _ = writeln!(w, "    /// The window is made and about to show.");
        let _ = writeln!(w, "    fn loaded(&mut self, ui: &{name}Ui) {{}}");
    }
    for (i, h) in f.handlers().iter().enumerate() {
        if i > 0 {
            let _ = writeln!(w);
        }
        let _ = writeln!(w, "    fn {h}(&mut self, ui: &{name}Ui) {{}}");
    }
    let plain = f.handlers();
    for (h, a) in f.event_methods().into_iter().filter(|(h, _)| !plain.contains(h)) {
        let _ = writeln!(w);
        let _ = writeln!(w, "    fn {h}(&mut self, ui: &{name}Ui{}) {{}}", a.param().map(|p| format!(", e: &{}", short_type(p))).unwrap_or_default());
    }
    let _ = writeln!(w, "}}");
    o
}

/// A handler's empty method to add to the programmer's file, if it has none by that name yet -
/// found by its text only; the designer never parses the programmer's code. `None` when it is
/// there, or when the file has no `impl ...Events for` to put it in.
pub fn add_handler(user_src: &str, form_name: &str, handler: &str) -> Option<String> {
    add_handler_with(user_src, form_name, handler, None)
}

/// [`add_handler`] for an event whose method is given `param` (`phai_ui::events::KeyEventArgs`).
/// What an event's arguments hold, as a line of comment in a new method - the parameter's type
/// alone does not say.
pub fn args_hint(param: &str) -> Option<&'static str> {
    Some(match param.rsplit("::").next()? {
        "KeyEventArgs" => "// e.key: the key's code (0x0D Enter, 0x1B Esc, 0x41 A...); e.ctrl, e.shift, e.alt; e.set_handled() - the control does not get it",
        "KeyPressEventArgs" => "// e.ch: the letter typed; e.set_handled() - it is not typed in",
        "MouseEventArgs" => "// e.x, e.y: where, in the control; e.button: MouseButton::Left, Right, Middle; e.ctrl, e.shift; e.delta: the wheel, 120 a notch",
        "ClosingEventArgs" => "// e.cancel() - the window stays open",
        "ItemEventArgs" => "// e.index: the item, from 0",
        "PointEventArgs" => "// e.series, e.index: the series and the category clicked, from 0 - ui.<chart>.value(e.index, e.series), label(e.index), series_name(e.series)",
        "NodeEventArgs" => "// e.node: the node about to open - fill it with ui.tree.nodes_add_under(e.node, words)",
        "FileDropEventArgs" => "// e.files: the files dropped; e.text: words dragged from another control",
        "FileOkEventArgs" => "// e.file(): the file chosen; e.cancel() - the dialog stays open",
        "PaintEventArgs" => "// e.clear(\"white\"); e.fill_rect(x, y, w, h, \"#12855f\"); e.draw_line(x1, y1, x2, y2, \"gray\"); e.draw_text(\"Hello\", x, y, \"black\"); e.width, e.height",
        "AppCommandEventArgs" => "// e.command: AppCommand::Back, Forward, Refresh, PlayPause, NextTrack...; e.set_handled() - the program did it",
        "AnotherInstanceEventArgs" => "// e.args: what the second copy was started with (a file to open); this window is in front already",
        "PrintPageEventArgs" => "// e.margin_bounds: where to print; e.set_font(\"Leelawadee UI\", 12, false, false); e.draw_text(\"...\", x, y); e.page; e.set_has_more_pages(true) - another page follows",
        _ => return None,
    })
}

pub fn add_handler_with(user_src: &str, form_name: &str, handler: &str, param: Option<&str>) -> Option<String> {
    let extra = param.map(|p| format!(", e: &{}", short_type(p))).unwrap_or_default();
    // What its arguments hold, on the first line; the caret's line under it.
    let hint = param.and_then(args_hint).map(|h| format!("{h}\n        ")).unwrap_or_default();
    if user_src.contains(&format!("fn {handler}(")) {
        return None;
    }
    let marker = format!("impl {form_name}Events for ");
    let start = user_src.find(&marker)?;
    // The impl's closing brace: the first `}` at the start of a line after it.
    let at = start + user_src[start..].find("\n}")?;
    // An empty line inside, indented, for the caret to land on and the code to start from.
    let more = format!("{}\n\n    fn {handler}(&mut self, ui: &{form_name}Ui{extra}) {{\n        {hint}\n    }}{}", &user_src[..at], &user_src[at..]);
    Some(with_allow_unused(&with_prelude(&more)))
}


/// The code that gives chart `h` its table: its headings (the categories' name, then each
/// series') translated one name at a time, the rows as they are (a client project's request 1).
pub(crate) fn chart_data(h: &str, c: &Control) -> String {
    let text = c.items.join("\n");
    let heads = phai_ui::chart::Data::parse(&text).headers;
    if heads.is_empty() {
        return format!("phai_ui::chart::set_data_text({h}, {})", lit(&text));
    }
    let heads: Vec<String> = heads.iter().map(|s| if s.is_empty() { "\"\"".to_string() } else { format!("t({})", lit(s)) }).collect();
    format!("phai_ui::chart::set_data_heads({h}, &[{}], {})", heads.join(", "), lit(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORM: &str = include_str!("../../../apps/sample/src/main_window.phf");
    const GENERATED: &str = include_str!("../../../apps/sample/src/main_window_ui.rs");

    pub fn sample_options() -> Options {
        Options { theme_include: Some("../theme.css".into()), theme_watch: Some("theme.css".into()), form_file: Some("src/main_window.phf".into()), ..Default::default() }
    }

    /// A theme that imports a pack the project carries: the program reads the pack's files from
    /// its own code, as it reads the theme; with none, the code is as it always was.
    #[test]
    fn a_theme_packs_files_are_built_in() {
        let f = FormFile::parse(FORM).unwrap();
        let plain = generate(&f, &sample_options());
        assert!(plain.contains("theme::Theme::parse(include_str!(\"../theme.css\"))"));
        let files = vec![("themes/ocean/theme.css".to_string(), "../themes/ocean/theme.css".to_string()), ("themes/ocean/more.css".to_string(), "../themes/ocean/more.css".to_string())];
        let code = generate(&f, &Options { theme_files: files, ..sample_options() });
        assert!(code.contains("theme::Theme::parse_with(include_str!(\"../theme.css\"), &|n: &str| match n { \"themes/ocean/theme.css\" => Ok(include_str!(\"../themes/ocean/theme.css\").to_string()), \"themes/ocean/more.css\" => Ok(include_str!(\"../themes/ocean/more.css\").to_string()), _ => Err("), "{code}");
        // the closure the program gets reads as the theme reader asks
        let css = "@import \"themes/ocean/theme.css\";";
        let read = |n: &str| match n {
            "themes/ocean/theme.css" => Ok("@import \"phai:ocean\";\n@import \"more.css\";".to_string()),
            "themes/ocean/more.css" => Ok("button { border-radius: 9px; }".to_string()),
            _ => Err(format!("@import {n:?}: not built into the program")),
        };
        let th = phai_ui::theme::Theme::parse_with(css, &read).unwrap();
        assert_eq!(th.var_color("--brand").unwrap().hex(), "#1c6fd1");
    }

    /// The sample program builds from `main_window_ui.rs`, so the generator's output compiles; and
    /// that file must be exactly what the generator writes now. When the generator changes on
    /// purpose, write the file again: `cargo test -p phai-form -- --ignored regenerate`.
    #[test]
    fn the_sample_programs_generated_file_is_what_the_generator_writes() {
        let f = FormFile::parse(FORM).unwrap();
        let fresh = generate(&f, &sample_options());
        assert!(GENERATED.replace("\r\n", "\n") == fresh, "apps/sample/src/main_window_ui.rs is stale - run the ignored `regenerate` test");
        // The tray program beside it (`phai-sample --tray`) the same way.
        let tray = FormFile::parse(TRAY_FORM).unwrap();
        assert!(tray.check().is_empty(), "{:?}", tray.check());
        assert!(TRAY_GENERATED.replace("\r\n", "\n") == generate(&tray, &tray_options()), "apps/sample/src/tray_window_ui.rs is stale - run the ignored `regenerate` test");
    }

    const TRAY_FORM: &str = include_str!("../../../apps/sample/src/tray_window.phf");
    const TRAY_GENERATED: &str = include_str!("../../../apps/sample/src/tray_window_ui.rs");

    fn tray_options() -> Options {
        Options { form_file: Some("src/tray_window.phf".into()), ..sample_options() }
    }

    #[test]
    #[ignore]
    fn regenerate() {
        let f = FormFile::parse(FORM).unwrap();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/sample/src/main_window_ui.rs");
        std::fs::write(path, generate(&f, &sample_options())).unwrap();
        let tray = FormFile::parse(TRAY_FORM).unwrap();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/sample/src/tray_window_ui.rs");
        std::fs::write(path, generate(&tray, &tray_options())).unwrap();
    }

    /// A tab chosen in Loaded shows its page (and a tab's page changes without flicker): the tab's
    /// WM_COMMAND came before the window had its state, so the page is shown after Loaded.
    /// Found by Phai Database Studio's Table Designer.
    #[test]
    fn a_tab_chosen_in_loaded_shows_its_page() {
        let f = FormFile::parse("format = 1
[form]
name = \"Pages\"
title = \"Pages\"
size = [300, 200]

[[control]]
kind = \"tabs\"
id = \"pages\"
bounds = [0, 0, 300, 30]
tabs = [\"A\", \"B\"]

[[control]]
kind = \"label\"
id = \"b\"
text = \"B\"
bounds = [0, 40, 100, 23]
page = 1
").unwrap();
        let code = generate(&f, &Options::default());
        let make = &code[code.find("    fn make<E").unwrap()..code.find("    fn build(").unwrap()];
        let loaded = make.find("host.events.loaded(&host.ui);").unwrap();
        let shown = make.find("host.ui.show_page(if shown { host.ui.pages.selected_index() } else { usize::MAX });").expect(make);
        assert!(shown > loaded && shown < make.find("win::set_state(hwnd, host);").unwrap(), "{make}");
        assert!(code.contains("        win::without_flicker(self.hwnd, || {
            win::show_on_page(self.b, page == 1);
        });"), "{code}");
    }

    /// Two tab controls, each with its own pages (`page_of`): a control on the second's page 0
    /// is not hidden by the first's page 1, each has its own show_page, and either can be hidden
    /// with all its pages. Found by Phai Database Studio (a table's tabs and a database's).
    /// A chart's series are named in the program's language, one name at a time (a client project's
    /// request 1: "Wind 1" in Thai while the rows stay numbers), on Windows and on the web; the
    /// Thai table lists each name, not the whole line.
    #[test]
    fn a_charts_series_names_are_translated_one_by_one() {
        let src = "format = 1\n[form]\nname = \"Wind\"\ntitle = \"Wind\"\nsize = [300, 200]\n\n\
                   [[control]]\nkind = \"chart\"\nid = \"direction_chart\"\ntext = \"Wind direction (degrees)\"\n\
                   items = [\"Time, Wind 1, \\\"Wind 1, 2-minute mean\\\"\", \"10:00, 7, 8\"]\nbounds = [0, 0, 300, 200]\n\n\
                   [[control]]\nkind = \"chart\"\nid = \"empty\"\nbounds = [0, 0, 300, 200]\n";
        let f = FormFile::parse(src).unwrap();
        assert!(f.check().is_empty(), "{:?}", f.check());
        let code = generate(&f, &Options::default());
        assert!(code.contains(r#"phai_ui::chart::set_data_heads(h, &[t("Time"), t("Wind 1"), t("Wind 1, 2-minute mean")], "Time, Wind 1, \"Wind 1, 2-minute mean\"\n10:00, 7, 8")"#), "{code}");
        assert!(code.contains(r#"phai_ui::chart::set_data_text(h, "")"#), "an empty chart: {code}");
        let web = crate::web::generate(&f);
        assert!(web.contains(r#"phai_ui::chart::set_data_heads(direction_chart, &[t("Time"), t("Wind 1"), t("Wind 1, 2-minute mean")]"#), "{web}");
        let texts = f.texts();
        for name in ["Time", "Wind 1", "Wind 1, 2-minute mean", "Wind direction (degrees)"] {
            assert!(texts.iter().any(|t| t == name), "{name}: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t.contains("10:00") || t.starts_with("Time,")), "{texts:?}");
        // the cells come back as the chart reads them: the comma inside the quotes kept
        let d = phai_ui::chart::Data::parse(&phai_ui::chart::Data::with_heads("Time, A, B\n1, 2, 3", &["เวลา", "ลม 1", "ลม 1, เฉลี่ย"]));
        assert_eq!(d.headers, ["เวลา", "ลม 1", "ลม 1, เฉลี่ย"]);
        assert_eq!((d.labels.clone(), d.values.clone()), (vec!["1".to_string()], vec![vec![2.0, 3.0]]));
    }

    /// A chart's axis, its round (directions), its marks and its legend's place are the same
    /// properties on Windows and on the web, each written as its call.
    #[test]
    fn a_charts_axis_wrap_marks_and_legend_place_reach_windows_and_the_web() {
        let src = "format = 1
[form]
name = \"Wind\"
title = \"Wind\"
size = [300, 200]

                   [[control]]
kind = \"chart\"
id = \"dir\"
bounds = [0, 0, 300, 200]
chart_type = \"line\"
                   wrap = \"360\"
value_min = \"-180\"
value_max = \"180\"
value_step = \"90\"
markers = true
legend_docking = \"right\"
";
        let f = FormFile::parse(src).unwrap();
        assert!(f.check().is_empty(), "{:?}", f.check());
        // ValueMin and the rest, written before the axes had letters, are the Y axis'
        assert_eq!(f.control[0].word("y_min"), Some("-180"));
        assert!(f.control[0].prop("value_min").is_none());
        let code = generate(&f, &Options::default());
        for call in [r#"props::wrap(dir, "360")"#, r#"chart::set(dir, "y_min", "-180")"#, r#"chart::set(dir, "y_max", "180")"#, r#"chart::set(dir, "y_step", "90")"#, "props::markers(dir, true)", r#"props::legend_docking(dir, "right")"#] {
            assert!(code.contains(call), "{call}: {code}");
        }
        let web = crate::web::generate(&f);
        for call in [r#"set(dir, "wrap", "360")"#, r#"set(dir, "y_min", "-180")"#, r#"set(dir, "y_max", "180")"#, r#"set(dir, "y_step", "90")"#, r#"set(dir, "markers", "true")"#, r#"set(dir, "legend_docking", "right")"#] {
            assert!(web.contains(call), "{call}: {web}");
        }
        // saved again, the new names are written
        let again = FormFile::parse(&f.to_toml()).unwrap();
        assert!(f.to_toml().contains("y_min = \"-180\"") && again.control[0].word("y_min") == Some("-180"));
        // unset, nothing is written: the chart as it was
        let plain = FormFile::parse("format = 1
[form]
name = \"P\"
title = \"P\"
size = [300, 200]

[[control]]
kind = \"chart\"
id = \"c\"
bounds = [0, 0, 300, 200]
").unwrap();
        let web = crate::web::generate(&plain);
        assert!(!web.contains("chart::set(") && !web.contains("set_series"), "{web}");
        assert!(!generate(&plain, &Options::default()).contains("chart::set("));
    }

    /// Every setting of a chart - its axes, its kind's own, the run time's - and each series'
    /// own reach Windows and the web as the same call by the same name; words are translated.
    #[test]
    fn a_charts_events_reach_windows_and_the_web() {
        let src = "format = 1
[form]
name = \"Sales\"
title = \"Sales\"
size = [300, 200]

[[control]]
kind = \"chart\"
id = \"sales\"
bounds = [0, 0, 300, 200]
events = { point_clicked = \"sales_point_clicked\", zoom_changed = \"sales_zoomed\", series_toggled = \"sales_series_toggled\" }
";
        let f = FormFile::parse(src).unwrap();
        assert!(f.check().is_empty(), "{:?}", f.check());
        let code = generate(&f, &Options::default());
        for want in [
            "(CONTROL_SALES, phai_ui::events::POINT_CLICKED) => events.sales_point_clicked(ui, unsafe { phai_ui::events::args::<phai_ui::events::PointEventArgs>(l) })",
            "(CONTROL_SALES, phai_ui::events::ZOOM_CHANGED) => events.sales_zoomed(ui)",
            "(CONTROL_SALES, phai_ui::events::SERIES_TOGGLED) => events.sales_series_toggled(ui, unsafe { phai_ui::events::args::<phai_ui::events::ItemEventArgs>(l) })",
            "fn sales_point_clicked(&mut self, ui: &SalesUi, e: &phai_ui::events::PointEventArgs)",
        ] {
            assert!(code.contains(want), "{want}: {code}");
        }
        // the chart hears them: its hook's mask has the three
        let hook = code.lines().find(|l| l.contains("phai_ui::events::hook(sales,")).expect("the chart hooked");
        for k in ["POINT_CLICKED", "ZOOM_CHANGED", "SERIES_TOGGLED"] {
            assert!(hook.contains(&format!("bit(phai_ui::events::{k})")), "{k}: {hook}");
        }
        let web = crate::web::generate(&f);
        for want in [
            r#"form::on(ui.sales.hwnd(), "phai-point", call(&me, |e: &mut E, ui: &SalesUi| e.sales_point_clicked(ui, &phai_ui::chart::point_args(ui.sales.hwnd()))));"#,
            r#"form::on(ui.sales.hwnd(), "phai-zoom", call(&me, |e: &mut E, ui: &SalesUi| e.sales_zoomed(ui)));"#,
            r#"form::on(ui.sales.hwnd(), "phai-series", call(&me, |e: &mut E, ui: &SalesUi| e.sales_series_toggled(ui, &phai_ui::chart::series_args(ui.sales.hwnd()))));"#,
        ] {
            assert!(web.contains(want), "{want}: {web}");
        }
        // the handler written with its arguments' hint
        let user = add_handler_with("impl SalesEvents for Sales {
}
", "Sales", "sales_point_clicked", Some("phai_ui::events::PointEventArgs")).unwrap();
        assert!(user.contains("e: &PointEventArgs") && user.contains("e.series, e.index"), "{user}");
    }

    #[test]
    fn a_charts_every_setting_and_each_series_reach_windows_and_the_web() {
        let src = "format = 1
[form]
name = \"Wind\"
title = \"Wind\"
size = [300, 200]

[[control]]
kind = \"chart\"
id = \"speed\"
bounds = [0, 0, 300, 200]
chart_type = \"line\"
y_title = \"Knots\"
x_label_angle = \"45\"
stacked = \"percent\"
zoom = \"xy\"
crosshair = true
chart_menu = false
reference_lines = \"30 red No flying\"
subtitle = \"Last hour\"

[[control.series_props]]
color = \"#3b82f6\"

[[control.series_props]]
axis = \"y2\"
legend_text = \"Gust\"
";
        let f = FormFile::parse(src).unwrap();
        assert!(f.check().is_empty(), "{:?}", f.check());
        assert_eq!(f.control[0].series_props.len(), 2);
        let code = generate(&f, &Options::default());
        for call in [r#"chart::set(speed, "y_title", t("Knots"))"#, r#"chart::set(speed, "x_label_angle", "45")"#, r#"chart::set(speed, "stacked", "percent")"#, r#"chart::set(speed, "zoom", "xy")"#, r#"chart::set(speed, "crosshair", "true")"#, r#"chart::set(speed, "chart_menu", "false")"#, r#"chart::set(speed, "reference_lines", "30 red No flying")"#, r#"chart::set(speed, "subtitle", t("Last hour"))"#, r##"chart::set_series(speed, 0, "color", "#3b82f6")"##, r#"chart::set_series(speed, 1, "axis", "y2")"#] {
            assert!(code.contains(call), "{call}: {code}");
        }
        // the words again when the language changes
        assert!(code.contains(r#"phai_ui::chart::set(self.speed.hwnd(), "y_title", t("Knots"));"#) && code.contains(r#"set_series(self.speed.hwnd(), 1, "legend_text", t("Gust"))"#), "{code}");
        let web = crate::web::generate(&f);
        for call in [r#"chart::set(speed, "y_title", t("Knots"))"#, r#"chart::set(speed, "zoom", "xy")"#, r##"chart::set_series(speed, 0, "color", "#3b82f6")"##, r#"chart::set_series(speed, 1, "legend_text", t("Gust"))"#] {
            assert!(web.contains(call), "{call}: {web}");
        }
        // the words are the program's to translate
        let texts = f.texts();
        for w in ["Knots", "Last hour", "Gust"] {
            assert!(texts.iter().any(|t| t == w), "{w}: {texts:?}");
        }
        // a setting a series has not is caught, and series_props on another control
        let bad = src.replace("axis = \"y2\"", "wings = \"2\"");
        assert!(FormFile::parse(&bad).is_err());
        // every name the table gives a chart is one the chart knows, and every one it knows is in the table
        for s in crate::props::of_kind(Kind::Chart).filter(|s| s.how == crate::props::How::Chart) {
            assert!(phai_ui::chart::knows(s.name), "{} is not a chart's setting", s.name);
        }
        for n in phai_ui::chart::NAMES.iter().map(|n| n.to_string()).chain(["x", "y", "y2"].iter().flat_map(|a| phai_ui::chart::AXIS_NAMES.iter().map(move |n| format!("{a}_{n}")))) {
            assert!(crate::props::find(Kind::Chart, &n).is_some() || n == "text", "{n} is not in Properties");
        }
    }

    #[test]
    fn two_tab_controls_keep_their_own_pages() {
        let src = "format = 1\n[form]\nname = \"Two\"\ntitle = \"Two\"\nsize = [300, 200]\n\n\
                   [[control]]\nkind = \"tabs\"\nid = \"table_tabs\"\nbounds = [0, 0, 300, 30]\ntabs = [\"A\", \"B\"]\n\n\
                   [[control]]\nkind = \"tabs\"\nid = \"db_tabs\"\nbounds = [0, 0, 300, 30]\ntabs = [\"X\", \"Y\"]\n\n\
                   [[control]]\nkind = \"label\"\nid = \"on_a\"\ntext = \"A\"\nbounds = [0, 40, 100, 23]\npage = 0\n\n\
                   [[control]]\nkind = \"label\"\nid = \"on_y\"\ntext = \"Y\"\nbounds = [0, 40, 100, 23]\npage = 1\npage_of = \"db_tabs\"\n";
        let f = FormFile::parse(src).unwrap();
        assert!(f.check().is_empty(), "{:?}", f.check());
        let code = generate(&f, &Options::default());
        assert!(code.contains("    fn show_page(&self, page: usize) {\n        win::without_flicker(self.hwnd, || {\n            win::show_on_page(self.on_a, page == 0);\n        });"), "{code}");
        assert!(code.contains("    fn show_page_db_tabs(&self, page: usize) {\n        win::without_flicker(self.hwnd, || {\n            win::show_on_page(self.on_y, page == 1);\n        });"), "{code}");
        assert!(code.contains("pub fn show_tabs_db_tabs(&self, on: bool)"), "{code}");
        assert!(code.contains("ui.show_page_db_tabs(code as usize);"), "{code}");
        assert_eq!(FormFile::parse(&f.to_toml()).unwrap(), f, "page_of survives saving");
        let mut bad = f.clone();
        bad.control[3].page_of = Some("nowhere".into());
        assert!(bad.check().iter().any(|(m, _)| m.contains("page_of")), "{:?}", bad.check());
    }

    /// AppCommand (docs/events.md): the side buttons and media keys reach the form's method from
    /// any control, on Windows (WM_APPCOMMAND) and on the web (mouseup 3/4, Browser*/Media* keys);
    /// one not handled goes on to Windows.
    #[test]
    fn side_buttons_and_media_keys_reach_the_form() {
        let mut f = FormFile::new("Viewer");
        f.form.events.insert("app_command".into(), "pressed".into());
        assert!(f.check().is_empty(), "{:?}", f.check());
        assert_eq!(FormFile::parse(&f.to_toml()).unwrap(), f);
        let code = generate(&f, &Options::default());
        assert!(code.contains("fn pressed(&mut self, ui: &ViewerUi, e: &phai_ui::events::AppCommandEventArgs)"), "{code}");
        let arm = &code[code.find("        0x0319 => {").expect("WM_APPCOMMAND heard")..];
        assert!(arm.contains("phai_ui::events::app_command_of(l)") && arm.contains("if e.handled() { LRESULT(1) } else { win::def(hwnd, msg, w, l) }"), "{arm}");
        let web = crate::web::generate(&f);
        assert!(web.contains("form::on_app_command(hwnd, call_with(&me, |e: &mut E, ui: &ViewerUi, a: &phai_ui::events::AppCommandEventArgs| e.pressed(ui, a)));"), "{web}");
        assert!(generate(&FormFile::new("Plain"), &Options::default()).find("0x0319").is_none(), "a form without it leaves it to Windows");
    }

    /// AnotherInstance: run() asks for one copy (the crate's and the form's name), the window listens
    /// for the others, and each one's arguments reach the method; a form without it runs as many
    /// copies as are started.
    #[test]
    fn a_second_copy_reaches_the_form() {
        let mut f = FormFile::new("Mail");
        f.form.events.insert("another_instance".into(), "started_again".into());
        assert!(f.check().is_empty(), "{:?}", f.check());
        let code = generate(&f, &Options::default());
        assert!(code.contains("fn started_again(&mut self, ui: &MailUi, e: &phai_ui::events::AnotherInstanceEventArgs)"), "{code}");
        let run = &code[code.find("pub fn run<").unwrap()..];
        let run = &run[..run.find("win::run_loop").unwrap()];
        assert!(run.contains("if !phai_ui::sys::single_instance(concat!(env!(\"CARGO_PKG_NAME\"), \".Mail\"), &args) {"), "{run}");
        assert!(code.contains("phai_ui::sys::listen_for_others(hwnd.0 as isize);"));
        let arm = &code[code.find("        phai_ui::sys::WM_ANOTHER => {").expect("heard")..];
        assert!(arm.contains("host.events.started_again(&host.ui, &phai_ui::events::AnotherInstanceEventArgs { args });"), "{arm}");
        let plain = generate(&FormFile::new("Plain"), &Options::default());
        assert!(!plain.contains("single_instance") && !plain.contains("WM_ANOTHER"));
        let web = crate::web::generate(&f);
        assert!(!web.contains("single_instance"), "the web opens as many as the person likes");
    }

    /// ClipboardChanged: the form listens from its making to its end, and its method hears each copy.
    #[test]
    fn a_form_hears_when_something_is_copied() {
        let mut f = FormFile::new("Notes");
        f.form.events.insert("clipboard_changed".into(), "copied".into());
        let code = generate(&f, &Options::default());
        assert!(code.contains("fn copied(&mut self, ui: &NotesUi)"), "{code}");
        assert!(code.contains("phai_ui::sys::listen_to_clipboard(hwnd.0 as isize, true);"));
        let destroy = &code[code.find("wm::WM_DESTROY => {").unwrap()..];
        assert!(destroy.contains("phai_ui::sys::listen_to_clipboard(hwnd.0 as isize, false);"), "{destroy}");
        assert!(code.contains("phai_ui::sys::WM_CLIPBOARDUPDATE => {\n            host.events.copied(&host.ui);"), "{code}");
        assert!(!generate(&FormFile::new("Plain"), &Options::default()).contains("listen_to_clipboard"));
    }

    /// StartHidden: the window is made and its Loaded raised, but nothing shows it until
    /// show_window (or show_dialog) - and then Shown, once. It survives saving.
    #[test]
    fn a_form_that_starts_hidden_is_made_but_not_shown() {
        let mut f = FormFile::new("TrayWindow");
        f.form.set_prop("start_hidden", Some(toml::Value::Boolean(true)));
        f.form.events.insert("shown".into(), "first_seen".into());
        assert!(f.check().is_empty(), "{:?}", f.check());
        let saved = f.to_toml();
        assert!(saved.contains("start_hidden = true"), "{saved}");
        assert_eq!(FormFile::parse(&saved).unwrap(), f);
        let code = generate(&f, &Options::default());
        let make = &code[code.find("    fn make<E").unwrap()..code.find("    fn build(").unwrap()];
        assert!(make.contains("host.events.loaded(&host.ui);"), "{make}");
        assert!(!make.contains("show_top") && !make.contains("show_maximized") && !make.contains("WM_SHOWN"), "{make}");
        let first = &code[code.find("    fn first_shown(hwnd: HWND) {").unwrap()..];
        assert!(first.contains("if !phai_ui::form::first_show(hwnd) {\n            return;\n        }\n        win::show_top(hwnd);\n        unsafe {\n            let _ = wm::PostMessageW(Some(hwnd), phai_ui::events::WM_SHOWN"), "{first}");
        assert!(code.contains("    pub fn show_window(&self) {\n        Self::first_shown(self.hwnd);\n        win::show(self.hwnd, true);"), "{code}");
        assert_eq!(code.matches("let hwnd = Self::make(Some(owner), events);\n        Self::first_shown(hwnd);").count(), 2, "show_dialog and show_dialog_for show it themselves");
        assert!(code.contains("phai_ui::form::forget_shown(hwnd);"));
        // Maximized: its first showing is.
        f.form.maximized = Some(true);
        assert!(generate(&f, &Options::default()).contains("return;\n        }\n        win::show_maximized(hwnd);"));
        // Without it, shown as it is made, as before.
        let plain = generate(&FormFile::new("TrayWindow"), &Options::default());
        assert!(plain.contains("                win::show_top(hwnd);") && !plain.contains("first_shown"), "{plain}");
    }

    /// A context menu's items: menus within it, ticks, greyed and hidden ones - from its lines,
    /// back to the same lines, built as it opens with what the program changed.
    #[test]
    fn context_menu_items_change_at_run_time_and_hold_menus_within() {
        let lines = ["open | Open", "-", "my_id | My ID and password | hidden", "end_session | End remote session | disabled | hidden", "-", "language | Language", "  english | English | checked", "  thai | Thai", "Sort", "  by_name | By name | check_on_click", "-", "exit | Exit | Ctrl+Q"];
        let mut menu = Control::new(Kind::ContextMenu, "tray_menu", [0, 0, 0, 0]);
        menu.items = lines.iter().map(|s| s.to_string()).collect();
        menu.events.insert("opening".into(), "tray_menu_opening".into());
        let tree = menu.context_items();
        assert_eq!(tree.len(), 9);
        assert!(tree[2].hidden && tree[3].hidden && tree[3].disabled);
        assert_eq!((tree[5].id.as_deref(), tree[5].label.as_deref(), tree[5].items.len()), (Some("language"), Some("Language"), 2));
        assert!(tree[5].items[0].checked && !tree[5].items[1].checked);
        assert_eq!((tree[6].id.as_deref(), tree[6].label.as_deref()), (None, Some("Sort")), "words alone over items: a heading");
        assert!(tree[7].separator && tree[8].key.as_deref() == Some("Ctrl+Q"));
        // The same lines back, as the designer saves them.
        let mut again = menu.clone();
        again.set_context_items(&tree);
        assert_eq!(again.items, menu.items);
        let mut tray = Control::new(Kind::NotifyIcon, "tray", [0, 0, 0, 0]);
        tray.context_menu = Some("tray_menu".into());
        let mut f = FormFile::new("TrayWindow");
        f.control.extend([menu, tray]);
        assert!(f.check().is_empty(), "{:?}", f.check());
        assert_eq!(FormFile::parse(&f.to_toml()).unwrap(), f);
        // The items chosen are methods; a menu within the menu is not, named or not.
        let h = f.handlers();
        for m in ["open", "my_id", "end_session", "english", "thai", "by_name", "exit"] {
            assert!(h.contains(&m.to_string()), "{m}");
        }
        assert!(!h.contains(&"language".to_string()) && !h.iter().any(|x| x == "Sort"));
        let code = generate(&f, &Options::default());
        // Opening first, then the menu built as the program left it.
        let tray_arm = &code[code.find("phai_ui::components::WM_TRAY =>").unwrap()..];
        let opening = tray_arm.find("events.tray_menu_opening(ui);").unwrap();
        let show = tray_arm.find("phai_ui::popup::show(hwnd, x, y, &vec![").unwrap();
        assert!(opening < show);
        assert!(code.contains("phai_ui::popup::Item { name: \"my_id\", id: ID_MY_ID, label: t(\"My ID and password\"), hidden: true, ..Default::default() }"), "{code}");
        assert!(code.contains("phai_ui::popup::Item { name: \"end_session\", id: ID_END_SESSION, label: t(\"End remote session\"), disabled: true, hidden: true, ..Default::default() }"), "{code}");
        assert!(code.contains("phai_ui::popup::Item { name: \"language\", label: t(\"Language\"), items: vec![phai_ui::popup::Item { name: \"english\", id: ID_ENGLISH, label: t(\"English\"), checked: true, ..Default::default() }, phai_ui::popup::Item { name: \"thai\", id: ID_THAI, label: t(\"Thai\"), ..Default::default() }], ..Default::default() }"), "{code}");
        assert!(code.contains("phai_ui::popup::Item { label: t(\"Sort\"), items: vec!["), "{code}");
        assert!(code.contains("phai_ui::popup::Item { name: \"exit\", id: ID_EXIT, label: t(\"Exit\"), key: \"Ctrl+Q\", ..Default::default() }"), "{code}");
        assert!(code.contains("phai_ui::popup::Item::separator()"));
        assert!(!code.contains("const ID_LANGUAGE"), "a menu within the menu has no command");
        // Its items changed from code, by their names - the form's own as the defaults.
        assert!(code.contains("    pub fn set_menu_item_visible(&self, item: &str, on: bool) {\n        phai_ui::popup::set_visible(self.hwnd, item, on)\n    }"), "{code}");
        assert!(code.contains("pub fn set_menu_item_checked(&self, item: &str, on: bool)") && code.contains("pub fn set_menu_item_enabled(&self, item: &str, on: bool)"));
        assert!(code.contains("phai_ui::popup::visible(self.hwnd, item, !matches!(item, \"my_id\" | \"end_session\"))"), "{code}");
        assert!(code.contains("phai_ui::popup::checked(self.hwnd, item, matches!(item, \"english\"))"), "{code}");
        assert!(code.contains("phai_ui::popup::enabled(self.hwnd, item, !matches!(item, \"end_session\"))"), "{code}");
        // CheckOnClick: the tick turned over, then the method.
        assert!(code.contains("ID_BY_NAME => { phai_ui::popup::toggle(hwnd, \"by_name\", false); events.by_name(ui); }"), "{code}");
        assert!(code.contains("phai_ui::popup::forget(hwnd);"));
        // A name that cannot be a method is caught.
        f.control[0].items.push("Open Again | Open again".into());
        assert!(f.check().iter().any(|(m, _)| m.contains("\"Open Again\"")), "{:?}", f.check());
    }

    /// A tree's BeforeExpand: its method given the node about to open, only as it opens.
    #[test]
    fn a_tree_node_about_to_open_reaches_its_method() {
        let mut tree = Control::new(Kind::Tree, "explorer", [0, 0, 200, 300]);
        tree.events.insert("before_expand".into(), "explorer_before_expand".into());
        let mut f = FormFile::new("MainWindow");
        f.control.push(tree);
        assert!(f.check().is_empty(), "{:?}", f.check());
        assert_eq!(FormFile::parse(&f.to_toml()).unwrap(), f);
        let code = generate(&f, &Options::default());
        assert!(code.contains("fn explorer_before_expand(&mut self, ui: &MainWindowUi, e: &phai_ui::events::NodeEventArgs) {}"), "{code}");
        assert!(code.contains("hdr.code == (-454i32) as u32"), "TVN_ITEMEXPANDINGW: {code}");
        assert!(code.contains("if it.action.0 & 0x3 == 0x2 {"), "opening, not closing: {code}");
        assert!(code.contains("events.explorer_before_expand(ui, &phai_ui::events::NodeEventArgs { node: phai_ui::ctl::Node(it.itemNew.hItem.0) });"), "{code}");
    }

    /// A click on the icon's notice reaches its method, as its closing unclicked does.
    #[test]
    fn a_notice_clicked_reaches_its_method() {
        let mut tray = Control::new(Kind::NotifyIcon, "tray", [0, 0, 0, 0]);
        tray.events.insert("balloon_click".into(), "notice_clicked".into());
        tray.events.insert("balloon_closed".into(), "notice_gone".into());
        let mut f = FormFile::new("TrayWindow");
        f.control.push(tray);
        assert!(f.check().is_empty(), "{:?}", f.check());
        assert_eq!(FormFile::parse(&f.to_toml()).unwrap(), f);
        let code = generate(&f, &Options::default());
        assert!(code.contains("fn notice_clicked(&mut self, ui: &TrayWindowUi) {}") && code.contains("fn notice_gone(&mut self, ui: &TrayWindowUi) {}"), "{code}");
        assert!(code.contains("if what == phai_ui::components::NIN_BALLOONUSERCLICK { events.notice_clicked(ui); }"), "{code}");
        assert!(code.contains("if what == phai_ui::components::NIN_BALLOONTIMEOUT { events.notice_gone(ui); }"), "{code}");
    }

    /// Explorer started again: a form with an icon in the corner puts it (every one) back - one
    /// that starts hidden too, as Windows broadcasts TaskbarCreated to hidden windows. A form
    /// with none listens for nothing.
    #[test]
    fn the_icons_come_back_when_explorer_does() {
        let mut f = FormFile::new("TrayWindow");
        f.form.set_prop("start_hidden", Some(toml::Value::Boolean(true)));
        f.control.push(Control::new(Kind::NotifyIcon, "tray", [0, 0, 0, 0]));
        let code = generate(&f, &Options::default());
        assert!(code.contains("        m if m == phai_ui::components::taskbar_created() => {\n            phai_ui::components::add_all_again();\n            LRESULT(0)\n        }"), "{code}");
        // Before the arm that catches the rest.
        let arm = code.find("m if m == phai_ui::components::taskbar_created()").unwrap();
        let proc_ = code.find("extern \"system\" fn proc_").unwrap();
        let rest = proc_ + code[proc_..].find("        _ => win::def(hwnd, msg, w, l),").unwrap();
        assert!(proc_ < arm && arm < rest, "{code}");
        assert!(!generate(&FormFile::new("Plain"), &Options::default()).contains("taskbar_created"));
    }

    #[test]
    fn every_handler_is_a_trait_method_and_every_control_a_field() {
        let f = FormFile::parse(FORM).unwrap();
        let code = generate(&f, &Options::default());
        for h in f.handlers() {
            assert!(code.contains(&format!("fn {h}(&mut self, ui: &MainWindowUi) {{}}")), "{h}");
        }
        for c in &f.control {
            assert!(code.contains(&format!("pub {}: phai_ui::ctl::{},", c.id, ctl_type(c.kind))), "{}", c.id);
        }
        assert!(!code.contains("include_str!"), "no theme, no include");
    }

    #[test]
    fn a_new_handler_goes_into_the_impl_once() {
        let f = FormFile::parse(FORM).unwrap();
        let stub = user_stub(&f);
        assert!(add_handler(&stub, "MainWindow", "save").is_none(), "already there");
        let more = add_handler(&stub, "MainWindow", "print").unwrap();
        assert!(more.contains("    fn print(&mut self, ui: &MainWindowUi) {\n        \n    }\n}"), "{more}");
        assert!(add_handler(&more, "MainWindow", "print").is_none());
        assert!(add_handler("struct X;", "MainWindow", "print").is_none(), "nowhere to put it");
        // An event with arguments: their type, and what they hold, on the first line.
        let keyed = add_handler_with(&stub, "MainWindow", "name_key_down", Some("phai_ui::events::KeyEventArgs")).unwrap();
        assert!(keyed.contains("fn name_key_down(&mut self, ui: &MainWindowUi, e: &KeyEventArgs) {\n        // e.key: the key's code"), "{keyed}");
        assert_eq!(keyed.matches("use phai_ui::prelude::*;").count(), 1, "the prelude, once: {keyed}");
        assert!(keyed.find("use phai_ui::prelude::*;").unwrap() < keyed.find("impl ").unwrap());
        assert_eq!(with_prelude("//! A\nuse x;\nfn f() {}\n"), "//! A\nuse phai_ui::prelude::*;\nuse x;\nfn f() {}\n");
        assert_eq!(with_prelude("//! A\nfn f() {}\n"), "//! A\nuse phai_ui::prelude::*;\nfn f() {}\n");
        assert_eq!(short_type("phai_ui::paint::PaintEventArgs"), "PaintEventArgs");
        assert_eq!(short_type("crate::Other"), "crate::Other");
        assert_eq!(keyed.matches("#![allow(").count(), 1, "said once, at the top: {keyed}");
        assert_eq!(with_allow_unused("//! A\n#![allow(unused_variables)] // old\nuse x;\n"), format!("//! A\n{ALLOW_UNUSED}\nuse x;\n"), "the older line made whole");
        assert!(keyed.find("#![allow").unwrap() < keyed.find("use ").unwrap());
        assert_eq!(with_allow_unused("//! A\r\n//! B\r\nuse x;\r\n"), format!("//! A\r\n//! B\r\n{ALLOW_UNUSED}\r\nuse x;\r\n"));
        assert_eq!(with_allow_unused(&keyed), keyed, "once");
        for a in [crate::events::Args::Key, crate::events::Args::KeyPress, crate::events::Args::Mouse, crate::events::Args::Closing, crate::events::Args::Item, crate::events::Args::Files, crate::events::Args::Print, crate::events::Args::FileOk, crate::events::Args::Paint, crate::events::Args::Node, crate::events::Args::Point, crate::events::Args::AppCommand, crate::events::Args::Another] {
            assert!(a.param().and_then(args_hint).is_some(), "{a:?} has its hint");
        }
    }

    /// A grid's columns' own properties are kept in the file as written and given to the grid by
    /// the generated code, only those not at their defaults.
    #[test]
    fn a_grid_column_s_properties_survive_saving_and_reach_the_code() {
        let mut f = FormFile::new("MainWindow");
        let mut g = Control::new(Kind::Grid, "people", [10, 10, 300, 200]);
        g.columns = vec![("Name".into(), 120), ("Paid".into(), 60), ("Size".into(), 80)];
        g.column_props = vec![
            crate::ColumnProps::default(),
            crate::ColumnProps { editor: Some("check".into()), align: Some("center".into()), ..Default::default() },
            crate::ColumnProps { editor: Some("combo".into()), items: vec!["S".into(), "M".into()], sort: Some("desc".into()), ..Default::default() },
        ];
        f.control.push(g);
        let again = FormFile::parse(&f.to_toml()).expect("reads back");
        assert_eq!(again.control[0].column_props, f.control[0].column_props);
        let code = generate(&again, &Options::default());
        assert!(!code.contains("set_column(people, 0,"), "a column at its defaults is left alone");
        assert!(code.contains("phai_ui::grid::set_column(people, 1, phai_ui::grid::Column { align: phai_ui::grid::Align::Center, editor: phai_ui::grid::Editor::Check, ..phai_ui::grid::Column::new() });"), "{code}");
        assert!(code.contains("editor: phai_ui::grid::Editor::Combo(vec![\"S\".to_string(), \"M\".to_string()])"), "{code}");
        assert!(code.contains("sort: Some(false)"), "{code}");
    }

    /// MasterDetail names the master grid, its key column and the detail's by heading; the code
    /// links them by place, and a name that is not there is a problem in the form.
    #[test]
    fn master_detail_links_two_grids_by_their_columns() {
        let mut f = FormFile::new("MainWindow");
        let mut orders = Control::new(Kind::Grid, "orders", [10, 10, 300, 200]);
        orders.columns = vec![("Customer".into(), 120), ("Id".into(), 60)];
        let mut lines = Control::new(Kind::Grid, "lines", [10, 220, 300, 200]);
        lines.columns = vec![("Item".into(), 120), ("Order".into(), 60)];
        lines.set_prop("master_detail", Some(toml::Value::String("orders.id = order".into())));
        f.control.push(orders);
        f.control.push(lines);
        let again = FormFile::parse(&f.to_toml()).expect("reads back");
        assert_eq!(again.master_detail(&again.control[1]), Some((0, 1, 1)));
        assert!(!again.check().iter().any(|(m, _)| m.contains("master_detail")), "{:?}", again.check());
        let code = generate(&again, &Options::default());
        assert!(code.contains("phai_ui::grid::set_master(lines, orders, 1, 1);"), "{code}");
        let mut wrong = again.clone();
        wrong.control[1].set_prop("master_detail", Some(toml::Value::String("orders.number".into())));
        assert!(wrong.check().iter().any(|(m, _)| m.contains("master_detail")));
        assert!(!generate(&wrong, &Options::default()).contains("set_master"));
    }

    /// A toolbar's separator, a greyed button and one that starts down reach the program.
    #[test]
    fn toolbar_separators_greyed_and_pressed_buttons_reach_the_code() {
        let mut f = FormFile::new("MainWindow");
        f.toolbar = vec![
            crate::Tool { id: "new_file".into(), label: "New".into(), glyph: "NEW".into(), ..Default::default() },
            crate::Tool { separator: true, ..Default::default() },
            crate::Tool { id: "save_file".into(), label: "Save".into(), glyph: "SAVE".into(), disabled: true, ..Default::default() },
            crate::Tool { id: "wrap".into(), label: "Wrap".into(), glyph: "SEARCH".into(), toggle: true, checked: true, ..Default::default() },
        ];
        assert!(f.check().is_empty(), "{:?}", f.check());
        let again = FormFile::parse(&f.to_toml()).expect("reads back");
        assert_eq!(again.toolbar, f.toolbar);
        let code = generate(&again, &Options::default());
        assert!(code.contains("(0, \"\", 0),"), "{code}");
        assert!(code.contains("phai_ui::form::set_item_enabled(hwnd, Some(toolbar), ID_SAVE_FILE, false);"), "{code}");
        assert!(code.contains("phai_ui::form::set_item_checked(hwnd, Some(toolbar), ID_WRAP, true);"), "{code}");
        assert!(!again.handlers().contains(&String::new()), "a separator has no method");
    }

    /// A textarea with a code language is phai-editor's editor - still a TextBox - and the form
    /// needs phai-editor; text (or none) is the plain box.
    #[test]
    fn a_textarea_with_a_language_is_a_code_editor() {
        let mut f = FormFile::new("MainWindow");
        let mut sql = Control::new(Kind::Textarea, "sql", [0, 0, 300, 120]);
        sql.set_prop("language", Some(toml::Value::String("sql".into())));
        f.control.push(sql);
        let mut plain = Control::new(Kind::Textarea, "notes", [0, 130, 300, 60]);
        plain.set_prop("language", Some(toml::Value::String("text".into())));
        f.control.push(plain);
        let code = generate(&f, &Default::default());
        assert!(code.contains("phai_editor::view::create(hwnd, CONTROL_SQL, \"\", \"\"); phai_editor::view::set_language(e, phai_editor::syntax::Language::named(\"sql\"));"), "{code}");
        assert!(code.contains("pub sql: phai_ui::ctl::TextBox,"), "{code}");
        assert!(code.contains("win::textarea_with(hwnd, \"\", CONTROL_NOTES"), "{code}");
        assert!(needs_editor(&f));
        f.control.remove(0);
        assert!(!needs_editor(&f));
    }
}
