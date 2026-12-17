//! Frame: Phai Studio's main window on Linux - the IDE's frame as a form (docs/studio-on-linux.md, step 5). The
//! window is frame_ui.rs, which Phai Studio writes from frame.phf; what it decides (the project, Explorer's files,
//! the documents) is workspace.rs, the same on every system.
//!
//! - The menu bar and the toolbar are the IDE's commands (commands.rs: Windows' ids, words and keys), given to the
//!   window as it opens; a command runs through [`Frame::command`], as Windows' `command(id)`. What does not run
//!   here yet is greyed.
//! - The toolbar is the Standard and Layout bars on one row; each band's grip drags it to a row of its own (phai-ui).
//!   A window too narrow for a row puts the rest behind its ».
//! - The documents are tabs over the design surface (a form: design_surface.rs, as the Form Designer has it) or the
//!   code editor (phai-editor); the Toolbox and Properties are the Form Designer's panes (form_designer.rs `Panes`).
//! - Explorer lists the project's files; the bottom panel's tabs hold the Error List (error_list.rs: what a build
//!   found, a row opened at its line, F8 to the next), Output (output.rs) and Find Results (find_results.rs: Find in
//!   Files on a thread of its own, a row opened at its place); Build and Start run Cargo
//!   on a thread of their own (cargo.rs `run_job_to`), its lines and its end handed to the window.
//! - What if: a file changed on disk while open (read again; asked when it has changes here too), closing with
//!   changes not saved (asked, Save All / Don't Save / Cancel), many tabs (two of one name told apart by folder), a
//!   project of thousands of files (Explorer lists at most `workspace::FILES_MOST`), Thai names and spaces.
//! - Each code file keeps its own editor (`Doc::editor`) while another tab is shown: its undo, caret and scroll are
//!   there when its tab is chosen again; a file read again from disk keeps it (what was read is one step to undo).

#![allow(unused_variables)] // an event's method need not use all it is given (ui, e)

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use phai_form::FormFile;
use phai_ui::ctl::Control;
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};

use crate::commands::*;
use crate::design_surface::{Shared, Surface};
use crate::form_designer::{status_words, PaneState, Panes};
use crate::frame_ui::{FrameEvents, FrameUi};
use crate::error_list::{self, ErrorList, Errors};
use crate::output::{self, Lines};
use crate::workspace::{self, Doc, Docs};

/// The status bar's parts, from the right: the platform and configuration, the caret's place.
const STATUS_PARTS: [i32; 2] = [220, 160];

/// A place Output asked to open (a line that names a file, double-clicked), taken by the window's next tick.
static OPEN_AT: std::sync::Mutex<Option<(PathBuf, u32, u32)>> = std::sync::Mutex::new(None);
/// The project's folder, for Output to read a line's relative path from.
static ROOT: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

fn output_open(path: &Path, line: u32, column: u32) {
    *OPEN_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some((path.to_path_buf(), line, column));
}

/// The project's folder, for Find in Files.
fn frame_root() -> Option<PathBuf> {
    ROOT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn output_bases() -> Vec<PathBuf> {
    ROOT.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().chain(std::env::current_dir()).collect()
}

thread_local! {
    /// Menu and toolbar words kept for as long as the program runs, once each (phai-ui's items hold `&'static str`):
    /// the menus made again as files are opened add nothing for words already kept.
    static WORDS: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// `s` kept once for as long as the program runs.
fn keep(s: &str) -> &'static str {
    WORDS.with(|w| {
        let mut w = w.borrow_mut();
        if let Some(k) = w.get(s) {
            return *k;
        }
        let k: &'static str = Box::leak(s.to_string().into_boxed_str());
        w.insert(k);
        k
    })
}

/// A command's id as the window's menus and toolbar name it (`c102`), and back.
pub fn item_id(id: i32) -> &'static str {
    keep(&format!("c{id}"))
}

pub fn command_of(item: &str) -> Option<i32> {
    item.strip_prefix('c')?.parse().ok()
}

/// The menu tree as phai-ui's menu bar takes it: each command greyed unless it runs here ([`runs_on_linux`]).
pub fn menus_of(tree: &[(String, Vec<Cmd>)]) -> Vec<phai_ui::menu::Menu> {
    fn items(cmds: &[Cmd]) -> Vec<phai_ui::menu::Item> {
        cmds.iter()
            .map(|c| {
                if c.is_line() {
                    phai_ui::menu::Item { separator: true, ..Default::default() }
                } else if !c.items.is_empty() {
                    phai_ui::menu::Item { label: keep(&c.label), items: items(&c.items), ..Default::default() }
                } else {
                    phai_ui::menu::Item { id: item_id(c.id), label: keep(&c.label), key: keep(&c.key), checked: c.checked, disabled: !runs_on_linux(c.id), ..Default::default() }
                }
            })
            .collect()
    }
    tree.iter().map(|(title, cmds)| phai_ui::menu::Menu { label: keep(title), items: items(cmds) }).collect()
}

/// The toolbar: the Standard bar, then the Layout bar, each a band ([`phai_ui::menu::BAND`]) on the same row until
/// one is dragged to a row of its own.
pub fn toolbar_of() -> Vec<phai_ui::menu::Tool> {
    let tool = |(id, label, g): (i32, &'static str, u16)| {
        if id == 0 || label.starts_with("gap:") {
            phai_ui::menu::Tool { id: "", label: "", glyph: 0, toggle: false }
        } else {
            phai_ui::menu::Tool { id: item_id(id), label, glyph: g, toggle: false }
        }
    };
    let mut v = vec![phai_ui::menu::Tool { id: keep(&format!("{}standard", phai_ui::menu::BAND)), label: t("Standard"), glyph: 0, toggle: false }];
    // Add or Remove Buttons waits for the bars' own editor here
    v.extend(toolbar_items().into_iter().filter(|(id, _, _)| *id != ID_CUSTOM_STD).map(tool));
    v.push(phai_ui::menu::Tool { id: keep(&format!("{}layout", phai_ui::menu::BAND)), label: t("Layout"), glyph: 0, toggle: false });
    v.extend(layout_items().into_iter().filter(|(id, _, _)| *id != ID_CUSTOM_LAYOUT).map(tool));
    v
}

/// A build going on: what it is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum After {
    Nothing,
    Run,
}

pub struct Frame {
    /// The project's folder; None before one is opened.
    root: Option<PathBuf>,
    /// What to open as the window shows (the project's first form, or the files named).
    open_first: Vec<PathBuf>,
    docs: Docs,
    /// The design surface the form shown is in (the window's `surface` text area holds it); the other forms' are
    /// kept in their documents.
    surface: Shared,
    panes: PaneState,
    /// Explorer's rows: each node's file or folder.
    nodes: HashMap<phai_ui::tree::Node, PathBuf>,
    /// Output's lines, shared with the form held in the bottom panel.
    lines: output::Shared,
    /// The last build's errors and warnings, shared with the Error List held in the bottom panel (its window).
    errors: error_list::Shared,
    errors_ui: Option<phai_ui::win::HWND>,
    /// Find Results held in the bottom panel (Find in Files).
    found_ui: Option<phai_ui::win::HWND>,
    building: bool,
    running: Option<std::process::Child>,
    release: bool,
    platform: usize,
    /// Build for All Platforms: the platform chosen before, those left, what was built.
    all_from: Option<usize>,
    all_left: Vec<usize>,
    all_built: Vec<String>,
    /// The code editor's words when last looked at (its version): a change marks its document.
    code_version: i64,
    /// Toolbox, Explorer, Properties, Output shown.
    panes_on: [bool; 4],
    /// Filling the tabs: their change is not the person's.
    filling_tabs: bool,
}

