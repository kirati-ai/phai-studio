//! What Linux's main window decides, the same on every system (docs/studio-on-linux.md, step 5): the project a
//! folder, `.phj`, Cargo.toml or file opens; the files Explorer lists; the documents open in tabs - a form (its
//! design surface) or a code file (the editor's words) - each one's name on its tab, whether it has changes not
//! saved, whether its file changed on disk meanwhile. frame.rs shows them; this holds no window.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::design_surface::Surface;

/// Explorer lists at most this many files and folders: a project's `target` and `.git` are not walked at all, and a
/// folder of a hundred thousand files names only so many, then says how many more there are.
pub const FILES_MOST: usize = 20_000;

/// Folders Explorer does not walk: what a build makes and Git keeps.
const SKIPPED: [&str; 4] = ["target", ".git", "node_modules", ".vs"];

/// A line of Explorer: a folder or a file, how deep it is under the project's folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub depth: usize,
    pub folder: bool,
}

/// The project's files and folders in Explorer's order: each folder's folders first, then its files, by name; a
/// folder's own under it. At most `most` (the rest counted, as the second value). Walked without recursion.
pub fn files(root: &Path, most: usize) -> (Vec<Entry>, usize) {
    let mut out = Vec::new();
    let mut left_out = 0usize;
    // a stack of folders still to read, deepest last; their entries put in order as each is read
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    // where each folder's entries go: read a folder, put its sorted entries right after the folder's own line
    let mut insert_at: Vec<usize> = vec![0];
    while let Some((dir, depth)) = stack.pop() {
        let at = insert_at.pop().unwrap_or(out.len());
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut folders = Vec::new();
        let mut plain = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            if is_dir && (SKIPPED.contains(&name.as_str()) || name.starts_with('.')) {
                continue;
            }
            if is_dir {
                folders.push(e.path());
            } else {
                plain.push(e.path());
            }
        }
        let key = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        folders.sort_by_key(key);
        plain.sort_by_key(key);
        let room = most.saturating_sub(out.len());
        let all: Vec<Entry> = folders.iter().map(|p| Entry { path: p.clone(), depth, folder: true }).chain(plain.iter().map(|p| Entry { path: p.clone(), depth, folder: false })).collect();
        left_out += all.len().saturating_sub(room);
        let kept: Vec<Entry> = all.into_iter().take(room).collect();
        // the folders kept are read next, each one's entries after its own line (the last pushed is read first)
        let at = at.min(out.len());
        let folder_places: Vec<(usize, PathBuf)> = kept.iter().enumerate().filter(|(_, e)| e.folder).map(|(k, e)| (at + k, e.path.clone())).collect();
        out.splice(at..at, kept);
        // reading a folder puts its entries after it: the folders after it in this one move down by as many. Read
        // the last first, so the places of those before it stay right.
        for (place, path) in folder_places {
            stack.push((path, depth + 1));
            insert_at.push(place + 1);
        }
    }
    (out, left_out)
}

/// The project a path given to Studio opens: a folder (a project's or any), a `.phj`'s folder, a Cargo.toml's, or the
/// project a file is in (or the file's folder when it is in none). Thai names and spaces as they are.
pub fn project_root(given: &Path) -> PathBuf {
    let p = std::path::absolute(given).unwrap_or_else(|_| given.to_path_buf());
    if p.is_dir() {
        return p;
    }
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name == "cargo.toml" || name.ends_with(".phj") {
        return p.parent().map(Path::to_path_buf).unwrap_or(p);
    }
    crate::cargo::project_of(&p).unwrap_or_else(|| p.parent().map(Path::to_path_buf).unwrap_or_default())
}

