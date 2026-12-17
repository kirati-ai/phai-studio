//! `phai-studio --gen [--check] <form.phf | folder>...`: the code Phai Studio keeps from each form,
//! written as saving the form in the designer writes it - `<name>_ui.rs` beside the form, and
//! `<name>.rs` for its events' methods when there is none yet, with its `mod` lines in the crate's
//! main.rs - but without a window. A folder means every form under it (`target` and hidden folders
//! left out); no path means the current folder. The form file itself is not rewritten.
//!
//! `--check` writes nothing: it names each `_ui.rs` that is not what its form makes - code edited
//! by hand, or a form changed without its code - and ends with 1 when there is one, for a build
//! script or CI to refuse it. Line endings do not count (git may have changed them).

use std::path::{Path, PathBuf};

use phai_form::{codegen, snake, FormFile};

/// What a run did.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Forms read.
    pub forms: usize,
    /// Files written (or, with `check`, that would be).
    pub written: Vec<PathBuf>,
    /// `_ui.rs` files that are not what their form makes (with `check` only).
    pub stale: Vec<PathBuf>,
    /// Forms that could not be read, or have a mistake, and why.
    pub failed: Vec<(PathBuf, String)>,
    /// Forms whose file is not named as their form is (`signin_form.phf` holding `SignInForm`), with
    /// the file name their name asks for: Studio names a form's code by its name (`sign_in_form_ui.rs`,
    /// `crate::sign_in_form_ui` from a form that holds it), so nothing is written for them - a second
    /// copy of the code beside the one the program uses would only mislead.
    pub misnamed: Vec<(PathBuf, String)>,
    /// Forms of a crate built on a phai-ui that is not this Studio's (a git rev or a version, as
    /// phai-desk pins a released Studio), with that pin: their code is what that Studio wrote and is
    /// left as it is - this Studio's would call what that phai-ui does not have, and break the build.
    pub pinned: Vec<(PathBuf, String)>,
    /// A form for Phai OS's string tables (`topbar.en.phs`) that lack words, have keys the form has
    /// no more, or lines that do not read: each table's path and what was found (`check` says it).
    pub words: Vec<(PathBuf, phai_form::strings::Report)>,
    /// A form for Phai OS with words, without a table in a language its project's other forms
    /// have (`topbar.en.phs` there, none beside `dock.phf`): the form and the language.
    pub untranslated: Vec<(PathBuf, String)>,
}

/// The phai-ui the crate holding `form` is built on, when it is not this Studio's own (`path = ...`
/// is): "git <url> rev <rev>", "version <v>"... None when it names none or a path. Read from the
/// crate's Cargo.toml, `[dependencies]` or a target's, inline or as a table of its own; `workspace =
/// true` from the workspace's Cargo.toml above it.
pub fn pinned_ui(form: &Path) -> Option<String> {
    let krate = form.ancestors().skip(1).map(|d| d.join("Cargo.toml")).find(|p| p.is_file())?;
    let spec = ui_spec(&std::fs::read_to_string(&krate).ok()?)?;
    let spec = if spec.contains("workspace") {
        let root = krate.parent()?.ancestors().skip(1).map(|d| d.join("Cargo.toml")).find(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains("[workspace")))?;
        ui_spec(&std::fs::read_to_string(root).ok()?)?
    } else {
        spec
    };
    pin_of(&spec)
}

/// What a Cargo.toml says of phai-ui (the value after `phai-ui =`, or a `[...phai-ui]` table's
/// lines; `phai-ui.workspace = true` as `workspace`).
fn ui_spec(toml: &str) -> Option<String> {
    let lines: Vec<&str> = toml.lines().map(str::trim).collect();
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with('[') && l.trim_end_matches(']').ends_with(".phai-ui") {
            return Some(lines[i + 1..].iter().take_while(|l| !l.starts_with('[')).copied().collect::<Vec<_>>().join(" "));
        }
        if let Some(rest) = l.strip_prefix("phai-ui") {
            let rest = rest.trim_start();
            if let Some(v) = rest.strip_prefix('=') {
                return Some(v.trim().to_string());
            }
            if rest.starts_with(".workspace") {
                return Some("workspace".into());
            }
        }
    }
    None
}

/// A pin in a phai-ui spec: its git and rev (or tag, branch), or its version; None for a path.
fn pin_of(spec: &str) -> Option<String> {
    let value = |key: &str| {
        let at = spec.find(&format!("{key} "))
            .or_else(|| spec.find(&format!("{key}=")))
            .filter(|&i| i == 0 || !spec.as_bytes()[i - 1].is_ascii_alphanumeric())?;
        let rest = &spec[at + key.len()..];
        let q = rest.find('"')?;
        let rest = &rest[q + 1..];
        Some(rest[..rest.find('"')?].to_string())
    };
    if value("path").is_some() {
        return None;
    }
    if let Some(g) = value("git") {
        let at = ["rev", "tag", "branch"].into_iter().find_map(|k| value(k).map(|v| format!(" {k} {}", if k == "rev" { &v[..v.len().min(7)] } else { &v })));
        return Some(format!("git {g}{}", at.unwrap_or_default()));
    }
    if let Some(v) = value("version") {
        return Some(format!("version {v}"));
    }
    // phai-ui = "0.2"
    spec.starts_with('"').then(|| format!("version {}", spec.trim_matches('"')))
}

