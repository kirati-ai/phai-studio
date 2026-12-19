//! A form for the web: `src/web/<form>_ui.rs` from the `.phf` - the same `<Form>Ui` struct
//! and `<Form>Events` trait as on Windows, made of `phai-web`'s controls - and the page around the
//! program: `index.html`, the theme as the browser's CSS, and what makes it an app a phone
//! installs (a manifest, a service worker that keeps it working offline, its icons).
//!
//! The program's own code (`<form>.rs`) is the same file for both: a project names `phai-web`
//! `phai-ui` when it builds for `wasm32`, so `phai_ui::ctl::TextBox` is the page's text box.

use std::fmt::Write;

use crate::codegen::combo_items;
use crate::events::{self as ev, Args, Source};
use crate::model::{snake, Control, FormFile, HasProps, Kind};

fn lit(s: &str) -> String {
    format!("{s:?}")
}

/// Whether a control of `kind` is on the page; what is not is left out of the web `Ui`.
pub fn on_web(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::OpenFile | Kind::SaveFile | Kind::FolderDialog | Kind::ColorDialog | Kind::FontDialog | Kind::ErrorProvider | Kind::NotifyIcon | Kind::PrintDocument | Kind::BindingSource | Kind::UserControl | Kind::Split
    )
}

/// What of `f` a browser does not have - shown to the person, each a sentence's key and the
/// control or part it is about.
pub fn left_out(f: &FormFile) -> Vec<String> {
    let mut out = Vec::new();
    for c in &f.control {
        if !on_web(c.kind) {
            out.push(format!("{} ({})", c.id, c.kind.name()));
        }
    }
    out
}

/// The grids bound to a table: on the web they ask the data server.
fn bound(f: &FormFile) -> Vec<&Control> {
    f.control.iter().filter(|c| c.kind == Kind::Grid && c.bind.is_some()).collect()
}

/// A bound grid's name on the data server: `main_window/customers`.
pub fn binding_name(f: &FormFile, c: &Control) -> String {
    format!("{}/{}", snake(&f.form.name), c.id)
}

/// `data-server/src/main.rs`: the program's data server, serving the tables of every bound grid
/// of `forms` (`None` when no grid is bound) - [`phai_data::server::run`] with the project's own
/// `data_sources.rs`.
pub fn data_server_main(forms: &[&FormFile]) -> Option<String> {
    let mut tables = Vec::new();
    for f in forms {
        for c in bound(f) {
            let Some(b) = &c.bind else { continue };
            let list = |v: &[String]| v.iter().map(|x| lit(x)).collect::<Vec<_>>().join(", ");
            tables.push(format!("        ({}, {}, {}, &[{}], &[{}]),", lit(&binding_name(f, c)), lit(&b.database), lit(&b.table), list(&b.columns), list(&b.keys)));
        }
    }
    if tables.is_empty() {
        return None;
    }
    Some(format!(
        r#"//! Made by Phai Studio from the forms' bound grids - do not change this file; it is written again
//! with each build for the web. The web app's tables, served to it over HTTP: run it beside the
//! database, behind the web server's HTTPS at /phai-data/.
//!
//! cargo run --release      (in this folder)
//! PHAI_DB_PASSWORD   the database's password, as the program on Windows takes it
//! PHAI_DATA_TOKEN    the access key the app asks for once on each device (needed off this computer)
//! PHAI_DATA_ADDR     where it listens, 127.0.0.1:8791 when unset

#[path = "../../src/data_sources.rs"]
mod data_sources;

fn main() {{
    let tables: &[phai_data::server::Table] = &[
{}
    ];
    if let Err(e) = phai_data::server::run(data_sources::connection(), tables) {{
        eprintln!("{{e}}");
        std::process::exit(1);
    }}
}}
"#,
        tables.join("
")
    ))
}

/// `data-server/Cargo.toml`: a package of its own (its own workspace), needing phai-data alone -
/// `phai_data` how the project names it.
pub fn data_server_toml(package: &str, phai_data: &str) -> String {
    format!(
        r#"[package]
name = "{package}-data-server"
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
phai-data = {phai_data}

[workspace]
"#
    )
}

fn place(c: &Control, f: &FormFile) -> String {
    let [x, y, w, h] = c.rect();
    let dock = match c.dock.as_deref() {
        Some(d) if d != "none" => d,
        _ if c.kind == Kind::Statusbar => "bottom",
        _ => "none",
    };
    format!(
        "Place {{ x: {x}, y: {y}, w: {w}, h: {h}, anchor: {}, dock: {}, within: ({}, {}), phone: {} }}",
        lit(c.anchor.as_deref().unwrap_or("")),
        lit(dock),
        f.form.size[0],
        f.form.size[1],
        lit(phone_place(f, c))
    )
}

/// Where `c` goes when its form stacks (PhoneOrder): its own `first` or `last`, else that of the
/// panel, group or frame it sits in (the innermost that says one), else `read`. Only the
/// containers that say one are looked at, so a form of thousands of controls stays quick.
pub fn phone_place<'a>(f: &'a FormFile, c: &'a Control) -> &'a str {
    let own = |c: &'a Control| c.word("phone_place").filter(|w| matches!(*w, "first" | "last"));
    if let Some(w) = own(c) {
        return w;
    }
    let [x, y, w, h] = c.rect();
    let mut best: Option<(i64, &str)> = None;
    for o in f.control.iter().filter(|o| matches!(o.kind, Kind::Panel | Kind::Group | Kind::Flow | Kind::Table | Kind::Split) && !std::ptr::eq(*o, c) && o.page == c.page) {
        let Some(word) = own(o) else { continue };
        let [ox, oy, ow, oh] = o.rect();
        let inside = x >= ox && y >= oy && x + w <= ox + ow && y + h <= oy + oh;
        let area = ow as i64 * oh as i64;
        if inside && best.is_none_or(|(a, _)| area < a) {
            best = Some((area, word));
        }
    }
    best.map(|b| b.1).unwrap_or("read")
}

/// Where a control comes when its form stacks, smaller first - the same numbers the page puts in
/// CSS's `order` (phai-web's `stack_order`): what is docked at the top first, then the controls
/// marked first, the rest in the order the page reads (top to bottom, then left to right), those
/// marked last, and what is docked at the bottom (a status bar) at the very end.
pub fn stack_key(dock: &str, phone: &str, x: i32, y: i32) -> i32 {
    match dock {
        "top" => STACK_TOP + y.clamp(0, 9_999),
        "bottom" => STACK_BOTTOM,
        _ => {
            let read = y.clamp(0, 9_999) * 10_000 + x.clamp(0, 9_999);
            match phone {
                "first" => STACK_FIRST + read,
                "last" => STACK_LAST + read,
                _ => read,
            }
        }
    }
}
/// The bands of [`stack_key`], each apart from the next (a place read is under 100,000,000), all
/// inside CSS's `order` (an i32); the page's toolbar is before them all (-2,000,000,000).
pub const STACK_TOP: i32 = -1_500_000_000;
pub const STACK_FIRST: i32 = -1_000_000_000;
pub const STACK_LAST: i32 = 200_000_000;
pub const STACK_BOTTOM: i32 = 1_000_000_000;

/// Whether `f` stacks its controls on a screen `width` wide (PhoneLayout = stack, narrower than
/// the form).
pub fn stacks(f: &FormFile, width: i32) -> bool {
    f.form.word("phone") != Some("zoom") && width < f.form.size[0]
}

/// Where each control of `f` goes when stacked on a screen `width` x `height`, as the page's
/// CSS puts it (`.phai-stacked`): in reading order, as wide as the screen less its margins,
/// tall enough for a finger. `None`: not shown that way (hidden, a component, another page, a
/// frame its controls are stacked out of). `top`: where the first one starts (below a toolbar).
pub fn stacked_rects(f: &FormFile, width: i32, height: i32, top: i32) -> Vec<Option<[i32; 4]>> {
    const PAD: i32 = 12;
    const GAP: i32 = 10;
    let mut order: Vec<(i32, usize)> = Vec::new();
    for (i, c) in f.control.iter().enumerate() {
        let gone = c.visible == Some(false) || c.kind.is_component() || c.page.is_some_and(|p| p != 0) || (matches!(c.kind, Kind::Panel | Kind::Flow | Kind::Table | Kind::Split) && !c.events.contains_key("paint"));
        if gone {
            continue;
        }
        let [x, y, _, _] = c.rect();
        let dock = match c.dock.as_deref() {
            Some("top") => "top",
            Some("bottom") => "bottom",
            _ if c.kind == Kind::Statusbar => "bottom",
            _ => "none",
        };
        order.push((stack_key(dock, phone_place(f, c), x, y), i));
    }
    order.sort();
    let mut out = vec![None; f.control.len()];
    let mut y = top + PAD;
    for (key, i) in order {
        let c = &f.control[i];
        let [_, _, _, h] = c.rect();
        if key == STACK_BOTTOM {
            // The status bar: along the bottom, the whole width.
            out[i] = Some([0, height - h, width, h]);
            continue;
        }
        let h = match c.kind {
            Kind::Button | Kind::Edit | Kind::Combo | Kind::Date | Kind::Checkbox | Kind::Radio | Kind::Number | Kind::Masked => h.max(44),
            Kind::Textarea | Kind::List | Kind::Grid | Kind::ListBox | Kind::CheckedList => h.max(180),
            Kind::Group => 24,
            _ => h,
        };
        out[i] = Some([PAD, y, width - 2 * PAD, h]);
        // A label sits close over what it names.
        y += h + if c.kind == Kind::Label { GAP - 6 } else { GAP };
    }
    out
}

/// The browser event a control's own method (`on_click`, `on_change`, `on_select`) listens to.
fn own_event(c: &Control) -> Option<&'static str> {
    match c.kind {
        Kind::Button | Kind::Checkbox | Kind::Radio | Kind::Link => Some("click"),
        Kind::Edit | Kind::Textarea | Kind::Rich | Kind::Masked | Kind::Number | Kind::Slider | Kind::Grid => Some("input"),
        // a split container's SplitterMoved (on Linux; a web page has none)
        Kind::Date | Kind::Calendar | Kind::Combo | Kind::CheckedList | Kind::ListBox | Kind::Split => Some("change"),
        Kind::List | Kind::Tabs => Some("click"),
        // A tree raises `change` when another item is chosen - its AfterSelect.
        Kind::Tree => Some("change"),
        _ => None,
    }
}

/// The event phai-ui-os raises for a table event of a control that a web page has not (or names
/// otherwise): a grid's row chosen is `select`, its page asked for `page`.
fn os_event(kind: Kind, name: &str) -> Option<&'static str> {
    match (kind, name) {
        (Kind::Grid, "selection_changed") => Some("select"),
        (Kind::Grid, "page_changed") => Some("page"),
        _ => None,
    }
}

/// The browser event for a table event of a control (`events = { key_down = ... }`).
fn hook_event(name: &str) -> Option<&'static str> {
    Some(match name {
        "click" => "click",
        "double_click" => "dblclick",
        "enter" => "focusin",
        "leave" => "focusout",
        "mouse_enter" => "mouseenter",
        "mouse_leave" => "mouseleave",
        "key_down" => "keydown",
        "key_up" => "keyup",
        "key_press" => "keypress",
        "mouse_down" => "mousedown",
        "mouse_up" => "mouseup",
        "mouse_move" => "mousemove",
        "mouse_wheel" => "wheel",
        "paint" => "paint",
        "checked_changed" => "change",
        "text_changed" => "input",
        // A grid's page chosen (PageSize): phai-web's own event; hearing it, the program fills each page.
        "page_changed" => "phai-page",
        // a chart's: phai-web's own events, their arguments read from the chart
        "point_clicked" => "phai-point",
        "zoom_changed" => "phai-zoom",
        "series_toggled" => "phai-series",
        _ => return None,
    })
}

fn glyph_code(name: Option<&str>) -> u16 {
    name.and_then(phai_ui::glyph::by_name).unwrap_or(0)
}

/// A menu's items as `phai_ui::menu::Item` literals.
fn items_code(items: &[crate::model::MenuItem]) -> String {
    let all: Vec<String> = items
        .iter()
        .map(|it| {
            if it.separator {
                return "phai_ui::menu::Item { separator: true, ..Default::default() }".to_string();
            }
            format!(
                "phai_ui::menu::Item {{ id: {}, label: t({}), key: {}, glyph: {}, checked: {}, check_on_click: {}, disabled: {}, hidden: {}, separator: false, items: {} }}",
                lit(it.id.as_deref().unwrap_or("")),
                lit(it.label.as_deref().unwrap_or("")),
                lit(it.key.as_deref().unwrap_or("")),
                glyph_code(it.glyph.as_deref()),
                it.checked,
                it.check_on_click,
                it.disabled,
                it.hidden,
                items_code(&it.items)
            )
        })
        .collect();
    format!("vec![{}]", all.join(", "))
}

/// The ids of the form's menu items and toolbar buttons, each once.
fn item_ids(f: &FormFile) -> Vec<String> {
    // one command in two menus is one id
    let mut v: Vec<String> = Vec::new();
    for id in f.menu.iter().flat_map(|m| m.all_items()).filter_map(|it| it.id.clone()) {
        if !v.contains(&id) {
            v.push(id);
        }
    }
    for t in f.toolbar.iter().filter(|t| !t.separator) {
        if !v.contains(&t.id) {
            v.push(t.id.clone());
        }
    }
    // A context menu's items too.
    for c in f.control.iter().filter(|c| c.kind == Kind::ContextMenu) {
        for (id, _) in c.menu_items() {
            if !id.is_empty() && !v.contains(&id) {
                v.push(id);
            }
        }
    }
    v
}

