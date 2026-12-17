//! The Properties of what is chosen on the design surface, the same on every system (docs/studio-on-linux.md,
//! step 4): a row for each property with its words now and how it is given (typed, chosen from a list, a
//! colour), and a property given words: the form changed as one step back. Lifted from Windows' Properties
//! (props.rs, ide.rs `apply_one`): the same names (WinForms'), the same rules for what each accepts - a
//! value that is not one of its kind changes nothing - and the rest of a kind's properties from phai-form's
//! table (`phai_form::props`), as Windows shows them. Several chosen: each of them takes it.

use phai_form::props::{self as table, Ty};
use phai_form::{Control, HasProps, Kind};

use crate::design::Design;

/// How a property's words are given.
#[derive(Clone, Debug, PartialEq)]
pub enum Editor {
    /// Typed.
    Text,
    /// Chosen from these words (true and false for a yes or no).
    Choice(Vec<String>),
    /// A colour as CSS writes it: typed, or chosen from these names.
    Colour(Vec<String>),
}

/// A row of Properties.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Its name in the file (`text`, `back_color`, `read_only`), the key [`apply`] takes.
    pub key: String,
    /// Its name as WinForms calls it (Text, BackColor, ReadOnly).
    pub label: &'static str,
    pub category: &'static str,
    /// Its words now (its default when it is not set).
    pub value: String,
    pub editor: Editor,
}

const COLOURS: [&str; 12] = ["", "white", "black", "#12855f", "#0078d4", "#d13438", "#ffb900", "#107c10", "#5c2d91", "#f3f3f3", "#605e5c", "transparent"];

fn colours() -> Editor {
    Editor::Colour(COLOURS.iter().map(|s| s.to_string()).collect())
}

fn yes_no() -> Editor {
    Editor::Choice(vec!["True".into(), "False".into()])
}

fn tf(b: bool) -> String {
    if b { "True" } else { "False" }.to_string()
}

fn row(key: &str, label: &'static str, category: &'static str, value: String, editor: Editor) -> Row {
    Row { key: key.to_string(), label, category, value, editor }
}

fn editor_of(ty: Ty) -> Editor {
    match ty {
        Ty::Bool => yes_no(),
        Ty::Choice(c) => Editor::Choice(c.iter().map(|s| s.to_string()).collect()),
        Ty::Color => colours(),
        _ => Editor::Text,
    }
}

/// The rows for control `c`: its own (as Windows' Properties lists them), then its kind's from the table.
fn control_rows(c: &Control) -> Vec<Row> {
    let [x, y, w, h] = c.rect();
    let mut v = vec![row("id", "(Name)", "Design", c.id.clone(), Editor::Text)];
    if c.kind.has_text() {
        v.push(row("text", "Text", "Appearance", c.text.clone().unwrap_or_default(), Editor::Text));
    }
    if !c.kind.is_component() {
        v.push(row("location", "Location", "Layout", format!("{x}, {y}"), Editor::Text));
        v.push(row("size", "Size", "Layout", format!("{w}, {h}"), Editor::Text));
        v.push(row("anchor", "Anchor", "Layout", c.anchor.clone().unwrap_or_else(|| "left top".into()), Editor::Choice(["left top", "left top right", "left top bottom", "left top right bottom", "left bottom", "right bottom", "right top", "left right bottom"].iter().map(|s| s.to_string()).collect())));
        v.push(row("dock", "Dock", "Layout", c.dock.clone().unwrap_or_else(|| "none".into()), Editor::Choice(phai_form::DOCKS.iter().map(|s| s.to_string()).collect())));
        v.push(row("enabled", "Enabled", "Behavior", tf(c.enabled != Some(false)), yes_no()));
        v.push(row("visible", "Visible", "Behavior", tf(c.visible != Some(false)), yes_no()));
        v.push(row("font_size", "Font size", "Appearance", c.font_size.map(|n| n.to_string()).unwrap_or_default(), Editor::Choice(["", "8", "9", "10", "11", "12", "14", "16", "18", "20", "24", "28", "36"].iter().map(|s| s.to_string()).collect())));
        v.push(row("bold", "Bold", "Appearance", tf(c.bold == Some(true)), yes_no()));
        v.push(row("back_color", "BackColor", "Appearance", c.back_color.clone().unwrap_or_default(), colours()));
        v.push(row("fore_color", "ForeColor", "Appearance", c.fore_color.clone().unwrap_or_default(), colours()));
        v.push(row("class", "Class", "Appearance", c.class.clone().unwrap_or_default(), Editor::Text));
        v.push(row("locked", "Locked", "Design", tf(c.locked == Some(true)), yes_no()));
    }
    if matches!(c.kind, Kind::Checkbox | Kind::Radio) {
        v.push(row("checked", "Checked", "Appearance", tf(c.checked == Some(true)), yes_no()));
    }
    if matches!(c.kind, Kind::Combo | Kind::ListBox | Kind::CheckedList) {
        v.push(row("items", "Items", "Data", c.items.join(", "), Editor::Text));
    }
    if c.kind == Kind::Tabs {
        v.push(row("tabs", "TabPages", "Data", c.tabs.join(", "), Editor::Text));
    }
    if c.kind.event().is_some() {
        v.push(row("event", "Event", "Events", c.handler().unwrap_or("").to_string(), Editor::Text));
    }
    for s in table::of_kind(c.kind) {
        let value = c.prop(s.name).map(table::text_of).unwrap_or_else(|| s.default.to_string());
        v.push(Row { key: s.name.to_string(), label: s.label, category: s.category, value, editor: editor_of(s.ty) });
    }
    v
}

