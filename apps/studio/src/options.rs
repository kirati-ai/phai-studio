//! Options: Tools > Options, as Visual Studio has it - Phai Studio's own settings in one window, by
//! kind in a tree on the left (Environment, Text Editor, Form Designer, Projects and Solutions,
//! Debugging, Source Control, GitHub Copilot), each page's settings on the right; Search Options over
//! the tree keeps the pages whose words match; Export and Import of every setting as a file.
//!
//! The window is options.phf (options_ui.rs on Windows, os/options_ui.rs on Linux, both written by
//! Studio); here are the settings ([`Values`], as saved) and what the window does, the same on both
//! systems. [`Options::chosen`] is what OK left (`None` on Cancel); the IDE saves and applies it.
//!
//! What if: a number typed out of its range or not a number (kept within it, or its default); the font
//! box emptied (Cascadia Mono); no page matches the search (the tree empty, the page shown stays);
//! the window made smaller (the pages and tree follow its edges, the least size kept); a language
//! server row with nothing in it (dropped at OK); Import of a file that is not Phai Studio's settings
//! (said, nothing changed); thousands of servers (one list, filled once).

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use crate::options_ui::{OptionsEvents, OptionsUi};
use phai_ui::ctl::Node;
use phai_ui::form::{DialogResult, MessageBoxButtons, MessageBoxIcon};
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Phai Studio's settings as Options shows them.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    // Environment
    /// 0 as Windows is set, 1 light, 2 dark.
    pub theme: usize,
    pub thai: bool,
    /// How many files and projects File > Recent lists, 1 to 9.
    pub recent: usize,
    /// On startup: 0 the start window, 1 nothing open, 2 the project opened last.
    pub startup: usize,
    /// GitHub asked, once a day as Phai Studio starts, for a newer Phai Studio - offered when there is.
    pub check_updates: bool,
    /// Project and Properties as tabs along the bottom.
    pub tabbed: bool,
    /// A form changed outside Phai Studio (the Live Inspector, Git) is noticed...
    pub detect_changes: bool,
    /// ...and loaded again without asking while it has no unsaved changes here.
    pub auto_reload: bool,
    // Text Editor
    pub line_numbers: bool,
    /// Reference counts after a function's line.
    pub lenses: bool,
    pub braces: bool,
    /// rust-analyzer: completion, errors as you type, Go To Definition.
    pub rust_analyzer: bool,
    pub tab_size: usize,
    /// Tab and a new indent type spaces; off, a tab character.
    pub spaces: bool,
    pub font: String,
    /// The code editor's text, points.
    pub font_pt: i32,
    /// rustfmt runs on a Rust file as it is saved.
    pub format_on_save: bool,
    // Form Designer
    pub grid: i32,
    pub snap_to_grid: bool,
    pub snaplines: bool,
    // Projects and Solutions
    pub save_before_build: bool,
    /// The Output pane comes forward as a build starts.
    pub output_on_build: bool,
    /// Debug or Release remembered for next time.
    pub remember_config: bool,
    /// cargo.exe to use; empty, found as usual (PATH, CARGO_HOME, ~/.cargo/bin).
    pub cargo_path: String,
    /// Projects take the Phai libraries from GitHub, at this Phai Studio's release.
    pub git: bool,
    // Debugging
    pub break_on_panic: bool,
    // Source Control
    pub blame: bool,
    // Environment > Error List
    /// The Error List brought forward when a build ends with errors or warnings.
    pub errors_forward: bool,
    /// Errors and warnings shown in it to begin with (its two ticks).
    pub show_errors: bool,
    pub show_warnings: bool,
    /// Behaviors, as Xcode's: when a build ends - the first error opened, a sound, the taskbar
    /// button flashed when Studio is behind another window.
    pub first_error: bool,
    pub build_sound: bool,
    pub build_flash: bool,
    // Environment > Other Windows
    /// The tabs of the panel below open when Studio starts, by the order of `bottom::labels`.
    pub start_tabs: Vec<usize>,
    /// The tabs left open kept for next time, in place of `start_tabs`.
    pub remember_tabs: bool,
    // GitHub Copilot
    /// Copilot on: its server runs, the AI Assistant offers it.
    pub copilot: bool,
    /// Its grey suggestions as you type.
    pub copilot_suggest: bool,
    // Text Editor > Language Servers
    /// Servers one added for other kinds of file.
    pub servers: Vec<Server>,
}

/// The panel's tabs Options offers to open at start: all but the debugger's own (Immediate to
/// Disassembly), which open as debugging needs them.
pub const START_TABS: [usize; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 14, 15];