/// What opens first in a project: what its `.phj` names, else its first form under `src`, else `src/main.rs`.
pub fn first_file(root: &Path) -> Option<PathBuf> {
    if let Some(f) = crate::projfile::project_in(root).and_then(|p| p.open_file(root)) {
        return Some(f);
    }
    // as Windows' IDE opens a project (ide.rs open_project): the main window's form, else the first form (src, then
    // the folder), else main.rs, else Cargo.toml
    let mut forms: Vec<PathBuf> = [root.join("src"), root.to_path_buf()].iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path())).filter(|p| is_form(p)).collect();
    forms.sort();
    let main = forms.iter().position(|p| p.file_name().and_then(|n| n.to_str()).and_then(phai_form::form_stem) == Some("main_window"));
    if let Some(f) = main.map(|i| forms.swap_remove(i)).or_else(|| forms.into_iter().next()) {
        return Some(f);
    }
    [root.join("src").join("main.rs"), root.join("Cargo.toml")].into_iter().find(|p| p.is_file())
}

/// Whether `path` is a form (`.phf`): it opens in the designer; any other file in the editor.
pub fn is_form(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("phf"))
}

/// The editor's language for a file, by its name.
pub fn language_of(path: &Path) -> &'static str {
    match path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("rs") => "rust",
        Some("toml" | "phj" | "phw" | "phs") => "toml",
        Some("css") => "css",
        Some("sql") => "sql",
        Some("js" | "mjs") => "javascript",
        Some("json") => "json",
        Some("html" | "htm") => "html",
        Some("md") => "markdown",
        _ => "text",
    }
}

