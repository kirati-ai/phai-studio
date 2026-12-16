//! The code of a form for Phai OS: a `.phf` whose form says `platform = "phai"` (docs/phaiform.md,
//! "ฟอร์มของ Phai OS"). Its `_ui.rs` is not Windows controls but a `phai_surface::Form`, which
//! phai-display (Phai Desktop and Phai Server) lays out and draws itself in water-drop glass.
//!
//! The owner, 2026-12-04: "ทุก project ต้องผ่าน phai studio เราก็แก้ไขให้ phai studio ทำได้เหมือนๆ กับ
//! ที่แกทำ" - Phai OS's screens, made by hand in phai-os until now, are designed here as forms.

use std::fmt::Write;

use crate::{parse_anchor, snake, FormFile, HasProps, Kind};

/// The word in the form that makes it a form for Phai OS.
pub const PLATFORM: &str = "phai";

/// The CSS `cursor` keyword for a control's `cursor` (CSS's own words, or the Windows forms' older
/// ones: hand, ibeam, cross, no, size_all, size_we, size_ns); none for the default or a word not known.
pub fn css_cursor(v: &str) -> Option<&'static str> {
    const CSS: &[&str] = &[
        "none", "pointer", "context-menu", "help", "progress", "wait", "cell", "crosshair", "text", "vertical-text", "alias", "copy", "move", "no-drop", "not-allowed",
        "grab", "grabbing", "e-resize", "n-resize", "ne-resize", "nw-resize", "s-resize", "se-resize", "sw-resize", "w-resize", "ew-resize", "ns-resize", "nesw-resize",
        "nwse-resize", "col-resize", "row-resize", "all-scroll", "zoom-in", "zoom-out",
    ];
    let v = v.trim();
    Some(match v {
        "hand" => "pointer",
        "ibeam" => "text",
        "cross" => "crosshair",
        "no" => "not-allowed",
        "size_all" => "move",
        "size_we" => "ew-resize",
        "size_ns" => "ns-resize",
        other => CSS.iter().copied().find(|c| *c == other)?,
    })
}

/// A ready-made tool of the Toolbox's Surface and 3D group (docs/toolbox-surface-3d.md): a control
/// of a kind there is, its class set, at a size that suits it. Not a kind of its own: what it is
/// and what code calls are its kind's, its looks its class's (CLAUDE.md, "Phai Studio is the
/// eldest" 5 and 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ready {
    /// Its name on the Toolbox (English; Studio's words give the Thai).
    pub name: &'static str,
    pub kind: Kind,
    /// One of [`classes_for`] its kind.
    pub class: &'static str,
    /// Its size when put on the form with a click.
    pub size: (i32, i32),
}

/// The ready-made tools, in the Toolbox's order (it sorts them by name).
pub const READY: [Ready; 11] = [
    Ready { name: "Ribbon", kind: Kind::Panel, class: "ribbon", size: (640, 116) },
    Ready { name: "Backstage", kind: Kind::Panel, class: "backstage", size: (640, 400) },
    Ready { name: "App dock", kind: Kind::Panel, class: "dock", size: (480, 64) },
    Ready { name: "Launcher", kind: Kind::Panel, class: "launcher", size: (480, 320) },
    Ready { name: "Document", kind: Kind::Panel, class: "document", size: (480, 360) },
    Ready { name: "Card", kind: Kind::Panel, class: "card", size: (240, 140) },
    Ready { name: "Chips", kind: Kind::Panel, class: "chips", size: (320, 32) },
    Ready { name: "Ruler", kind: Kind::Panel, class: "ruler", size: (480, 24) },
    Ready { name: "Switch", kind: Kind::Checkbox, class: "switch", size: (110, 24) },
    Ready { name: "Segmented", kind: Kind::Combo, class: "segmented", size: (240, 28) },
    Ready { name: "App tile", kind: Kind::Picture, class: "app", size: (64, 64) },
];

/// A Backstage page (`[[sheet]]`) to begin from: a heading and a big button, named `name`.
pub fn new_sheet(name: &str) -> crate::SheetForm {
    let piece = |kind: &str, label: &str| crate::SheetPieceForm { kind: kind.into(), label: label.into(), ..Default::default() };
    let mut big = piece("big", "ทำ");
    big.id = format!("{name}_do");
    crate::SheetForm { name: name.into(), pieces: vec![piece("heading", "หน้าใหม่"), big] }
}

/// A settings window (`[[dialog]]`) to begin from: one page with a heading and a tick, named `name`.
pub fn new_dialog(name: &str) -> crate::DialogForm {
    let part = |kind: &str, id: &str, label: &str| crate::DialogPartForm { kind: kind.into(), id: id.into(), label: label.into(), ..Default::default() };
    crate::DialogForm {
        name: name.into(),
        title: "ตั้งค่า".into(),
        page: vec![crate::DialogPageForm { label: "ทั่วไป".into(), rows: vec![vec![part("heading", "", "ทั่วไป")], vec![part("tick", &format!("{name}_on"), "เปิดใช้")]] }],
        ..Default::default()
    }
}

/// A name for a new `[[sheet]]` or `[[dialog]]` that `taken` has not: `stem1`, `stem2`...
pub fn next_name(stem: &str, taken: &[&str]) -> String {
    (1..).map(|n| format!("{stem}{n}")).find(|n| !taken.contains(&n.as_str())).unwrap_or_default()
}

/// The classes phai-surface draws for each kind on a form for Phai OS: what Studio's Class offers
/// there, so a control of the Toolbox's own becomes a switch, a segmented choice, a dock... by its
/// class (the owner, 2026-12-06: "ทำไมไม่แก้ของเดิมให้ใช้ได้?").
pub fn classes_for(k: Kind) -> &'static [&'static str] {
    match k {
        Kind::Label => &["heading", "dim", "section", "right", "center", "float", "wrap"],
        Kind::Button => &["primary", "choice", "flat", "quiet", "nav", "danger", "owner"],
        Kind::Panel => &["dock", "launcher", "menubar", "document", "card", "group", "chips", "line", "field", "bar", "frame", "ribbon", "backstage", "ruler"],
        Kind::Group => &["group", "card"],
        Kind::Picture => &["app", "tile tile-green", "tile tile-blue", "tile tile-violet", "tile tile-orange", "tile tile-pink", "tile tile-teal", "tile tile-red", "tile tile-indigo", "tile tile-gray", "tile tile-slate"],
        Kind::Edit => &["password", "address"],
        Kind::List | Kind::ListBox => &["compact", "desktop"],
        Kind::Combo => &["segmented"],
        Kind::Checkbox => &["switch"],
        _ => &[],
    }
}

/// A control's classes as its `_ui.rs` has them: its own, `start-hidden` for `visible = false`
/// (phai-surface's [`Form::live`] hides it until the program shows it), and `cursor-<css>` for its `cursor`;
/// on Phai OS what its Windows properties mean there too: a text box with `password` is class
/// `password`, a group box with no class of its own is a settings group (`group`).
pub fn classes(c: &crate::Control) -> String {
    let mut own = c.class.as_deref().unwrap_or("").trim().to_string();
    let has = |own: &str, w: &str| own.split_whitespace().any(|x| x == w);
    if c.kind == Kind::Edit && c.password == Some(true) && !has(&own, "password") {
        own = format!("{own} password").trim().to_string();
    }
    if c.kind == Kind::Group && own.is_empty() {
        own = "group".into();
    }
    if c.visible == Some(false) && !has(&own, "start-hidden") {
        own = format!("{own} start-hidden").trim().to_string();
    }
    match c.word("cursor").and_then(css_cursor) {
        Some(css) if own.is_empty() => format!("cursor-{css}"),
        Some(css) => format!("{own} cursor-{css}"),
        None => own,
    }
}

/// A form for Phai OS whose menus were just designed (Studio's Menu bar, as on a Windows form): its
/// panel of class `menubar` names them, one title a line (`file | ไฟล์`), made at the top when it
/// has none. Titles that are no menu of `before` (a top bar's `start`) and the right end stay; a
/// menu's words stay as they were, a new one's are its name until changed.
pub fn sync_menubar(f: &mut FormFile, before: &[String]) {
    if !is_phai(f) {
        return;
    }
    let names: Vec<String> = f.menu.iter().map(|m| m.label.clone()).filter(|n| !n.trim().is_empty()).collect();
    let at = f.control.iter().position(|c| c.kind == Kind::Panel && c.class.as_deref().is_some_and(|k| k.split_whitespace().any(|x| x == "menubar")));
    let Some(at) = at.or_else(|| {
        if names.is_empty() {
            return None;
        }
        let id = f.next_id(Kind::Panel);
        let mut c = crate::Control::new(Kind::Panel, &id, [0, 0, f.form.size[0], 28]);
        c.class = Some("menubar".into());
        c.anchor = Some("left top right".into());
        f.control.insert(0, c);
        Some(0)
    }) else {
        return;
    };
    let text = f.control[at].text.clone().unwrap_or_default();
    let (mut left, mut right): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let mut on_right = false;
    let mut words: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line == ">" {
            on_right = true;
            continue;
        }
        let name = line.split('|').next().unwrap_or("").trim().to_string();
        if on_right {
            right.push(line.to_string());
        } else if names.contains(&name) || before.contains(&name) {
            words.insert(name, line.to_string());
        } else {
            left.push(line.to_string());
        }
    }
    left.extend(names.iter().map(|n| words.remove(n).unwrap_or_else(|| format!("{n} | {n}"))));
    if !right.is_empty() {
        left.push(">".into());
        left.extend(right);
    }
    f.control[at].text = Some(left.join("\n"));
}

