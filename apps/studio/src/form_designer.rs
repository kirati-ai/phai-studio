//! FormDesigner: what its controls do (docs/studio-on-linux.md, step 4). The window is form_designer_ui.rs,
//! which Phai Studio writes from form_designer.phf.
//!
//! The Toolbox (the same groups and tools as Windows' Toolbox pane: tools.rs), the design surface (the form
//! being designed, drawn as the program draws it, and Studio's layer over it: design_surface.rs) and
//! Properties (design_props.rs: typed, chosen from a list, a colour). File > Save writes the `.phf` and has
//! Studio write its code as `--gen` does. On Linux `phai-studio FORM.phf` opens a form in it.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use std::path::PathBuf;

use phai_form::{FormFile, Kind};
use phai_ui::text::{t, tf};

use crate::design_props::{self, Editor, Row};
use crate::design_surface::{Shared, Surface};
use crate::form_designer_ui::{FormDesignerEvents, FormDesignerUi};
use phai_ui::prelude::*;

/// A row of the Toolbox: a group's heading, the Pointer, or a kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Heading,
    Pointer,
    Kind(Kind),
}

/// The Toolbox's rows for the words searched: each group (Visual Studio's, tools.rs) with the Pointer first,
/// then its tools by name; the first group, All controls, has every tool. A group nothing is left in is
/// not shown. Words are matched in the names as shown (Thai or English) and in the kind's own name.
pub fn toolbox_rows(search: &str) -> Vec<(String, Tool)> {
    let s = search.trim().to_lowercase();
    let mut out = Vec::new();
    let groups = crate::tools::groups();
    // Surface and 3D is for forms for Phai OS: its ready-made tools wait for this designer's Phai forms
    for (g, name) in groups.iter().enumerate().take(crate::tools::groups().len() - 1) {
        let mut kinds: Vec<(String, Kind)> = Kind::ALL.iter().copied().filter(|k| g == 0 || crate::tools::group_of(*k) == g).map(|k| (crate::tools::kind_label(k).to_string(), k)).filter(|(label, k)| s.is_empty() || label.to_lowercase().contains(&s) || k.name().contains(&s)).collect();
        if kinds.is_empty() {
            continue;
        }
        kinds.sort_by(|a, b| a.0.cmp(&b.0));
        out.push((name.to_string(), Tool::Heading));
        out.push((t("Pointer").to_string(), Tool::Pointer));
        out.extend(kinds.into_iter().map(|(l, k)| (l, Tool::Kind(k))));
    }
    out
}

/// What the status bar says: the form, or what is chosen (where, how large), what a drag is doing, the zoom.
pub fn status_words(s: &Surface) -> String {
    let d = &s.design;
    let words = match (d.selection().len(), d.selected.and_then(|i| d.form.control.get(i))) {
        (0, _) => tf("{0} · {1} × {2}", &[&d.form.form.name, &d.form.form.size[0], &d.form.form.size[1]]),
        (1, Some(c)) => {
            let [x, y, w, h] = c.rect();
            format!("{} · {}  ·  {x}, {y}  ·  {w} × {h}", c.id, crate::tools::kind_label(c.kind))
        }
        (n, _) => tf("{0} controls chosen", &[&n]),
    };
    let words = match d.drag_words() {
        Some(w) => format!("{words}  ·  {w}"),
        None => words,
    };
    format!("{words}  ·  {}%", s.view.zoom)
}

/// The Toolbox and Properties panes' controls, the same in the Form Designer and in Linux's main window (frame.rs):
/// what fills them and what a choice in them does is here once, for both.
#[derive(Clone, Copy)]
pub struct Panes {
    pub tool_search: phai_ui::ctl::TextBox,
    pub tools: phai_ui::ctl::ListView,
    pub props: phai_ui::ctl::ListView,
    pub value_label: phai_ui::ctl::Label,
    pub value: phai_ui::ctl::TextBox,
    pub choices: phai_ui::ctl::ComboBox,
    pub said: phai_ui::ctl::Label,
}

