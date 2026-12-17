// Made by Phai Studio from options.phf for Linux - do not change this file; change the form.
// The same OptionsUi and OptionsEvents as options_ui.rs, drawn by Phai (phai_ui::os).

#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]

use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use phai_ui::form::{self, Place};
use phai_ui::text::t;
use phai_ui::win::HWND;

/// Every English sentence this window shows.
pub const TEXTS: &[&str] = &[
    "Options",
    "Search Options",
    "General",
    "Startup",
    "Tabs and Windows",
    "Documents",
    "Error List",
    "Other Windows",
    "Tabs",
    "Font",
    "Formatting",
    "Language Servers",
    "Build and Run",
    "Phai libraries",
    "Git",
    "Color theme:",
    "Use Windows setting",
    "Light",
    "Dark",
    "Language:",
    "Items in recently used lists:",
    "On startup, open:",
    "Start Window",
    "Empty environment",
    "Most recent project",
    "Check for a newer Phai Studio when it starts (once a day)",
    "Project and Properties as tabs along the bottom",
    "Detect when a form is changed outside Phai Studio",
    "Reload it without asking when it has no unsaved changes",
    "Bring the Error List forward when a build has errors or warnings",
    "Show errors in it",
    "Show warnings in it",
    "The two ticks are the Error List's own Errors and Warnings - changed there, they are kept too.",
    "When a build ends (Behaviors):",
    "Open the first error when a build fails",
    "Play a sound when a build ends",
    "Flash Phai Studio on the taskbar when a build ends behind other windows",
    "Open in the panel below when Phai Studio starts:",
    "Errors",
    "Output",
    "References",
    "Locals",
    "Call Stack",
    "Results",
    "Watch",
    "Tests",
    "Code Coverage",
    "Terminal",
    "Open the tabs I left open, instead",
    "The debugger's windows open when debugging. A closed tab: View > Other Windows.",
    "Line numbers",
    "Reference counts after a function (CodeLens)",
    "Highlight the matching bracket",
    "rust-analyzer: completion, errors as you type, Go To Definition",
    "Off: less memory and work in the background; the editor still colours and indents.",
    "Tab size:",
    "Indent with:",
    "Insert spaces",
    "Keep tabs",
    "Font:",
    "Size (points):",
    "A fixed-width font keeps code in columns.",
    "Format a Rust file with rustfmt when it is saved",
    "Format Document (Ctrl+K, Ctrl+D) does it by hand.",
    "Servers for other kinds of file: their errors, completion, hover and Go To Definition.",
    "File extensions",
    "Command line",
    "File extensions:",
    "Command line:",
    "Add",
    "Remove",
    "Like: .toml - taplo lsp stdio;  .sql - sqls;  .py - pyright-langserver --stdio",
    "The program must be installed - on PATH, or give its whole path.",
    "Rust files are rust-analyzer's (Text Editor > General).",
    "Grid size (pixels):",
    "Snap to grid",
    "Snaplines: line controls up with each other",
    "Save changes before building",
    "Show Output when a build starts",
    "Remember Debug or Release for next time",
    "cargo.exe:",
    "Empty: found as usual - PATH, CARGO_HOME, then .cargo\\bin in your folder.",
    "Take the Phai libraries from GitHub, at this Phai Studio's release",
    "Off: from this machine, beside Phai Studio.",
    "On: a project builds on any machine, the same next year.",
    "Break when a Rust program panics",
    "Which Windows exceptions stop it: Debug > Exception Settings.",
    "Show who last changed each line (blame)",
    "Turn on GitHub Copilot: suggestions as you type, and Copilot in the AI Assistant",
    "Show Copilot's suggestions as you type (Tab takes one, Esc puts it away)",
    "Needs a GitHub account with Copilot - Copilot Free is enough (github.com/settings/copilot).",
    "Phai Studio gets GitHub's Copilot Language Server once (about 110 MB) and checks it.",
    "Sign in from Copilot on the status bar; GitHub's server keeps the sign-in, not Phai Studio.",
    "What Copilot does counts against your Copilot plan, under GitHub's terms.",
    "Export...",
    "Import...",
    "OK",
    "Cancel",
];

