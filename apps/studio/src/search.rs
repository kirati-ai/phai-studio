//! Search (Ctrl+Q), as Visual Studio's feature search: one box, and under it every menu command,
//! Options page and file of the project whose name matches - best first, with where it is and
//! its shortcut. Enter or a double-click does it: the command run, the page opened, the file
//! opened. A greyed command (not usable now) is not offered.
//!
//! The window is search.phf (search_ui.rs on Windows, os/search_ui.rs on Linux, both written by Studio), the
//! same on both systems. The IDE gives it what can be found ([`Search::new`]) and does what it answers
//! ([`Search::chosen`]); on Linux `phai-studio --search [WORDS]` opens it alone over the Options pages and the
//! files of the folder it runs in.
//!
//! What if: nothing matches (an empty list, Enter does nothing); thousands of files (the list shows the best
//! [`SHOWN_MOST`]; a folder of more than [`FILES_MOST`] files is read that far, Cargo's `target`, `node_modules`
//! and hidden folders never); a name in Thai or with spaces (matched as written); Up and Down in the box move the
//! choice in the list, never past its ends; `PHAI_SEARCH_TEST=words`: those words searched without the window, the
//! best five printed, the best one taken; `PHAI_ASK_SHOT=FILE.png`: photographed as it opens (Windows), then closed.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use std::path::{Path, PathBuf};

use crate::search_ui::{SearchEvents, SearchUi};
use phai_ui::prelude::*;
use phai_ui::text::t;

/// The most lines the list shows: the best of what matches.
pub const SHOWN_MOST: usize = 200;
/// The most files of a folder searched: a folder that is not a project (a home folder) is not read to its end.
pub const FILES_MOST: usize = 20_000;

/// What a line of the list does.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Command(i32),
    Options(usize),
    File(PathBuf),
}

/// A line: its name, where it is (Build > ..., Options > ..., the file's folder), its shortcut.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub place: String,
    pub keys: String,
    pub target: Target,
}

/// How well `name` matches `query`: none when it does not; higher is better - its start, a word's
/// start, then anywhere; every letter of the query in order counts as a weak match.
pub fn score(name: &str, query: &str) -> Option<i32> {
    let (n, q) = (name.to_lowercase(), query.trim().to_lowercase());
    if q.is_empty() {
        return Some(0);
    }
    if n.starts_with(&q) {
        return Some(300 - n.len() as i32);
    }
    if let Some(i) = n.find(&q) {
        let word_start = i == 0 || !n[..i].chars().last().is_some_and(char::is_alphanumeric);
        return Some(if word_start { 200 } else { 100 } - n.len() as i32);
    }
    let mut it = n.chars();
    q.chars().all(|c| it.any(|x| x == c)).then_some(10 - n.len() as i32)
}

/// A menu's words as they read: `&Build` is Build, `&&` an ampersand.
pub fn plain(s: &str) -> String {
    s.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&")
}

/// The best of `all` for `query`, best first, at most [`SHOWN_MOST`]; for nothing typed, the commands as the menus
/// have them.
pub fn matches(all: &[Found], query: &str) -> Vec<Found> {
    let mut scored: Vec<(i32, usize)> = all
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            // The name counts most; where it is counts too ("build web" finds Build > Build for Web).
            let by_name = score(&f.name, query);
            let by_all = || score(&format!("{} {}", f.place, f.name), query).map(|s| s / 3);
            by_name.or_else(by_all).map(|s| (s + if matches!(f.target, Target::Command(_)) { 5 } else { 0 }, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().take(SHOWN_MOST).map(|(_, i)| all[i].clone()).collect()
}

/// The project's files under `root` that Search and Go to All offer (forms, Rust, TOML, CSS, Markdown), at most
/// `most`: Cargo's `target`, `node_modules` and hidden folders left out, a folder's files in name order.
pub fn files_under(root: &Path, most: usize) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut entries: Vec<(PathBuf, bool)> = rd.flatten().map(|e| (e.path(), e.file_type().is_ok_and(|t| t.is_dir()))).collect();
        entries.sort();
        for (p, dir) in entries {
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            if dir {
                if !name.starts_with('.') && name != "target" && name != "node_modules" {
                    stack.push(p);
                }
            } else if phai_form::is_form(&p) || p.extension().is_some_and(|e| ["rs", "toml", "css", "md"].contains(&e.to_string_lossy().as_ref())) {
                files.push(p);
                if files.len() >= most {
                    return files;
                }
            }
        }
    }
    files
}

