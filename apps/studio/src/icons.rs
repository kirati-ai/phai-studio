//! A project's icons: Phai's SVG icons (phai-icon's subset of SVG Tiny 1.2), kept in the folder
//! the project file names (`icons = "assets/icons"` in the `.phj`), `name.svg` at 24 units and
//! `16/name.svg` drawn for 16 pixels, with their Thai names in `names.txt` (`name = ชื่อไทย`).
//!
//! The designer draws a Phai form's icons from here, as Phai OS will; Project > Import Icons
//! brings SVG files in, checked line by line first (the owner, 2026-12-04: "ถ้าวาดเป็น svg ไว้
//! phai studio ก็ต้อง import icon เหล่านั้นมาได้").

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::projfile::Project;

/// The project file (`.phj`) nearest above `path`, and its folder.
pub fn project_file(path: &Path) -> Option<PathBuf> {
    let mut dir = if path.is_dir() { Some(path) } else { path.parent() };
    while let Some(d) = dir {
        if let Ok(entries) = std::fs::read_dir(d) {
            for e in entries.flatten() {
                if crate::projfile::is_project_file(&e.path()) {
                    return Some(e.path());
                }
            }
        }
        dir = d.parent();
    }
    None
}

/// The icon folder of the project `path` is in: the one its `.phj` names, else `icons` beside it.
pub fn folder(path: &Path) -> Option<PathBuf> {
    let phj = project_file(path)?;
    let p = Project::read(&phj).ok()?;
    let dir = phj.parent()?;
    Some(dir.join(if p.icons.trim().is_empty() { "icons" } else { p.icons.trim() }))
}

/// The cursor folder of the project `path` is in (phai-os's request 8): the one its `.phj` names
/// (`cursors = "assets/cursors"`), else `cursors` beside it.
pub fn cursor_folder(path: &Path) -> Option<PathBuf> {
    let phj = project_file(path)?;
    let p = Project::read(&phj).ok()?;
    let dir = phj.parent()?;
    Some(dir.join(if p.cursors.trim().is_empty() { "cursors" } else { p.cursors.trim() }))
}

/// The cursors of `folder`: each file's name (a CSS `cursor` keyword), sorted.
pub fn cursor_names(folder: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".svg").map(str::to_string)).collect();
    v.sort();
    v
}

/// Cursor `name` of `folder` drawn `px` square in its own colours: R G B A, and its hotspot in
/// pixels. None when there is no such file or it is not a cursor (phai-icon's check).
pub fn cursor(folder: &Path, name: &str, px: usize) -> Option<(Vec<u8>, (usize, usize))> {
    let text = std::fs::read_to_string(folder.join(format!("{name}.svg"))).ok()?;
    let c = phai_icon::cursor::read_cursor(&text).ok()?;
    let img = phai_icon::draw::draw(&c.icon, px, px, (0, 0, 0));
    Some((img.rgba, phai_icon::cursor::hotspot_px(&c, px)))
}

/// The file of icon `name` for `px` pixels in `folder`: `16/name.svg` for 16 or fewer when there
/// is one, else `name.svg`. A name may end in `-16` (phai-display's 16 px names).
pub fn file(folder: &Path, name: &str, px: i32) -> Option<PathBuf> {
    let (stem, small) = match name.strip_suffix("-16") {
        Some(s) => (s, true),
        None => (name, px <= 16),
    };
    let sixteen = folder.join("16").join(format!("{stem}.svg"));
    let big = folder.join(format!("{stem}.svg"));
    [small.then_some(sixteen), Some(big)].into_iter().flatten().find(|p| p.is_file())
}

thread_local! {
    /// Drawn icons, by file and size: their coverage.
    static DRAWN: std::cell::RefCell<HashMap<(PathBuf, i32), Option<Vec<u8>>>> = Default::default();
}

/// Icon `name` of the project's `folder` drawn `px` square: its coverage (0 to 255), row by row.
pub fn coverage(folder: &Path, name: &str, px: i32) -> Option<Vec<u8>> {
    let f = file(folder, name, px)?;
    DRAWN.with(|m| {
        m.borrow_mut()
            .entry((f.clone(), px))
            .or_insert_with(|| {
                let text = std::fs::read_to_string(&f).ok()?;
                let icon = phai_icon::read(&text, phai_icon::Kind::Icon).or_else(|_| phai_icon::read(&text, phai_icon::Kind::Mark)).ok()?;
                let img = phai_icon::draw::draw(&icon, px as usize, px as usize, (255, 255, 255));
                Some((0..(px * px) as usize).map(|i| img.alpha(i % px as usize, i / px as usize)).collect())
            })
            .clone()
    })
}

/// Forgets what was drawn (after an import).
pub fn forget() {
    DRAWN.with(|m| m.borrow_mut().clear());
}

/// What an import did with one file.
#[derive(Debug, PartialEq, Eq)]
pub enum Imported {
    /// Taken in as this name (`16/` when drawn for 16 pixels).
    Taken(String),
    /// Refused: what in it is outside Phai's subset, by line.
    Refused(String),
}

