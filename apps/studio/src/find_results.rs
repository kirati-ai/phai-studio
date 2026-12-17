//! Find in Files (Ctrl+Shift+F): words looked for in the project's files, each place they are a row of Find Results
//! in the bottom panel; a row double-clicked opens its file there. [`find`] is the same on every system (lifted from
//! ide.rs `find_in_tree`, which now calls it); the list is find_results.phf on Linux.
//!
//! What it must bear: a project of many thousands of files (`target`, `node_modules` and dot folders are passed by,
//! links to folders are not followed, so a link to a folder above is no loop; files larger than [`FILE_MOST`] and
//! files that are not text are passed by), words found a hundred thousand times (the first [`HITS_MOST`] kept, the rest
//! counted and said), a file of 100,000 lines (its lines' starts found once), Thai words, paths with spaces or Thai,
//! a file removed while it is read (passed by), a search begun while another runs (the older one's answer dropped).

#![cfg_attr(windows, allow(dead_code))]

use std::path::{Path, PathBuf};

use phai_editor::lsp::Location;
use phai_ui::text::{t, tf};

use crate::find_results_ui::{FindResultsEvents, FindResultsUi};

/// The places kept at most; past them, those found are counted and said.
pub const HITS_MOST: usize = 5_000;
/// A file larger than this is passed by (a log, a database): it is no source to look in.
pub const FILE_MOST: u64 = 16 * 1024 * 1024;
/// The kinds of file looked in.
pub const KINDS: [&str; 10] = ["rs", "toml", "css", "phf", "phaiform", "md", "txt", "json", "sql", "html"];

/// What a search found.
#[derive(Debug, Default, Clone)]
pub struct Found {
    /// The places kept, in the order of the files' paths and their lines.
    pub hits: Vec<Location>,
    /// Places found past [`HITS_MOST`], not kept.
    pub left_out: usize,
    /// The files with a place kept.
    pub files: usize,
    /// The files looked in.
    pub looked: usize,
}

/// A folder Find in Files passes by: builds, packages, and those whose name starts with a dot (`.git`).
pub fn passed_by(name: &str) -> bool {
    name.starts_with('.') || name == "target" || name == "node_modules"
}

/// `what` looked for in every file of [`KINDS`] under `root` (`case`: as written; otherwise any case), the first
/// `most` places kept and the rest counted.
pub fn find(root: &Path, what: &str, case: bool, most: usize) -> Found {
    find_upto(root, what, case, most, true)
}

/// As [`find`]; `count_rest` false: the search ends at the `most`th place, those after it not counted (Windows'
/// IDE looking for a definition or the tasks, which want the first alone).
pub fn find_upto(root: &Path, what: &str, case: bool, most: usize, count_rest: bool) -> Found {
    let mut out = Found::default();
    if what.is_empty() {
        return out;
    }
    let mut dirs = vec![root.to_path_buf()];
    let mut files: Vec<PathBuf> = Vec::new();
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            // the entry's own kind: a link to a folder is not walked into (a link above would never end)
            let Ok(kind) = e.file_type() else { continue };
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if kind.is_dir() {
                if !passed_by(&name) {
                    dirs.push(p);
                }
            } else if kind.is_file() && p.extension().is_some_and(|x| KINDS.contains(&x.to_string_lossy().to_ascii_lowercase().as_str())) {
                files.push(p);
            }
        }
    }
    // in the order of their paths, as the list shows them
    files.sort();
    let mut last_file: Option<PathBuf> = None;
    for p in files {
        if std::fs::metadata(&p).map(|m| m.len() > FILE_MOST).unwrap_or(true) {
            continue;
        }
        // gone since it was listed, or not text: passed by
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        out.looked += 1;
        let text = text.replace("\r\n", "\n");
        let places = phai_editor::model::find_all(&text, what, case);
        if places.is_empty() {
            continue;
        }
        if out.hits.len() >= most {
            if !count_rest {
                break;
            }
            out.left_out += places.len();
            continue;
        }
        let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
        for (a, b) in places {
            if out.hits.len() >= most {
                if !count_rest {
                    break;
                }
                out.left_out += 1;
                continue;
            }
            let line = starts.partition_point(|s| *s <= a) - 1;
            let col = |x: usize| text[starts[line]..x.min(text.len())].encode_utf16().count() as u32;
            out.hits.push(Location { path: p.clone(), start: (line as u32, col(a)), end: (line as u32, col(b)) });
            if last_file.as_deref() != Some(p.as_path()) {
                out.files += 1;
                last_file = Some(p.clone());
            }
        }
    }
    out
}

