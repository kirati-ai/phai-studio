//! A form's words and its string tables (`<form>.<lang>.phs` beside it; docs/phaiform.md
//! "ตารางคำ", phai_surface::words). The form is written in its first language (Thai); every word
//! a person reads has a key, and each other language is a table of those keys.
//!
//! Keys: a control's words `ok.Text` (a combo's items, one a line, are its words), a menu's row
//! `menu.<menu>.<id>` (a row with no id: its place, `menu.main.3`, `menu.main.3.1` within it), the
//! form's title `form.Title`. Studio builds a form's tables into its `_ui.rs`; `phai-studio check`
//! counts what a table lacks and what it has that the form has no more.

use crate::model::{snake, FormFile, HasProps, Kind, MenuItem};

/// The language a form is written in: what a table never needs.
pub const FIRST: &str = "th";

/// A word of the form a person reads: its key, its words in the form's language, and its English
/// written in the form itself (`text_en`, `label_en`), if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub key: String,
    pub first: String,
    pub en: Option<String>,
}

/// Whether words need a translation: they have a letter (`100%`, `00:00`, `>` and `−` do not).
pub fn needs_words(s: &str) -> bool {
    s.chars().any(char::is_alphabetic)
}

/// A menu's name in code (`menu_<name>`) and in keys: its label, `&` and spaces left out, snake_case.
pub fn menu_name(label: &str) -> String {
    snake(&label.replace(['&', ' '], ""))
}

/// A control's words as a form for Phai OS has them: a combo's items one a line, else its text.
pub fn control_words(c: &crate::Control) -> String {
    if c.kind == Kind::Combo && !c.items.is_empty() {
        c.items.join("\n")
    } else {
        c.text.clone().unwrap_or_default()
    }
}

/// The key of menu `menu`'s row `it` at `place` (its position, `3` or `3.1`).
pub fn menu_key(menu: &str, it: &MenuItem, place: &str) -> String {
    match it.id.as_deref().filter(|i| !i.is_empty()) {
        Some(id) => format!("menu.{menu}.{id}"),
        None => format!("menu.{menu}.{place}"),
    }
}

fn menu_words(out: &mut Vec<Word>, menu: &str, items: &[MenuItem], place: &str) {
    for (i, it) in items.iter().enumerate() {
        if it.separator {
            continue;
        }
        let here = if place.is_empty() { i.to_string() } else { format!("{place}.{i}") };
        if let Some(l) = it.label.as_deref().filter(|l| !l.is_empty()) {
            out.push(Word { key: menu_key(menu, it, &here), first: l.to_string(), en: it.label_en.clone().filter(|e| !e.is_empty()) });
        }
        if let Some(d) = it.detail.as_deref().filter(|d| !d.is_empty()) {
            out.push(Word { key: format!("{}.detail", menu_key(menu, it, &here)), first: d.to_string(), en: None });
        }
        menu_words(out, menu, &it.items, &here);
    }
}

/// Every word of a form for Phai OS a person reads, in the form's order, each key once (the
/// first kept). Empty words are left out: there is nothing to translate.
pub fn words_of(f: &FormFile) -> Vec<Word> {
    let mut out = Vec::new();
    if !f.form.title.is_empty() {
        out.push(Word { key: "form.Title".into(), first: f.form.title.clone(), en: None });
    }
    for c in crate::surface::shown_controls(f) {
        let w = control_words(&c);
        // a ribbon: a word a command, not its whole text (phai_surface::ribbon::words_keys)
        if c.kind == Kind::Panel && c.class.as_deref().is_some_and(|k| k.split_whitespace().any(|k| k == "ribbon")) {
            for (key, first) in phai_surface::ribbon::words_keys(&phai_surface::ribbon::parse(&w), &c.id) {
                out.push(Word { key, first, en: None });
            }
            continue;
        }
        if !w.is_empty() {
            out.push(Word { key: format!("{}.Text", c.id), first: w, en: c.word("text_en").filter(|s| !s.is_empty()).map(str::to_string) });
        }
    }
    for m in &f.menu {
        menu_words(&mut out, &menu_name(&m.label), &m.items, "");
    }
    dialog_words(&mut out, f);
    sheet_words(&mut out, f);
    let mut seen = std::collections::HashSet::new();
    out.retain(|w| seen.insert(w.key.clone()));
    out
}