/// The panel's tabs open at start as a setting says them: `0,1` - Errors and Output when none.
pub fn tabs_of(v: Option<String>) -> Vec<usize> {
    let tabs: Vec<usize> = v.unwrap_or_else(|| "0,1".into()).split(',').filter_map(|n| n.trim().parse().ok()).filter(|k| *k < 16).collect();
    if tabs.is_empty() { vec![0, 1] } else { tabs }
}

pub const THEMES: [&str; 3] = ["windows", "light", "dark"];
pub const STARTUPS: [&str; 3] = ["start", "empty", "last"];
/// Fixed-width fonts Windows has, offered first; any other can be typed.
pub const FONTS: [&str; 5] = ["Cascadia Mono", "Cascadia Code", "Consolas", "Courier New", "Lucida Console"];

/// "1"/"0" as a setting holds a tick; what was never set is `or`.
fn tick(v: Option<String>, or: bool) -> bool {
    v.map(|v| v == "1").unwrap_or(or)
}

fn one(b: bool) -> String {
    if b { "1" } else { "0" }.to_string()
}

impl Values {
    /// The settings as saved; `get` reads one by name. What was never set is Phai Studio's default.
    pub fn load(get: impl Fn(&str) -> Option<String>) -> Values {
        let startup = match get("startup").as_deref() {
            Some(v) => STARTUPS.iter().position(|s| *s == v).unwrap_or(0),
            // Before Options: the start window's own "show at startup" tick.
            None if get("start_window").as_deref() == Some("0") => 1,
            None => 0,
        };
        let number = |k: &str, or: i64, lo: i64, hi: i64| get(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(or).clamp(lo, hi);
        Values {
            theme: get("theme").and_then(|v| THEMES.iter().position(|s| *s == v)).unwrap_or(1),
            thai: get("lang").as_deref() == Some("th"),
            recent: number("recent_max", 9, 1, 9) as usize,
            startup,
            check_updates: tick(get("check_updates"), true),
            tabbed: tick(get("side_tabbed"), true),
            detect_changes: tick(get("detect_changes"), true),
            auto_reload: tick(get("auto_reload"), true),
            line_numbers: tick(get("line_numbers"), true),
            lenses: tick(get("code_lens"), true),
            braces: tick(get("brace_highlight"), true),
            rust_analyzer: tick(get("rust_analyzer"), true),
            tab_size: number("tab_size", 4, 1, 16) as usize,
            spaces: tick(get("tab_spaces"), true),
            font: get("editor_font").filter(|f| !f.trim().is_empty()).unwrap_or_else(|| FONTS[0].to_string()),
            font_pt: number("editor_font_pt", 10, 6, 40) as i32,
            format_on_save: tick(get("format_on_save"), false),
            grid: number("grid_size", 4, 1, 64) as i32,
            snap_to_grid: tick(get("snap_to_grid"), true),
            snaplines: tick(get("snaplines"), true),
            save_before_build: tick(get("save_before_build"), true),
            output_on_build: tick(get("output_on_build"), true),
            remember_config: tick(get("remember_config"), false),
            cargo_path: get("cargo_path").unwrap_or_default(),
            git: tick(get("library_from_git"), false),
            // Debug > Exception Settings keeps it among the exceptions: "panic" there.
            break_on_panic: get("exceptions").map(|e| e.split(',').any(|w| w.trim() == "panic")).unwrap_or(true),
            blame: tick(get("blame"), false),
            errors_forward: tick(get("errors_forward"), true),
            show_errors: tick(get("show_errors"), true),
            show_warnings: tick(get("show_warnings"), true),
            first_error: tick(get("first_error"), false),
            build_sound: tick(get("build_sound"), false),
            build_flash: tick(get("build_flash"), true),
            start_tabs: tabs_of(get("bottom_tabs")),
            remember_tabs: tick(get("remember_tabs"), false),
            copilot: tick(get("copilot"), false),
            copilot_suggest: tick(get("copilot_suggest"), true),
            servers: parse_servers(get("language_servers").as_deref()),
        }
    }

    /// Each setting by name, as it is saved. `exceptions` is the list as it was, with "panic" put
    /// in it or taken out.
    pub fn pairs(&self, exceptions: Option<&str>) -> Vec<(&'static str, String)> {
        let mut ex: Vec<String> = exceptions.unwrap_or("panic").split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty() && w != "panic").collect();
        if self.break_on_panic {
            ex.insert(0, "panic".to_string());
        }
        vec![
            ("theme", THEMES[self.theme].to_string()),
            ("lang", if self.thai { "th" } else { "en" }.to_string()),
            ("recent_max", self.recent.to_string()),
            ("startup", STARTUPS[self.startup].to_string()),
            // The start window's own tick says the same.
            ("start_window", one(self.startup == 0)),
            ("check_updates", one(self.check_updates)),
            ("side_tabbed", one(self.tabbed)),
            ("detect_changes", one(self.detect_changes)),
            ("auto_reload", one(self.auto_reload)),
            ("line_numbers", one(self.line_numbers)),
            ("code_lens", one(self.lenses)),
            ("brace_highlight", one(self.braces)),
            ("rust_analyzer", one(self.rust_analyzer)),
            ("tab_size", self.tab_size.to_string()),
            ("tab_spaces", one(self.spaces)),
            ("editor_font", self.font.clone()),
            ("editor_font_pt", self.font_pt.to_string()),
            ("format_on_save", one(self.format_on_save)),
            ("grid_size", self.grid.to_string()),
            ("snap_to_grid", one(self.snap_to_grid)),
            ("snaplines", one(self.snaplines)),
            ("save_before_build", one(self.save_before_build)),
            ("output_on_build", one(self.output_on_build)),
            ("remember_config", one(self.remember_config)),
            ("cargo_path", self.cargo_path.trim().to_string()),
            ("library_from_git", one(self.git)),
            ("exceptions", ex.join(",")),
            ("blame", one(self.blame)),
            ("errors_forward", one(self.errors_forward)),
            ("show_errors", one(self.show_errors)),
            ("show_warnings", one(self.show_warnings)),
            ("first_error", one(self.first_error)),
            ("build_sound", one(self.build_sound)),
            ("build_flash", one(self.build_flash)),
            ("bottom_tabs", self.start_tabs.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(",")),
            ("remember_tabs", one(self.remember_tabs)),
            ("copilot", one(self.copilot)),
            ("copilot_suggest", one(self.copilot_suggest)),
            ("language_servers", servers_text(&self.servers)),
        ]
    }