/// What the list says of a search: how many places in how many files, and how many were left out.
pub fn summary(what: &str, f: &Found) -> String {
    let mut s = tf("{0} matches in {1} files", &[&f.hits.len(), &f.files]);
    if f.left_out > 0 {
        s.push_str(" - ");
        s.push_str(&tf("{0} more not listed", &[&f.left_out]));
    }
    if f.hits.is_empty() {
        s = tf("\"{0}\" was not found", &[&what]);
    }
    s
}

/// A row's cells: its file's name, its line (from 1), the line's words (trimmed, at most 300 letters).
pub fn cells(root: &Path, r: &Location, line: &str) -> [String; 3] {
    let file = r.path.strip_prefix(root).unwrap_or(&r.path).display().to_string();
    let mut code: String = line.trim().chars().take(300).collect();
    if line.trim().chars().count() > 300 {
        code.push('…');
    }
    [file, (r.start.0 + 1).to_string(), code]
}

/// The list's own code: the words asked for, the search on a thread of its own, its rows opened.
pub struct FindResults {
    /// The folder looked in (the project's), as last asked of `root_of`.
    pub root: Option<PathBuf>,
    /// The project's folder now (the window holding the list: a project opened since is the one looked in).
    pub root_of: Option<fn() -> Option<PathBuf>>,
    /// The places found, as the rows show them.
    pub found: Found,
    /// Opens a file at a line and column, both from 1 (the window holding the list).
    pub open: Option<fn(&Path, u32, u32)>,
    /// Each search's number: an answer of an older one is dropped.
    round: u64,
}

impl FindResults {
    pub fn new(root: Option<PathBuf>) -> FindResults {
        FindResults { root, root_of: None, found: Found::default(), open: None, round: 0 }
    }

    /// The search begun on a thread of its own: its answer comes back to the window by `begin_invoke`, so the
    /// window is drawn meanwhile.
    pub fn begin(&mut self, ui: &FindResultsUi) {
        let what = ui.what.text();
        if what.is_empty() {
            ui.said.set_text(t("Type the words to find"));
            return;
        }
        if let Some(now) = self.root_of.and_then(|f| f()) {
            self.root = Some(now);
        }
        let Some(root) = self.root.clone() else {
            ui.said.set_text(t("Open a project first - or make one with New project."));
            return;
        };
        self.round += 1;
        let round = self.round;
        let case = ui.match_case.checked();
        ui.said.set_text(&tf("Finding \"{0}\"...", &[&what]));
        let inv = ui.invoker();
        std::thread::spawn(move || {
            let found = find(&root, &what, case, HITS_MOST);
            FindResultsUi::begin_invoke::<FindResults>(inv, move |f, ui| f.show(ui, round, &what, found));
        });
    }

    /// A search's answer shown, unless a newer one was begun since.
    fn show(&mut self, ui: &FindResultsUi, round: u64, what: &str, found: Found) {
        if round != self.round {
            return;
        }
        let root = self.root.clone().unwrap_or_default();
        ui.rows.begin_update();
        ui.rows.items_clear();
        // each file read once for its lines' words
        let mut lines: (Option<PathBuf>, Vec<String>) = (None, Vec::new());
        for r in &found.hits {
            if lines.0.as_deref() != Some(r.path.as_path()) {
                let text = std::fs::read_to_string(&r.path).unwrap_or_default();
                lines = (Some(r.path.clone()), text.lines().map(str::to_string).collect());
            }
            let line = lines.1.get(r.start.0 as usize).map(String::as_str).unwrap_or_default();
            let c = cells(&root, r, line);
            ui.rows.items_add(&[&c[0], &c[1], &c[2]]);
        }
        ui.rows.end_update();
        ui.said.set_text(&summary(what, &found));
        self.found = found;
    }

    /// Row `row` opened at its place; a file gone since says so.
    fn open_row(&mut self, ui: &FindResultsUi, row: usize) {
        let Some(r) = self.found.hits.get(row).cloned() else { return };
        if !r.path.is_file() {
            ui.said.set_text(&tf("{0} is not there any more", &[&r.path.display()]));
            return;
        }
        if let Some(open) = self.open {
            open(&r.path, r.start.0 + 1, r.start.1 + 1);
        }
    }
}

impl FindResultsEvents for FindResults {
    fn find_clicked(&mut self, ui: &FindResultsUi) {
        self.begin(ui);
    }