/// What the panes show: the Toolbox's rows, Properties' rows, the row being given words.
#[derive(Default)]
pub struct PaneState {
    /// The Toolbox's rows as shown (headings are not rows of the list: kept apart).
    pub tools: Vec<Tool>,
    /// Properties' rows as shown.
    pub props: Vec<Row>,
    /// The row of Properties being given words.
    pub prop: Option<usize>,
    /// Filling the boxes: their changes are not the person's.
    pub filling: bool,
}

impl PaneState {
    /// The Toolbox's rows for the words in its search box.
    pub fn fill_tools(&mut self, p: Panes) {
        let rows = toolbox_rows(&p.tool_search.text());
        p.tools.begin_update();
        p.tools.items_clear();
        self.tools.clear();
        for (words, tool) in rows {
            if tool == Tool::Heading {
                p.tools.groups_add(&words);
            } else {
                p.tools.items_add(&[&words]);
                self.tools.push(tool);
            }
        }
        p.tools.end_update();
    }

    /// Properties' rows (`design_props::rows` of the design shown; none when no form is shown); the row being given
    /// words again.
    pub fn fill_props(&mut self, p: Panes, rows: Vec<Row>) {
        self.filling = true;
        self.props = rows;
        p.props.begin_update();
        p.props.items_clear();
        for r in &self.props {
            p.props.items_add(&[t(r.label), &r.value]);
        }
        p.props.end_update();
        if let Some(k) = self.prop.filter(|k| *k < self.props.len()) {
            p.props.select(k);
            self.show_value(p, k);
        } else {
            self.prop = None;
            p.value.set_text("");
            p.choices.items_clear();
        }
        self.filling = false;
    }

    pub fn show_value(&mut self, p: Panes, k: usize) {
        let Some(r) = self.props.get(k).cloned() else { return };
        self.filling = true;
        p.value_label.set_text(t(r.label));
        p.value.set_text(&r.value);
        p.choices.items_clear();
        let options = match &r.editor {
            Editor::Text => Vec::new(),
            Editor::Choice(c) | Editor::Colour(c) => c.clone(),
        };
        for o in &options {
            p.choices.items_add(if o.is_empty() { "-" } else { o });
        }
        // the row's value shown in its drop-down too (its item, or the words typed in it before)
        if !options.is_empty() {
            p.choices.set_text(if r.value.is_empty() && options.iter().any(String::is_empty) { "-" } else { &r.value });
        }
        p.choices.set_enabled(!options.is_empty());
        self.filling = false;
    }

    /// The row chosen in Properties given `text`, in `design`; what to say under it.
    pub fn set(&mut self, p: Panes, design: &mut crate::design::Design, text: &str) {
        let Some(r) = self.prop.and_then(|k| self.props.get(k)).cloned() else {
            p.said.set_text(t("Choose a property first."));
            return;
        };
        match design_props::apply(design, &r.key, text) {
            Ok(()) => p.said.set_text(""),
            Err(e) => p.said.set_text(&e),
        }
    }

    /// A row of Properties chosen (not while filling).
    pub fn prop_chosen(&mut self, p: Panes) {
        if self.filling {
            return;
        }
        self.prop = p.props.selected_index();
        if let Some(k) = self.prop {
            self.show_value(p, k);
        }
    }

    /// The tool chosen in the Toolbox: what the surface draws next, and words saying so.
    pub fn tool_chosen(&self, p: Panes, design: &mut crate::design::Design) {
        design.tool = match p.tools.selected_index().and_then(|i| self.tools.get(i)) {
            Some(Tool::Kind(k)) => Some(*k),
            _ => None,
        };
        let words = match design.tool {
            Some(k) => tf("Draw a {0} on the form, or click to drop it.", &[&crate::tools::kind_label(k)]),
            None => String::new(),
        };
        p.said.set_text(&words);
    }