impl Frame {
    /// The window for the project `given` names (a folder, a `.phj`, Cargo.toml, or a file in it); None: no project
    /// yet (File > Open Project, or the start window's).
    pub fn new(given: Option<&Path>) -> Frame {
        let root = given.map(workspace::project_root);
        let mut open_first: Vec<PathBuf> = Vec::new();
        if let Some(g) = given.filter(|g| g.is_file()) {
            let name = g.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !name.ends_with(".phj") && name != "cargo.toml" {
                open_first.push(std::path::absolute(g).unwrap_or_else(|_| g.to_path_buf()));
            }
        }
        if open_first.is_empty() {
            open_first.extend(root.as_deref().and_then(workspace::first_file));
        }
        Frame {
            root,
            open_first,
            docs: Docs::default(),
            surface: Shared::new(Surface::new(FormFile::new("MainWindow"), None)),
            panes: PaneState::default(),
            nodes: HashMap::new(),
            lines: Lines::shared(),
            errors: Errors::shared(),
            errors_ui: None,
            found_ui: None,
            building: false,
            running: None,
            release: false,
            platform: 0,
            all_from: None,
            all_left: Vec::new(),
            all_built: Vec::new(),
            code_version: 0,
            panes_on: [true; 4],
            filling_tabs: false,
        }
    }

    fn panes(ui: &FrameUi) -> Panes {
        Panes { tool_search: ui.tool_search, tools: ui.tools, props: ui.props, value_label: ui.value_label, value: ui.value, choices: ui.choices, said: ui.said }
    }

    fn project_name(&self) -> Option<String> {
        let root = self.root.as_deref()?;
        crate::cargo::package_name(root).or_else(|| root.file_name().map(|n| n.to_string_lossy().to_string()))
    }

    fn say(&self, ui: &FrameUi, words: &str) {
        ui.status.set_part_text(0, words);
    }

    fn out(&self, line: &str) {
        self.lines.borrow_mut().add(output::OUT_BUILD, line);
    }

    // --- the menus and bars ---

    /// The menu bar as things are now (the project's name, Debug or Release, the panes shown...).
    fn set_menus(&self, ui: &FrameUi) {
        let state = MenuState {
            project: self.project_name(),
            recent_files: crate::recent_files_pub(),
            recent_projects: recent_projects(),
            release: self.release,
            platform: self.platform,
            panes: self.panes_on,
            thai: phai_ui::text::is_thai(),
            dark: false,
            locked: self.surface.lock().design.locked,
        };
        let tree = menu_tree(&state);
        let inv = ui.invoker();
        phai_ui::menu::menu_bar(ui.hwnd, menus_of(&tree), move |item: &String| {
            if let Some(id) = command_of(item) {
                FrameUi::begin_invoke::<Frame>(inv, move |f, ui| f.command(ui, id));
            }
        });
        // an item's tick and whether it runs are kept by the window from the first bar: told again as they are now
        fn sync(ui: &FrameUi, cmds: &[Cmd]) {
            for c in cmds {
                if !c.items.is_empty() {
                    sync(ui, &c.items);
                } else if c.id != 0 {
                    ui.set_item_checked(item_id(c.id), c.checked);
                    ui.set_item_enabled(item_id(c.id), runs_on_linux(c.id));
                }
            }
        }
        for (_, cmds) in &tree {
            sync(ui, cmds);
        }
        self.say_bars(ui);
    }

    fn set_toolbar(&self, ui: &FrameUi) {
        let inv = ui.invoker();
        phai_ui::menu::set_tools(ui.hwnd, toolbar_of(), move |item: &String| {
            if let Some(id) = command_of(item) {
                FrameUi::begin_invoke::<Frame>(inv, move |f, ui| f.command(ui, id));
            }
        });
        // `PHAI_FRAME_ROWS=layout`: the Layout bar on a row of its own, as its grip dragged down (pictures)
        if let Ok(bands) = std::env::var("PHAI_FRAME_ROWS") {
            for b in bands.split(',').map(str::trim).filter(|b| !b.is_empty()) {
                phai_ui::menu::set_band_on_own_row(ui.hwnd, b, true);
            }
        }
    }

    /// The bars' buttons usable as things are: saving with a document, the Layout bar with controls chosen on a
    /// form, Stop while a program runs, Build while none is building.
    fn say_bars(&self, ui: &FrameUi) {
        let shown = self.docs.shown;
        let form = shown.is_some_and(|i| self.docs.list[i].form);
        let n = if form { self.surface.lock().design.selection().len() } else { 0 };
        let on = |id: i32, yes: bool| ui.set_item_enabled(item_id(id), yes);
        for id in [ID_SAVE, ID_SAVE_AS, ID_CLOSE, ID_UNDO, ID_REDO, ID_CUT, ID_COPY, ID_PASTE, ID_SELECT_ALL] {
            on(id, shown.is_some());
        }
        on(ID_SAVE_ALL, !self.docs.unsaved().is_empty());
        for (k, op) in FORMATS.iter().enumerate() {
            on(ID_FORMAT + k as i32, form && (n >= 2 || n == 1 && op.works_alone()));
        }
        on(ID_FRONT, form && n >= 1);
        on(ID_BACK, form && n >= 1);
        on(ID_TAB_ORDER, false);
        on(ID_STOP, self.running.is_some());
        let has = self.root.is_some();
        for id in [ID_BUILD, ID_RUN, ID_RUN_NODEBUG, ID_BUILD_ALL, ID_REBUILD, ID_REBUILD_ALL, ID_CLEAN, ID_CLEAN_ALL, ID_BUILD_PLATFORMS, ID_ANALYSE, ID_ANALYSE_ALL, ID_RUN_TESTS, ID_RUN_ALL_TESTS] {
            on(id, has && !self.building);
        }
        on(ID_CANCEL_BUILD, self.building);
        // not yet here: their own windows wait (HANDOFF)
        for id in [ID_NAV_BACK, ID_NAV_FORWARD, ID_PREVIEW, ID_THEME_TOGGLE, ID_LANG] {
            on(id, false);
        }
        let name = self.project_name().unwrap_or_else(|| t("Start").to_string());
        ui.set_item_text(item_id(ID_RUN), &name);
        let config = format!("{} · {}", if self.release { "Release" } else { "Debug" }, crate::cargo::PLATFORMS[self.platform].1);
        ui.status.set_part_text(2, &config);
    }

    /// The window's title: the document shown and the project, Studio's name last.
    fn say_title(&self, ui: &FrameUi) {
        let doc = self.docs.shown.map(|i| {
            let d = &self.docs.list[i];
            format!("{}{} - ", d.file_name(), if d.dirty { " *" } else { "" })
        });
        let project = self.project_name().map(|p| format!("{p} - ")).unwrap_or_default();
        ui.set_title(&format!("{}{project}{}", doc.unwrap_or_default(), crate::STUDIO_TITLE));
    }

    // --- Explorer ---

    fn fill_explorer(&mut self, ui: &FrameUi) {
        self.nodes.clear();
        ui.explorer.nodes_clear();
        let Some(root) = self.root.clone() else { return };
        let name = self.project_name().unwrap_or_default();
        let top = ui.explorer.nodes_add(&name);
        self.nodes.insert(top, root.clone());
        let (entries, left_out) = workspace::files(&root, workspace::FILES_MOST);
        // each entry under the last folder of the depth above it
        let mut parents: Vec<phai_ui::tree::Node> = vec![top];
        for e in &entries {
            parents.truncate(e.depth + 1);
            let under = *parents.last().unwrap_or(&top);
            let words = e.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let n = ui.explorer.nodes_add_under(under, &words);
            self.nodes.insert(n, e.path.clone());
            if e.folder {
                parents.push(n);
            }
        }
        if left_out > 0 {
            ui.explorer.nodes_add_under(top, &tf("... {0} more files not listed", &[&left_out]));
        }
        ui.explorer.expand(top);
        // the folder the first form is in opened too
        if let Some(src) = self.nodes.iter().find(|(_, p)| p.file_name().is_some_and(|n| n == "src") && p.parent() == Some(root.as_path())).map(|(n, _)| *n) {
            ui.explorer.expand(src);
        }
    }

    // --- documents ---

    /// The document shown told what the window holds of it: a code file's words, whether it has changes. Its form
    /// stays on the surface (only [`Frame::keep_shown`], as another is shown, moves it).
    fn sync_shown(&mut self, ui: &FrameUi) {
        let Some(d) = self.docs.shown.and_then(|i| self.docs.list.get_mut(i)) else { return };
        if d.form {
            d.dirty = self.surface.lock().design.dirty;
        } else {
            d.text = phai_editor::view::text(ui.code.hwnd());
            d.dirty = d.text != d.saved;
        }
    }