/// The lines for the Options pages and the files of `root`, as the IDE adds them after its commands.
pub fn pages_and_files(root: Option<(&Path, Vec<PathBuf>)>) -> Vec<Found> {
    let mut all: Vec<Found> = crate::options::pages().into_iter().enumerate().map(|(i, (group, page))| Found { name: page.to_string(), place: group.to_string(), keys: String::new(), target: Target::Options(i) }).collect();
    if let Some((root, files)) = root {
        for f in files {
            let place = f.parent().and_then(|p| p.strip_prefix(root).ok()).map(|p| p.display().to_string()).unwrap_or_default();
            all.push(Found { name: f.file_name().unwrap_or_default().to_string_lossy().to_string(), place, keys: String::new(), target: Target::File(f) });
        }
    }
    all
}

/// `PHAI_SEARCH_TEST=words`: those words searched without the window, the best five printed, the best one taken.
/// None: not a test.
pub fn test_pick(all: &[Found]) -> Option<Option<Target>> {
    let typed = std::env::var("PHAI_SEARCH_TEST").ok()?;
    let shown = matches(all, &typed);
    for f in shown.iter().take(5) {
        println!("search: {} | {} | {}", f.name, f.place, f.keys);
    }
    Some(shown.first().map(|f| f.target.clone()))
}

#[derive(Default)]
pub struct Search {
    /// Everything that can be found.
    all: Vec<Found>,
    /// What the list shows, by its rows.
    shown: Vec<Found>,
    /// Typed in the box as it opens.
    start: String,
    /// What Enter or a double-click chose; None: closed without a choice.
    pub chosen: Option<Target>,
    /// The program's own window, with no IDE behind it (Linux until the IDE's windows are forms): what is chosen is
    /// done here - an Options page opened over it, a file said.
    alone: bool,
}

impl Search {
    pub fn new(all: Vec<Found>, query: &str) -> Search {
        Search { all, start: query.to_string(), ..Search::default() }
    }

    /// The program's own window (`phai-studio --search` on Linux): it does what is chosen itself.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn alone(all: Vec<Found>, query: &str) -> Search {
        Search { alone: true, ..Search::new(all, query) }
    }

    /// The list made again for what is typed, the best first and chosen.
    fn fill(&mut self, ui: &SearchUi) {
        self.shown = matches(&self.all, &ui.query.text());
        ui.found.begin_update();
        ui.found.items_clear();
        for f in &self.shown {
            let place = match &f.target {
                Target::Options(_) => format!("{} > {}", t("Options"), f.place),
                _ => f.place.clone(),
            };
            ui.found.items_add(&[&f.name, &place, &f.keys]);
        }
        ui.found.end_update();
        if !self.shown.is_empty() {
            ui.found.select(0);
        }
    }

    /// The choice in the list moved `by` rows, kept within it.
    fn step(&mut self, ui: &SearchUi, by: i32) {
        if self.shown.is_empty() {
            return;
        }
        let now = ui.found.selected_index().map(|i| i as i32).unwrap_or(-1);
        ui.found.select((now + by).clamp(0, self.shown.len() as i32 - 1) as usize);
    }
}

impl SearchEvents for Search {
    fn loaded(&mut self, ui: &SearchUi) {
        ui.query.set_text(&self.start);
        self.fill(ui);
        // what is typed already, chosen: typing goes over it
        ui.query.focus();
        ui.query.select_all();
    }