/// The window and every control in it, by the ids the form gives them.
pub struct OptionsUi {
    pub hwnd: HWND,
    area: HWND,
    pub find: phai_ui::ctl::TextBox,
    pub tree: phai_ui::ctl::TreeView,
    pub pages: phai_ui::ctl::TabControl,
    pub heading: phai_ui::ctl::Label,
    pub theme_label: phai_ui::ctl::Label,
    pub theme: phai_ui::ctl::ComboBox,
    pub language_label: phai_ui::ctl::Label,
    pub language: phai_ui::ctl::ComboBox,
    pub recent_label: phai_ui::ctl::Label,
    pub recent: phai_ui::ctl::NumericUpDown,
    pub startup_label: phai_ui::ctl::Label,
    pub startup: phai_ui::ctl::ComboBox,
    pub updates: phai_ui::ctl::CheckBox,
    pub tabbed: phai_ui::ctl::CheckBox,
    pub detect: phai_ui::ctl::CheckBox,
    pub reload: phai_ui::ctl::CheckBox,
    pub errors_forward: phai_ui::ctl::CheckBox,
    pub show_errors: phai_ui::ctl::CheckBox,
    pub show_warnings: phai_ui::ctl::CheckBox,
    pub note_1: phai_ui::ctl::Label,
    pub note_2: phai_ui::ctl::Label,
    pub first_error: phai_ui::ctl::CheckBox,
    pub build_sound: phai_ui::ctl::CheckBox,
    pub build_flash: phai_ui::ctl::CheckBox,
    pub note_3: phai_ui::ctl::Label,
    pub start_tab_0: phai_ui::ctl::CheckBox,
    pub start_tab_1: phai_ui::ctl::CheckBox,
    pub start_tab_2: phai_ui::ctl::CheckBox,
    pub start_tab_3: phai_ui::ctl::CheckBox,
    pub start_tab_4: phai_ui::ctl::CheckBox,
    pub start_tab_5: phai_ui::ctl::CheckBox,
    pub start_tab_6: phai_ui::ctl::CheckBox,
    pub start_tab_7: phai_ui::ctl::CheckBox,
    pub start_tab_8: phai_ui::ctl::CheckBox,
    pub start_tab_9: phai_ui::ctl::CheckBox,
    pub remember_tabs: phai_ui::ctl::CheckBox,
    pub note_4: phai_ui::ctl::Label,
    pub numbers: phai_ui::ctl::CheckBox,
    pub lenses: phai_ui::ctl::CheckBox,
    pub braces: phai_ui::ctl::CheckBox,
    pub analyzer: phai_ui::ctl::CheckBox,
    pub note_5: phai_ui::ctl::Label,
    pub tab_size_label: phai_ui::ctl::Label,
    pub tab_size: phai_ui::ctl::NumericUpDown,
    pub indent_label: phai_ui::ctl::Label,
    pub indent: phai_ui::ctl::ComboBox,
    pub font_name_label: phai_ui::ctl::Label,
    pub font_name: phai_ui::ctl::ComboBox,
    pub font_pt_label: phai_ui::ctl::Label,
    pub font_pt: phai_ui::ctl::NumericUpDown,
    pub note_6: phai_ui::ctl::Label,
    pub format: phai_ui::ctl::CheckBox,
    pub note_7: phai_ui::ctl::Label,
    pub note_8: phai_ui::ctl::Label,
    pub srv_list: phai_ui::ctl::ListView,
    pub srv_ext_label: phai_ui::ctl::Label,
    pub srv_ext: phai_ui::ctl::TextBox,
    pub srv_cmd_label: phai_ui::ctl::Label,
    pub srv_cmd: phai_ui::ctl::TextBox,
    pub srv_add: phai_ui::ctl::Button,
    pub srv_remove: phai_ui::ctl::Button,
    pub note_9: phai_ui::ctl::Label,
    pub note_10: phai_ui::ctl::Label,
    pub note_11: phai_ui::ctl::Label,
    pub grid_label: phai_ui::ctl::Label,
    pub grid: phai_ui::ctl::NumericUpDown,
    pub snap: phai_ui::ctl::CheckBox,
    pub snaplines: phai_ui::ctl::CheckBox,
    pub save_first: phai_ui::ctl::CheckBox,
    pub output: phai_ui::ctl::CheckBox,
    pub remember: phai_ui::ctl::CheckBox,
    pub cargo_label: phai_ui::ctl::Label,
    pub cargo: phai_ui::ctl::TextBox,
    pub note_12: phai_ui::ctl::Label,
    pub git: phai_ui::ctl::CheckBox,
    pub note_13: phai_ui::ctl::Label,
    pub note_14: phai_ui::ctl::Label,
    pub panic: phai_ui::ctl::CheckBox,
    pub note_15: phai_ui::ctl::Label,
    pub blame: phai_ui::ctl::CheckBox,
    pub copilot: phai_ui::ctl::CheckBox,
    pub copilot_suggest: phai_ui::ctl::CheckBox,
    pub note_16: phai_ui::ctl::Label,
    pub note_17: phai_ui::ctl::Label,
    pub note_18: phai_ui::ctl::Label,
    pub note_19: phai_ui::ctl::Label,
    pub export: phai_ui::ctl::Button,
    pub import: phai_ui::ctl::Button,
    pub ok: phai_ui::ctl::Button,
    pub cancel: phai_ui::ctl::Button,
}

/// What the window tells the program. Every method does nothing until the program says otherwise.
pub trait OptionsEvents {
    /// The window is made and about to show.
    fn loaded(&mut self, ui: &OptionsUi) {}
    fn find_changed(&mut self, ui: &OptionsUi) {}
    fn page_chosen(&mut self, ui: &OptionsUi) {}
    fn server_chosen(&mut self, ui: &OptionsUi) {}
    fn srv_ext_changed(&mut self, ui: &OptionsUi) {}
    fn srv_cmd_changed(&mut self, ui: &OptionsUi) {}
    fn srv_add_clicked(&mut self, ui: &OptionsUi) {}
    fn srv_remove_clicked(&mut self, ui: &OptionsUi) {}
    fn export_clicked(&mut self, ui: &OptionsUi) {}
    fn import_clicked(&mut self, ui: &OptionsUi) {}
    fn ok_clicked(&mut self, ui: &OptionsUi) {}
    fn closed(&mut self, ui: &OptionsUi) {}
    fn shown(&mut self, ui: &OptionsUi) {}
}

struct Host<E> {
    ui: OptionsUi,
    events: E,
}

type Me<E> = Rc<OnceCell<Weak<RefCell<Host<E>>>>>;

/// A method of the program's, run when the page says - unless one is running already.
fn call<E: OptionsEvents + 'static>(me: &Me<E>, f: impl Fn(&mut E, &OptionsUi) + 'static) -> impl FnMut() + 'static {
    let me = me.clone();
    move || {
        if let Some(h) = me.get().and_then(|w| w.upgrade()) {
            if let Ok(mut h) = h.try_borrow_mut() {
                let Host { ui, events } = &mut *h;
                f(events, ui);
            }
        }
    }
}

/// The same, given what happened.
fn call_with<E: OptionsEvents + 'static, A>(me: &Me<E>, f: impl Fn(&mut E, &OptionsUi, &A) + 'static) -> impl FnMut(&A) + 'static {
    let me = me.clone();
    move |a: &A| {
        if let Some(h) = me.get().and_then(|w| w.upgrade()) {
            if let Ok(mut h) = h.try_borrow_mut() {
                let Host { ui, events } = &mut *h;
                f(events, ui, a);
            }
        }
    }
}