    /// A tool double-clicked: on the form at once, at the margin or a little below and right of the last put there
    /// (Windows' Toolbox does the same). False when the row is no tool.
    pub fn tool_added(&self, p: Panes, d: &mut crate::design::Design) -> bool {
        let Some(Tool::Kind(k)) = p.tools.selected_index().and_then(|i| self.tools.get(i)).copied() else { return false };
        let m = phai_design::metrics::MARGIN;
        let (w, h) = k.default_size();
        let mut at = (m, m);
        while d.form.control.iter().any(|c| c.bounds.is_some_and(|b| b[0] == at.0 && b[1] == at.1)) && at.1 < d.form.form.size[1] - h {
            at = (at.0 + d.grid * 4, at.1 + d.grid * 4);
        }
        d.add(k, [at.0, at.1, w, h]);
        d.tool = None;
        true
    }

    /// The choice made in the drop-down under Properties: given to the row.
    pub fn choice(&self, p: Panes) -> Option<String> {
        if self.filling {
            return None;
        }
        let words = p.choices.text();
        let words = if words == "-" { String::new() } else { words };
        p.value.set_text(&words);
        Some(words)
    }
}

pub struct FormDesigner {
    /// The design surface, shared with the form that draws it (a drawn form's text area holds it on Linux). Its
    /// lock is never held while the window is called: [`FormDesigner::s`] for a statement at a time.
    shared: Shared,
    panes: PaneState,
}

impl Default for FormDesigner {
    fn default() -> FormDesigner {
        FormDesigner::new(FormFile::new("MainWindow"), None)
    }
}

fn panes(ui: &FormDesignerUi) -> Panes {
    Panes { tool_search: ui.tool_search, tools: ui.tools, props: ui.props, value_label: ui.value_label, value: ui.value, choices: ui.choices, said: ui.said }
}

impl FormDesigner {
    pub fn new(form: FormFile, path: Option<PathBuf>) -> FormDesigner {
        FormDesigner { shared: Shared::new(Surface::new(form, path)), panes: PaneState::default() }
    }

    /// The form at `path` opened (an older Studio's too); words that are no form: why.
    pub fn open(path: PathBuf) -> Result<FormDesigner, String> {
        let s = Surface::open(path)?;
        Ok(FormDesigner { shared: Shared::new(s), panes: PaneState::default() })
    }

    /// The surface, for one statement (the lock is let go at its end).
    fn s(&self) -> std::sync::MutexGuard<'_, Surface> {
        self.shared.lock()
    }

    /// The form's file name, and whether it has changes not saved.
    fn name(&self) -> (String, bool) {
        let s = self.s();
        let name = s.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| format!("{}.phf", phai_form::snake(&s.design.form.form.name)));
        (name, s.design.dirty)
    }

    fn say_title(&self, ui: &FormDesignerUi) {
        let (name, dirty) = self.name();
        let dirty = if dirty { " *" } else { "" };
        ui.set_title(&format!("{name}{dirty} - {}", t("Form Designer")));
    }

    /// Properties, the title and the status bar as the surface is now.
    fn refresh(&mut self, ui: &FormDesignerUi) {
        let (rows, words) = {
            let s = self.s();
            (design_props::rows(&s.design), status_words(&s))
        };
        self.panes.fill_props(panes(ui), rows);
        ui.status.set_part_text(0, &words);
        self.say_title(ui);
        // Windows: the text area shows the form's words (the IDE's canvas designs it there)
        #[cfg(windows)]
        {
            let words = self.s().text();
            ui.surface.set_text(&words.replace('\n', "\r\n"));
        }
    }

    /// The row chosen in Properties given `text`.
    fn set(&mut self, ui: &FormDesignerUi, text: &str) {
        {
            let mut s = self.shared.lock();
            self.panes.set(panes(ui), &mut s.design, text);
        }
        self.after(ui);
    }

    /// After anything changed the surface: drawn again, Properties and the status bar again.
    fn after(&mut self, ui: &FormDesignerUi) {
        self.s().take_changed();
        self.refresh(ui);
    }

    fn save(&mut self, ui: &FormDesignerUi, choose: bool) -> bool {
        let had = self.s().path.clone();
        let path = match (had, choose) {
            (Some(p), false) => Some(p),
            _ => {
                let (name, _) = self.name();
                ui.save_file("Phai form (*.phf)|*.phf", &name)
            }
        };
        let Some(path) = path else { return false };
        let saved = self.s().save(Some(path));
        match saved {
            Ok(wrote) => {
                let names: Vec<String> = wrote.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).collect();
                ui.said.set_text(&tf("Saved {0}", &[&names.join(", ")]));
                self.after(ui);
                true
            }
            Err(e) => {
                ui.alert(&tf("{0} cannot be saved", &[&e]));
                false
            }
        }
    }

    /// Asked before the form goes (another opened, the window closed): saved, or not.
    fn may_leave(&mut self, ui: &FormDesignerUi) -> bool {
        let (name, dirty) = self.name();
        if !dirty {
            return true;
        }
        match ui.message_box(&tf("Save changes to {0}?", &[&name]), t("Form Designer"), MessageBoxButtons::YesNoCancel, MessageBoxIcon::Question) {
            DialogResult::Yes => self.save(ui, false),
            DialogResult::No => true,
            _ => false,
        }
    }

    fn key(&mut self, ui: &FormDesignerUi, vk: u16, ctrl: bool, shift: bool) {
        let did = self.s().key(vk, ctrl, shift);
        if let Some(words) = did.copy {
            crate::host::set_clipboard_text(&words);
        }
        if did.paste {
            let words = crate::host::clipboard_text();
            let took = self.s().paste(&words).took;
            if !took {
                ui.said.set_text(t("The clipboard holds no controls."));
            }
        }
        self.after(ui);
    }
}

