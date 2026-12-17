//! เว็บฟอร์มไผ่: a `.phf` whose form says `platform = "phs"` is a page of a site of ภาษาไผ่ (PHS),
//! made on the server as plain HTML (docs/phs_blueprint.md พ3). Studio writes three files beside it:
//!
//! - `x_ui.rs` (every save; never by hand): the form as a `phai_surface::Form` (the same as a form
//!   for Phai OS: the designer, the kinds, the classes are one), its events as a trait, and the
//!   page's `Page`, `load` and `post_form` that phs-compile wires to the page. The program's `x.rs`
//!   puts it in its own module with `include!("x_ui.rs");`, so it names nothing by `use`.
//! - `x.phs` (every save; never by hand): the page, `<?raw form ?>` in the site's layout.
//! - `x.rs` (once; the program's): what each button does, `fn save_click(&mut self, ui, db, sender)`,
//!   the names and properties as on Windows and Phai OS.
//!
//! The runtime is phai-phs's `phs-form` (phai_surface::html for the HTML, a button posts back and
//! comes back to the page, a bound grid read a page at a time from the site's database).

use std::fmt::Write;

use crate::surface::{clicks, lit, write_form};
use crate::{snake, FormFile, HasProps, Kind};

/// The word in the form that makes it a web form of ภาษาไผ่.
pub const PLATFORM: &str = "phs";

/// Whether `f` is a web form of ภาษาไผ่.
pub fn is_phs(f: &FormFile) -> bool {
    f.form.word("platform") == Some(PLATFORM)
}

/// The kinds a web form shows as HTML (phai_surface::html), with the panels and group boxes that
/// only hold others (left out; what they hold is shown), a grid (an HTML table) and a chart (an SVG
/// in the page, its data the program's: `ui.set_chart`).
fn on_the_web(k: Kind) -> bool {
    matches!(
        k,
        Kind::Label | Kind::Button | Kind::Edit | Kind::Textarea | Kind::Checkbox | Kind::Combo | Kind::List | Kind::ListBox | Kind::Grid | Kind::Slider | Kind::Progress | Kind::Picture | Kind::Panel | Kind::Group | Kind::Chart
    )
}

/// What a web form holds that a web page cannot show: said when the form is checked, never left
/// out quietly.
pub fn problems(f: &FormFile) -> Vec<(String, Option<String>)> {
    f.control
        .iter()
        .filter(|c| !on_the_web(c.kind))
        .map(|c| {
            (
                format!("{}: a web form (platform = \"phs\") shows label, button, edit, textarea, checkbox, combo, list, grid, slider, progress, picture, chart, panel and group; not this kind", c.id),
                Some(c.id.clone()),
            )
        })
        .collect()
}

