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
use crate::design_surface::Surface;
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

pub struct FormDesigner {
    /// The design surface, until a drawn form holds it as its own control (then it is the form's).
    surface: Surface,
    /// The Toolbox's rows as shown (headings are not rows of the list: kept apart).
    tools: Vec<Tool>,
    /// Properties' rows as shown.
    props: Vec<Row>,
    /// The row of Properties being given words.
    prop: Option<usize>,
    /// Filling the boxes: their changes are not the person's.
    filling: bool,
}

impl Default for FormDesigner {
    fn default() -> FormDesigner {
        FormDesigner::new(FormFile::new("MainWindow"), None)
    }
}

impl FormDesigner {
    pub fn new(form: FormFile, path: Option<PathBuf>) -> FormDesigner {
        FormDesigner { surface: Surface::new(form, path), tools: Vec::new(), props: Vec::new(), prop: None, filling: false }
    }

    /// The form at `path` opened (an older Studio's too); words that are no form: why.
    pub fn open(path: PathBuf) -> Result<FormDesigner, String> {
        let s = Surface::open(path)?;
        Ok(FormDesigner { surface: s, tools: Vec::new(), props: Vec::new(), prop: None, filling: false })
    }

    pub fn surface(&mut self) -> &mut Surface {
        &mut self.surface
    }

    fn fill_tools(&mut self, ui: &FormDesignerUi) {
        let rows = toolbox_rows(&ui.tool_search.text());
        ui.tools.begin_update();
        ui.tools.items_clear();
        self.tools.clear();
        for (words, tool) in rows {
            if tool == Tool::Heading {
                ui.tools.groups_add(&words);
            } else {
                ui.tools.items_add(&[&words]);
                self.tools.push(tool);
            }
        }
        ui.tools.end_update();
    }