/// The rows for the form itself.
fn form_rows(d: &Design) -> Vec<Row> {
    let f = &d.form.form;
    let mut v = vec![
        row("form.name", "(Name)", "Design", f.name.clone(), Editor::Text),
        row("form.title", "Text", "Appearance", f.title.clone(), Editor::Text),
        row("form.size", "Size", "Layout", format!("{}, {}", f.size[0], f.size[1]), Editor::Text),
        row("form.font_size", "Font size", "Appearance", f.font_size.map(|n| n.to_string()).unwrap_or_default(), Editor::Text),
    ];
    for s in table::FORM {
        let value = f.prop(s.name).map(table::text_of).unwrap_or_else(|| s.default.to_string());
        v.push(Row { key: format!("form.{}", s.name), label: s.label, category: s.category, value, editor: editor_of(s.ty) });
    }
    v
}

/// The rows Properties shows: the first chosen control's, or the form's when nothing is chosen.
pub fn rows(d: &Design) -> Vec<Row> {
    match d.selected.and_then(|i| d.form.control.get(i)) {
        Some(c) => control_rows(c),
        None => form_rows(d),
    }
}

/// Two numbers, "a, b" (or "a b", "a x b").
fn pair(text: &str) -> Option<(i32, i32)> {
    let mut n = text.split([',', ';', 'x', '×', ' ']).map(str::trim).filter(|p| !p.is_empty()).map(|p| p.parse::<i32>().ok());
    match (n.next(), n.next(), n.next()) {
        (Some(Some(a)), Some(Some(b)), None) => Some((a, b)),
        _ => None,
    }
}

fn is_snake(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit())
}

/// A colour as CSS writes it, or nothing; words that are not one: an error.
fn colour(text: &str) -> Result<Option<String>, String> {
    let t = text.trim();
    if t.is_empty() {
        Ok(None)
    } else if phai_ui::theme::parse_color(t).is_some() || phai_ui::theme::is_var_color(t) {
        Ok(Some(t.to_string()))
    } else {
        Err(format!("{t}: not a colour (#rrggbb, rgb(...), a CSS name)"))
    }
}

fn yes(text: &str) -> Result<bool, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" => Ok(true),
        "false" | "no" | "" => Ok(false),
        t => Err(format!("{t}: True or False")),
    }
}