impl OptionsUi {
    /// Runs the window until it closes.
    pub fn run<E: OptionsEvents + 'static>(events: E) {
        Self::make(true, events);
        form::run();
    }

    pub fn create<E: OptionsEvents + 'static>(events: E) -> HWND {
        Self::make(true, events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once, as `Show()`
    /// in WinForms. Closing it leaves the program running.
    pub fn show<E: OptionsEvents + 'static>(owner: HWND, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(false, events);
        form::show(owner, hwnd, Box::new(host));
        hwnd
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input meanwhile -
    /// as `ShowDialog()` in WinForms. What it answers: the DialogResult of the button that closed it, or
    /// `Cancel`.
    pub fn show_dialog<E: OptionsEvents + 'static>(owner: HWND, events: E) -> form::DialogResult {
        Self::show_dialog_for(owner, events).0
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what was typed
    /// in it, as a WinForms form's fields after `ShowDialog()`.
    pub fn show_dialog_for<E: OptionsEvents + 'static>(owner: HWND, events: E) -> (form::DialogResult, Option<E>) {
        let (hwnd, host) = Self::make_host(false, events);
        let answer = form::show_dialog(owner, hwnd);
        (answer, Rc::try_unwrap(host).ok().map(|h| h.into_inner().events))
    }

    /// Closes the window.
    pub fn close(&self) {
        form::close(self.hwnd);
    }

    pub fn message_box(&self, text: &str, caption: &str, buttons: form::MessageBoxButtons, icon: form::MessageBoxIcon) -> form::DialogResult {
        form::message_box(self.hwnd, text, caption, buttons, icon)
    }

    pub fn prompt(&self, prompt: &str, default: &str) -> Option<String> {
        form::input_box(prompt, default)
    }

    pub fn open_file(&self, filter: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::OpenFileDialog::new(self.hwnd, "", filter, "", "", false).show_dialog()
    }

    pub fn save_file(&self, filter: &str, name: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::SaveFileDialog::new(self.hwnd, "", filter, "", "").show_dialog_named(name)
    }

    pub fn choose_folder(&self) -> Option<std::path::PathBuf> {
        phai_ui::components::FolderBrowserDialog::new(self.hwnd, "", "").show_dialog()
    }

    pub fn alert(&self, text: &str) {
        form::message_box(self.hwnd, text, &t("Options"), form::MessageBoxButtons::Ok, form::MessageBoxIcon::Information);
    }

    pub fn confirm(&self, text: &str) -> bool {
        form::message_box(self.hwnd, text, &t("Options"), form::MessageBoxButtons::YesNo, form::MessageBoxIcon::Question) == form::DialogResult::Yes
    }

    /// The words in the window's title bar.
    pub fn title(&self) -> String {
        form::title(self.hwnd)
    }

    /// Changes the words in the window's title bar.
    pub fn set_title(&self, s: &str) {
        form::set_title(self.hwnd, s)
    }

    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].
    pub fn invoker(&self) -> phai_ui::invoke::Invoker {
        phai_ui::invoke::Invoker::new(self.hwnd)
    }

    /// From any thread: `f` runs on the window's thread with the program and the controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
    pub fn begin_invoke<E: OptionsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &OptionsUi) + Send + 'static) -> bool {
        inv.post(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<OptionsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// As [`Self::begin_invoke`], waiting until `f` has run - WinForms' Invoke.
    pub fn invoke<E: OptionsEvents + 'static>(inv: phai_ui::invoke::Invoker, f: impl FnOnce(&mut E, &OptionsUi) + Send + 'static) {
        inv.send(Box::new(move |e, ui| {
            if let (Some(e), Some(ui)) = (e.downcast_mut::<E>(), ui.downcast_ref::<OptionsUi>()) {
                f(e, ui);
            }
        }))
    }

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`: the title, the
    /// controls' words, the tabs and the hints (the menus keep theirs until the window opens again).
    pub fn relabel(&self) {
        form::set_title(self.hwnd, t("Options"));
        form::set_placeholder(self.find.hwnd(), t("Search Options"));
        form::set_tab_names(self.pages.hwnd(), &[t("General"), t("Startup"), t("Tabs and Windows"), t("Documents"), t("Error List"), t("Other Windows"), t("General"), t("Tabs"), t("Font"), t("Formatting"), t("Language Servers"), t("General"), t("Build and Run"), t("Phai libraries"), t("General"), t("Git"), t("General")]);
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.theme_label.hwnd()), t("Color theme:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.language_label.hwnd()), t("Language:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.recent_label.hwnd()), t("Items in recently used lists:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.startup_label.hwnd()), t("On startup, open:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.updates.hwnd()), t("Check for a newer Phai Studio when it starts (once a day)"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.tabbed.hwnd()), t("Project and Properties as tabs along the bottom"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.detect.hwnd()), t("Detect when a form is changed outside Phai Studio"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.reload.hwnd()), t("Reload it without asking when it has no unsaved changes"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.errors_forward.hwnd()), t("Bring the Error List forward when a build has errors or warnings"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.show_errors.hwnd()), t("Show errors in it"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.show_warnings.hwnd()), t("Show warnings in it"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_1.hwnd()), t("The two ticks are the Error List's own Errors and Warnings - changed there, they are kept too."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_2.hwnd()), t("When a build ends (Behaviors):"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.first_error.hwnd()), t("Open the first error when a build fails"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.build_sound.hwnd()), t("Play a sound when a build ends"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.build_flash.hwnd()), t("Flash Phai Studio on the taskbar when a build ends behind other windows"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_3.hwnd()), t("Open in the panel below when Phai Studio starts:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_0.hwnd()), t("Errors"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_1.hwnd()), t("Output"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_2.hwnd()), t("References"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_3.hwnd()), t("Locals"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_4.hwnd()), t("Call Stack"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_5.hwnd()), t("Results"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_6.hwnd()), t("Watch"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_7.hwnd()), t("Tests"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_8.hwnd()), t("Code Coverage"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.start_tab_9.hwnd()), t("Terminal"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.remember_tabs.hwnd()), t("Open the tabs I left open, instead"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_4.hwnd()), t("The debugger's windows open when debugging. A closed tab: View > Other Windows."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.numbers.hwnd()), t("Line numbers"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.lenses.hwnd()), t("Reference counts after a function (CodeLens)"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.braces.hwnd()), t("Highlight the matching bracket"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.analyzer.hwnd()), t("rust-analyzer: completion, errors as you type, Go To Definition"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_5.hwnd()), t("Off: less memory and work in the background; the editor still colours and indents."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.tab_size_label.hwnd()), t("Tab size:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.indent_label.hwnd()), t("Indent with:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.font_name_label.hwnd()), t("Font:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.font_pt_label.hwnd()), t("Size (points):"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_6.hwnd()), t("A fixed-width font keeps code in columns."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.format.hwnd()), t("Format a Rust file with rustfmt when it is saved"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_7.hwnd()), t("Format Document (Ctrl+K, Ctrl+D) does it by hand."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_8.hwnd()), t("Servers for other kinds of file: their errors, completion, hover and Go To Definition."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.srv_ext_label.hwnd()), t("File extensions:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.srv_cmd_label.hwnd()), t("Command line:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.srv_add.hwnd()), t("Add"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.srv_remove.hwnd()), t("Remove"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_9.hwnd()), t("Like: .toml - taplo lsp stdio;  .sql - sqls;  .py - pyright-langserver --stdio"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_10.hwnd()), t("The program must be installed - on PATH, or give its whole path."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_11.hwnd()), t("Rust files are rust-analyzer's (Text Editor > General)."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.grid_label.hwnd()), t("Grid size (pixels):"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.snap.hwnd()), t("Snap to grid"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.snaplines.hwnd()), t("Snaplines: line controls up with each other"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.save_first.hwnd()), t("Save changes before building"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.output.hwnd()), t("Show Output when a build starts"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.remember.hwnd()), t("Remember Debug or Release for next time"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.cargo_label.hwnd()), t("cargo.exe:"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_12.hwnd()), t("Empty: found as usual - PATH, CARGO_HOME, then .cargo\\bin in your folder."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.git.hwnd()), t("Take the Phai libraries from GitHub, at this Phai Studio's release"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_13.hwnd()), t("Off: from this machine, beside Phai Studio."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_14.hwnd()), t("On: a project builds on any machine, the same next year."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.panic.hwnd()), t("Break when a Rust program panics"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_15.hwnd()), t("Which Windows exceptions stop it: Debug > Exception Settings."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.blame.hwnd()), t("Show who last changed each line (blame)"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.copilot.hwnd()), t("Turn on GitHub Copilot: suggestions as you type, and Copilot in the AI Assistant"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.copilot_suggest.hwnd()), t("Show Copilot's suggestions as you type (Tab takes one, Esc puts it away)"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_16.hwnd()), t("Needs a GitHub account with Copilot - Copilot Free is enough (github.com/settings/copilot)."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_17.hwnd()), t("Phai Studio gets GitHub's Copilot Language Server once (about 110 MB) and checks it."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_18.hwnd()), t("Sign in from Copilot on the status bar; GitHub's server keeps the sign-in, not Phai Studio."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.note_19.hwnd()), t("What Copilot does counts against your Copilot plan, under GitHub's terms."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.export.hwnd()), t("Export..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.import.hwnd()), t("Import..."));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.ok.hwnd()), t("OK"));
        phai_ui::ctl::Control::set_text(phai_ui::ctl::Label(self.cancel.hwnd()), t("Cancel"));
    }

    /// pages and its chosen page shown - or it and every page of it hidden.
    pub fn show_tabs_pages(&self, on: bool) {
        phai_ui::ctl::Control::set_visible(self.pages, on)
    }

    fn make<E: OptionsEvents + 'static>(main: bool, events: E) -> HWND {
        let (hwnd, host) = Self::make_host(main, events);
        // The window's program lives as long as the program does.
        std::mem::forget(host);
        hwnd
    }

    fn make_host<E: OptionsEvents + 'static>(main: bool, events: E) -> (HWND, Rc<RefCell<Host<E>>>) {
        form::start();
        let (hwnd, area) = form::window("Options", t("Options"), (784, 500), main);
        form::stack_when_narrow(area);
        let find = form::control(area, "edit", "find", "", "", Place { x: 12, y: 12, w: 230, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_placeholder(find, t("Search Options"));
        let tree = form::control(area, "tree", "tree", "", "", Place { x: 12, y: 46, w: 230, h: 408, anchor: "left top bottom", dock: "none", within: (784, 500), phone: "read" });
        phai_ui::tree::set_lines(tree, &[]);
        let pages = form::control(area, "tabs", "pages", "", "", Place { x: 228, y: 462, w: 328, h: 26, anchor: "left bottom right", dock: "none", within: (784, 500), phone: "read" });
        form::set_tabs(pages, area, &[t("General"), t("Startup"), t("Tabs and Windows"), t("Documents"), t("Error List"), t("Other Windows"), t("General"), t("Tabs"), t("Font"), t("Formatting"), t("Language Servers"), t("General"), t("Build and Run"), t("Phai libraries"), t("General"), t("Git"), t("General")]);
        phai_ui::props::tab_strip(pages, false);
        let heading = form::control(area, "label", "heading", "", "", Place { x: 258, y: 12, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_font(heading, 0, true);
        let theme_label = form::control(area, "label", "theme_label", "", t("Color theme:"), Place { x: 258, y: 46, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(theme_label, "pages", 0);
        let theme = form::control(area, "combo", "theme", "", "", Place { x: 458, y: 46, w: 260, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_items(theme, &[t("Use Windows setting"), t("Light"), t("Dark")]);
        form::set_page(theme, "pages", 0);
        let language_label = form::control(area, "label", "language_label", "", t("Language:"), Place { x: 258, y: 80, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(language_label, "pages", 0);
        let language = form::control(area, "combo", "language", "", "", Place { x: 458, y: 80, w: 260, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_items(language, &[]);
        form::set_page(language, "pages", 0);
        let recent_label = form::control(area, "label", "recent_label", "", t("Items in recently used lists:"), Place { x: 258, y: 114, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(recent_label, "pages", 0);
        let recent = form::control(area, "number", "recent", "", "", Place { x: 458, y: 114, w: 90, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_range(recent, 1, 9);
        phai_ui::ctl::NumericUpDown(recent).set_value(9);
        form::set_page(recent, "pages", 0);
        let startup_label = form::control(area, "label", "startup_label", "", t("On startup, open:"), Place { x: 258, y: 46, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(startup_label, "pages", 1);
        let startup = form::control(area, "combo", "startup", "", "", Place { x: 458, y: 46, w: 260, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_items(startup, &[t("Start Window"), t("Empty environment"), t("Most recent project")]);
        form::set_page(startup, "pages", 1);
        let updates = form::control(area, "checkbox", "updates", "", t("Check for a newer Phai Studio when it starts (once a day)"), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(updates, "pages", 1);
        let tabbed = form::control(area, "checkbox", "tabbed", "", t("Project and Properties as tabs along the bottom"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(tabbed, "pages", 2);
        let detect = form::control(area, "checkbox", "detect", "", t("Detect when a form is changed outside Phai Studio"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(detect, "pages", 3);
        let reload = form::control(area, "checkbox", "reload", "", t("Reload it without asking when it has no unsaved changes"), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(reload, "pages", 3);
        let errors_forward = form::control(area, "checkbox", "errors_forward", "", t("Bring the Error List forward when a build has errors or warnings"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(errors_forward, "pages", 4);
        let show_errors = form::control(area, "checkbox", "show_errors", "", t("Show errors in it"), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(show_errors, "pages", 4);
        let show_warnings = form::control(area, "checkbox", "show_warnings", "", t("Show warnings in it"), Place { x: 258, y: 114, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(show_warnings, "pages", 4);
        let note_1 = form::control(area, "label", "note_1", "muted", t("The two ticks are the Error List's own Errors and Warnings - changed there, they are kept too."), Place { x: 258, y: 148, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_1, "pages", 4);
        let note_2 = form::control(area, "label", "note_2", "muted", t("When a build ends (Behaviors):"), Place { x: 258, y: 182, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_2, "pages", 4);
        let first_error = form::control(area, "checkbox", "first_error", "", t("Open the first error when a build fails"), Place { x: 258, y: 216, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(first_error, "pages", 4);
        let build_sound = form::control(area, "checkbox", "build_sound", "", t("Play a sound when a build ends"), Place { x: 258, y: 250, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(build_sound, "pages", 4);
        let build_flash = form::control(area, "checkbox", "build_flash", "", t("Flash Phai Studio on the taskbar when a build ends behind other windows"), Place { x: 258, y: 284, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(build_flash, "pages", 4);
        let note_3 = form::control(area, "label", "note_3", "muted", t("Open in the panel below when Phai Studio starts:"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_3, "pages", 5);
        let start_tab_0 = form::control(area, "checkbox", "start_tab_0", "", t("Errors"), Place { x: 258, y: 80, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_0, "pages", 5);
        let start_tab_1 = form::control(area, "checkbox", "start_tab_1", "", t("Output"), Place { x: 515, y: 80, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_1, "pages", 5);
        let start_tab_2 = form::control(area, "checkbox", "start_tab_2", "", t("References"), Place { x: 258, y: 114, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_2, "pages", 5);
        let start_tab_3 = form::control(area, "checkbox", "start_tab_3", "", t("Locals"), Place { x: 515, y: 114, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_3, "pages", 5);
        let start_tab_4 = form::control(area, "checkbox", "start_tab_4", "", t("Call Stack"), Place { x: 258, y: 148, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_4, "pages", 5);
        let start_tab_5 = form::control(area, "checkbox", "start_tab_5", "", t("Results"), Place { x: 515, y: 148, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_5, "pages", 5);
        let start_tab_6 = form::control(area, "checkbox", "start_tab_6", "", t("Watch"), Place { x: 258, y: 182, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_6, "pages", 5);
        let start_tab_7 = form::control(area, "checkbox", "start_tab_7", "", t("Tests"), Place { x: 515, y: 182, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_7, "pages", 5);
        let start_tab_8 = form::control(area, "checkbox", "start_tab_8", "", t("Code Coverage"), Place { x: 258, y: 216, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_8, "pages", 5);
        let start_tab_9 = form::control(area, "checkbox", "start_tab_9", "", t("Terminal"), Place { x: 515, y: 216, w: 257, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(start_tab_9, "pages", 5);
        let remember_tabs = form::control(area, "checkbox", "remember_tabs", "", t("Open the tabs I left open, instead"), Place { x: 258, y: 250, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(remember_tabs, "pages", 5);
        let note_4 = form::control(area, "label", "note_4", "muted", t("The debugger's windows open when debugging. A closed tab: View > Other Windows."), Place { x: 258, y: 284, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_4, "pages", 5);
        let numbers = form::control(area, "checkbox", "numbers", "", t("Line numbers"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(numbers, "pages", 6);
        let lenses = form::control(area, "checkbox", "lenses", "", t("Reference counts after a function (CodeLens)"), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(lenses, "pages", 6);
        let braces = form::control(area, "checkbox", "braces", "", t("Highlight the matching bracket"), Place { x: 258, y: 114, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(braces, "pages", 6);
        let analyzer = form::control(area, "checkbox", "analyzer", "", t("rust-analyzer: completion, errors as you type, Go To Definition"), Place { x: 258, y: 148, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(analyzer, "pages", 6);
        let note_5 = form::control(area, "label", "note_5", "muted", t("Off: less memory and work in the background; the editor still colours and indents."), Place { x: 258, y: 182, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_5, "pages", 6);
        let tab_size_label = form::control(area, "label", "tab_size_label", "", t("Tab size:"), Place { x: 258, y: 46, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(tab_size_label, "pages", 7);
        let tab_size = form::control(area, "number", "tab_size", "", "", Place { x: 458, y: 46, w: 90, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_range(tab_size, 1, 16);
        phai_ui::ctl::NumericUpDown(tab_size).set_value(4);
        form::set_page(tab_size, "pages", 7);
        let indent_label = form::control(area, "label", "indent_label", "", t("Indent with:"), Place { x: 258, y: 80, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(indent_label, "pages", 7);
        let indent = form::control(area, "combo", "indent", "", "", Place { x: 458, y: 80, w: 260, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_items(indent, &[t("Insert spaces"), t("Keep tabs")]);
        form::set_page(indent, "pages", 7);
        let font_name_label = form::control(area, "label", "font_name_label", "", t("Font:"), Place { x: 258, y: 46, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(font_name_label, "pages", 8);
        let font_name = form::control(area, "combo", "font_name", "", "", Place { x: 458, y: 46, w: 260, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        phai_ui::props::editable(font_name, true);
        form::set_items(font_name, &[]);
        form::set_page(font_name, "pages", 8);
        let font_pt_label = form::control(area, "label", "font_pt_label", "", t("Size (points):"), Place { x: 258, y: 80, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(font_pt_label, "pages", 8);
        let font_pt = form::control(area, "number", "font_pt", "", "", Place { x: 458, y: 80, w: 90, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_range(font_pt, 6, 40);
        phai_ui::ctl::NumericUpDown(font_pt).set_value(10);
        form::set_page(font_pt, "pages", 8);
        let note_6 = form::control(area, "label", "note_6", "muted", t("A fixed-width font keeps code in columns."), Place { x: 258, y: 114, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_6, "pages", 8);
        let format = form::control(area, "checkbox", "format", "", t("Format a Rust file with rustfmt when it is saved"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(format, "pages", 9);
        let note_7 = form::control(area, "label", "note_7", "muted", t("Format Document (Ctrl+K, Ctrl+D) does it by hand."), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_7, "pages", 9);
        let note_8 = form::control(area, "label", "note_8", "muted", t("Servers for other kinds of file: their errors, completion, hover and Go To Definition."), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_8, "pages", 10);
        let srv_list = form::control(area, "list", "srv_list", "", "", Place { x: 258, y: 80, w: 514, h: 150, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_columns(srv_list, &[(t("File extensions"), 150), (t("Command line"), 330)]);
        form::set_page(srv_list, "pages", 10);
        let srv_ext_label = form::control(area, "label", "srv_ext_label", "", t("File extensions:"), Place { x: 258, y: 238, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(srv_ext_label, "pages", 10);
        let srv_ext = form::control(area, "edit", "srv_ext", "", "", Place { x: 458, y: 238, w: 314, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(srv_ext, "pages", 10);
        let srv_cmd_label = form::control(area, "label", "srv_cmd_label", "", t("Command line:"), Place { x: 258, y: 272, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(srv_cmd_label, "pages", 10);
        let srv_cmd = form::control(area, "edit", "srv_cmd", "", "", Place { x: 458, y: 272, w: 314, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(srv_cmd, "pages", 10);
        let srv_add = form::control(area, "button", "srv_add", "", t("Add"), Place { x: 458, y: 306, w: 96, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(srv_add, "pages", 10);
        let srv_remove = form::control(area, "button", "srv_remove", "", t("Remove"), Place { x: 562, y: 306, w: 96, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(srv_remove, "pages", 10);
        let note_9 = form::control(area, "label", "note_9", "muted", t("Like: .toml - taplo lsp stdio;  .sql - sqls;  .py - pyright-langserver --stdio"), Place { x: 258, y: 340, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_9, "pages", 10);
        let note_10 = form::control(area, "label", "note_10", "muted", t("The program must be installed - on PATH, or give its whole path."), Place { x: 258, y: 374, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_10, "pages", 10);
        let note_11 = form::control(area, "label", "note_11", "muted", t("Rust files are rust-analyzer's (Text Editor > General)."), Place { x: 258, y: 408, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_11, "pages", 10);
        let grid_label = form::control(area, "label", "grid_label", "", t("Grid size (pixels):"), Place { x: 258, y: 46, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(grid_label, "pages", 11);
        let grid = form::control(area, "number", "grid", "", "", Place { x: 458, y: 46, w: 90, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_range(grid, 1, 64);
        phai_ui::ctl::NumericUpDown(grid).set_value(4);
        form::set_page(grid, "pages", 11);
        let snap = form::control(area, "checkbox", "snap", "", t("Snap to grid"), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(snap, "pages", 11);
        let snaplines = form::control(area, "checkbox", "snaplines", "", t("Snaplines: line controls up with each other"), Place { x: 258, y: 114, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(snaplines, "pages", 11);
        let save_first = form::control(area, "checkbox", "save_first", "", t("Save changes before building"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(save_first, "pages", 12);
        let output = form::control(area, "checkbox", "output", "", t("Show Output when a build starts"), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(output, "pages", 12);
        let remember = form::control(area, "checkbox", "remember", "", t("Remember Debug or Release for next time"), Place { x: 258, y: 114, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(remember, "pages", 12);
        let cargo_label = form::control(area, "label", "cargo_label", "", t("cargo.exe:"), Place { x: 258, y: 148, w: 200, h: 26, anchor: "", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(cargo_label, "pages", 12);
        let cargo = form::control(area, "edit", "cargo", "", "", Place { x: 458, y: 148, w: 314, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(cargo, "pages", 12);
        let note_12 = form::control(area, "label", "note_12", "muted", t("Empty: found as usual - PATH, CARGO_HOME, then .cargo\\bin in your folder."), Place { x: 258, y: 182, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_12, "pages", 12);
        let git = form::control(area, "checkbox", "git", "", t("Take the Phai libraries from GitHub, at this Phai Studio's release"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(git, "pages", 13);
        let note_13 = form::control(area, "label", "note_13", "muted", t("Off: from this machine, beside Phai Studio."), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_13, "pages", 13);
        let note_14 = form::control(area, "label", "note_14", "muted", t("On: a project builds on any machine, the same next year."), Place { x: 258, y: 114, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_14, "pages", 13);
        let panic = form::control(area, "checkbox", "panic", "", t("Break when a Rust program panics"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(panic, "pages", 14);
        let note_15 = form::control(area, "label", "note_15", "muted", t("Which Windows exceptions stop it: Debug > Exception Settings."), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_15, "pages", 14);
        let blame = form::control(area, "checkbox", "blame", "", t("Show who last changed each line (blame)"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(blame, "pages", 15);
        let copilot = form::control(area, "checkbox", "copilot", "", t("Turn on GitHub Copilot: suggestions as you type, and Copilot in the AI Assistant"), Place { x: 258, y: 46, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(copilot, "pages", 16);
        let copilot_suggest = form::control(area, "checkbox", "copilot_suggest", "", t("Show Copilot's suggestions as you type (Tab takes one, Esc puts it away)"), Place { x: 258, y: 80, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(copilot_suggest, "pages", 16);
        let note_16 = form::control(area, "label", "note_16", "muted", t("Needs a GitHub account with Copilot - Copilot Free is enough (github.com/settings/copilot)."), Place { x: 258, y: 114, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_16, "pages", 16);
        let note_17 = form::control(area, "label", "note_17", "muted", t("Phai Studio gets GitHub's Copilot Language Server once (about 110 MB) and checks it."), Place { x: 258, y: 148, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_17, "pages", 16);
        let note_18 = form::control(area, "label", "note_18", "muted", t("Sign in from Copilot on the status bar; GitHub's server keeps the sign-in, not Phai Studio."), Place { x: 258, y: 182, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_18, "pages", 16);
        let note_19 = form::control(area, "label", "note_19", "muted", t("What Copilot does counts against your Copilot plan, under GitHub's terms."), Place { x: 258, y: 216, w: 514, h: 26, anchor: "left top right", dock: "none", within: (784, 500), phone: "read" });
        form::set_page(note_19, "pages", 16);
        let export = form::control(area, "button", "export", "", t("Export..."), Place { x: 12, y: 462, w: 96, h: 26, anchor: "left bottom", dock: "none", within: (784, 500), phone: "read" });
        let import = form::control(area, "button", "import", "", t("Import..."), Place { x: 116, y: 462, w: 96, h: 26, anchor: "left bottom", dock: "none", within: (784, 500), phone: "read" });
        let ok = form::control(area, "button", "ok", "primary", t("OK"), Place { x: 572, y: 462, w: 96, h: 26, anchor: "right bottom", dock: "none", within: (784, 500), phone: "read" });
        let cancel = form::control(area, "button", "cancel", "", t("Cancel"), Place { x: 676, y: 462, w: 96, h: 26, anchor: "right bottom", dock: "none", within: (784, 500), phone: "read" });
        let me: Me<E> = Rc::new(OnceCell::new());
        let ui = OptionsUi {
            hwnd,
            area,
            find: phai_ui::ctl::TextBox(find),
            tree: phai_ui::ctl::TreeView(tree),
            pages: phai_ui::ctl::TabControl(pages),
            heading: phai_ui::ctl::Label(heading),
            theme_label: phai_ui::ctl::Label(theme_label),
            theme: phai_ui::ctl::ComboBox(theme),
            language_label: phai_ui::ctl::Label(language_label),
            language: phai_ui::ctl::ComboBox(language),
            recent_label: phai_ui::ctl::Label(recent_label),
            recent: phai_ui::ctl::NumericUpDown(recent),
            startup_label: phai_ui::ctl::Label(startup_label),
            startup: phai_ui::ctl::ComboBox(startup),
            updates: phai_ui::ctl::CheckBox(updates),
            tabbed: phai_ui::ctl::CheckBox(tabbed),
            detect: phai_ui::ctl::CheckBox(detect),
            reload: phai_ui::ctl::CheckBox(reload),
            errors_forward: phai_ui::ctl::CheckBox(errors_forward),
            show_errors: phai_ui::ctl::CheckBox(show_errors),
            show_warnings: phai_ui::ctl::CheckBox(show_warnings),
            note_1: phai_ui::ctl::Label(note_1),
            note_2: phai_ui::ctl::Label(note_2),
            first_error: phai_ui::ctl::CheckBox(first_error),
            build_sound: phai_ui::ctl::CheckBox(build_sound),
            build_flash: phai_ui::ctl::CheckBox(build_flash),
            note_3: phai_ui::ctl::Label(note_3),
            start_tab_0: phai_ui::ctl::CheckBox(start_tab_0),
            start_tab_1: phai_ui::ctl::CheckBox(start_tab_1),
            start_tab_2: phai_ui::ctl::CheckBox(start_tab_2),
            start_tab_3: phai_ui::ctl::CheckBox(start_tab_3),
            start_tab_4: phai_ui::ctl::CheckBox(start_tab_4),
            start_tab_5: phai_ui::ctl::CheckBox(start_tab_5),
            start_tab_6: phai_ui::ctl::CheckBox(start_tab_6),
            start_tab_7: phai_ui::ctl::CheckBox(start_tab_7),
            start_tab_8: phai_ui::ctl::CheckBox(start_tab_8),
            start_tab_9: phai_ui::ctl::CheckBox(start_tab_9),
            remember_tabs: phai_ui::ctl::CheckBox(remember_tabs),
            note_4: phai_ui::ctl::Label(note_4),
            numbers: phai_ui::ctl::CheckBox(numbers),
            lenses: phai_ui::ctl::CheckBox(lenses),
            braces: phai_ui::ctl::CheckBox(braces),
            analyzer: phai_ui::ctl::CheckBox(analyzer),
            note_5: phai_ui::ctl::Label(note_5),
            tab_size_label: phai_ui::ctl::Label(tab_size_label),
            tab_size: phai_ui::ctl::NumericUpDown(tab_size),
            indent_label: phai_ui::ctl::Label(indent_label),
            indent: phai_ui::ctl::ComboBox(indent),
            font_name_label: phai_ui::ctl::Label(font_name_label),
            font_name: phai_ui::ctl::ComboBox(font_name),
            font_pt_label: phai_ui::ctl::Label(font_pt_label),
            font_pt: phai_ui::ctl::NumericUpDown(font_pt),
            note_6: phai_ui::ctl::Label(note_6),
            format: phai_ui::ctl::CheckBox(format),
            note_7: phai_ui::ctl::Label(note_7),
            note_8: phai_ui::ctl::Label(note_8),
            srv_list: phai_ui::ctl::ListView(srv_list),
            srv_ext_label: phai_ui::ctl::Label(srv_ext_label),
            srv_ext: phai_ui::ctl::TextBox(srv_ext),
            srv_cmd_label: phai_ui::ctl::Label(srv_cmd_label),
            srv_cmd: phai_ui::ctl::TextBox(srv_cmd),
            srv_add: phai_ui::ctl::Button(srv_add),
            srv_remove: phai_ui::ctl::Button(srv_remove),
            note_9: phai_ui::ctl::Label(note_9),
            note_10: phai_ui::ctl::Label(note_10),
            note_11: phai_ui::ctl::Label(note_11),
            grid_label: phai_ui::ctl::Label(grid_label),
            grid: phai_ui::ctl::NumericUpDown(grid),
            snap: phai_ui::ctl::CheckBox(snap),
            snaplines: phai_ui::ctl::CheckBox(snaplines),
            save_first: phai_ui::ctl::CheckBox(save_first),
            output: phai_ui::ctl::CheckBox(output),
            remember: phai_ui::ctl::CheckBox(remember),
            cargo_label: phai_ui::ctl::Label(cargo_label),
            cargo: phai_ui::ctl::TextBox(cargo),
            note_12: phai_ui::ctl::Label(note_12),
            git: phai_ui::ctl::CheckBox(git),
            note_13: phai_ui::ctl::Label(note_13),
            note_14: phai_ui::ctl::Label(note_14),
            panic: phai_ui::ctl::CheckBox(panic),
            note_15: phai_ui::ctl::Label(note_15),
            blame: phai_ui::ctl::CheckBox(blame),
            copilot: phai_ui::ctl::CheckBox(copilot),
            copilot_suggest: phai_ui::ctl::CheckBox(copilot_suggest),
            note_16: phai_ui::ctl::Label(note_16),
            note_17: phai_ui::ctl::Label(note_17),
            note_18: phai_ui::ctl::Label(note_18),
            note_19: phai_ui::ctl::Label(note_19),
            export: phai_ui::ctl::Button(export),
            import: phai_ui::ctl::Button(import),
            ok: phai_ui::ctl::Button(ok),
            cancel: phai_ui::ctl::Button(cancel),
        };
        form::on(ui.find.hwnd(), "input", call(&me, |e: &mut E, ui: &OptionsUi| e.find_changed(ui)));
        form::on(ui.tree.hwnd(), "change", call(&me, |e: &mut E, ui: &OptionsUi| e.page_chosen(ui)));
        form::on(ui.srv_list.hwnd(), "click", call(&me, |e: &mut E, ui: &OptionsUi| e.server_chosen(ui)));
        form::on(ui.srv_ext.hwnd(), "input", call(&me, |e: &mut E, ui: &OptionsUi| e.srv_ext_changed(ui)));
        form::on(ui.srv_cmd.hwnd(), "input", call(&me, |e: &mut E, ui: &OptionsUi| e.srv_cmd_changed(ui)));
        form::on(ui.srv_add.hwnd(), "click", call(&me, |e: &mut E, ui: &OptionsUi| e.srv_add_clicked(ui)));
        form::on(ui.srv_remove.hwnd(), "click", call(&me, |e: &mut E, ui: &OptionsUi| e.srv_remove_clicked(ui)));
        form::on(ui.export.hwnd(), "click", call(&me, |e: &mut E, ui: &OptionsUi| e.export_clicked(ui)));
        form::on(ui.import.hwnd(), "click", call(&me, |e: &mut E, ui: &OptionsUi| e.import_clicked(ui)));
        form::on(ui.ok.hwnd(), "click", call(&me, |e: &mut E, ui: &OptionsUi| e.ok_clicked(ui)));
        let host = Rc::new(RefCell::new(Host { ui, events }));
        let _ = me.set(Rc::downgrade(&host));
        form::set_dialog_result(host.borrow().ui.cancel.hwnd(), form::DialogResult::Cancel);
        form::set_default_buttons(hwnd, Some(host.borrow().ui.ok.hwnd()), Some(host.borrow().ui.cancel.hwnd()));
        {
            let me = me.clone();
            phai_ui::invoke::serve(hwnd, move |work: phai_ui::invoke::Work| {
                let Some(h) = me.get().and_then(|w| w.upgrade()) else { return None };
                let Ok(mut h) = h.try_borrow_mut() else { return Some(work) };
                let Host { ui, events } = &mut *h;
                work(events, ui);
                None
            });
        }
        {
            let mut h = host.borrow_mut();
            let Host { ui, events } = &mut *h;
            events.loaded(ui);
        }
        let mut shown = call(&me, |e: &mut E, ui: &OptionsUi| e.shown(ui));
        form::after_shown(move || shown());
        (hwnd, host)
    }
}