/// The form files at `p`: `p` itself when it is a file; every `.phf` (and old `.phaiform`) under
/// it when it is a folder, in name order.
pub fn forms_in(p: &Path) -> Vec<PathBuf> {
    if p.is_file() {
        return vec![p.to_path_buf()];
    }
    let mut out = Vec::new();
    let mut dirs = vec![p.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if name != "target" && !name.starts_with('.') {
                    dirs.push(path);
                }
            } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case(phai_form::FORM_EXT) || x.eq_ignore_ascii_case("phaiform")) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// A project's forms: every form under `root` but a `templates` folder's (Studio's raw material
/// for new projects: their code is written when a project is made from them).
pub fn project_forms(root: &Path) -> Vec<PathBuf> {
    forms_in(root).into_iter().filter(|f| !f.strip_prefix(root).unwrap_or(f).components().any(|c| c.as_os_str() == "templates")).collect()
}

/// Every form's code under `root` written again where it is not what this Studio writes (an
/// older Studio's, a form changed outside Studio, a hand's edit): only `_ui.rs` (and `os/`),
/// never the program's own code. Studio does it as a project opens and before each build, so a
/// form's code is never left behind (the owner, 2026-12-08: "เปิดมาก็ทำ buffer").
pub fn refresh(root: &Path) -> Outcome {
    run_with(&project_forms(root), false, true)
}

fn same_text(a: &str, b: &str) -> bool {
    a.replace("\r\n", "\n") == b.replace("\r\n", "\n")
}

/// Each form in `forms` read, checked and its code written (or, with `check`, compared).
pub fn run(forms: &[PathBuf], check: bool) -> Outcome {
    run_with(forms, check, false)
}

