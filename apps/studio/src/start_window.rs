//! StartWindow: the start window, as Visual Studio's - shown when Phai Studio opens with nothing: the
//! forms and files opened lately on the left, searched, the pinned ones first; on the right the ways
//! to begin: clone a repository, open a file, make a new project, or go on without either; Options
//! and About under them; along the bottom, a tip.
//!
//! The window is start_window.phf (start_window_ui.rs on Windows, os/start_window_ui.rs on Linux, both
//! written by Studio). Over the IDE (Windows) it answers with a [`Choice`] the IDE carries out. Alone
//! ([`StartWindow::alone`]: Linux, until the IDE's other windows are forms) it is the program's window:
//! About opens over it, and what needs the IDE says so.
//!
//! What if: no recent files ("Nothing opened yet"), or none matches the search ("Nothing matches"),
//! and Enter or a double-click there opens nothing; a pinned file gone from the list (left out, still
//! pinned); the window closed by its X or Escape (Continue, as Visual Studio's); thousands of recent
//! files (the list holds at most `RECENT_MAX`; the search is one pass).

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use crate::start_window_ui::{StartWindowEvents, StartWindowUi};
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};
use std::path::{Path, PathBuf};

/// What the person chose.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Recent(PathBuf),
    Clone,
    OpenFile,
    NewProject,
    Continue,
    Options,
    About,
}

/// Tips, as Visual Studio's and Android Studio's: one along the bottom, the next on a click.
pub const TIPS: [&str; 12] = [
    "Ctrl+Q searches every command, Options page and file by name.",
    "Ctrl+T goes to any file or function of the solution.",
    "Shift+F4 shows the form on a phone and a tablet - turned, or side by side.",
    "Build > Run on Phone shows a QR code: the phone's camera opens the program, and it reloads after each build.",
    "A right-drag from a control in the designer offers its events - the chosen one written in the code.",
    "Format > Infer Anchors guesses how each control should follow the window as it is resized.",
    "One click on a file in Solution Explorer opens it in a preview tab; a double-click keeps it.",
    "Ctrl+Alt+click puts one more caret in the editor; Alt+drag makes a box of them.",
    "The green ▶ beside a #[test] runs that one test.",
    "View > Window Layouts keeps the panes as they are - Ctrl+Alt+1 brings them back.",
    "Tools > Keyboard Shortcuts gives any command a key of your own.",
    "A form's web.css goes into its page on the web after the theme - CSS for phones alone.",
];

#[derive(Default)]
pub struct StartWindow {
    /// Every recent file; `shown` those the search keeps, the pinned first.
    all: Vec<PathBuf>,
    shown: Vec<PathBuf>,
    pinned: Vec<PathBuf>,
    tip_at: usize,
    /// The window is the program (no IDE behind it): it stays, and does what it can itself.
    alone: bool,
    /// What was chosen; read when the window has closed (Continue when it was only closed).
    pub choice: Option<Choice>,
    /// Show this window when Phai Studio starts: the tick as it was left.
    pub show_again: bool,
}

/// The recent files pinned, as the settings keep them.
pub fn pinned() -> Vec<PathBuf> {
    crate::setting_pub("pinned_recent").unwrap_or_default().split('|').filter(|s| !s.is_empty()).map(PathBuf::from).collect()
}

fn save_pinned(list: &[PathBuf]) {
    crate::remember_setting_pub("pinned_recent", &list.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("|"));
}

/// `all` as the list shows it for `query`: the pinned ones first (in the order pinned), then the
/// rest as they came; each kept when its name or folder has every word of `query`.
pub fn arrange(all: &[PathBuf], pinned: &[PathBuf], query: &str) -> Vec<PathBuf> {
    let q = query.trim().to_lowercase();
    let keep = |p: &PathBuf| q.is_empty() || q.split_whitespace().all(|w| p.display().to_string().to_lowercase().contains(w));
    let mut out: Vec<PathBuf> = pinned.iter().filter(|p| all.contains(p)).filter(|p| keep(p)).cloned().collect();
    out.extend(all.iter().filter(|p| !pinned.contains(p) && keep(p)).cloned());
    out
}