/// A Windows toolbar glyph's name (`SAVE`, `REFRESH`) as one of Phai's icons (`save`, `restart`):
/// the few Phai names apart, the rest the same word in small letters.
pub fn icon_of(glyph: &str) -> String {
    let g = glyph.trim().to_ascii_uppercase();
    match g.as_str() {
        "NEW" | "ADD" => "add".into(),
        "OPEN" | "OPEN_FILE" | "FOLDER" => "folder".into(),
        "SAVE" | "SAVE_ALL" | "SAVE_FILE" => "save".into(),
        "REFRESH" => "restart".into(),
        "RENAME" => "edit".into(),
        "STOP" => "close".into(),
        "DOCUMENT" => "document".into(),
        "PICTURE" => "picture".into(),
        _ => g.to_ascii_lowercase().replace('_', "-"),
    }
}

/// The form's toolbar (`[[tool]]`) on Phai OS: a row of flat buttons, one a tool, as the Toolbox's
/// own Toolbar works on a Windows form (the owner: "ทำไมไม่แก้ของเดิมให้ใช้ได้?"). Each is the tool's
/// icon (its words when it has no glyph), calls the tool's method, and sits in a row under the menu
/// bar (or at the top); a separator is a little room. Not saved in the form: made from it each time.
pub fn toolbar_controls(f: &FormFile) -> Vec<crate::Control> {
    let top = toolbar_row(f)[1];
    let mut x = 6;
    let mut out = Vec::new();
    for (i, t) in f.toolbar.iter().enumerate() {
        if t.separator {
            x += 10;
            continue;
        }
        let words = if t.glyph.trim().is_empty() { t.label.clone() } else { String::new() };
        let w = if words.is_empty() { 34 } else { (words.chars().count() as i32 * 8 + 24).max(34) };
        let id = if t.id.is_empty() { format!("tool{i}") } else { format!("tool_{}", t.id) };
        let mut c = crate::Control::new(Kind::Button, &id, [x, top + 3, w, 30]);
        c.class = Some("flat".into());
        c.anchor = Some("left top".into());
        if !words.is_empty() {
            c.text = Some(words);
        }
        if !t.glyph.trim().is_empty() {
            c.image = Some(icon_of(&t.glyph));
        }
        if !t.id.is_empty() && !t.disabled {
            c.on_click = Some(t.id.clone());
        }
        x += w + 2;
        out.push(c);
    }
    out
}

/// The form's menu bar panel (class `menubar`) as designed, if it has one.
pub fn menubar_rect(f: &FormFile) -> Option<[i32; 4]> {
    f.control.iter().find(|c| c.kind == Kind::Panel && c.class.as_deref().is_some_and(|k| k.split_whitespace().any(|x| x == "menubar"))).and_then(|c| c.bounds)
}

/// Where the toolbar's row of buttons is on Phai OS: under the menu bar (or at the top), the
/// form's width, 36 high - where Studio designs it.
pub fn toolbar_row(f: &FormFile) -> [i32; 4] {
    let top = menubar_rect(f).map(|b| b[1] + b[3]).unwrap_or(0);
    [0, top, f.form.size[0], 36]
}

/// What a form for Phai OS shows: its controls phai-surface draws, then its toolbar's buttons.
pub fn shown_controls(f: &FormFile) -> Vec<crate::Control> {
    f.control.iter().filter(|c| kind_in(f, c.kind).is_some()).cloned().chain(toolbar_controls(f)).collect()
}

/// The controls' own looks as CSS, the last layer of a form for Phai OS's sheet (over Phai OS's own
/// and the form's theme): each control's own properties (BackColor, ForeColor, BorderColor, its
/// corners, bold, the Appearance properties written as CSS) as `#id { ... }`, then its looks in its
/// states from the Style tab (`#id:hover { ... }`) - as a Windows form has them.
pub fn own_sheet(f: &FormFile) -> String {
    let mut out = String::new();
    for c in &f.control {
        if let Some(decls) = c.own_css() {
            out.push_str(&format!("#{} {{ {decls} }}\n", c.id));
        }
    }
    out.push_str(&f.state_css());
    out
}

/// Whether `f` is a form for Phai OS.
pub fn is_phai(f: &FormFile) -> bool {
    f.form.word("platform") == Some(PLATFORM) || crate::phs::is_phs(f)
}

/// The kind phai-surface draws for a `.phf` kind, or none when it cannot yet.
pub fn kind_of(k: Kind) -> Option<&'static str> {
    Some(match k {
        Kind::Label => "Label",
        Kind::Button => "Button",
        Kind::Panel | Kind::Group => "Panel",
        Kind::Picture => "Picture",
        Kind::Progress => "Progress",
        Kind::Edit => "Edit",
        Kind::Textarea => "Text",
        Kind::Tabs => "Tabs",
        Kind::List | Kind::ListBox => "List",
        Kind::Combo => "Combo",
        // Look 2 (phai-os desktop/docs/look2.md): a switch or tick box, a slider
        Kind::Checkbox => "Check",
        Kind::Slider => "Slider",
        // phai-chart's, the program's data (phai-os's จัดการเซิร์ฟเวอร์ > ประสิทธิภาพ, 2026-12-11)
        Kind::Chart => "Chart",
        _ => return None,
    })
}

/// The kind phai-surface has for `k` on form `f`: on a web form (`platform = "phs"`) a grid is a
/// table, shown as an HTML table (phs_form::Ui::table, bind_table).
pub fn kind_in(f: &FormFile, k: Kind) -> Option<&'static str> {
    if crate::phs::is_phs(f) && k == Kind::Grid {
        return Some("List");
    }
    kind_of(k)
}

/// What a form for Phai OS holds that Phai OS cannot draw yet.
pub fn problems(f: &FormFile) -> Vec<(String, Option<String>)> {
    if crate::phs::is_phs(f) {
        return crate::phs::problems(f);
    }
    if !is_phai(f) {
        return Vec::new();
    }
    f.control
        .iter()
        .filter(|c| kind_of(c.kind).is_none())
        .map(|c| (format!("{}: a form for Phai OS (platform = \"phai\") holds label, button, panel, group, picture, progress, edit, textarea, tabs, list, combo, checkbox, slider and chart; not this kind yet", c.id), Some(c.id.clone())))
        .collect()
}

/// The anchor bits phai-surface keeps: left 1, top 2, right 4, bottom 8; 16 for none (centred).
fn anchor_bits(s: Option<&str>) -> u8 {
    let a = parse_anchor(s).unwrap_or_default();
    let bits = a.left as u8 | (a.top as u8) << 1 | (a.right as u8) << 2 | (a.bottom as u8) << 3;
    if bits == 0 {
        16
    } else {
        bits
    }
}

