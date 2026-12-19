//! New Project, as Visual Studio's: the templates down the left, by group, two to a line, each a card
//! with a picture of the program it makes and its name under it, and a box to search them and another
//! to keep one language; on the right, on a card of its own, the chosen one's picture, its group, its
//! name and what it makes. Next goes on with it; a double-click or Enter in the list too.
//!
//! The window is new_project.phf (new_project_ui.rs on Windows, os/new_project_ui.rs on Linux, both
//! written by Studio); the list is phai-ui's ListView with pictures in groups, the same on both systems.
//! Over the IDE (Windows) it answers with the template chosen ([`NewProject::answer`]), and the IDE asks
//! for the folder; alone ([`NewProject::alone`]: Linux, from the start window) it asks for the folder
//! itself and makes the project there.
//!
//! What if: no template has the words searched ("No template has these words." on the right card, Next
//! does nothing); the template chosen is still there after a search or another language (it stays
//! chosen), else the first; a template without a picture (none on its card); the folder chosen is not
//! empty or cannot be written (said, nothing made); `PHAI_TEMPLATE=<key or place>`: that one at once,
//! for tests; `PHAI_SHOT_TEMPLATE=<key>`: that one chosen for a picture; `PHAI_ASK_SHOT=FILE.png`
//! (Windows): photographed as it opens, then closed.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use crate::new_project_ui::{NewProjectEvents, NewProjectUi};
use crate::templates::{self, Template, GROUPS};
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};
use std::path::{Path, PathBuf};

/// A card's picture in the list, in design pixels: a template's picture is about 1.6 times as wide as tall.
pub const CARD_PICTURE: (i32, i32) = (200, 124);
/// The chosen one's picture: the place `big` has in the form.
const BIG_PICTURE: (i32, i32) = (468, 320);

#[derive(Default)]
pub struct NewProject {
    /// The templates the list shows, by its rows (its groups' headings are not rows).
    shown: Vec<&'static Template>,
    /// The language kept by its box; None: all.
    language: Option<&'static str>,
    /// The template chosen now.
    chosen: Option<&'static Template>,
    /// The window is the program's own (no IDE behind it): it asks for the folder and makes the project.
    alone: bool,
    /// What Next answered: the template's key (None: cancelled).
    pub answer: Option<&'static str>,
    /// Alone: the project made, its first form.
    pub made: Option<PathBuf>,
}

/// The template `PHAI_TEMPLATE` names (a key, or its place among those built in), for tests.
pub fn from_env() -> Option<&'static str> {
    let v = std::env::var("PHAI_TEMPLATE").ok()?;
    let all = templates::available();
    v.parse::<usize>().ok().and_then(|i| all.get(i).map(|t| t.key)).or_else(|| all.iter().find(|t| t.key == v).map(|t| t.key))
}

/// The groups the list shows for `filter` (words in the name or what it makes, either language) in
/// `language` (None: every language), each with its templates, in order; a group with none left out.
pub fn rows_for(filter: &str, language: Option<&str>) -> Vec<(&'static str, Vec<&'static Template>)> {
    let f = filter.trim().to_lowercase();
    let all = templates::available();
    GROUPS
        .iter()
        .map(|g| {
            let items: Vec<&'static Template> = all
                .iter()
                .copied()
                .filter(|tp| tp.group == *g)
                .filter(|tp| language.is_none_or(|l| tp.language == l))
                .filter(|tp| f.is_empty() || [tp.name, tp.about, t(tp.name), t(tp.about)].iter().any(|s| s.to_lowercase().contains(&f)))
                .collect();
            (*g, items)
        })
        .filter(|(_, items)| !items.is_empty())
        .collect()
}

impl NewProject {
    /// The program's own window, with nothing behind it (Linux until the IDE's windows are forms): Next
    /// asks for the folder and makes the project there.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn alone() -> NewProject {
        NewProject { alone: true, ..NewProject::default() }
    }

    /// The list made again for the search and the language: the template chosen stays chosen while it is
    /// still there, else the first.
    fn fill(&mut self, ui: &NewProjectUi) {
        let keep = self.chosen.map(|tp| tp.key);
        let groups = rows_for(&ui.search.text(), self.language);
        self.shown.clear();
        ui.templates.begin_update();
        ui.templates.items_clear();
        ui.templates.groups_clear();
        for (g, items) in &groups {
            ui.templates.groups_add(t(g));
            for tp in items {
                match templates::preview_card(tp.key, CARD_PICTURE.0, CARD_PICTURE.1) {
                    Some(png) => ui.templates.items_add_with_picture(&[t(tp.name)], png),
                    None => ui.templates.items_add(&[t(tp.name)]),
                };
                self.shown.push(tp);
            }
        }
        ui.templates.end_update();
        let at = keep.and_then(|k| self.shown.iter().position(|tp| tp.key == k)).or((!self.shown.is_empty()).then_some(0));
        self.choose(ui, at);
    }

    /// Row `at` of the list chosen, and shown on the right card; none: the card says why.
    fn choose(&mut self, ui: &NewProjectUi, at: Option<usize>) {
        self.chosen = at.and_then(|i| self.shown.get(i).copied());
        if let Some(i) = at.filter(|_| self.chosen.is_some()) {
            if ui.templates.selected_index() != Some(i) {
                ui.templates.select(i);
            }
        }
        self.show_chosen(ui);
    }

    fn show_chosen(&self, ui: &NewProjectUi) {
        match self.chosen {
            Some(tp) => {
                ui.big.set_image(templates::preview_card(tp.key, BIG_PICTURE.0, BIG_PICTURE.1).unwrap_or_default());
                ui.group.set_text(t(tp.group));
                ui.name.set_text(t(tp.name));
                ui.about.set_text(t(tp.about));
            }
            None => {
                ui.big.set_image(&[]);
                ui.group.set_text("");
                ui.name.set_text("");
                ui.about.set_text(t("No template has these words."));
            }
        }
        ui.next.set_enabled(self.chosen.is_some());
    }

    /// Alone: the folder asked for, the project made there; what went wrong said.
    fn make_here(&mut self, ui: &NewProjectUi, key: &'static str) -> bool {
        let start = std::env::var("PHAI_NEW_PROJECT_DIR").ok().map(PathBuf::from);
        let dir = match start {
            Some(d) => d,
            None => match phai_ui::ctl::FolderBrowserDialog::new(ui.hwnd, t("Choose an empty folder for the new project"), "").show_dialog() {
                Some(d) => d,
                None => return false,
            },
        };
        match templates::create(&dir, key) {
            Ok(form) => {
                self.made = Some(form);
                true
            }
            Err(e) => {
                ui.alert(&format!("{}\n\n{e}", tf("{0} cannot be made", &[&dir.display()])));
                false
            }
        }
    }
}