    /// What the window shows now kept in its document, as another is shown: a form's surface, a code file's words.
    fn keep_shown(&mut self, ui: &FrameUi) {
        let Some(i) = self.docs.shown else { return };
        let Some(d) = self.docs.list.get_mut(i) else { return };
        if d.form {
            let s = std::mem::replace(&mut *self.surface.lock(), Surface::new(FormFile::new("MainWindow"), None));
            d.dirty = s.design.dirty;
            d.surface = Some(s);
        } else {
            d.text = phai_editor::view::text(ui.code.hwnd());
            d.dirty = d.text != d.saved;
        }
    }

    /// Document `i` shown: its form on the surface, or its words in the editor; the tabs, Properties, the bars and
    /// the title as it is.
    fn show(&mut self, ui: &FrameUi, i: usize) {
        if self.docs.shown != Some(i) {
            self.keep_shown(ui);
        }
        let Some(d) = self.docs.list.get_mut(i) else { return };
        self.docs.shown = Some(i);
        if d.form {
            if let Some(s) = d.surface.take() {
                *self.surface.lock() = s;
            }
            ui.code.set_visible(false);
            ui.surface.set_visible(true);
        } else {
            // its own editor again when it was shown before (its undo, caret and scroll as they were left); made
            // from its words the first time, and kept in the document from then on
            let kept = d.editor.clone().is_some_and(|e| phai_ui::os::own::attach_owned(ui.code.hwnd(), e));
            if !kept {
                let path = d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                phai_editor::view::create_in(ui.code.hwnd(), &d.text, &path);
                let lang = d.path.as_deref().map(workspace::language_of).unwrap_or("text");
                phai_editor::view::set_language(ui.code.hwnd(), phai_editor::syntax::Language::named(lang));
                d.editor = phai_ui::os::own::owned(ui.code.hwnd());
            }
            self.code_version = phai_editor::view::version(ui.code.hwnd());
            ui.surface.set_visible(false);
            ui.code.set_visible(true);
            ui.code.focus();
        }
        ui.welcome.set_visible(false);
        self.panes.prop = None;
        self.refresh(ui);
    }

    /// The tabs, Properties, the status bar, the bars and the title as the documents are now.
    fn refresh(&mut self, ui: &FrameUi) {
        self.filling_tabs = true;
        let names = self.docs.tab_names();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        ui.docs.set_tabs(if names.is_empty() { &[] } else { &names });
        if let Some(i) = self.docs.shown {
            ui.docs.select_tab(i);
        }
        self.filling_tabs = false;
        let form = self.docs.shown.is_some_and(|i| self.docs.list[i].form);
        if form {
            let (rows, words) = {
                let s = self.surface.lock();
                (crate::design_props::rows(&s.design), status_words(&s))
            };
            self.panes.fill_props(Self::panes(ui), rows);
            self.say(ui, &words);
        } else {
            self.panes.fill_props(Self::panes(ui), Vec::new());
            if let Some(p) = self.docs.shown.and_then(|i| self.docs.list[i].path.clone()) {
                self.say(ui, &p.display().to_string());
            }
            if self.docs.shown.is_some() {
                let (l, c) = phai_editor::view::caret_position(ui.code.hwnd());
                ui.status.set_part_text(1, &tf("Ln {0}, Col {1}", &[&l, &c]));
            }
        }
        if self.docs.shown.is_none() {
            ui.surface.set_visible(false);
            ui.code.set_visible(false);
            ui.welcome.set_visible(true);
        }
        self.say_bars(ui);
        self.say_title(ui);
        self.errors_open_changed();
    }

    // --- the bottom panel ---

    /// Bottom tab `k` shown (0 Error List, 1 Output, 2 Find Results), the panel too when it was hidden.
    fn show_bottom(&mut self, ui: &FrameUi, k: usize) {
        if !self.panes_on[3] {
            self.toggle_pane(ui, 3);
        }
        ui.bottom_tabs.select_tab(k);
    }

    /// The Error List filled again from the diagnostics kept.
    fn fill_errors(&self) {
        if let Some(h) = self.errors_ui {
            crate::error_list_ui::ErrorListUi::with(h, |eui| error_list::fill(eui, &self.errors));
        }
    }

    /// The documents open told to the Error List (its Current Document and Open Documents), filled again only
    /// when they changed and it shows less than everything.
    fn errors_open_changed(&self) {
        let mut open: Vec<PathBuf> = self.docs.shown.and_then(|i| self.docs.list[i].path.clone()).into_iter().collect();
        open.extend(self.docs.list.iter().enumerate().filter(|(i, _)| Some(*i) != self.docs.shown).filter_map(|(_, d)| d.path.clone()));
        let refill = {
            let mut e = self.errors.borrow_mut();
            if e.open == open {
                false
            } else {
                e.open = open;
                !e.list.is_empty()
            }
        };
        if refill {
            self.fill_errors();
        }
    }

    /// File `path` opened (or shown, when it is open already): a form in the designer, any other file in the editor.
    pub fn open_path(&mut self, ui: &FrameUi, path: &Path) {
        if let Some(i) = self.docs.find(path) {
            self.show(ui, i);
            return;
        }
        let doc = if workspace::is_form(path) { Doc::form(path) } else { Doc::code(path) };
        match doc {
            Ok(d) => {
                self.docs.list.push(d);
                let i = self.docs.list.len() - 1;
                self.show(ui, i);
                remember_recent(path);
            }
            Err(e) => ui.alert(&e),
        }
    }

    /// The project at `given` opened in the window: Explorer lists it, its first form opens.
    pub fn open_project(&mut self, ui: &FrameUi, given: &Path) {
        if !self.close_all(ui) {
            return;
        }
        let root = workspace::project_root(given);
        remember_recent_project(&root);
        self.root = Some(root.clone());
        *ROOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(root.clone());
        self.fill_explorer(ui);
        if let Some(f) = workspace::first_file(&root) {
            self.open_path(ui, &f);
        }
        self.set_menus(ui);
        self.refresh(ui);
    }

    /// Document `i` saved (a new form: its name asked); false when it was not (cancelled, or it could not be).
    fn save(&mut self, ui: &FrameUi, i: usize, choose: bool) -> bool {
        let shown = self.docs.shown == Some(i);
        if shown {
            self.sync_shown(ui);
        }
        let Some(d) = self.docs.list.get(i) else { return false };
        let path = match (&d.path, choose) {
            (Some(p), false) => p.clone(),
            _ => {
                let filter = if d.form { "Phai form (*.phf)|*.phf" } else { "All files (*.*)|*.*" };
                match ui.save_file(filter, &d.file_name()) {
                    Some(p) => p,
                    None => return false,
                }
            }
        };
        let d = &mut self.docs.list[i];
        let done = if d.form && shown {
            self.surface.lock().save(Some(path.clone())).map(|wrote| wrote.len())
        } else if d.form {
            let s = d.surface.as_mut().expect("a form's surface is kept while not shown");
            s.save(Some(path.clone())).map(|wrote| wrote.len())
        } else {
            std::fs::write(&path, d.to_disk().as_bytes()).map(|_| 1).map_err(|e| format!("{}: {e}", path.display()))
        };
        match done {
            Ok(_) => {
                d.path = Some(path.clone());
                d.saved = d.text.clone();
                d.dirty = false;
                d.stamp = workspace::stamp(&path);
                if shown {
                    self.after_design(ui);
                }
                self.say(ui, &tf("Saved {0}", &[&path.file_name().unwrap_or_default().to_string_lossy()]));
                true
            }
            Err(e) => {
                ui.alert(&tf("{0} cannot be saved", &[&e]));
                false
            }
        }
    }

    /// The documents with changes not saved: asked once for all of them (Yes saves each, No leaves them, Cancel
    /// keeps the window as it is). True when the window may go on.
    fn may_leave(&mut self, ui: &FrameUi, which: &[usize]) -> bool {
        self.sync_shown(ui);
        let unsaved: Vec<usize> = which.iter().copied().filter(|i| self.docs.list.get(*i).is_some_and(|d| d.dirty)).collect();
        if unsaved.is_empty() {
            return true;
        }
        let names: Vec<String> = unsaved.iter().map(|i| self.docs.list[*i].file_name()).collect();
        let shown = if names.len() > 10 { format!("{}\n... {}", names[..10].join("\n"), tf("{0} more", &[&(names.len() - 10)])) } else { names.join("\n") };
        match ui.message_box(&format!("{}\n\n{shown}", t("Save changes to the following items?")), crate::STUDIO_TITLE, MessageBoxButtons::YesNoCancel, MessageBoxIcon::Question) {
            DialogResult::Yes => unsaved.into_iter().all(|i| self.save(ui, i, false)),
            DialogResult::No => true,
            _ => false,
        }
    }