    /// What the code editor is told.
    #[cfg(windows)]
    pub fn editor(&self) -> phai_editor::prefs::Prefs {
        phai_editor::prefs::Prefs { tab_size: self.tab_size, spaces: self.spaces, line_numbers: self.line_numbers, lenses: self.lenses, braces: self.braces, font: self.font.clone() }
    }
}

/// Whether Windows is set to dark for apps (Settings > Personalisation > Colours).
pub fn windows_dark() -> bool {
    phai_ui::theme::windows_dark()
}

/// The pages, in the tree's order: (the group it is under, its name).
pub fn pages() -> Vec<(&'static str, &'static str)> {
    vec![
        (t("Environment"), t("General")),
        (t("Environment"), t("Startup")),
        (t("Environment"), t("Tabs and Windows")),
        (t("Environment"), t("Documents")),
        (t("Environment"), t("Error List")),
        (t("Environment"), t("Other Windows")),
        (t("Text Editor"), t("General")),
        (t("Text Editor"), t("Tabs")),
        (t("Text Editor"), t("Font")),
        (t("Text Editor"), t("Formatting")),
        (t("Text Editor"), t("Language Servers")),
        (t("Form Designer"), t("General")),
        (t("Projects and Solutions"), t("Build and Run")),
        (t("Projects and Solutions"), t("Phai libraries")),
        (t("Debugging"), t("General")),
        (t("Source Control"), t("Git")),
        ("GitHub Copilot", t("General")),
    ]
}

/// A language server one added (Text Editor > Language Servers): the files it is for and the command
/// line that starts it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    /// `.toml` or `.sql, .psql` - the dots and spaces as one likes.
    pub exts: String,
    /// `taplo lsp stdio`: the program, then its arguments.
    pub command: String,
}

impl Server {
    /// The extensions it is for, small letters, no dots: `["sql", "psql"]`.
    pub fn extensions(&self) -> Vec<String> {
        self.exts.split([',', ';', ' ']).map(|e| e.trim().trim_start_matches("*.").trim_start_matches('.').to_ascii_lowercase()).filter(|e| !e.is_empty()).collect()
    }

    /// Whether the file at `path` is one of its kind.
    pub fn takes(&self, path: &Path) -> bool {
        let Some(ext) = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()) else { return false };
        self.extensions().contains(&ext)
    }
}

/// The servers as a setting holds them (JSON); nothing, or anything else, is none.
pub fn parse_servers(text: Option<&str>) -> Vec<Server> {
    text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
}

