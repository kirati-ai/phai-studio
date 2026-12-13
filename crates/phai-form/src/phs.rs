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
/// only hold others (left out; what they hold is shown) and a grid (an HTML table).
fn on_the_web(k: Kind) -> bool {
    matches!(
        k,
        Kind::Label | Kind::Button | Kind::Edit | Kind::Textarea | Kind::Checkbox | Kind::Combo | Kind::List | Kind::ListBox | Kind::Grid | Kind::Slider | Kind::Progress | Kind::Picture | Kind::Panel | Kind::Group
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
                format!("{}: a web form (platform = \"phs\") shows label, button, edit, textarea, checkbox, combo, list, grid, slider, progress, picture, panel and group; not this kind", c.id),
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
    let title = &f.form.title;
    let mut o = String::new();
    match layout {
        Some(l) => {
            let _ = writeln!(o, "<?phs layout {} ?>", lit(l));
            let _ = writeln!(o, "<?# Made by Phai Studio from {from} - do not change this file; change the form. ?>");
            let _ = writeln!(o, "<?phs let title = {}; ?>", lit(title));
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
            let _ = writeln!(o, "</head>");
            let _ = writeln!(o, "<body>");
            let _ = writeln!(o, "<?raw form ?>");
            let _ = writeln!(o, "</body>");
            let _ = writeln!(o, "</html>");
        }
    }
    o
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
        assert!(code.contains("        \"save_click\" => me.save_click(ui, db, c),"));
        assert!(code.contains("pub fn load(req: &phs::Request, db: &crate::phs_site::Db) -> phs::Result<Page> {"));
        assert!(code.contains("pub fn post_form(req: &phs::Request, db: &crate::phs_site::Db) -> phs::Result<phs::Reply> {"));
        // put in the program's module by include!: no inner attributes, no `use`
        assert!(!code.contains("#!") && !code.lines().any(|l| l.starts_with("use ")), "{code}");
        let page = page(&f, "customer.phf", Some("main"));
        assert_eq!(page, "<?phs layout \"main\" ?>\n<?# Made by Phai Studio from customer.phf - do not change this file; change the form. ?>\n<?phs let title = \"ลูกค้า \\\"ประจำ\\\"\"; ?>\n<?raw form ?>\n");
        let alone = super::page(&f, "customer.phf", None);
        assert!(alone.contains("<title>ลูกค้า \"ประจำ\"</title>") && alone.contains("<?raw form ?>"), "{alone}");
        let stub = user_stub(&f);
        assert!(stub.contains("include!(\"customer_ui.rs\");") && stub.contains("impl CustomerEvents for Customer {") && stub.contains("fn save_click(&mut self, _ui: &mut Ui, _db: &Db, _sender: &Control) -> Result<()> {"), "{stub}");
        // a kind a page cannot show is said, not left out quietly
        let timer = FormFile::parse(&format!("{SRC}\n[[control]]\nkind = \"timer\"\nid = \"tick\"\n")).unwrap_err();
        assert!(timer.message.starts_with("tick: a web form"), "{timer:?}");
    }
}