/// [`run`]; `only_code`: the forms' `_ui.rs` (and `os/`) alone - no new `<name>.rs`, main.rs or
/// Thai table touched.
pub fn run_with(forms: &[PathBuf], check: bool, only_code: bool) -> Outcome {
    let mut out = Outcome::default();
    // the forms for Phai OS that have words, each with the languages of its tables
    let mut phai_forms: Vec<(PathBuf, Vec<String>)> = Vec::new();
    for form in forms {
        out.forms += 1;
        let f = match std::fs::read_to_string(form).map_err(|e| e.to_string()).and_then(|s| FormFile::parse(&s).map_err(|e| e.to_string())) {
            Ok(f) => f,
            Err(e) => {
                out.failed.push((form.clone(), e));
                continue;
            }
        };
        if let Some((message, _)) = f.check().into_iter().next() {
            out.failed.push((form.clone(), message));
            continue;
        }
        // built on another Studio's phai-ui: that Studio's code, left as it is (a Phai OS form's
        // code needs no phai-ui)
        if !phai_form::surface::is_phai(&f) {
            if let Some(pin) = pinned_ui(form) {
                out.pinned.push((form.clone(), pin));
                continue;
            }
        }
        let file = snake(&f.form.name);
        if form.file_stem().and_then(|s| s.to_str()) != Some(file.as_str()) {
            out.misnamed.push((form.clone(), format!("{file}.{}", phai_form::FORM_EXT)));
            continue;
        }
        let ui_path = form.with_file_name(format!("{file}_ui.rs"));
        let user_path = form.with_file_name(format!("{file}.rs"));
        let opts = crate::theme_options(form, f.form.theme.as_deref());
        // a form for Phai OS: its string tables, each compared with it
        if phai_form::surface::is_phai(&f) {
            let tables = phai_form::strings::tables_beside(form);
            for (lang, path) in &tables {
                let report = match std::fs::read_to_string(path) {
                    Ok(src) => phai_form::strings::compare(&f, lang, &src),
                    Err(e) => phai_form::strings::Report { lang: lang.clone(), problems: vec![phai_surface::words::Problem { line: 0, what: e.to_string() }], ..Default::default() },
                };
                if !report.is_clean() {
                    out.words.push((path.clone(), report));
                }
            }
            if phai_form::strings::words_of(&f).iter().any(|w| phai_form::strings::needs_words(&w.first)) {
                phai_forms.push((form.clone(), tables.into_iter().map(|t| t.0).collect::<Vec<_>>()));
            }
        }
        let code = codegen::generate(&f, &opts);
        let current = std::fs::read_to_string(&ui_path).ok();
        // a form that has its code already is not new to the crate, wherever the program declares
        // it (a library's lib.rs, a module of its own): no first `<name>.rs`, Thai rows or main.rs line
        let existed = current.is_some();
        if !current.as_deref().is_some_and(|c| same_text(c, &code)) {
            if check {
                out.stale.push(ui_path.clone());
            } else if let Err(e) = std::fs::write(&ui_path, &code) {
                out.failed.push((ui_path.clone(), e.to_string()));
                continue;
            } else {
                out.written.push(ui_path.clone());
            }
        }
        // A web form of ภาษาไผ่: its page `<name>.phs` too, in the site's layout `main` when it has one
        if phai_form::phs::is_phs(&f) {
            let page_path = form.with_file_name(format!("{file}.phs"));
            let site = form.ancestors().skip(1).find(|d| d.join("Cargo.toml").is_file());
            let layout = site.filter(|s| s.join("layouts").join("main.phs").is_file()).map(|_| "main");
            // a site under a path (Cargo.toml's [package.metadata.phs] base): its stylesheet there too
            let base = site.and_then(|s| std::fs::read_to_string(s.join("Cargo.toml")).ok()).map(|t| phai_form::phs::base_of(&t)).unwrap_or_default();
            let page = phai_form::phs::page_at(&f, &format!("{file}.{}", phai_form::FORM_EXT), layout, &base);
            if !std::fs::read_to_string(&page_path).ok().is_some_and(|c| same_text(&c, &page)) {
                if check {
                    out.stale.push(page_path);
                } else if let Err(e) = std::fs::write(&page_path, &page) {
                    out.failed.push((page_path, e.to_string()));
                } else {
                    out.written.push(page_path);
                }
            }
            // its look: the site's theme.css (Phai's light one when it has none) as the web's CSS over
            // the plain form's, in public/ where the page links it
            if let Some(site) = site {
                let css_path = site.join("public").join(phai_form::phs::stylesheet_at(&base).trim_start_matches('/'));
                let theme = std::fs::read_to_string(site.join("theme.css")).unwrap_or_else(|_| "@import \"phai:light\";".into());
                let theme = phai_ui::theme::flatten(&theme, &|n| std::fs::read_to_string(site.join(n)).map_err(|e| format!("{n}: {e}"))).unwrap_or(theme);
                let css = phai_form::phs::stylesheet(&crate::web::page_css(site, &theme));
                if !std::fs::read_to_string(&css_path).ok().is_some_and(|c| same_text(&c, &css)) {
                    if check {
                        out.stale.push(css_path);
                    } else if let Err(e) = std::fs::create_dir_all(css_path.parent().unwrap_or(site)).and_then(|_| std::fs::write(&css_path, &css)) {
                        out.failed.push((css_path, e.to_string()));
                    } else {
                        out.written.push(css_path);
                    }
                }
            }
        }
        // A project made ready for Linux (src/os/): its forms' code there kept in step too.
        if let Some(os) = form.parent().map(|d| d.join("os")).filter(|d| d.is_dir() && !phai_form::surface::is_phai(&f)) {
            let os_path = os.join(format!("{file}_ui.rs"));
            let code = phai_form::os::generate(&f);
            if !std::fs::read_to_string(&os_path).ok().is_some_and(|c| same_text(&c, &code)) {
                if check {
                    out.stale.push(os_path);
                } else if let Err(e) = std::fs::write(&os_path, &code) {
                    out.failed.push((os_path, e.to_string()));
                } else {
                    out.written.push(os_path);
                }
            }
        }
        if check || only_code || existed {
            continue;
        }
        // A code editor on the form: the project names phai-editor.
        match crate::project::editor_for_form(form, &f) {
            Ok(true) => out.written.push(form.ancestors().skip(1).map(|d| d.join("Cargo.toml")).find(|p| p.is_file()).unwrap_or_default()),
            Ok(false) => {}
            Err(e) => out.failed.push((form.clone(), e.to_string())),
        }
        if !user_path.exists() {
            match std::fs::write(&user_path, codegen::user_stub(&f)) {
                Ok(()) => out.written.push(user_path),
                Err(e) => out.failed.push((user_path, e.to_string())),
            }
            // A form new to the crate: its words join the project's Thai table, as adding a
            // form in Studio does. A form for Phai OS is written in Thai already.
            if let Some(src) = form.parent().filter(|_| !phai_form::surface::is_phai(&f)) {
                let text_rs = src.join("text.rs");
                let before = std::fs::read_to_string(&text_rs).ok();
                let pairs = thai_for(&f);
                let pairs: Vec<(&str, &str)> = pairs.iter().map(|(e, t)| (e.as_str(), t.as_str())).collect();
                match crate::project::add_thai(src, &pairs) {
                    Ok(()) if std::fs::read_to_string(&text_rs).ok() != before => out.written.push(text_rs),
                    Ok(()) => {}
                    Err(e) => out.failed.push((text_rs, e.to_string())),
                }
            }
        }
        // A form new to the crate is declared in its main.rs, as adding a form in Studio does.
        // main.rs's own form (the one it shows first) is declared there already.
        // A form for Phai OS is declared by the program itself (its module of forms).
        let main_rs = form.with_file_name("main.rs");
        if let Some(text) = std::fs::read_to_string(&main_rs).ok().filter(|_| !phai_form::surface::is_phai(&f)) {
            let declared = crate::declare_form(&text, &f.form.name);
            if !same_text(&declared, &text) {
                match std::fs::write(&main_rs, declared) {
                    Ok(()) => out.written.push(main_rs),
                    Err(e) => out.failed.push((main_rs, e.to_string())),
                }
            }
        }
    }
    // a language one form of a crate is translated into, every form of it with words should be
    let crate_of = |p: &Path| p.ancestors().skip(1).find(|d| d.join("Cargo.toml").is_file()).map(Path::to_path_buf);
    for (form, langs) in &phai_forms {
        let root = crate_of(form);
        let mut wanted: Vec<&String> = phai_forms.iter().filter(|(o, _)| crate_of(o) == root).flat_map(|(_, l)| l).collect();
        wanted.sort();
        wanted.dedup();
        for lang in wanted {
            if !langs.contains(lang) {
                out.untranslated.push((form.clone(), lang.clone()));
            }
        }
    }
    out
}