/// Property `key` of one control given `text` (ide.rs's `apply_one`).
fn apply_to(c: &mut Control, key: &str, text: &str) -> Result<(), String> {
    let [x, y, w, h] = c.rect();
    let num = || text.trim().parse::<i32>().map_err(|_| format!("{}: a whole number", text.trim()));
    let list = || text.split(['\n', ',']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
    match key {
        "id" => {
            let id = text.trim();
            if !is_snake(id) {
                return Err(format!("{id}: a name of small letters, digits and _ (ok_button)"));
            }
            c.id = id.to_string();
        }
        "text" => c.text = Some(text.to_string()),
        "location" => {
            let (a, b) = pair(text).ok_or_else(|| format!("{text}: x, y"))?;
            c.bounds = Some([a, b, w, h]);
        }
        "size" => {
            let (a, b) = pair(text).ok_or_else(|| format!("{text}: width, height"))?;
            c.bounds = Some([x, y, a.max(1), b.max(1)]);
        }
        "anchor" => match phai_form::parse_anchor(Some(text.trim())) {
            Ok(a) => c.anchor = phai_form::anchor_text(a),
            Err(e) => return Err(e),
        },
        "dock" => {
            let d = text.trim();
            if !phai_form::DOCKS.contains(&d) {
                return Err(format!("{d}: {}", phai_form::DOCKS.join(", ")));
            }
            c.dock = (d != "none").then(|| d.to_string());
            if c.dock.is_none() && c.bounds.is_none() {
                let (dw, dh) = c.kind.default_size();
                c.bounds = Some([11, 11, dw.max(20), dh]);
            }
        }
        "enabled" => c.enabled = (!yes(text)?).then_some(false),
        "visible" => c.visible = (!yes(text)?).then_some(false),
        "locked" => c.locked = yes(text)?.then_some(true),
        "checked" => c.checked = yes(text)?.then_some(true),
        "bold" => c.bold = yes(text)?.then_some(true),
        "font_size" => {
            if text.trim().is_empty() {
                c.font_size = None;
            } else {
                let n = num()?;
                if !phai_form::FONT_POINTS.contains(&n) {
                    return Err(format!("{n}: 6 to 200"));
                }
                c.font_size = Some(n);
            }
        }
        "back_color" => c.back_color = colour(text)?,
        "fore_color" => c.fore_color = colour(text)?,
        "class" => c.class = (!text.trim().is_empty()).then(|| text.trim().to_string()),
        "items" => c.items = list(),
        "tabs" => c.tabs = list(),
        "event" => {
            let hd = text.trim();
            if !hd.is_empty() && !is_snake(hd) {
                return Err(format!("{hd}: a method's name of small letters, digits and _"));
            }
            c.set_handler((!hd.is_empty()).then(|| hd.to_string()));
        }
        name => {
            let s = table::find(c.kind, name).ok_or_else(|| format!("{name}: no such property of a {}", c.kind.name()))?;
            let v = table::parse(s, text).map_err(|_| format!("{}: not a value of {}", text.trim(), s.label))?;
            c.set_prop(name, v);
        }
    }
    Ok(())
}

/// Property `key` (a row's) given `text`: what is chosen takes it (each of several chosen; the form when
/// nothing is), as one step back. Words that are not a value of its kind change nothing and say why.
pub fn apply(d: &mut Design, key: &str, text: &str) -> Result<(), String> {
    if let Some(k) = key.strip_prefix("form.") {
        let mut f = d.form.clone();
        match k {
            "name" => {
                let n = text.trim();
                if !n.starts_with(|c: char| c.is_ascii_uppercase()) || !n.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return Err(format!("{n}: a name as MainWindow"));
                }
                f.form.name = n.to_string();
            }
            "title" => f.form.title = text.to_string(),
            "size" => {
                let (w, h) = pair(text).ok_or_else(|| format!("{text}: width, height"))?;
                if w < 120 || h < 80 {
                    return Err(format!("{w}, {h}: at least 120, 80"));
                }
                f.form.size = [w, h];
            }
            "font_size" => {
                f.form.font_size = if text.trim().is_empty() { None } else { Some(text.trim().parse::<i32>().ok().filter(|n| phai_form::FONT_POINTS.contains(n)).ok_or_else(|| format!("{}: 6 to 200", text.trim()))?) };
            }
            name => {
                let s = table::find_form(name).ok_or_else(|| format!("{name}: no such property of a form"))?;
                let v = table::parse(s, text).map_err(|_| format!("{}: not a value of {}", text.trim(), s.label))?;
                f.form.set_prop(name, v);
            }
        }
        d.edit(|form| form.form = f.form);
        return Ok(());
    }
    let chosen = d.selection();
    if chosen.is_empty() {
        return Err("nothing chosen".into());
    }
    // an id is one control's alone
    if key == "id" {
        let id = text.trim();
        let first = chosen[0];
        if d.form.control.iter().enumerate().any(|(i, c)| i != first && c.id == id) {
            return Err(format!("{id}: another control has it"));
        }
    }
    let mut changed: Vec<(usize, Control)> = Vec::new();
    for i in if key == "id" { vec![chosen[0]] } else { chosen } {
        let Some(c) = d.form.control.get(i) else { continue };
        let mut c = c.clone();
        apply_to(&mut c, key, text)?;
        changed.push((i, c));
    }
    d.edit(|f| {
        for (i, c) in changed {
            f.control[i] = c;
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use phai_form::FormFile;

    fn with_button() -> Design {
        let mut d = Design::new(FormFile::new("MainWindow"));
        d.add(Kind::Button, [10, 10, 75, 23]);
        d
    }

    #[test]
    fn a_button_s_text_is_changed_as_one_step_and_thai_stays() {
        let mut d = with_button();
        let rows = rows(&d);
        assert_eq!(rows[0].label, "(Name)");
        assert!(rows.iter().any(|r| r.key == "text" && r.value == "Button"));
        apply(&mut d, "text", "บันทึก").unwrap();
        assert_eq!(d.form.control[0].text.as_deref(), Some("บันทึก"));
        apply(&mut d, "size", "120, 30").unwrap();
        assert_eq!(d.form.control[0].rect(), [10, 10, 120, 30]);
        apply(&mut d, "back_color", "#12855f").unwrap();
        assert!(apply(&mut d, "back_color", "not a colour").is_err());
        assert_eq!(d.form.control[0].back_color.as_deref(), Some("#12855f"));
        d.undo();
        d.undo();
        assert_eq!(d.form.control[0].rect(), [10, 10, 75, 23]);
        assert_eq!(d.form.control[0].text.as_deref(), Some("บันทึก"));
    }

    #[test]
    fn the_table_s_properties_and_choices_are_offered() {
        let mut d = with_button();
        let rows = rows(&d);
        let dock = rows.iter().find(|r| r.key == "dock").unwrap();
        assert!(matches!(&dock.editor, Editor::Choice(c) if c.iter().any(|x| x == "fill")));
        assert!(rows.iter().any(|r| matches!(r.editor, Editor::Colour(_))));
        // a table property: chosen, or typed wrong
        let b = rows.iter().find(|r| matches!(r.editor, Editor::Choice(_)) && !["anchor", "dock", "enabled", "visible", "font_size", "bold", "locked"].contains(&r.key.as_str()));
        if let Some(b) = b {
            if let Editor::Choice(c) = &b.editor {
                apply(&mut d, &b.key, &c[c.len() - 1]).unwrap();
            }
        }
        assert!(apply(&mut d, "id", "Bad Name").is_err());
        apply(&mut d, "id", "save").unwrap();
        assert_eq!(d.form.control[0].id, "save");
    }

    #[test]
    fn several_chosen_each_take_it_and_the_form_has_its_own() {
        let mut d = with_button();
        d.add(Kind::Label, [10, 50, 60, 23]);
        d.select_many(&[0, 1]);
        apply(&mut d, "enabled", "False").unwrap();
        assert!(d.form.control.iter().all(|c| c.enabled == Some(false)));
        assert!(apply(&mut d, "id", "button1").is_err() || d.form.control[0].id == "button1");
        d.select(None);
        let rows = rows(&d);
        assert_eq!(rows[1].key, "form.title");
        apply(&mut d, "form.title", "หน้าต่างหลัก").unwrap();
        apply(&mut d, "form.size", "640, 480").unwrap();
        assert!(apply(&mut d, "form.size", "10, 10").is_err());
        assert_eq!(d.form.form.size, [640, 480]);
        assert_eq!(d.form.form.title, "หน้าต่างหลัก");
    }
}