    fn say_title(&self, ui: &FormDesignerUi) {
        let name = self.surface.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| format!("{}.phf", phai_form::snake(&self.surface.design.form.form.name)));
        let dirty = if self.surface.design.dirty { " *" } else { "" };
        ui.set_title(&format!("{name}{dirty} - {}", t("Form Designer")));
    }

    /// Properties, the title and the status bar as the surface is now.
    fn refresh(&mut self, ui: &FormDesignerUi) {
        self.filling = true;
        self.props = design_props::rows(&self.surface.design);
        ui.props.begin_update();
        ui.props.items_clear();
        for r in &self.props {
            ui.props.items_add(&[t(r.label), &r.value]);
        }
        ui.props.end_update();
        // the row that was being given words, again
        if let Some(k) = self.prop.filter(|k| *k < self.props.len()) {
            ui.props.select(k);
            self.show_value(ui, k);
        } else {
            self.prop = None;
            ui.value.set_text("");
            ui.choices.items_clear();
        }
        self.filling = false;
        let d = &self.surface.design;
        let chosen = d.selection();
        let words = match (chosen.len(), d.selected.and_then(|i| d.form.control.get(i))) {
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
        ui.status.set_text(&format!("{words}  ·  {}%", self.surface.view.zoom));
        self.say_title(ui);
    }

    fn show_value(&mut self, ui: &FormDesignerUi, k: usize) {
        let Some(r) = self.props.get(k).cloned() else { return };
        self.filling = true;
        ui.value_label.set_text(t(r.label));
        ui.value.set_text(&r.value);
        ui.choices.items_clear();
        let options = match &r.editor {
            Editor::Text => Vec::new(),
            Editor::Choice(c) | Editor::Colour(c) => c.clone(),
        };
        for o in &options {
            ui.choices.items_add(if o.is_empty() { "-" } else { o });
        }
        ui.choices.set_enabled(!options.is_empty());
        self.filling = false;
    }

    /// The row chosen in Properties given `text`.
    fn set(&mut self, ui: &FormDesignerUi, text: &str) {
        let Some(r) = self.prop.and_then(|k| self.props.get(k)).cloned() else {
            ui.said.set_text(t("Choose a property first."));
            return;
        };
        match design_props::apply(&mut self.surface.design, &r.key, text) {
            Ok(()) => ui.said.set_text(""),
            Err(e) => ui.said.set_text(&e),
        }
        self.after(ui);
    }

    /// After anything changed the surface: drawn again, Properties and the status bar again.
    fn after(&mut self, ui: &FormDesignerUi) {
        self.surface.take_changed();
        self.refresh(ui);
    }

    fn save(&mut self, ui: &FormDesignerUi, choose: bool) -> bool {
        let path = match (&self.surface.path, choose) {
            (Some(p), false) => Some(p.clone()),
            _ => ui.save_file("Phai form (*.phf)|*.phf", &format!("{}.phf", phai_form::snake(&self.surface.design.form.form.name))),
        };
        let Some(path) = path else { return false };
        match self.surface.save(Some(path)) {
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
        if !self.surface.design.dirty {
            return true;
        }
        match ui.message_box(&tf("Save changes to {0}?", &[&self.surface.design.form.form.name]), t("Form Designer"), MessageBoxButtons::YesNoCancel, MessageBoxIcon::Question) {
            DialogResult::Yes => self.save(ui, false),
            DialogResult::No => true,
            _ => false,
        }
    }

    fn key(&mut self, ui: &FormDesignerUi, vk: u16, ctrl: bool, shift: bool) {
        let did = self.surface.key(vk, ctrl, shift);
        if let Some(words) = did.copy {
            crate::host::set_clipboard_text(&words);
        }
        if did.paste {
            let words = crate::host::clipboard_text();
            if !self.surface.paste(&words).took {
                ui.said.set_text(t("The clipboard holds no controls."));
            }
        }
        self.after(ui);
    }
}

impl FormDesignerEvents for FormDesigner {
    fn shown(&mut self, ui: &FormDesignerUi) {
        self.fill_tools(ui);
        self.after(ui);
    }

    fn closing(&mut self, ui: &FormDesignerUi, e: &ClosingEventArgs) {
        if !self.may_leave(ui) {
            e.cancel();
        }
    }

    fn new_form(&mut self, ui: &FormDesignerUi) {
        if self.may_leave(ui) {
            self.surface = Surface::new(FormFile::new("MainWindow"), None);
            self.prop = None;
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
                self.surface = s;
                self.prop = None;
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
        self.surface.design.undo();
        self.after(ui);
    }

    fn redo(&mut self, ui: &FormDesignerUi) {
        self.surface.design.redo();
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
        self.surface.design.delete_selected();
        self.after(ui);
    }

    fn select_all(&mut self, ui: &FormDesignerUi) {
        self.surface.design.select_all();
        self.after(ui);
    }

    fn zoom_in(&mut self, ui: &FormDesignerUi) {
        self.surface.view = self.surface.view.zoomed(1);
        self.after(ui);
    }

    fn zoom_out(&mut self, ui: &FormDesignerUi) {
        self.surface.view = self.surface.view.zoomed(-1);
        self.after(ui);
    }

    fn zoom_reset(&mut self, ui: &FormDesignerUi) {
        self.surface.view = self.surface.view.zoomed(0);
        self.after(ui);
    }

    fn grid_toggle(&mut self, ui: &FormDesignerUi) {
        self.surface.design.snap_to_grid = !self.surface.design.snap_to_grid;
        self.after(ui);
    }

    fn snaplines_toggle(&mut self, ui: &FormDesignerUi) {
        self.surface.design.snaplines = !self.surface.design.snaplines;
        self.after(ui);
    }

    fn lock_toggle(&mut self, ui: &FormDesignerUi) {
        self.surface.design.locked = !self.surface.design.locked;
        self.after(ui);
    }

    fn tool_search_changed(&mut self, ui: &FormDesignerUi) {
        self.fill_tools(ui);
    }

    fn tool_chosen(&mut self, ui: &FormDesignerUi) {
        self.surface.design.tool = match ui.tools.selected_index().and_then(|i| self.tools.get(i)) {
            Some(Tool::Kind(k)) => Some(*k),
            _ => None,
        };
        let words = match self.surface.design.tool {
            Some(k) => tf("Draw a {0} on the form, or click to drop it.", &[&crate::tools::kind_label(k)]),
            None => String::new(),
        };
        ui.said.set_text(&words);
    }

    /// A tool double-clicked: on the form at once, at the margin or a little below and right of the last
    /// put there (Windows' Toolbox does the same).
    fn tool_added(&mut self, ui: &FormDesignerUi) {
        let Some(Tool::Kind(k)) = ui.tools.selected_index().and_then(|i| self.tools.get(i)).copied() else { return };
        let m = phai_design::metrics::MARGIN;
        let (w, h) = k.default_size();
        let d = &mut self.surface.design;
        let mut at = (m, m);
        while d.form.control.iter().any(|c| c.bounds.is_some_and(|b| b[0] == at.0 && b[1] == at.1)) && at.1 < d.form.form.size[1] - h {
            at = (at.0 + d.grid * 4, at.1 + d.grid * 4);
        }
        d.add(k, [at.0, at.1, w, h]);
        d.tool = None;
        self.after(ui);
    }

    /// The surface did something (a press, a drag, a key while it has the keyboard).
    fn surface_changed(&mut self, ui: &FormDesignerUi) {
        if self.surface.take_changed() {
            self.refresh(ui);
        }
    }

    fn prop_chosen(&mut self, ui: &FormDesignerUi) {
        if self.filling {
            return;
        }
        self.prop = ui.props.selected_index();
        if let Some(k) = self.prop {
            self.show_value(ui, k);
        }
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
        if self.filling {
            return;
        }
        let words = ui.choices.text();
        let words = if words == "-" { String::new() } else { words };
        ui.value.set_text(&words);
        self.set(ui, &words);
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