/// The folder a clone of `url` goes in under `parent`: the repository's name, `.git` taken off.
pub fn clone_folder(parent: &Path, url: &str) -> PathBuf {
    let name = url.trim().trim_end_matches('/').rsplit(['/', '\\', ':']).next().unwrap_or("repo").trim_end_matches(".git").to_string();
    parent.join(if name.is_empty() { "repo".to_string() } else { name })
}

/// The tip shown first today: one a day, in turn.
fn tip_of_today() -> usize {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 86_400) as usize % TIPS.len()
}

impl StartWindow {
    /// Over the IDE: `paths` the recent files, `show_again` the tick as the settings keep it.
    pub fn new(paths: Vec<PathBuf>, show_again: bool) -> StartWindow {
        StartWindow { all: paths, pinned: pinned(), tip_at: tip_of_today(), show_again, ..Default::default() }
    }

    /// The program's own window, with nothing behind it (Linux until the IDE's windows are forms).
    #[cfg_attr(windows, allow(dead_code))]
    pub fn alone(paths: Vec<PathBuf>, show_again: bool) -> StartWindow {
        StartWindow { alone: true, ..StartWindow::new(paths, show_again) }
    }

    fn refill(&mut self, ui: &StartWindowUi) {
        self.shown = arrange(&self.all, &self.pinned, &ui.find.text());
        ui.recent.items_clear();
        for p in &self.shown {
            let pin = if self.pinned.contains(p) { "\u{2605} " } else { "" };
            let name = format!("{pin}{}", p.file_name().unwrap_or_default().to_string_lossy());
            let folder = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
            ui.recent.items_add(&[&name, &folder]);
        }
        if self.shown.is_empty() {
            ui.recent.items_add(&[if self.all.is_empty() { t("Nothing opened yet") } else { t("Nothing matches") }, ""]);
        } else {
            ui.recent.select(0);
        }
    }

    fn chosen_recent(&self, ui: &StartWindowUi) -> Option<PathBuf> {
        ui.recent.selected_index().and_then(|i| self.shown.get(i).cloned())
    }

    fn show_tip(&self, ui: &StartWindowUi) {
        ui.tip.set_text(&format!("{}  {}", t("Tip:"), t(TIPS[self.tip_at % TIPS.len()])));
    }

    /// `c` chosen: over the IDE the window closes with it; alone, what this window can do is done here.
    fn choose(&mut self, ui: &StartWindowUi, c: Choice) {
        if !self.alone {
            self.choice = Some(c);
            ui.close();
            return;
        }
        match c {
            Choice::About => {
                crate::about_ui::AboutUi::show_dialog(ui.hwnd, crate::about::About::default());
            }
            // Tools > Options, over the start window: what OK leaves is saved as the IDE saves it;
            // Thai or English takes effect when Studio starts again, as there
            Choice::Options => {
                let mut now = crate::options::Values::load(crate::host::setting);
                now.thai = phai_ui::text::is_thai(); // as it is now (`--thai` too)
                let (_, o) = crate::options_ui::OptionsUi::show_dialog_for(ui.hwnd, crate::options::Options::new(now, 0));
                if let Some(v) = o.and_then(|o| o.chosen) {
                    for (name, value) in v.pairs(crate::host::setting("exceptions").as_deref()) {
                        crate::host::remember_setting(name, &value);
                    }
                }
            }
            // File > New Project over the start window: the template, then the folder; the project is made
            // there (opening it waits for the IDE's main window, as the recent files do)
            Choice::NewProject => {
                let (_, w) = crate::new_project_ui::NewProjectUi::show_dialog_for(ui.hwnd, crate::new_project::NewProject::alone());
                if let Some(form) = w.and_then(|w| w.made) {
                    let dir = form.parent().map(Path::to_path_buf).unwrap_or_default();
                    ui.alert(&tf("New project in {0}", &[&dir.display()]));
                }
            }
            Choice::Continue => ui.close(),
            _ => {
                ui.alert(t("This comes with Phai Studio's main window, which is still being made for this system."));
            }
        }
    }
}

impl StartWindowEvents for StartWindow {
    fn loaded(&mut self, ui: &StartWindowUi) {
        ui.show.set_checked(self.show_again);
        self.show_tip(ui);
        self.refill(ui);
        ui.recent.focus();
    }