    fn what_key(&mut self, ui: &FindResultsUi, e: &phai_ui::events::KeyEventArgs) {
        if e.key == 0x0D {
            e.set_handled();
            self.begin(ui);
        }
    }

    fn row_opened(&mut self, ui: &FindResultsUi) {
        if let Some(row) = ui.rows.selected_index() {
            self.open_row(ui, row);
        }
    }

    fn rows_key(&mut self, ui: &FindResultsUi, e: &phai_ui::events::KeyEventArgs) {
        if e.key == 0x0D {
            e.set_handled();
            self.row_opened(ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phai-studio-find-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn thai_words_in_thai_paths_builds_and_dot_folders_passed_by() {
        let d = dir("thai");
        let src = d.join("งาน ไผ่").join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("หน้า หลัก.rs"), "fn main() {\r\n    // บันทึก ข้อมูล\r\n    let x = \"บันทึก\";\r\n}\r\n").unwrap();
        std::fs::write(src.join("b.rs"), "// บันทึก\n").unwrap();
        for skip in ["target", ".git", "node_modules"] {
            std::fs::create_dir_all(d.join(skip)).unwrap();
            std::fs::write(d.join(skip).join("x.rs"), "บันทึก").unwrap();
        }
        std::fs::write(d.join("picture.png"), "บันทึก").unwrap();
        std::fs::write(d.join("not text.txt"), [0xff, 0xfe, 0x00, 0xb0]).unwrap();
        let f = find(&d, "บันทึก", false, HITS_MOST);
        assert_eq!(f.hits.len(), 3, "{:?}", f.hits);
        assert_eq!(f.files, 2);
        assert_eq!(f.left_out, 0);
        // in the paths' order; the line and the column (UTF-16, from 0) of each
        assert!(f.hits[0].path.ends_with("b.rs"));
        let main: Vec<_> = f.hits.iter().filter(|h| h.path.ends_with("หน้า หลัก.rs")).map(|h| h.start).collect();
        assert_eq!(main, [(1, 7), (2, 13)]);
        let c = cells(&d, &f.hits[1], "    // บันทึก ข้อมูล");
        assert_eq!(c[1], "2");
        assert_eq!(c[2], "// บันทึก ข้อมูล");
        assert!(c[0].contains("งาน ไผ่"), "the path from the project's folder: {}", c[0]);
        // case: as written, or any
        std::fs::write(src.join("c.rs"), "Save save SAVE\n").unwrap();
        assert_eq!(find(&d, "save", false, HITS_MOST).hits.len(), 3);
        assert_eq!(find(&d, "save", true, HITS_MOST).hits.len(), 1);
        assert!(find(&d, "", false, HITS_MOST).hits.is_empty(), "nothing asked: nothing");
        assert_eq!(summary("ไม่มี", &find(&d, "ไม่มี", false, HITS_MOST)), tf("\"{0}\" was not found", &[&"ไม่มี"]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn many_places_are_capped_and_the_rest_counted() {
        let d = dir("many");
        // 200 files of 1,000 lines, each line a place: 200,000 places
        let body: String = (0..1000).map(|i| format!("let ค่า{i} = {i};\n")).collect();
        for k in 0..200 {
            std::fs::write(d.join(format!("f{k:03}.rs")), &body).unwrap();
        }
        let started = std::time::Instant::now();
        let f = find(&d, "ค่า", false, HITS_MOST);
        let took = started.elapsed();
        assert_eq!(f.hits.len(), HITS_MOST);
        assert_eq!(f.left_out, 200_000 - HITS_MOST);
        assert_eq!(f.files, 5);
        assert_eq!(f.looked, 200);
        assert!(took.as_secs_f64() < 10.0, "{took:?}");
        let said = summary("ค่า", &f);
        assert!(said.contains(&(200_000 - HITS_MOST).to_string()), "{said}");
        // the first alone: the search ends there, nothing counted after it
        let first = find_upto(&d, "ค่า", false, 3, false);
        assert_eq!((first.hits.len(), first.left_out, first.looked), (3, 0, 2));
        // a line of 50,000 letters: its words cut in the row
        let long = "ก".repeat(50_000);
        assert_eq!(cells(&d, &f.hits[0], &long)[2].chars().count(), 301);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_above_is_no_loop() {
        let d = dir("link");
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("src").join("a.rs"), "บันทึก\n").unwrap();
        std::os::unix::fs::symlink(&d, d.join("src").join("up")).unwrap();
        assert_eq!(find(&d, "บันทึก", false, HITS_MOST).hits.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