    /// Document `i` closed, asked first when it has changes.
    fn close_doc(&mut self, ui: &FrameUi, i: usize) {
        if !self.may_leave(ui, &[i]) {
            return;
        }
        let was = self.docs.shown;
        // what is shown is kept in its document (may_leave did): the one shown next comes from its own
        self.docs.shown = None;
        self.docs.list.remove(i);
        let next = match was {
            _ if self.docs.list.is_empty() => None,
            Some(s) if s > i => Some(s - 1),
            Some(s) => Some(s.min(self.docs.list.len() - 1)),
            None => None,
        };
        match next {
            Some(n) => self.show(ui, n),
            None => self.refresh(ui),
        }
    }

    /// Every document closed (a project opened in its place, the window closing); false when cancelled.
    fn close_all(&mut self, ui: &FrameUi) -> bool {
        let all: Vec<usize> = (0..self.docs.list.len()).collect();
        if !self.may_leave(ui, &all) {
            return false;
        }
        self.docs = Docs::default();
        self.refresh(ui);
        true
    }

    /// Files changed on disk while open: read again when they have no changes here; asked when they have.
    fn files_changed_outside(&mut self, ui: &FrameUi) {
        for i in self.docs.changed_on_disk() {
            let Some(path) = self.docs.list[i].path.clone() else { continue };
            if !path.exists() {
                // gone: kept open with its words, marked as changed so Save writes it again
                self.docs.list[i].stamp = None;
                self.docs.list[i].dirty = true;
                self.say(ui, &tf("{0} was deleted outside Phai Studio; Save writes it again", &[&path.display()]));
                continue;
            }
            if self.docs.shown == Some(i) {
                self.sync_shown(ui);
            }
            let reload = !self.docs.list[i].dirty || ui.message_box(&tf("{0} changed outside Phai Studio. Read it again and lose the changes made here?", &[&path.display()]), crate::STUDIO_TITLE, MessageBoxButtons::YesNo, MessageBoxIcon::Question) == DialogResult::Yes;
            if reload {
                let again = if self.docs.list[i].form { Doc::form(&path) } else { Doc::code(&path) };
                match again {
                    Ok(mut d) => {
                        // a code file keeps its editor: what it read is one step to undo
                        d.keep_editor(self.docs.list[i].editor.take());
                        self.docs.list[i] = d;
                        if self.docs.shown == Some(i) {
                            self.docs.shown = None;
                            self.show(ui, i);
                        }
                        self.say(ui, &tf("{0} was read again: it changed outside Phai Studio", &[&path.file_name().unwrap_or_default().to_string_lossy()]));
                    }
                    Err(e) => self.say(ui, &e),
                }
            } else {
                // kept as it is here: not asked again until the file changes again
                self.docs.list[i].stamp = workspace::stamp(&path);
            }
        }
    }

    // --- building and running ---

    /// Build (or Rebuild, Clean, Analyse, Test) the project, on its own thread; then run it when `then`.
    fn build(&mut self, ui: &FrameUi, job: crate::cargo::Job, whole: bool, then: After) {
        if self.building {
            return;
        }
        let Some(root) = self.root.clone() else {
            ui.alert(t("Open a project first - or make one with New project."));
            return;
        };
        // saved first, unless Tools > Options says not to
        if crate::host::setting("save_before_build").as_deref() != Some("0") {
            let all: Vec<usize> = self.docs.unsaved();
            for i in all {
                if self.docs.list[i].path.is_some() && !self.save(ui, i, false) {
                    return;
                }
            }
        }
        let dir = if whole { crate::cargo::workspace_of(&root.join("Cargo.toml")).unwrap_or(root.clone()) } else { root.clone() };
        if crate::cargo::package_name(&dir).is_none() && !dir.join("Cargo.toml").is_file() {
            ui.alert(t("This form is not in a Cargo project - make one with New project."));
            return;
        }
        let (key, name, triple) = crate::cargo::PLATFORMS[self.platform];
        self.lines.borrow_mut().clear_source(output::OUT_BUILD);
        // the last build's errors gone as this one begins (Build for All Platforms: each platform's own)
        self.errors.borrow_mut().list.clear();
        self.fill_errors();
        // another computer's target not added: said, not downloaded (adding it is the person's choice)
        if let Some(tr) = triple {
            if crate::cargo::target_installed(tr) == Some(false) {
                self.out(&tf("Rust's library for {0} is not on this computer. In a terminal: rustup target add {0}", &[&tr]));
                self.say(ui, &tf("Not built for {0}", &[&name]));
                self.all_next(ui, false);
                return;
            }
        }
        // every form's code as this Studio writes it, before cargo reads it
        if job != crate::cargo::Job::Clean {
            let fresh = crate::gen::refresh(&dir);
            if !fresh.written.is_empty() {
                self.out(&tf("{0} forms' code written again as this Phai Studio writes it", &[&fresh.written.len()]));
            }
            for (p, e) in &fresh.failed {
                self.out(&format!("{}: {e}", p.display()));
            }
        }
        if then == After::Run {
            self.stop(ui);
        }
        self.building = true;
        self.say(ui, match job {
            crate::cargo::Job::Clean => t("Cleaning..."),
            crate::cargo::Job::Analyse => t("Running code analysis..."),
            crate::cargo::Job::Test => t("Running tests..."),
            _ => t("Building..."),
        });
        if !self.panes_on[3] {
            self.toggle_pane(ui, 3);
        }
        let _ = key;
        let inv = ui.invoker();
        let sink: crate::cargo::Sink = std::sync::Arc::new(move |r: crate::cargo::Report| {
            FrameUi::begin_invoke::<Frame>(inv, move |f, ui| f.report(ui, r));
        });
        crate::cargo::run_job_to(sink, dir, job, whole, then == After::Run, self.release, triple);
        self.say_bars(ui);
    }

    /// A line of the build (or the program run), or its end.
    fn report(&mut self, ui: &FrameUi, r: crate::cargo::Report) {
        match r {
            crate::cargo::Report::Line(l) => self.out(&l),
            crate::cargo::Report::Done(out) => self.build_done(ui, *out),
        }
    }

    fn build_done(&mut self, ui: &FrameUi, out: crate::cargo::Outcome) {
        self.building = false;
        if out.no_cargo {
            self.out(t("Building needs Rust, and it is not on this computer: rustup.rs installs it."));
            self.say(ui, t("Rust is not installed"));
            self.all_next(ui, false);
            self.say_bars(ui);
            return;
        }
        if let Some(e) = &out.cargo_error {
            self.out(e);
        }
        for d in &out.diagnostics {
            let at = d.file.as_ref().map(|f| format!("{}:{}:{}: ", f.display(), d.line, d.column)).unwrap_or_default();
            self.out(&format!("{at}{}: {}", if d.error { "error" } else { "warning" }, d.message));
        }
        let errors = out.diagnostics.iter().filter(|d| d.error).count();
        let warnings = out.diagnostics.len() - errors;
        // the Error List: what this build found; forward when it found something (unless Options says not to)
        self.errors.borrow_mut().list = out.diagnostics.clone();
        self.fill_errors();
        if !out.diagnostics.is_empty() && crate::host::setting("errors_forward").as_deref() != Some("0") {
            self.show_bottom(ui, 0);
        }
        let said = match (out.job, out.ok) {
            (crate::cargo::Job::Clean, true) => t("Clean succeeded"),
            (crate::cargo::Job::Clean, false) => t("Clean failed"),
            (crate::cargo::Job::Analyse, true) => t("Code analysis succeeded"),
            (crate::cargo::Job::Analyse, false) => t("Code analysis failed"),
            (_, true) => t("Build succeeded"),
            (_, false) => t("Build failed"),
        };
        self.out(&format!("{said} ({:.1} s)", out.seconds));
        let (_, name, triple) = crate::cargo::PLATFORMS[self.platform];
        if out.ok {
            if let Some(exe) = &out.executable {
                self.all_built.push(format!("{name}: {}", exe.display()));
            }
        }
        if self.all_next(ui, out.ok) {
            return;
        }
        if out.ok {
            self.say(ui, &tf("Built in {0} s - {1} warnings", &[&format!("{:.1}", out.seconds), &warnings]));
            if out.then_run {
                match (out.executable.clone(), triple) {
                    (Some(exe), None) => match crate::cargo::run_to(&exe, self.sink(ui)) {
                        Ok(child) => {
                            crate::host::tie_to_studio(&child);
                            self.running = Some(child);
                            self.say(ui, &tf("Running {0}", &[&exe.file_name().unwrap_or_default().to_string_lossy()]));
                        }
                        Err(e) => self.say(ui, &e.to_string()),
                    },
                    (Some(exe), Some(_)) => {
                        self.out(&tf("Built for {0}: {1}", &[&name, &exe.display()]));
                        self.out(t("Copy it to a computer of that kind and run it there."));
                    }
                    (None, _) => self.say(ui, t("The project has no program to run")),
                }
            }
        } else {
            self.say(ui, &tf("Build failed - {0} errors, {1} warnings", &[&errors.max(1), &warnings]));
        }
        self.say_bars(ui);
    }