impl NewProjectEvents for NewProject {
    fn loaded(&mut self, ui: &NewProjectUi) {
        // the language first: what the project is written in, at the head of its .phj
        ui.language.items_clear();
        ui.language.items_add(t("All languages"));
        for l in crate::projfile::LANGUAGES {
            ui.language.items_add(t(l.1));
        }
        ui.language.set_selected_index(Some(0));
        ui.templates.set_picture_size(CARD_PICTURE.0, CARD_PICTURE.1);
        // `PHAI_SHOT_TEMPLATE=<key>`: that one chosen, for a picture of it (`--templates`)
        if let Ok(k) = std::env::var("PHAI_SHOT_TEMPLATE") {
            self.chosen = templates::TEMPLATES.iter().find(|tp| tp.key == k);
        }
        self.fill(ui);
        ui.templates.focus();
    }

    fn shown(&mut self, ui: &NewProjectUi) {
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed as it opens, then closed - checked by picture
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&to));
            ui.close();
        }
    }

    fn search_changed(&mut self, ui: &NewProjectUi) {
        self.fill(ui);
    }

    fn language_changed(&mut self, ui: &NewProjectUi) {
        let i = ui.language.selected_index().unwrap_or(0);
        let language = i.checked_sub(1).and_then(|k| crate::projfile::LANGUAGES.get(k)).map(|l| l.0);
        if language != self.language {
            self.language = language;
            self.fill(ui);
        }
    }

    fn template_chosen(&mut self, ui: &NewProjectUi) {
        let at = ui.templates.selected_index();
        let tp = at.and_then(|i| self.shown.get(i).copied());
        // a click between the cards leaves the one chosen as it was
        if tp.is_some() && tp.map(|x| x.key) != self.chosen.map(|x| x.key) {
            self.chosen = tp;
            self.show_chosen(ui);
        }
    }

    fn next_clicked(&mut self, ui: &NewProjectUi) {
        let Some(tp) = self.chosen else { return };
        if self.alone && !self.make_here(ui, tp.key) {
            return;
        }
        self.answer = Some(tp.key);
        ui.close();
    }

    fn cancel_clicked(&mut self, ui: &NewProjectUi) {
        self.answer = None;
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::rows_for;
    use crate::templates::{GROUPS, TEMPLATES};

    #[test]
    fn templates_have_thai() {
        let thai = |s: &str| crate::text::THAI.iter().any(|(en, _)| *en == s);
        for tp in TEMPLATES {
            for s in [tp.name, tp.about] {
                assert!(thai(s), "no Thai for {s:?}");
            }
        }
        for g in GROUPS {
            assert!(thai(g), "no Thai for the group {g:?}");
        }
        for s in crate::new_project_ui::TEXTS {
            assert!(thai(s), "no Thai for {s:?}");
        }
    }

    #[test]
    fn search_keeps_groups_with_a_match() {
        let rows = rows_for("", None);
        assert!(rows.iter().map(|(_, i)| i.len()).sum::<usize>() >= 2, "the two made in code at least");
        assert!(rows.iter().all(|(_, i)| !i.is_empty()), "a group with no template is left out");
        assert!(rows_for("no such template here", None).is_empty());
        // a language: its templates only, under their groups
        let keys = |rows: Vec<(&str, Vec<&crate::templates::Template>)>| rows.into_iter().flat_map(|(_, i)| i).map(|t| t.key).collect::<Vec<_>>();
        assert_eq!(keys(rows_for("", Some("phs"))), ["phs-form", "phs-site"]);
        assert_eq!(keys(rows_for("", Some("rust-web"))), ["phone"]);
        assert!(rows_for("", Some("rust")).iter().flat_map(|(_, i)| i).all(|t| t.language == "rust"));
        for l in crate::projfile::LANGUAGES {
            assert!(crate::text::THAI.iter().any(|(en, _)| *en == l.1), "no Thai for {:?}", l.1);
        }
    }
}