/// The servers as they are saved: one line.
pub fn servers_text(list: &[Server]) -> String {
    let kept: Vec<&Server> = list.iter().filter(|s| !s.command.trim().is_empty() && !s.extensions().is_empty()).collect();
    serde_json::to_string(&kept).unwrap_or_else(|_| "[]".into())
}

/// The server for the file at `path`: the first in the list for its extension. Rust files are
/// rust-analyzer's, always - its own setting turns it off.
pub fn server_for<'a>(list: &'a [Server], path: &Path) -> Option<&'a Server> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("rs")) {
        return None;
    }
    list.iter().find(|s| !s.command.trim().is_empty() && s.takes(path))
}

/// The servers added in Options, as saved.
pub fn servers() -> Vec<Server> {
    parse_servers(crate::setting_pub("language_servers").as_deref())
}


/// The bottom panel's tabs, by their number (the Error List first): Options' Other Windows ticks them.
pub fn tab_names() -> [&'static str; 16] {
    [t("Errors"), t("Output"), t("References"), t("Locals"), t("Call Stack"), t("Results"), t("Watch"), t("Tests"), t("Immediate"), t("Diagnostic Tools"), t("Breakpoints"), t("Threads"), t("Memory"), t("Disassembly"), t("Code Coverage"), t("Terminal")]
}

/// The window: the settings it opened with, the page it opens on, and what OK left.
pub struct Options {
    now: Values,
    page: usize,
    /// The settings OK left; `None` when it was cancelled.
    pub chosen: Option<Values>,
    /// Import... put a settings file in place: the IDE reads them all again.
    pub imported: bool,
    /// Each tree node and its page (a group's node: its first page).
    nodes: Vec<(Node, usize)>,
    /// The language servers as the page has them now.
    servers: Vec<Server>,
    /// The boxes being filled from the list: their changes are not the person's.
    filling: bool,
}

impl Options {
    /// Options starting from `now`, open on `page` (in [`pages`]' order).
    pub fn new(now: Values, page: usize) -> Options {
        let servers = now.servers.clone();
        Options { now, page: page.min(pages().len() - 1), chosen: None, imported: false, nodes: Vec::new(), servers, filling: false }
    }

    fn checks(ui: &OptionsUi) -> [phai_ui::ctl::CheckBox; 10] {
        [ui.start_tab_0, ui.start_tab_1, ui.start_tab_2, ui.start_tab_3, ui.start_tab_4, ui.start_tab_5, ui.start_tab_6, ui.start_tab_7, ui.start_tab_8, ui.start_tab_9]
    }

    /// Every box as `v` has it.
    fn fill(&mut self, ui: &OptionsUi, v: &Values) {
        ui.theme.set_selected_index(Some(v.theme));
        ui.language.set_selected_index(Some(v.thai as usize));
        ui.recent.set_value(v.recent as i32);
        ui.startup.set_selected_index(Some(v.startup));
        ui.updates.set_checked(v.check_updates);
        ui.tabbed.set_checked(v.tabbed);
        ui.detect.set_checked(v.detect_changes);
        ui.reload.set_checked(v.auto_reload);
        ui.errors_forward.set_checked(v.errors_forward);
        ui.show_errors.set_checked(v.show_errors);
        ui.show_warnings.set_checked(v.show_warnings);
        ui.first_error.set_checked(v.first_error);
        ui.build_sound.set_checked(v.build_sound);
        ui.build_flash.set_checked(v.build_flash);
        for (c, k) in Self::checks(ui).iter().zip(START_TABS) {
            c.set_checked(v.start_tabs.contains(&k));
        }
        ui.remember_tabs.set_checked(v.remember_tabs);
        ui.numbers.set_checked(v.line_numbers);
        ui.lenses.set_checked(v.lenses);
        ui.braces.set_checked(v.braces);
        ui.analyzer.set_checked(v.rust_analyzer);
        ui.tab_size.set_value(v.tab_size as i32);
        ui.indent.set_selected_index(Some((!v.spaces) as usize));
        ui.font_name.set_text(&v.font);
        ui.font_pt.set_value(v.font_pt);
        ui.format.set_checked(v.format_on_save);
        ui.grid.set_value(v.grid);
        ui.snap.set_checked(v.snap_to_grid);
        ui.snaplines.set_checked(v.snaplines);
        ui.save_first.set_checked(v.save_before_build);
        ui.output.set_checked(v.output_on_build);
        ui.remember.set_checked(v.remember_config);
        ui.cargo.set_text(&v.cargo_path);
        ui.git.set_checked(v.git);
        ui.panic.set_checked(v.break_on_panic);
        ui.blame.set_checked(v.blame);
        ui.copilot.set_checked(v.copilot);
        ui.copilot_suggest.set_checked(v.copilot_suggest);
    }