/// A Rust string literal that keeps Thai as it is (Rust's `{:?}` writes a vowel or tone mark as a
/// `\u` escape): only backslashes, quotes and control characters are escaped.
pub(crate) fn lit(s: &str) -> String {
    let mut o = String::from('"');
    for ch in s.chars() {
        match ch {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            c if c.is_control() => o.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// `<name>_ui.rs` of a form for Phai OS. `from` is the form file's name, for the header.
pub fn generate(f: &FormFile, from: &str) -> String {
    generate_with(f, from, &[], &[])
}

/// The name of the static holding a language's words: `WORDS_EN`, `WORDS_ZH_HANT`.
fn words_static(lang: &str) -> String {
    format!("WORDS_{}", lang.to_ascii_uppercase().replace('-', "_"))
}

/// As [`generate`], with the files the theme imports built in (a theme pack the project carries:
/// the name the sheet asks for, its `include_str!` path; codegen's `Options::theme_files`) and
/// the form's string tables (`tables`: each language and its `.phs`'s text; codegen's
/// `Options::words`).
pub fn generate_with(f: &FormFile, from: &str, theme_files: &[(String, String)], tables: &[(String, String)]) -> String {
    let name = &f.form.name;
    let events = format!("{name}Events");
    let mut o = String::new();
    let w = &mut o;
    let _ = writeln!(w, "// Made by Phai Studio from {from} - do not change this file; change the form.");
    let _ = writeln!(w, "// Everything here is written again on every save. A form for Phai OS (platform = \"phai\"):");
    let _ = writeln!(w, "// phai-surface lays it out and draws it in water-drop glass.");
    let _ = writeln!(w);
    let _ = writeln!(w, "#![allow(dead_code)]");
    let _ = writeln!(w);
    // a form with no controls yet (Phai Desktop's desktop.phf: its menu alone) names no kind
    if f.control.is_empty() {
        let _ = writeln!(w, "use phai_surface::{{Control, Form}};");
    } else {
        let _ = writeln!(w, "use phai_surface::{{Control, Form, Kind}};");
    }
    let _ = writeln!(w);
    write_form(w, f, "", "Form");
    // the window opens maximized (Properties > Window Style > WindowState): phai-app's Program
    // takes it as `fn maximized(&self) -> bool { MAXIMIZED }`; written only when set, so the forms
    // that do not set it are written as before
    if f.form.maximized == Some(true) {
        let _ = writeln!(w, "/// The window opens maximized (the form's `maximized`): the program's `maximized()` gives it.");
        let _ = writeln!(w, "pub const MAXIMIZED: bool = true;");
        let _ = writeln!(w);
    }
    // the form's words in its other languages: each table beside it (`<form>.<lang>.phs`), and
    // for English the controls' own text_en; built in, sorted, so a word is found by halving
    let mut langs: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for (lang, src) in tables {
        if phai_surface::words::is_language(lang) && lang != crate::strings::FIRST && !langs.iter().any(|l| l.0 == *lang) {
            langs.push((lang.clone(), crate::strings::table_for(f, lang, Some(src))));
        }
    }
    if !langs.iter().any(|l| l.0 == "en") {
        let inline = crate::strings::table_for(f, "en", None);
        if !inline.is_empty() {
            langs.push(("en".into(), inline));
        }
    }
    langs.sort_by(|a, b| a.0.cmp(&b.0));
    let names: Vec<String> = langs.iter().map(|l| lit(&l.0)).collect();
    let _ = writeln!(w, "/// The languages the form has words in besides its own (Thai): a table beside it each");
    let _ = writeln!(w, "/// (`<form>.<lang>.phs`), and English from its controls' `text_en` too.");
    let _ = writeln!(w, "pub const LANGUAGES: &[&str] = &[{}];", names.join(", "));
    let _ = writeln!(w);
    for (lang, words) in &langs {
        let _ = writeln!(w, "/// The form's words in {lang}, by key (`ok.Text`, `menu.file.new`), sorted.");
        let _ = writeln!(w, "pub static {}: phai_surface::words::Table = &[", words_static(lang));
        for (k, v) in words {
            let _ = writeln!(w, "    ({}, {}),", lit(k), lit(v));
        }
        let _ = writeln!(w, "];");
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "/// The form's words in `lang` (`en`); none when it has none in that language: its own then.");
    let _ = writeln!(w, "pub fn words(lang: &str) -> Option<phai_surface::words::Table> {{");
    if langs.is_empty() {
        // Not a match with only `_` (clippy's match_single_binding; phai-office keeps clippy clean).
        let _ = writeln!(w, "    let _ = lang;");
        let _ = writeln!(w, "    None");
    } else {
        let _ = writeln!(w, "    match lang {{");
        for (lang, _) in &langs {
            let _ = writeln!(w, "        {} => Some({}),", lit(lang), words_static(lang));
        }
        let _ = writeln!(w, "        _ => None,");
        let _ = writeln!(w, "    }}");
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// Shows the form in `lang` (`en`; empty, or one it has no words in: its own, Thai): every");
    let _ = writeln!(w, "/// word changes at once, on the next drawing.");
    let _ = writeln!(w, "pub fn set_language(live: &mut phai_surface::Live, lang: &str) {{");
    let _ = writeln!(w, "    live.set_words(lang, words(lang));");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// The form's title in the language of `table` (`live.words`).");
    let _ = writeln!(w, "pub fn title_in(table: Option<phai_surface::words::Table>) -> &'static str {{");
    let _ = writeln!(w, "    phai_surface::words::word(table, \"form.Title\", FORM.title)");
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    // its look: the form's theme (the project's theme.css) over Phai OS's own, then the controls' own
    let _ = writeln!(w, "/// The form's theme as designed (its `theme`, the project's sheet): laid over Phai OS's own look.");
    match f.form.theme.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(th) => {
            let _ = writeln!(w, "pub const THEME_CSS: &str = include_str!({});", lit(&th.replace('\\', "/")));
        }
        None => {
            let _ = writeln!(w, "pub const THEME_CSS: &str = \"\";");
        }
    }
    let _ = writeln!(w, "/// The controls' own looks (their properties, their states): over the theme.");
    let _ = writeln!(w, "pub const OWN_CSS: &str = {};", lit(&own_sheet(f)));
    let _ = writeln!(w, "/// The form's sheet, read once: `live.css = sheet()` (None: Phai OS's own look alone).");
    let _ = writeln!(w, "pub fn sheet() -> Option<std::sync::Arc<phai_surface::sheet::Sheet>> {{");
    let _ = writeln!(w, "    static SHEET: std::sync::OnceLock<Option<std::sync::Arc<phai_surface::sheet::Sheet>>> = std::sync::OnceLock::new();");
    if theme_files.is_empty() {
        let _ = writeln!(w, "    SHEET.get_or_init(|| phai_surface::sheet::layered(THEME_CSS, OWN_CSS)).clone()");
    } else {
        // the theme pack the project carries, put in place of its @import
        let _ = writeln!(w, "    SHEET.get_or_init(|| phai_surface::sheet::layered(&phai_surface::sheet::flatten(THEME_CSS, {}).unwrap_or_default(), OWN_CSS)).clone()", crate::codegen::theme_files_fn(theme_files));
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    menus(w, f);
    // a form with words in other languages: its windows take the program's language (words::language())
    dialogs(w, f, !langs.is_empty());
    sheets(w, f, !langs.is_empty());
    let clicks = clicks(f);
    let _ = writeln!(w, "/// What its controls do: the method each click calls, given the control clicked (as WinForms'");
    let _ = writeln!(w, "/// sender: buttons may share a method). Each does nothing until the program says.");
    let _ = writeln!(w, "pub trait {events} {{");
    for m in &clicks {
        let _ = writeln!(w, "    fn {m}(&mut self, sender: &Control) {{");
        let _ = writeln!(w, "        let _ = sender;");
        let _ = writeln!(w, "    }}");
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "/// Calls the method of the control clicked (from `FORM.hit`).");
    let _ = writeln!(w, "pub fn clicked<E: {events} + ?Sized>(events: &mut E, c: &Control) {{");
    if clicks.is_empty() {
        let _ = writeln!(w, "    let _ = (events, c);");
    } else {
        let _ = writeln!(w, "    match c.on_click {{");
        for m in &clicks {
            let _ = writeln!(w, "        {} => events.{m}(c),", lit(m));
        }
        let _ = writeln!(w, "        _ => {{}}");
        let _ = writeln!(w, "    }}");
    }
    let _ = writeln!(w, "}}");
    o
}

/// `pub static FORM` of the form: each control shown, as phai-surface has it. `p` is the path the
/// types are named by (`phs_form::` in a web form's `_ui.rs`, which is put in the page's own
/// module by `include!` and must not bring names of its own), `form_type` the static's type.
pub(crate) fn write_form(w: &mut String, f: &FormFile, p: &str, form_type: &str) {
    let name = &f.form.name;
    let _ = writeln!(w, "/// The form as designed.");
    let _ = writeln!(w, "pub static FORM: {form_type} = {p}Form {{");
    let _ = writeln!(w, "    name: {},", lit(name));
    let _ = writeln!(w, "    title: {},", lit(&f.form.title));
    let _ = writeln!(w, "    size: [{}, {}],", f.form.size[0], f.form.size[1]);
    let _ = writeln!(w, "    controls: &[");
    for c in shown_controls(f).iter() {
        let [x, y, cw, ch] = c.bounds.unwrap_or([0, 0, 80, 24]);
        // a combo's items go in its words, one a line (phai_surface::designed_items), and its
        // `on_change` is the method its choice calls
        let combo = c.kind == Kind::Combo;
        let words = if combo && !c.items.is_empty() { c.items.join("\n") } else { c.text.clone().unwrap_or_default() };
        // a slider's method is its `on_change` too (it moved)
        let method = if combo || c.kind == Kind::Slider { c.on_change.as_deref().or(c.on_click.as_deref()).unwrap_or("") } else { c.on_click.as_deref().unwrap_or("") };
        let _ = writeln!(
            w,
            "        {p}Control {{ kind: {p}Kind::{}, id: {}, text: {}, bounds: [{x}, {y}, {cw}, {ch}], anchor: {}, class: {}, image: {}, font_size: {}, bold: {}, on_click: {} }},",
            kind_in(f, c.kind).unwrap_or("Panel"),
            lit(&c.id),
            lit(&words),
            anchor_bits(c.anchor.as_deref()),
            lit(&classes(c)),
            lit(c.image.as_deref().unwrap_or("")),
            c.font_size.unwrap_or(0),
            c.bold.unwrap_or(false),
            lit(method),
        );
    }
    let _ = writeln!(w, "    ],");
    let _ = writeln!(w, "}};");
    let _ = writeln!(w);
}

/// The form's menus (`[[menu]]`), each a function giving its rows, for the program to open under
/// a button (`live.menu = Some(Menu::new(menu_main(), right, top))`); a row chosen reaches the
/// program as its id (phai-app's `Program::menu`). An item with items of its own is a row of small
/// buttons (zoom: − 100% +); a disabled one among them is words only (the program sets them).
fn menus(w: &mut String, f: &FormFile) {
    // a menu bar's titles name the menus (`file | ไฟล์`): the program gives phai-app this to open them
    if !f.menu.is_empty() {
        let _ = writeln!(w, "/// A menu by its name (`file` for `menu_file`), for a menu bar's titles (a panel of class `menubar`),");
        let _ = writeln!(w, "/// in English when `english` (`live.english()`).");
        let _ = writeln!(w, "pub fn menu_named(name: &str, english: bool) -> Option<Vec<phai_surface::MenuItem>> {{");
        let _ = writeln!(w, "    menu_named_in(name, if english {{ words(\"en\") }} else {{ None }})");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
        let _ = writeln!(w, "/// A menu by its name in the language of `table` (`live.words`; none: the form's own words).");
        let _ = writeln!(w, "pub fn menu_named_in(name: &str, table: Option<phai_surface::words::Table>) -> Option<Vec<phai_surface::MenuItem>> {{");
        let _ = writeln!(w, "    let _ = table;");
        let _ = writeln!(w, "    match name {{");
        for m in &f.menu {
            let name = crate::strings::menu_name(&m.label);
            let _ = writeln!(w, "        {} => Some(menu_{name}_in(table)),", lit(&name));
        }
        let _ = writeln!(w, "        _ => None,");
        let _ = writeln!(w, "    }}");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
    }
    for m in &f.menu {
        let name = crate::strings::menu_name(&m.label);
        let _ = writeln!(w, "/// The menu {:?} as designed.", m.label);
        let _ = writeln!(w, "pub fn menu_{name}() -> Vec<phai_surface::MenuItem> {{");
        let _ = writeln!(w, "    menu_{name}_in(None)");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
        let _ = writeln!(w, "/// The menu {:?}, in English when `english`.", m.label);
        let _ = writeln!(w, "pub fn menu_{name}_for(english: bool) -> Vec<phai_surface::MenuItem> {{");
        let _ = writeln!(w, "    menu_{name}_in(if english {{ words(\"en\") }} else {{ None }})");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
        let _ = writeln!(w, "/// The menu {:?} in the language of `table` (`live.words`; none: the form's own words).", m.label);
        let _ = writeln!(w, "pub fn menu_{name}_in(table: Option<phai_surface::words::Table>) -> Vec<phai_surface::MenuItem> {{");
        let _ = writeln!(w, "    use phai_surface::MenuItem;");
        let _ = writeln!(w, "    use phai_surface::words::word;");
        let _ = writeln!(w, "    let _ = table;");
        let _ = writeln!(w, "    vec![");
        // each row's words looked up by its key, the form's own when the table has none
        let words = |it: &crate::MenuItem, place: &str| -> String {
            let th = it.label.as_deref().unwrap_or("");
            if th.is_empty() {
                return lit(th);
            }
            format!("word(table, {}, {})", lit(&crate::strings::menu_key(&name, it, place)), lit(th))
        };
        for (i, it) in m.items.iter().enumerate() {
            let id = it.id.as_deref().unwrap_or("");
            let here = i.to_string();
            let label = &words(it, &here);
            if it.separator {
                let _ = writeln!(w, "        MenuItem::line(),");
            } else if it.id.is_none() && it.items.is_empty() {
                // words alone: a heading over the rows that follow
                let _ = writeln!(w, "        MenuItem::heading({label}),");
            } else if !it.items.is_empty() {
                let parts: Vec<String> = it.items.iter().enumerate().map(|(j, p)| format!("({}, {})", lit(if p.disabled { "" } else { p.id.as_deref().unwrap_or("") }), words(p, &format!("{i}.{j}")))).collect();
                let _ = writeln!(w, "        MenuItem::new({}, {}).icon({}).parts(&[{}]),", lit(id), label, lit(it.glyph.as_deref().unwrap_or("")), parts.join(", "));
            } else {
                // its classes, and off (`disabled`), only when said, so no other form's code changes
                let class = it.class.as_deref().filter(|c| !c.trim().is_empty()).map(|c| format!(".class({})", lit(c.trim()))).unwrap_or_default();
                let off = if it.disabled { ".off(true)" } else { "" };
                let detail = it.detail.as_deref().filter(|d| !d.is_empty()).map(|d| format!(".detail({})", format_args!("word(table, {}, {})", lit(&format!("{}.detail", crate::strings::menu_key(&name, it, &here))), lit(d)))).unwrap_or_default();
                let _ = writeln!(w, "        MenuItem::new({}, {}).icon({}).keys({}){class}{off}{detail},", lit(id), label, lit(it.glyph.as_deref().unwrap_or("")), lit(it.key.as_deref().unwrap_or("")));
            }
        }
        let _ = writeln!(w, "    ]");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
    }
}

/// The form's settings windows (`[[dialog]]`), each a function giving the window as designed.
/// A form's words as code: the literal, or with tables (`tables`) its look-up in the program's language (`t`).
fn worded(tables: bool, key: &str, first: &str) -> String {
    if tables && !first.is_empty() {
        format!("phai_surface::words::word(t, {}, {})", lit(key), lit(first))
    } else {
        lit(first)
    }
}

fn dialogs(w: &mut String, f: &FormFile, tables: bool) {
    let num = |v: f64| {
        let s = format!("{v:?}");
        if s.contains('.') || s.contains('e') || s.contains("inf") || s.contains("NaN") { s } else { format!("{s}.0") }
    };
    for d in &f.dialog {
        let _ = writeln!(w, "/// The window \"{}\" as designed: its pages, then its two buttons (ids `{}:cancel`, `{}:ok`).", d.title.replace(['\n', '\r'], " "), d.name, d.name);
        let _ = writeln!(w, "pub fn dialog_{}() -> phai_surface::Dialog {{", d.name);
        let _ = writeln!(w, "    use phai_surface::dialogparts::{{Page, Part}};");
        if tables {
            let _ = writeln!(w, "    let t = words(&phai_surface::words::language());");
        }
        let n = &d.name;
        let _ = writeln!(w, "    let pages = vec![");
        for (pi, p) in d.page.iter().enumerate() {
            let _ = writeln!(w, "        Page::new({})", worded(tables, &format!("dialog.{n}.page{}", pi + 1), &p.label));
            for (ri, row) in p.rows.iter().enumerate() {
                let parts: Vec<String> = row
                    .iter()
                    .enumerate()
                    .map(|(ci, x)| {
                        let key = crate::strings::dialog_part_key(n, pi, ri, ci, &x.id);
                        let (id, label) = (lit(&x.id), worded(tables, &key, &x.label));
                        let listed = x.items.iter().map(|i| lit(i)).collect::<Vec<_>>().join(", ");
                        let translated = tables && x.items.iter().any(|i| crate::strings::needs_words(i));
                        let items = if translated { format!("phai_surface::words::items(t, {}, &[{listed}])", lit(&format!("{key}.items"))) } else { format!("[{listed}]") };
                        let chosen = x.chosen.map(|c| format!("Some({c})")).unwrap_or_else(|| "None".into());
                        let (step, min, max) = (num(x.step.unwrap_or(1.0)), num(x.min.unwrap_or(0.0)), num(x.max.unwrap_or(f64::from(i32::MAX))));
                        let mut s = match x.kind.as_str() {
                            "heading" | "words" if !x.id.is_empty() => format!("Part::{}({label}).named({id})", x.kind),
                            "value" => format!("Part::words({label}).named({id}).value()"),
                            "heading" => format!("Part::heading({label})"),
                            "words" => format!("Part::words({label})"),
                            "text" => format!("Part::text({id}, {label}, {})", lit(&x.text)),
                            "number" => match x.value {
                                Some(v) => format!("Part::number({id}, {label}, {}, {}, {step}, {min}, {max}, {})", num(v), lit(&x.text), x.digits),
                                None => format!("Part::number_blank({id}, {label}, {}, {step}, {min}, {max}, {})", lit(&x.text), x.digits),
                            },
                            "choice" => format!("Part::choice({id}, {label}, &{items}, {chosen})"),
                            // a list the program fills (the fonts on the machine) may be designed empty
                            "list" if translated => format!("Part::list({id}, {label}, {items}.into_iter().map(str::to_string).collect(), {chosen}, {}, {})", x.rows.max(1), x.faces),
                            "list" => format!("Part::list({id}, {label}, vec![{}], {chosen}, {}, {})", x.items.iter().map(|i| format!("{}.to_string()", lit(i))).collect::<Vec<_>>().join(", "), x.rows.max(1), x.faces),
                            "colour" => format!("Part::colour({id}, {label}, None, {})", worded(tables, &format!("{key}.auto"), &x.auto)),
                            "tick" => format!("Part::tick({id}, {label}, {})", x.on),
                            "button" => format!("Part::button({id}, {label})"),
                            _ => format!("Part::own({id}, {label}, {})", x.rows.max(1)),
                        };
                        if x.weight > 1 {
                            s.push_str(&format!(".weight({})", x.weight));
                        }
                        if x.off {
                            s.push_str(".off(true)");
                        }
                        if x.kind == "list" && !x.hint.is_empty() {
                            s.push_str(&format!(".hint({})", worded(tables, &format!("{key}.hint"), &x.hint)));
                        }
                        if x.mixed && x.kind == "tick" {
                            s.push_str(".mixed(false)");
                        }
                        if x.no_fill && x.kind == "colour" {
                            s.push_str(".no_fill()");
                        }
                        if x.visible == Some(false) {
                            s.push_str(".hidden(true)");
                        }
                        s
                    })
                    .collect();
                let _ = writeln!(w, "            .row(vec![{}])", parts.join(", "));
            }
            let _ = writeln!(w, "            ,");
        }
        let _ = writeln!(w, "    ];");
        let (cancel, ok) = (d.cancel.as_deref().unwrap_or("ยกเลิก"), d.ok.as_deref().unwrap_or("ตกลง"));
        let (title, cancel, ok) = (worded(tables, &format!("dialog.{n}.Title"), &d.title), worded(tables, &format!("dialog.{n}.cancel"), cancel), worded(tables, &format!("dialog.{n}.ok"), ok));
        let _ = writeln!(w, "    let mut d = phai_surface::Dialog::with_pages({title}, pages, {}, {cancel}, {ok});", d.width);
        let _ = writeln!(w, "    d.buttons = vec![({}.to_string(), {cancel}.to_string()), ({}.to_string(), {ok}.to_string())];", lit(&format!("{}:cancel", d.name)), lit(&format!("{}:ok", d.name)));
        if d.top != 0 {
            let _ = writeln!(w, "    d.top = {};", d.top);
        }
        let _ = writeln!(w, "    d");
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
    }
}

/// The form's Backstage pages (`[[sheet]]`), each a function giving the page as designed.
fn sheets(w: &mut String, f: &FormFile, tables: bool) {
    let num = |v: f64| {
        let s = format!("{v:?}");
        if s.contains('.') || s.contains('e') || s.contains("inf") || s.contains("NaN") { s } else { format!("{s}.0") }
    };
    for s in &f.sheet {
        let _ = writeln!(w, "/// The Backstage page \"{}\" as designed: its column of pieces (the program adds what only it knows).", s.name);
        let _ = writeln!(w, "pub fn sheet_{}() -> phai_surface::backstage::Sheet {{", s.name);
        let _ = writeln!(w, "    #[allow(unused_imports)]");
        let _ = writeln!(w, "    use phai_surface::backstage::{{Choice, Piece, Sheet}};");
        if tables {
            let _ = writeln!(w, "    let t = words(&phai_surface::words::language());");
            let _ = writeln!(w, "    let _ = t;");
        }
        let _ = writeln!(w, "    Sheet::new({})", lit(&s.name));
        for (i, p) in s.pieces.iter().enumerate() {
            let key = crate::strings::sheet_piece_key(&s.name, i, &p.id);
            let (id, label) = (lit(&p.id), worded(tables, &key, &p.label));
            let mut piece = match p.kind.as_str() {
                "heading" => format!("Piece::heading({label})"),
                "words" => format!("Piece::words({label})"),
                "big" => format!("Piece::big({id}, {label}, {})", lit(&p.icon)),
                "number" => format!("Piece::number({id}, {label}, {}, {}, {})", num(p.value.unwrap_or(0.0)), num(p.min.unwrap_or(0.0)), num(p.max.unwrap_or(f64::from(i32::MAX)))),
                "text" => format!("Piece::text({id}, {label}, {}, {})", lit(&p.text), worded(tables, &format!("{key}.hint"), &p.hint)),
                "pick" => {
                    let rows: Vec<String> = p
                        .choices
                        .iter()
                        .enumerate()
                        .map(|(j, c)| format!("Choice::new({}, {}, {})", lit(&c.icon), worded(tables, &format!("{key}.c{}", j + 1), &c.words), worded(tables, &format!("{key}.c{}.detail", j + 1), &c.detail)))
                        .collect();
                    format!("Piece::pick({id}, vec![{}], {})", rows.join(", "), p.chosen)
                }
                _ => format!("Piece::link({id}, {label})"),
            };
            // a heading or words line given an id: the program changes its words (`set_text`)
            if matches!(p.kind.as_str(), "heading" | "words") && !p.id.is_empty() {
                piece.push_str(&format!(".named({id})"));
            }
            if p.kind == "words" && !p.title.is_empty() {
                piece.push_str(&format!(".titled({})", worded(tables, &format!("{key}.title"), &p.title)));
            }
            if p.beside {
                piece.push_str(".beside()");
            }
            if p.off {
                piece.push_str(".off(true)");
            }
            let _ = writeln!(w, "        .piece({piece})");
        }
        let _ = writeln!(w, "}}");
        let _ = writeln!(w);
    }
}

/// The methods the form's clicks call, each once, in the form's order.
pub(crate) fn clicks(f: &FormFile) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in shown_controls(f).iter() {
        let m = if matches!(c.kind, Kind::Combo | Kind::Slider) { c.on_change.as_deref().or(c.on_click.as_deref()) } else { c.on_click.as_deref() };
        if let Some(m) = m.filter(|m| !m.is_empty()) {
            if !out.iter().any(|x| x == m) {
                out.push(m.to_string());
            }
        }
    }
    out
}

/// `<name>.rs`, made once: the program's own code for what the controls do.
pub fn user_stub(f: &FormFile) -> String {
    let name = &f.form.name;
    let file = snake(name);
    let mut o = String::new();
    let w = &mut o;
    let _ = writeln!(w, "//! {name}: what its controls do. Phai Studio made this file once; it is yours.");
    let _ = writeln!(w, "//! The form itself is in {file}_ui.rs, which Phai Studio writes from {file}.phf.");
    let _ = writeln!(w);
    let _ = writeln!(w, "use crate::{file}_ui::{name}Events;");
    let _ = writeln!(w, "use phai_surface::Control;");
    let _ = writeln!(w);
    let _ = writeln!(w, "#[derive(Default)]");
    let _ = writeln!(w, "pub struct {name} {{}}");
    let _ = writeln!(w);
    let _ = writeln!(w, "impl {name}Events for {name} {{");
    for (i, m) in clicks(f).iter().enumerate() {
        if i > 0 {
            let _ = writeln!(w);
        }
        let _ = writeln!(w, "    fn {m}(&mut self, _sender: &Control) {{}}");
    }
    let _ = writeln!(w, "}}");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each ready-made tool is a kind phai-surface draws, with a class of that kind's own; names
    /// differ; the starting Backstage page and settings window use only the pieces and parts there
    /// are, and a new name skips the names taken.
    #[test]
    fn ready_tools_are_kinds_with_their_classes() {
        let mut names = std::collections::HashSet::new();
        for r in READY {
            assert!(kind_of(r.kind).is_some(), "{r:?}");
            assert!(classes_for(r.kind).contains(&r.class), "{r:?}");
            assert!(names.insert(r.name), "{} twice", r.name);
            assert!(r.size.0 > 0 && r.size.1 > 0);
        }
        assert!(new_sheet("s").pieces.iter().all(|p| crate::SHEET_PIECES.contains(&p.kind.as_str())));
        assert!(new_dialog("d").page.iter().flat_map(|p| p.rows.iter().flatten()).all(|p| crate::DIALOG_PARTS.contains(&p.kind.as_str())));
        assert_eq!(next_name("sheet", &["sheet1", "sheet3"]), "sheet2");
        assert_eq!(next_name("dialog", &[]), "dialog1");
    }

    /// What Surface and 3D puts on a form for Phai OS: every ready-made tool with its class, a
    /// Backstage page and a settings window. The form has no problems, keeps all of it through its
    /// text, and its code has the page and the window as functions.
    #[test]
    fn what_surface_and_3d_puts_on_a_form_is_whole() {
        let mut f = FormFile::parse(SRC).unwrap();
        for (i, r) in READY.iter().enumerate() {
            let mut c = crate::Control::new(r.kind, &format!("ready{i}"), [10, 10 + i as i32 * 30, r.size.0, r.size.1]);
            c.class = Some(r.class.to_string());
            f.control.push(c);
        }
        f.sheet.push(new_sheet("sheet1"));
        f.dialog.push(new_dialog("dialog1"));
        assert!(problems(&f).is_empty(), "{:?}", problems(&f));
        let again = FormFile::parse(&f.to_toml()).unwrap();
        assert_eq!(again, f);
        let code = generate(&f, "t.phf");
        assert!(code.contains("pub fn sheet_sheet1()") && code.contains("dialog_dialog1()"), "{code}");
        for r in READY {
            assert!(code.contains(&format!("\"{}\"", r.class)) || code.contains(r.class), "{}", r.class);
        }
    }

    /// A form with a Backstage page that is wrong three ways: a piece of no kind, a big button with no id, two
    /// pieces of one id.
    fn src_sheet_bad(src: &str) -> String {
        format!("{src}\n[[sheet]]\nname = \"bad\"\npieces = [\n  {{ kind = \"button\", id = \"b\" }},\n  {{ kind = \"big\", label = \"x\" }},\n  {{ kind = \"link\", id = \"l\", label = \"a\" }},\n  {{ kind = \"link\", id = \"l\", label = \"b\" }},\n]\n")
    }

    const SRC: &str = r#"
format = 1

[form]
name = "ServerManager"
title = "จัดการเซิร์ฟเวอร์"
size = [800, 520]
platform = "phai"

[[control]]
kind = "button"
id = "overview"
text = "ภาพรวม"
class = "nav"
image = "ok"
bounds = [10, 16, 200, 38]
on_click = "page_overview"

[[control]]
kind = "label"
id = "title"
text = "ภาพรวม"
class = "heading"
bounds = [236, 20, 540, 36]
anchor = "left top right"

[[control]]
kind = "panel"
id = "page"
bounds = [236, 70, 540, 430]
anchor = "all"

[[control]]
kind = "button"
id = "restart"
text = "เริ่มเครื่องใหม่"
bounds = [600, 470, 180, 38]
anchor = "none"
on_click = "restart"
"#;

    /// A form for Phai OS becomes a phai_surface::Form, its clicks a trait and a dispatcher.
    #[test]
    fn a_phai_form_is_written_for_phai_surface() {
        let f = FormFile::parse(SRC).expect("the form reads");
        assert!(is_phai(&f));
        assert_eq!(problems(&f), vec![]);
        let code = generate(&f, "server_manager.phf");
        assert!(code.contains("pub static FORM: Form = Form {"), "{code}");
        assert!(code.contains("title: \"จัดการเซิร์ฟเวอร์\","), "Thai kept as it is: {code}");
        assert!(code.contains(r#"Control { kind: Kind::Button, id: "overview", text: "ภาพรวม", bounds: [10, 16, 200, 38], anchor: 3, class: "nav", image: "ok", font_size: 0, bold: false, on_click: "page_overview" },"#), "{code}");
        assert!(code.contains("anchor: 7, class: \"heading\""), "left top right is 1 + 2 + 4");
        assert!(code.contains("kind: Kind::Panel, id: \"page\", text: \"\", bounds: [236, 70, 540, 430], anchor: 15,"));
        assert!(code.contains("anchor: 16,"), "none: centred");
        assert!(code.contains("pub trait ServerManagerEvents {\n    fn page_overview(&mut self, sender: &Control) {\n        let _ = sender;\n    }\n"), "{code}");
        assert!(code.contains("        \"restart\" => events.restart(c),"));
        let en = generate(&FormFile::parse(&SRC.replace("text = \"เริ่มเครื่องใหม่\"", "text = \"เริ่มเครื่องใหม่\"\ntext_en = \"Restart\"")).unwrap(), "x.phf");
        assert!(en.contains("pub static WORDS_EN: phai_surface::words::Table = &[\n    (\"restart.Text\", \"Restart\"),\n];"), "{en}");
        assert!(en.contains("pub const LANGUAGES: &[&str] = &[\"en\"];"), "{en}");
        assert!(code.contains("pub const LANGUAGES: &[&str] = &[];") && code.contains("    let _ = lang;\n    None\n}") && !code.contains("match lang"), "no words in another language: {code}");
        assert_eq!(lit("ก\"\\ข\n"), "\"ก\\\"\\\\ข\\n\"", "quotes, backslashes and new lines escaped");
        // the program's own file, once
        let stub = user_stub(&f);
        assert!(stub.contains("use crate::server_manager_ui::ServerManagerEvents;"));
        assert!(stub.contains("impl ServerManagerEvents for ServerManager {\n    fn page_overview(&mut self, _sender: &Control) {}\n\n    fn restart(&mut self, _sender: &Control) {}\n}"), "{stub}");
        // a Windows form is not one (and a Windows button has no icon of its own: the check says so)
        let win = SRC.replace("platform = \"phai\"\n", "");
        assert!(FormFile::parse(&win).is_err_and(|e| e.message == "image does not belong on a button"));
        let win = FormFile::parse(&win.replace("image = \"ok\"\n", "")).unwrap();
        assert!(!is_phai(&win));
        assert!(code.contains("use phai_surface::{Control, Form, Kind};"));
        // a form with no controls yet (Phai Desktop's desktop, its menu alone) names no kind: its
        // code builds without a warning
        let bare = FormFile::parse("format = 1\n\n[form]\nname = \"Desktop\"\ntitle = \"เดสก์ท็อป\"\nsize = [1280, 800]\nplatform = \"phai\"\n").unwrap();
        let code = generate(&bare, "desktop.phf");
        assert!(code.contains("use phai_surface::{Control, Form};\n") && code.contains("    controls: &[\n    ],"), "{code}");
    }

    /// A form for Phai OS that opens maximized (ใบไผ่, the owner 2026-12-09: "เปิดโปรแกรมมา ให้
    /// maximized เลย"): `maximized = true` in its [form] is written as MAXIMIZED, which phai-app's
    /// Program gives; a form without it, or with it false, is written as before (no MAXIMIZED).
    #[test]
    fn a_phai_form_that_opens_maximized_says_so() {
        let f = FormFile::parse(&SRC.replace("[form]
", "[form]
maximized = true
")).unwrap();
        assert_eq!(f.form.maximized, Some(true));
        let code = generate(&f, "x.phf");
        assert!(code.contains("}};

/// The window opens maximized".replace("}};", "};").as_str()), "{code}");
        assert!(code.contains("pub const MAXIMIZED: bool = true;"), "{code}");
        let plain = generate(&FormFile::parse(SRC).unwrap(), "x.phf");
        assert!(!plain.contains("MAXIMIZED"));
        let no = generate(&FormFile::parse(&SRC.replace("[form]
", "[form]
maximized = false
")).unwrap(), "x.phf");
        assert_eq!(no, plain, "false is as not set");
        // the form saved again keeps it
        assert!(f.to_toml().contains("maximized = true"), "{}", f.to_toml());
    }

    /// A settings window designed in the form (Excel's Format Cells): its pages of rows of parts
    /// written as a function, the buttons' ids named by the window; a part of no known kind and a
    /// name that makes no function are refused with their lines; saved again it comes back the same.
    #[test]
    fn a_settings_window_of_pages_is_written_as_a_function() {
        let src = format!(
            "{SRC}\n[[dialog]]\nname = \"format_cells\"\ntitle = \"จัดรูปแบบเซลล์\"\nwidth = 600\ntop = 60\n\n[[dialog.page]]\nlabel = \"ตัวเลข\"\nrows = [\n  [{{ kind = \"list\", id = \"fc_cat\", label = \"ประเภท\", items = [\"ทั่วไป\", \"ตัวเลข\"], chosen = 0, rows = 8 }}, {{ kind = \"own\", id = \"fc_sample\", label = \"ตัวอย่าง\", rows = 40, weight = 2 }}],\n  [{{ kind = \"number\", id = \"fc_dec\", label = \"ตำแหน่งทศนิยม\", value = 2.0, min = 0.0, max = 30.0 }}, {{ kind = \"tick\", id = \"fc_sep\", label = \"ใช้ตัวคั่นหลักพัน (,)\" }}],\n  [{{ kind = \"value\", id = \"fc_n\", label = \"0\" }}],\n]\n\n[[dialog.page]]\nlabel = \"การเติม\"\nrows = [[{{ kind = \"colour\", id = \"fc_fill\", label = \"สีพื้นหลัง\", auto = \"ไม่มีสี\" }}, {{ kind = \"choice\", id = \"fc_pattern\", label = \"ลวดลาย\", items = [\"ไม่มี\", \"ทึบ\"], off = true }}]]\n"
        );
        let f = FormFile::parse(&src).expect("a settings window");
        let code = generate(&f, "plong.phf");
        assert!(code.contains("pub fn dialog_format_cells() -> phai_surface::Dialog {"), "{code}");
        assert!(code.contains(r#"Page::new("ตัวเลข")"#), "{code}");
        assert!(code.contains(r#".row(vec![Part::list("fc_cat", "ประเภท", vec!["ทั่วไป".to_string(), "ตัวเลข".to_string()], Some(0), 8, false), Part::own("fc_sample", "ตัวอย่าง", 40).weight(2)])"#), "{code}");
        assert!(code.contains("/// The window \"จัดรูปแบบเซลล์\" as designed"), "{code}");
        assert!(code.contains(r#"Part::number("fc_dec", "ตำแหน่งทศนิยม", 2.0, "", 1.0, 0.0, 30.0, 0)"#), "{code}");
        assert!(code.contains(r#"Part::tick("fc_sep", "ใช้ตัวคั่นหลักพัน (,)", false)"#), "{code}");
        assert!(code.contains(r#"Part::words("0").named("fc_n").value()"#), "a figure read out: {code}");
        assert!(code.contains(r#"Part::colour("fc_fill", "สีพื้นหลัง", None, "ไม่มีสี")"#), "{code}");
        assert!(code.contains(r#"Part::choice("fc_pattern", "ลวดลาย", &["ไม่มี", "ทึบ"], None).off(true)"#), "{code}");
        assert!(code.contains(r#"d.buttons = vec![("format_cells:cancel".to_string(), "ยกเลิก".to_string()), ("format_cells:ok".to_string(), "ตกลง".to_string())];"#), "{code}");
        assert!(code.contains("    d.top = 60;"), "{code}");
        // saved again: the same window
        assert_eq!(FormFile::parse(&f.to_toml()).unwrap().dialog, f.dialog);
        // refused: a kind there is not, a name that makes no function, two of one name, no page
        let bad = FormFile::parse(&src.replace("kind = \"tick\"", "kind = \"slider\"")).unwrap_err();
        assert!(bad.message.contains("slider") && bad.line > 0, "{bad:?}");
        assert!(FormFile::parse(&src.replace("name = \"format_cells\"", "name = \"Format Cells\"")).is_err());
        let two = format!("{src}\n[[dialog]]\nname = \"format_cells\"\ntitle = \"x\"\n[[dialog.page]]\nlabel = \"a\"\n");
        assert!(FormFile::parse(&two).unwrap_err().message.contains("two dialogs"));
        let none = format!("{src}\n[[dialog]]\nname = \"empty\"\ntitle = \"x\"\n");
        assert!(FormFile::parse(&none).unwrap_err().message.contains("no page"));
        // no window: nothing written
        assert!(!generate(&FormFile::parse(SRC).unwrap(), "x.phf").contains("dialog_"));
    }

    /// A menu designed in the form (a web browser's ⋮): rows with icons and keys, lines, and a row
    /// of small buttons with words only among them, written as a function the program opens.
    #[test]
    fn tables_reach_windows_and_backstage_pages() {
        // 2026-12-15, เอกสารไผ่'s session (spec-bai 1187): a form with words in other languages gets its windows' and
        // its Backstage pages' words in them too, in the language the program shows
        let src = format!(
            "{SRC}\n[[menu]]\nlabel = \"main\"\nitems = [{{ id = \"new_tab\", label = \"แท็บใหม่\", label_en = \"New tab\" }}]\n\n[[dialog]]\nname = \"zoom\"\ntitle = \"ย่อ/ขยาย\"\nwidth = 300\n[[dialog.page]]\nlabel = \"ทั่วไป\"\nrows = [[{{ kind = \"heading\", label = \"ขนาด\" }}], [{{ kind = \"choice\", id = \"z_fit\", label = \"พอดี\", items = [\"ทั้งหน้า\", \"ความกว้าง\"], chosen = 0 }}], [{{ kind = \"list\", id = \"z_list\", label = \"รายการ\", items = [\"หนึ่ง\"], hint = \"ว่าง\" }}]]\n\n[[sheet]]\nname = \"export\"\npieces = [{{ kind = \"big\", id = \"ex_pdf\", label = \"สร้าง PDF\", icon = \"print\" }}, {{ kind = \"words\", label = \"เก็บหน้าตา\" }}]\n"
        );
        let f = FormFile::parse(&src).unwrap_or_else(|e| panic!("{e}"));
        let keys: Vec<String> = crate::strings::words_of(&f).into_iter().map(|w| w.key).collect();
        for k in ["dialog.zoom.Title", "dialog.zoom.ok", "dialog.zoom.cancel", "dialog.zoom.page1", "dialog.zoom.p1.r1.c1", "dialog.zoom.z_fit", "dialog.zoom.z_fit.items", "dialog.zoom.z_list.hint", "sheet.export.ex_pdf", "sheet.export.n2"] {
            assert!(keys.iter().any(|x| x == k), "{k} in {keys:?}");
        }
        let code = generate(&f, "w.phf");
        assert!(code.contains("let t = words(&phai_surface::words::language());"), "{code}");
        assert!(code.contains(r#"Page::new(phai_surface::words::word(t, "dialog.zoom.page1", "ทั่วไป"))"#), "{code}");
        assert!(code.contains(r#"Part::choice("z_fit", phai_surface::words::word(t, "dialog.zoom.z_fit", "พอดี"), &phai_surface::words::items(t, "dialog.zoom.z_fit.items", &["ทั้งหน้า", "ความกว้าง"]), Some(0))"#), "{code}");
        assert!(code.contains(r#".hint(phai_surface::words::word(t, "dialog.zoom.z_list.hint", "ว่าง"))"#), "{code}");
        assert!(code.contains(r#"Piece::big("ex_pdf", phai_surface::words::word(t, "sheet.export.ex_pdf", "สร้าง PDF"), "print")"#), "{code}");
        // without: as written, so no other form's code changes
        let plain = FormFile::parse(&src.replace(", label_en = \"New tab\"", "")).unwrap();
        let code = generate(&plain, "w.phf");
        assert!(!code.contains("phai_surface::words::language()"), "{code}");
        assert!(code.contains(r#"Page::new("ทั่วไป")"#), "{code}");
        // a table's rows: as many as the form's, else the form's own
        let t: phai_surface::words::Table = &[("a.items", "Whole page\nWidth"), ("b.items", "One")];
        assert_eq!(phai_surface::words::items(Some(t), "a.items", &["ทั้งหน้า", "ความกว้าง"]), ["Whole page", "Width"]);
        assert_eq!(phai_surface::words::items(Some(t), "b.items", &["หนึ่ง", "สอง"]), ["หนึ่ง", "สอง"]);
        assert_eq!(phai_surface::words::items(None, "a.items", &["ทั้งหน้า"]), ["ทั้งหน้า"]);
    }

    #[test]
    fn a_phai_form_s_menu_is_written_as_rows() {
        let src = format!(
            "{SRC}\n[[menu]]\nlabel = \"main\"\nitems = [\n  {{ id = \"new_tab\", label = \"แท็บใหม่\", label_en = \"New tab\", key = \"Ctrl+T\", glyph = \"add\" }},\n  {{ separator = true }},\n  {{ label = \"ซูม\", items = [{{ id = \"zoom_out\", label = \"−\" }}, {{ id = \"zoom_level\", label = \"100%\", disabled = true }}, {{ id = \"zoom_in\", label = \"+\" }}] }},\n]\n"
        );
        let f = FormFile::parse(&src).expect("a Phai form's menu names Phai's icons");
        let code = generate(&f, "browser.phf");
        assert!(code.contains("pub fn menu_main() -> Vec<phai_surface::MenuItem> {"), "{code}");
        assert!(code.contains(r#"MenuItem::new("new_tab", word(table, "menu.main.new_tab", "แท็บใหม่")).icon("add").keys("Ctrl+T"),"#), "{code}");
        assert!(!code.contains(".class("), "no classes said: none written (no other form's code changes)");
        // a row's classes (Phai Desktop's Phai menu: its icon on a tile of its colour), and they
        // come back from the menus' text as they went
        let tiled = FormFile::parse(&src.replace("glyph = \"add\" }", "glyph = \"add\", class = \"tile tile-red\" }")).unwrap();
        assert!(generate(&tiled, "browser.phf").contains(r#".icon("add").keys("Ctrl+T").class("tile tile-red"),"#));
        // a row not to be chosen (`disabled`: รายการล่าสุด's "nothing yet") is off
        let off = FormFile::parse(&src.replace("glyph = \"add\" }", "glyph = \"add\", disabled = true }")).unwrap();
        assert!(generate(&off, "browser.phf").contains(r#".icon("add").keys("Ctrl+T").off(true),"#));
        // words alone: a heading (Word's ตัวแบ่ง: ตัวแบ่งหน้า over its rows), and the form is still sound
        let headed = FormFile::parse(&src.replacen("items = [", "items = [\n  { label = \"หัวข้อ\" },", 1)).unwrap();
        assert!(generate(&headed, "browser.phf").contains(r#"MenuItem::heading(word(table, "menu.main."#), "{}", generate(&headed, "browser.phf"));
        assert!(headed.check().iter().all(|(m, _)| !m.contains("needs an id")), "{:?}", headed.check());
        // a Backstage page (Word's ส่งออก): its pieces in order, a pick's rows, a big button, a words line with an id
        // (a form with no words in another language: its pages' words as written; with some: tables_reach_windows)
        let plain = src.replace(", label_en = \"New tab\"", "");
        let sheet = FormFile::parse(&format!(
            "{plain}\n[[sheet]]\nname = \"export\"\npieces = [\n  {{ kind = \"heading\", label = \"สร้างเอกสาร PDF\" }},\n  {{ kind = \"words\", id = \"ex_note\", label = \"เก็บหน้าตาไว้ครบ\" }},\n  {{ kind = \"big\", id = \"ex_pdf\", label = \"สร้าง PDF\", icon = \"print\" }},\n  {{ kind = \"number\", id = \"ex_n\", label = \"สำเนา:\", value = 1, min = 1, max = 9, beside = true }},\n  {{ kind = \"pick\", id = \"ex_kind\", choices = [{{ icon = \"save\", words = \"เอกสาร Word (.docx)\", detail = \"เปิดได้ทุกที่\" }}], chosen = 0 }},\n]\n"
        ))
        .unwrap();
        assert!(sheet.check().iter().all(|(m, _)| !m.contains("sheet")), "{:?}", sheet.check());
        let code = generate(&sheet, "browser.phf");
        assert!(code.contains("pub fn sheet_export() -> phai_surface::backstage::Sheet {"), "{code}");
        assert!(code.contains(r#".piece(Piece::words("เก็บหน้าตาไว้ครบ").named("ex_note"))"#), "{code}");
        // words of several lines under a bold title (Word's ข้อมูล: a card beside its big button)
        let mut card = sheet.clone();
        card.sheet[0].pieces[1].label = "บรรทัดหนึ่ง\nบรรทัดสอง".into();
        card.sheet[0].pieces[1].title = "ป้องกันเอกสาร".into();
        assert!(generate(&card, "browser.phf").contains(r#".piece(Piece::words("บรรทัดหนึ่ง\nบรรทัดสอง").named("ex_note").titled("ป้องกันเอกสาร"))"#));
        assert_eq!(FormFile::parse(&card.to_toml()).unwrap().sheet, card.sheet, "a title and lines written as read");
        assert!(code.contains(r#".piece(Piece::number("ex_n", "สำเนา:", 1.0, 1.0, 9.0).beside())"#), "{code}");
        assert!(code.contains(r#".piece(Piece::pick("ex_kind", vec![Choice::new("save", "เอกสาร Word (.docx)", "เปิดได้ทุกที่")], 0))"#), "{code}");
        assert_eq!(FormFile::parse(&sheet.to_toml()).unwrap().sheet, sheet.sheet, "written as read");
        // what if: a piece of no kind, a big button with no id, two of one id
        // (a form that half-loads is refused whole, with its line: each wrong way said on its own)
        let bad = src_sheet_bad(&src);
        let said = |from: &str, to: &str| FormFile::parse(&bad.replace(from, to)).err().map(|e| e.message).unwrap_or_default();
        assert!(said("", "").contains("a piece of kind \"button\""), "{}", said("", ""));
        let no_button = |s: &str| s.replace("{ kind = \"button\", id = \"b\" },", "");
        let e = FormFile::parse(&no_button(&bad)).err().map(|e| e.message).unwrap_or_default();
        assert!(e.contains("a big needs an id"), "{e}");
        let e = FormFile::parse(&no_button(&bad).replace("{ kind = \"big\", label = \"x\" },", "")).err().map(|e| e.message).unwrap_or_default();
        assert!(e.contains("two pieces are called \"l\""), "{e}");
        // a second line under the words (Word's ตัวแบ่ง's rows)
        let said = FormFile::parse(&src.replace("glyph = \"add\" }", "glyph = \"add\", detail = \"เปิดแท็บเปล่า\" }")).unwrap();
        assert!(generate(&said, "browser.phf").contains(r#".keys("Ctrl+T").detail(word(table, "menu.main.new_tab.detail", "เปิดแท็บเปล่า")),"#), "{}", generate(&said, "browser.phf"));
        let text = crate::bars::menus_to_text(&tiled.menu);
        assert!(text.contains("| class: tile tile-red"), "{text}");
        let mut c = crate::Control::new(crate::Kind::ContextMenu, "menu", [0, 0, 0, 0]);
        c.set_context_items(&tiled.menu[0].items);
        assert_eq!(c.context_items()[0].class.as_deref(), Some("tile tile-red"), "{:?}", c.items);
        // the menus' code from the form with English (the pages above were from one without)
        let code = generate(&f, "browser.phf");
        assert!(code.contains("pub fn menu_main() -> Vec<phai_surface::MenuItem> {\n    menu_main_in(None)\n}"), "{code}");
        assert!(code.contains("pub fn menu_main_for(english: bool) -> Vec<phai_surface::MenuItem> {\n    menu_main_in(if english { words(\"en\") } else { None })\n}"), "{code}");
        assert!(code.contains("MenuItem::line(),"));
        assert!(code.contains("pub fn menu_named(name: &str, english: bool) -> Option<Vec<phai_surface::MenuItem>> {
    menu_named_in(name, if english { words(\"en\") } else { None })
}"), "{code}");
        assert!(code.contains("pub fn menu_named_in(name: &str, table: Option<phai_surface::words::Table>) -> Option<Vec<phai_surface::MenuItem>> {"), "{code}");
        assert!(code.contains("\"main\" => Some(menu_main_in(table)),"), "{code}");
        assert!(code.contains(r#"MenuItem::new("", word(table, "menu.main.2", "ซูม")).icon("").parts(&[("zoom_out", word(table, "menu.main.zoom_out", "−")), ("", word(table, "menu.main.zoom_level", "100%")), ("zoom_in", word(table, "menu.main.zoom_in", "+"))]),"#), "{code}");
        assert!(code.contains("    (\"menu.main.new_tab\", \"New tab\"),"), "label_en built into the English table: {code}");
        // a table beside the form: its words over the form's own English, sorted; a key the form
        // has not is left out; a language with a bad code is no language
        let tables = [("en".to_string(), "menu.main.new_tab = Open a tab\nmenu.main.2 = Zoom\ngone.Text = x\n".to_string()), ("lo".into(), "menu.main.new_tab = ແຖບໃໝ່\n".into()), ("../x".into(), "".into())];
        let code = generate_with(&f, "browser.phf", &[], &tables);
        assert!(code.contains("pub const LANGUAGES: &[&str] = &[\"en\", \"lo\"];"), "{code}");
        assert!(code.contains("pub static WORDS_EN: phai_surface::words::Table = &[\n    (\"menu.main.2\", \"Zoom\"),\n    (\"menu.main.new_tab\", \"Open a tab\"),\n];"), "{code}");
        assert!(code.contains("pub static WORDS_LO: phai_surface::words::Table = &[\n    (\"menu.main.new_tab\", \"ແຖບໃໝ່\"),\n];"), "{code}");
        assert!(code.contains("        \"lo\" => Some(WORDS_LO),"), "{code}");
        assert!(!code.contains("gone.Text"));
    }

    /// What Phai OS cannot draw yet is named, not left out quietly.
    #[test]
    fn a_kind_phai_cannot_draw_is_named() {
        let src = format!("{SRC}\n[[control]]\nkind = \"grid\"\nid = \"people\"\nbounds = [0, 0, 10, 10]\n");
        let e = FormFile::parse(&src).expect_err("the form's own check says so");
        assert!(e.message.starts_with("people: a form for Phai OS"), "{e:?}");
    }

    /// A combo in a Phai form (docs/requests.md 11): its items written into its words, one a line,
    /// and its `on_change` as the method its choice calls.
    #[test]
    fn a_phai_combo_carries_its_items_and_its_change() {
        let src = format!("{SRC}\n[[control]]\nkind = \"combo\"\nid = \"scale\"\nitems = [\"ตามจอ\", \"100%\", \"200%\"]\nbounds = [10, 300, 200, 36]\non_change = \"scale_changed\"\n");
        let f = FormFile::parse(&src).expect("a Phai form holds a combo");
        assert_eq!(problems(&f), vec![]);
        let code = generate(&f, "x.phf");
        assert!(code.contains(r#"Control { kind: Kind::Combo, id: "scale", text: "ตามจอ\n100%\n200%", bounds: [10, 300, 200, 36], anchor: 3, class: "", image: "", font_size: 0, bold: false, on_click: "scale_changed" },"#), "{code}");
        assert!(code.contains("fn scale_changed(&mut self, sender: &Control)"), "its method in the trait");
        assert!(code.contains("\"scale_changed\" => events.scale_changed(c),"));
    }

    /// A control's cursor (docs/requests.md 8) goes into its classes as `cursor-<css>`, CSS's own
    /// word or the Windows forms' older one; the default and words not known add nothing.
    #[test]
    fn a_phai_control_carries_its_cursor() {
        let src = format!("{SRC}
[[control]]
kind = \"button\"
id = \"go\"
text = \"ไป\"
class = \"primary\"
cursor = \"hand\"
bounds = [10, 300, 100, 36]
");
        let f = FormFile::parse(&src).unwrap();
        assert!(generate(&f, "x.phf").contains(r#"class: "primary cursor-pointer""#));
        let hidden = FormFile::parse(&src.replace("cursor = \"hand\"", "visible = false")).unwrap();
        assert!(generate(&hidden, "x.phf").contains(r#"class: "primary start-hidden""#));
        assert_eq!(css_cursor("not-allowed"), Some("not-allowed"));
        assert_eq!(css_cursor("default"), None);
        assert_eq!(css_cursor("hand"), Some("pointer"));
        assert_eq!(css_cursor("finger"), None);
    }

    /// The Toolbox's own controls on Phai OS: a password text box, a group box, and the Menu bar
    /// tool making the bar of the menus designed (a top bar's `start` and right end kept).
    #[test]
    fn windows_tools_work_on_phai_os() {
        let mut f = FormFile::parse("format = 1\n[form]\nname = \"N\"\ntitle = \"N\"\nsize = [640, 400]\nplatform = \"phai\"\n").unwrap();
        let mut pw = crate::Control::new(Kind::Edit, "secret", [0, 40, 200, 30]);
        pw.password = Some(true);
        assert_eq!(classes(&pw), "password");
        pw.class = Some("password".into());
        assert_eq!(classes(&pw), "password");
        assert_eq!(classes(&crate::Control::new(Kind::Group, "g", [0, 0, 10, 10])), "group");
        assert!(classes_for(Kind::Checkbox).contains(&"switch") && classes_for(Kind::Timer).is_empty());
        // a ribbon and a File page are a panel's classes, offered in Class (phai-office's ใบไผ่ made them)
        assert!(["ribbon", "backstage"].iter().all(|c| classes_for(Kind::Panel).contains(c)));
        // no menus: no bar
        sync_menubar(&mut f, &[]);
        assert!(f.control.iter().all(|c| c.kind != Kind::Panel));
        for name in ["file", "edit"] {
            f.menu.push(crate::Menu { label: name.into(), ..Default::default() });
        }
        sync_menubar(&mut f, &[]);
        let bar = &f.control[0];
        assert_eq!((bar.class.as_deref(), bar.text.as_deref(), bar.bounds), (Some("menubar"), Some("file | file\nedit | edit"), Some([0, 0, 640, 28])));
        // the words given stay; a top bar's start and right end stay; a menu taken out goes
        f.control[0].text = Some("start | @mark ไผ่\nfile | ไฟล์\nedit | แก้ไข\n>\nclock | 14:05".into());
        let before: Vec<String> = f.menu.iter().map(|m| m.label.clone()).collect();
        f.menu.remove(1);
        f.menu.push(crate::Menu { label: "view".into(), ..Default::default() });
        sync_menubar(&mut f, &before);
        assert_eq!(f.control[0].text.as_deref(), Some("start | @mark ไผ่\nfile | ไฟล์\nview | view\n>\nclock | 14:05"));
        assert_eq!(f.control.len(), 1, "the same bar, not another");
        // a Windows form is left alone
        let mut w = FormFile::parse("format = 1\n[form]\nname = \"W\"\ntitle = \"W\"\nsize = [640, 400]\n").unwrap();
        w.menu.push(crate::Menu { label: "File".into(), ..Default::default() });
        sync_menubar(&mut w, &[]);
        assert!(w.control.is_empty());
    }


    /// The Toolbox's Toolbar on Phai OS: a row of flat icon buttons under the menu bar, each
    /// calling its tool's method; a separator a little room; a disabled one calls nothing.
    #[test]
    fn a_toolbar_on_phai_os_is_a_row_of_buttons() {
        let mut f = FormFile::parse("format = 1\n[form]\nname = \"N\"\ntitle = \"N\"\nsize = [640, 400]\nplatform = \"phai\"\n").unwrap();
        f.menu.push(crate::Menu { label: "file".into(), ..Default::default() });
        sync_menubar(&mut f, &[]);
        f.toolbar = vec![
            crate::Tool { id: "save_file".into(), label: "Save".into(), glyph: "SAVE".into(), ..Default::default() },
            crate::Tool { separator: true, ..Default::default() },
            crate::Tool { id: "find".into(), label: "ค้นหา".into(), ..Default::default() },
            crate::Tool { id: "gone".into(), glyph: "REFRESH".into(), disabled: true, ..Default::default() },
        ];
        let t = toolbar_controls(&f);
        assert_eq!(t.len(), 3);
        assert_eq!((t[0].id.as_str(), t[0].image.as_deref(), t[0].on_click.as_deref(), t[0].bounds), ("tool_save_file", Some("save"), Some("save_file"), Some([6, 31, 34, 30])));
        assert_eq!(t[1].bounds.unwrap()[0], 6 + 34 + 2 + 10, "after the separator's room");
        assert_eq!((t[1].text.as_deref(), t[1].image.as_deref()), (Some("ค้นหา"), None), "no glyph: its words");
        assert_eq!((t[2].image.as_deref(), t[2].on_click.as_deref()), (Some("restart"), None));
        let code = generate(&f, "n.phf");
        assert!(code.contains("id: \"tool_save_file\"") && code.contains("class: \"flat\"") && code.contains("fn save_file(&mut self"), "{code}");
        assert!(!code.contains("fn gone("), "a disabled tool calls nothing");
        assert_eq!(icon_of("OPEN_FILE"), "folder");
        assert_eq!(icon_of("ZOOM_IN"), "zoom-in");
    }


    /// A form for Phai OS's look in its code: its theme by path, its controls' own looks after it.
    #[test]
    fn a_phai_forms_sheet_is_its_theme_then_its_controls_own() {
        let mut f = FormFile::parse("format = 1\n[form]\nname = \"N\"\ntitle = \"N\"\nsize = [640, 400]\nplatform = \"phai\"\ntheme = \"../theme.css\"\n").unwrap();
        let mut ok = crate::Control::new(Kind::Button, "ok", [0, 0, 100, 30]);
        ok.back_color = Some("#12855f".into());
        ok.states.insert("hover".into(), "background: #0e6b4c".into());
        f.control.push(ok);
        let code = generate(&f, "n.phf");
        assert!(code.contains("pub const THEME_CSS: &str = include_str!(\"../theme.css\");"), "{code}");
        assert!(code.contains("pub const OWN_CSS: &str = \"#ok { background: #12855f }\\n#ok:hover { background: #0e6b4c }\\n\";"), "{code}");
        assert!(code.contains("phai_surface::sheet::layered(THEME_CSS, OWN_CSS)"), "{code}");
        // a theme pack the project carries: built in, put in place of its @import
        let packed = generate_with(&f, "n.phf", &[("themes/ocean/theme.css".into(), "../themes/ocean/theme.css".into())], &[]);
        assert!(packed.contains("phai_surface::sheet::flatten(THEME_CSS, &|n: &str| match n { \"themes/ocean/theme.css\" => Ok(include_str!(\"../themes/ocean/theme.css\").to_string()), "), "{packed}");
        f.form.theme = None;
        assert!(generate(&f, "n.phf").contains("pub const THEME_CSS: &str = \"\";"));
    }


    /// Every control of the Toolbox is in the theme's standard (its kind's name there), and so is
    /// every class Studio offers on Phai OS: a control added is themed at once.
    #[test]
    fn every_control_is_in_the_themes_standard() {
        use phai_ui::theme::standard;
        for k in Kind::ALL {
            if let Some(css) = k.css_kind() {
                assert!(standard::KINDS.contains(&css), "{k:?} is {css}, not in the standard");
            }
            for class in classes_for(k) {
                for c in class.split_whitespace() {
                    assert!(standard::is_standard_class(k.css_kind(), c), "{k:?}'s class {c}");
                }
            }
        }
    }

}