/// Brings `svg` into the icon folder `folder`: checked against Phai's subset (named by line when
/// it is not), into `16/` when its view box is 16 units, its name added to `names.txt` (for its
/// Thai name to be written) when it has none.
pub fn import(folder: &Path, svg: &Path) -> Imported {
    let name = svg.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let text = match std::fs::read_to_string(svg) {
        Ok(t) => t,
        Err(e) => return Imported::Refused(format!("{}: {e}", svg.display())),
    };
    let icon = match phai_icon::read(&text, phai_icon::Kind::Icon) {
        Ok(i) => i,
        Err(ps) => return Imported::Refused(ps.iter().map(|p| format!("{name}.svg: {p}")).collect::<Vec<_>>().join("\n")),
    };
    let small = icon.view[2] <= 16.0 && icon.view[3] <= 16.0;
    let dest_dir = if small { folder.join("16") } else { folder.to_path_buf() };
    if let Err(e) = std::fs::create_dir_all(&dest_dir).and_then(|_| std::fs::write(dest_dir.join(format!("{name}.svg")), &text)) {
        return Imported::Refused(format!("{}: {e}", dest_dir.display()));
    }
    let names = folder.join("names.txt");
    let list = std::fs::read_to_string(&names).unwrap_or_default();
    if !list.lines().any(|l| l.split_once('=').is_some_and(|(n, _)| n.trim() == name)) {
        let mut list = list;
        if !list.is_empty() && !list.ends_with('\n') {
            list.push('\n');
        }
        list.push_str(&format!("{name} = {name}\n"));
        let _ = std::fs::write(&names, list);
    }
    forget();
    Imported::Taken(if small { format!("16/{name}") } else { name })
}

/// The icons of `folder` with their Thai names (from `names.txt`; the name itself when none).
pub fn list(folder: &Path) -> Vec<(String, String)> {
    let thai: HashMap<String, String> = std::fs::read_to_string(folder.join("names.txt"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('=').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())))
        .collect();
    let mut out: Vec<(String, String)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".svg").map(str::to_string))
        .map(|n| {
            let t = thai.get(&n).cloned().unwrap_or_else(|| n.clone());
            (n, t)
        })
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="2"/></svg>"#;

    /// The `.phj` names the folder; an icon is imported (16 px ones into 16/), named in names.txt,
    /// drawn from there, and found for a 16 px name; what is outside the subset is refused by line.
    #[test]
    fn icons_are_imported_and_drawn() {
        let root = std::env::temp_dir().join(format!("phai-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("try.phj"), "name = \"Try\"\nicons = \"assets/icons\"\n").unwrap();
        let form = root.join("src/main.phf");
        let folder = folder(&form).expect("the project's icon folder");
        assert_eq!(folder, root.join("assets/icons"));
        let incoming = root.join("ring.svg");
        std::fs::write(&incoming, RING).unwrap();
        assert_eq!(import(&folder, &incoming), Imported::Taken("ring".into()));
        let small = root.join("dot.svg");
        std::fs::write(&small, RING.replace("0 0 24 24", "0 0 16 16").replace("r=\"8\"", "r=\"5\"").replace("cx=\"12\" cy=\"12\"", "cx=\"8\" cy=\"8\"")).unwrap();
        assert_eq!(import(&folder, &small), Imported::Taken("16/dot".into()));
        assert!(std::fs::read_to_string(folder.join("names.txt")).unwrap().contains("ring = ring\n"));
        assert_eq!(list(&folder), vec![("ring".to_string(), "ring".to_string())]);
        let cov = coverage(&folder, "ring-16", 16).expect("drawn at 16 from ring.svg");
        assert_eq!(cov.len(), 256);
        assert!(cov.iter().filter(|a| **a > 128).count() > 20, "the ring's stroke is drawn");
        assert_eq!(file(&folder, "dot-16", 16), Some(folder.join("16/dot.svg")), "the 16 px file for a 16 px name");
        let bad = root.join("bad.svg");
        std::fs::write(&bad, RING.replace("<circle", "<text>no</text><circle")).unwrap();
        match import(&folder, &bad) {
            Imported::Refused(why) => assert!(why.starts_with("bad.svg: "), "{why}"),
            other => panic!("{other:?}"),
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A project's cursors (phai-os's request 8): the `.phj` names their folder, each is listed by
    /// its CSS name and drawn in its own colours with its hotspot; a file without one is not a cursor.
    #[test]
    fn a_project_s_cursors() {
        let root = std::env::temp_dir().join(format!("phai-cursors-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("assets/cursors")).unwrap();
        std::fs::write(root.join("try.phj"), "name = \"Try\"
cursors = \"assets/cursors\"
").unwrap();
        let arrow = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\">
<!-- the arrow. hotspot 4 2 -->
<path d=\"M4 2V18.6L8.2 15.1L11 21.3L13.9 20L11.3 14H16.3Z\" fill=\"#F0FFF7\" stroke=\"#041E12\" stroke-width=\"1.2\"/>
</svg>
";
        std::fs::write(root.join("assets/cursors/default.svg"), arrow).unwrap();
        std::fs::write(root.join("assets/cursors/pointer.svg"), arrow.replace(" hotspot 4 2", "")).unwrap();
        let folder = cursor_folder(&root.join("src/main.phf")).unwrap();
        assert_eq!(folder, root.join("assets/cursors"));
        assert_eq!(cursor_names(&folder), vec!["default".to_string(), "pointer".to_string()]);
        let (rgba, hot) = cursor(&folder, "default", 32).expect("drawn");
        assert_eq!((rgba.len(), hot), (32 * 32 * 4, (5, 3)));
        assert!(rgba.chunks(4).any(|p| p[3] == 255 && p[0] > 200), "its light fill in its own colour");
        assert!(cursor(&folder, "pointer", 32).is_none(), "no hotspot: not a cursor");
        let _ = std::fs::remove_dir_all(&root);
    }
}