/// `<name>_ui.rs` of a web form; `from` is the form file's name, for the header.
pub fn generate(f: &FormFile, from: &str) -> String {
    let name = &f.form.name;
    let events = format!("{name}Events");
    let file = snake(name);
    let db = "crate::phs_site::Db";
    let mut o = String::new();
    let w = &mut o;
    let _ = writeln!(w, "// Made by Phai Studio from {from} - do not change this file; change the form.");
    let _ = writeln!(w, "// Everything here is written again on every save. A web form of ภาษาไผ่ (platform = \"phs\"):");
    let _ = writeln!(w, "// {file}.rs puts it in its module with include!(\"{file}_ui.rs\"); phs-form makes the page.");
    let _ = writeln!(w);
    write_form(w, f, "phs_form::", "phs_form::Form<'static>");
    let _ = writeln!(w);
    let clicks = clicks(f);
    let _ = writeln!(w, "/// What the page does: `load` each time it is made, and the method each button calls,");
    let _ = writeln!(w, "/// given the button (buttons may share a method). Each does nothing until the program says.");
    let _ = writeln!(w, "pub trait {events} {{");
    let _ = writeln!(w, "    /// Each time the page is made (shown, or a button pressed), before the bound grids are read and");
    let _ = writeln!(w, "    /// what the visitor typed is put back: fill the lists (`ui.is_post_back()` says which).");
    let _ = writeln!(w, "    fn load(&mut self, ui: &mut phs_form::Ui, db: &{db}) -> phs::Result<()> {{");
    let _ = writeln!(w, "        let _ = (ui, db);");
    let _ = writeln!(w, "        Ok(())");
    let _ = writeln!(w, "    }}");
    for m in &clicks {
        let _ = writeln!(w);
        let _ = writeln!(w, "    fn {m}(&mut self, ui: &mut phs_form::Ui, db: &{db}, sender: &phs_form::Control) -> phs::Result<()> {{");
        let _ = writeln!(w, "        let _ = (ui, db, sender);");
        let _ = writeln!(w, "        Ok(())");
        let _ = writeln!(w, "    }}");
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    // the grids bound to a table, read each time the page is made
    let bound: Vec<&crate::Control> = f.control.iter().filter(|c| c.kind == Kind::Grid && c.bind.as_ref().is_some_and(|b| !b.table.is_empty() && !b.columns.is_empty())).collect();
    let _ = writeln!(w, "/// The page made: the program's `load`, then the grids bound to tables read (so `load` may");
    let _ = writeln!(w, "/// make a table first, as WebForms binds after Page_Load).");
    let _ = writeln!(w, "fn {file}_made(me: &mut {name}, ui: &mut phs_form::Ui, db: &{db}) -> phs::Result<()> {{");
    // what people may do to a bound grid's rows (ReadOnly, AllowAddRows, AllowDeleteRows, as on
    // Windows), before load, which may allow less
    for c in bound.iter().filter(|c| c.bind.as_ref().is_some_and(|b| !b.keys.is_empty())) {
        let change = !c.flag("read_only", false);
        let (add, delete) = (c.flag("allow_add_rows", true), c.flag("allow_delete_rows", true));
        if change || add || delete {
            let _ = writeln!(w, "    ui.allow({}, phs_form::Edits {{ change: {change}, add: {add}, delete: {delete} }});", lit(&c.id));
        }
    }
    let _ = writeln!(w, "    {events}::load(me, ui, db)?;");
    for c in &bound {
        let b = c.bind.as_ref().unwrap();
        let list = |v: &[String]| v.iter().map(|s| lit(s)).collect::<Vec<_>>().join(", ");
        let _ = writeln!(w, "    ui.bind_table({}, db, {}, &[{}], &[{}], phs_form::PER_PAGE)?;", lit(&c.id), lit(&b.table), list(&b.columns), list(&b.keys));
        // the grid's headings as designed, where it has them
        let heads: Vec<String> = c.columns.iter().map(|(h, _)| h.clone()).collect();
        if heads.len() == b.columns.len() && heads.iter().any(|h| !h.is_empty()) {
            let _ = writeln!(w, "    ui.set_headings({}, &[{}]);", lit(&c.id), list(&heads));
        }
    }
    let _ = writeln!(w, "    Ok(())");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// Calls the method of the button pressed.");
    let _ = writeln!(w, "fn {file}_clicked(me: &mut {name}, ui: &mut phs_form::Ui, db: &{db}, c: &phs_form::Control) -> phs::Result<()> {{");
    if clicks.is_empty() {
        let _ = writeln!(w, "    let _ = (me, ui, db, c);");
        let _ = writeln!(w, "    Ok(())");
    } else {
        let _ = writeln!(w, "    match c.on_click {{");
        for m in &clicks {
            let _ = writeln!(w, "        {} => me.{m}(ui, db, c),", lit(m));
        }
        let _ = writeln!(w, "        _ => Ok(()),");
        let _ = writeln!(w, "    }}");
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// What {file}.phs shows.");
    let _ = writeln!(w, "pub struct Page {{");
    let _ = writeln!(w, "    pub form: phs::Html,");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "pub fn load(req: &phs::Request, db: &{db}) -> phs::Result<Page> {{");
    let _ = writeln!(w, "    let mut me = <{name} as Default>::default();");
    let _ = writeln!(w, "    let form = phs_form::show(req, &FORM, &mut me, |me, ui| {file}_made(me, ui, db))?;");
    let _ = writeln!(w, "    Ok(Page {{ form }})");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// A button pressed: its method, then back to the page.");
    let _ = writeln!(w, "pub fn post_form(req: &phs::Request, db: &{db}) -> phs::Result<phs::Reply> {{");
    let _ = writeln!(w, "    let mut me = <{name} as Default>::default();");
    let _ = writeln!(w, "    phs_form::post(req, &FORM, &mut me, |me, ui| {file}_made(me, ui, db), |me, ui, c| {file}_clicked(me, ui, db, c))");
    let _ = writeln!(w, "}}");
    o
}

/// `<name>.phs`, the page: the form in the site's layout `layout` (its `title` the form's), or a
/// page of its own when the site has no layout.
pub fn page(f: &FormFile, from: &str, layout: Option<&str>) -> String {
    page_at(f, from, layout, "")
}

/// [`page`] of a site whose pages all live under `base` (`/phai/dash`: a site reached through another server that
/// passes it only that path), its stylesheet linked there ([`stylesheet_at`]).
pub fn page_at(f: &FormFile, from: &str, layout: Option<&str>, base: &str) -> String {
    let sheet = stylesheet_at(base);
    let title = &f.form.title;
    let mut o = String::new();
    match layout {
        Some(l) => {
            let _ = writeln!(o, "<?phs layout {} ?>", lit(l));
            let _ = writeln!(o, "<?# Made by Phai Studio from {from} - do not change this file; change the form. ?>");
            let _ = writeln!(o, "<?phs let title = {}; ?>", lit(title));
            let _ = writeln!(o, "<link rel=\"stylesheet\" href=\"{sheet}\">");
            let _ = writeln!(o, "<?raw form ?>");
        }
        None => {
            let _ = writeln!(o, "<?# Made by Phai Studio from {from} - do not change this file; change the form. ?>");
            let _ = writeln!(o, "<!DOCTYPE html>");
            let _ = writeln!(o, "<html lang=\"th\">");
            let _ = writeln!(o, "<head>");
            let _ = writeln!(o, "<meta charset=\"utf-8\">");
            let _ = writeln!(o, "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
            let _ = writeln!(o, "<title>{}</title>", title.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"));
            let _ = writeln!(o, "<link rel=\"stylesheet\" href=\"/site.css\">");
            let _ = writeln!(o, "<link rel=\"stylesheet\" href=\"{sheet}\">");
            let _ = writeln!(o, "</head>");
            let _ = writeln!(o, "<body>");
            let _ = writeln!(o, "<?raw form ?>");
            let _ = writeln!(o, "</body>");
            let _ = writeln!(o, "</html>");
        }
    }
    o
}

/// The address of a web form's stylesheet, which Studio writes into the site's `public/` on a save.
pub const STYLESHEET: &str = "/phai-form.css";

/// The site's `base` from its Cargo.toml (`[package.metadata.phs]` `base = "/phai/dash"`): the path all its pages are
/// under. Empty when it has none, or when it is not a plain path (`/` then letters, digits, `-`, `_`, `/`; no `..`,
/// no `//`, at most 200 bytes): a base that is not plain is not used, so nothing odd reaches a link or a file name.
pub fn base_of(cargo_toml: &str) -> String {
    let mut inside = false;
    for line in cargo_toml.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            inside = l == "[package.metadata.phs]";
            continue;
        }
        let Some(v) = l.strip_prefix("base").map(str::trim_start).and_then(|r| r.strip_prefix('=')) else { continue };
        if !inside {
            continue;
        }
        let v = v.trim().trim_matches('"').trim_end_matches('/');
        let plain = v.starts_with('/') && v.len() <= 200 && !v.contains("//") && !v.split('/').any(|p| p == "..") && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_/".contains(&b));
        return if plain { v.to_string() } else { String::new() };
    }
    String::new()
}

/// The address of a web form's stylesheet in a site under `base` ([`base_of`]).
pub fn stylesheet_at(base: &str) -> String {
    format!("{}{STYLESHEET}", base.trim_end_matches('/'))
}

/// How a web form sits on the page (phai_surface::html's plain HTML: one control under another, in
/// the order a person reads them), before the theme colours it. Only the standard's variables
/// (`--surface`, `--text`, `--accent`...), each with Phai's light value if the theme has none; one
/// class a selector where the theme names the same control, so the theme's rule, written after,
/// wins. Plain CSS an old phone's browser reads.
pub const PLAIN_CSS: &str = r#"/* phai-form.css: written by Phai Studio from the site's theme.css on every save of a web form - do not change it; change theme.css (or web.css for the web alone). */
.phai-form { box-sizing: border-box; display: flex; flex-direction: column; gap: 12px; max-width: 48rem; margin: 0 auto; padding: 16px; font: 15px/1.55 "Segoe UI", "Leelawadee UI", "Noto Sans Thai", system-ui, sans-serif; color: var(--text, #1b1b1b); }
.phai-form * { box-sizing: border-box; }
.phai-label { margin: 0; overflow-wrap: anywhere; }
.phai-label.heading { font-size: 1.6em; font-weight: 650; line-height: 1.25; }
.phai-label.section { font-size: 1.2em; font-weight: 600; margin-top: 8px; }
.phai-label.dim { color: var(--muted, #5f5f5f); }
.phai-label.danger { color: var(--danger, #c42b1c); }
.phai-label.success { color: var(--success, #0f7b0f); }
.phai-label:empty { display: none; }
.phai-edit { display: flex; align-items: center; min-height: 40px; padding: 0 10px; border: 1px solid var(--border, #d1d1d1); border-radius: var(--radius-m, 6px); background: var(--raised, #fff); }
.phai-edit input { flex: 1; min-width: 0; padding: 8px 0; border: 0; outline: 0; background: transparent; font: inherit; color: inherit; }
.phai-edit:focus-within, .phai-text:focus { border-color: var(--accent, #12855f); box-shadow: 0 0 0 1px var(--accent, #12855f); outline: 0; }
.phai-text { min-height: 120px; padding: 8px 10px; border: 1px solid var(--border, #d1d1d1); border-radius: var(--radius-m, 6px); background: var(--raised, #fff); font: inherit; color: inherit; resize: vertical; }
.phai-button { align-self: flex-start; display: inline-flex; align-items: center; justify-content: center; gap: 6px; min-height: 40px; padding: 0 18px; border: 1px solid var(--border, #d1d1d1); border-radius: var(--radius-m, 6px); background: var(--surface, #fff); color: var(--text, #1b1b1b); font: inherit; white-space: nowrap; cursor: pointer; }
.phai-button:hover { background: var(--hover, #f3f3f3); }
.phai-button.primary { background: var(--accent, #12855f); border-color: var(--accent, #12855f); color: var(--on-accent, #fff); }
.phai-button.primary:hover { background: var(--accent-hover, #0f7352); }
.phai-button.danger { color: var(--danger, #c42b1c); }
.phai-button:disabled { opacity: .5; cursor: default; }
.phai-combo { min-height: 40px; padding: 0 8px; border: 1px solid var(--border, #d1d1d1); border-radius: var(--radius-m, 6px); background: var(--raised, #fff); font: inherit; color: inherit; }
.phai-check { display: flex; align-items: center; gap: 8px; cursor: pointer; }
.phai-check input { width: 18px; height: 18px; margin: 0; accent-color: var(--phai-check, var(--accent, #12855f)); }
.phai-slider { display: flex; align-items: center; gap: 10px; }
.phai-slider input { flex: 1; accent-color: var(--accent, #12855f); }
.phai-progress progress { width: 100%; accent-color: var(--accent, #12855f); }
.phai-list { margin: 0; padding: 0; list-style: none; }
ul.phai-list li { padding: 6px 0; border-bottom: 1px solid var(--border, #e5e5e5); }
table.phai-list { width: 100%; border-collapse: collapse; background: var(--surface, #fff); border: 1px solid var(--border, #e5e5e5); border-radius: var(--radius-m, 6px); overflow: hidden; }
table.phai-list th, table.phai-list td { padding: 8px 12px; text-align: left; vertical-align: top; border-bottom: 1px solid var(--border, #e5e5e5); }
table.phai-list th[scope=col] { color: var(--muted, #5f5f5f); font-weight: 500; background: var(--canvas, #fafafa); }
table.phai-list th[scope=row] { font-weight: 400; }
table.phai-list tr:last-child th, table.phai-list tr:last-child td { border-bottom: 0; }
table.phai-list.empty td { color: var(--muted, #5f5f5f); text-align: center; }
table.phai-list td.empty { color: var(--muted, #5f5f5f); text-align: center; }
table.phai-list td input { width: 100%; min-width: 6em; min-height: 34px; padding: 4px 8px; border: 1px solid var(--border, #d1d1d1); border-radius: var(--radius-s, 4px); background: var(--raised, #fff); font: inherit; color: inherit; }
table.phai-list td input:focus { border-color: var(--accent, #12855f); outline: 0; box-shadow: 0 0 0 1px var(--accent, #12855f); }
table.phai-list tr.editing td, table.phai-list tr.adding td { background: var(--accent-tint, #e7f3ef); }
table.phai-list tr.deleting td { background: var(--danger-tint, #fde7e9); }
.phai-row-do { width: 1%; white-space: nowrap; text-align: right; }
.phai-row-do .phai-button, .phai-grid-do .phai-button { display: inline-flex; min-height: 32px; padding: 0 10px; }
.phai-button.flat { background: transparent; border-color: transparent; }
.phai-button.flat:hover { background: var(--hover, #f3f3f3); }
.phai-grid-do { margin: -4px 0 0; }
.phai-default { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); border: 0; padding: 0; }
.phai-hidden { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
.phai-pager { display: flex; align-items: center; justify-content: center; gap: 12px; margin-top: -4px; }
.phai-pager .phai-button { align-self: center; min-height: 34px; padding: 0 12px; }
.phai-pager span { color: var(--muted, #5f5f5f); white-space: nowrap; }
.phai-chart { display: block; max-width: 100%; height: auto; }
.phai-panel { border: 0; border-top: 1px solid var(--border, #e5e5e5); margin: 4px 0; }
@media (max-width: 480px) { .phai-form { padding: 12px; } .phai-button { align-self: stretch; } .phai-pager .phai-button, .phai-row-do .phai-button, .phai-grid-do .phai-button { align-self: center; } table.phai-list { display: block; overflow-x: auto; } table.phai-list th, table.phai-list td { padding: 6px 8px; } }
"#;

/// A web form's stylesheet: [`PLAIN_CSS`], then `theme` (the site's theme.css as the web's CSS:
/// `web::theme_css`, with its web.css after) laid over it, each of the theme's controls named as
/// the plain page names it (a check box's label `phai-check`, a box of many lines `phai-text`, the
/// window the page itself).
pub fn stylesheet(theme: &str) -> String {
    let mut out = String::from(PLAIN_CSS);
    out.push_str("/* the site's theme */\n");
    for line in theme.lines() {
        let Some((sel, body)) = line.split_once('{') else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let mut sels: Vec<String> = sel.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let more: Vec<String> = sels
            .iter()
            .flat_map(|s| {
                let mut m = Vec::new();
                if s.contains(".phai-checkbox") {
                    m.push(s.replace(".phai-checkbox", ".phai-check"));
                }
                if s.contains(".phai-edit") {
                    m.push(s.replace(".phai-edit", ".phai-text"));
                }
                if s.starts_with(".phai-window") {
                    m.push(s.replacen(".phai-window", "body", 1));
                }
                m
            })
            .collect();
        sels.extend(more);
        if sels.is_empty() {
            out.push_str(line);
        } else {
            out.push_str(&format!("{} {{{body}", sels.join(", ")));
        }
        out.push('\n');
    }
    out
}

/// `<name>.rs`, made once: the program's own code for what the buttons do.
pub fn user_stub(f: &FormFile) -> String {
    let name = &f.form.name;
    let file = snake(name);
    let mut o = String::new();
    let w = &mut o;
    let _ = writeln!(w, "//! {name}: what its buttons do. Phai Studio made this file once; it is yours.");
    let _ = writeln!(w, "//! The page is {file}.phs and the form's code {file}_ui.rs, both written by Phai Studio from {file}.phf.");
    let _ = writeln!(w);
    let _ = writeln!(w, "use crate::phs_site::prelude::*;");
    let _ = writeln!(w, "use phs_form::{{Control, Ui}};");
    let _ = writeln!(w);
    let _ = writeln!(w, "include!(\"{file}_ui.rs\");");
    let _ = writeln!(w);
    let _ = writeln!(w, "#[derive(Default)]");
    let _ = writeln!(w, "pub struct {name} {{}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "impl {name}Events for {name} {{");
    let _ = writeln!(w, "    fn load(&mut self, _ui: &mut Ui, _db: &Db) -> Result<()> {{");
    let _ = writeln!(w, "        Ok(())");
    let _ = writeln!(w, "    }}");
    for m in clicks(f) {
        let _ = writeln!(w);
        let _ = writeln!(w, "    fn {m}(&mut self, _ui: &mut Ui, _db: &Db, _sender: &Control) -> Result<()> {{");
        let _ = writeln!(w, "        Ok(())");
        let _ = writeln!(w, "    }}");
    }
    let _ = writeln!(w, "}}");
    o
}

/// The controls `_ui.rs` has, by id (the toolbar's buttons aside).
#[cfg(test)]
fn shown_ids(f: &FormFile) -> Vec<String> {
    crate::surface::shown_controls(f).into_iter().map(|c| c.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"
format = 1

[form]
name = "Customer"
title = "ลูกค้า \"ประจำ\""
size = [640, 480]
platform = "phs"

[[control]]
kind = "label"
id = "said"
bounds = [10, 10, 300, 24]

[[control]]
kind = "edit"
id = "name"
text = "ชื่อ"
bounds = [10, 40, 300, 28]

[[control]]
kind = "button"
id = "save"
text = "บันทึก"
class = "primary"
bounds = [10, 80, 100, 32]
on_click = "save_click"

[[control]]
kind = "grid"
id = "grid"
bounds = [10, 120, 600, 300]
columns = [["รหัส", 80], ["ชื่อลูกค้า", 200]]
bind = { table = "customers", columns = ["id", "name"], keys = ["id"] }
"#;

    #[test]
    fn a_site_under_a_path() {
        let cargo = "[package]\nname = \"x\"\nbase = \"/no\"\n\n[package.metadata.phs]\ntitle = \"t\"\nbase = \"/phai/dash/\"\n";
        assert_eq!(base_of(cargo), "/phai/dash", "only the phs metadata's base, without its last slash");
        assert_eq!(stylesheet_at(&base_of(cargo)), "/phai/dash/phai-form.css");
        assert_eq!(stylesheet_at(""), STYLESHEET);
        for bad in ["\"/a/../b\"", "\"a\"", "\"/a b\"", "\"/a//b\"", "\"/a\\\"><x\""] {
            assert_eq!(base_of(&format!("[package.metadata.phs]\nbase = {bad}\n")), "", "{bad}");
        }
        let f = FormFile::parse(SRC).expect("the form reads");
        assert!(page_at(&f, "customer.phf", Some("main"), "/phai/dash").contains("href=\"/phai/dash/phai-form.css\""));
    }

    #[test]
    fn a_web_form_is_written_for_phs_form() {
        let f = FormFile::parse(SRC).expect("the form reads");
        assert!(is_phs(&f) && crate::surface::is_phai(&f), "the designer treats it as Phai's own form");
        assert_eq!(problems(&f), vec![]);
        assert_eq!(shown_ids(&f), ["said", "name", "save", "grid"]);
        let code = generate(&f, "customer.phf");
        assert!(code.contains("pub static FORM: phs_form::Form<'static> = phs_form::Form {"), "{code}");
        assert!(code.contains("phs_form::Control { kind: phs_form::Kind::Button, id: \"save\", text: \"บันทึก\""), "{code}");
        assert!(code.contains("phs_form::Control { kind: phs_form::Kind::List, id: \"grid\""), "a grid is a table: {code}");
        assert!(code.contains("    fn save_click(&mut self, ui: &mut phs_form::Ui, db: &crate::phs_site::Db, sender: &phs_form::Control) -> phs::Result<()> {"), "{code}");
        assert!(code.contains("    ui.bind_table(\"grid\", db, \"customers\", &[\"id\", \"name\"], &[\"id\"], phs_form::PER_PAGE)?;"), "{code}");
        assert!(code.contains("    ui.set_headings(\"grid\", &[\"รหัส\", \"ชื่อลูกค้า\"]);"), "{code}");
        assert!(code.contains("    ui.allow(\"grid\", phs_form::Edits { change: true, add: true, delete: true });\n    CustomerEvents::load(me, ui, db)?;"), "the grid's defaults, before load: {code}");
        assert!(code.contains("        \"save_click\" => me.save_click(ui, db, c),"));
        assert!(code.contains("pub fn load(req: &phs::Request, db: &crate::phs_site::Db) -> phs::Result<Page> {"));
        assert!(code.contains("pub fn post_form(req: &phs::Request, db: &crate::phs_site::Db) -> phs::Result<phs::Reply> {"));
        // put in the program's module by include!: no inner attributes, no `use`
        assert!(!code.contains("#!") && !code.lines().any(|l| l.starts_with("use ")), "{code}");
        let page = page(&f, "customer.phf", Some("main"));
        assert_eq!(page, "<?phs layout \"main\" ?>\n<?# Made by Phai Studio from customer.phf - do not change this file; change the form. ?>\n<?phs let title = \"ลูกค้า \\\"ประจำ\\\"\"; ?>\n<link rel=\"stylesheet\" href=\"/phai-form.css\">\n<?raw form ?>\n");
        // the theme over the plain page: each control as the page names it, the window the page
        let css = stylesheet(".phai-button.primary { background: #123456 }\n.phai-checkbox, .phai-edit:focus-within { color: red }\n.phai-window { background: #000 }\n@media (prefers-color-scheme: dark) {\n:root { --text: #fff }\n}");
        assert!(css.starts_with(PLAIN_CSS));
        let theme = &css[PLAIN_CSS.len()..];
        assert!(theme.contains(".phai-button.primary {"));
        assert!(theme.contains(".phai-checkbox, .phai-edit:focus-within, .phai-check, .phai-text:focus-within { color: red }"), "{theme}");
        assert!(theme.contains(".phai-window, body { background: #000 }") && theme.contains(":root { --text: #fff }"), "{theme}");
        let alone = super::page(&f, "customer.phf", None);
        assert!(alone.contains("<title>ลูกค้า \"ประจำ\"</title>") && alone.contains("<?raw form ?>"), "{alone}");
        let stub = user_stub(&f);
        assert!(stub.contains("include!(\"customer_ui.rs\");") && stub.contains("impl CustomerEvents for Customer {") && stub.contains("fn save_click(&mut self, _ui: &mut Ui, _db: &Db, _sender: &Control) -> Result<()> {"), "{stub}");
        // a kind a page cannot show is said, not left out quietly
        let timer = FormFile::parse(&format!("{SRC}\n[[control]]\nkind = \"timer\"\nid = \"tick\"\n")).unwrap_err();
        assert!(timer.message.starts_with("tick: a web form"), "{timer:?}");
        // a chart is shown (an SVG in the page, the program's data: phs_form::Ui::set_chart), as small as a phone
        let chart = FormFile::parse(&format!("{SRC}\n[[control]]\nkind = \"chart\"\nid = \"cpu\"\ntext = \"หน่วยประมวลผล\"\nbounds = [10, 300, 360, 120]\n")).expect("a chart on a web form");
        assert_eq!(problems(&chart), vec![]);
        assert!(generate(&chart, "customer.phf").contains("phs_form::Control { kind: phs_form::Kind::Chart, id: \"cpu\""));
        assert!(PLAIN_CSS.contains(".phai-chart { display: block; max-width: 100%;"));
    }
}