    /// What the window says now.
    fn read(&self, ui: &OptionsUi) -> Values {
        let font = ui.font_name.text().trim().to_string();
        let start_tabs: Vec<usize> = Self::checks(ui).iter().zip(START_TABS).filter(|(c, _)| c.checked()).map(|(_, k)| k).collect();
        Values {
            theme: ui.theme.selected_index().unwrap_or(1).min(THEMES.len() - 1),
            thai: ui.language.selected_index() == Some(1),
            recent: ui.recent.value().clamp(1, 9) as usize,
            startup: ui.startup.selected_index().unwrap_or(0).min(STARTUPS.len() - 1),
            check_updates: ui.updates.checked(),
            tabbed: ui.tabbed.checked(),
            detect_changes: ui.detect.checked(),
            auto_reload: ui.reload.checked(),
            line_numbers: ui.numbers.checked(),
            lenses: ui.lenses.checked(),
            braces: ui.braces.checked(),
            rust_analyzer: ui.analyzer.checked(),
            tab_size: ui.tab_size.value().clamp(1, 16) as usize,
            spaces: ui.indent.selected_index() != Some(1),
            font: if font.is_empty() { FONTS[0].to_string() } else { font },
            font_pt: ui.font_pt.value().clamp(6, 40),
            format_on_save: ui.format.checked(),
            grid: ui.grid.value().clamp(1, 64),
            snap_to_grid: ui.snap.checked(),
            snaplines: ui.snaplines.checked(),
            save_before_build: ui.save_first.checked(),
            output_on_build: ui.output.checked(),
            remember_config: ui.remember.checked(),
            cargo_path: ui.cargo.text().trim().trim_matches('"').to_string(),
            git: ui.git.checked(),
            break_on_panic: ui.panic.checked(),
            blame: ui.blame.checked(),
            errors_forward: ui.errors_forward.checked(),
            show_errors: ui.show_errors.checked(),
            show_warnings: ui.show_warnings.checked(),
            first_error: ui.first_error.checked(),
            build_sound: ui.build_sound.checked(),
            build_flash: ui.build_flash.checked(),
            start_tabs: if start_tabs.is_empty() { vec![0] } else { start_tabs },
            remember_tabs: ui.remember_tabs.checked(),
            copilot: ui.copilot.checked(),
            copilot_suggest: ui.copilot_suggest.checked(),
            servers: self.servers.iter().filter(|s| !s.exts.trim().is_empty() || !s.command.trim().is_empty()).cloned().collect(),
        }
    }

    /// The tree filled with the pages that match `query` (all of them for nothing): each group, its
    /// pages under it; the first page kept shown.
    fn fill_tree(&mut self, ui: &OptionsUi, query: &str) {
        ui.tree.nodes_clear();
        self.nodes.clear();
        let all = pages();
        let words = page_words(ui);
        let mut group: Option<(Node, &str)> = None;
        for (k, (g, name)) in all.iter().enumerate() {
            if !page_matches(g, name, &words[k], query) {
                continue;
            }
            let top = match group {
                Some((n, now)) if now == *g => n,
                _ => {
                    let n = ui.tree.nodes_add(g);
                    self.nodes.push((n, k));
                    group = Some((n, g));
                    n
                }
            };
            let n = ui.tree.nodes_add_under(top, name);
            self.nodes.push((n, k));
        }
        ui.tree.expand_all();
    }

    /// Page `page` shown, its node chosen in the tree.
    fn show(&mut self, ui: &OptionsUi, page: usize) {
        self.page = page;
        let all = pages();
        ui.heading.set_text(&format!("{}  ›  {}", all[page].0, all[page].1));
        ui.pages.select_tab(page);
        if let Some((n, _)) = self.nodes.iter().rev().find(|(_, k)| *k == page) {
            if ui.tree.selected_node() != Some(*n) {
                ui.tree.select(*n);
            }
        }
    }

    /// Language Servers' list again, row `at` chosen (none for `None`) and its boxes filled.
    fn fill_servers(&mut self, ui: &OptionsUi, at: Option<usize>) {
        ui.srv_list.items_clear();
        for s in &self.servers {
            ui.srv_list.items_add(&[&s.exts, &s.command]);
        }
        if let Some(i) = at.filter(|_| !self.servers.is_empty()) {
            ui.srv_list.select(i.min(self.servers.len() - 1));
        }
        self.load_server(ui);
    }