    fn shown(&mut self, ui: &SearchUi) {
        // the best at the top, in view: the list grew to the window's size after it was filled
        if let Some(i) = ui.found.selected_index() {
            ui.found.ensure_visible(0);
            ui.found.ensure_visible(i);
        }
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed as it opens, then closed - checked by picture
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&to));
            ui.close();
        }
    }

    fn query_changed(&mut self, ui: &SearchUi) {
        self.fill(ui);
    }

    fn query_key_down(&mut self, ui: &SearchUi, e: &phai_ui::events::KeyEventArgs) {
        // Up and Down in the box move the choice in the list; the box keeps the rest
        match e.key {
            0x26 => self.step(ui, -1),
            0x28 => self.step(ui, 1),
            _ => return,
        }
        e.set_handled();
    }

    fn go_clicked(&mut self, ui: &SearchUi) {
        let at = ui.found.selected_index().or((!self.shown.is_empty()).then_some(0));
        let Some(f) = at.and_then(|i| self.shown.get(i)) else { return };
        if !self.alone {
            self.chosen = Some(f.target.clone());
            ui.close();
            return;
        }
        match &f.target {
            // as the start window opens it: OK keeps the settings
            Target::Options(page) => {
                let mut now = crate::options::Values::load(crate::host::setting);
                now.thai = phai_ui::text::is_thai();
                let (_, o) = crate::options_ui::OptionsUi::show_dialog_for(ui.hwnd, crate::options::Options::new(now, *page));
                for (name, value) in o.and_then(|o| o.chosen).map(|v| v.pairs(crate::host::setting("exceptions").as_deref())).unwrap_or_default() {
                    crate::host::remember_setting(name, &value);
                }
            }
            Target::File(p) => ui.alert(&phai_ui::text::tf("{0}\n\nOpening a file waits for the IDE's editor on this system.", &[&p.display()])),
            Target::Command(_) => {}
        }
    }

    fn cancel_clicked(&mut self, ui: &SearchUi) {
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, place: &str, target: Target) -> Found {
        Found { name: name.into(), place: place.into(), keys: String::new(), target }
    }

    #[test]
    fn a_menu_s_words_as_they_read() {
        assert_eq!(plain("&Build"), "Build");
        assert_eq!(plain("Save && Close"), "Save & Close");
    }

    #[test]
    fn found_by_name_then_by_where_it_is() {
        let all = vec![
            f("Build for Web (PWA)", "Build", Target::Command(1)),
            f("Run on Phone", "Build", Target::Command(2)),
            f("Font", "Text Editor", Target::Options(8)),
            f("phone.rs", "apps/studio/src", Target::File("phone.rs".into())),
            f("ร้าน ค้า.rs", "src", Target::File("ร้าน ค้า.rs".into())),
        ];
        let m = matches(&all, "phone");
        assert_eq!(m[0].target, Target::File("phone.rs".into()), "the name starting so first");
        assert!(m.iter().any(|x| x.target == Target::Command(2)));
        assert_eq!(matches(&all, "font")[0].target, Target::Options(8));
        assert_eq!(matches(&all, "build web")[0].target, Target::Command(1), "by where it is and its name");
        assert_eq!(matches(&all, "ค้า")[0].target, Target::File("ร้าน ค้า.rs".into()), "Thai and a space, as written");
        assert!(matches(&all, "zzz").is_empty());
    }

    /// Thousands of lines: the best [`SHOWN_MOST`] shown, quickly, every keystroke.
    #[test]
    fn many_lines_show_the_best_few_quickly() {
        let all: Vec<Found> = (0..FILES_MOST).map(|k| f(&format!("file{k}.rs"), "src", Target::File(format!("file{k}.rs").into()))).collect();
        let started = std::time::Instant::now();
        let m = matches(&all, "file1");
        assert_eq!(m.len(), SHOWN_MOST);
        assert_eq!(m[0].name, "file1.rs", "the shortest that starts so first");
        assert!(matches(&all, "").len() == SHOWN_MOST);
        assert!(started.elapsed().as_millis() < 2_000, "{:?}", started.elapsed());
    }

    /// A folder read for its files stops at `most`, and never goes into `target` or a hidden folder.
    #[test]
    fn a_folder_s_files_are_read_so_far() {
        let root = std::env::temp_dir().join(format!("phai-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["src", "target/debug", ".git", "งาน ไผ่"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        for p in ["src/main.rs", "target/debug/x.rs", ".git/y.rs", "งาน ไผ่/ร้าน.rs", "Cargo.toml", "a.txt"] {
            std::fs::write(root.join(p), "").unwrap();
        }
        let files = files_under(&root, 100);
        let names: Vec<String> = files.iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(files.len(), 3, "{names:?}");
        assert!(names.contains(&"ร้าน.rs".to_string()) && !names.contains(&"x.rs".to_string()) && !names.contains(&"a.txt".to_string()));
        assert_eq!(files_under(&root, 2).len(), 2, "no more than asked");
        let all = pages_and_files(Some((&root, files)));
        assert!(all.iter().any(|x| x.name == "ร้าน.rs" && x.place == "งาน ไผ่"), "its folder from the root");
        let _ = std::fs::remove_dir_all(&root);
    }
}