/// The form's words with their Thai, for the project's Thai table: Thai Phai Studio already
/// knows for the same words (its own menus and buttons say Save, Cancel, File...), "ฟอร์ม <name>"
/// for a title that is only the form's name (as Add Form gives it), and the English itself for
/// the rest - there to be changed, and the project's test says "not translated" until it is.
pub fn thai_for(f: &FormFile) -> Vec<(String, String)> {
    f.texts()
        .into_iter()
        .map(|en| {
            let th = crate::text::THAI.iter().find(|(e, _)| *e == en).map(|(_, t)| t.to_string());
            let th = th.unwrap_or_else(|| if en == f.form.name { format!("ฟอร์ม {en}") } else { en.clone() });
            (en, th)
        })
        .collect()
}

/// `--gen`'s command line (what follows `--gen`): runs, says what it did, and ends the process -
/// 0 when every form was fine (and, with `--check`, up to date), else 1.
pub fn main(args: &[String]) -> ! {
    attach_console();
    let check = args.iter().any(|a| a == "--check");
    let paths: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with("--")).map(PathBuf::from).collect();
    let paths = if paths.is_empty() { vec![PathBuf::from(".")] } else { paths };
    let forms: Vec<PathBuf> = paths.iter().flat_map(|p| forms_in(p)).collect();
    let o = run(&forms, check);
    for p in &o.written {
        println!("wrote {}", p.display());
    }
    for p in &o.stale {
        println!("not up to date: {}", p.display());
    }
    for (p, e) in &o.failed {
        println!("error: {}: {e}", p.display());
    }
    for (p, want) in &o.misnamed {
        println!("error: {}: the file is not named as its form is: Studio names a form's code by the form's name, so it should be {want} (its .rs, _ui.rs and mod lines too); nothing written", p.display());
    }
    for (p, pin) in &o.pinned {
        println!("pinned: {}: built on phai-ui {pin}, not this Studio's: its code is that Studio's and is left as it is", p.display());
    }
    let errors = o.failed.len() + o.misnamed.len();
    println!("{} form(s), {} file(s) written, {} not up to date, {errors} error(s)", o.forms, o.written.len(), o.stale.len());
    std::process::exit(if errors == 0 && o.stale.is_empty() && o.forms > 0 { 0 } else { 1 });
}

/// `--words LANG <form.phf | folder>...`: each form for Phai OS with words gets its table in `LANG`
/// written whole beside it (`topbar.en.phs`): every key in the form's order with its Thai as a
/// note, the words a table had kept, the rest empty for a person to fill in (strings::write_table).
/// Then the forms' code is written again, with the tables built in. Ends with 0 when every word
/// is translated, 1 when some are not yet (it says how many), 2 for a mistake.
/// `phai-studio --program-words LANG <crate folder>`: a program's own words (the Thai in its code, outside its
/// tests and Studio's `_ui.rs`) in a table beside its Cargo.toml, `<name>.<LANG>.phs`, words given before kept
/// (phai_form::programwords; docs/phaiform.md "ตารางคำ"). Ends with 1 when words are not translated yet.
pub fn program_words_main(args: &[String]) -> ! {
    attach_console();
    let (Some(lang), Some(dir)) = (args.first().filter(|l| phai_surface::words::is_language(l) && l.as_str() != phai_form::strings::FIRST), args.get(1)) else {
        println!("phai-studio --program-words LANG CRATE_FOLDER   (LANG: en, lo... not th)");
        std::process::exit(2);
    };
    let dir = PathBuf::from(dir);
    let name = std::fs::read_to_string(dir.join("Cargo.toml"))
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("name").map(|r| r.trim().trim_start_matches('=').trim().trim_matches('"').to_string())))
        .unwrap_or_else(|| "program".into());
    let mut files = Vec::new();
    let mut stack = vec![dir.join("src")];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                stack.push(p);
            // a test module in its own file (`#[cfg(test)] mod tests;`): tests.rs, or under tests/
            } else if p.extension().is_some_and(|e| e == "rs") && !p.to_string_lossy().ends_with("_ui.rs") && p.file_name().is_some_and(|n| n != "tests.rs") && p.parent().and_then(|d| d.file_name()).is_none_or(|d| d != "tests") {
                files.push(p);
            }
        }
    }
    files.sort();
    let mut texts: Vec<phai_form::programwords::Text> = Vec::new();
    for f in &files {
        let Ok(src) = std::fs::read_to_string(f) else { continue };
        for t in phai_form::programwords::texts_of(&src) {
            if !texts.iter().any(|x| x.words == t.words) {
                texts.push(t);
            }
        }
    }
    let table = dir.join(format!("{name}.{lang}.phs"));
    let old = std::fs::read_to_string(&table).ok();
    let text = phai_form::programwords::write_table(&name, lang, &texts, old.as_deref());
    if old.as_deref() != Some(text.as_str()) {
        if let Err(e) = std::fs::write(&table, &text) {
            println!("error: {}: {e}", table.display());
            std::process::exit(1);
        }
        println!("wrote {}", table.display());
    }
    let missing = phai_form::programwords::missing(&texts, &text);
    println!("{}: {} text(s) from {} file(s), {} not translated yet", table.display(), texts.len(), files.len(), missing);
    std::process::exit(i32::from(missing > 0));
}