    /// Where the program run's lines go: Output, by the window's thread.
    fn sink(&self, ui: &FrameUi) -> crate::cargo::Sink {
        let inv = ui.invoker();
        std::sync::Arc::new(move |r: crate::cargo::Report| {
            FrameUi::begin_invoke::<Frame>(inv, move |f, ui| f.report(ui, r));
        })
    }

    /// Build for All Platforms: one build ended (`ok`), the next begun. True when the next has begun.
    fn all_next(&mut self, ui: &FrameUi, ok: bool) -> bool {
        let Some(from) = self.all_from else { return false };
        if !self.all_left.is_empty() {
            self.platform = self.all_left.remove(0);
            if !ok {
                self.all_built.push(tf("not built: {0}", &[&crate::cargo::PLATFORMS[(self.platform + crate::cargo::PLATFORMS.len() - 1) % crate::cargo::PLATFORMS.len()].1]));
            }
            self.build(ui, crate::cargo::Job::Build, false, After::Nothing);
            if self.building {
                return true;
            }
            return self.all_from.is_none();
        }
        if !ok {
            self.all_built.push(tf("not built: {0}", &[&crate::cargo::PLATFORMS[self.platform].1]));
        }
        self.all_from = None;
        self.platform = from;
        self.out(t("Build for All Platforms:"));
        for l in std::mem::take(&mut self.all_built) {
            self.out(&format!("  {l}"));
        }
        self.set_menus(ui);
        self.say_bars(ui);
        false
    }

    fn stop(&mut self, ui: &FrameUi) {
        if let Some(mut c) = self.running.take() {
            crate::host::end_tree(c.id());
            let _ = c.kill();
            let _ = c.wait();
            self.say(ui, t("Stopped"));
        }
    }

    // --- panes ---

    /// Pane `k` (Toolbox, Explorer, Properties, Output) shown or hidden: its split's side folded away.
    fn toggle_pane(&mut self, ui: &FrameUi, k: usize) {
        self.panes_on[k] = !self.panes_on[k];
        let [tb, ex, pr, out] = self.panes_on;
        ui.outer.set_panel1_collapsed(!tb);
        ui.side.set_panel1_collapsed(!ex && pr);
        ui.side.set_panel2_collapsed(!pr && ex);
        ui.main.set_panel2_collapsed(!ex && !pr);
        ui.center.set_panel2_collapsed(!out);
        self.set_menus(ui);
    }

    // --- the commands ---