impl FormDesignerEvents for FormDesigner {
    fn shown(&mut self, ui: &FormDesignerUi) {
        // the text area becomes the design surface: drawn, pressed and dragged by design_surface.rs (Windows' IDE
        // keeps its own canvas; there the text area shows the form's words)
        #[cfg(not(windows))]
        phai_ui::os::own::attach(ui.surface.hwnd(), Box::new(self.shared.clone()));
        self.panes.fill_tools(panes(ui));
        // `PHAI_DESIGN_STEPS`: a person's steps, for pictures and for comparing what Linux and Windows save
        if let Ok(steps) = std::env::var("PHAI_DESIGN_STEPS") {
            let said = self.s().steps(&steps);
            if let Err(e) = said {
                println!("PHAI_DESIGN_STEPS: {e}");
            }
            self.panes.prop = std::env::var("PHAI_DESIGN_PROP").ok().and_then(|k| design_props::rows(&self.s().design).iter().position(|r| r.key == k));
        }
        self.after(ui);
    }

    fn closing(&mut self, ui: &FormDesignerUi, e: &ClosingEventArgs) {
        if !self.may_leave(ui) {
            e.cancel();
        }
    }

    fn new_form(&mut self, ui: &FormDesignerUi) {
        if self.may_leave(ui) {
            *self.s() = Surface::new(FormFile::new("MainWindow"), None);
            self.panes.prop = None;
            self.after(ui);
        }
    }

    fn open_form(&mut self, ui: &FormDesignerUi) {
        if !self.may_leave(ui) {
            return;
        }
        let Some(path) = ui.open_file("Phai form (*.phf)|*.phf") else { return };
        match Surface::open(path) {
            Ok(s) => {
                *self.s() = s;
                self.panes.prop = None;
                self.after(ui);
            }
            Err(e) => ui.alert(&e),
        }
    }

    fn save_form(&mut self, ui: &FormDesignerUi) {
        self.save(ui, false);
    }

    fn save_form_as(&mut self, ui: &FormDesignerUi) {
        self.save(ui, true);
    }

    fn exit(&mut self, ui: &FormDesignerUi) {
        ui.close();
    }

    fn undo(&mut self, ui: &FormDesignerUi) {
        self.s().design.undo();
        self.after(ui);
    }

    fn redo(&mut self, ui: &FormDesignerUi) {
        self.s().design.redo();
        self.after(ui);
    }