    fn shown(&mut self, ui: &StartWindowUi) {
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed as it opens, then closed - checked by picture
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&to));
            ui.close();
        }
    }

    fn find_changed(&mut self, ui: &StartWindowUi) {
        self.refill(ui);
    }

    fn recent_menu_opening(&mut self, ui: &StartWindowUi) {
        let on = self.chosen_recent(ui).is_some_and(|p| self.pinned.contains(&p));
        let any = self.chosen_recent(ui).is_some();
        ui.set_menu_item_visible("pin", any && !on);
        ui.set_menu_item_visible("unpin", any && on);
        ui.set_menu_item_visible("forget", any);
    }

    fn pin(&mut self, ui: &StartWindowUi) {
        let Some(p) = self.chosen_recent(ui) else { return };
        if !self.pinned.contains(&p) {
            self.pinned.push(p);
            save_pinned(&self.pinned);
        }
        self.refill(ui);
    }

    fn unpin(&mut self, ui: &StartWindowUi) {
        let Some(p) = self.chosen_recent(ui) else { return };
        self.pinned.retain(|x| x != &p);
        save_pinned(&self.pinned);
        self.refill(ui);
    }

    fn forget(&mut self, ui: &StartWindowUi) {
        let Some(p) = self.chosen_recent(ui) else { return };
        self.all.retain(|x| x != &p);
        self.pinned.retain(|x| x != &p);
        save_pinned(&self.pinned);
        crate::forget_recent_pub(&p);
        self.refill(ui);
    }

    fn open_clicked(&mut self, ui: &StartWindowUi) {
        if let Some(p) = self.chosen_recent(ui) {
            self.choose(ui, Choice::Recent(p));
        }
    }

    fn clone_clicked(&mut self, ui: &StartWindowUi) {
        self.choose(ui, Choice::Clone);
    }

    fn open_file_clicked(&mut self, ui: &StartWindowUi) {
        self.choose(ui, Choice::OpenFile);
    }

    fn new_project_clicked(&mut self, ui: &StartWindowUi) {
        self.choose(ui, Choice::NewProject);
    }

    fn go_on_clicked(&mut self, ui: &StartWindowUi) {
        self.choose(ui, Choice::Continue);
    }

    fn options_clicked(&mut self, ui: &StartWindowUi) {
        self.choose(ui, Choice::Options);
    }

    fn about_clicked(&mut self, ui: &StartWindowUi) {
        self.choose(ui, Choice::About);
    }

    fn next_tip_clicked(&mut self, ui: &StartWindowUi) {
        self.tip_at = (self.tip_at + 1) % TIPS.len();
        self.show_tip(ui);
    }

    fn closed(&mut self, ui: &StartWindowUi) {
        self.show_again = ui.show.checked();
        if self.alone {
            crate::remember_setting_pub("start_window", if self.show_again { "1" } else { "0" });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_searched_with_the_pinned_first() {
        let all: Vec<PathBuf> = ["C:/a/shop/main.phf", "C:/b/bank/main.rs", "C:/c/shop2/x.rs"].iter().map(PathBuf::from).collect();
        let pinned = vec![PathBuf::from("C:/c/shop2/x.rs"), PathBuf::from("C:/gone.rs")];
        assert_eq!(arrange(&all, &pinned, ""), vec![all[2].clone(), all[0].clone(), all[1].clone()]);
        assert_eq!(arrange(&all, &pinned, "shop main"), vec![all[0].clone()]);
        assert!(arrange(&all, &pinned, "zzz").is_empty());
    }

    #[test]
    fn a_clone_goes_in_the_repository_s_name() {
        let p = Path::new("D:/src");
        assert_eq!(clone_folder(p, "https://github.com/me/shop.git"), p.join("shop"));
        assert_eq!(clone_folder(p, "git@github.com:me/bank/"), p.join("bank"));
    }

    #[test]
    fn every_tip_has_thai() {
        for tip in TIPS {
            assert!(crate::text::THAI.iter().any(|(en, _)| *en == tip), "no Thai for {tip:?}");
        }
    }
}