    /// Command `id` of the menus, the bars or a key, as Windows' IDE runs it (ide.rs `command`).
    pub fn command(&mut self, ui: &FrameUi, id: i32) {
        let shown = self.docs.shown;
        let form = shown.is_some_and(|i| self.docs.list[i].form);
        let code = ui.code.hwnd();
        match id {
            ID_NEW => {
                self.docs.list.push(Doc::new_form("MainWindow"));
                let i = self.docs.list.len() - 1;
                self.show(ui, i);
            }
            ID_OPEN => {
                if let Some(p) = ui.open_file("Phai form (*.phf)|*.phf|Rust (*.rs)|*.rs|All files (*.*)|*.*") {
                    self.open_path(ui, &p);
                }
            }
            ID_OPEN_PROJECT => {
                if let Some(p) = ui.choose_folder() {
                    self.open_project(ui, &p);
                }
            }
            k if (ID_RECENT..ID_RECENT + 9).contains(&k) => {
                if let Some(p) = crate::recent_files_pub().get((k - ID_RECENT) as usize).cloned() {
                    self.open_path(ui, &p);
                }
            }
            k if (ID_RECENT_PROJECT..ID_RECENT_PROJECT + 9).contains(&k) => {
                if let Some(p) = recent_projects().get((k - ID_RECENT_PROJECT) as usize).cloned() {
                    self.open_project(ui, &p);
                }
            }
            ID_NEW_PROJECT => {
                let (_, w) = crate::new_project_ui::NewProjectUi::show_dialog_for(ui.hwnd, crate::new_project::NewProject::alone());
                if let Some(form) = w.and_then(|w| w.made) {
                    self.open_project(ui, &form);
                    self.open_path(ui, &form);
                }
            }
            ID_START_WINDOW => {
                let again = crate::host::setting("start_window").is_none_or(|v| v != "0");
                let (_, w) = crate::start_window_ui::StartWindowUi::show_dialog_for(ui.hwnd, crate::start_window::StartWindow::new(crate::recent_files_pub(), again));
                if let Some(w) = &w {
                    crate::host::remember_setting("start_window", if w.show_again { "1" } else { "0" });
                }
                match w.and_then(|w| w.choice) {
                    Some(crate::start_window::Choice::Recent(p)) => self.open_given(ui, &p),
                    Some(crate::start_window::Choice::OpenFile) => self.command(ui, ID_OPEN),
                    Some(crate::start_window::Choice::NewProject) => self.command(ui, ID_NEW_PROJECT),
                    Some(crate::start_window::Choice::Options) => self.command(ui, ID_OPTIONS),
                    Some(crate::start_window::Choice::About) => self.command(ui, ID_ABOUT),
                    Some(crate::start_window::Choice::Clone) => self.say(ui, t("Clone a repository comes to this system with Git's own window; until then: git clone in a terminal, then Open Project.")),
                    _ => {}
                }
            }
            ID_CLOSE => {
                if let Some(i) = shown {
                    self.close_doc(ui, i);
                }
            }
            ID_CLOSE_PROJECT => {
                if self.close_all(ui) {
                    self.root = None;
                    self.fill_explorer(ui);
                    self.set_menus(ui);
                    self.refresh(ui);
                }
            }
            ID_SAVE | ID_SAVE_AS => {
                if let Some(i) = shown {
                    self.save(ui, i, id == ID_SAVE_AS);
                    self.refresh(ui);
                }
            }
            ID_SAVE_ALL => {
                self.sync_shown(ui);
                for i in self.docs.unsaved() {
                    if !self.save(ui, i, false) {
                        break;
                    }
                }
                self.refresh(ui);
            }
            ID_EXIT => ui.close(),
            ID_UNDO | ID_REDO if form => {
                let mut s = self.surface.lock();
                if id == ID_UNDO {
                    s.design.undo();
                } else {
                    s.design.redo();
                }
                drop(s);
                self.after_design(ui);
            }
            ID_UNDO | ID_REDO => phai_editor::view::undo_redo(code, id == ID_UNDO),
            ID_CUT | ID_COPY | ID_PASTE if form => {
                let vk = match id {
                    ID_CUT => 0x58,
                    ID_COPY => 0x43,
                    _ => 0x56,
                };
                self.design_key(ui, vk, true, false);
            }
            ID_CUT | ID_COPY => {
                let words = phai_editor::view::selected_text(code);
                crate::host::set_clipboard_text(&words);
                if id == ID_CUT {
                    phai_editor::view::insert_text(code, "");
                }
            }
            ID_PASTE => phai_editor::view::insert_text(code, &crate::host::clipboard_text()),
            ID_DELETE if form => {
                self.surface.lock().design.delete_selected();
                self.after_design(ui);
            }
            ID_SELECT_ALL if form => {
                self.surface.lock().design.select_all();
                self.after_design(ui);
            }
            ID_SELECT_ALL => ui.code.select(0, usize::MAX),
            ID_COMMENT => {
                let line = phai_editor::view::selected_text(code);
                let commented = line.lines().filter(|l| !l.trim().is_empty()).all(|l| l.trim_start().starts_with("//"));
                phai_editor::view::set_comment(code, !commented);
            }
            ID_UPPER | ID_LOWER => phai_editor::view::change_case(code, id == ID_UPPER),
            ID_GO_TO_LINE => {
                if let Some(n) = ui.prompt(t("Go to Line..."), "").and_then(|s| s.trim().parse::<usize>().ok()) {
                    phai_editor::view::go_to(code, n, 1);
                }
            }
            ID_SWITCHER => {
                if let (Some(i), n) = (shown, self.docs.list.len()) {
                    self.show(ui, (i + 1) % n);
                }
            }
            ID_SEARCH => {
                // the commands of the menus first, then the Options pages and the project's files, as Windows' IDE
                let mut all = self.found_commands();
                let files = self.root.as_deref().map(|r| (r.to_path_buf(), crate::search::files_under(r, crate::search::FILES_MOST)));
                all.extend(crate::search::pages_and_files(files.as_ref().map(|(r, f)| (r.as_path(), f.clone()))));
                let (_, s) = crate::search_ui::SearchUi::show_dialog_for(ui.hwnd, crate::search::Search::alone(all, ""));
                match s.and_then(|s| s.chosen) {
                    Some(crate::search::Target::File(path)) => self.open_path(ui, &path),
                    Some(crate::search::Target::Command(id)) => self.command(ui, id),
                    Some(crate::search::Target::Options(_)) => self.command(ui, ID_OPTIONS),
                    None => {}
                }
            }
            ID_VIEW_CODE => {
                // a form's own code beside it (main_window.phf: main_window.rs)
                if let Some(p) = shown.and_then(|i| self.docs.list[i].path.clone()).filter(|p| workspace::is_form(p)) {
                    self.open_path(ui, &p.with_extension("rs"));
                }
            }
            ID_VIEW_DESIGNER => {
                if let Some(p) = shown.and_then(|i| self.docs.list[i].path.clone()).filter(|p| !workspace::is_form(p)) {
                    let form = p.with_extension("phf");
                    if form.is_file() {
                        self.open_path(ui, &form);
                    }
                }
            }
            ID_VIEW_TOOLBOX => self.toggle_pane(ui, 0),
            ID_VIEW_EXPLORER => self.toggle_pane(ui, 1),
            ID_VIEW_PROPS => self.toggle_pane(ui, 2),
            ID_VIEW_OUTPUT => self.toggle_pane(ui, 3),
            ID_ERROR_LIST => self.show_bottom(ui, 0),
            ID_SHOW_OUTPUT => self.show_bottom(ui, 1),
            ID_NEXT_ERROR | ID_PREV_ERROR => self.step_error(ui, id == ID_NEXT_ERROR),
            ID_FIND_IN_FILES => {
                // the words chosen in the editor (one line of them) to look for, as Windows' IDE starts it
                let chosen = if form { String::new() } else { phai_editor::view::selected_text(code) };
                self.find_in_files(ui, Some(chosen).filter(|w| !w.is_empty() && !w.contains('\n')), false);
            }
            ID_THAI | ID_ENGLISH => {
                crate::host::remember_setting("thai", if id == ID_THAI { "1" } else { "0" });
                phai_ui::text::set_thai(id == ID_THAI);
                ui.relabel();
                self.set_menus(ui);
                self.set_toolbar(ui);
                self.panes.fill_tools(Self::panes(ui));
                self.refresh(ui);
            }
            k if (ID_FORMAT..ID_FORMAT + FORMATS.len() as i32).contains(&k) && form => {
                let op = FORMATS[(k - ID_FORMAT) as usize];
                if self.surface.lock().design.format(op) {
                    self.after_design(ui);
                }
            }
            ID_FRONT | ID_BACK if form => {
                if self.surface.lock().design.restack(id == ID_FRONT) {
                    self.after_design(ui);
                }
            }
            ID_LOCK => {
                {
                    let mut s = self.surface.lock();
                    s.design.locked = !s.design.locked;
                }
                self.set_menus(ui);
            }
            ID_BUILD => self.build(ui, crate::cargo::Job::Build, false, After::Nothing),
            ID_BUILD_ALL => self.build(ui, crate::cargo::Job::Build, true, After::Nothing),
            ID_REBUILD => self.build(ui, crate::cargo::Job::Rebuild, false, After::Nothing),
            ID_REBUILD_ALL => self.build(ui, crate::cargo::Job::Rebuild, true, After::Nothing),
            ID_CLEAN => self.build(ui, crate::cargo::Job::Clean, false, After::Nothing),
            ID_CLEAN_ALL => self.build(ui, crate::cargo::Job::Clean, true, After::Nothing),
            ID_ANALYSE => self.build(ui, crate::cargo::Job::Analyse, false, After::Nothing),
            ID_ANALYSE_ALL => self.build(ui, crate::cargo::Job::Analyse, true, After::Nothing),
            ID_RUN_TESTS => self.build(ui, crate::cargo::Job::Test, false, After::Nothing),
            ID_RUN_ALL_TESTS => self.build(ui, crate::cargo::Job::Test, true, After::Nothing),
            ID_RUN | ID_RUN_NODEBUG => self.build(ui, crate::cargo::Job::Build, false, After::Run),
            ID_RESTART => {
                self.stop(ui);
                self.build(ui, crate::cargo::Job::Build, false, After::Run);
            }
            ID_STOP => self.stop(ui),
            ID_CANCEL_BUILD => {
                crate::cargo::cancel();
            }
            ID_DEBUG | ID_RELEASE => {
                self.release = id == ID_RELEASE;
                self.set_menus(ui);
                self.say_bars(ui);
            }
            k if (ID_PLATFORM..ID_PLATFORM + crate::cargo::PLATFORMS.len() as i32).contains(&k) => {
                self.platform = (k - ID_PLATFORM) as usize;
                crate::host::remember_setting("platform", crate::cargo::PLATFORMS[self.platform].0);
                self.set_menus(ui);
                self.say_bars(ui);
            }
            ID_BUILD_PLATFORMS => {
                if self.building {
                    return;
                }
                self.all_from = Some(self.platform);
                self.all_left = (1..crate::cargo::PLATFORMS.len()).collect();
                self.all_built.clear();
                self.platform = 0;
                self.build(ui, crate::cargo::Job::Build, false, After::Nothing);
            }
            ID_MANAGE_CRATES => {
                if let Some(root) = self.root.clone() {
                    crate::crates_ui::CratesUi::show_dialog(ui.hwnd, crate::crates::Crates::new(&root, crate::cargo::find_cargo()));
                }
            }
            ID_GIT_CHANGES => {
                let from = self.root.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                match crate::git_changes::repository_of(&from) {
                    Some(repo) => {
                        crate::git_changes_ui::GitChangesUi::show_dialog(ui.hwnd, crate::git_changes::GitChanges::new(repo));
                    }
                    None => self.say(ui, &tf("{0} is not in a Git repository (or Git is not installed on this computer).", &[&from.display()])),
                }
            }
            ID_KEYMAP => {
                let mut all = self.found_commands();
                all.retain(|f| !matches!(f.target, crate::search::Target::Command(id) if id == ID_KEYMAP));
                crate::keymap_ui::KeymapUi::show_dialog(ui.hwnd, crate::keymap::Keymap::new(all));
                self.set_menus(ui);
            }
            ID_OPTIONS => {
                let mut now = crate::options::Values::load(crate::host::setting);
                now.thai = phai_ui::text::is_thai();
                let (_, o) = crate::options_ui::OptionsUi::show_dialog_for(ui.hwnd, crate::options::Options::new(now, 0));
                if let Some(v) = o.and_then(|o| o.chosen) {
                    for (name, value) in v.pairs(crate::host::setting("exceptions").as_deref()) {
                        crate::host::remember_setting(name, &value);
                    }
                }
            }
            ID_ABOUT => {
                crate::about_ui::AboutUi::show_dialog(ui.hwnd, crate::about::About::default());
            }
            ID_HELP_STUDIO => {
                crate::host::open(&format!("{}/guide/", crate::SITE));
            }
            ID_HELP_RUST => {
                crate::host::open("https://doc.rust-lang.org/book/");
            }
            ID_HELP_ERRORS => {
                crate::host::open("https://doc.rust-lang.org/error_codes/error-index.html");
            }
            _ => self.say(ui, t("This command is not in Phai Studio on this system yet.")),
        }
    }