pub fn words_main(args: &[String]) -> ! {
    attach_console();
    let Some(lang) = args.first().filter(|l| phai_surface::words::is_language(l) && l.as_str() != phai_form::strings::FIRST) else {
        println!("phai-studio --words LANG FORM.phf|FOLDER...   (LANG: en, lo, km, my... not th, the forms' own)");
        std::process::exit(2);
    };
    let paths: Vec<PathBuf> = args[1..].iter().map(PathBuf::from).collect();
    let paths = if paths.is_empty() { vec![PathBuf::from(".")] } else { paths };
    let forms: Vec<PathBuf> = paths.iter().flat_map(|p| forms_in(p)).collect();
    let (mut missing, mut errors) = (0, 0);
    for form in &forms {
        let f = match std::fs::read_to_string(form).map_err(|e| e.to_string()).and_then(|s| FormFile::parse(&s).map_err(|e| e.to_string())) {
            Ok(f) => f,
            Err(e) => {
                println!("error: {}: {e}", form.display());
                errors += 1;
                continue;
            }
        };
        if !phai_form::surface::is_phai(&f) || !phai_form::strings::words_of(&f).iter().any(|w| phai_form::strings::needs_words(&w.first)) {
            continue;
        }
        let Some(stem) = form.file_name().and_then(|n| n.to_str()).and_then(phai_form::form_stem) else { continue };
        let table = form.with_file_name(format!("{stem}.{lang}.phs"));
        let old = std::fs::read_to_string(&table).ok();
        let text = phai_form::strings::write_table(&f, lang, old.as_deref());
        if old.as_deref() != Some(text.as_str()) {
            if let Err(e) = std::fs::write(&table, &text) {
                println!("error: {}: {e}", table.display());
                errors += 1;
                continue;
            }
            println!("wrote {}", table.display());
        }
        let r = phai_form::strings::compare(&f, lang, &text);
        if !r.missing.is_empty() {
            println!("{}: {} word(s) not translated yet", table.display(), r.missing.len());
            missing += r.missing.len();
        }
    }
    let o = run(&forms, false);
    for p in &o.written {
        println!("wrote {}", p.display());
    }
    errors += o.failed.len();
    std::process::exit(if errors > 0 { 2 } else if missing > 0 { 1 } else { 0 });
}

/// The console it was started from, for another command's printing (`check`).
pub fn attach_console_pub() {
    attach_console();
}

