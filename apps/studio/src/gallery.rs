//! The theme gallery (docs/theme-plan.md 6; the owner: "ทำข้อต่อไปของธีมเลย"): Phai's own packs, the
//! project's (`themes/<id>/`) and the person's library (`%APPDATA%\Phai Studio\themes`), chosen
//! in Tools > Theme > Theme Gallery or the Theme Editor's menu Gallery. A pack is the first
//! `@import` of the project's `theme.css`: one line, and every form that takes the project's theme,
//! every platform, the designer and a running debug build follow it; what the file says after the
//! line - the project's own - still wins. A pack from the library is copied into the project first,
//! so the project carries everything it is built from.

use std::path::{Path, PathBuf};

use phai_ui::theme::{self, pack::Pack};
use phai_ui::theme_edit;

/// Where a pack of the gallery is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Built into Phai: `phai:<id>`.
    Phai,
    /// The project's `themes/<id>/`.
    Project,
    /// The person's library, `%APPDATA%\Phai Studio\themes\<id>`.
    Library,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub pack: Pack,
    pub place: Place,
}

impl Entry {
    /// What the project's `theme.css` imports to start from it.
    pub fn import(&self) -> String {
        match self.place {
            Place::Phai => self.pack.import(""),
            _ => self.pack.import(&format!("themes/{}", self.pack.id)),
        }
    }

    /// Its name in the menu: the language shown, and where it is when not Phai's own.
    pub fn label(&self) -> String {
        let name = self.pack.title(phai_ui::text::is_thai()).replace('&', "&&");
        match self.place {
            Place::Phai => name,
            Place::Project => crate::tf("{0} (this project's)", &[&name]),
            Place::Library => crate::tf("{0} (your library)", &[&name]),
        }
    }
}

/// The person's library of packs (`PHAI_THEME_LIBRARY`: a test's own).
pub fn library_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("PHAI_THEME_LIBRARY") {
        return Some(PathBuf::from(d));
    }
    crate::settings_dir().map(|d| d.join("themes"))
}

/// Every pack to choose from: Phai's, then the project's, then the library's that the project does
/// not carry already (the same id). Packs that do not read are left out (`phai-studio check` says
/// which of a project's, and why).
pub fn entries(root: Option<&Path>) -> Vec<Entry> {
    let mut out: Vec<Entry> = theme::pack::gallery().into_iter().map(|pack| Entry { pack, place: Place::Phai }).collect();
    if let Some(r) = root {
        out.extend(theme::pack::packs_in(&r.join("themes")).into_iter().flatten().map(|pack| Entry { pack, place: Place::Project }));
    }
    if let Some(lib) = library_dir() {
        for pack in theme::pack::packs_in(&lib).into_iter().flatten() {
            if !out.iter().any(|e| e.place == Place::Project && e.pack.id == pack.id) {
                out.push(Entry { pack, place: Place::Library });
            }
        }
    }
    out
}

/// The palette's variables (the Theme Editor's Palette): what a pack gives, so a theme taking a
/// pack lets go of its own - in every mode - or the pack would not show.
pub fn palette() -> Vec<&'static str> {
    crate::themeedit::VARS.iter().map(|(name, _)| *name).collect()
}

/// `css` starting from `import`: its first `@import` changed (or one put first) and the palette's
/// colours it set itself taken out, in `:root` and every mode; its rules and other variables stay.
pub fn apply(css: &str, import: &str) -> String {
    let mut css = theme_edit::set_base(css, import);
    for sel in [":root".to_string()].into_iter().chain(theme::standard::MODES.iter().map(|m| format!(":root.{m}"))) {
        for name in palette() {
            css = theme_edit::remove_prop(&css, &sel, name);
        }
    }
    css
}

/// The entry the project's theme starts from now (its first `@import`), if it is in the gallery.
pub fn current<'a>(css: &str, entries: &'a [Entry]) -> Option<&'a Entry> {
    let base = theme_edit::base(css)?;
    let base = if base == "phai:dark" { "phai:light".to_string() } else { base };
    entries.iter().find(|e| e.import() == base)
}