/// A dialog's part's key (`dialog.<dialog>.<id>`; a part with no id by its place, `dialog.<dialog>.p1.r2.c1`).
pub fn dialog_part_key(dialog: &str, page: usize, row: usize, col: usize, id: &str) -> String {
    if id.is_empty() || !phai_surface::words::is_key(id) {
        format!("dialog.{dialog}.p{}.r{}.c{}", page + 1, row + 1, col + 1)
    } else {
        format!("dialog.{dialog}.{id}")
    }
}

/// A Backstage piece's key (`sheet.<sheet>.<id>`; a piece with no id by its place, `sheet.<sheet>.n3`).
pub fn sheet_piece_key(sheet: &str, n: usize, id: &str) -> String {
    if id.is_empty() || !phai_surface::words::is_key(id) {
        format!("sheet.{sheet}.n{}", n + 1)
    } else {
        format!("sheet.{sheet}.{id}")
    }
}

/// The form's windows' words (2026-12-15, เอกสารไผ่'s session, for its English): each dialog's title, its two
/// buttons, its pages' names, and each part's label, hint and rows (`.items`, a row a line).
fn dialog_words(out: &mut Vec<Word>, f: &FormFile) {
    let mut put = |key: String, first: &str| {
        if !first.is_empty() {
            out.push(Word { key, first: first.to_string(), en: None });
        }
    };
    for d in &f.dialog {
        let n = &d.name;
        put(format!("dialog.{n}.Title"), &d.title);
        put(format!("dialog.{n}.ok"), d.ok.as_deref().unwrap_or("ตกลง"));
        put(format!("dialog.{n}.cancel"), d.cancel.as_deref().unwrap_or("ยกเลิก"));
        for (pi, p) in d.page.iter().enumerate() {
            put(format!("dialog.{n}.page{}", pi + 1), &p.label);
            for (ri, row) in p.rows.iter().enumerate() {
                for (ci, x) in row.iter().enumerate() {
                    let k = dialog_part_key(n, pi, ri, ci, &x.id);
                    put(k.clone(), &x.label);
                    put(format!("{k}.hint"), &x.hint);
                    put(format!("{k}.auto"), &x.auto);
                    if !x.items.is_empty() && x.items.iter().any(|i| needs_words(i)) {
                        put(format!("{k}.items"), &x.items.join("\n"));
                    }
                }
            }
        }
    }
}

/// The form's Backstage pages' words: each piece's label, hint, title and choices.
fn sheet_words(out: &mut Vec<Word>, f: &FormFile) {
    let mut put = |key: String, first: &str| {
        if !first.is_empty() {
            out.push(Word { key, first: first.to_string(), en: None });
        }
    };
    for s in &f.sheet {
        for (i, p) in s.pieces.iter().enumerate() {
            let k = sheet_piece_key(&s.name, i, &p.id);
            put(k.clone(), &p.label);
            put(format!("{k}.hint"), &p.hint);
            put(format!("{k}.title"), &p.title);
            for (j, c) in p.choices.iter().enumerate() {
                put(format!("{k}.c{}", j + 1), &c.words);
                put(format!("{k}.c{}.detail", j + 1), &c.detail);
            }
        }
    }
}

/// The form's words in `lang` as Studio builds them into its `_ui.rs`: the table's (`src`, the
/// `.phs`), else for English the form's own `text_en` / `label_en`; only keys the form has, only
/// words not empty; sorted by key.
pub fn table_for(f: &FormFile, lang: &str, src: Option<&str>) -> Vec<(String, String)> {
    let parsed = src.map(phai_surface::words::parse).unwrap_or_default();
    let mut out: Vec<(String, String)> = words_of(f)
        .into_iter()
        .filter_map(|w| {
            let from_table = parsed.get(&w.key).filter(|s| !s.is_empty()).map(str::to_string);
            let inline = if lang == "en" { w.en } else { None };
            from_table.or(inline).map(|t| (w.key, t))
        })
        .collect();
    out.sort();
    out
}