    /// F8 and Shift+F8: the next (or last) row of the Error List that names a file, chosen and opened at its line
    /// (ide.rs `step_diagnostic`).
    fn step_error(&mut self, ui: &FrameUi, forward: bool) {
        let Some(h) = self.errors_ui else { return };
        let at = crate::error_list_ui::ErrorListUi::with(h, |eui| eui.rows.selected_index()).flatten();
        let next = error_list::step(&self.errors.borrow(), at, forward);
        let Some(row) = next else {
            self.say(ui, t("No errors or warnings"));
            return;
        };
        self.show_bottom(ui, 0);
        crate::error_list_ui::ErrorListUi::with(h, |eui| {
            eui.rows.select(row);
            eui.rows.ensure_visible(row);
        });
        if let Some(d) = self.errors.borrow().at(row).cloned() {
            if let Some(f) = d.file.filter(|f| f.is_file()) {
                output_open(&f, d.line, d.column);
            }
        }
    }

    /// Find in Files: the Find Results tab shown, its box given the keyboard (with `words` in it, when given);
    /// `now`: looked for at once.
    fn find_in_files(&mut self, ui: &FrameUi, words: Option<String>, now: bool) {
        let Some(h) = self.found_ui else { return };
        self.show_bottom(ui, 2);
        crate::find_results_ui::FindResultsUi::with(h, |fui| {
            if let Some(w) = &words {
                fui.what.set_text(w);
            }
            fui.what.focus();
            fui.what.select(0, usize::MAX);
        });
        if now {
            let inv = phai_ui::invoke::Invoker::new(h);
            crate::find_results_ui::FindResultsUi::begin_invoke::<crate::find_results::FindResults>(inv, |f, fui| f.begin(fui));
        }
    }

    /// The menus' commands as Search and Keyboard Shortcuts list them: each its name, where it is, its keys; the
    /// recent files and projects left out (they change), as Windows' IDE leaves them.
    fn found_commands(&self) -> Vec<crate::search::Found> {
        let tree = menu_tree(&MenuState { project: self.project_name(), ..MenuState::default() });
        all_commands(&tree)
            .into_iter()
            .filter(|(id, _, _)| !(ID_RECENT..ID_RECENT + 9).contains(id) && !(ID_RECENT_PROJECT..ID_RECENT_PROJECT + 9).contains(id))
            .map(|(id, path, keys)| {
                let (place, name) = path.rsplit_once(" > ").map(|(p, n)| (p.to_string(), n.to_string())).unwrap_or((String::new(), path.clone()));
                crate::search::Found { name, place, keys, target: crate::search::Target::Command(id) }
            })
            .collect()
    }

    /// A key on the design surface from a menu (Cut, Copy, Paste): the clipboard's words through the host.
    fn design_key(&mut self, ui: &FrameUi, vk: u16, ctrl: bool, shift: bool) {
        let did = self.surface.lock().key(vk, ctrl, shift);
        if let Some(words) = did.copy {
            crate::host::set_clipboard_text(&words);
        }
        if did.paste {
            let words = crate::host::clipboard_text();
            let took = self.surface.lock().paste(&words).took;
            if !took {
                ui.said.set_text(t("The clipboard holds no controls."));
            }
        }
        self.after_design(ui);
    }

    /// After the surface changed: its document marked, Properties, the tabs and the bars again.
    fn after_design(&mut self, ui: &FrameUi) {
        let dirty = {
            let mut s = self.surface.lock();
            s.take_changed();
            s.design.dirty
        };
        if let Some(d) = self.docs.shown.and_then(|i| self.docs.list.get_mut(i)).filter(|d| d.form) {
            d.dirty = dirty;
        }
        self.refresh(ui);
    }

    /// What the start window chose, or the command line named: a project (a folder, `.phj`, Cargo.toml) or a file.
    pub fn open_given(&mut self, ui: &FrameUi, p: &Path) {
        let project_like = p.is_dir() || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("phj")) || p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("cargo.toml"));
        if project_like {
            self.open_project(ui, p);
        } else {
            if self.root.is_none() {
                let root = workspace::project_root(p);
                self.root = Some(root.clone());
                *ROOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(root);
                self.fill_explorer(ui);
                self.set_menus(ui);
            }
            self.open_path(ui, p);
        }
    }
}

/// The projects opened lately, newest first, those still there (the IDE's list on Windows).
fn recent_projects() -> Vec<PathBuf> {
    crate::host::setting("recent_projects").unwrap_or_default().split('|').filter(|s| !s.is_empty()).map(PathBuf::from).filter(|p| p.is_dir()).take(9).collect()
}

fn remember_recent_project(root: &Path) {
    let mut list = recent_projects();
    list.retain(|p| !workspace::same_file(p, root));
    list.insert(0, root.to_path_buf());
    list.truncate(9);
    crate::host::remember_setting("recent_projects", &list.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("|"));
}

/// A file opened: first on File > Recent Files and the start window's list.
fn remember_recent(path: &Path) {
    let Some(dir) = crate::host::settings_dir() else { return };
    let file = dir.join("recent.txt");
    let mut list: Vec<String> = std::fs::read_to_string(&file).unwrap_or_default().lines().filter(|l| !l.is_empty() && Path::new(l) != path).map(str::to_string).collect();
    list.insert(0, path.display().to_string());
    list.truncate(50);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&file, list.join("\n") + "\n");
}

impl FrameEvents for Frame {
    fn loaded(&mut self, ui: &FrameUi) {
        // the menus and the bars before the window is laid out: the menu bar takes its room over the controls
        self.platform = crate::cargo::platform_of(&crate::host::setting("platform").unwrap_or_default());
        self.set_menus(ui);
        self.set_toolbar(ui);
        ui.status.set_parts(&STATUS_PARTS);
        // the design surface in its text area, drawn, pressed and dragged by design_surface.rs
        phai_ui::os::own::attach(ui.surface.hwnd(), Box::new(self.surface.clone()));
        // Output in the bottom panel, its lines this window's
        let mut out = output::Output::new(self.lines.clone());
        out.open = Some(output_open);
        out.bases = Some(output_bases);
        crate::output_ui::OutputUi::create_in(ui.bottom.hwnd(), 0, out);
        // the Error List beside it, the build's diagnostics this window's
        let mut list = ErrorList::new(self.errors.clone());
        list.open = Some(output_open);
        self.errors_ui = Some(crate::error_list_ui::ErrorListUi::create_in(ui.errors_pane.hwnd(), 0, list));
        // Find Results beside them: Find in Files looks in this window's project
        let mut found = crate::find_results::FindResults::new(self.root.clone());
        found.open = Some(output_open);
        found.root_of = Some(frame_root);
        self.found_ui = Some(crate::find_results_ui::FindResultsUi::create_in(ui.found_pane.hwnd(), 0, found));
        ui.bottom_tabs.select_tab(1);
        // a tab's ×: that document closed (asked first when it has changes)
        let inv = ui.invoker();
        let docs = ui.docs;
        phai_ui::form::on(ui.docs.hwnd(), "tabclose", move || {
            if let Some(i) = docs.closing_tab() {
                FrameUi::begin_invoke::<Frame>(inv, move |f, ui| f.close_doc(ui, i));
            }
        });
        // the + after the tabs: a new form, as File > New
        phai_ui::form::on(ui.docs.hwnd(), "tabnew", move || {
            FrameUi::begin_invoke::<Frame>(inv, |f, ui| f.command(ui, ID_NEW));
        });
        self.panes.fill_tools(Self::panes(ui));
    }

