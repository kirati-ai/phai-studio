//! Error List: a tab of the bottom panel (error_list.phf; docs/studio-on-linux.md). What the last build found, a
//! row each - its kind, its code (`E0308`, `clippy::needless_return`), the first line of what it says, its file and
//! line - errors and warnings shown or not, from the whole project or only the documents open. A row double-clicked
//! (or Enter) opens its file at its line through the window that holds the list.
//!
//! Which rows and in what order is [`rows`], lifted from Windows' IDE (ide.rs `fill_errors`, which calls it): the
//! same on both systems. The diagnostics are kept in [`Errors`], shared with the window (the main window puts a
//! build's in, the list shows them: [`fill`]).
//!
//! What it must bear: a build of thousands of warnings (the list shows at most [`ROWS_MOST`] and says how many it
//! left out; the counts on the filters are of all), a message of many lines (its first line in the row), a file
//! gone since the build (the row says so when opened), Thai paths and messages.

#![cfg_attr(windows, allow(dead_code))]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use phai_ui::text::{t, tf};

use crate::cargo::Diagnostic;
use crate::error_list_ui::{ErrorListEvents, ErrorListUi};

/// The rows the list shows at most; the counts on its filters are of every diagnostic.
pub const ROWS_MOST: usize = 10_000;

/// Which diagnostics, as Visual Studio's Error List: the entire solution, the document open now, the open documents.
pub const SCOPE_ALL: usize = 0;
pub const SCOPE_CURRENT: usize = 1;
pub const SCOPE_OPEN: usize = 2;