/// The toolbar's height in the designer: Windows' own.
pub const TOOLBAR_HEIGHT: i32 = 34;

/// `src/web/<form>_ui.rs`.
pub fn generate(f: &FormFile) -> String {
    generate_for(f, false)
}

/// The code of `f` for the web, or (`os`) for Linux with phai-ui-os: the same `form::` calls,
/// less what phai-ui-os does not have yet ([`crate::os::on_os`]).
pub(crate) fn generate_for(f: &FormFile, os: bool) -> String {
    let name = &f.form.name;
    let file = snake(name);
    let ui = format!("{name}Ui");
    let events = format!("{name}Events");
    let handlers = f.handlers();
    let mut o = String::new();
    let w = &mut o;
    let on_web = |k: Kind| if os { crate::os::on_os(k) } else { on_web(k) };
    let bound_list = if os { Vec::new() } else { bound(f) };
    let ids_list = item_ids(f);
    let bound = |_: &FormFile| bound_list.clone();
    let item_ids = |_: &FormFile| ids_list.clone();
    if os {
        let _ = writeln!(w, "// Made by Phai Studio from {file}.phf for Linux - do not change this file; change the form.");
        let _ = writeln!(w, "// The same {ui} and {events} as {file}_ui.rs, drawn by Phai (phai_ui::os).");
    } else {
        let _ = writeln!(w, "// Made by Phai Studio from {file}.phf for the web - do not change this file; change the form.");
        let _ = writeln!(w, "// The same {ui} and {events} as {file}_ui.rs, on a web page.");
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]");
    let _ = writeln!(w);
    let _ = writeln!(w, "use std::cell::{{OnceCell, RefCell}};");
    let _ = writeln!(w, "use std::rc::{{Rc, Weak}};");
    let _ = writeln!(w, "use phai_ui::form::{{self, Place}};");
    let _ = writeln!(w, "use phai_ui::text::t;");
    let _ = writeln!(w, "use phai_ui::win::HWND;");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// Every English sentence this window shows.");
    let _ = writeln!(w, "pub const TEXTS: &[&str] = &[");
    for t in f.texts() {
        let _ = writeln!(w, "    {},", lit(&t));
    }
    let _ = writeln!(w, "];");
    let _ = writeln!(w);

    let shown: Vec<&Control> = f.control.iter().filter(|c| on_web(c.kind)).collect();
    let _ = writeln!(w, "/// The window and every control in it, by the ids the form gives them.");
    let _ = writeln!(w, "pub struct {ui} {{");
    let _ = writeln!(w, "    pub hwnd: HWND,");
    let _ = writeln!(w, "    area: HWND,");
    if !f.toolbar.is_empty() {
        let _ = writeln!(w, "    pub toolbar: HWND,");
    }
    for c in &shown {
        let _ = writeln!(w, "    pub {}: phai_ui::ctl::{},", c.id, crate::codegen::ctl_type(c.kind));
    }
    // A bound grid's table, on the program's data server.
    for c in bound(f) {
        let _ = writeln!(w, "    pub {}_data: phai_ui::data::Binding,", c.id);
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);

    // The trait: the same methods as on Windows, so the program's one impl serves both.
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
    let user_control = os && f.form.flag("user_control", false);
    if user_control {
        let _ = writeln!(w, "thread_local! {{");
        let _ = writeln!(w, "    /// Each {name} put on a form ([`{ui}::create_in`]): what gives its controls to the form's code ([`{ui}::with`]).");
        let _ = writeln!(w, "    static PLACED: RefCell<std::collections::HashMap<u32, Rc<dyn Fn(&mut dyn FnMut(&{ui})) -> bool>>> = RefCell::new(std::collections::HashMap::new());");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "struct Host<E> {{");
    let _ = writeln!(w, "    ui: {ui},");
    let _ = writeln!(w, "    events: E,");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// A method of the program's, run when the page says - unless one is running already.");
    let _ = writeln!(w, "fn call<E: {events} + 'static>(me: &Me<E>, f: impl Fn(&mut E, &{ui}) + 'static) -> impl FnMut() + 'static {{");
    let _ = writeln!(w, "    let me = me.clone();");
    let _ = writeln!(w, "    move || {{");
    let _ = writeln!(w, "        if let Some(h) = me.get().and_then(|w| w.upgrade()) {{");
    let _ = writeln!(w, "            if let Ok(mut h) = h.try_borrow_mut() {{");
    let _ = writeln!(w, "                let Host {{ ui, events }} = &mut *h;");
    let _ = writeln!(w, "                f(events, ui);");
    let _ = writeln!(w, "            }}");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// The same, given what happened.");
    let _ = writeln!(w, "fn call_with<E: {events} + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &{ui}, &A) + 'static) -> impl FnMut(&A) + 'static {{");
    let _ = writeln!(w, "    let me = me.clone();");
    let _ = writeln!(w, "    move |a: &A| {{");
    let _ = writeln!(w, "        if let Some(h) = me.get().and_then(|w| w.upgrade()) {{");
    let _ = writeln!(w, "            if let Ok(mut h) = h.try_borrow_mut() {{");
    let _ = writeln!(w, "                let Host {{ ui, events }} = &mut *h;");
    let _ = writeln!(w, "                f(events, ui, a);");
    let _ = writeln!(w, "            }}");
    let _ = writeln!(w, "        }}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);

    let ids = item_ids(f);
    if !ids.is_empty() {
        let _ = writeln!(w, "/// A menu item or toolbar button chosen: its method.");
        let _ = writeln!(w, "fn chosen<E: {events} + 'static>(me: &Me<E>) -> impl FnMut(&String) + 'static {{");
        let _ = writeln!(w, "    call_with(me, |e: &mut E, ui: &{ui}, id: &String| match id.as_str() {{");
        for id in ids.iter().filter(|id| handlers.contains(id)) {
            let _ = writeln!(w, "        {} => e.{id}(ui),", lit(id));
        }
        let _ = writeln!(w, "        _ => {{}}");
        let _ = writeln!(w, "    }})");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "impl {ui} {{");
    if !ids.is_empty() {
        let _ = writeln!(w, "    /// Whether menu item (or toolbar button) `item` is ticked - its id in the form.");
        let _ = writeln!(w, "    pub fn item_checked(&self, item: &str) -> bool {{");
        let _ = writeln!(w, "        phai_ui::menu::item_checked(self.hwnd, item)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Ticks menu item (and toolbar button) `item`, or takes the tick away - Checked.");
        let _ = writeln!(w, "    pub fn set_item_checked(&self, item: &str, on: bool) {{");
        let _ = writeln!(w, "        phai_ui::menu::set_item_checked(self.hwnd, item, on)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Menu item (and toolbar button) `item` usable or greyed - Enabled.");
        let _ = writeln!(w, "    pub fn set_item_enabled(&self, item: &str, on: bool) {{");
        let _ = writeln!(w, "        phai_ui::menu::set_item_enabled(self.hwnd, item, on)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    let named: Vec<crate::model::MenuItem> = f.control.iter().filter(|c| c.kind == Kind::ContextMenu).flat_map(|c| c.context_items()).flat_map(|it| it.all().into_iter().cloned().collect::<Vec<_>>()).filter(|it| it.id.is_some()).collect();
    if !named.is_empty() {
        let from_form = |pick: &dyn Fn(&crate::model::MenuItem) -> bool| {
            let mut names: Vec<String> = named.iter().filter(|it| pick(it)).filter_map(|it| it.id.as_deref().map(lit)).collect();
            names.dedup();
            if names.is_empty() { "false".to_string() } else { format!("matches!(item, {})", names.join(" | ")) }
        };
        for (what, default) in [("visible", format!("!{}", from_form(&|it| it.hidden))), ("checked", from_form(&|it| it.checked)), ("enabled", format!("!{}", from_form(&|it| it.disabled)))] {
            let _ = writeln!(w, "    /// Context menu item `item` {what} or not, the next time its menu opens.");
            let _ = writeln!(w, "    pub fn set_menu_item_{what}(&self, item: &str, on: bool) {{");
            let _ = writeln!(w, "        phai_ui::popup::set_{what}(self.hwnd, item, on)");
            let _ = writeln!(w, "    }}");
            let _ = writeln!(w);
            let _ = writeln!(w, "    /// Whether context menu item `item` is {what}.");
            let _ = writeln!(w, "    pub fn menu_item_{what}(&self, item: &str) -> bool {{");
            let _ = writeln!(w, "        phai_ui::popup::{what}(self.hwnd, item, {default})");
            let _ = writeln!(w, "    }}");
            let _ = writeln!(w);
        }
    }
    if os {
        let _ = writeln!(w, "    /// Runs the window until it closes.");
        let _ = writeln!(w, "    pub fn run<E: {events} + 'static>(events: E) {{");
        let _ = writeln!(w, "        Self::make(true, events);");
        let _ = writeln!(w, "        form::run();");
        let _ = writeln!(w, "    }}");
    } else {
        let _ = writeln!(w, "    /// Puts the window on the page; the page runs it.");
        let _ = writeln!(w, "    pub fn run<E: {events} + 'static>(events: E) {{");
        let _ = writeln!(w, "        Self::make(true, events);");
        let _ = writeln!(w, "    }}");
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "    pub fn create<E: {events} + 'static>(events: E) -> HWND {{");
    let _ = writeln!(w, "        Self::make(true, events)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    if os {
        // A window of its own on Linux too, its controls its own (the same ids as another window's are other
        // controls): phai_ui::form::show and show_dialog.
        let _ = writeln!(w, "    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`");
        let _ = writeln!(w, "    /// in WinForms. Closing it leaves the program running.");
        let _ = writeln!(w, "    pub fn show<E: {events} + 'static>(owner: HWND, events: E) -> HWND {{");
        let _ = writeln!(w, "        let (hwnd, host) = Self::make_host(false, events);");
        let _ = writeln!(w, "        form::show(owner, hwnd, Box::new(host));");
        let _ = writeln!(w, "        hwnd");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -");
        let _ = writeln!(w, "    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or");
        let _ = writeln!(w, "    /// `Cancel`.");
        let _ = writeln!(w, "    pub fn show_dialog<E: {events} + 'static>(owner: HWND, events: E) -> form::DialogResult {{");
        let _ = writeln!(w, "        Self::show_dialog_for(owner, events).0");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed");
        let _ = writeln!(w, "    /// in it, as a WinForms form's fields after `ShowDialog()`.");
        let _ = writeln!(w, "    pub fn show_dialog_for<E: {events} + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {{");
        let _ = writeln!(w, "        let (hwnd, host) = Self::make_host(false, events);");
        let _ = writeln!(w, "        let answer = form::show_dialog(owner, hwnd);");
        let _ = writeln!(w, "        (answer, Rc::try_unwrap(host).ok().map(|h| h.into_inner().events))");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        if user_control {
            // a UserControl on Linux: its controls inside a panel of another window, laid out in it and resized
            // with it, its own ids, its own code (phai_ui::form::set_next_parent, keep_in)
            let _ = writeln!(w, "    /// Puts this user control on `parent` - a panel of another window, or a window's inside - which it");
            let _ = writeln!(w, "    /// fills, laid out again as it is resized; its controls are its own (the same ids elsewhere are other");
            let _ = writeln!(w, "    /// controls) and answer to `events`, its own code. `id` is Windows' control id (not used here).");
            let _ = writeln!(w, "    pub fn create_in<E: {events} + 'static>(parent: HWND, id: i32, events: E) -> HWND {{");
            let _ = writeln!(w, "        let _ = id;");
            let _ = writeln!(w, "        form::set_next_parent(parent);");
            let _ = writeln!(w, "        let (hwnd, host) = Self::make_host(false, events);");
            let _ = writeln!(w, "        let weak = Rc::downgrade(&host);");
            let _ = writeln!(w, "        // gives its controls while it is there (not while its own method runs); false once it is gone");
            let _ = writeln!(w, "        let give: Rc<dyn Fn(&mut dyn FnMut(&{ui})) -> bool> = Rc::new(move |f: &mut dyn FnMut(&{ui})| {{");
            let _ = writeln!(w, "            let Some(h) = weak.upgrade() else {{ return false }};");
            let _ = writeln!(w, "            if let Ok(h) = h.try_borrow() {{");
            let _ = writeln!(w, "                f(&h.ui);");
            let _ = writeln!(w, "            }}");
            let _ = writeln!(w, "            true");
            let _ = writeln!(w, "        }});");
            let _ = writeln!(w, "        PLACED.with(|m| m.borrow_mut().insert(hwnd.0, give));");
            let _ = writeln!(w, "        // kept while it is there: let go when it is closed or its window is");
            let _ = writeln!(w, "        form::keep_in(hwnd, Box::new(host));");
            let _ = writeln!(w, "        hwnd");
            let _ = writeln!(w, "    }}");
            let _ = writeln!(w);
            let _ = writeln!(w, "    /// The controls of the {name} that is window `h`, for the form it is on: `f` given them.");
            let _ = writeln!(w, "    /// None when `h` is not one, or it has closed.");
            let _ = writeln!(w, "    pub fn with<R>(h: impl Into<HWND>, f: impl FnOnce(&{ui}) -> R) -> Option<R> {{");
            let _ = writeln!(w, "        let h: HWND = h.into();");
            let _ = writeln!(w, "        let give = PLACED.with(|m| m.borrow().get(&h.0).cloned())?;");
            let _ = writeln!(w, "        let mut f = Some(f);");
            let _ = writeln!(w, "        let mut out = None;");
            let _ = writeln!(w, "        if !give(&mut |ui: &{ui}| out = f.take().map(|f| f(ui))) {{");
            let _ = writeln!(w, "            // closed: nothing kept of it");
            let _ = writeln!(w, "            PLACED.with(|m| m.borrow_mut().remove(&h.0));");
            let _ = writeln!(w, "        }}");
            let _ = writeln!(w, "        out");
            let _ = writeln!(w, "    }}");
            let _ = writeln!(w);
            let _ = writeln!(w, "    /// Tells the form it is on that it changed: the form's `on_change` for it runs - as a");
            let _ = writeln!(w, "    /// UserControl raising its own event.");
            let _ = writeln!(w, "    pub fn notify_parent(&self) {{");
            let _ = writeln!(w, "        form::notify_parent(self.hwnd);");
            let _ = writeln!(w, "    }}");
            let _ = writeln!(w);
        }
    } else {
        let _ = writeln!(w, "    /// Shows this window over the page - as `Show()`.");
        let _ = writeln!(w, "    pub fn show<E: {events} + 'static>(_owner: HWND, events: E) -> HWND {{");
        let _ = writeln!(w, "        Self::make(false, events)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// Shows this window over the page. A page cannot wait for it: the answer is `None`");
        let _ = writeln!(w, "    /// at once, and the window's own buttons do the work.");
        let _ = writeln!(w, "    pub fn show_dialog<E: {events} + 'static>(_owner: HWND, events: E) -> form::DialogResult {{");
        let _ = writeln!(w, "        Self::make(false, events);");
        let _ = writeln!(w, "        form::DialogResult::None");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    for c in bound(f) {
        let id = &c.id;
        let _ = writeln!(w, "    /// {id}'s rows read again from the data server - the grid filled when they come.");
        let _ = writeln!(w, "    pub fn reload_{id}(&self) -> Result<(), String> {{");
        let _ = writeln!(w, "        self.{id}_data.load_into(self.{id}.hwnd());");
        let _ = writeln!(w, "        Ok(())");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    /// What {id} holds written back through the data server, then read again. On the web the");
        let _ = writeln!(w, "    /// answer comes later: 0 here, a message if it fails.");
        let _ = writeln!(w, "    pub fn save_{id}(&self) -> Result<usize, String> {{");
        let _ = writeln!(w, "        self.{id}_data.save_from(self.{id}.hwnd());");
        let _ = writeln!(w, "        Ok(0)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "    /// Closes the window.");
    let _ = writeln!(w, "    pub fn close(&self) {{");
    let _ = writeln!(w, "        form::close(self.hwnd);");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    // As on Windows: the browser's own box.
    let _ = writeln!(w, "    pub fn message_box(&self, text: &str, caption: &str, buttons: form::MessageBoxButtons, icon: form::MessageBoxIcon) -> form::DialogResult {{");
    let _ = writeln!(w, "        form::message_box(self.hwnd, text, caption, buttons, icon)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    // A page asks with the browser's own box; files on the disk are not a page's.
    let _ = writeln!(w, "    pub fn prompt(&self, prompt: &str, default: &str) -> Option<String> {{");
    let _ = writeln!(w, "        form::input_box(prompt, default)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    // On Linux Phai's own windows (phai-surface's), the same calls as on Windows; a page has no files.
    let (open, save, folder) = if os {
        (
            "phai_ui::components::OpenFileDialog::new(self.hwnd, \"\", filter, \"\", \"\", false).show_dialog()",
            "phai_ui::components::SaveFileDialog::new(self.hwnd, \"\", filter, \"\", \"\").show_dialog_named(name)",
            "phai_ui::components::FolderBrowserDialog::new(self.hwnd, \"\", \"\").show_dialog()",
        )
    } else {
        ("None", "None", "None")
    };
    let _ = writeln!(w, "    pub fn open_file(&self, filter: &str) -> Option<std::path::PathBuf> {{");
    let _ = writeln!(w, "        {open}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    pub fn save_file(&self, filter: &str, name: &str) -> Option<std::path::PathBuf> {{");
    let _ = writeln!(w, "        {save}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    pub fn choose_folder(&self) -> Option<std::path::PathBuf> {{");
    let _ = writeln!(w, "        {folder}");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    pub fn alert(&self, text: &str) {{");
    let _ = writeln!(w, "        form::message_box(self.hwnd, text, &t({}), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);", lit(&f.form.title));
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    pub fn confirm(&self, text: &str) -> bool {{");
    let _ = writeln!(w, "        form::message_box(self.hwnd, text, &t({}), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes", lit(&f.form.title));
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    if os {
        os_methods(w, f, &ui, &events, &shown, !ids.is_empty());
    }
    if os {
        // the window's program kept by whoever shows it (a dialog's given back when it closes)
        let _ = writeln!(w, "    fn make<E: {events} + 'static>(main: bool, events: E) -> HWND {{");
        let _ = writeln!(w, "        let (hwnd, host) = Self::make_host(main, events);");
        let _ = writeln!(w, "        // The window's program lives as long as the program does.");
        let _ = writeln!(w, "        std::mem::forget(host);");
        let _ = writeln!(w, "        hwnd");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
        let _ = writeln!(w, "    fn make_host<E: {events} + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {{");
    } else {
        let _ = writeln!(w, "    fn make<E: {events} + 'static>(main: bool, events: E) -> HWND {{");
    }
    let _ = writeln!(w, "        form::start();");
    let _ = writeln!(w, "        let (hwnd, area) = form::window({}, t({}), ({}, {}), main);", lit(name), lit(&f.form.title), f.form.size[0], f.form.size[1]);
    // PhoneLayout: stacked on a narrow screen unless the form says zoom.
    if f.form.word("phone") != Some("zoom") {
        let _ = writeln!(w, "        form::stack_when_narrow(area);");
    }
    for c in &shown {
        let text = c.text.as_deref().unwrap_or("");
        let words = if text.is_empty() || matches!(c.kind, Kind::Edit | Kind::Textarea | Kind::Rich | Kind::Masked | Kind::Number) { lit(text) } else { format!("t({})", lit(text)) };
        // A file dialog on Linux is made as on Windows (no element: it opens over the window when asked).
        if let Some(make) = crate::codegen::file_dialog(c, None).filter(|_| os) {
            let _ = writeln!(w, "        let {} = {make};", c.id);
            continue;
        }
        // A context menu has no element: it opens over the control that has it.
        if c.kind == Kind::ContextMenu {
            let _ = writeln!(w, "        let {} = HWND::default();", c.id);
            continue;
        }
        let _ = writeln!(w, "        let {} = form::control(area, {}, {}, {}, {words}, {});", c.id, lit(c.kind.name()), lit(&c.id), lit(c.class.as_deref().unwrap_or("")), place(c, f));
        // its own font size and boldness, as on Windows (a page's are its CSS)
        if os && (c.font_size.is_some_and(|n| n > 0) || c.bold == Some(true)) {
            let _ = writeln!(w, "        form::set_font({}, {}, {});", c.id, c.font_size.unwrap_or(0).max(0), c.bold == Some(true));
        }
        // a label's own look over the theme's (BackColor, ForeColor...: `#id { ... }`; its boldness is set_font's)
        // and its words centred or to the right, as on Windows (a page's are its CSS). Other kinds keep the
        // theme's on Linux for now: a pane's light BackColor made for Windows' light theme, under Phai OS's dark
        // look's light words, could not be read.
        if os && c.kind == Kind::Label {
            let own: Vec<String> = c.own_css().unwrap_or_default().split("; ").filter(|d| !d.is_empty() && *d != "font-weight: bold").map(String::from).collect();
            if !own.is_empty() {
                let _ = writeln!(w, "        let _ = phai_ui::win::set_own_style({}, {});", c.id, lit(&own.join("; ")));
            }
            if let Some(a) = c.word("text_align").filter(|a| matches!(*a, "center" | "right")) {
                let _ = writeln!(w, "        phai_ui::props::text_align({}, {});", c.id, lit(a));
            }
        }
        match c.kind {
            Kind::Tree => {
                let lines = c.items.iter().map(|s| lit(s)).collect::<Vec<_>>().join(", ");
                let _ = writeln!(w, "        phai_ui::tree::set_lines({}, &[{lines}]);", c.id);
                if c.flag("expand_all", false) {
                    let _ = writeln!(w, "        phai_ui::ctl::TreeView({}).expand_all();", c.id);
                }
            }
            Kind::Combo => {
                // DropDown (`editable`): words typed in its box as well as chosen, as Windows' combo is made
                if os && c.flag("editable", false) {
                    let _ = writeln!(w, "        phai_ui::props::editable({}, true);", c.id);
                }
                let items = combo_items(c).iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", ");
                let _ = writeln!(w, "        form::set_items({}, &[{items}]);", c.id);
                if !text.is_empty() {
                    let _ = writeln!(w, "        phai_ui::ctl::Control::set_text(phai_ui::ctl::ComboBox({}), t({}));", c.id, lit(text));
                }
            }
            Kind::ListBox | Kind::CheckedList => {
                let items = c.items.iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", ");
                let _ = writeln!(w, "        form::set_items({}, &[{items}]);", c.id);
                if c.word("selection_mode") == Some("multi") || c.kind == Kind::CheckedList {
                    let _ = writeln!(w, "        form::set_multi({});", c.id);
                }
            }
            Kind::List | Kind::Grid => {
                let cols = c.columns.iter().map(|(s, n)| format!("(t({}), {n})", lit(s))).collect::<Vec<_>>().join(", ");
                let _ = writeln!(w, "        form::set_columns({}, &[{cols}]);", c.id);
                // Paging, as on Windows: the bar under the rows, its page number buttons.
                if c.kind == Kind::Grid {
                    if let Some(n) = c.int("page_buttons").filter(|n| *n >= 0 && *n != 7) {
                        let _ = writeln!(w, "        phai_ui::ctl::Grid({}).set_page_buttons({n});", c.id);
                    }
                    if let Some(n) = c.int("page_size").filter(|n| *n > 0) {
                        let _ = writeln!(w, "        phai_ui::ctl::Grid({}).set_page_size({n});", c.id);
                    }
                    // its columns' own properties, as on Windows (a web page's grid has none yet)
                    if os {
                        for (i, p) in c.column_props.iter().enumerate().filter(|(i, p)| !p.is_default() && *i < c.columns.len()) {
                            let _ = writeln!(w, "        phai_ui::grid::set_column({}, {i}, {});", c.id, p.rust());
                        }
                    }
                }
            }
            Kind::Split => {
                // its way, its bar, and the controls in each pane (those on Linux), as Windows' layout has them
                let (vertical, d) = c.split_bar();
                let (a, b) = crate::codegen::split_panes(f).into_iter().find(|(s, _)| std::ptr::eq(&f.control[*s], *c)).map(|(_, p)| p).unwrap_or_default();
                let ids = |v: &[usize]| v.iter().map(|i| &f.control[*i]).filter(|x| on_web(x.kind)).map(|x| lit(&x.id)).collect::<Vec<_>>().join(", ");
                let _ = writeln!(w, "        form::set_split({}, {vertical}, {d}, &[{}], &[{}]);", c.id, ids(&a), ids(&b));
                if let Some(p) = c.word("fixed_panel").filter(|p| os && *p != "panel1") {
                    let _ = writeln!(w, "        phai_ui::props::fixed_panel({}, {});", c.id, lit(p));
                }
            }
            Kind::Tabs => {
                let pages = c.tabs.iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", ");
                let _ = writeln!(w, "        form::set_tabs({}, area, &[{pages}]);", c.id);
                // TabStrip off: its pages chosen by the program (on Linux as on Windows; a page still has its tabs)
                if os && !c.flag("tab_strip", true) {
                    let _ = writeln!(w, "        phai_ui::props::tab_strip({}, false);", c.id);
                }
            }
            Kind::Edit if c.password == Some(true) => {
                let _ = writeln!(w, "        form::set_password({});", c.id);
            }
            // a code editor (a `language`): phai-editor's, drawn in the text area's place, with the same calls as
            // Windows' window (its colours, its words, Ctrl+Space)
            Kind::Textarea if os && crate::codegen::code_language(c).is_some() => {
                let lang = crate::codegen::code_language(c).unwrap_or("text");
                let _ = writeln!(w, "        phai_editor::view::attach({}, \"\"); phai_editor::view::set_language({}, phai_editor::syntax::Language::named({}));", c.id, c.id, lit(lang));
            }
            // WordWrap off (a log): its long lines run on, cut at its edge, as Windows scrolls them sideways
            Kind::Textarea if os && !c.flag("word_wrap", true) => {
                let _ = writeln!(w, "        phai_ui::props::word_wrap({}, false);", c.id);
            }
            Kind::Radio => {
                let _ = writeln!(w, "        form::set_radio_group({}, {}, {});", c.id, lit(name), c.group.unwrap_or(0));
            }
            Kind::Number | Kind::Slider => {
                let (lo, hi) = (c.min.unwrap_or(0), c.max.unwrap_or(100));
                let _ = writeln!(w, "        form::set_range({}, {lo}, {hi});", c.id);
                if let Some(v) = c.value {
                    let _ = writeln!(w, "        phai_ui::ctl::NumericUpDown({}).set_value({v});", c.id);
                }
            }
            Kind::Progress => {
                if let Some(v) = c.value {
                    let _ = writeln!(w, "        phai_ui::ctl::ProgressBar({}).set_value({v});", c.id);
                }
            }
            Kind::Picture => {
                if let Some(img) = &c.image {
                    let _ = writeln!(w, "        phai_ui::ctl::PictureBox({}).load({});", c.id, lit(img));
                }
            }
            Kind::Chart => {
                // Drawn as on Windows (phai-chart), on a canvas.
                let _ = writeln!(w, "        phai_ui::chart::chart({});", c.id);
                if !text.is_empty() {
                    let _ = writeln!(w, "        phai_ui::chart::set_title({}, t({}));", c.id, lit(text));
                }
                // every setting by its name, as on Windows (phai-chart's `set`)
                for s in crate::props::of_kind(Kind::Chart).filter(|s| matches!(s.how, crate::props::How::Call | crate::props::How::Chart)) {
                    if let Some(v) = c.prop(s.name) {
                        let _ = writeln!(w, "        phai_ui::chart::set({}, {:?}, {});", c.id, s.name, crate::props::chart_literal(s, v));
                    }
                }
                for (k, p) in c.series_props.iter().enumerate() {
                    for (key, v) in p {
                        let v = if key == "legend_text" { format!("t({})", lit(v)) } else { lit(v) };
                        let _ = writeln!(w, "        phai_ui::chart::set_series({}, {k}, {key:?}, {v});", c.id);
                    }
                }
                let _ = writeln!(w, "        {};", crate::codegen::chart_data(c.id.as_str(), c));
            }
            Kind::Browser => {
                if let Some(url) = c.word("url").filter(|u| !u.trim().is_empty()) {
                    let _ = writeln!(w, "        phai_ui::ctl::WebBrowser({}).navigate({});", c.id, lit(url.trim()));
                }
            }
            _ => {}
        }
        if matches!(c.kind, Kind::Checkbox | Kind::Radio) && c.checked == Some(true) {
            let _ = writeln!(w, "        form::set_checked({}, true);", c.id);
        }
        // its own tab control when the form has more than one (`page_of`), else the first
        if let (Some(p), Some(t)) = (c.page, crate::codegen::tabs_of(f, c).map(|t| t.id.as_str())) {
            if c.kind != Kind::Tabs {
                let _ = writeln!(w, "        form::set_page({}, {}, {p});", c.id, lit(t));
            }
        }
        // a button's icon (Button.Image by its glyph's name): Phai's icon of that meaning on Linux; a web page's
        // button shows its words alone
        if let Some(g) = c.word("glyph").filter(|s| !s.is_empty() && os && c.kind == Kind::Button) {
            let _ = writeln!(w, "        phai_ui::props::glyph({}, {});", c.id, lit(g));
        }
        if let Some(tip) = c.word("tooltip").filter(|s| !s.is_empty()) {
            let _ = writeln!(w, "        phai_ui::ctl::Control::set_tooltip(phai_ui::ctl::Label({}), t({}));", c.id, lit(tip));
        }
        if let Some(p) = c.word("placeholder").filter(|s| !s.is_empty() && os) {
            let _ = writeln!(w, "        form::set_placeholder({}, t({}));", c.id, lit(p));
        } else if let Some(p) = c.word("placeholder").filter(|s| !s.is_empty()) {
            let _ = writeln!(w,"        if let Some(e) = phai_ui::win::el({}) {{ let _ = e.set_attribute(\"placeholder\", t({})); }}", c.id, lit(p));
        }
        if c.flag("read_only", false) {
            let _ = writeln!(w, "        phai_ui::ctl::TextBox({}).set_read_only(true);", c.id);
        }
        if c.enabled == Some(false) {
            let _ = writeln!(w, "        phai_ui::ctl::Control::set_enabled(phai_ui::ctl::Label({}), false);", c.id);
        }
        if c.visible == Some(false) {
            let _ = writeln!(w, "        phai_ui::ctl::Control::set_visible(phai_ui::ctl::Label({}), false);", c.id);
        }
    }
    let _ = writeln!(w, "        let me: Me<E> = Rc::new(OnceCell::new());");
    if !f.menu.is_empty() {
        let menus = f.menu.iter().map(|m| format!("phai_ui::menu::Menu {{ label: t({}), items: {} }}", lit(&m.label), items_code(&m.items))).collect::<Vec<_>>().join(", ");
        let _ = writeln!(w, "        let menus = vec![{menus}];");
        let _ = writeln!(w, "        phai_ui::menu::shortcuts(hwnd, &menus, chosen(&me));");
        let _ = writeln!(w, "        phai_ui::menu::menu_bar(hwnd, menus, chosen(&me));");
    }
    if !f.toolbar.is_empty() {
        let tools = f.toolbar.iter().filter(|t| !t.separator).map(|t| format!("phai_ui::menu::Tool {{ id: {}, label: t({}), glyph: {}, toggle: {} }}", lit(&t.id), lit(&t.label), glyph_code(Some(&t.glyph)), t.toggle)).collect::<Vec<_>>().join(", ");
        let _ = writeln!(w, "        let toolbar = phai_ui::menu::toolbar(hwnd, area, vec![{tools}], {TOOLBAR_HEIGHT}, chosen(&me));");
        if os {
            // on Linux a button down or greyed from the start, as Windows' writer has it
            for t in f.toolbar.iter().filter(|t| !t.separator) {
                if t.toggle && t.checked {
                    let _ = writeln!(w, "        phai_ui::menu::set_item_checked(hwnd, {}, true);", lit(&t.id));
                }
                if t.disabled {
                    let _ = writeln!(w, "        phai_ui::menu::set_item_enabled(hwnd, {}, false);", lit(&t.id));
                }
            }
        }
    }
    // Timers tick into the program once it is there.
    for c in shown.iter().filter(|c| c.kind == Kind::Timer) {
        let tick = c.handler().map(|h| format!("call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui))")).unwrap_or_else(|| "|| {}".to_string());
        let _ = writeln!(w, "        let {} = form::timer({}, {}, {tick});", c.id, c.value.unwrap_or(1000).max(1), c.enabled != Some(false));
    }
    let _ = writeln!(w, "        let ui = {ui} {{");
    let _ = writeln!(w, "            hwnd,");
    let _ = writeln!(w, "            area,");
    if !f.toolbar.is_empty() {
        let _ = writeln!(w, "            toolbar,");
    }
    for c in &shown {
        if c.kind == Kind::Timer || (os && matches!(c.kind, Kind::OpenFile | Kind::SaveFile | Kind::FolderDialog)) {
            let _ = writeln!(w, "            {},", c.id);
        } else {
            let _ = writeln!(w, "            {}: phai_ui::ctl::{}({}),", c.id, crate::codegen::ctl_type(c.kind), c.id);
        }
    }
    for c in bound(f) {
        let _ = writeln!(w, "            {}_data: phai_ui::data::Binding::new({}),", c.id, lit(&binding_name(f, c)));
    }
    let _ = writeln!(w, "        }};");
    // The controls' methods.
    for c in &shown {
        if c.kind == Kind::Timer || (os && matches!(c.kind, Kind::OpenFile | Kind::SaveFile | Kind::FolderDialog)) {
            continue;
        }
        // Save or Reload for a bound grid, then the button's own method.
        let bound_button = if let Some((grid, what)) = c.bind_action.as_deref().and_then(|a| a.split_once(':')).filter(|(g, _)| f.control.iter().any(|x| x.id == *g && x.kind == Kind::Grid && x.bind.is_some())) {
            let run = if what == "save" { format!("ui.save_{grid}().map(|_| ())") } else { format!("ui.reload_{grid}()") };
            let after = c.handler().map(|h| format!(" e.{h}(ui);")).unwrap_or_default();
            let _ = writeln!(w, "        form::on(ui.{}.hwnd(), \"click\", call(&me, |e: &mut E, ui: &{ui}| {{ if let Err(m) = {run} {{ phai_ui::win::message(&m); }}{after} }}));", c.id);
            true
        } else {
            false
        };
        if let (Some(h), Some(on), false) = (c.handler(), own_event(c), bound_button) {
            if c.kind == Kind::Link {
                let _ = writeln!(w, "        form::on_link(ui.{}.hwnd(), call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui)));", c.id);
            } else {
                let _ = writeln!(w, "        form::on(ui.{}.hwnd(), {}, call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui)));", c.id, lit(on));
            }
        }
        for (e, h) in &c.events {
            let Some(spec) = ev::find(c.kind, e) else { continue };
            // phai-ui-os's own: a grid's row chosen (SelectionChanged) and its page asked for (PageChanged)
            if let Some(own) = os_event(c.kind, e).filter(|_| os) {
                let _ = writeln!(w, "        form::on(ui.{}.hwnd(), {}, call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui)));", c.id, lit(own));
                continue;
            }
            let Some(browser) = hook_event(e) else { continue };
            // phai-ui-os hears clicks, choices and typing (step ล1), a row of a list, grid or tree, or a text box,
            // double-clicked (a build's line in Output), and a key pressed on a control (KeyDown: Search's arrows in
            // its box); a key's going up, a letter's KeyPress and the mouse come later
            let rows = matches!(c.kind, Kind::List | Kind::ListBox | Kind::CheckedList | Kind::Grid | Kind::Tree | Kind::Edit | Kind::Textarea);
            let keyed = browser == "keydown" && matches!(spec.args, Args::Key);
            if os && !keyed && !(matches!(spec.args, Args::None) && (matches!(browser, "click" | "change" | "input") || (browser == "dblclick" && rows))) {
                continue;
            }
            if !matches!(spec.source, Source::Hook(_) | Source::Command(_)) && e != "text_changed" {
                continue;
            }
            match spec.args {
                Args::None => {
                    let _ = writeln!(w, "        form::on(ui.{}.hwnd(), {}, call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui)));", c.id, lit(browser));
                }
                Args::Key => {
                    let _ = writeln!(w, "        form::on_key(ui.{}.hwnd(), {}, call_with(&me, |e: &mut E, ui: &{ui}, a: &phai_ui::events::KeyEventArgs| e.{h}(ui, a)));", c.id, lit(browser));
                }
                Args::KeyPress => {
                    let _ = writeln!(w, "        form::on_key_press(ui.{}.hwnd(), call_with(&me, |e: &mut E, ui: &{ui}, a: &phai_ui::events::KeyPressEventArgs| e.{h}(ui, a)));", c.id);
                }
                Args::Mouse if e == "mouse_wheel" => {
                    let _ = writeln!(w, "        form::on_wheel(ui.{}.hwnd(), call_with(&me, |e: &mut E, ui: &{ui}, a: &phai_ui::events::MouseEventArgs| e.{h}(ui, a)));", c.id);
                }
                Args::Paint => {
                    let _ = writeln!(w, "        phai_ui::paint::on_paint(ui.{}.hwnd(), call_with(&me, |e: &mut E, ui: &{ui}, a: &phai_ui::paint::PaintEventArgs| e.{h}(ui, a)));", c.id);
                }
                Args::Mouse => {
                    let _ = writeln!(w, "        form::on_mouse(ui.{}.hwnd(), {}, call_with(&me, |e: &mut E, ui: &{ui}, a: &phai_ui::events::MouseEventArgs| e.{h}(ui, a)));", c.id, lit(browser));
                }
                Args::Point => {
                    let _ = writeln!(w, "        form::on(ui.{0}.hwnd(), {1}, call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui, &phai_ui::chart::point_args(ui.{0}.hwnd()))));", c.id, lit(browser));
                }
                Args::Item if c.kind == Kind::Chart => {
                    let _ = writeln!(w, "        form::on(ui.{0}.hwnd(), {1}, call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui, &phai_ui::chart::series_args(ui.{0}.hwnd()))));", c.id, lit(browser));
                }
                _ => {}
            }
        }
    }
    // Context menus: a right-click (a long press on a phone) on the control that has one.
    for c in shown.iter().filter(|c| c.kind != Kind::ContextMenu) {
        let Some(menu) = c.context_menu.as_ref().and_then(|m| f.control.iter().find(|x| x.kind == Kind::ContextMenu && &x.id == m)) else { continue };
        let items = items_code(&menu.context_items());
        let opening = menu.events.get("opening").map(|h| format!("call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui))")).unwrap_or_else(|| "|| {}".to_string());
        let _ = writeln!(w, "        phai_ui::menu::context_menu(hwnd, ui.{}.hwnd(), {items}, {opening}, chosen(&me));", c.id);
    }
    let _ = writeln!(w, "        let host = Rc::new(RefCell::new(Host {{ ui, events }}));");
    let _ = writeln!(w, "        let _ = me.set(Rc::downgrade(&host));");
    if os {
        // a button's DialogResult closes its window with it; Enter and Escape click the form's AcceptButton and
        // CancelButton, as on Windows
        for c in shown.iter().filter(|c| c.kind == Kind::Button) {
            if let Some(r) = c.word("dialog_result").filter(|r| *r != "none" && !r.is_empty()) {
                let answer = r[..1].to_uppercase() + &r[1..];
                let _ = writeln!(w, "        form::set_dialog_result(host.borrow().ui.{}.hwnd(), form::DialogResult::{answer});", c.id);
            }
        }
        let button = |which: &str| {
            f.form.word(which).filter(|b| shown.iter().any(|c| c.kind == Kind::Button && c.id == *b)).map(|b| format!("Some(host.borrow().ui.{b}.hwnd())")).unwrap_or_else(|| "None".to_string())
        };
        let (accept, cancel) = (button("accept_button"), button("cancel_button"));
        if accept != "None" || cancel != "None" {
            let _ = writeln!(w, "        form::set_default_buttons(hwnd, {accept}, {cancel});");
        }
    }
    if os {
        // work other threads hand the window (begin_invoke): run with the program and its controls, or given
        // back while one of the program's methods has them
        let _ = writeln!(w, "        {{");
        let _ = writeln!(w, "            let me = me.clone();");
        let _ = writeln!(w, "            phai_ui::invoke::serve(hwnd, move |work: phai_ui::invoke::Work| {{");
        let _ = writeln!(w, "                let Some(h) = me.get().and_then(|w| w.upgrade()) else {{ return None }};");
        let _ = writeln!(w, "                let Ok(mut h) = h.try_borrow_mut() else {{ return Some(work) }};");
        let _ = writeln!(w, "                let Host {{ ui, events }} = &mut *h;");
        let _ = writeln!(w, "                work(events, ui);");
        let _ = writeln!(w, "                None");
        let _ = writeln!(w, "            }});");
        let _ = writeln!(w, "        }}");
    }
    let _ = writeln!(w, "        {{");
    let _ = writeln!(w, "            let mut h = host.borrow_mut();");
    let _ = writeln!(w, "            let Host {{ ui, events }} = &mut *h;");
    for c in bound(f) {
        let _ = writeln!(w, "            let _ = ui.reload_{}();", c.id);
    }
    let _ = writeln!(w, "            events.loaded(ui);");
    let _ = writeln!(w, "        }}");
    if let Some(h) = f.form.events.get("app_command") {
        let _ = writeln!(w, "        form::on_app_command(hwnd, call_with(&me, |e: &mut E, ui: &{ui}, a: &phai_ui::events::AppCommandEventArgs| e.{h}(ui, a)));");
    }
    if let Some(h) = f.form.events.get("shown") {
        let _ = writeln!(w, "        let mut shown = call(&me, |e: &mut E, ui: &{ui}| e.{h}(ui));");
        let _ = writeln!(w, "        form::after_shown(move || shown());");
    }
    if os {
        let _ = writeln!(w, "        (hwnd, host)");
    } else {
        let _ = writeln!(w, "        // The page keeps the window's program as long as it is open.");
        let _ = writeln!(w, "        std::mem::forget(host);");
        let _ = writeln!(w, "        hwnd");
    }
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w, "}}");
    o
}

/// What a Windows form's `<Form>Ui` has beyond the web's, written for Linux the same: its title, a menu item's
/// words, the words again in another language, a tab control shown or hidden with its pages, work handed to
/// the window from another thread.
fn os_methods(w: &mut String, f: &FormFile, ui: &str, events: &str, shown: &[&Control], has_items: bool) {
    let _ = writeln!(w, "    /// The words in the window's title bar.");
    let _ = writeln!(w, "    pub fn title(&self) -> String {{");
    let _ = writeln!(w, "        form::title(self.hwnd)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    let _ = writeln!(w, "    /// Changes the words in the window's title bar.");
    let _ = writeln!(w, "    pub fn set_title(&self, s: &str) {{");
    let _ = writeln!(w, "        form::set_title(self.hwnd, s)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    if has_items {
        let _ = writeln!(w, "    /// Changes the words of menu item (and toolbar button) `item`.");
        let _ = writeln!(w, "    pub fn set_item_text(&self, item: &str, text: &str) {{");
        let _ = writeln!(w, "        phai_ui::menu::set_item_text(self.hwnd, item, text)");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].");
    let _ = writeln!(w, "    pub fn invoker(&self) -> phai_ui::invoke::Invoker {{");
    let _ = writeln!(w, "        phai_ui::invoke::Invoker::new(self.hwnd)");
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    for (name, wait, doc) in [("begin_invoke", false, "From any thread: `f` runs on the window's thread with the program and the controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone."), ("invoke", true, "As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.")] {
        let _ = writeln!(w, "    /// {doc}");
        let ret = if wait { "" } else { " -> bool" };
        let _ = writeln!(w, "    pub fn {name}<E: {events} + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &{ui}) + Send + 'static){ret} {{");
        let _ = writeln!(w, "        inv.{}(Box::new(move |e, ui| {{", if wait { "send" } else { "post" });
        let _ = writeln!(w, "            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<{ui}>()) {{");
        let _ = writeln!(w, "                f(e, ui);");
        let _ = writeln!(w, "            }}");
        let _ = writeln!(w, "        }}))");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the");
    let _ = writeln!(w, "    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).");
    let _ = writeln!(w, "    pub fn relabel(&self) {{");
    let _ = writeln!(w, "        form::set_title(self.hwnd, t({}));", lit(&f.form.title));
    for c in shown {
        let text = c.text.as_deref().unwrap_or("");
        match c.kind {
            Kind::Tabs => {
                let names = c.tabs.iter().map(|s| format!("t({})", lit(s))).collect::<Vec<_>>().join(", ");
                let _ = writeln!(w, "        form::set_tab_names(self.{}.hwnd(), &[{names}]);", c.id);
            }
            Kind::Label | Kind::Link | Kind::Button | Kind::Checkbox | Kind::Radio | Kind::Group | Kind::Statusbar if !text.is_empty() => {
                let _ = writeln!(w, "        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.{}.hwnd()), t({}));", c.id, lit(text));
            }
            _ => {}
        }
        if let Some(p) = c.word("placeholder").filter(|s| !s.is_empty()) {
            let _ = writeln!(w, "        form::set_placeholder(self.{}.hwnd(), t({}));", c.id, lit(p));
        }
    }
    let _ = writeln!(w, "    }}");
    let _ = writeln!(w);
    for c in shown.iter().filter(|c| c.kind == Kind::Tabs) {
        let _ = writeln!(w, "    /// {} and its chosen page shown - or it and every page of it hidden.", c.id);
        let _ = writeln!(w, "    pub fn show_tabs_{}(&self, on: bool) {{", c.id);
        let _ = writeln!(w, "        phai_ui::ctl::Control::set_visible(self.{}, on)", c.id);
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w);
    }
}

/// A selector of the theme's (`button.primary:hover`, `edit, combo`) as the browser's.
fn selector(s: &str) -> String {
    s.split(',')
        .map(|one| {
            let one = one.trim();
            if one.starts_with(":root") {
                return one.to_string();
            }
            // The kind first, then classes, an id and states.
            let end = one.find(['.', '#', ':']).unwrap_or(one.len());
            let (kind, rest) = one.split_at(end);
            let rest = rest.replace(":pressed", ":active").replace(":selected", ".selected").replace(":checked", ":has(input:checked)").replace(":disabled", ".disabled");
            let rest = rest.replace(":focus", ":focus-within");
            match kind {
                "" | "*" => format!(".phai{rest}"),
                "window" => format!(".phai-window{rest}"),
                k => format!(".phai-{k}{rest}"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A theme's declarations as the browser's: a border its width says, sizes in pixels, what only
/// Windows draws left out.
fn declarations(kind: &str, body: &str) -> String {
    let mut out = Vec::new();
    for d in body.split(';') {
        let Some((p, v)) = d.split_once(':') else { continue };
        let (p, v) = (p.trim(), v.trim());
        match p {
            "icon-color" => continue,
            // On Windows the tick's colour; a browser's check box takes the colour it is filled with.
            "accent-color" if matches!(kind, "checkbox" | "radio") => continue,
            "background" | "background-color" if matches!(kind, "checkbox" | "radio") => {
                out.push(format!("--phai-check: {v}"));
                continue;
            }
            // a grove's picture: covering the window, behind the controls
            "background" | "background-image" if v.starts_with("url(\"grove-") => {
                out.push(format!("background-image: {v}"));
                out.push("background-size: cover".to_string());
                out.push("background-position: center".to_string());
                continue;
            }
            "border-width" | "border-radius" => {
                let v = if v.chars().all(|c| c.is_ascii_digit()) { format!("{v}px") } else { v.to_string() };
                if p == "border-width" {
                    out.push("border-style: solid".to_string());
                }
                out.push(format!("{p}: {v}"));
                continue;
            }
            _ => {}
        }
        if p.starts_with("--") || !p.is_empty() {
            out.push(format!("{p}: {v}"));
        }
    }
    out.join("; ")
}

/// A theme file (with its `@import "phai:light"`) as the page's CSS.
/// The page's CSS for the forms' grids, as the Windows grid draws them: every other row's
/// colour, the headings' colours, each column's alignment, hidden columns left out.
pub fn grids_css(forms: &[&FormFile]) -> String {
    let mut out = String::new();
    for c in forms.iter().flat_map(|f| f.control.iter()).filter(|c| c.kind == Kind::Grid) {
        let id = &c.id;
        let colour = |name: &str| c.word(name).filter(|v| phai_ui::theme::parse_color(v).is_some()).map(str::to_string);
        if let Some(v) = colour("alternate_row_color") {
            out += &format!("#{id} tbody tr:nth-child(even) td {{ background: {v}; }}\n");
        }
        if let Some(v) = colour("header_back_color") {
            out += &format!("#{id} th {{ background: {v}; }}\n");
        }
        if let Some(v) = colour("header_fore_color") {
            out += &format!("#{id} th {{ color: {v}; }}\n");
        }
        if c.int("row_height").is_some_and(|h| h > 0) {
            out += &format!("#{id} td {{ height: {}px; }}\n", c.int("row_height").unwrap_or(0));
        }
        for (i, p) in c.column_props.iter().enumerate().filter(|(i, _)| *i < c.columns.len()) {
            let n = i + 1;
            if p.visible == Some(false) {
                out += &format!("#{id} th:nth-child({n}), #{id} td:nth-child({n}) {{ display: none; }}\n");
            }
            if let Some(a) = p.align.as_deref().filter(|a| matches!(*a, "center" | "right")) {
                out += &format!("#{id} th:nth-child({n}), #{id} td:nth-child({n}) {{ text-align: {a}; }}\n");
            }
        }
    }
    out
}

/// The groves a sheet draws (`grove(...)` in a `background`), each as written, read with the
/// theme's variables (`grove(var(--accent))`), and the name of the picture the page takes it from.
fn groves_in(text: &str, theme: &str) -> Vec<(String, phai_ui::theme::Grove, String)> {
    let t = phai_ui::theme::Theme::parse(theme).ok();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = text[from..].find("grove(").map(|i| from + i) {
        // its closing bracket, brackets inside it counted
        let mut depth = 0;
        let mut end = None;
        for (k, ch) in text[i..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i + k + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        let written = &text[i..end];
        let mut read = written.to_string();
        while let Some(v) = read.find("var(") {
            let close = read[v..].find(')').map(|c| v + c + 1).unwrap_or(read.len());
            let name = read[v + 4..close - 1].split(',').next().unwrap_or("").trim().to_string();
            let colour = t.as_ref().and_then(|t| t.var_color(&name)).map(|c| c.hex()).unwrap_or_default();
            read.replace_range(v..close, &colour);
        }
        if let Some(g) = phai_ui::theme::Grove::parse(&read) {
            let name = format!("grove-{}-{}-{}", g.color.hex().trim_start_matches('#'), g.layers, (g.speed * 100.0).round() as i32);
            out.push((written.to_string(), g, name));
        }
        from = end;
    }
    out
}

/// The pictures the page's CSS takes (a window's grove: swaying, and still for a person who asks
/// for less movement), to be written beside the page: (file name, its words).
pub fn theme_files(theme: &str) -> Vec<(String, String)> {
    let text = phai_ui::theme::flatten(theme, &|_| Err(String::new())).unwrap_or_else(|_| theme.to_string());
    let mut out: Vec<(String, String)> = Vec::new();
    for (_, g, name) in groves_in(&text, theme) {
        if !out.iter().any(|(n, _)| *n == format!("{name}.svg")) {
            out.push((format!("{name}.svg"), g.svg_moving()));
            out.push((format!("{name}-still.svg"), g.svg()));
        }
    }
    out
}

/// Phai's glass in 3D for a page whose theme draws a grove (lifted from phai-os's glass.js).
pub const GLASS_JS: &str = include_str!("glass.js");

/// For a page whose theme draws a grove behind its main window: the WebGL grove (the theme's
/// colour, depths and speed), with the lens and rim light at every frosted control - put before
/// `</body>`. Without WebGL or JavaScript the page keeps the grove's SVG picture. None: no grove.
pub fn grove_script(theme: &str) -> Option<String> {
    let text = phai_ui::theme::flatten(theme, &|_| Err(String::new())).unwrap_or_else(|_| theme.to_string());
    // the grove the window's own rule draws (as Windows and Phai OS read it)
    let g = phai_ui::theme::Theme::parse_with(&text, &|_| Err(String::new())).ok().and_then(|t| t.style(&phai_ui::theme::Query::kind("window")).backdrop).or_else(|| groves_in(&text, theme).first().map(|g| g.1))?;
    let c = |v: u8| format!("{:.3}", v as f32 / 255.0);
    Some(format!(
        "<style>#glass3d {{ position: fixed; inset: 0; width: 100%; height: 100%; z-index: -1; }} .phai-gl .phai-main.phai-window {{ background: transparent !important; }}</style>\n<script>window.PHAI_GROVE = {{ c: [{}, {}, {}], layers: {}, speed: {} }};\n{}</script>",
        c(g.color.r),
        c(g.color.g),
        c(g.color.b),
        g.layers,
        g.speed,
        GLASS_JS.replace("</script", "<\\/script")
    ))
}

pub fn theme_css(theme: &str) -> String {
    // Phai's own sheets put in place (phai:light, phai:dark, the gallery's phai:ocean...); a
    // project's files are put in before (Studio's web build: `phai_theme::flatten` with the files).
    let mut text = phai_ui::theme::flatten(theme, &|_| Err(String::new())).unwrap_or_else(|_| theme.to_string());
    // What Phai's reader works out and a browser does not: the brand's scale, each intent's shades,
    // in every mode the theme holds.
    if let Ok(t) = phai_ui::theme::Theme::parse(theme) {
        text.push('\n');
        text.push_str(&t.worked_out_css());
    }
    // Comments out.
    let mut clean = String::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("/*") {
        clean.push_str(&rest[..i]);
        rest = rest[i + 2..].find("*/").map(|j| &rest[i + 2 + j + 2..]).unwrap_or("");
    }
    clean.push_str(rest);
    // a grove behind a window: the picture written beside the page ([`theme_files`])
    let mut clean = clean;
    for (written, _, name) in groves_in(&clean.clone(), theme) {
        clean = clean.replacen(&written, &format!("url(\"{name}.svg\")"), 1);
    }
    // a rule for every intent written out (`button.intent` is button.primary, button.danger...)
    let clean = phai_ui::theme::expand_intents(&clean);
    let mut out = String::new();
    for rule in clean.split('}') {
        let Some((sel, body)) = rule.split_once('{') else { continue };
        let sel = sel.trim();
        if sel.is_empty() || sel.starts_with('@') {
            continue;
        }
        let first_kind = sel.split(',').next().unwrap_or("").trim();
        let kind = &first_kind[..first_kind.find(['.', '#', ':']).unwrap_or(first_kind.len())];
        let _ = writeln!(out, "{} {{ {} }}", selector(sel), declarations(kind, body));
        // a grove: still for a person who asks for less movement
        if let Some(i) = body.find("url(\"grove-") {
            let name = &body[i + 5..body[i..].find(".svg").map(|e| i + e).unwrap_or(i + 5)];
            let _ = writeln!(out, "@media (prefers-reduced-motion: reduce) {{ {} {{ background-image: url(\"{name}-still.svg\") }} }}", selector(sel));
        }
    }
    // a theme that follows the computer: the browser asks for its dark or high-contrast mode
    if let Ok(t) = phai_ui::theme::Theme::parse(theme) {
        out.push_str(&t.computer_css());
    }
    out
}

/// How every control sits on the page, before the theme colours it.
pub const BASE_CSS: &str = r#"
* { box-sizing: border-box; }
html, body { margin: 0; height: 100%; overflow: hidden; }
body { font: 12px/1.3 "Segoe UI", "Leelawadee UI", "Noto Sans Thai", system-ui, sans-serif; -webkit-text-size-adjust: 100%; }
.phai-window { display: flex; flex-direction: column; background: var(--surface, #fff); color: var(--text, #1b1b1b); }
.phai-main { position: fixed; inset: 0; }
.phai-titlebar { flex: none; display: flex; align-items: center; gap: 8px; height: 40px; padding: 0 12px; padding-top: env(safe-area-inset-top); font-size: 14px; font-weight: 600; border-bottom: 1px solid var(--rule, #e5e5e5); }
.phai-titlebar span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.phai-close { border: 0; background: transparent; font-size: 16px; width: 32px; height: 32px; border-radius: 4px; color: inherit; cursor: pointer; }
.phai-close:hover { background: var(--accent-tint, #e7f3ef); }
.phai-body { flex: 1; position: relative; overflow: auto; }
.phai-area { position: relative; }
.phai-shade { position: fixed; inset: 0; display: flex; align-items: center; justify-content: center; background: rgba(0, 0, 0, 0.3); }
.phai-dialog { position: relative; border-radius: 8px; overflow: hidden; box-shadow: 0 8px 32px rgba(0, 0, 0, 0.3); }
.phai { position: absolute; z-index: 1; margin: 0; font: inherit; color: inherit; }
.phai-group, .phai-panel, .phai-k-tabs, .phai-k-flow, .phai-k-table { z-index: 0; }
.phai-label { display: flex; align-items: center; white-space: nowrap; overflow: hidden; }
.phai-button { border: 1px solid; cursor: pointer; padding: 0 8px; }
.phai-edit, .phai-combo, .phai-date, .phai-calendar, .phai-list { border: 1px solid; padding: 0 6px; outline: none; }
textarea.phai-edit { padding: 4px 6px; resize: none; }
.phai-checkbox, .phai-radio { display: flex; align-items: center; gap: 6px; background: transparent !important; border: 0 !important; cursor: pointer; }
.phai-checkbox input, .phai-radio input { margin: 0; width: 15px; height: 15px; accent-color: var(--phai-check, var(--accent, #12855f)); }
.phai-group { border: 1px solid; padding: 0 8px; pointer-events: none; }
.phai-group legend { padding: 0 4px; }
.phai-panel { border: 0; }
.phai-slider { accent-color: var(--accent, #12855f); }
.phai-progress { appearance: none; -webkit-appearance: none; border: 0; overflow: hidden; }
.phai-progress::-webkit-progress-bar { background: transparent; }
.phai-progress::-webkit-progress-value { background: var(--accent, #12855f); }
.phai-progress::-moz-progress-bar { background: var(--accent, #12855f); }
.phai-statusbar { display: flex; align-items: center; gap: 16px; padding: 0 12px; padding-bottom: env(safe-area-inset-bottom); border-top: 1px solid; }
.phai-link { display: flex; align-items: center; color: var(--accent, #12855f); }
.phai-picture { object-fit: contain; }
/* PhoneLayout = stack: on a screen narrower than the form, one control under another, as wide as
   the screen, in the order they read; big enough for a finger. */
.phai-area.phai-stacked { display: flex; flex-direction: column; gap: 10px; padding: 12px 12px calc(12px + env(safe-area-inset-bottom)); min-height: 100%; }
.phai-stacked > .phai { position: relative !important; inset: auto !important; width: auto !important; flex: none; }
.phai-stacked > .phai-button, .phai-stacked > .phai-edit, .phai-stacked > .phai-combo, .phai-stacked > .phai-date, .phai-stacked > .phai-checkbox, .phai-stacked > .phai-radio { min-height: 44px; font-size: 16px; }
.phai-stacked > textarea.phai-edit, .phai-stacked > .phai-k-list, .phai-stacked > .phai-k-grid, .phai-stacked > .phai-k-listbox { min-height: 180px; }
.phai-stacked > .phai-label { height: auto !important; white-space: normal; margin-bottom: -6px; }
.phai-stacked > .phai-group { height: auto !important; border-width: 0 0 1px; padding: 0; margin-top: 6px; }
.phai-stacked > .phai-panel:empty, .phai-stacked > .phai-k-flow:empty { display: none; }
.phai-stacked > .phai-statusbar { margin: auto -12px calc(-12px - env(safe-area-inset-bottom)); }
.phai-stacked > .phai-toolbar { position: relative !important; inset: auto !important; order: -2000000000; flex: none; margin: -12px -12px 0; }
.phai-stacked .phai-checkbox input, .phai-stacked .phai-radio input { width: 22px; height: 22px; }
/* "ติดตั้งแอปนี้" (phai-web's install.rs): a panel.card with a label.heading and buttons primary and
   quiet - the theme draws them; here only where it sits, along the bottom, over the page. */
.phai-install { position: fixed; z-index: 1000; left: 12px; right: 12px; bottom: calc(12px + env(safe-area-inset-bottom)); max-width: 560px; margin: 0 auto; display: flex; align-items: center; gap: 12px; padding: 12px 14px; background: var(--surface, #fff); color: var(--text, #1b1b1b); border: 1px solid var(--rule, #e5e5e5); border-radius: var(--radius-l, 12px); box-shadow: 0 8px 28px rgba(0, 0, 0, .18); animation: phai-install-in var(--motion-normal, 200ms) ease-out; }
.phai-install .phai { position: static; }
.phai-install-icon { width: 44px; height: 44px; border-radius: 10px; flex: none; }
.phai-install-words { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
.phai-install-words .heading { font-weight: 600; }
.phai-install-steps { display: flex; flex-wrap: wrap; gap: 4px 14px; }
.phai-install-step { display: inline-flex; align-items: center; gap: 4px; }
.phai-install-step svg { flex: none; color: var(--accent, #12855f); }
.phai-install-buttons { display: flex; gap: 8px; flex: none; }
.phai-install .phai-button { min-height: 36px; padding: 0 14px; border-radius: var(--radius-m, 8px); }
@media (max-width: 420px) { .phai-install { flex-wrap: wrap; } .phai-install-buttons { width: 100%; justify-content: flex-end; } }
@media (prefers-reduced-motion: reduce) { .phai-install { animation: none; } }
@keyframes phai-install-in { from { transform: translateY(16px); opacity: 0; } }
.phai-k-list, .phai-k-grid { overflow: auto; padding: 0; }
.phai-k-list table, .phai-k-grid table { border-collapse: collapse; width: 100%; }
.phai-k-list th, .phai-k-grid th { position: sticky; top: 0; text-align: left; font-weight: 400; padding: 3px 6px; background: var(--surface, #fff); border-bottom: 1px solid var(--rule, #e5e5e5); }
.phai-k-list td, .phai-k-grid td { padding: 3px 6px; white-space: nowrap; }
.phai-k-grid td { border: 1px solid var(--rule, #e5e5e5); }
.phai-k-list tr.selected, .phai-k-grid tr.selected { background: var(--accent-tint, #e7f3ef); }
/* A grid's paging bar (PageSize): held under the rows while they scroll; its buttons take the
   theme's button.pager, pager-page, pager-current and pager-gap. */
.phai-pager { position: sticky; bottom: 0; left: 0; display: flex; align-items: center; flex-wrap: wrap; gap: 4px; padding: 5px 6px; background: var(--surface, #fff); border-top: 1px solid var(--rule, #e5e5e5); }
.phai-pager .phai-button { position: static; flex: none; min-width: 34px; height: 28px; padding: 0 8px; cursor: pointer; }
.phai-pager .phai-button.disabled { cursor: default; }
.phai-pager-info { flex: none; margin-left: 6px; white-space: nowrap; }
.phai-pager-label { flex: 0 1 auto; min-width: 0; margin-left: auto; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--muted, #5f5f5f); }
.phai-pager .phai-combo { position: static; width: auto; height: 28px; }
@media (max-width: 520px) { .phai-pager-label { display: none; } }
.phai-k-tabs { display: flex; align-items: flex-end; gap: 2px; border-bottom: 1px solid var(--rule, #e5e5e5); }
.phai-tab { border: 0; background: transparent; padding: 6px 12px; font: inherit; color: var(--muted, #5f5f5f); border-bottom: 2px solid transparent; cursor: pointer; }
.phai-tab.selected { color: var(--text, #1b1b1b); border-bottom-color: var(--accent, #12855f); }
.phai-k-listbox, .phai-k-checkedlist { padding: 0; }
.phai-menubar { flex: none; display: flex; align-items: stretch; gap: 2px; padding: 0 4px; height: 28px; overflow-x: auto; scrollbar-width: none; border-bottom: 1px solid var(--rule, #e5e5e5); }
.phai-menu-top { border: 0; background: transparent; color: inherit; font: inherit; padding: 0 10px; border-radius: 4px; cursor: pointer; white-space: nowrap; }
.phai-menu-top:hover, .phai-menu-top.open { background: var(--accent-tint, #e7f3ef); }
.phai-menu-state { display: none; }
.phai-dropdown { position: fixed; z-index: 100; min-width: 180px; max-width: calc(100vw - 8px); max-height: calc(100dvh - 8px); overflow-y: auto; padding: 4px; background: var(--surface, #fff); color: var(--text, #1b1b1b); border: 1px solid var(--border, #d4d4d4); border-radius: 6px; box-shadow: 0 6px 20px rgba(0, 0, 0, 0.18); font-size: 12px; }
.phai-menu-item { display: flex; align-items: center; gap: 8px; min-height: 28px; padding: 0 10px 0 4px; border-radius: 4px; cursor: pointer; white-space: nowrap; }
.phai-menu-item:hover { background: var(--accent-tint, #e7f3ef); }
.phai-menu-item.disabled { color: var(--disabled-text, #a0a0a0); pointer-events: none; }
.phai-menu-mark { width: 18px; text-align: center; flex: none; }
.phai-menu-item.checked .phai-menu-mark::before { content: "\2713"; }
.phai-menu-item.checked .phai-menu-mark.phai-glyph { font-size: 0; }
.phai-menu-item.checked .phai-menu-mark.phai-glyph::before { font-size: 12px; font-family: system-ui, sans-serif; }
.phai-menu-label { flex: 1; }
.phai-menu-key { color: var(--muted, #5f5f5f); padding-left: 16px; }
.phai-menu-sep { height: 1px; margin: 4px 6px; background: var(--rule, #e5e5e5); }
.phai-glyph { font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets"; font-size: 15px; line-height: 1; }
.phai-toolbar { position: absolute; z-index: 2; display: flex; align-items: center; gap: 2px; padding: 0 4px; overflow-x: auto; scrollbar-width: none; border-bottom: 1px solid var(--rule, #e5e5e5); }
.phai-tool { display: flex; align-items: center; gap: 6px; height: 28px; padding: 0 8px; border: 1px solid transparent; border-radius: 4px; background: transparent; color: inherit; font: inherit; cursor: pointer; white-space: nowrap; }
.phai-tool:hover { background: var(--accent-tint, #e7f3ef); }
.phai-tool .phai-glyph { color: var(--icon, #3c3c3c); }
.phai-tool.checked { background: var(--accent-tint-pressed, #d0e7df); border-color: var(--accent, #12855f); }
.phai-tool.disabled { color: var(--disabled-text, #a0a0a0); pointer-events: none; }
.phai-k-tree { overflow: auto; border: 1px solid; padding: 2px 0; outline: none; }
.phai-k-tree ul { list-style: none; margin: 0; padding: 0; }
.phai-k-tree ul ul { padding-left: 16px; }
.phai-node { display: flex; align-items: center; gap: 2px; min-height: 22px; padding: 0 6px 0 2px; white-space: nowrap; cursor: default; }
.phai-twist { width: 16px; flex: none; text-align: center; font-size: 10px; color: var(--muted, #5f5f5f); cursor: pointer; }
.phai-k-tree li.open > .phai-node .phai-twist::before { content: "BE"; }
.phai-k-tree li.closed > .phai-node .phai-twist::before { content: "B8"; }
.phai-k-tree li.closed > ul { display: none; }
.phai-k-tree li.selected > .phai-node { background: var(--accent-tint, #e7f3ef); }
.phai-k-tree:focus li.selected > .phai-node { background: var(--accent, #12855f); color: #fff; }
.phai-stacked > .phai-k-tree { min-height: 180px; }
@media (pointer: coarse) { .phai-node { min-height: 36px; font-size: 15px; } }
@media (pointer: coarse) { .phai-edit, .phai-combo, .phai-date { font-size: 16px; } .phai-menu-item { min-height: 40px; font-size: 15px; } .phai-menubar { height: 36px; } }
"#;

/// The page's first lines when it offers to be installed (`install`): the browser's word that it
/// can be (`beforeinstallprompt`, Chrome, Edge, Android) may come before the program has started,
/// so it is kept for phai-web's `install` (`window.phaiInstall`) and told again as `phai-install`;
/// the browser's own little bar is kept away, ours is shown instead (phai-web's install.rs).
pub const INSTALL_JS: &str = r#"<script>
window.phaiInstall = null;
addEventListener("beforeinstallprompt", function (e) { e.preventDefault(); window.phaiInstall = e; dispatchEvent(new Event("phai-install")); });
</script>"#;

/// The page: the window's title, the theme, the program started.
/// `version` names this build on the program's files, so a browser never pairs a new page with
/// an old program it kept. `install`: whether it offers to be installed ("ติดตั้งแอปนี้"; the
/// project's `[package.metadata.phai-web] install = "off"` turns it off).
pub fn index_html(title: &str, package: &str, theme: &str, color: &str, version: &str, install: bool) -> String {
    let install = if install { INSTALL_JS.to_string() } else { "<meta name=\"phai-install\" content=\"off\">".to_string() };
    format!(
        r#"<!doctype html>
<html lang="th">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="theme-color" content="{color}">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="mobile-web-app-capable" content="yes">
<title>{title}</title>
<link rel="manifest" href="manifest.webmanifest">
<link rel="icon" href="icon-192.png">
<link rel="apple-touch-icon" href="icon-192.png">
{install}
<style>{BASE_CSS}
{theme}</style>
</head>
<body>
<script type="module">
import start from "./pkg/{package}.js?v={version}";
start({{ module_or_path: "./pkg/{package}_bg.wasm?v={version}" }});
if ("serviceWorker" in navigator) {{
  navigator.serviceWorker.register("sw.js");
}}
</script>
</body>
</html>
"#,
        title = html_escape(title),
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `s` as a JSON string.
fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// What a phone reads to install the page as an app. `short` is the name under its icon (the
/// first 12 letters of `name` when empty); `orientation` any, portrait or landscape.
pub fn manifest(name: &str, short: &str, color: &str, background: &str, orientation: &str) -> String {
    let short = json_str(&if short.trim().is_empty() { name.chars().take(12).collect::<String>() } else { short.trim().to_string() });
    let orientation = json_str(match orientation.trim() {
        "portrait" | "landscape" => orientation.trim(),
        _ => "any",
    });
    let (name, color, background) = (json_str(name), json_str(color), json_str(background));
    format!(
        r#"{{
  "name": {name},
  "short_name": {short},
  "start_url": ".",
  "scope": ".",
  "display": "standalone",
  "orientation": {orientation},
  "background_color": {background},
  "theme_color": {color},
  "icons": [
    {{ "src": "icon-192.png", "sizes": "192x192", "type": "image/png" }},
    {{ "src": "icon-512.png", "sizes": "512x512", "type": "image/png" }},
    {{ "src": "icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" }}
  ]
}}
"#
    )
}

/// Keeps the app's files so it opens without the network; `version` changes with each build, so
/// a phone takes the new one.
pub fn service_worker(package: &str, version: &str) -> String {
    format!(
        r#"const CACHE = "phai-{package}-{version}";
const FILES = [".", "index.html", "manifest.webmanifest", "icon-192.png", "icon-512.png", "pkg/{package}.js?v={version}", "pkg/{package}_bg.wasm?v={version}"];
self.addEventListener("install", (e) => {{
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(FILES)).then(() => self.skipWaiting()));
}});
self.addEventListener("activate", (e) => {{
  e.waitUntil(caches.keys().then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim()));
}});
self.addEventListener("fetch", (e) => {{
  if (e.request.method !== "GET") return;
  // The network first, so a new version shows at once; what was kept when there is none.
  e.respondWith(fetch(e.request, {{ cache: "no-cache" }}).then((r) => {{
    const copy = r.clone();
    caches.open(CACHE).then((c) => c.put(e.request, copy));
    return r;
  }}).catch(() => caches.match(e.request)));
}});
"#
    )
}

/// A variable's colour in the theme (`--accent`), as `#rrggbb`.
pub fn theme_var(theme: &str, name: &str) -> Option<String> {
    // as Phai reads it (a worked-out shade too); a sheet it cannot read, as text
    if let Some(c) = phai_ui::theme::Theme::parse(theme).ok().and_then(|t| t.var_color(name)) {
        return Some(c.hex());
    }
    let full = phai_ui::theme::flatten(theme, &|_| Err(String::new())).unwrap_or_else(|_| theme.to_string());
    // The last definition wins, as in CSS.
    let mut found = None;
    for line in full.split([';', '{', '}']) {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim() == name {
                found = Some(v.trim().split("/*").next().unwrap_or("").trim().to_string());
            }
        }
    }
    found.filter(|v| v.starts_with('#'))
}

#[cfg(test)]
mod tests {
    /// A page to look at the 3D glass in a browser: `cargo test -p phai-form -- --ignored glass_page`,
    /// then open target/glass-page.html. Its controls placed as a form's would be.
    #[test]
    #[ignore]
    fn glass_page() {
        let theme = "@import \"phai:grove\";\nbutton { backdrop-filter: blur(10px); background: rgba(255, 255, 255, 0.08); border-radius: 14px; }";
        let page = format!(
            "<!doctype html><html lang=\"th\"><head><meta charset=\"utf-8\"><style>{}\n{}</style></head><body><div class=\"phai-window phai-main\"><div class=\"phai-body\"><div class=\"phai-area\" style=\"width: 100%; height: 100%\">\
<div class=\"phai phai-panel card\" style=\"left: 40px; top: 40px; width: 320px; height: 240px\"></div>\
<span class=\"phai phai-label\" style=\"left: 64px; top: 60px; width: 200px; height: 30px\">เข้าสู่ระบบ</span>\
<input class=\"phai phai-edit\" style=\"left: 64px; top: 104px; width: 270px; height: 30px\" value=\"ชื่อผู้ใช้\">\
<button class=\"phai phai-button primary\" style=\"left: 64px; top: 220px; width: 120px; height: 34px\">ตกลง</button>\
<span class=\"phai phai-label\" style=\"left: 420px; top: 140px; width: 200px; height: 30px\">ป่าไผ่ไม่เบลอ</span></div></div></div>\n{}\n</body></html>",
            super::BASE_CSS,
            super::theme_css(theme),
            super::grove_script(theme).unwrap()
        );
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        std::fs::write(dir.join("glass-page.html"), page).unwrap();
        for (name, svg) in super::theme_files(theme) {
            std::fs::write(dir.join(name), svg).unwrap();
        }
    }

    use super::*;

    #[test]
    fn the_theme_becomes_the_browsers_css() {
        let css = theme_css(":root { --accent: #2563eb; }\nbutton.primary:hover { background: var(--accent); border-width: 1; }\n/* a note */\nedit, combo { border-color: red; }\ncheckbox:checked { background: var(--accent); accent-color: #fff; }\n#save { border-radius: 8; }");
        assert!(css.lines().any(|l| l == ":root { --accent: #2563eb }"), "{css}");
        assert!(css.contains(".phai-button.primary:hover { background: var(--accent); border-style: solid; border-width: 1px }"), "{css}");
        assert!(css.contains(".phai-edit, .phai-combo { border-color: red }"), "{css}");
        assert!(css.contains(".phai-checkbox:has(input:checked) { --phai-check: var(--accent) }"), "{css}");
        assert!(css.contains(".phai#save { border-radius: 8px }"), "{css}");
        assert!(!css.contains("a note"));
        let std = theme_css("@import \"phai:light\";");
        assert!(std.contains(".phai-statusbar"), "{std}");
        assert_eq!(theme_var("@import \"phai:light\";\n:root { --accent: #2563eb; }", "--accent").as_deref(), Some("#2563eb"));
        assert_eq!(theme_var("@import \"phai:light\";", "--accent").as_deref(), Some("#12855f"));
        // the theme's foundation on the web: every intent written out, the shades a browser cannot
        // work out given, the modes as classes of the page
        assert!(std.contains(".phai-button.outline.danger:hover") && std.contains(".phai-button.danger, .phai-button.solid.danger {"), "{std}");
        assert!(!std.contains("intent"), "no rule left for the placeholder");
        assert!(std.contains("--danger-tint:") && std.contains("--accent: #12855f") && std.contains(":root.dark {"));
        assert!(!std.contains("@media"), "the standard sheet alone does not follow the computer");
        // a grove behind the window: a picture beside the page, swaying, still when asked
        let theme = "@import \"phai:glass\";\nwindow { background-image: grove(var(--accent), 5, 0.5); }\npanel.card { backdrop-filter: blur(12px); }";
        let css = theme_css(theme);
        assert!(css.contains("background-image: url(\"grove-10b981-5-50.svg\"); background-size: cover"), "{css}");
        assert!(css.contains("@media (prefers-reduced-motion: reduce) { .phai-window { background-image: url(\"grove-10b981-5-50-still.svg\") } }"), "{css}");
        assert!(css.contains("backdrop-filter: blur(12px)"), "frosted glass is CSS's own");
        assert!(!css.contains("grove("));
        let files = theme_files(theme);
        assert_eq!(files.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["grove-10b981-5-50.svg", "grove-10b981-5-50-still.svg"]);
        assert!(files[0].1.contains("<animateTransform") && !files[1].1.contains("<animateTransform"));
        assert!(theme_files("@import \"phai:light\";").is_empty());
        // and in 3D where the browser can: the theme's colour, depths and speed, glass.js after
        let script = grove_script(theme).unwrap();
        assert!(script.contains("window.PHAI_GROVE = { c: [0.063, 0.725, 0.506], layers: 5, speed: 0.5 };") && script.contains("getContext('webgl'") && script.contains("backdropFilter"), "{}", &script[..300]);
        assert!(grove_script("@import \"phai:light\";").is_none());
        // a pack of the gallery by its name, as the Windows forms read it
        let ocean = theme_css("@import \"phai:ocean\";");
        assert!(!ocean.contains("@import") && ocean.contains("--brand: #1c6fd1"), "{ocean}");
        assert_eq!(theme_var("@import \"phai:ocean\";", "--brand").as_deref(), Some("#1c6fd1"));
        let follows = theme_css("@import \"phai:light\";\n:root { color-scheme: light dark; }");
        assert!(follows.contains("color-scheme: light dark") && follows.contains("@media (prefers-color-scheme: dark) { :root {"), "{follows}");
        assert_eq!(theme_var("@import \"phai:light\";\n:root { --brand: #2563eb; }", "--accent-hover").as_deref(), Some(phai_ui::theme::Color::rgb(0x25, 0x63, 0xeb).mix(phai_ui::theme::Color::rgb(0, 0, 0), 0.13).hex().as_str()));
    }

    #[test]
    fn a_form_for_the_web_keeps_its_trait_and_leaves_out_what_a_browser_lacks() {
        let mut f = FormFile::new("MainWindow");
        f.form.title = "My program".into();
        f.form.size = [480, 320];
        let mut ok = Control::new(Kind::Button, "ok", [394, 260, 75, 23]);
        ok.text = Some("OK".into());
        ok.anchor = Some("right bottom".into());
        ok.on_click = Some("ok_clicked".into());
        let mut name = Control::new(Kind::Edit, "name", [11, 11, 200, 23]);
        name.events.insert("key_down".into(), "name_key".into());
        let tray = Control::new(Kind::NotifyIcon, "tray", [0, 0, 0, 0]);
        f.control = vec![ok, name, tray];
        f.form.events.insert("shown".into(), "begin".into());
        let code = generate(&f);
        assert!(code.contains("fn ok_clicked(&mut self, ui: &MainWindowUi) {}"), "{code}");
        assert!(code.contains("fn name_key(&mut self, ui: &MainWindowUi, e: &phai_ui::events::KeyEventArgs) {}"), "{code}");
        assert!(code.contains("form::control(area, \"button\", \"ok\", \"\", t(\"OK\"), Place { x: 394, y: 260, w: 75, h: 23, anchor: \"right bottom\", dock: \"none\", within: (480, 320), phone: \"read\" });"), "{code}");
        assert!(code.contains("form::on(ui.ok.hwnd(), \"click\", call(&me, |e: &mut E, ui: &MainWindowUi| e.ok_clicked(ui)));"), "{code}");
        assert!(code.contains("form::on_key(ui.name.hwnd(), \"keydown\""), "{code}");
        assert!(code.contains("form::after_shown"), "{code}");
        assert!(!code.contains("pub tray"), "{code}");
        assert_eq!(left_out(&f), vec!["tray (notifyicon)".to_string()]);
        // A menu within a menu, a tick a click turns over, a toolbar button that stays down.
        let mut g = f.clone();
        g.menu = crate::bars::menus_from_text("&View\n  word_wrap | Word wrap | checked | check_on_click\n  Zoom\n    zoom_in | Zoom in | Ctrl+= | SEARCH\n").unwrap();
        g.toolbar = vec![crate::model::Tool { id: "word_wrap".into(), label: "Wrap".into(), glyph: "SEARCH".into(), toggle: true, ..Default::default() }];
        let code = generate(&g);
        assert!(code.contains("phai_ui::menu::Item { id: \"word_wrap\", label: t(\"Word wrap\"), key: \"\", glyph: 0, checked: true, check_on_click: true"), "{code}");
        assert!(code.contains("label: t(\"Zoom\")") && code.contains("key: \"Ctrl+=\", glyph: 59169"), "{code}");
        assert!(code.contains("phai_ui::menu::toolbar(hwnd, area, vec![phai_ui::menu::Tool { id: \"word_wrap\", label: t(\"Wrap\"), glyph: 59169, toggle: true }], 34, chosen(&me));"), "{code}");
        assert!(code.contains("pub fn set_item_checked(&self, item: &str, on: bool)") && code.contains("pub toolbar: HWND,"), "{code}");
    }

    #[test]
    fn a_form_stacks_on_a_phone_in_reading_order() {
        let mut f = FormFile::parse(
            r#"format = 1

[form]
name = "MainWindow"
title = "Shop"
size = [600, 400]

[[control]]
kind = "button"
id = "ok"
text = "OK"
bounds = [500, 360, 75, 23]

[[control]]
kind = "label"
id = "name_label"
text = "Name"
bounds = [11, 20, 80, 23]

[[control]]
kind = "edit"
id = "name"
bounds = [100, 20, 300, 23]

[[control]]
kind = "statusbar"
id = "status"
dock = "bottom"
"#,
        )
        .unwrap();
        assert!(stacks(&f, 390) && !stacks(&f, 800));
        let r = stacked_rects(&f, 390, 844, 0);
        let (ok, label, name) = (r[0].unwrap(), r[1].unwrap(), r[2].unwrap());
        assert!(label[1] < name[1] && name[1] < ok[1], "read top to bottom: {r:?}");
        assert_eq!((name[0], name[2], name[3]), (12, 390 - 24, 44), "the width less the margins, a finger's height");
        assert_eq!(r[3].unwrap()[1] + r[3].unwrap()[3], 844, "the status bar along the bottom");
        f.form.set_prop("phone", Some(toml::Value::String("zoom".into())));
        assert!(!stacks(&f, 390));
        let code = generate(&f);
        assert!(!code.contains("stack_when_narrow"), "zoom: shrunk as before");
    }

    /// PhoneOrder: a side panel at the left goes under the page on a phone, its controls with
    /// it; one marked first goes before the rest; the status bar stays at the very end.
    #[test]
    fn a_side_panel_goes_under_the_page_on_a_phone() {
        let f = FormFile::parse(
            r#"format = 1

[form]
name = "MainWindow"
title = "Shop"
size = [800, 500]

[[control]]
kind = "panel"
id = "side"
bounds = [0, 0, 200, 500]
phone_place = "last"
events = { paint = "side_paint" }

[[control]]
kind = "button"
id = "home"
text = "Home"
bounds = [10, 10, 180, 30]

[[control]]
kind = "label"
id = "title"
text = "Orders"
bounds = [220, 10, 300, 30]

[[control]]
kind = "edit"
id = "find"
bounds = [220, 50, 300, 30]

[[control]]
kind = "button"
id = "new"
text = "New"
bounds = [600, 50, 100, 30]
phone_place = "first"

[[control]]
kind = "statusbar"
id = "status"
dock = "bottom"
"#,
        )
        .unwrap();
        let place_of = |id: &str| phone_place(&f, f.control.iter().find(|c| c.id == id).unwrap());
        assert_eq!((place_of("side"), place_of("home"), place_of("title"), place_of("new")), ("last", "last", "read", "first"));
        let r = stacked_rects(&f, 390, 844, 0);
        let y = |i: usize| r[i].unwrap()[1];
        assert!(y(4) < y(2) && y(2) < y(3), "first before the rest, the rest as read: {r:?}");
        assert!(y(3) < y(0) && y(0) <= y(1), "the side panel and its button under the page: {r:?}");
        assert_eq!(y(5) + r[5].unwrap()[3], 844, "the status bar still at the very end");
        let code = generate(&f);
        assert!(code.contains("phone: \"last\" });") && code.contains("phone: \"first\" });"), "{code}");
        // The same bands as the page's CSS order: every key apart, inside an i32.
        assert!(stack_key("top", "read", 0, 9_999) < stack_key("none", "first", 0, 0));
        assert!(stack_key("none", "first", 9_999, 9_999) < stack_key("none", "read", 0, 0));
        assert!(stack_key("none", "read", 9_999, 9_999) < stack_key("none", "last", 0, 0));
        assert!(stack_key("none", "last", 99_999, 99_999) < stack_key("bottom", "read", 0, 0));
        assert!(stack_key("none", "read", -50, 1_000_000) >= 0, "odd places are clamped, never past a band");
    }

    #[test]
    fn the_pwa_files_name_the_program() {
        let page = index_html("Shop <1>", "shop", ".phai-button { }", "#12855f", "7", true);
        assert!(page.contains("beforeinstallprompt") && page.find("beforeinstallprompt") < page.find("import start"), "caught before the program starts");
        let off = index_html("Shop", "shop", "", "#12855f", "7", false);
        assert!(off.contains("name=\"phai-install\" content=\"off\"") && !off.contains("beforeinstallprompt"), "off: the browser's own way left as it is");
        assert!(page.contains("./pkg/shop.js?v=7") && page.contains("module_or_path: \"./pkg/shop_bg.wasm?v=7\""), "{page}");
        assert!(page.contains("./pkg/shop.js") && page.contains("Shop &lt;1&gt;") && page.contains("manifest.webmanifest"));
        let m = manifest("ร้านค้าของฉันทั้งหมดเลย", "", "#12855f", "#ffffff", "");
        assert!(m.contains("\"short_name\": \"ร้านค้าของฉั\"") && m.contains("standalone") && m.contains("\"orientation\": \"any\"") && !m.contains("\\u{"), "{m}");
        let m = manifest("Shop", "ร้าน", "#12855f", "#ffffff", "portrait");
        assert!(m.contains("\"short_name\": \"ร้าน\"") && m.contains("\"orientation\": \"portrait\""), "{m}");
        assert_eq!(json_str("a\"b\\c\n"), r#""a\"b\\c\u000a""#);
        assert!(service_worker("shop", "7").contains("pkg/shop_bg.wasm") && service_worker("shop", "7").contains("phai-shop-7"));
    }

    /// A grid looks in the browser as on Windows: every other row, the headings, each column's
    /// alignment, hidden columns.
    #[test]
    fn a_grid_s_look_reaches_the_page() {
        let mut f = FormFile::new("MainWindow");
        let mut g = Control::new(Kind::Grid, "orders", [0, 0, 300, 200]);
        g.columns = vec![("Name".into(), 100), ("Amount".into(), 80), ("Key".into(), 40)];
        g.column_props = vec![Default::default(), crate::ColumnProps { align: Some("right".into()), ..Default::default() }, crate::ColumnProps { visible: Some(false), ..Default::default() }];
        g.set_prop("alternate_row_color", Some(toml::Value::String("#f4f8f6".into())));
        g.set_prop("header_back_color", Some(toml::Value::String("#12855f".into())));
        f.control.push(g);
        let css = grids_css(&[&f]);
        assert!(css.contains("#orders tbody tr:nth-child(even) td { background: #f4f8f6; }"), "{css}");
        assert!(css.contains("#orders th { background: #12855f; }"), "{css}");
        assert!(css.contains("#orders th:nth-child(2), #orders td:nth-child(2) { text-align: right; }"), "{css}");
        assert!(css.contains("#orders th:nth-child(3), #orders td:nth-child(3) { display: none; }"), "{css}");
    }

    /// Paging reaches the page: PageSize and PageButtons as on Windows, PageChanged heard as
    /// phai-web's own event (which makes the program fill each page), the bar's CSS.
    #[test]
    fn a_grid_s_paging_reaches_the_page() {
        let mut f = FormFile::new("MainWindow");
        let mut g = Control::new(Kind::Grid, "rows", [0, 0, 300, 200]);
        g.columns = vec![("Name".into(), 100)];
        g.set_prop("page_size", Some(toml::Value::Integer(25)));
        g.set_prop("page_buttons", Some(toml::Value::Integer(9)));
        g.events.insert("page_changed".into(), "rows_page_changed".into());
        f.control.push(g);
        let mut plain = Control::new(Kind::Grid, "plain", [0, 210, 300, 200]);
        plain.columns = vec![("Name".into(), 100)];
        f.control.push(plain);
        let code = generate(&f);
        assert!(code.contains("phai_ui::ctl::Grid(rows).set_page_buttons(9);\n        phai_ui::ctl::Grid(rows).set_page_size(25);"), "{code}");
        assert!(code.contains("form::on(ui.rows.hwnd(), \"phai-page\", call(&me, |e: &mut E, ui: &MainWindowUi| e.rows_page_changed(ui)));"), "{code}");
        assert!(code.contains("fn rows_page_changed(&mut self, ui: &MainWindowUi) {}"), "{code}");
        assert!(!code.contains("Grid(plain).set_page"), "no PageSize, no paging: {code}");
        assert!(BASE_CSS.contains(".phai-pager { position: sticky; bottom: 0;"));
        // The theme's paging buttons reach the page as the browser's.
        let theme = theme_css("@import \"phai:light\";");
        for class in [".phai-button.pager ", ".phai-button.pager-page ", ".phai-button.pager-current ", ".phai-button.pager-gap ", ".phai-button.pager.disabled "] {
            assert!(theme.contains(class), "{class}: {theme}");
        }
    }

    #[test]
    fn a_tree_and_a_context_menu_reach_the_page() {
        let mut f = FormFile::new("MainWindow");
        let mut tree = Control::new(Kind::Tree, "folders", [0, 0, 200, 300]);
        tree.items = vec!["Root".into(), "  Child".into()];
        tree.on_select = Some("folders_selected".into());
        tree.context_menu = Some("menu".into());
        let mut menu = Control::new(Kind::ContextMenu, "menu", [0, 0, 0, 0]);
        menu.items = vec!["rename | Rename".into(), "-".into(), "remove | Remove".into(), "Sort".into(), "  by_name | By name | checked".into(), "  by_size | By size | hidden".into()];
        menu.events.insert("opening".into(), "menu_opening".into());
        f.control.push(tree);
        f.control.push(menu);
        assert!(left_out(&f).is_empty(), "{:?}", left_out(&f));
        let code = generate(&f);
        assert!(code.contains("phai_ui::tree::set_lines(folders, &[\"Root\", \"  Child\"]);"), "{code}");
        assert!(code.contains("form::on(ui.folders.hwnd(), \"change\""), "{code}");
        assert!(code.contains("let menu = HWND::default();"), "{code}");
        assert!(code.contains("phai_ui::menu::context_menu(hwnd, ui.folders.hwnd(), vec![phai_ui::menu::Item { id: \"rename\", label: t(\"Rename\"), key: \"\", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![] }, phai_ui::menu::Item { separator: true, ..Default::default() }"), "{code}");
        // A menu within it, its items' ticks and hidden ones; the same methods as on Windows.
        assert!(code.contains("label: t(\"Sort\"), key: \"\", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: false, separator: false, items: vec![phai_ui::menu::Item { id: \"by_name\", label: t(\"By name\"), key: \"\", glyph: 0, checked: true,"), "{code}");
        assert!(code.contains("id: \"by_size\", label: t(\"By size\"), key: \"\", glyph: 0, checked: false, check_on_click: false, disabled: false, hidden: true,"), "{code}");
        assert!(code.contains("pub fn set_menu_item_visible(&self, item: &str, on: bool) {\n        phai_ui::popup::set_visible(self.hwnd, item, on)"), "{code}");
        assert!(code.contains("phai_ui::popup::checked(self.hwnd, item, matches!(item, \"by_name\"))"), "{code}");
        assert!(code.contains("e.menu_opening(ui)"), "{code}");
        assert!(code.contains("\"remove\" => e.remove(ui),"), "{code}");
    }

    #[test]
    fn a_bound_grid_asks_the_data_server_on_the_web() {
        let mut f = FormFile::new("MainWindow");
        let mut g = Control::new(Kind::Grid, "customers", [0, 0, 300, 200]);
        g.columns = vec![("Id".into(), 60), ("Name".into(), 120)];
        g.bind = Some(crate::model::Bind { database: "shop".into(), table: "customers".into(), columns: vec!["id".into(), "name".into()], keys: vec!["id".into()] });
        let mut save = Control::new(Kind::Button, "save", [0, 210, 75, 23]);
        save.bind_action = Some("customers:save".into());
        f.control.push(g);
        f.control.push(save);
        assert!(left_out(&f).is_empty(), "{:?}", left_out(&f));
        let code = generate(&f);
        assert!(code.contains("pub customers_data: phai_ui::data::Binding,"), "{code}");
        assert!(code.contains("customers_data: phai_ui::data::Binding::new(\"main_window/customers\"),"), "{code}");
        assert!(code.contains("pub fn save_customers(&self) -> Result<usize, String> {"), "{code}");
        assert!(code.contains("let _ = ui.reload_customers();"), "{code}");
        assert!(code.contains("form::on(ui.save.hwnd(), \"click\", call(&me, |e: &mut E, ui: &MainWindowUi| { if let Err(m) = ui.save_customers().map(|_| ())"), "{code}");
        let main = data_server_main(&[&f]).unwrap();
        assert!(main.contains("(\"main_window/customers\", \"shop\", \"customers\", &[\"id\", \"name\"], &[\"id\"]),"), "{main}");
        assert!(data_server_main(&[&FormFile::new("Empty")]).is_none());
    }
}