/// When a file was last written; None when it is not there.
pub fn stamp(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// An open document.
pub struct Doc {
    pub path: Option<PathBuf>,
    pub form: bool,
    /// A form's surface while another document is shown (the one shown is in the window's surface).
    pub surface: Option<Surface>,
    /// A code file's words while another document is shown; and as they were last read or saved.
    pub text: String,
    pub saved: String,
    /// Changes not saved (a code file's: its words differ from `saved`; a form's: its design says).
    pub dirty: bool,
    /// When its file was written, as last read or saved: another time on disk means it changed outside.
    pub stamp: Option<SystemTime>,
    /// Its lines ended in `\r\n` on disk (a file from Windows): saved so again, the editor's `\n` between.
    pub crlf: bool,
    /// A code file's editor once shown (Linux's main window): kept while another document is shown, so its undo,
    /// caret and scroll are there when it is shown again. None: made from `text` when it is shown.
    pub editor: Option<phai_surface::own::Owned>,
}

impl Doc {
    /// A code file read from disk (an empty one when it is not there yet).
    pub fn code(path: &Path) -> Result<Doc, String> {
        let raw = match std::fs::read(path) {
            Ok(b) => String::from_utf8_lossy(&b).to_string(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let crlf = raw.contains("\r\n");
        let text = raw.replace("\r\n", "\n");
        Ok(Doc { path: Some(path.to_path_buf()), form: false, surface: None, saved: text.clone(), text, dirty: false, stamp: stamp(path), crlf, editor: None })
    }

    /// A form read from disk.
    pub fn form(path: &Path) -> Result<Doc, String> {
        let s = Surface::open(path.to_path_buf())?;
        Ok(Doc { path: Some(path.to_path_buf()), form: true, surface: Some(s), text: String::new(), saved: String::new(), dirty: false, stamp: stamp(path), crlf: false, editor: None })
    }

    /// A new form not saved yet.
    pub fn new_form(name: &str) -> Doc {
        Doc { path: None, form: true, surface: Some(Surface::new(phai_form::FormFile::new(name), None)), text: String::new(), saved: String::new(), dirty: true, stamp: None, crlf: false, editor: None }
    }

    /// A code file's words as they go to disk: its lines ending as they did when it was read.
    pub fn to_disk(&self) -> String {
        if self.crlf {
            self.text.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            self.text.clone()
        }
    }

    /// The file's name as its tab shows it.
    pub fn file_name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| {
            let name = self.surface.as_ref().map(|s| s.design.form.form.name.clone()).unwrap_or_else(|| "MainWindow".into());
            format!("{}.phf", phai_form::snake(&name))
        })
    }

    /// A code file read again from disk (it changed outside Studio) takes the editor it had: its words put in as one
    /// step to undo (Undo gives back what was there before), the caret where it was, or at the end of a file now
    /// shorter, never inside a letter. A form, or a file never shown, has none to take.
    pub fn keep_editor(&mut self, old: Option<phai_surface::own::Owned>) {
        let Some(e) = old.filter(|_| !self.form) else { return };
        {
            let mut g = e.lock();
            if g.text() != self.text {
                let (at, _) = g.selection();
                g.select(0, usize::MAX);
                g.replace_selection(&self.text);
                let mut at = at.min(self.text.len());
                while !self.text.is_char_boundary(at) {
                    at -= 1;
                }
                g.select(at, at);
            }
        }
        self.editor = Some(e);
    }

    /// Its file was written since it was read or saved here (by another program, a `git checkout`), or is gone.
    pub fn changed_on_disk(&self) -> bool {
        match &self.path {
            Some(p) => self.stamp.is_some() && stamp(p) != self.stamp,
            None => false,
        }
    }
}

/// The documents open, in the order of their tabs, and the one shown.
#[derive(Default)]
pub struct Docs {
    pub list: Vec<Doc>,
    pub shown: Option<usize>,
}

/// Two paths name the same file (as written, or once each is made whole).
pub fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

impl Docs {
    /// The document of file `path`, if it is open.
    pub fn find(&self, path: &Path) -> Option<usize> {
        self.list.iter().position(|d| d.path.as_deref().is_some_and(|p| same_file(p, path)))
    }

    /// Each tab's words: the file's name, `*` when it has changes not saved; two of the same name told apart by their
    /// folder (`main.rs - src`, `main.rs - tests`).
    pub fn tab_names(&self) -> Vec<String> {
        self.list
            .iter()
            .map(|d| {
                let name = d.file_name();
                let twin = self.list.iter().filter(|o| o.file_name() == name).count() > 1;
                let folder = d.path.as_ref().and_then(|p| p.parent()).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string());
                let name = match (twin, folder) {
                    (true, Some(f)) => format!("{name} - {f}"),
                    _ => name,
                };
                if d.dirty {
                    format!("{name} *")
                } else {
                    name
                }
            })
            .collect()
    }

    /// The documents with changes not saved.
    pub fn unsaved(&self) -> Vec<usize> {
        self.list.iter().enumerate().filter(|(_, d)| d.dirty).map(|(i, _)| i).collect()
    }

    /// Document `i` taken out: the one shown stays shown (its place moves), or the one after it is shown, or the last.
    pub fn remove(&mut self, i: usize) -> Option<Doc> {
        if i >= self.list.len() {
            return None;
        }
        let d = self.list.remove(i);
        self.shown = match self.shown {
            _ if self.list.is_empty() => None,
            Some(s) if s > i => Some(s - 1),
            Some(s) => Some(s.min(self.list.len() - 1)),
            None => None,
        };
        Some(d)
    }

    /// The documents whose files changed on disk since they were read or saved here.
    pub fn changed_on_disk(&self) -> Vec<usize> {
        self.list.iter().enumerate().filter(|(_, d)| d.changed_on_disk()).map(|(i, _)| i).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phai-studio-ws-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A text box of its own as the editor is, as far as a document reads it: its words, its choice, its undo.
    #[derive(Default)]
    struct Words {
        text: String,
        at: (usize, usize),
        undo: Vec<String>,
    }
    impl phai_surface::own::Own for Words {
        fn draw(&mut self, _: &mut dyn phai_surface::Painter, _: phai_surface::Rect, _: &phai_surface::own::OwnLook) {}
        fn key(&mut self, _: &mut dyn phai_surface::Painter, _: phai_surface::Rect, _: phai_surface::own::OwnKey) -> phai_surface::own::OwnDid {
            Default::default()
        }
        fn type_text(&mut self, _: &mut dyn phai_surface::Painter, _: phai_surface::Rect, _: &str) -> phai_surface::own::OwnDid {
            Default::default()
        }
        fn press(&mut self, _: &mut dyn phai_surface::Painter, _: phai_surface::Rect, _: i32, _: i32, _: u32, _: bool) -> phai_surface::own::OwnDid {
            Default::default()
        }
        fn drag(&mut self, _: &mut dyn phai_surface::Painter, _: phai_surface::Rect, _: i32, _: i32) -> phai_surface::own::OwnDid {
            Default::default()
        }
        fn wheel(&mut self, _: phai_surface::Rect, _: i32, _: bool) -> phai_surface::own::OwnDid {
            Default::default()
        }
        fn paste(&mut self, _: &str) -> phai_surface::own::OwnDid {
            Default::default()
        }
        fn text(&self) -> String {
            self.text.clone()
        }
        fn set_text(&mut self, s: &str) {
            self.text = s.into();
        }
        fn selection(&self) -> (usize, usize) {
            self.at
        }
        fn select(&mut self, a: usize, b: usize) {
            self.at = (a.min(self.text.len()), b.min(self.text.len()));
        }
        fn replace_selection(&mut self, s: &str) {
            self.undo.push(self.text.clone());
            self.text.replace_range(self.at.0..self.at.1, s);
            self.at = (self.at.0 + s.len(), self.at.0 + s.len());
        }
        fn as_any(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    #[test]
    fn a_file_read_again_keeps_its_editor_and_undo() {
        let d = dir("again");
        let f = d.join("ไฟล์ ไทย.rs");
        std::fs::write(&f, "fn main() {}\n// ยาวกว่า\n").unwrap();
        let mut doc = Doc::code(&f).unwrap();
        let kept = phai_surface::own::Owned::new(Box::new(Words { text: doc.text.clone(), at: (23, 23), ..Words::default() }));
        doc.editor = Some(kept.clone());
        // changed outside: shorter now, the old caret past its end and once inside a Thai letter
        std::fs::write(&f, "fn ก() {}\n").unwrap();
        let mut again = Doc::code(&f).unwrap();
        again.keep_editor(doc.editor.take());
        let e = again.editor.as_ref().expect("the editor it had");
        assert!(std::sync::Arc::ptr_eq(&e.0, &kept.0));
        let mut g = e.lock();
        assert_eq!(g.text(), "fn ก() {}\n");
        let (a, b) = g.selection();
        assert_eq!((a, b), (again.text.len(), again.text.len()), "at the end of what is shorter");
        assert_eq!(g.as_any().downcast_mut::<Words>().unwrap().undo, ["fn main() {}\n// ยาวกว่า\n"], "one step to undo");
        drop(g);
        // the caret inside a Thai letter is moved back to its start
        let mut third = Doc::code(&f).unwrap();
        third.text = "ก ข\n".into();
        e.lock().select(2, 2);
        third.keep_editor(again.editor.take());
        assert_eq!(third.editor.as_ref().unwrap().lock().selection(), (0, 0));
        // the same words: nothing to undo added
        let mut same = Doc::code(&f).unwrap();
        same.text = "ก ข\n".into();
        same.keep_editor(third.editor.take());
        assert_eq!(same.editor.as_ref().unwrap().lock().as_any().downcast_mut::<Words>().unwrap().undo.len(), 2);
        // a form takes none
        let mut form = Doc::new_form("A");
        form.keep_editor(Some(kept));
        assert!(form.editor.is_none());
    }

    #[test]
    fn explorer_lists_folders_first_skips_builds_and_stops_at_its_most() {
        let d = dir("files");
        for f in ["Cargo.toml", "src/main.rs", "src/ฟอร์มหลัก.phf", "src/os/a_ui.rs", "target/debug/x", ".git/HEAD", "zz/b.txt", "a b/c.rs"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "x").unwrap();
        }
        let (all, left) = files(&d, FILES_MOST);
        let names: Vec<String> = all.iter().map(|e| format!("{}{}", "  ".repeat(e.depth), e.path.file_name().unwrap().to_string_lossy())).collect();
        assert_eq!(left, 0);
        assert_eq!(names, ["a b", "  c.rs", "src", "  os", "    a_ui.rs", "  main.rs", "  ฟอร์มหลัก.phf", "zz", "  b.txt", "Cargo.toml"], "{names:#?}");
        let (some, left) = files(&d, 4);
        assert_eq!(some.len(), 4);
        assert!(left > 0);
        // 200 forms: listed, in order, at once
        let many = dir("many");
        for k in 0..200 {
            std::fs::write(many.join(format!("form{k:03}.phf")), "x").unwrap();
        }
        let started = std::time::Instant::now();
        let (all, _) = files(&many, FILES_MOST);
        assert_eq!(all.len(), 200);
        assert!(all.windows(2).all(|w| w[0].path < w[1].path));
        assert!(started.elapsed().as_millis() < 2_000);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&many);
    }

    #[test]
    fn a_project_is_found_from_what_is_given() {
        let d = dir("root");
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(d.join("x.phj"), "name = \"x\"\n").unwrap();
        std::fs::write(d.join("src/main_window.phf"), "format = 1\n").unwrap();
        std::fs::write(d.join("src/main.rs"), "fn main() {}\n").unwrap();
        let root = project_root(&d);
        for given in [d.clone(), d.join("x.phj"), d.join("Cargo.toml"), d.join("src/main.rs")] {
            assert!(same_file(&project_root(&given), &root), "{given:?}");
        }
        let first = || first_file(&root).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()));
        // the main window's form before another that sorts first
        std::fs::write(d.join("src/about_us.phf"), "format = 1\n").unwrap();
        assert_eq!(first().as_deref(), Some("main_window.phf"));
        std::fs::remove_file(d.join("src/main_window.phf")).unwrap();
        assert_eq!(first().as_deref(), Some("about_us.phf"));
        std::fs::remove_file(d.join("src/about_us.phf")).unwrap();
        assert_eq!(first().as_deref(), Some("main.rs"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tabs_tell_twins_apart_and_mark_changes() {
        let d = dir("tabs");
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::create_dir_all(d.join("tests")).unwrap();
        std::fs::write(d.join("src/main.rs"), "a").unwrap();
        std::fs::write(d.join("tests/main.rs"), "b").unwrap();
        let mut docs = Docs::default();
        docs.list.push(Doc::code(&d.join("src/main.rs")).unwrap());
        docs.list.push(Doc::code(&d.join("tests/main.rs")).unwrap());
        docs.list.push(Doc::new_form("MainWindow"));
        docs.list[1].dirty = true;
        assert_eq!(docs.tab_names(), ["main.rs - src", "main.rs - tests *", "main_window.phf *"]);
        assert_eq!(docs.unsaved(), [1, 2]);
        assert_eq!(docs.find(&d.join("tests").join("main.rs")), Some(1));
        // closing: the one shown keeps being shown
        docs.shown = Some(2);
        docs.remove(0);
        assert_eq!(docs.shown, Some(1));
        docs.remove(1);
        assert_eq!(docs.shown, Some(0));
        docs.remove(0);
        assert_eq!(docs.shown, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_written_outside_is_seen() {
        let d = dir("disk");
        let p = d.join("lib.rs");
        std::fs::write(&p, "one\r\ntwo\n").unwrap();
        let mut docs = Docs::default();
        docs.list.push(Doc::code(&p).unwrap());
        assert_eq!(docs.list[0].text, "one\ntwo\n", "Windows' line ends read as one");
        docs.list[0].text.push_str("three\n");
        assert_eq!(docs.list[0].to_disk(), "one\r\ntwo\r\nthree\r\n", "and written as they were");
        docs.list[0].text = docs.list[0].saved.clone();
        assert!(docs.changed_on_disk().is_empty());
        // a second later, as another program writes it
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::write(&p, "three\n").unwrap();
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(later).unwrap();
        assert_eq!(docs.changed_on_disk(), [0]);
        std::fs::remove_file(&p).unwrap();
        assert_eq!(docs.changed_on_disk(), [0], "gone is changed too");
        let _ = std::fs::remove_dir_all(&d);
    }
}