/// A path as compared with another: Windows' way there (case, and `/` or `\`, do not matter, as
/// `phai_editor::lsp::same_path`), as written elsewhere.
fn key(p: &Path) -> String {
    if cfg!(windows) {
        p.to_string_lossy().replace('/', "\\").trim_start_matches(r"\\?\").to_ascii_lowercase()
    } else {
        p.to_string_lossy().to_string()
    }
}

/// The diagnostics' rows shown: those of the kinds ticked (`errors`, `warnings`), of `scope` (the documents `open`,
/// the one shown first: [`SCOPE_CURRENT`] takes it alone), in the order `sort` says (the column as the list shows them - 0 kind,
/// 1 code, 2 message, 3 file, 4 line - and whether it goes up; None: as the build gave them). Each row is its diagnostic's
/// place in `ds`. Lifted from ide.rs `fill_errors`.
pub fn rows(ds: &[Diagnostic], errors: bool, warnings: bool, scope: usize, open: &[PathBuf], sort: Option<(usize, bool)>) -> Vec<usize> {
    let open: &[PathBuf] = match scope {
        SCOPE_CURRENT => &open[..open.len().min(1)],
        _ => open,
    };
    // each open document's path made comparable once, not once a row (a build of 100,000 warnings)
    let open: std::collections::HashSet<String> = open.iter().map(|p| key(p)).collect();
    let mut rows: Vec<usize> = (0..ds.len())
        .filter(|&i| {
            let d = &ds[i];
            let kind = (d.error && errors) || (!d.error && warnings);
            kind && (scope == SCOPE_ALL || d.file.as_deref().is_some_and(|f| open.contains(&key(f))))
        })
        .collect();
    if let Some((col, up)) = sort {
        rows.sort_by(|&a, &b| {
            let (x, y) = (&ds[a], &ds[b]);
            let o = match col {
                0 => y.error.cmp(&x.error),
                1 => x.code.cmp(&y.code),
                2 => x.message.to_lowercase().cmp(&y.message.to_lowercase()),
                3 => x.file.as_ref().and_then(|f| f.file_name()).cmp(&y.file.as_ref().and_then(|f| f.file_name())).then(x.line.cmp(&y.line)),
                _ => x.line.cmp(&y.line),
            };
            if up {
                o
            } else {
                o.reverse()
            }
        });
    }
    rows
}

/// A row's cells: its kind, code, the first line of its message, its file's name, its line (none: empty).
pub fn cells(d: &Diagnostic) -> [String; 5] {
    let file = d.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let line = if d.line > 0 { d.line.to_string() } else { String::new() };
    let first = d.message.lines().next().unwrap_or_default().to_string();
    [if d.error { t("Error") } else { t("Warning") }.to_string(), d.code.clone().unwrap_or_default(), first, file, line]
}

/// F8 (`forward`) and Shift+F8 from row `at` (none chosen: from the end or the start): the next row that names a
/// file, round the list; None when the list is empty. A list of rows that name no file gives the next row.
/// Lifted from ide.rs `step_diagnostic`.
pub fn step(e: &Errors, at: Option<usize>, forward: bool) -> Option<usize> {
    let n = e.rows.len();
    if n == 0 {
        return None;
    }
    let mut row = at.filter(|r| *r < n).unwrap_or(if forward { n - 1 } else { 0 });
    for _ in 0..n {
        row = if forward { (row + 1) % n } else { (row + n - 1) % n };
        if e.at(row).is_some_and(|d| d.file.is_some()) {
            break;
        }
    }
    Some(row)
}

/// What the list shows, shared by the window that holds it and the list.
#[derive(Default)]
pub struct Errors {
    /// The last build's diagnostics, as it gave them.
    pub list: Vec<Diagnostic>,
    /// The documents open, the one shown first (Current Document, Open Documents).
    pub open: Vec<PathBuf>,
    /// The rows shown: each one's place in `list`.
    pub rows: Vec<usize>,
    /// The order chosen (see [`rows`]).
    pub sort: Option<(usize, bool)>,
}

pub type Shared = Rc<RefCell<Errors>>;

impl Errors {
    pub fn shared() -> Shared {
        Rc::new(RefCell::new(Errors::default()))
    }

    /// How many errors and warnings there are, whatever is shown.
    pub fn counts(&self) -> (usize, usize) {
        let e = self.list.iter().filter(|d| d.error).count();
        (e, self.list.len() - e)
    }

    /// The diagnostic of row `row` as shown.
    pub fn at(&self, row: usize) -> Option<&Diagnostic> {
        self.rows.get(row).and_then(|i| self.list.get(*i))
    }
}

/// The list filled again from `errors`: the rows its filters and scope show (at most [`ROWS_MOST`], the rest said),
/// the counts on the filters.
pub fn fill(ui: &ErrorListUi, errors: &Shared) {
    let mut e = errors.borrow_mut();
    let shown = rows(&e.list, ui.show_errors.checked(), ui.show_warnings.checked(), ui.scope.selected_index().unwrap_or(SCOPE_ALL), &e.open, e.sort);
    ui.rows.begin_update();
    ui.rows.items_clear();
    for &i in shown.iter().take(ROWS_MOST) {
        let c = cells(&e.list[i]);
        ui.rows.items_add(&[&c[0], &c[1], &c[2], &c[3], &c[4]]);
    }
    ui.rows.end_update();
    let (n_err, n_warn) = e.counts();
    ui.show_errors.set_text(&tf("Errors ({0})", &[&n_err]));
    ui.show_warnings.set_text(&tf("Warnings ({0})", &[&n_warn]));
    let left = shown.len().saturating_sub(ROWS_MOST);
    ui.counted.set_text(&if left > 0 { tf("{0} more not listed", &[&left]) } else { String::new() });
    e.rows = shown;
    e.rows.truncate(ROWS_MOST);
}

/// The list's own code: its filters and its rows opened.
pub struct ErrorList {
    pub errors: Shared,
    /// Opens a file at a line and column (the window holding the list).
    pub open: Option<fn(&Path, u32, u32)>,
}

impl ErrorList {
    pub fn new(errors: Shared) -> ErrorList {
        ErrorList { errors, open: None }
    }

    /// Row `row` opened: its file at its line; a row with no file, or a file gone, says so.
    fn open_row(&mut self, ui: &ErrorListUi, row: usize) {
        let Some(d) = self.errors.borrow().at(row).cloned() else { return };
        match d.file {
            Some(f) if f.is_file() => {
                if let Some(open) = self.open {
                    open(&f, d.line, d.column);
                }
                ui.counted.set_text(&format!("{}:{}:{}", f.display(), d.line, d.column));
            }
            Some(f) => ui.counted.set_text(&tf("{0} is not there any more", &[&f.display()])),
            None => ui.counted.set_text(t("This row names no file")),
        }
    }
}

impl ErrorListEvents for ErrorList {
    fn loaded(&mut self, ui: &ErrorListUi) {
        let tick = |k: &str| crate::host::setting(k).is_none_or(|v| v != "0");
        ui.show_errors.set_checked(tick("show_errors"));
        ui.show_warnings.set_checked(tick("show_warnings"));
        ui.scope.set_selected_index(Some(crate::host::setting("error_scope").and_then(|v| v.parse().ok()).unwrap_or(0usize).min(2)));
        fill(ui, &self.errors);
    }

    fn scope_changed(&mut self, ui: &ErrorListUi) {
        crate::host::remember_setting("error_scope", &ui.scope.selected_index().unwrap_or(SCOPE_ALL).to_string());
        fill(ui, &self.errors);
    }

    fn filter_changed(&mut self, ui: &ErrorListUi) {
        crate::host::remember_setting("show_errors", if ui.show_errors.checked() { "1" } else { "0" });
        crate::host::remember_setting("show_warnings", if ui.show_warnings.checked() { "1" } else { "0" });
        fill(ui, &self.errors);
    }

    fn row_opened(&mut self, ui: &ErrorListUi) {
        if let Some(row) = ui.rows.selected_index() {
            self.open_row(ui, row);
        }
    }

    fn rows_key(&mut self, ui: &ErrorListUi, e: &phai_ui::events::KeyEventArgs) {
        if e.key == 0x0D {
            e.set_handled();
            self.row_opened(ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(error: bool, code: Option<&str>, message: &str, file: Option<&str>, line: u32) -> Diagnostic {
        Diagnostic { error, code: code.map(str::to_string), message: message.into(), file: file.map(PathBuf::from), line, column: 1 }
    }

    #[test]
    fn rows_by_kind_scope_and_order() {
        let ds = vec![
            d(false, Some("unused_variables"), "unused variable: `ค่า`", Some("/p/src/ไฟล์ ไทย.rs"), 9),
            d(true, Some("E0308"), "mismatched types\nexpected `u32`", Some("/p/src/main.rs"), 4),
            d(true, None, "could not compile", None, 0),
            d(false, Some("clippy::needless_return"), "unneeded `return`", Some("/p/src/main.rs"), 2),
        ];
        let open = vec![PathBuf::from("/p/src/main.rs"), PathBuf::from("/p/src/ไฟล์ ไทย.rs")];
        assert_eq!(rows(&ds, true, true, SCOPE_ALL, &open, None), [0, 1, 2, 3], "as the build gave them");
        assert_eq!(rows(&ds, true, false, SCOPE_ALL, &open, None), [1, 2]);
        assert_eq!(rows(&ds, false, true, SCOPE_ALL, &open, None), [0, 3]);
        assert_eq!(rows(&ds, true, true, SCOPE_CURRENT, &open, None), [1, 3], "main.rs alone, shown first");
        assert_eq!(rows(&ds, true, true, SCOPE_OPEN, &open, None), [0, 1, 3], "a row with no file is no document's");
        assert_eq!(rows(&ds, true, true, SCOPE_CURRENT, &[], None), Vec::<usize>::new(), "nothing open: none");
        assert_eq!(rows(&ds, true, true, SCOPE_ALL, &open, Some((0, true))), [1, 2, 0, 3], "errors first");
        assert_eq!(rows(&ds, true, true, SCOPE_ALL, &open, Some((4, true))), [2, 3, 1, 0], "by line");
        assert_eq!(rows(&ds, true, true, SCOPE_ALL, &open, Some((1, false)))[0], 0, "by code, down");
        let c = cells(&ds[1]);
        assert_eq!(c[1], "E0308");
        assert_eq!(c[2], "mismatched types", "the first line of the message");
        assert_eq!(c[3], "main.rs");
        assert_eq!(c[4], "4");
        assert_eq!(cells(&ds[2])[4], "", "no line: empty");
        assert_eq!(cells(&ds[0])[3], "ไฟล์ ไทย.rs");
    }

    #[test]
    fn a_hundred_thousand_warnings_are_sorted_quickly() {
        let ds: Vec<Diagnostic> = (0..100_000u32).map(|i| d(i % 7 == 0, Some("w"), &format!("warning {i}"), Some(&format!("/p/src/f{}.rs", i % 50)), i % 1000)).collect();
        let open: Vec<PathBuf> = (0..20).map(|i| PathBuf::from(format!("/p/src/f{i}.rs"))).collect();
        let started = std::time::Instant::now();
        let all = rows(&ds, true, true, SCOPE_OPEN, &open, Some((3, true)));
        assert_eq!(all.len(), 40_000);
        assert!(started.elapsed().as_secs_f64() < 3.0, "{:?}", started.elapsed());
        let mut e = Errors { list: ds, ..Errors::default() };
        assert_eq!(e.counts(), (14_286, 85_714));
        e.rows = all;
        assert!(e.at(0).is_some_and(|d| d.file.as_deref() == Some(Path::new("/p/src/f0.rs"))));
        assert!(e.at(40_000).is_none());
    }

    #[test]
    fn f8_steps_to_rows_that_name_a_file() {
        let mut e = Errors::default();
        assert_eq!(step(&e, None, true), None, "nothing to step to");
        e.list = vec![d(true, None, "a", Some("/p/a.rs"), 1), d(true, None, "no file", None, 0), d(false, None, "c", Some("/p/c.rs"), 3)];
        e.rows = vec![0, 1, 2];
        assert_eq!(step(&e, None, true), Some(0), "from the end round to the first");
        assert_eq!(step(&e, Some(0), true), Some(2), "past the row with no file");
        assert_eq!(step(&e, Some(2), true), Some(0));
        assert_eq!(step(&e, None, false), Some(2), "Shift+F8 from the start: the last");
        assert_eq!(step(&e, Some(9), true), Some(0), "a row gone since: as none chosen");
        e.list = vec![d(true, None, "x", None, 0)];
        e.rows = vec![0];
        assert_eq!(step(&e, Some(0), true), Some(0), "none names a file: the next row all the same");
    }
}