/// A release Phai Studio is a windowed program, with no console of its own: what `--gen` prints
/// goes to the console it was started from.
fn attach_console() {
    crate::host::attach_console();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phai-gen-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        d
    }

    /// A crate built on a phai-ui pinned to another Studio (phai-desk: a git rev of a released
    /// Studio): its forms' code is that Studio's - not written over by --gen, opening or building
    /// (this Studio's would call what that phai-ui lacks), not counted out of date, and said with the pin.
    /// A path is this Studio's own, written as before.
    #[test]
    fn a_crate_on_a_pinned_phai_ui_keeps_its_forms_code() {
        assert_eq!(pin_of(r#"{ git = "https://github.com/kirati-ai/phai-studio", rev = "75c39ab0619a52426551670e9f0d81b082e1b601", features = ["browser"] }"#).as_deref(), Some("git https://github.com/kirati-ai/phai-studio rev 75c39ab"));
        assert_eq!(pin_of(r#"{ version = "0.2", default-features = false }"#).as_deref(), Some("version 0.2"));
        assert_eq!(pin_of(r#""0.2.25""#).as_deref(), Some("version 0.2.25"));
        assert_eq!(pin_of(r#"{ path = "D:/Project.NET/phai-studio/crates/phai-ui" }"#), None);
        assert_eq!(ui_spec("[dependencies.phai-ui]
git = \"x\"
tag = \"v1\"
[dev-dependencies]
").as_deref().and_then(pin_of).as_deref(), Some("git x tag v1"));
        assert_eq!(ui_spec("[dependencies]
phai-ui-os = { path = \"p\" }
"), None, "phai-ui-os is not phai-ui");
        let d = scratch("pinned");
        std::fs::write(d.join("Cargo.toml"), "[package]
name = \"p\"
[dependencies]
phai-ui = { git = \"https://example/phai-studio\", rev = \"abcdef123456\" }
").unwrap();
        std::fs::write(d.join("src").join("main.rs"), "fn main() {}
").unwrap();
        let mut f = crate::project::first_form();
        f.form.name = "Orders".into();
        std::fs::write(d.join("src").join("orders.phf"), f.to_toml()).unwrap();
        std::fs::write(d.join("src").join("orders_ui.rs"), "// the pinned Studio's code
").unwrap();
        for o in [run(&forms_in(&d), false), run(&forms_in(&d), true), refresh(&d)] {
            assert_eq!(o.pinned, vec![(d.join("src").join("orders.phf"), "git https://example/phai-studio rev abcdef1".to_string())]);
            assert!(o.written.is_empty() && o.stale.is_empty() && o.failed.is_empty());
        }
        assert_eq!(std::fs::read_to_string(d.join("src").join("orders_ui.rs")).unwrap(), "// the pinned Studio's code
");
        // pinned by the workspace above it
        std::fs::write(d.join("Cargo.toml"), "[package]
name = \"p\"
[dependencies]
phai-ui.workspace = true
").unwrap();
        let root = d.parent().unwrap().join(format!("phai-gen-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("app").join("src")).unwrap();
        std::fs::write(root.join("Cargo.toml"), "[workspace]
members = [\"app\"]
[workspace.dependencies]
phai-ui = { version = \"0.2\" }
").unwrap();
        std::fs::write(root.join("app").join("Cargo.toml"), "[package]
name = \"app\"
[dependencies]
phai-ui = { workspace = true }
").unwrap();
        std::fs::write(root.join("app").join("src").join("orders.phf"), f.to_toml()).unwrap();
        assert_eq!(pinned_ui(&root.join("app").join("src").join("orders.phf")).as_deref(), Some("version 0.2"));
        // this Studio's own, by path: written
        std::fs::write(d.join("Cargo.toml"), "[package]
name = \"p\"
[dependencies]
phai-ui = { path = \"../phai-studio/crates/phai-ui\" }
").unwrap();
        let o = run(&forms_in(&d), false);
        assert!(o.pinned.is_empty() && o.written.contains(&d.join("src").join("orders_ui.rs")));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A form whose file is not named as its form is (phai-desk's `signin_form.phf` holding
    /// `SignInForm`, its code `signin_form_ui.rs`): nothing written beside it, not a second copy
    /// named from the form, and it is said, with the name it should have; opening the project too.
    /// A form for Phai OS's string tables: built into its code; what a table lacks or has more is
    /// said, and a form of the same crate with no table in a language the others have; `--words`'
    /// table written whole reads back with only the empty words missing.
    #[test]
    fn a_phai_form_s_tables_are_built_in_and_checked() {
        let d = scratch("words");
        let src = d.join("src");
        let form = |name: &str, title: &str| format!("format = 1

[form]
name = \"{name}\"
title = \"{title}\"
size = [200, 50]
platform = \"phai\"

[[control]]
kind = \"button\"
id = \"ok\"
text = \"ตกลง\"
bounds = [0, 0, 80, 30]
");
        std::fs::write(src.join("bar.phf"), form("Bar", "แถบ")).unwrap();
        std::fs::write(src.join("dock.phf"), form("Dock", "ท่า")).unwrap();
        std::fs::write(src.join("bar.en.phs"), "ok.Text = OK
old.Text = Gone
").unwrap();
        let forms = vec![src.join("bar.phf"), src.join("dock.phf")];
        let out = run(&forms, true);
        assert_eq!(out.words.len(), 1, "{:?}", out.words);
        assert_eq!((out.words[0].1.missing.clone(), out.words[0].1.stale.clone()), (vec!["form.Title".to_string()], vec!["old.Text".to_string()]));
        assert_eq!(out.untranslated, [(src.join("dock.phf"), "en".to_string())], "dock has no English while bar has");
        let out = run(&forms, false);
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        let ui = std::fs::read_to_string(src.join("bar_ui.rs")).unwrap();
        assert!(ui.contains("pub static WORDS_EN: phai_surface::words::Table = &[
    (\"ok.Text\", \"OK\"),
];"), "{ui}");
        // a changed table: the code is no longer what Studio writes, and check says so
        std::fs::write(src.join("bar.en.phs"), "ok.Text = Okay
form.Title = Bar
").unwrap();
        assert_eq!(run(&forms, true).stale, [src.join("bar_ui.rs")]);
        // the table Studio writes for a person to fill in
        let dock = FormFile::parse(&form("Dock", "ท่า")).unwrap();
        let t = phai_form::strings::write_table(&dock, "en", None);
        assert_eq!(phai_form::strings::compare(&dock, "en", &t).missing, ["form.Title", "ok.Text"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_form_not_named_as_its_file_gets_no_second_copy() {
        let d = scratch("misnamed");
        std::fs::write(d.join("src").join("main.rs"), "mod signin_form;
mod signin_form_ui;
fn main() {}
").unwrap();
        let mut f = crate::project::first_form();
        f.form.name = "SignInForm".into();
        std::fs::write(d.join("src").join("signin_form.phf"), f.to_toml()).unwrap();
        std::fs::write(d.join("src").join("signin_form_ui.rs"), "// the code the program uses
").unwrap();
        for o in [run(&forms_in(&d), false), run(&forms_in(&d), true), refresh(&d)] {
            assert_eq!(o.misnamed, vec![(d.join("src").join("signin_form.phf"), "sign_in_form.phf".to_string())]);
            assert!(o.written.is_empty() && o.stale.is_empty(), "{:?} {:?}", o.written, o.stale);
        }
        assert!(!d.join("src").join("sign_in_form_ui.rs").exists() && !d.join("src").join("sign_in_form.rs").exists());
        assert_eq!(std::fs::read_to_string(d.join("src").join("main.rs")).unwrap(), "mod signin_form;
mod signin_form_ui;
fn main() {}
");
    }

    /// A form that has its code already is not new to the crate, though main.rs does not declare it
    /// and it has no `<name>.rs` (phai-desk's tray form: declared in lib.rs, its program in tray.rs):
    /// only its `_ui.rs` is written again; no first `.rs`, Thai rows or main.rs line.
    #[test]
    fn a_form_with_code_already_is_not_added_again() {
        let d = scratch("existing");
        let main = "fn main() {}
";
        std::fs::write(d.join("src").join("main.rs"), main).unwrap();
        std::fs::write(d.join("src").join("lib.rs"), "pub mod tray_form_ui;
").unwrap();
        let mut f = crate::project::first_form();
        f.form.name = "TrayForm".into();
        std::fs::write(d.join("src").join("tray_form.phf"), f.to_toml()).unwrap();
        std::fs::write(d.join("src").join("tray_form_ui.rs"), "// an older Studio's code
").unwrap();
        let o = run(&forms_in(&d), false);
        assert_eq!(o.written, vec![d.join("src").join("tray_form_ui.rs")]);
        assert!(!d.join("src").join("tray_form.rs").exists() && !d.join("src").join("text.rs").exists());
        assert_eq!(std::fs::read_to_string(d.join("src").join("main.rs")).unwrap(), main);
    }

    /// Opening or building a project: a form's code left behind (an older Studio's, a hand's
    /// edit) written again, its `os/` too; the program's own code, main.rs, a template's form and
    /// code already in step left alone.
    #[test]
    fn a_projects_forms_code_is_never_left_behind() {
        let d = scratch("refresh");
        let main = "mod orders;\nmod orders_ui;\nfn main() {}\n";
        std::fs::write(d.join("src").join("main.rs"), main).unwrap();
        let mut f = crate::project::first_form();
        f.form.name = "Orders".into();
        std::fs::write(d.join("src").join("orders.phf"), f.to_toml()).unwrap();
        std::fs::write(d.join("src").join("orders_ui.rs"), "// an older Studio's code\n").unwrap();
        std::fs::create_dir_all(d.join("src").join("os")).unwrap();
        std::fs::create_dir_all(d.join("templates")).unwrap();
        std::fs::write(d.join("templates").join("blank.phf"), f.to_toml()).unwrap();
        let o = refresh(&d);
        assert!(o.failed.is_empty(), "{:?}", o.failed);
        assert_eq!(o.forms, 1, "a template's form is not the project's");
        assert_eq!(o.written.len(), 2, "{:?}", o.written);
        let ui = std::fs::read_to_string(d.join("src").join("orders_ui.rs")).unwrap();
        assert!(ui.contains("pub struct OrdersUi"), "{ui}");
        assert!(std::fs::read_to_string(d.join("src").join("os").join("orders_ui.rs")).unwrap().contains("for Linux"));
        assert!(!d.join("src").join("orders.rs").exists(), "the program's own code is not made here");
        assert_eq!(std::fs::read_to_string(d.join("src").join("main.rs")).unwrap(), main);
        assert!(!d.join("templates").join("blank_ui.rs").exists());
        // in step now: nothing written the second time
        assert!(refresh(&d).written.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_new_forms_words_join_the_thai_table() {
        let d = scratch("thai");
        std::fs::write(d.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(d.join("src").join("main.rs"), "fn main() {}\n").unwrap();
        let table = "pub static THAI: &[(&str, &str)] = &[\n    (\"Hello\", \"สวัสดี\"),\n];\n";
        std::fs::write(d.join("src").join("text.rs"), table).unwrap();
        let mut f = crate::project::first_form();
        f.form.name = "Orders".into();
        f.form.title = "Orders".into();
        f.control.clear();
        let mut save = phai_form::Control::new(phai_form::Kind::Button, "save", [8, 8, 80, 24]);
        save.text = Some("Save".into());
        let mut hello = phai_form::Control::new(phai_form::Kind::Label, "hello", [8, 40, 80, 24]);
        hello.text = Some("Hello".into());
        let mut odd = phai_form::Control::new(phai_form::Kind::Label, "odd", [8, 72, 80, 24]);
        odd.text = Some("Zebra crossings".into());
        f.control = vec![save, hello, odd];
        let form = d.join("src").join("orders.phf");
        std::fs::write(&form, f.to_toml()).unwrap();
        let o = run(std::slice::from_ref(&form), false);
        assert!(o.failed.is_empty(), "{:?}", o.failed);
        let text = std::fs::read_to_string(d.join("src").join("text.rs")).unwrap();
        assert!(text.contains("(\"Orders\", \"ฟอร์ม Orders\")"), "{text}");
        assert!(text.contains("(\"Save\", \"บันทึก\")"), "{text}");
        assert!(text.contains("(\"Zebra crossings\", \"Zebra crossings\")"), "{text}");
        assert_eq!(text.matches("\"Hello\"").count(), 1, "{text}");
        // A form that is not new leaves the table alone.
        std::fs::write(d.join("src").join("text.rs"), table).unwrap();
        run(std::slice::from_ref(&form), false);
        assert_eq!(std::fs::read_to_string(d.join("src").join("text.rs")).unwrap(), table);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn writes_the_code_then_finds_it_up_to_date() {
        let d = scratch("ok");
        std::fs::write(d.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(d.join("src").join("main.rs"), "mod main_window;\nmod main_window_ui;\n\nfn main() {}\n").unwrap();
        let mut f = crate::project::first_form();
        std::fs::write(d.join("src").join("main_window.phf"), f.to_toml()).unwrap();
        f.form.name = "Second".into();
        std::fs::write(d.join("src").join("second.phf"), f.to_toml()).unwrap();
        let forms = forms_in(&d);
        assert_eq!(forms.len(), 2);
        let o = run(&forms, false);
        assert!(o.failed.is_empty(), "{:?}", o.failed);
        assert!(d.join("src").join("main_window_ui.rs").is_file());
        assert!(d.join("src").join("second.rs").is_file());
        let main_rs = std::fs::read_to_string(d.join("src").join("main.rs")).unwrap();
        assert!(main_rs.contains("mod second;") && main_rs.contains("mod second_ui;"), "{main_rs}");
        assert_eq!(main_rs.matches("mod main_window;").count(), 1);
        // A second run, and a check: nothing to do.
        assert!(run(&forms, false).written.is_empty());
        let c = run(&forms, true);
        assert!(c.stale.is_empty() && c.failed.is_empty());
        // CRLF from git is not a change.
        let ui = d.join("src").join("second_ui.rs");
        let text = std::fs::read_to_string(&ui).unwrap();
        std::fs::write(&ui, text.replace('\n', "\r\n")).unwrap();
        assert!(run(&forms, true).stale.is_empty());
        // An edit by hand is.
        std::fs::write(&ui, format!("{text}// edited\n")).unwrap();
        assert_eq!(run(&forms, true).stale, vec![ui]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// apps/sample's code is what saving its forms in Studio makes - the theme to watch named
    /// `theme.css`, not `src/../theme.css`.
    #[test]
    fn the_sample_is_up_to_date() {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("sample");
        let o = run(&forms_in(&sample), true);
        assert_eq!(o.forms, 2);
        assert!(o.stale.is_empty() && o.failed.is_empty(), "{o:?}");
    }

    /// A form for Phai OS (phai-surface's sample, with a list, a document, a password box): its
    /// code is what Studio writes on saving it, and no main.rs or Thai table is touched for it.
    #[test]
    fn a_phai_forms_code_is_what_studio_writes() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("crates").join("phai-surface").join("tests").join("office");
        let form = dir.join("office.phf");
        let o = run(std::slice::from_ref(&form), true);
        assert!(o.stale.is_empty() && o.failed.is_empty(), "{o:?}");
        let f = FormFile::parse(&std::fs::read_to_string(&form).unwrap()).unwrap();
        let code = codegen::generate(&f, &codegen::Options { form_file: Some("tests/office/office.phf".into()), ..Default::default() });
        assert!(same_text(&code, &std::fs::read_to_string(dir.join("office_ui.rs")).unwrap()));
        assert!(code.contains("kind: Kind::List, id: \"files\"") && code.contains("class: \"document\"") && code.contains("class: \"password\""), "{code}");
        // written into a copy: only its own two files
        let d = scratch("phai");
        std::fs::write(d.join("Cargo.toml"), "[package]
name = \"x\"
").unwrap();
        std::fs::write(d.join("src").join("main.rs"), "fn main() {}
").unwrap();
        let copy = d.join("src").join("office.phf");
        std::fs::copy(&form, &copy).unwrap();
        let o = run(std::slice::from_ref(&copy), false);
        assert!(o.failed.is_empty(), "{:?}", o.failed);
        assert_eq!(o.written, vec![d.join("src").join("office_ui.rs"), d.join("src").join("office.rs")]);
        assert_eq!(std::fs::read_to_string(d.join("src").join("main.rs")).unwrap(), "fn main() {}
");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_form_with_a_mistake_is_named_and_nothing_written() {
        let d = scratch("bad");
        let form = d.join("src").join("broken.phf");
        std::fs::write(&form, "format = 1\n[form\n").unwrap();
        let o = run(&forms_in(&d), false);
        assert_eq!(o.failed.len(), 1);
        assert_eq!(o.failed[0].0, form);
        assert!(o.written.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn target_and_hidden_folders_are_left_out() {
        let d = scratch("skip");
        for sub in ["target", ".git"] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
            std::fs::write(d.join(sub).join("a.phf"), "").unwrap();
        }
        std::fs::write(d.join("src").join("b.phf"), "").unwrap();
        assert_eq!(forms_in(&d), vec![d.join("src").join("b.phf")]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