    fn shown(&mut self, ui: &FrameUi) {
        if let Some(root) = self.root.clone() {
            remember_recent_project(&root);
            *ROOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(root);
            self.fill_explorer(ui);
        }
        for p in std::mem::take(&mut self.open_first) {
            self.open_path(ui, &p);
        }
        self.set_menus(ui);
        self.refresh(ui);
        // nothing named: the start window over the main window, as Windows' IDE (unless its tick was taken away)
        let start = crate::host::setting("start_window").is_none_or(|v| v != "0");
        if self.root.is_none() && self.docs.list.is_empty() && start && std::env::var_os("PHAI_PICTURE").is_none() {
            let inv = ui.invoker();
            FrameUi::begin_invoke::<Frame>(inv, |f, ui| f.command(ui, ID_START_WINDOW));
        }
        // `PHAI_FRAME_OPEN=a.rs,b.phf` (pictures): those opened too, the last shown; `PHAI_FRAME_COMMANDS=140,...`:
        // those commands run in turn (Build is 140), as the menus would run them
        if let Ok(files) = std::env::var("PHAI_FRAME_OPEN") {
            for f in files.split(',').map(str::trim).filter(|f| !f.is_empty()) {
                let p = self.root.as_deref().map(|r| r.join(f)).unwrap_or_else(|| PathBuf::from(f));
                self.open_path(ui, &p);
            }
        }
        // `PHAI_FRAME_BUILT=FILE` (pictures on a computer without Rust): FILE's lines taken as a build's Cargo JSON
        // (`--message-format=json`), as if a build had just ended with them
        if let Ok(file) = std::env::var("PHAI_FRAME_BUILT") {
            let root = self.root.clone().unwrap_or_default();
            let mut out = crate::cargo::Outcome::default();
            let mut other = Vec::new();
            for line in std::fs::read_to_string(&file).unwrap_or_default().lines() {
                crate::cargo::take_line(line, &root, &root.join("Cargo.toml"), &mut out, &mut other);
            }
            self.build_done(ui, out);
        }
        // `PHAI_FRAME_FIND=words`: Find in Files looks for them as the window opens (pictures)
        if let Ok(words) = std::env::var("PHAI_FRAME_FIND") {
            self.find_in_files(ui, Some(words), true);
        }
        if let Ok(ids) = std::env::var("PHAI_FRAME_COMMANDS") {
            for id in ids.split(',').filter_map(|s| s.trim().parse::<i32>().ok()) {
                self.command(ui, id);
            }
        }
        if let Ok(steps) = std::env::var("PHAI_DESIGN_STEPS") {
            let said = self.surface.lock().steps(&steps);
            if let Err(e) = said {
                println!("PHAI_DESIGN_STEPS: {e}");
            }
            // `PHAI_DESIGN_PROP=font_size`: that row of Properties chosen, as the Form Designer's
            self.panes.prop = std::env::var("PHAI_DESIGN_PROP").ok().and_then(|k| crate::design_props::rows(&self.surface.lock().design).iter().position(|r| r.key == k));
            self.after_design(ui);
        }
    }

    fn closing(&mut self, ui: &FrameUi, e: &ClosingEventArgs) {
        let all: Vec<usize> = (0..self.docs.list.len()).collect();
        if !self.may_leave(ui, &all) {
            e.cancel();
            return;
        }
        self.stop(ui);
        crate::host::end_tied();
    }

    fn tool_search_changed(&mut self, ui: &FrameUi) {
        self.panes.fill_tools(Self::panes(ui));
    }

    fn tool_chosen(&mut self, ui: &FrameUi) {
        let mut s = self.surface.lock();
        self.panes.tool_chosen(Self::panes(ui), &mut s.design);
    }

    fn tool_added(&mut self, ui: &FrameUi) {
        let form = self.docs.shown.is_some_and(|i| self.docs.list[i].form);
        if !form {
            ui.said.set_text(t("Open a form to put the control on."));
            return;
        }
        let added = {
            let mut s = self.surface.lock();
            self.panes.tool_added(Self::panes(ui), &mut s.design)
        };
        if added {
            self.after_design(ui);
        }
    }

    fn doc_chosen(&mut self, ui: &FrameUi) {
        if self.filling_tabs {
            return;
        }
        let i = ui.docs.selected_index();
        if Some(i) != self.docs.shown && i < self.docs.list.len() {
            self.show(ui, i);
        }
    }

    fn bottom_tab_chosen(&mut self, ui: &FrameUi) {}

    fn surface_changed(&mut self, ui: &FrameUi) {
        if self.surface.lock().take_changed() {
            self.after_design(ui);
        }
    }

    fn code_changed(&mut self, ui: &FrameUi) {
        let v = phai_editor::view::version(ui.code.hwnd());
        if v == self.code_version {
            return;
        }
        self.code_version = v;
        let Some(i) = self.docs.shown else { return };
        let text = phai_editor::view::text(ui.code.hwnd());
        let d = &mut self.docs.list[i];
        let dirty = text != d.saved;
        if dirty != d.dirty {
            d.dirty = dirty;
            self.refresh(ui);
        }
    }

    fn file_chosen(&mut self, ui: &FrameUi) {
        let Some(p) = ui.explorer.selected_node().and_then(|n| self.nodes.get(&n)) else { return };
        self.say(ui, &p.display().to_string());
    }

    fn file_opened(&mut self, ui: &FrameUi) {
        let Some(p) = ui.explorer.selected_node().and_then(|n| self.nodes.get(&n)).cloned() else { return };
        if p.is_file() {
            self.open_path(ui, &p);
        }
    }

    fn prop_chosen(&mut self, ui: &FrameUi) {
        self.panes.prop_chosen(Self::panes(ui));
    }

    fn set_clicked(&mut self, ui: &FrameUi) {
        let text = ui.value.text();
        {
            let mut s = self.surface.lock();
            self.panes.set(Self::panes(ui), &mut s.design, &text);
        }
        self.after_design(ui);
    }

    fn value_key(&mut self, ui: &FrameUi, e: &KeyEventArgs) {
        if e.key == 0x0D {
            e.set_handled();
            self.set_clicked(ui);
        }
    }

    fn choice_made(&mut self, ui: &FrameUi) {
        if let Some(words) = self.panes.choice(Self::panes(ui)) {
            {
                let mut s = self.surface.lock();
                self.panes.set(Self::panes(ui), &mut s.design, &words);
            }
            self.after_design(ui);
        }
    }

    /// Four times a second: a place Output asked to open, files changed on disk, the program run ended, the caret's
    /// place in the status bar.
    fn watch_ticked(&mut self, ui: &FrameUi) {
        if let Some((p, l, c)) = OPEN_AT.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.open_path(ui, &p);
            if !workspace::is_form(&p) {
                phai_editor::view::go_to(ui.code.hwnd(), l as usize, c as usize);
            }
        }
        self.files_changed_outside(ui);
        if let Some(c) = self.running.as_mut() {
            if let Ok(Some(status)) = c.try_wait() {
                self.running = None;
                self.out(&tf("The program ended ({0})", &[&status]));
                self.say_bars(ui);
            }
        }
        if self.docs.shown.is_some_and(|i| !self.docs.list[i].form) {
            let (l, c) = phai_editor::view::caret_position(ui.code.hwnd());
            ui.status.set_part_text(1, &tf("Ln {0}, Col {1}", &[&l, &c]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_go_there_and_back() {
        assert_eq!(command_of(item_id(ID_BUILD)), Some(ID_BUILD));
        assert_eq!(command_of("standard_bar"), None);
        // kept once: the same words again are the same
        assert!(std::ptr::eq(item_id(ID_SAVE), item_id(ID_SAVE)));
    }

    #[test]
    fn the_toolbar_is_two_bands_on_one_row() {
        let tools = toolbar_of();
        let bands: Vec<&str> = tools.iter().filter_map(|t| t.id.strip_prefix(phai_ui::menu::BAND)).collect();
        assert_eq!(bands, ["standard", "layout"]);
        assert!(tools.iter().any(|t| t.id == item_id(ID_BUILD)));
        assert!(tools.iter().any(|t| t.id == item_id(ID_FORMAT)));
    }
}