    /// The chosen server into the two boxes; with none chosen they are off.
    fn load_server(&mut self, ui: &OptionsUi) {
        self.filling = true;
        let at = ui.srv_list.selected_index().filter(|i| *i < self.servers.len());
        let s = at.and_then(|i| self.servers.get(i)).cloned().unwrap_or_default();
        ui.srv_ext.set_text(&s.exts);
        ui.srv_cmd.set_text(&s.command);
        ui.srv_ext.set_enabled(at.is_some());
        ui.srv_cmd.set_enabled(at.is_some());
        ui.srv_remove.set_enabled(at.is_some());
        self.filling = false;
    }

    /// The two boxes into the chosen server.
    fn store_server(&mut self, ui: &OptionsUi) {
        if self.filling {
            return;
        }
        let Some(i) = ui.srv_list.selected_index().filter(|i| *i < self.servers.len()) else { return };
        self.servers[i] = Server { exts: ui.srv_ext.text().trim().to_string(), command: ui.srv_cmd.text().trim().to_string() };
        ui.srv_list.set_cell(i, 0, &self.servers[i].exts);
        ui.srv_list.set_cell(i, 1, &self.servers[i].command);
    }
}

/// Whether a page (its group, its name, the words on it) has every word of `query`.
fn page_matches(group: &str, name: &str, words: &[String], query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let all = format!("{group} {name} {}", words.join(" ")).to_lowercase();
    q.split_whitespace().all(|part| all.contains(part))
}

/// The controls of each page whose words Search Options reads, by the tree's page order (written with the form).
fn page_words(ui: &OptionsUi) -> Vec<Vec<String>> {
    let w = |c: phai_ui::ctl::Label| c.text();
    vec![
        vec![w(phai_ui::ctl::Label(ui.theme_label.hwnd())), w(phai_ui::ctl::Label(ui.language_label.hwnd())), w(phai_ui::ctl::Label(ui.recent_label.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.startup_label.hwnd())), w(phai_ui::ctl::Label(ui.updates.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.tabbed.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.detect.hwnd())), w(phai_ui::ctl::Label(ui.reload.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.errors_forward.hwnd())), w(phai_ui::ctl::Label(ui.show_errors.hwnd())), w(phai_ui::ctl::Label(ui.show_warnings.hwnd())), w(phai_ui::ctl::Label(ui.note_1.hwnd())), w(phai_ui::ctl::Label(ui.note_2.hwnd())), w(phai_ui::ctl::Label(ui.first_error.hwnd())), w(phai_ui::ctl::Label(ui.build_sound.hwnd())), w(phai_ui::ctl::Label(ui.build_flash.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.note_3.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_0.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_1.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_2.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_3.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_4.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_5.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_6.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_7.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_8.hwnd())), w(phai_ui::ctl::Label(ui.start_tab_9.hwnd())), w(phai_ui::ctl::Label(ui.remember_tabs.hwnd())), w(phai_ui::ctl::Label(ui.note_4.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.numbers.hwnd())), w(phai_ui::ctl::Label(ui.lenses.hwnd())), w(phai_ui::ctl::Label(ui.braces.hwnd())), w(phai_ui::ctl::Label(ui.analyzer.hwnd())), w(phai_ui::ctl::Label(ui.note_5.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.tab_size_label.hwnd())), w(phai_ui::ctl::Label(ui.indent_label.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.font_name_label.hwnd())), w(phai_ui::ctl::Label(ui.font_pt_label.hwnd())), w(phai_ui::ctl::Label(ui.note_6.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.format.hwnd())), w(phai_ui::ctl::Label(ui.note_7.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.note_8.hwnd())), w(phai_ui::ctl::Label(ui.srv_ext_label.hwnd())), w(phai_ui::ctl::Label(ui.srv_cmd_label.hwnd())), w(phai_ui::ctl::Label(ui.note_9.hwnd())), w(phai_ui::ctl::Label(ui.note_10.hwnd())), w(phai_ui::ctl::Label(ui.note_11.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.grid_label.hwnd())), w(phai_ui::ctl::Label(ui.snap.hwnd())), w(phai_ui::ctl::Label(ui.snaplines.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.save_first.hwnd())), w(phai_ui::ctl::Label(ui.output.hwnd())), w(phai_ui::ctl::Label(ui.remember.hwnd())), w(phai_ui::ctl::Label(ui.cargo_label.hwnd())), w(phai_ui::ctl::Label(ui.note_12.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.git.hwnd())), w(phai_ui::ctl::Label(ui.note_13.hwnd())), w(phai_ui::ctl::Label(ui.note_14.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.panic.hwnd())), w(phai_ui::ctl::Label(ui.note_15.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.blame.hwnd()))],
        vec![w(phai_ui::ctl::Label(ui.copilot.hwnd())), w(phai_ui::ctl::Label(ui.copilot_suggest.hwnd())), w(phai_ui::ctl::Label(ui.note_16.hwnd())), w(phai_ui::ctl::Label(ui.note_17.hwnd())), w(phai_ui::ctl::Label(ui.note_18.hwnd())), w(phai_ui::ctl::Label(ui.note_19.hwnd()))],
    ]
}