/// What a form's table in one language lacks, and has more.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub lang: String,
    /// Keys of words the form has that the table does not translate (nor the form's `text_en`).
    pub missing: Vec<String>,
    /// Keys in the table the form has no more (a control renamed or taken away).
    pub stale: Vec<String>,
    /// Lines the table could not read.
    pub problems: Vec<phai_surface::words::Problem>,
}

impl Report {
    /// Nothing to say.
    pub fn is_clean(&self) -> bool {
        self.missing.is_empty() && self.stale.is_empty() && self.problems.is_empty()
    }
}

/// Compares form `f` with its table in `lang` (`src`, the `.phs`'s text). A word with no letter
/// in it (`100%`) needs none.
pub fn compare(f: &FormFile, lang: &str, src: &str) -> Report {
    let parsed = phai_surface::words::parse(src);
    let words = words_of(f);
    let missing = words
        .iter()
        .filter(|w| needs_words(&w.first))
        .filter(|w| parsed.get(&w.key).is_none_or(str::is_empty) && !(lang == "en" && w.en.is_some()))
        .map(|w| w.key.clone())
        .collect();
    let keys: std::collections::HashSet<&str> = words.iter().map(|w| w.key.as_str()).collect();
    let stale = parsed.words.iter().filter(|(k, _)| !keys.contains(k.as_str())).map(|(k, _)| k.clone()).collect();
    Report { lang: lang.to_string(), missing, stale, problems: parsed.problems }
}

/// The tables beside form file `form` (`topbar.phf`: `topbar.en.phs`, `topbar.lo.phs`), each
/// its language and path, sorted by language. A folder that cannot be read has none.
pub fn tables_beside(form: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    let Some(stem) = form.file_name().and_then(|n| n.to_str()).and_then(crate::form_stem) else { return Vec::new() };
    let dir = form.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<(String, std::path::PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            let lang = phai_surface::words::language_of(&name, stem)?.to_string();
            (lang != FIRST).then(|| (lang, e.path()))
        })
        .collect();
    out.sort();
    out
}