/// `from` copied into `to` with everything in it, folders too.
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()))?;
        } else {
            std::fs::copy(&p, to.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// A pack in folder `dir` (the library's, or one brought from anywhere) copied into the project:
/// `root/themes/<id>/`, read back from there. A pack there already of the same id is replaced -
/// the newer version - unless it is that same folder.
pub fn bring_in(root: &Path, dir: &Path) -> Result<Entry, String> {
    let pack = Pack::read(dir)?;
    let into = root.join("themes").join(&pack.id);
    let same = into.canonicalize().ok().zip(dir.canonicalize().ok()).is_some_and(|(a, b)| a == b);
    if !same {
        if into.exists() {
            std::fs::remove_dir_all(&into).map_err(|e| format!("{}: {e}", into.display()))?;
        }
        copy_dir(dir, &into).map_err(|e| format!("{}: {e}", into.display()))?;
    }
    Ok(Entry { pack: Pack::read(&into)?, place: Place::Project })
}

/// The project's theme (`root/theme.css`, made when it has none) starting from `entry`: a library
/// pack brought in first. Returns the file's new words, written.
pub fn use_in_project(root: &Path, entry: &Entry) -> Result<String, String> {
    let entry = match (entry.place, &entry.pack.dir) {
        (Place::Library, Some(dir)) => bring_in(root, dir)?,
        _ => entry.clone(),
    };
    let file = root.join("theme.css");
    let css = std::fs::read_to_string(&file).unwrap_or_default();
    let new = apply(&css, &entry.import());
    // it must read, with the project's own packs beside it, before it is written
    theme::parse_in(&new, root).map_err(|e| format!("theme.css: line {}: {}", e.line, e.message))?;
    std::fs::write(&file, &new).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(new)
}

/// The project's theme saved as a pack in the person's library (`library/<id>/`): its `theme.css`
/// as it is, with any pack it imports from the project put in place (a pack stands alone), and
/// `theme.toml` saying what it is. Returns the folder.
pub fn save_to_library(root: &Path, name: &str, author: &str) -> Result<PathBuf, String> {
    let file = root.join("theme.css");
    let css = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    // Phai's own imports stay imports (every Phai program has them); the project's files go in
    let css = inline_files(&css, root)?;
    let lib = library_dir().ok_or("no %APPDATA%")?;
    let id = theme::pack::id_of(name);
    let base = theme_edit::base(&css).filter(|b| b.starts_with("phai:"));
    let pack = Pack { id: id.clone(), name: name.to_string(), name_th: name.to_string(), author: author.to_string(), version: "1.0".into(), based_on: base, css, ..Default::default() };
    let dir = lib.join(&id);
    pack.save(&dir)?;
    Pack::read(&dir)?;
    Ok(dir)
}

/// `css` with each `@import` of a file (not `phai:`) put in its place, the files read in `dir`.
fn inline_files(css: &str, dir: &Path) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = css;
    let code = |s: &str| -> Option<(usize, usize, String)> {
        let blank = blank(s);
        let i = blank.find("@import")?;
        let end = i + blank[i..].find(';')?;
        let what = blank[i + 7..end].trim().trim_matches(|c| c == '"' || c == '\'').to_string();
        Some((i, end, what))
    };
    while let Some((i, end, what)) = code(rest) {
        out.push_str(&rest[..i]);
        if what.starts_with("phai:") {
            out.push_str(&rest[i..=end]);
        } else {
            let text = std::fs::read_to_string(dir.join(&what)).map_err(|e| format!("@import {what:?}: {e}"))?;
            let sub = Path::new(&what).parent().map(|p| dir.join(p)).unwrap_or_else(|| dir.to_path_buf());
            out.push_str(&format!("/* {what} */\n"));
            out.push_str(&inline_files(&text, &sub)?);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// `s` with its comments' bytes spaces: the same places.
fn blank(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            let end = s[i + 2..].find("*/").map(|e| i + 2 + e + 2).unwrap_or(b.len());
            out.extend(b[i..end].iter().map(|&c| if c == b'\n' { b'\n' } else { b' ' }));
            i = end;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phai-gallery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_pack_is_one_line_of_the_projects_theme() {
        // the palette the file set goes, its own rules stay
        let mine = "@import \"phai:light\";\n:root { --accent: #ff0000; --radius-m: 6px; }\n:root.dark { --surface: #000000; }\nbutton { border-radius: 10px; }\n";
        let o = apply(mine, "phai:ocean");
        assert!(o.starts_with("@import \"phai:ocean\";\n"), "{o}");
        assert!(!o.contains("--accent") && !o.contains("--surface") && o.contains("--radius-m: 6px") && o.contains("border-radius: 10px"), "{o}");
        let th = theme::Theme::parse(&o).unwrap();
        assert_eq!(th.var_color("--brand").unwrap().hex(), "#1c6fd1");
        assert_eq!(th.in_mode("dark").var_color("--surface").unwrap().hex(), "#1b2230");
        // a file with no import yet: one put first
        assert!(apply("button { color: red; }", "phai:rose").starts_with("@import \"phai:rose\";\nbutton"));
        // which one it is now
        let all: Vec<Entry> = theme::pack::gallery().into_iter().map(|pack| Entry { pack, place: Place::Phai }).collect();
        assert_eq!(current(&o, &all).map(|e| e.pack.id.as_str()), Some("ocean"));
        assert_eq!(current("@import \"phai:dark\";", &all).map(|e| e.pack.id.as_str()), Some("light"));
        assert!(current("button { color: red; }", &all).is_none());
    }

    #[test]
    fn a_library_pack_comes_into_the_project_and_back_out() {
        let settings = temp("settings");
        std::env::set_var("PHAI_THEME_LIBRARY", settings.join("themes"));
        let root = temp("project");
        std::fs::write(root.join("theme.css"), "@import \"phai:light\";\nbutton { border-radius: 10px; }\n").unwrap();
        // a pack in the library, with a file of its own beside its sheet
        let lib = library_dir().unwrap().join("harbour");
        let pack = Pack { id: "harbour".into(), name: "Harbour".into(), name_th: "ท่าเรือ".into(), css: "@import \"phai:ocean\";\n@import \"more.css\";\n:root { --brand: #0b5394; }\n".into(), ..Default::default() };
        pack.save(&lib).unwrap();
        std::fs::write(lib.join("more.css"), "edit { border-radius: 7px; }").unwrap();
        let found = entries(Some(&root));
        let e = found.iter().find(|e| e.pack.id == "harbour").unwrap();
        assert_eq!(e.place, Place::Library);
        assert!(e.label().contains("Harbour"));
        // chosen: copied in, imported by its path, the project's own rule kept
        let css = use_in_project(&root, e).unwrap();
        assert!(root.join("themes/harbour/more.css").is_file());
        assert!(css.starts_with("@import \"themes/harbour/theme.css\";\n") && css.contains("border-radius: 10px"), "{css}");
        let th = theme::load(&root.join("theme.css")).unwrap();
        assert_eq!(th.var_color("--brand").unwrap().hex(), "#0b5394");
        // the project's now, not the library's twice
        let found = entries(Some(&root));
        assert_eq!(found.iter().filter(|e| e.pack.id == "harbour").map(|e| e.place).collect::<Vec<_>>(), vec![Place::Project]);
        assert_eq!(current(&css, &found).map(|e| e.place), Some(Place::Project));
        // and the generated code builds the pack's files in
        let files = crate::theme_imports(&root.join("src"), "../theme.css");
        assert_eq!(files, vec![("themes/harbour/theme.css".to_string(), "../themes/harbour/theme.css".to_string()), ("themes/harbour/more.css".to_string(), "../themes/harbour/more.css".to_string())]);
        // the project's theme saved as a pack of its own: it stands alone
        let dir = save_to_library(&root, "Our Office", "the owner").unwrap();
        assert!(dir.ends_with("our-office"));
        let back = Pack::read(&dir).unwrap();
        assert!(!back.css.contains("@import \"themes/") && !back.css.contains("@import \"more.css") && back.css.contains("@import \"phai:ocean\";") && back.css.contains("border-radius: 7px"), "{}", back.css);
        assert_eq!(back.theme().unwrap().var_color("--brand").unwrap().hex(), "#0b5394");
        // a broken pack is said, not shown
        std::fs::create_dir_all(root.join("themes/broken")).unwrap();
        std::fs::write(root.join("themes/broken/theme.css"), "button { bogus: 1; }").unwrap();
        assert!(!entries(Some(&root)).iter().any(|e| e.pack.id == "broken"));
        std::env::remove_var("PHAI_THEME_LIBRARY");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&settings);
    }
}