    fn cut(&mut self, ui: &FormDesignerUi) {
        self.key(ui, 0x58, true, false);
    }

    fn copy(&mut self, ui: &FormDesignerUi) {
        self.key(ui, 0x43, true, false);
    }

    fn paste(&mut self, ui: &FormDesignerUi) {
        self.key(ui, 0x56, true, false);
    }

    fn delete(&mut self, ui: &FormDesignerUi) {
        self.s().design.delete_selected();
        self.after(ui);
    }

    fn select_all(&mut self, ui: &FormDesignerUi) {
        self.s().design.select_all();
        self.after(ui);
    }

    fn zoom_in(&mut self, ui: &FormDesignerUi) {
        self.s().zoom_by(1);
        self.after(ui);
    }

    fn zoom_out(&mut self, ui: &FormDesignerUi) {
        self.s().zoom_by(-1);
        self.after(ui);
    }

    fn zoom_reset(&mut self, ui: &FormDesignerUi) {
        self.s().zoom_by(0);
        self.after(ui);
    }

    fn grid_toggle(&mut self, ui: &FormDesignerUi) {
        {
            let mut s = self.s();
            s.design.snap_to_grid = !s.design.snap_to_grid;
        }
        self.after(ui);
    }

    fn snaplines_toggle(&mut self, ui: &FormDesignerUi) {
        {
            let mut s = self.s();
            s.design.snaplines = !s.design.snaplines;
        }
        self.after(ui);
    }

    fn lock_toggle(&mut self, ui: &FormDesignerUi) {
        {
            let mut s = self.s();
            s.design.locked = !s.design.locked;
        }
        self.after(ui);
    }

    fn tool_search_changed(&mut self, ui: &FormDesignerUi) {
        self.panes.fill_tools(panes(ui));
    }

    fn tool_chosen(&mut self, ui: &FormDesignerUi) {
        let mut s = self.shared.lock();
        self.panes.tool_chosen(panes(ui), &mut s.design);
    }

    /// A tool double-clicked: on the form at once (Windows' Toolbox does the same).
    fn tool_added(&mut self, ui: &FormDesignerUi) {
        let added = {
            let mut s = self.shared.lock();
            self.panes.tool_added(panes(ui), &mut s.design)
        };
        if added {
            self.after(ui);
        }
    }

    /// The surface did something (a press, a drag, a key while it has the keyboard).
    fn surface_changed(&mut self, ui: &FormDesignerUi) {
        if self.s().take_changed() {
            self.refresh(ui);
        }
    }

    fn prop_chosen(&mut self, ui: &FormDesignerUi) {
        self.panes.prop_chosen(panes(ui));
    }

    fn set_clicked(&mut self, ui: &FormDesignerUi) {
        let text = ui.value.text();
        self.set(ui, &text);
    }

    fn value_key(&mut self, ui: &FormDesignerUi, e: &KeyEventArgs) {
        if e.key == 0x0D {
            e.set_handled();
            let text = ui.value.text();
            self.set(ui, &text);
        }
    }

    fn choice_made(&mut self, ui: &FormDesignerUi) {
        if let Some(words) = self.panes.choice(panes(ui)) {
            self.set(ui, &words);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toolbox_has_windows_groups_and_finds_by_name() {
        let rows = toolbox_rows("");
        let headings: Vec<&String> = rows.iter().filter(|(_, t)| *t == Tool::Heading).map(|(w, _)| w).collect();
        assert_eq!(headings.len(), 8, "{headings:?}");
        assert_eq!(headings[0], crate::tools::groups()[0]);
        // every kind is in All controls
        let all = rows.iter().skip(2).take_while(|(_, t)| *t != Tool::Heading).count();
        assert_eq!(all, Kind::ALL.len());
        let found = toolbox_rows("butt");
        assert!(found.iter().any(|(_, t)| *t == Tool::Kind(Kind::Button)));
        assert!(found.iter().all(|(_, t)| !matches!(t, Tool::Kind(k) if *k == Kind::Timer)));
        assert!(toolbox_rows("zzzz").is_empty());
    }
}