/// A table for `lang` written whole: every word of the form in its order, each with its Thai
/// as a note above it; the words a table had (`old`) kept, else the form's own English, else
/// empty for a person to fill in. Keys `old` has that the form has no more are kept at the end,
/// under a note, for a person to move or remove.
pub fn write_table(f: &FormFile, lang: &str, old: Option<&str>) -> String {
    use phai_surface::words::escape;
    let parsed = old.map(phai_surface::words::parse).unwrap_or_default();
    let mut o = format!("# {} ({}) in {lang}: key = words, a line each (Phai Studio, docs/phaiform.md \"ตารางคำ\").\n", f.form.name, f.form.title);
    o.push_str("# An empty one shows the form's own words. \\n is a new line.\n\n");
    let words = words_of(f);
    for w in &words {
        let have = parsed.get(&w.key).map(str::to_string).or_else(|| if lang == "en" { w.en.clone() } else { None }).unwrap_or_default();
        o.push_str(&format!("# {}\n{} = {}\n", escape(&w.first), w.key, escape(&have)));
    }
    let keys: std::collections::HashSet<&str> = words.iter().map(|w| w.key.as_str()).collect();
    let stale: Vec<&(String, String)> = parsed.words.iter().filter(|(k, _)| !keys.contains(k.as_str())).collect();
    if !stale.is_empty() {
        o.push_str("\n# The form has these no more:\n");
        for (k, v) in stale {
            o.push_str(&format!("{k} = {}\n", escape(v)));
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"format = 1

[form]
name = "Bar"
title = "แถบ"
size = [400, 40]
platform = "phai"

[[control]]
kind = "button"
id = "ok"
text = "ตกลง"
text_en = "OK"
bounds = [0, 0, 80, 30]

[[control]]
kind = "label"
id = "level"
text = "100%"
bounds = [90, 0, 80, 30]

[[control]]
kind = "combo"
id = "scale"
items = ["ตามจอ", "200%"]
bounds = [180, 0, 100, 30]

[[menu]]
label = "file"
items = [
  { id = "new", label = "ใหม่", label_en = "New" },
  { separator = true },
  { label = "ซูม", items = [{ id = "zoom_in", label = "+" }, { id = "fit", label = "พอดี" }] },
]
"#;

    #[test]
    fn a_form_s_words_have_keys() {
        let f = FormFile::parse(SRC).unwrap();
        let keys: Vec<(String, String)> = words_of(&f).into_iter().map(|w| (w.key, w.first)).collect();
        let want = [("form.Title", "แถบ"), ("ok.Text", "ตกลง"), ("level.Text", "100%"), ("scale.Text", "ตามจอ\n200%"), ("menu.file.new", "ใหม่"), ("menu.file.2", "ซูม"), ("menu.file.zoom_in", "+"), ("menu.file.fit", "พอดี")];
        assert_eq!(keys, want.map(|(a, b)| (a.to_string(), b.to_string())));
    }

    #[test]
    fn a_table_is_compared_with_its_form() {
        let f = FormFile::parse(SRC).unwrap();
        let r = compare(&f, "en", "form.Title = Bar\nscale.Text = Fit\\n200%\nold.Text = Gone\nbad line\n");
        assert_eq!(r.missing, ["menu.file.2", "menu.file.fit"], "text_en / label_en count, 100% and + need none");
        assert_eq!(r.stale, ["old.Text"]);
        assert_eq!(r.problems.len(), 1);
        let lo = compare(&f, "lo", "");
        assert!(lo.missing.contains(&"ok.Text".to_string()), "text_en is English only");
        // built in: the table's words over the form's own English, sorted, nothing stale
        let t = table_for(&f, "en", Some("ok.Text = Okay\nold.Text = Gone\nmenu.file.2 =\n"));
        assert_eq!(t, [("menu.file.new".to_string(), "New".to_string()), ("ok.Text".into(), "Okay".into())]);
        assert!(table_for(&f, "lo", None).is_empty());
    }

    #[test]
    fn a_table_is_written_whole_and_read_back() {
        let f = FormFile::parse(SRC).unwrap();
        let t = write_table(&f, "en", Some("scale.Text = Fit\\n200%\nold.Text = Gone\n"));
        assert!(t.contains("# ตามจอ\\n200%\nscale.Text = Fit\\n200%\n"), "{t}");
        assert!(t.contains("ok.Text = OK\n"), "the form's own English: {t}");
        assert!(t.contains("menu.file.2 = \n"), "{t}");
        assert!(t.ends_with("# The form has these no more:\nold.Text = Gone\n"), "{t}");
        let back = phai_surface::words::parse(&t);
        assert!(back.problems.is_empty(), "{:?}", back.problems);
        assert_eq!(back.get("scale.Text"), Some("Fit\n200%"));
        assert_eq!(compare(&f, "en", &t).missing, ["form.Title", "menu.file.2", "menu.file.fit"]);
    }

    #[test]
    fn tables_are_found_beside_their_form() {
        let dir = std::env::temp_dir().join(format!("phai-form-phs-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for n in ["bar.phf", "bar.en.phs", "bar.lo.phs", "bar.th.phs", "bar.EN.phs", "barx.en.phs", "bar.en.phs.bak"] {
            std::fs::write(dir.join(n), "").unwrap();
        }
        let langs: Vec<String> = tables_beside(&dir.join("bar.phf")).into_iter().map(|t| t.0).collect();
        assert_eq!(langs, ["en", "lo"], "Thai is the form's own; a bad code is no language");
        assert!(tables_beside(&dir.join("none").join("x.phf")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