impl OptionsEvents for Options {
    fn loaded(&mut self, ui: &OptionsUi) {
        ui.language.items_add("English");
        ui.language.items_add("ไทย");
        for f in FONTS {
            ui.font_name.items_add(f);
        }
        for (c, k) in Self::checks(ui).iter().zip(START_TABS) {
            c.set_text(tab_names()[k]);
        }
        let now = self.now.clone();
        self.fill(ui, &now);
        self.fill_tree(ui, "");
        self.fill_servers(ui, if self.servers.is_empty() { None } else { Some(0) });
        let page = self.page;
        self.show(ui, page);
        // `PHAI_OPTIONS_FIND=words`: typed in Search Options - for a picture.
        if let Ok(q) = std::env::var("PHAI_OPTIONS_FIND") {
            ui.find.set_text(&q);
            self.find_changed(ui);
        }
    }

    fn shown(&mut self, ui: &OptionsUi) {
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed as it opens, then closed - checked by picture
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&to));
            ui.close();
        }
    }

    fn find_changed(&mut self, ui: &OptionsUi) {
        let q = ui.find.text();
        self.fill_tree(ui, &q);
        if let Some(&(_, k)) = self.nodes.iter().find(|(_, k)| page_matches(pages()[*k].0, pages()[*k].1, &page_words(ui)[*k], &q)) {
            self.show(ui, k);
        }
    }

    fn page_chosen(&mut self, ui: &OptionsUi) {
        let Some(n) = ui.tree.selected_node() else { return };
        if let Some(&(_, k)) = self.nodes.iter().find(|(x, _)| *x == n) {
            if k != self.page || ui.pages.selected_index() != k {
                self.show(ui, k);
            }
        }
    }

    fn server_chosen(&mut self, ui: &OptionsUi) {
        self.load_server(ui);
    }

    fn srv_ext_changed(&mut self, ui: &OptionsUi) {
        self.store_server(ui);
    }

    fn srv_cmd_changed(&mut self, ui: &OptionsUi) {
        self.store_server(ui);
    }

    fn srv_add_clicked(&mut self, ui: &OptionsUi) {
        self.servers.push(Server { exts: ".".into(), command: String::new() });
        let last = self.servers.len() - 1;
        self.fill_servers(ui, Some(last));
        ui.srv_ext.focus();
    }

    fn srv_remove_clicked(&mut self, ui: &OptionsUi) {
        let Some(i) = ui.srv_list.selected_index().filter(|i| *i < self.servers.len()) else { return };
        self.servers.remove(i);
        let next = (!self.servers.is_empty()).then(|| i.min(self.servers.len() - 1));
        self.fill_servers(ui, next);
    }

    /// Export...: every setting, as Phai Studio keeps them, into a file of one's choosing - to take to
    /// another computer, or keep.
    fn export_clicked(&mut self, ui: &OptionsUi) {
        let Some(from) = crate::settings_dir_pub().map(|d| d.join("settings.txt")) else { return };
        let Some(to) = ui.save_file(&format!("{}|*.txt", t("Phai Studio settings")), "phai-studio-settings.txt") else { return };
        match std::fs::copy(&from, &to) {
            Ok(_) => ui.message_box(&tf("Every setting is in {0}.", &[&to.display()]), t("Export Settings"), MessageBoxButtons::Ok, MessageBoxIcon::Information),
            Err(e) => ui.message_box(&e.to_string(), t("Export Settings"), MessageBoxButtons::Ok, MessageBoxIcon::Warning),
        };
    }

    /// Import...: the settings of a file exported before in place of these, asked first.
    fn import_clicked(&mut self, ui: &OptionsUi) {
        let Some(to) = crate::settings_dir_pub().map(|d| d.join("settings.txt")) else { return };
        let Some(from) = ui.open_file(&format!("{}|*.txt", t("Phai Studio settings"))) else { return };
        let Ok(text) = std::fs::read_to_string(&from) else { return };
        if !is_settings_file(&text) {
            ui.message_box(t("That file is not Phai Studio's settings."), t("Import Settings"), MessageBoxButtons::Ok, MessageBoxIcon::Warning);
            return;
        }
        if ui.message_box(t("Put the file's settings in place of all of these? Some take effect when Phai Studio starts again."), t("Import Settings"), MessageBoxButtons::YesNo, MessageBoxIcon::Question) != DialogResult::Yes {
            return;
        }
        if let Some(dir) = to.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(&to, text) {
            Ok(()) => {
                self.imported = true;
                ui.close();
            }
            Err(e) => {
                ui.message_box(&e.to_string(), t("Import Settings"), MessageBoxButtons::Ok, MessageBoxIcon::Warning);
            }
        }
    }

    fn ok_clicked(&mut self, ui: &OptionsUi) {
        self.store_server(ui);
        self.chosen = Some(self.read(ui));
        ui.close();
    }
}

/// Whether `text` is a settings file: each line `name=value` (blank lines aside).
fn is_settings_file(text: &str) -> bool {
    text.lines().filter(|l| !l.trim().is_empty()).all(|l| l.contains('='))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_go_out_and_come_back_the_same() {
        let d = Values::load(|_| None);
        assert!(d.theme == 1 && d.recent == 9 && d.startup == 0 && d.check_updates && d.tabbed && d.tab_size == 4 && d.spaces && d.font == "Cascadia Mono", "the defaults");
        assert!(d.break_on_panic && d.save_before_build && d.output_on_build && d.snap_to_grid && d.grid == 4 && !d.format_on_save && !d.blame);
        assert!(!d.copilot && d.copilot_suggest, "Copilot off until it is turned on");
        let v = Values {
            theme: 2,
            thai: true,
            recent: 5,
            startup: 2,
            check_updates: false,
            tabbed: false,
            detect_changes: false,
            auto_reload: false,
            line_numbers: false,
            lenses: false,
            braces: false,
            rust_analyzer: false,
            tab_size: 2,
            spaces: false,
            font: "Consolas".into(),
            font_pt: 13,
            format_on_save: true,
            grid: 8,
            snap_to_grid: false,
            snaplines: false,
            save_before_build: false,
            output_on_build: false,
            remember_config: true,
            cargo_path: r"C:\rust\cargo.exe".into(),
            git: true,
            break_on_panic: false,
            blame: true,
            errors_forward: false,
            show_errors: true,
            show_warnings: false,
            first_error: true,
            build_sound: true,
            build_flash: false,
            start_tabs: vec![0, 1, 6],
            remember_tabs: true,
            copilot: true,
            copilot_suggest: false,
            servers: vec![Server { exts: ".toml".into(), command: "taplo lsp stdio".into() }],
        };
        let saved: std::collections::HashMap<&str, String> = v.pairs(Some("panic,0xC0000005")).into_iter().collect();
        assert_eq!(saved["exceptions"], "0xC0000005", "panic out, the exceptions kept");
        assert_eq!(Values::load(|k| saved.get(k).cloned()), v);
        // Before Options, the start window's tick said whether it opens.
        assert_eq!(Values::load(|k| (k == "start_window").then(|| "0".to_string())).startup, 1);
    }

    #[test]
    fn a_page_is_found_by_its_words() {
        let words = vec!["Snap to grid".to_string(), "Grid size (pixels):".to_string()];
        assert!(page_matches("Form Designer", "General", &words, ""));
        assert!(page_matches("Form Designer", "General", &words, "snap GRID"));
        assert!(page_matches("Form Designer", "General", &words, "designer"));
        assert!(!page_matches("Form Designer", "General", &words, "snap copilot"), "every word, not any");
    }

    #[test]
    fn only_a_settings_file_is_imported() {
        assert!(is_settings_file("theme=dark\n\nlang=th\n"));
        assert!(!is_settings_file("theme=dark\nhello\n"));
        assert!(is_settings_file(""), "an empty file is no settings, nothing wrong in it");
    }

    #[test]
    fn the_form_has_a_page_for_each_page_of_the_tree() {
        let f = phai_form::FormFile::parse(include_str!("options.phf")).expect("options.phf");
        let tabs = f.control.iter().find(|c| c.id == "pages").expect("the pages' tab control");
        assert_eq!(tabs.tabs.len(), pages().len());
        for (k, (_, name)) in pages().iter().enumerate() {
            assert_eq!(tabs.tabs[k], *name, "page {k}");
        }
    }
}
