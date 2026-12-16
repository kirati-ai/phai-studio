// Made by Phai Studio from options.phf - do not change this file; change the form.
// Everything here is written again on every save.

#![allow(dead_code, unused_imports, unused_variables, clippy::all)]

use phai_ui::controls;
use phai_ui::layout::{scale, unscale, Anchor, Dock, Item, Layout, Rect};
use phai_ui::text::t;
use phai_ui::theme;
use phai_ui::win::{self, wide};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{self, HFONT};
use windows::Win32::UI::WindowsAndMessaging as wm;

/// Every English sentence this window shows - for the project's Thai table and its test.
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

const ID_FIND_CHANGED: i32 = 1000;
const ID_PAGE_CHOSEN: i32 = 1001;
const ID_SERVER_CHOSEN: i32 = 1002;
const ID_SRV_EXT_CHANGED: i32 = 1003;
const ID_SRV_CMD_CHANGED: i32 = 1004;
const ID_SRV_ADD_CLICKED: i32 = 1005;
const ID_SRV_REMOVE_CLICKED: i32 = 1006;
const ID_EXPORT_CLICKED: i32 = 1007;
const ID_IMPORT_CLICKED: i32 = 1008;
const ID_OK_CLICKED: i32 = 1009;
const ID_TOOLBAR: i32 = 1999;
const CONTROL_FIND: i32 = 2000;
const CONTROL_TREE: i32 = 2001;
const CONTROL_PAGES: i32 = 2002;
const CONTROL_HEADING: i32 = 2003;
const CONTROL_THEME_LABEL: i32 = 2004;
const CONTROL_THEME: i32 = 2005;
const CONTROL_LANGUAGE_LABEL: i32 = 2006;
const CONTROL_LANGUAGE: i32 = 2007;
const CONTROL_RECENT_LABEL: i32 = 2008;
const CONTROL_RECENT: i32 = 2009;
const CONTROL_STARTUP_LABEL: i32 = 2010;
const CONTROL_STARTUP: i32 = 2011;
const CONTROL_UPDATES: i32 = 2012;
const CONTROL_TABBED: i32 = 2013;
const CONTROL_DETECT: i32 = 2014;
const CONTROL_RELOAD: i32 = 2015;
const CONTROL_ERRORS_FORWARD: i32 = 2016;
const CONTROL_SHOW_ERRORS: i32 = 2017;
const CONTROL_SHOW_WARNINGS: i32 = 2018;
const CONTROL_NOTE_1: i32 = 2019;
const CONTROL_NOTE_2: i32 = 2020;
const CONTROL_FIRST_ERROR: i32 = 2021;
const CONTROL_BUILD_SOUND: i32 = 2022;
const CONTROL_BUILD_FLASH: i32 = 2023;
const CONTROL_NOTE_3: i32 = 2024;
const CONTROL_START_TAB_0: i32 = 2025;
const CONTROL_START_TAB_1: i32 = 2026;
const CONTROL_START_TAB_2: i32 = 2027;
const CONTROL_START_TAB_3: i32 = 2028;
const CONTROL_START_TAB_4: i32 = 2029;
const CONTROL_START_TAB_5: i32 = 2030;
const CONTROL_START_TAB_6: i32 = 2031;
const CONTROL_START_TAB_7: i32 = 2032;
const CONTROL_START_TAB_8: i32 = 2033;
const CONTROL_START_TAB_9: i32 = 2034;
const CONTROL_REMEMBER_TABS: i32 = 2035;
const CONTROL_NOTE_4: i32 = 2036;
const CONTROL_NUMBERS: i32 = 2037;
const CONTROL_LENSES: i32 = 2038;
const CONTROL_BRACES: i32 = 2039;
const CONTROL_ANALYZER: i32 = 2040;
const CONTROL_NOTE_5: i32 = 2041;
const CONTROL_TAB_SIZE_LABEL: i32 = 2042;
const CONTROL_TAB_SIZE: i32 = 2043;
const CONTROL_INDENT_LABEL: i32 = 2044;
const CONTROL_INDENT: i32 = 2045;
const CONTROL_FONT_NAME_LABEL: i32 = 2046;
const CONTROL_FONT_NAME: i32 = 2047;
const CONTROL_FONT_PT_LABEL: i32 = 2048;
const CONTROL_FONT_PT: i32 = 2049;
const CONTROL_NOTE_6: i32 = 2050;
const CONTROL_FORMAT: i32 = 2051;
const CONTROL_NOTE_7: i32 = 2052;
const CONTROL_NOTE_8: i32 = 2053;
const CONTROL_SRV_LIST: i32 = 2054;
const CONTROL_SRV_EXT_LABEL: i32 = 2055;
const CONTROL_SRV_EXT: i32 = 2056;
const CONTROL_SRV_CMD_LABEL: i32 = 2057;
const CONTROL_SRV_CMD: i32 = 2058;
const CONTROL_SRV_ADD: i32 = 2059;
const CONTROL_SRV_REMOVE: i32 = 2060;
const CONTROL_NOTE_9: i32 = 2061;
const CONTROL_NOTE_10: i32 = 2062;
const CONTROL_NOTE_11: i32 = 2063;
const CONTROL_GRID_LABEL: i32 = 2064;
const CONTROL_GRID: i32 = 2065;
const CONTROL_SNAP: i32 = 2066;
const CONTROL_SNAPLINES: i32 = 2067;
const CONTROL_SAVE_FIRST: i32 = 2068;
const CONTROL_OUTPUT: i32 = 2069;
const CONTROL_REMEMBER: i32 = 2070;
const CONTROL_CARGO_LABEL: i32 = 2071;
const CONTROL_CARGO: i32 = 2072;
const CONTROL_NOTE_12: i32 = 2073;
const CONTROL_GIT: i32 = 2074;
const CONTROL_NOTE_13: i32 = 2075;
const CONTROL_NOTE_14: i32 = 2076;
const CONTROL_PANIC: i32 = 2077;
const CONTROL_NOTE_15: i32 = 2078;
const CONTROL_BLAME: i32 = 2079;
const CONTROL_COPILOT: i32 = 2080;
const CONTROL_COPILOT_SUGGEST: i32 = 2081;
const CONTROL_NOTE_16: i32 = 2082;
const CONTROL_NOTE_17: i32 = 2083;
const CONTROL_NOTE_18: i32 = 2084;
const CONTROL_NOTE_19: i32 = 2085;
const CONTROL_EXPORT: i32 = 2086;
const CONTROL_IMPORT: i32 = 2087;
const CONTROL_OK: i32 = 2088;
const CONTROL_CANCEL: i32 = 2089;

/// The window and every control in it, by the ids the form gives them.
pub struct OptionsUi {
    pub hwnd: HWND,
    pub font: HFONT,
    /// The TextBox `find` on this window: `ui.find.` lists what it can do.
    /// ไทย: TextBox ชื่อ find บนหน้าต่างนี้ - พิมพ์ ui.find. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub find: phai_ui::ctl::TextBox,
    /// The TreeView `tree` on this window: `ui.tree.` lists what it can do.
    /// ไทย: TreeView ชื่อ tree บนหน้าต่างนี้ - พิมพ์ ui.tree. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub tree: phai_ui::ctl::TreeView,
    /// The TabControl `pages` on this window: `ui.pages.` lists what it can do.
    /// ไทย: TabControl ชื่อ pages บนหน้าต่างนี้ - พิมพ์ ui.pages. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub pages: phai_ui::ctl::TabControl,
    /// The Label `heading` on this window: `ui.heading.` lists what it can do.
    /// ไทย: Label ชื่อ heading บนหน้าต่างนี้ - พิมพ์ ui.heading. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub heading: phai_ui::ctl::Label,
    /// The Label `theme_label` on this window: `ui.theme_label.` lists what it can do.
    /// ไทย: Label ชื่อ theme_label บนหน้าต่างนี้ - พิมพ์ ui.theme_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub theme_label: phai_ui::ctl::Label,
    /// The ComboBox `theme` on this window: `ui.theme.` lists what it can do.
    /// ไทย: ComboBox ชื่อ theme บนหน้าต่างนี้ - พิมพ์ ui.theme. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub theme: phai_ui::ctl::ComboBox,
    /// The Label `language_label` on this window: `ui.language_label.` lists what it can do.
    /// ไทย: Label ชื่อ language_label บนหน้าต่างนี้ - พิมพ์ ui.language_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub language_label: phai_ui::ctl::Label,
    /// The ComboBox `language` on this window: `ui.language.` lists what it can do.
    /// ไทย: ComboBox ชื่อ language บนหน้าต่างนี้ - พิมพ์ ui.language. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub language: phai_ui::ctl::ComboBox,
    /// The Label `recent_label` on this window: `ui.recent_label.` lists what it can do.
    /// ไทย: Label ชื่อ recent_label บนหน้าต่างนี้ - พิมพ์ ui.recent_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub recent_label: phai_ui::ctl::Label,
    /// The NumericUpDown `recent` on this window: `ui.recent.` lists what it can do.
    /// ไทย: NumericUpDown ชื่อ recent บนหน้าต่างนี้ - พิมพ์ ui.recent. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub recent: phai_ui::ctl::NumericUpDown,
    /// The Label `startup_label` on this window: `ui.startup_label.` lists what it can do.
    /// ไทย: Label ชื่อ startup_label บนหน้าต่างนี้ - พิมพ์ ui.startup_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub startup_label: phai_ui::ctl::Label,
    /// The ComboBox `startup` on this window: `ui.startup.` lists what it can do.
    /// ไทย: ComboBox ชื่อ startup บนหน้าต่างนี้ - พิมพ์ ui.startup. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub startup: phai_ui::ctl::ComboBox,
    /// The CheckBox `updates` on this window: `ui.updates.` lists what it can do.
    /// ไทย: CheckBox ชื่อ updates บนหน้าต่างนี้ - พิมพ์ ui.updates. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub updates: phai_ui::ctl::CheckBox,
    /// The CheckBox `tabbed` on this window: `ui.tabbed.` lists what it can do.
    /// ไทย: CheckBox ชื่อ tabbed บนหน้าต่างนี้ - พิมพ์ ui.tabbed. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub tabbed: phai_ui::ctl::CheckBox,
    /// The CheckBox `detect` on this window: `ui.detect.` lists what it can do.
    /// ไทย: CheckBox ชื่อ detect บนหน้าต่างนี้ - พิมพ์ ui.detect. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub detect: phai_ui::ctl::CheckBox,
    /// The CheckBox `reload` on this window: `ui.reload.` lists what it can do.
    /// ไทย: CheckBox ชื่อ reload บนหน้าต่างนี้ - พิมพ์ ui.reload. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub reload: phai_ui::ctl::CheckBox,
    /// The CheckBox `errors_forward` on this window: `ui.errors_forward.` lists what it can do.
    /// ไทย: CheckBox ชื่อ errors_forward บนหน้าต่างนี้ - พิมพ์ ui.errors_forward. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub errors_forward: phai_ui::ctl::CheckBox,
    /// The CheckBox `show_errors` on this window: `ui.show_errors.` lists what it can do.
    /// ไทย: CheckBox ชื่อ show_errors บนหน้าต่างนี้ - พิมพ์ ui.show_errors. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub show_errors: phai_ui::ctl::CheckBox,
    /// The CheckBox `show_warnings` on this window: `ui.show_warnings.` lists what it can do.
    /// ไทย: CheckBox ชื่อ show_warnings บนหน้าต่างนี้ - พิมพ์ ui.show_warnings. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub show_warnings: phai_ui::ctl::CheckBox,
    /// The Label `note_1` on this window: `ui.note_1.` lists what it can do.
    /// ไทย: Label ชื่อ note_1 บนหน้าต่างนี้ - พิมพ์ ui.note_1. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_1: phai_ui::ctl::Label,
    /// The Label `note_2` on this window: `ui.note_2.` lists what it can do.
    /// ไทย: Label ชื่อ note_2 บนหน้าต่างนี้ - พิมพ์ ui.note_2. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_2: phai_ui::ctl::Label,
    /// The CheckBox `first_error` on this window: `ui.first_error.` lists what it can do.
    /// ไทย: CheckBox ชื่อ first_error บนหน้าต่างนี้ - พิมพ์ ui.first_error. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub first_error: phai_ui::ctl::CheckBox,
    /// The CheckBox `build_sound` on this window: `ui.build_sound.` lists what it can do.
    /// ไทย: CheckBox ชื่อ build_sound บนหน้าต่างนี้ - พิมพ์ ui.build_sound. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub build_sound: phai_ui::ctl::CheckBox,
    /// The CheckBox `build_flash` on this window: `ui.build_flash.` lists what it can do.
    /// ไทย: CheckBox ชื่อ build_flash บนหน้าต่างนี้ - พิมพ์ ui.build_flash. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub build_flash: phai_ui::ctl::CheckBox,
    /// The Label `note_3` on this window: `ui.note_3.` lists what it can do.
    /// ไทย: Label ชื่อ note_3 บนหน้าต่างนี้ - พิมพ์ ui.note_3. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_3: phai_ui::ctl::Label,
    /// The CheckBox `start_tab_0` on this window: `ui.start_tab_0.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_0 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_0. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_0: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_1` on this window: `ui.start_tab_1.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_1 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_1. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_1: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_2` on this window: `ui.start_tab_2.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_2 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_2. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_2: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_3` on this window: `ui.start_tab_3.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_3 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_3. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_3: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_4` on this window: `ui.start_tab_4.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_4 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_4. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_4: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_5` on this window: `ui.start_tab_5.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_5 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_5. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_5: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_6` on this window: `ui.start_tab_6.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_6 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_6. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_6: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_7` on this window: `ui.start_tab_7.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_7 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_7. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_7: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_8` on this window: `ui.start_tab_8.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_8 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_8. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_8: phai_ui::ctl::CheckBox,
    /// The CheckBox `start_tab_9` on this window: `ui.start_tab_9.` lists what it can do.
    /// ไทย: CheckBox ชื่อ start_tab_9 บนหน้าต่างนี้ - พิมพ์ ui.start_tab_9. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub start_tab_9: phai_ui::ctl::CheckBox,
    /// The CheckBox `remember_tabs` on this window: `ui.remember_tabs.` lists what it can do.
    /// ไทย: CheckBox ชื่อ remember_tabs บนหน้าต่างนี้ - พิมพ์ ui.remember_tabs. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub remember_tabs: phai_ui::ctl::CheckBox,
    /// The Label `note_4` on this window: `ui.note_4.` lists what it can do.
    /// ไทย: Label ชื่อ note_4 บนหน้าต่างนี้ - พิมพ์ ui.note_4. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_4: phai_ui::ctl::Label,
    /// The CheckBox `numbers` on this window: `ui.numbers.` lists what it can do.
    /// ไทย: CheckBox ชื่อ numbers บนหน้าต่างนี้ - พิมพ์ ui.numbers. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub numbers: phai_ui::ctl::CheckBox,
    /// The CheckBox `lenses` on this window: `ui.lenses.` lists what it can do.
    /// ไทย: CheckBox ชื่อ lenses บนหน้าต่างนี้ - พิมพ์ ui.lenses. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub lenses: phai_ui::ctl::CheckBox,
    /// The CheckBox `braces` on this window: `ui.braces.` lists what it can do.
    /// ไทย: CheckBox ชื่อ braces บนหน้าต่างนี้ - พิมพ์ ui.braces. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub braces: phai_ui::ctl::CheckBox,
    /// The CheckBox `analyzer` on this window: `ui.analyzer.` lists what it can do.
    /// ไทย: CheckBox ชื่อ analyzer บนหน้าต่างนี้ - พิมพ์ ui.analyzer. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub analyzer: phai_ui::ctl::CheckBox,
    /// The Label `note_5` on this window: `ui.note_5.` lists what it can do.
    /// ไทย: Label ชื่อ note_5 บนหน้าต่างนี้ - พิมพ์ ui.note_5. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_5: phai_ui::ctl::Label,
    /// The Label `tab_size_label` on this window: `ui.tab_size_label.` lists what it can do.
    /// ไทย: Label ชื่อ tab_size_label บนหน้าต่างนี้ - พิมพ์ ui.tab_size_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub tab_size_label: phai_ui::ctl::Label,
    /// The NumericUpDown `tab_size` on this window: `ui.tab_size.` lists what it can do.
    /// ไทย: NumericUpDown ชื่อ tab_size บนหน้าต่างนี้ - พิมพ์ ui.tab_size. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub tab_size: phai_ui::ctl::NumericUpDown,
    /// The Label `indent_label` on this window: `ui.indent_label.` lists what it can do.
    /// ไทย: Label ชื่อ indent_label บนหน้าต่างนี้ - พิมพ์ ui.indent_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub indent_label: phai_ui::ctl::Label,
    /// The ComboBox `indent` on this window: `ui.indent.` lists what it can do.
    /// ไทย: ComboBox ชื่อ indent บนหน้าต่างนี้ - พิมพ์ ui.indent. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub indent: phai_ui::ctl::ComboBox,
    /// The Label `font_name_label` on this window: `ui.font_name_label.` lists what it can do.
    /// ไทย: Label ชื่อ font_name_label บนหน้าต่างนี้ - พิมพ์ ui.font_name_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub font_name_label: phai_ui::ctl::Label,
    /// The ComboBox `font_name` on this window: `ui.font_name.` lists what it can do.
    /// ไทย: ComboBox ชื่อ font_name บนหน้าต่างนี้ - พิมพ์ ui.font_name. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub font_name: phai_ui::ctl::ComboBox,
    /// The Label `font_pt_label` on this window: `ui.font_pt_label.` lists what it can do.
    /// ไทย: Label ชื่อ font_pt_label บนหน้าต่างนี้ - พิมพ์ ui.font_pt_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub font_pt_label: phai_ui::ctl::Label,
    /// The NumericUpDown `font_pt` on this window: `ui.font_pt.` lists what it can do.
    /// ไทย: NumericUpDown ชื่อ font_pt บนหน้าต่างนี้ - พิมพ์ ui.font_pt. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub font_pt: phai_ui::ctl::NumericUpDown,
    /// The Label `note_6` on this window: `ui.note_6.` lists what it can do.
    /// ไทย: Label ชื่อ note_6 บนหน้าต่างนี้ - พิมพ์ ui.note_6. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_6: phai_ui::ctl::Label,
    /// The CheckBox `format` on this window: `ui.format.` lists what it can do.
    /// ไทย: CheckBox ชื่อ format บนหน้าต่างนี้ - พิมพ์ ui.format. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub format: phai_ui::ctl::CheckBox,
    /// The Label `note_7` on this window: `ui.note_7.` lists what it can do.
    /// ไทย: Label ชื่อ note_7 บนหน้าต่างนี้ - พิมพ์ ui.note_7. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_7: phai_ui::ctl::Label,
    /// The Label `note_8` on this window: `ui.note_8.` lists what it can do.
    /// ไทย: Label ชื่อ note_8 บนหน้าต่างนี้ - พิมพ์ ui.note_8. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_8: phai_ui::ctl::Label,
    /// The ListView `srv_list` on this window: `ui.srv_list.` lists what it can do.
    /// ไทย: ListView ชื่อ srv_list บนหน้าต่างนี้ - พิมพ์ ui.srv_list. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub srv_list: phai_ui::ctl::ListView,
    /// The Label `srv_ext_label` on this window: `ui.srv_ext_label.` lists what it can do.
    /// ไทย: Label ชื่อ srv_ext_label บนหน้าต่างนี้ - พิมพ์ ui.srv_ext_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub srv_ext_label: phai_ui::ctl::Label,
    /// The TextBox `srv_ext` on this window: `ui.srv_ext.` lists what it can do.
    /// ไทย: TextBox ชื่อ srv_ext บนหน้าต่างนี้ - พิมพ์ ui.srv_ext. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub srv_ext: phai_ui::ctl::TextBox,
    /// The Label `srv_cmd_label` on this window: `ui.srv_cmd_label.` lists what it can do.
    /// ไทย: Label ชื่อ srv_cmd_label บนหน้าต่างนี้ - พิมพ์ ui.srv_cmd_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub srv_cmd_label: phai_ui::ctl::Label,
    /// The TextBox `srv_cmd` on this window: `ui.srv_cmd.` lists what it can do.
    /// ไทย: TextBox ชื่อ srv_cmd บนหน้าต่างนี้ - พิมพ์ ui.srv_cmd. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub srv_cmd: phai_ui::ctl::TextBox,
    /// The Button `srv_add` on this window: `ui.srv_add.` lists what it can do.
    /// ไทย: Button ชื่อ srv_add บนหน้าต่างนี้ - พิมพ์ ui.srv_add. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub srv_add: phai_ui::ctl::Button,
    /// The Button `srv_remove` on this window: `ui.srv_remove.` lists what it can do.
    /// ไทย: Button ชื่อ srv_remove บนหน้าต่างนี้ - พิมพ์ ui.srv_remove. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub srv_remove: phai_ui::ctl::Button,
    /// The Label `note_9` on this window: `ui.note_9.` lists what it can do.
    /// ไทย: Label ชื่อ note_9 บนหน้าต่างนี้ - พิมพ์ ui.note_9. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_9: phai_ui::ctl::Label,
    /// The Label `note_10` on this window: `ui.note_10.` lists what it can do.
    /// ไทย: Label ชื่อ note_10 บนหน้าต่างนี้ - พิมพ์ ui.note_10. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_10: phai_ui::ctl::Label,
    /// The Label `note_11` on this window: `ui.note_11.` lists what it can do.
    /// ไทย: Label ชื่อ note_11 บนหน้าต่างนี้ - พิมพ์ ui.note_11. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_11: phai_ui::ctl::Label,
    /// The Label `grid_label` on this window: `ui.grid_label.` lists what it can do.
    /// ไทย: Label ชื่อ grid_label บนหน้าต่างนี้ - พิมพ์ ui.grid_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub grid_label: phai_ui::ctl::Label,
    /// The NumericUpDown `grid` on this window: `ui.grid.` lists what it can do.
    /// ไทย: NumericUpDown ชื่อ grid บนหน้าต่างนี้ - พิมพ์ ui.grid. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub grid: phai_ui::ctl::NumericUpDown,
    /// The CheckBox `snap` on this window: `ui.snap.` lists what it can do.
    /// ไทย: CheckBox ชื่อ snap บนหน้าต่างนี้ - พิมพ์ ui.snap. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub snap: phai_ui::ctl::CheckBox,
    /// The CheckBox `snaplines` on this window: `ui.snaplines.` lists what it can do.
    /// ไทย: CheckBox ชื่อ snaplines บนหน้าต่างนี้ - พิมพ์ ui.snaplines. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub snaplines: phai_ui::ctl::CheckBox,
    /// The CheckBox `save_first` on this window: `ui.save_first.` lists what it can do.
    /// ไทย: CheckBox ชื่อ save_first บนหน้าต่างนี้ - พิมพ์ ui.save_first. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub save_first: phai_ui::ctl::CheckBox,
    /// The CheckBox `output` on this window: `ui.output.` lists what it can do.
    /// ไทย: CheckBox ชื่อ output บนหน้าต่างนี้ - พิมพ์ ui.output. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub output: phai_ui::ctl::CheckBox,
    /// The CheckBox `remember` on this window: `ui.remember.` lists what it can do.
    /// ไทย: CheckBox ชื่อ remember บนหน้าต่างนี้ - พิมพ์ ui.remember. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub remember: phai_ui::ctl::CheckBox,
    /// The Label `cargo_label` on this window: `ui.cargo_label.` lists what it can do.
    /// ไทย: Label ชื่อ cargo_label บนหน้าต่างนี้ - พิมพ์ ui.cargo_label. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub cargo_label: phai_ui::ctl::Label,
    /// The TextBox `cargo` on this window: `ui.cargo.` lists what it can do.
    /// ไทย: TextBox ชื่อ cargo บนหน้าต่างนี้ - พิมพ์ ui.cargo. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub cargo: phai_ui::ctl::TextBox,
    /// The Label `note_12` on this window: `ui.note_12.` lists what it can do.
    /// ไทย: Label ชื่อ note_12 บนหน้าต่างนี้ - พิมพ์ ui.note_12. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_12: phai_ui::ctl::Label,
    /// The CheckBox `git` on this window: `ui.git.` lists what it can do.
    /// ไทย: CheckBox ชื่อ git บนหน้าต่างนี้ - พิมพ์ ui.git. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub git: phai_ui::ctl::CheckBox,
    /// The Label `note_13` on this window: `ui.note_13.` lists what it can do.
    /// ไทย: Label ชื่อ note_13 บนหน้าต่างนี้ - พิมพ์ ui.note_13. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_13: phai_ui::ctl::Label,
    /// The Label `note_14` on this window: `ui.note_14.` lists what it can do.
    /// ไทย: Label ชื่อ note_14 บนหน้าต่างนี้ - พิมพ์ ui.note_14. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_14: phai_ui::ctl::Label,
    /// The CheckBox `panic` on this window: `ui.panic.` lists what it can do.
    /// ไทย: CheckBox ชื่อ panic บนหน้าต่างนี้ - พิมพ์ ui.panic. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub panic: phai_ui::ctl::CheckBox,
    /// The Label `note_15` on this window: `ui.note_15.` lists what it can do.
    /// ไทย: Label ชื่อ note_15 บนหน้าต่างนี้ - พิมพ์ ui.note_15. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_15: phai_ui::ctl::Label,
    /// The CheckBox `blame` on this window: `ui.blame.` lists what it can do.
    /// ไทย: CheckBox ชื่อ blame บนหน้าต่างนี้ - พิมพ์ ui.blame. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub blame: phai_ui::ctl::CheckBox,
    /// The CheckBox `copilot` on this window: `ui.copilot.` lists what it can do.
    /// ไทย: CheckBox ชื่อ copilot บนหน้าต่างนี้ - พิมพ์ ui.copilot. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub copilot: phai_ui::ctl::CheckBox,
    /// The CheckBox `copilot_suggest` on this window: `ui.copilot_suggest.` lists what it can do.
    /// ไทย: CheckBox ชื่อ copilot_suggest บนหน้าต่างนี้ - พิมพ์ ui.copilot_suggest. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub copilot_suggest: phai_ui::ctl::CheckBox,
    /// The Label `note_16` on this window: `ui.note_16.` lists what it can do.
    /// ไทย: Label ชื่อ note_16 บนหน้าต่างนี้ - พิมพ์ ui.note_16. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_16: phai_ui::ctl::Label,
    /// The Label `note_17` on this window: `ui.note_17.` lists what it can do.
    /// ไทย: Label ชื่อ note_17 บนหน้าต่างนี้ - พิมพ์ ui.note_17. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_17: phai_ui::ctl::Label,
    /// The Label `note_18` on this window: `ui.note_18.` lists what it can do.
    /// ไทย: Label ชื่อ note_18 บนหน้าต่างนี้ - พิมพ์ ui.note_18. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_18: phai_ui::ctl::Label,
    /// The Label `note_19` on this window: `ui.note_19.` lists what it can do.
    /// ไทย: Label ชื่อ note_19 บนหน้าต่างนี้ - พิมพ์ ui.note_19. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub note_19: phai_ui::ctl::Label,
    /// The Button `export` on this window: `ui.export.` lists what it can do.
    /// ไทย: Button ชื่อ export บนหน้าต่างนี้ - พิมพ์ ui.export. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub export: phai_ui::ctl::Button,
    /// The Button `import` on this window: `ui.import.` lists what it can do.
    /// ไทย: Button ชื่อ import บนหน้าต่างนี้ - พิมพ์ ui.import. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub import: phai_ui::ctl::Button,
    /// The Button `ok` on this window: `ui.ok.` lists what it can do.
    /// ไทย: Button ชื่อ ok บนหน้าต่างนี้ - พิมพ์ ui.ok. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub ok: phai_ui::ctl::Button,
    /// The Button `cancel` on this window: `ui.cancel.` lists what it can do.
    /// ไทย: Button ชื่อ cancel บนหน้าต่างนี้ - พิมพ์ ui.cancel. แล้วเลือกได้ว่ามันทำอะไรได้บ้าง
    pub cancel: phai_ui::ctl::Button,
    layout: Layout,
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
    /// The program's main window: the program ends with it.
    main: bool,
}

impl OptionsUi {
    /// Makes the window and runs it until it is closed.
    pub fn run<E: OptionsEvents + 'static>(events: E) {
        let hwnd = Self::create(events);
        win::run_loop(Some(hwnd));
    }

    /// Makes the window and shows it; the caller runs the message loop.
    pub fn create<E: OptionsEvents + 'static>(events: E) -> HWND {
        Self::make(None, events)
    }

    /// Opens this window inside `parent`, an MDI container (`is_mdi_container`), as WinForms'
    /// `MdiParent` and `Show()`; it closes with it.
    pub fn show_mdi_child<E: OptionsEvents + 'static>(parent: HWND, events: E) -> HWND {
        phai_ui::mdi::set_next_parent(parent);
        Self::make(Some(parent), events)
    }

    /// Shows this window beside `owner` (another window of the program) and returns at once,
    /// as `Show()` in WinForms. Closing it leaves the program running.
    pub fn show<E: OptionsEvents + 'static>(owner: HWND, events: E) -> HWND {
        Self::make(Some(owner), events)
    }

    /// Shows this window over `owner` and waits until it is closed, `owner` taking no input
    /// meanwhile - as `ShowDialog()` in WinForms. What it answers: the DialogResult of the
    /// button that closed it, or `Cancel`.
    pub fn show_dialog<E: OptionsEvents + 'static>(owner: HWND, events: E) -> phai_ui::form::DialogResult {
        let hwnd = Self::make(Some(owner), events);
        win::modal_loop(hwnd, owner);
        phai_ui::form::take_result(hwnd)
    }

    /// As [`Self::show_dialog`], `events` given back when the window has closed - to read what
    /// was typed in it, as a WinForms form's fields after `ShowDialog()`:
    /// `if let (DialogResult::Ok, Some(f)) = Ui::show_dialog_for(owner, f) { f.answer }`.
    pub fn show_dialog_for<E: OptionsEvents + 'static>(owner: HWND, events: E) -> (phai_ui::form::DialogResult, Option<E>) {
        let hwnd = Self::make(Some(owner), events);
        phai_ui::form::want_back(hwnd);
        win::modal_loop(hwnd, owner);
        (phai_ui::form::take_result(hwnd), phai_ui::form::take_kept::<E>(hwnd))
    }

    fn make<E: OptionsEvents + 'static>(owner: Option<HWND>, events: E) -> HWND {
        win::init();
        let class = win::register("Phai.Options", Some(proc_::<E>), None);
        let title = wide(t("Options"));
        let (style, ex) = phai_ui::form::frame("sizable", false, false, true, false);
        let main = owner.is_none();
        let over = owner;
        // ShowInTaskbar = false: owned by a hidden window, which Windows gives no button.
        let owner = owner.or_else(|| Some(phai_ui::form::hidden_owner()));
        unsafe {
            // Inside an MDI container when show_mdi_child asked; a window of its own otherwise.
            let mdi_frame = phai_ui::mdi::take_next();
            let hwnd = match mdi_frame {
                Some(frame) => phai_ui::mdi::create_child(frame, &class, &title, style),
                None => wm::CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), style, wm::CW_USEDEFAULT, wm::CW_USEDEFAULT, 100, 100, owner, None, Some(win::instance()), None).unwrap_or_default(),
            };
            let ui = Self::build(hwnd);
            let mut host = Box::new(Host { ui, events, main });
            host.events.loaded(&host.ui);
            let shown = win::visible_flag(host.ui.pages.hwnd());
            host.ui.show_page(if shown { host.ui.pages.selected_index() } else { usize::MAX });
            win::set_state(hwnd, host);
            win::theme_frame(hwnd);
            let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;
            let ex = wm::GetWindowLongW(hwnd, wm::GWL_EXSTYLE) as u32;
            let mut r = RECT { left: 0, top: 0, right: win::px(hwnd, 784), bottom: win::px(hwnd, 500) };
            let _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, wm::WINDOW_STYLE(style), false, wm::WINDOW_EX_STYLE(ex), win::dpi(hwnd) as u32);
            let _ = wm::SetWindowPos(hwnd, None, 0, 0, r.right - r.left, r.bottom - r.top, wm::SWP_NOMOVE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);
            if mdi_frame.is_some() {
                // Windows places a child form inside its container.
            } else if let Some(o) = over {
                win::center_on(hwnd, o);
            } else {
                win::center_on_screen(hwnd);
            }
            if mdi_frame.is_some() {
                win::show(hwnd, true);
            } else {
                win::show_top(hwnd);
            }
            let _ = wm::PostMessageW(Some(hwnd), phai_ui::events::WM_SHOWN, WPARAM(0), LPARAM(0));
            // F12 in a debug build: the Live Inspector, which saves into the form.
            #[cfg(debug_assertions)]
            phai_ui::inspect::attach(hwnd, std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/options.phf")));
            hwnd
        }
    }

    fn build(hwnd: HWND) -> OptionsUi {
        let font = win::font(hwnd, 0, false);
        let dpi = win::dpi(hwnd);
        #[allow(unused_mut)]
        let mut layout = Layout::new((784, 500));
        let find = win::edit(hwnd, "", CONTROL_FIND, font, false);
        win::set_css(find, "", "find");
        phai_ui::props::placeholder(find, t("Search Options"));
        layout.add(find, Item { bounds: Rect::new(12, 12, 230, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let tree = { let h = win::tree(hwnd, CONTROL_TREE, font); win::tree_items(h, &[]); h };
        win::set_css(tree, "", "tree");
        layout.add(tree, Item { bounds: Rect::new(12, 46, 230, 408), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: true } });
        let pages = controls::tabs(hwnd, CONTROL_PAGES, font, &[t("General"), t("Startup"), t("Tabs and Windows"), t("Documents"), t("Error List"), t("Other Windows"), t("General"), t("Tabs"), t("Font"), t("Formatting"), t("Language Servers"), t("General"), t("Build and Run"), t("Phai libraries"), t("General"), t("Git"), t("General")]);
        win::set_css(pages, "", "pages");
        phai_ui::props::tab_strip(pages, false);
        layout.add(pages, Item { bounds: Rect::new(228, 462, 328, 26), dock: Dock::None, anchor: Anchor { left: true, top: false, right: true, bottom: true } });
        let heading = win::label(hwnd, t(""), CONTROL_HEADING, font);
        win::set_css(heading, "", "heading");
        let _ = win::set_own_style(heading, "font-weight: bold");
        layout.add(heading, Item { bounds: Rect::new(258, 12, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let theme_label = win::label(hwnd, t("Color theme:"), CONTROL_THEME_LABEL, font);
        win::set_css(theme_label, "", "theme_label");
        layout.add(theme_label, Item { bounds: Rect::new(258, 46, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let theme = win::combo_with(hwnd, CONTROL_THEME, font, &[t("Use Windows setting"), t("Light"), t("Dark")], false);
        win::set_css(theme, "", "theme");
        layout.add(theme, Item { bounds: Rect::new(458, 46, 260, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let language_label = win::label(hwnd, t("Language:"), CONTROL_LANGUAGE_LABEL, font);
        win::set_css(language_label, "", "language_label");
        layout.add(language_label, Item { bounds: Rect::new(258, 80, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let language = win::combo_with(hwnd, CONTROL_LANGUAGE, font, &[], false);
        win::set_css(language, "", "language");
        layout.add(language, Item { bounds: Rect::new(458, 80, 260, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let recent_label = win::label(hwnd, t("Items in recently used lists:"), CONTROL_RECENT_LABEL, font);
        win::set_css(recent_label, "", "recent_label");
        layout.add(recent_label, Item { bounds: Rect::new(258, 114, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let recent = win::number(hwnd, CONTROL_RECENT, font, 1, 9, 9);
        win::set_css(recent, "", "recent");
        layout.add(recent, Item { bounds: Rect::new(458, 114, 90, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let startup_label = win::label(hwnd, t("On startup, open:"), CONTROL_STARTUP_LABEL, font);
        win::set_css(startup_label, "", "startup_label");
        win::show_on_page(startup_label, false);
        layout.add(startup_label, Item { bounds: Rect::new(258, 46, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let startup = win::combo_with(hwnd, CONTROL_STARTUP, font, &[t("Start Window"), t("Empty environment"), t("Most recent project")], false);
        win::set_css(startup, "", "startup");
        win::show_on_page(startup, false);
        layout.add(startup, Item { bounds: Rect::new(458, 46, 260, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let updates = win::checkbox(hwnd, t("Check for a newer Phai Studio when it starts (once a day)"), CONTROL_UPDATES, font, false);
        win::set_css(updates, "", "updates");
        win::show_on_page(updates, false);
        layout.add(updates, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let tabbed = win::checkbox(hwnd, t("Project and Properties as tabs along the bottom"), CONTROL_TABBED, font, false);
        win::set_css(tabbed, "", "tabbed");
        win::show_on_page(tabbed, false);
        layout.add(tabbed, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let detect = win::checkbox(hwnd, t("Detect when a form is changed outside Phai Studio"), CONTROL_DETECT, font, false);
        win::set_css(detect, "", "detect");
        win::show_on_page(detect, false);
        layout.add(detect, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let reload = win::checkbox(hwnd, t("Reload it without asking when it has no unsaved changes"), CONTROL_RELOAD, font, false);
        win::set_css(reload, "", "reload");
        win::show_on_page(reload, false);
        layout.add(reload, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let errors_forward = win::checkbox(hwnd, t("Bring the Error List forward when a build has errors or warnings"), CONTROL_ERRORS_FORWARD, font, false);
        win::set_css(errors_forward, "", "errors_forward");
        win::show_on_page(errors_forward, false);
        layout.add(errors_forward, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let show_errors = win::checkbox(hwnd, t("Show errors in it"), CONTROL_SHOW_ERRORS, font, false);
        win::set_css(show_errors, "", "show_errors");
        win::show_on_page(show_errors, false);
        layout.add(show_errors, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let show_warnings = win::checkbox(hwnd, t("Show warnings in it"), CONTROL_SHOW_WARNINGS, font, false);
        win::set_css(show_warnings, "", "show_warnings");
        win::show_on_page(show_warnings, false);
        layout.add(show_warnings, Item { bounds: Rect::new(258, 114, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_1 = win::label(hwnd, t("The two ticks are the Error List's own Errors and Warnings - changed there, they are kept too."), CONTROL_NOTE_1, font);
        win::set_css(note_1, "muted", "note_1");
        win::show_on_page(note_1, false);
        layout.add(note_1, Item { bounds: Rect::new(258, 148, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_2 = win::label(hwnd, t("When a build ends (Behaviors):"), CONTROL_NOTE_2, font);
        win::set_css(note_2, "muted", "note_2");
        win::show_on_page(note_2, false);
        layout.add(note_2, Item { bounds: Rect::new(258, 182, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let first_error = win::checkbox(hwnd, t("Open the first error when a build fails"), CONTROL_FIRST_ERROR, font, false);
        win::set_css(first_error, "", "first_error");
        win::show_on_page(first_error, false);
        layout.add(first_error, Item { bounds: Rect::new(258, 216, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let build_sound = win::checkbox(hwnd, t("Play a sound when a build ends"), CONTROL_BUILD_SOUND, font, false);
        win::set_css(build_sound, "", "build_sound");
        win::show_on_page(build_sound, false);
        layout.add(build_sound, Item { bounds: Rect::new(258, 250, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let build_flash = win::checkbox(hwnd, t("Flash Phai Studio on the taskbar when a build ends behind other windows"), CONTROL_BUILD_FLASH, font, false);
        win::set_css(build_flash, "", "build_flash");
        win::show_on_page(build_flash, false);
        layout.add(build_flash, Item { bounds: Rect::new(258, 284, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_3 = win::label(hwnd, t("Open in the panel below when Phai Studio starts:"), CONTROL_NOTE_3, font);
        win::set_css(note_3, "muted", "note_3");
        win::show_on_page(note_3, false);
        layout.add(note_3, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let start_tab_0 = win::checkbox(hwnd, t("Errors"), CONTROL_START_TAB_0, font, false);
        win::set_css(start_tab_0, "", "start_tab_0");
        win::show_on_page(start_tab_0, false);
        layout.add(start_tab_0, Item { bounds: Rect::new(258, 80, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_1 = win::checkbox(hwnd, t("Output"), CONTROL_START_TAB_1, font, false);
        win::set_css(start_tab_1, "", "start_tab_1");
        win::show_on_page(start_tab_1, false);
        layout.add(start_tab_1, Item { bounds: Rect::new(515, 80, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_2 = win::checkbox(hwnd, t("References"), CONTROL_START_TAB_2, font, false);
        win::set_css(start_tab_2, "", "start_tab_2");
        win::show_on_page(start_tab_2, false);
        layout.add(start_tab_2, Item { bounds: Rect::new(258, 114, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_3 = win::checkbox(hwnd, t("Locals"), CONTROL_START_TAB_3, font, false);
        win::set_css(start_tab_3, "", "start_tab_3");
        win::show_on_page(start_tab_3, false);
        layout.add(start_tab_3, Item { bounds: Rect::new(515, 114, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_4 = win::checkbox(hwnd, t("Call Stack"), CONTROL_START_TAB_4, font, false);
        win::set_css(start_tab_4, "", "start_tab_4");
        win::show_on_page(start_tab_4, false);
        layout.add(start_tab_4, Item { bounds: Rect::new(258, 148, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_5 = win::checkbox(hwnd, t("Results"), CONTROL_START_TAB_5, font, false);
        win::set_css(start_tab_5, "", "start_tab_5");
        win::show_on_page(start_tab_5, false);
        layout.add(start_tab_5, Item { bounds: Rect::new(515, 148, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_6 = win::checkbox(hwnd, t("Watch"), CONTROL_START_TAB_6, font, false);
        win::set_css(start_tab_6, "", "start_tab_6");
        win::show_on_page(start_tab_6, false);
        layout.add(start_tab_6, Item { bounds: Rect::new(258, 182, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_7 = win::checkbox(hwnd, t("Tests"), CONTROL_START_TAB_7, font, false);
        win::set_css(start_tab_7, "", "start_tab_7");
        win::show_on_page(start_tab_7, false);
        layout.add(start_tab_7, Item { bounds: Rect::new(515, 182, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_8 = win::checkbox(hwnd, t("Code Coverage"), CONTROL_START_TAB_8, font, false);
        win::set_css(start_tab_8, "", "start_tab_8");
        win::show_on_page(start_tab_8, false);
        layout.add(start_tab_8, Item { bounds: Rect::new(258, 216, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let start_tab_9 = win::checkbox(hwnd, t("Terminal"), CONTROL_START_TAB_9, font, false);
        win::set_css(start_tab_9, "", "start_tab_9");
        win::show_on_page(start_tab_9, false);
        layout.add(start_tab_9, Item { bounds: Rect::new(515, 216, 257, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let remember_tabs = win::checkbox(hwnd, t("Open the tabs I left open, instead"), CONTROL_REMEMBER_TABS, font, false);
        win::set_css(remember_tabs, "", "remember_tabs");
        win::show_on_page(remember_tabs, false);
        layout.add(remember_tabs, Item { bounds: Rect::new(258, 250, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_4 = win::label(hwnd, t("The debugger's windows open when debugging. A closed tab: View > Other Windows."), CONTROL_NOTE_4, font);
        win::set_css(note_4, "muted", "note_4");
        win::show_on_page(note_4, false);
        layout.add(note_4, Item { bounds: Rect::new(258, 284, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let numbers = win::checkbox(hwnd, t("Line numbers"), CONTROL_NUMBERS, font, false);
        win::set_css(numbers, "", "numbers");
        win::show_on_page(numbers, false);
        layout.add(numbers, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let lenses = win::checkbox(hwnd, t("Reference counts after a function (CodeLens)"), CONTROL_LENSES, font, false);
        win::set_css(lenses, "", "lenses");
        win::show_on_page(lenses, false);
        layout.add(lenses, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let braces = win::checkbox(hwnd, t("Highlight the matching bracket"), CONTROL_BRACES, font, false);
        win::set_css(braces, "", "braces");
        win::show_on_page(braces, false);
        layout.add(braces, Item { bounds: Rect::new(258, 114, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let analyzer = win::checkbox(hwnd, t("rust-analyzer: completion, errors as you type, Go To Definition"), CONTROL_ANALYZER, font, false);
        win::set_css(analyzer, "", "analyzer");
        win::show_on_page(analyzer, false);
        layout.add(analyzer, Item { bounds: Rect::new(258, 148, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_5 = win::label(hwnd, t("Off: less memory and work in the background; the editor still colours and indents."), CONTROL_NOTE_5, font);
        win::set_css(note_5, "muted", "note_5");
        win::show_on_page(note_5, false);
        layout.add(note_5, Item { bounds: Rect::new(258, 182, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let tab_size_label = win::label(hwnd, t("Tab size:"), CONTROL_TAB_SIZE_LABEL, font);
        win::set_css(tab_size_label, "", "tab_size_label");
        win::show_on_page(tab_size_label, false);
        layout.add(tab_size_label, Item { bounds: Rect::new(258, 46, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let tab_size = win::number(hwnd, CONTROL_TAB_SIZE, font, 1, 16, 4);
        win::set_css(tab_size, "", "tab_size");
        win::show_on_page(tab_size, false);
        layout.add(tab_size, Item { bounds: Rect::new(458, 46, 90, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let indent_label = win::label(hwnd, t("Indent with:"), CONTROL_INDENT_LABEL, font);
        win::set_css(indent_label, "", "indent_label");
        win::show_on_page(indent_label, false);
        layout.add(indent_label, Item { bounds: Rect::new(258, 80, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let indent = win::combo_with(hwnd, CONTROL_INDENT, font, &[t("Insert spaces"), t("Keep tabs")], false);
        win::set_css(indent, "", "indent");
        win::show_on_page(indent, false);
        layout.add(indent, Item { bounds: Rect::new(458, 80, 260, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let font_name_label = win::label(hwnd, t("Font:"), CONTROL_FONT_NAME_LABEL, font);
        win::set_css(font_name_label, "", "font_name_label");
        win::show_on_page(font_name_label, false);
        layout.add(font_name_label, Item { bounds: Rect::new(258, 46, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let font_name = win::combo_with(hwnd, CONTROL_FONT_NAME, font, &[], true);
        win::set_css(font_name, "", "font_name");
        win::show_on_page(font_name, false);
        layout.add(font_name, Item { bounds: Rect::new(458, 46, 260, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let font_pt_label = win::label(hwnd, t("Size (points):"), CONTROL_FONT_PT_LABEL, font);
        win::set_css(font_pt_label, "", "font_pt_label");
        win::show_on_page(font_pt_label, false);
        layout.add(font_pt_label, Item { bounds: Rect::new(258, 80, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let font_pt = win::number(hwnd, CONTROL_FONT_PT, font, 6, 40, 10);
        win::set_css(font_pt, "", "font_pt");
        win::show_on_page(font_pt, false);
        layout.add(font_pt, Item { bounds: Rect::new(458, 80, 90, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let note_6 = win::label(hwnd, t("A fixed-width font keeps code in columns."), CONTROL_NOTE_6, font);
        win::set_css(note_6, "muted", "note_6");
        win::show_on_page(note_6, false);
        layout.add(note_6, Item { bounds: Rect::new(258, 114, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let format = win::checkbox(hwnd, t("Format a Rust file with rustfmt when it is saved"), CONTROL_FORMAT, font, false);
        win::set_css(format, "", "format");
        win::show_on_page(format, false);
        layout.add(format, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_7 = win::label(hwnd, t("Format Document (Ctrl+K, Ctrl+D) does it by hand."), CONTROL_NOTE_7, font);
        win::set_css(note_7, "muted", "note_7");
        win::show_on_page(note_7, false);
        layout.add(note_7, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_8 = win::label(hwnd, t("Servers for other kinds of file: their errors, completion, hover and Go To Definition."), CONTROL_NOTE_8, font);
        win::set_css(note_8, "muted", "note_8");
        win::show_on_page(note_8, false);
        layout.add(note_8, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let srv_list = win::list(hwnd, CONTROL_SRV_LIST, font, &[(t("File extensions"), 150), (t("Command line"), 330)]);
        win::set_css(srv_list, "", "srv_list");
        win::show_on_page(srv_list, false);
        layout.add(srv_list, Item { bounds: Rect::new(258, 80, 514, 150), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let srv_ext_label = win::label(hwnd, t("File extensions:"), CONTROL_SRV_EXT_LABEL, font);
        win::set_css(srv_ext_label, "", "srv_ext_label");
        win::show_on_page(srv_ext_label, false);
        layout.add(srv_ext_label, Item { bounds: Rect::new(258, 238, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let srv_ext = win::edit(hwnd, "", CONTROL_SRV_EXT, font, false);
        win::set_css(srv_ext, "", "srv_ext");
        win::show_on_page(srv_ext, false);
        layout.add(srv_ext, Item { bounds: Rect::new(458, 238, 314, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let srv_cmd_label = win::label(hwnd, t("Command line:"), CONTROL_SRV_CMD_LABEL, font);
        win::set_css(srv_cmd_label, "", "srv_cmd_label");
        win::show_on_page(srv_cmd_label, false);
        layout.add(srv_cmd_label, Item { bounds: Rect::new(258, 272, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let srv_cmd = win::edit(hwnd, "", CONTROL_SRV_CMD, font, false);
        win::set_css(srv_cmd, "", "srv_cmd");
        win::show_on_page(srv_cmd, false);
        layout.add(srv_cmd, Item { bounds: Rect::new(458, 272, 314, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let srv_add = win::button(hwnd, t("Add"), CONTROL_SRV_ADD, font, false);
        win::set_css(srv_add, "", "srv_add");
        win::show_on_page(srv_add, false);
        layout.add(srv_add, Item { bounds: Rect::new(458, 306, 96, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let srv_remove = win::button(hwnd, t("Remove"), CONTROL_SRV_REMOVE, font, false);
        win::set_css(srv_remove, "", "srv_remove");
        win::show_on_page(srv_remove, false);
        layout.add(srv_remove, Item { bounds: Rect::new(562, 306, 96, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let note_9 = win::label(hwnd, t("Like: .toml - taplo lsp stdio;  .sql - sqls;  .py - pyright-langserver --stdio"), CONTROL_NOTE_9, font);
        win::set_css(note_9, "muted", "note_9");
        win::show_on_page(note_9, false);
        layout.add(note_9, Item { bounds: Rect::new(258, 340, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_10 = win::label(hwnd, t("The program must be installed - on PATH, or give its whole path."), CONTROL_NOTE_10, font);
        win::set_css(note_10, "muted", "note_10");
        win::show_on_page(note_10, false);
        layout.add(note_10, Item { bounds: Rect::new(258, 374, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_11 = win::label(hwnd, t("Rust files are rust-analyzer's (Text Editor > General)."), CONTROL_NOTE_11, font);
        win::set_css(note_11, "muted", "note_11");
        win::show_on_page(note_11, false);
        layout.add(note_11, Item { bounds: Rect::new(258, 408, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let grid_label = win::label(hwnd, t("Grid size (pixels):"), CONTROL_GRID_LABEL, font);
        win::set_css(grid_label, "", "grid_label");
        win::show_on_page(grid_label, false);
        layout.add(grid_label, Item { bounds: Rect::new(258, 46, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let grid = win::number(hwnd, CONTROL_GRID, font, 1, 64, 4);
        win::set_css(grid, "", "grid");
        win::show_on_page(grid, false);
        layout.add(grid, Item { bounds: Rect::new(458, 46, 90, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let snap = win::checkbox(hwnd, t("Snap to grid"), CONTROL_SNAP, font, false);
        win::set_css(snap, "", "snap");
        win::show_on_page(snap, false);
        layout.add(snap, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let snaplines = win::checkbox(hwnd, t("Snaplines: line controls up with each other"), CONTROL_SNAPLINES, font, false);
        win::set_css(snaplines, "", "snaplines");
        win::show_on_page(snaplines, false);
        layout.add(snaplines, Item { bounds: Rect::new(258, 114, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let save_first = win::checkbox(hwnd, t("Save changes before building"), CONTROL_SAVE_FIRST, font, false);
        win::set_css(save_first, "", "save_first");
        win::show_on_page(save_first, false);
        layout.add(save_first, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let output = win::checkbox(hwnd, t("Show Output when a build starts"), CONTROL_OUTPUT, font, false);
        win::set_css(output, "", "output");
        win::show_on_page(output, false);
        layout.add(output, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let remember = win::checkbox(hwnd, t("Remember Debug or Release for next time"), CONTROL_REMEMBER, font, false);
        win::set_css(remember, "", "remember");
        win::show_on_page(remember, false);
        layout.add(remember, Item { bounds: Rect::new(258, 114, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let cargo_label = win::label(hwnd, t("cargo.exe:"), CONTROL_CARGO_LABEL, font);
        win::set_css(cargo_label, "", "cargo_label");
        win::show_on_page(cargo_label, false);
        layout.add(cargo_label, Item { bounds: Rect::new(258, 148, 200, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: false, bottom: false } });
        let cargo = win::edit(hwnd, "", CONTROL_CARGO, font, false);
        win::set_css(cargo, "", "cargo");
        win::show_on_page(cargo, false);
        layout.add(cargo, Item { bounds: Rect::new(458, 148, 314, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_12 = win::label(hwnd, t("Empty: found as usual - PATH, CARGO_HOME, then .cargo\\bin in your folder."), CONTROL_NOTE_12, font);
        win::set_css(note_12, "muted", "note_12");
        win::show_on_page(note_12, false);
        layout.add(note_12, Item { bounds: Rect::new(258, 182, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let git = win::checkbox(hwnd, t("Take the Phai libraries from GitHub, at this Phai Studio's release"), CONTROL_GIT, font, false);
        win::set_css(git, "", "git");
        win::show_on_page(git, false);
        layout.add(git, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_13 = win::label(hwnd, t("Off: from this machine, beside Phai Studio."), CONTROL_NOTE_13, font);
        win::set_css(note_13, "muted", "note_13");
        win::show_on_page(note_13, false);
        layout.add(note_13, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_14 = win::label(hwnd, t("On: a project builds on any machine, the same next year."), CONTROL_NOTE_14, font);
        win::set_css(note_14, "muted", "note_14");
        win::show_on_page(note_14, false);
        layout.add(note_14, Item { bounds: Rect::new(258, 114, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let panic = win::checkbox(hwnd, t("Break when a Rust program panics"), CONTROL_PANIC, font, false);
        win::set_css(panic, "", "panic");
        win::show_on_page(panic, false);
        layout.add(panic, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_15 = win::label(hwnd, t("Which Windows exceptions stop it: Debug > Exception Settings."), CONTROL_NOTE_15, font);
        win::set_css(note_15, "muted", "note_15");
        win::show_on_page(note_15, false);
        layout.add(note_15, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let blame = win::checkbox(hwnd, t("Show who last changed each line (blame)"), CONTROL_BLAME, font, false);
        win::set_css(blame, "", "blame");
        win::show_on_page(blame, false);
        layout.add(blame, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let copilot = win::checkbox(hwnd, t("Turn on GitHub Copilot: suggestions as you type, and Copilot in the AI Assistant"), CONTROL_COPILOT, font, false);
        win::set_css(copilot, "", "copilot");
        win::show_on_page(copilot, false);
        layout.add(copilot, Item { bounds: Rect::new(258, 46, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let copilot_suggest = win::checkbox(hwnd, t("Show Copilot's suggestions as you type (Tab takes one, Esc puts it away)"), CONTROL_COPILOT_SUGGEST, font, false);
        win::set_css(copilot_suggest, "", "copilot_suggest");
        win::show_on_page(copilot_suggest, false);
        layout.add(copilot_suggest, Item { bounds: Rect::new(258, 80, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_16 = win::label(hwnd, t("Needs a GitHub account with Copilot - Copilot Free is enough (github.com/settings/copilot)."), CONTROL_NOTE_16, font);
        win::set_css(note_16, "muted", "note_16");
        win::show_on_page(note_16, false);
        layout.add(note_16, Item { bounds: Rect::new(258, 114, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_17 = win::label(hwnd, t("Phai Studio gets GitHub's Copilot Language Server once (about 110 MB) and checks it."), CONTROL_NOTE_17, font);
        win::set_css(note_17, "muted", "note_17");
        win::show_on_page(note_17, false);
        layout.add(note_17, Item { bounds: Rect::new(258, 148, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_18 = win::label(hwnd, t("Sign in from Copilot on the status bar; GitHub's server keeps the sign-in, not Phai Studio."), CONTROL_NOTE_18, font);
        win::set_css(note_18, "muted", "note_18");
        win::show_on_page(note_18, false);
        layout.add(note_18, Item { bounds: Rect::new(258, 182, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let note_19 = win::label(hwnd, t("What Copilot does counts against your Copilot plan, under GitHub's terms."), CONTROL_NOTE_19, font);
        win::set_css(note_19, "muted", "note_19");
        win::show_on_page(note_19, false);
        layout.add(note_19, Item { bounds: Rect::new(258, 216, 514, 26), dock: Dock::None, anchor: Anchor { left: true, top: true, right: true, bottom: false } });
        let export = win::button(hwnd, t("Export..."), CONTROL_EXPORT, font, false);
        win::set_css(export, "", "export");
        layout.add(export, Item { bounds: Rect::new(12, 462, 96, 26), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let import = win::button(hwnd, t("Import..."), CONTROL_IMPORT, font, false);
        win::set_css(import, "", "import");
        layout.add(import, Item { bounds: Rect::new(116, 462, 96, 26), dock: Dock::None, anchor: Anchor { left: true, top: false, right: false, bottom: true } });
        let ok = win::button(hwnd, t("OK"), CONTROL_OK, font, false);
        win::set_css(ok, "primary", "ok");
        layout.add(ok, Item { bounds: Rect::new(572, 462, 96, 26), dock: Dock::None, anchor: Anchor { left: false, top: false, right: true, bottom: true } });
        let cancel = win::button(hwnd, t("Cancel"), CONTROL_CANCEL, font, false);
        win::set_css(cancel, "", "cancel");
        layout.add(cancel, Item { bounds: Rect::new(676, 462, 96, 26), dock: Dock::None, anchor: Anchor { left: false, top: false, right: true, bottom: true } });
        OptionsUi {
            hwnd,
            font,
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
            layout,
        }
    }

    /// Closes the window, as its close box would - its FormClosing comes first.
    ///
    /// ไทย: ปิดหน้าต่าง เหมือนกดปุ่มปิด - FormClosing ทำงานก่อน
    /// Example: `ui.close();`
    pub fn close(&self) {
        unsafe {
            let _ = wm::PostMessageW(Some(self.hwnd), wm::WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    /// Hides the window; the program keeps running and `ui.show_window()` brings it back.
    ///
    /// ไทย: ซ่อนหน้าต่าง โปรแกรมยังทำงานอยู่ ui.show_window() เรียกกลับมาได้
    /// Example: `ui.hide();`
    pub fn hide(&self) {
        win::show(self.hwnd, false);
    }

    /// Shows the window again after `ui.hide()`.
    ///
    /// ไทย: แสดงหน้าต่างอีกครั้งหลัง ui.hide()
    /// Example: `ui.show_window();`
    pub fn show_window(&self) {
        win::show(self.hwnd, true);
    }

    /// Brings the window to the front, the keyboard on it.
    ///
    /// ไทย: ยกหน้าต่างขึ้นมาข้างหน้า ให้แป้นพิมพ์อยู่ที่มัน
    /// Example: `ui.activate();`
    pub fn activate(&self) {
        unsafe {
            let _ = wm::SetForegroundWindow(self.hwnd);
        }
    }

    /// A message box with the buttons and the icon you choose, its title `caption`; the button
    /// pressed comes back - DialogResult::Yes, No, Ok, Cancel... For a plain notice `ui.alert` is
    /// shorter, for Yes or No `ui.confirm`.
    ///
    /// ไทย: กล่องข้อความที่เลือกปุ่มและไอคอนเองได้ หัวเรื่องคือ caption ได้ปุ่มที่ถูกกดกลับมา (DialogResult::Yes, No, Ok, Cancel...) - แค่แจ้งเฉย ๆ ใช้ ui.alert สั้นกว่า ถามใช่/ไม่ใช่ใช้ ui.confirm
    /// Example: `if ui.message_box("Delete it?", "Files", MessageBoxButtons::YesNo, MessageBoxIcon::Question) == DialogResult::Yes { ... }`
    pub fn message_box(&self, text: &str, caption: &str, buttons: phai_ui::form::MessageBoxButtons, icon: phai_ui::form::MessageBoxIcon) -> phai_ui::form::DialogResult {
        phai_ui::form::message_box(self.hwnd, text, caption, buttons, icon)
    }

    /// Shows a message with an OK button and waits until it is pressed; the title is the
    /// window's - as JavaScript's alert.
    ///
    /// ไทย: แสดงข้อความพร้อมปุ่ม OK แล้วรอจนกด หัวเรื่องเป็นชื่อหน้าต่าง - เหมือน alert ของ JavaScript
    /// Example: `ui.alert("Saved");`
    pub fn alert(&self, text: &str) {
        phai_ui::form::message_box(self.hwnd, text, &self.title(), phai_ui::form::MessageBoxButtons::Ok, phai_ui::form::MessageBoxIcon::Information);
    }

    /// Asks a question with Yes and No buttons: `true` when Yes is pressed - as JavaScript's
    /// confirm.
    ///
    /// ไทย: ถามคำถามที่มีปุ่ม Yes กับ No ได้ true เมื่อกด Yes - เหมือน confirm ของ JavaScript
    /// Example: `if ui.confirm("Delete it?") { ... }`
    pub fn confirm(&self, text: &str) -> bool {
        phai_ui::form::message_box(self.hwnd, text, &self.title(), phai_ui::form::MessageBoxButtons::YesNo, phai_ui::form::MessageBoxIcon::Question) == phai_ui::form::DialogResult::Yes
    }

    /// Asks for words in a small window with a box to type in: what was typed, or `None` when
    /// Cancel is pressed; `default` is in the box at first - as JavaScript's prompt.
    ///
    /// ไทย: ถามให้พิมพ์ในหน้าต่างเล็ก ได้สิ่งที่พิมพ์ หรือ None เมื่อกด Cancel - default คือคำที่ใส่ไว้ให้ก่อน เหมือน prompt ของ JavaScript
    /// Example: `if let Some(name) = ui.prompt("Your name?", "") { ui.alert(&name); }`
    pub fn prompt(&self, prompt: &str, default: &str) -> Option<String> {
        phai_ui::dialogs::ask_fields(Some(self.hwnd), &self.title(), &[phai_ui::dialogs::Field::Text(prompt, default)]).and_then(|a| a.into_iter().next())
    }

    /// Lets the user choose a file to open: its path, or `None` when Cancel is pressed. The
    /// filter is name|pattern - empty for every file.
    ///
    /// ไทย: ให้ผู้ใช้เลือกไฟล์ที่จะเปิด ได้ที่อยู่ไฟล์ หรือ None เมื่อกด Cancel - filter เขียนแบบ ชื่อ|รูปแบบ ว่างไว้คือทุกไฟล์
    /// Example: `if let Some(path) = ui.open_file("Text files|*.txt") { ... }`
    pub fn open_file(&self, filter: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::OpenFileDialog::new(self.hwnd, "", filter, "", "", false).show_dialog()
    }

    /// Lets the user choose where to save a file: its path, or `None` when Cancel is pressed;
    /// `name` is the file name offered at first.
    ///
    /// ไทย: ให้ผู้ใช้เลือกว่าจะบันทึกไฟล์ที่ไหน ได้ที่อยู่ไฟล์ หรือ None เมื่อกด Cancel - name คือชื่อไฟล์ที่เสนอให้ก่อน
    /// Example: `if let Some(path) = ui.save_file("Text files|*.txt", "notes.txt") { ... }`
    pub fn save_file(&self, filter: &str, name: &str) -> Option<std::path::PathBuf> {
        phai_ui::components::SaveFileDialog::new(self.hwnd, "", filter, "", "").show_dialog_named(name)
    }

    /// Lets the user choose a folder: its path, or `None` when Cancel is pressed.
    ///
    /// ไทย: ให้ผู้ใช้เลือกโฟลเดอร์ ได้ที่อยู่โฟลเดอร์ หรือ None เมื่อกด Cancel
    /// Example: `if let Some(folder) = ui.choose_folder() { ... }`
    pub fn choose_folder(&self) -> Option<std::path::PathBuf> {
        phai_ui::components::FolderBrowserDialog::new(self.hwnd, "", "").show_dialog()
    }

    /// Moves the window to the middle of the screen.
    ///
    /// ไทย: ย้ายหน้าต่างไปกลางจอ
    /// Example: `ui.center_to_screen();`
    pub fn center_to_screen(&self) {
        win::center_on_screen(self.hwnd);
    }

    /// The words in the window's title bar.
    ///
    /// ไทย: ข้อความบนแถบชื่อหน้าต่าง
    /// Example: `let t = ui.title();`
    pub fn title(&self) -> String {
        win::text_of(self.hwnd)
    }

    /// Changes the words in the window's title bar.
    ///
    /// ไทย: เปลี่ยนข้อความบนแถบชื่อหน้าต่าง
    /// Example: `ui.set_title("Score book - 2026");`
    pub fn set_title(&self, s: &str) {
        win::set_text(self.hwnd, s);
    }

    /// A handle other threads use to run work on this window's thread - [`Self::begin_invoke`].
    pub fn invoker(&self) -> phai_ui::invoke::Invoker {
        phai_ui::invoke::Invoker::new(self.hwnd)
    }

    /// From any thread: `f` runs on the window's thread with the program's Options and the
    /// controls, soon; returns at once - WinForms' BeginInvoke. `false` when the window is gone.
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

    /// Every word again in the language now chosen - after `phai_ui::text::set_thai`.
    pub fn relabel(&self) {
        win::set_text(self.hwnd, t("Options"));
        phai_ui::props::placeholder(self.find.hwnd(), t("Search Options"));
        controls::tabs_relabel(self.pages.hwnd(), &[t("General"), t("Startup"), t("Tabs and Windows"), t("Documents"), t("Error List"), t("Other Windows"), t("General"), t("Tabs"), t("Font"), t("Formatting"), t("Language Servers"), t("General"), t("Build and Run"), t("Phai libraries"), t("General"), t("Git"), t("General")]);
        win::set_text(self.heading, t(""));
        win::set_text(self.theme_label, t("Color theme:"));
        win::set_text(self.language_label, t("Language:"));
        win::set_text(self.recent_label, t("Items in recently used lists:"));
        win::set_text(self.startup_label, t("On startup, open:"));
        win::set_text(self.updates, t("Check for a newer Phai Studio when it starts (once a day)"));
        win::set_text(self.tabbed, t("Project and Properties as tabs along the bottom"));
        win::set_text(self.detect, t("Detect when a form is changed outside Phai Studio"));
        win::set_text(self.reload, t("Reload it without asking when it has no unsaved changes"));
        win::set_text(self.errors_forward, t("Bring the Error List forward when a build has errors or warnings"));
        win::set_text(self.show_errors, t("Show errors in it"));
        win::set_text(self.show_warnings, t("Show warnings in it"));
        win::set_text(self.note_1, t("The two ticks are the Error List's own Errors and Warnings - changed there, they are kept too."));
        win::set_text(self.note_2, t("When a build ends (Behaviors):"));
        win::set_text(self.first_error, t("Open the first error when a build fails"));
        win::set_text(self.build_sound, t("Play a sound when a build ends"));
        win::set_text(self.build_flash, t("Flash Phai Studio on the taskbar when a build ends behind other windows"));
        win::set_text(self.note_3, t("Open in the panel below when Phai Studio starts:"));
        win::set_text(self.start_tab_0, t("Errors"));
        win::set_text(self.start_tab_1, t("Output"));
        win::set_text(self.start_tab_2, t("References"));
        win::set_text(self.start_tab_3, t("Locals"));
        win::set_text(self.start_tab_4, t("Call Stack"));
        win::set_text(self.start_tab_5, t("Results"));
        win::set_text(self.start_tab_6, t("Watch"));
        win::set_text(self.start_tab_7, t("Tests"));
        win::set_text(self.start_tab_8, t("Code Coverage"));
        win::set_text(self.start_tab_9, t("Terminal"));
        win::set_text(self.remember_tabs, t("Open the tabs I left open, instead"));
        win::set_text(self.note_4, t("The debugger's windows open when debugging. A closed tab: View > Other Windows."));
        win::set_text(self.numbers, t("Line numbers"));
        win::set_text(self.lenses, t("Reference counts after a function (CodeLens)"));
        win::set_text(self.braces, t("Highlight the matching bracket"));
        win::set_text(self.analyzer, t("rust-analyzer: completion, errors as you type, Go To Definition"));
        win::set_text(self.note_5, t("Off: less memory and work in the background; the editor still colours and indents."));
        win::set_text(self.tab_size_label, t("Tab size:"));
        win::set_text(self.indent_label, t("Indent with:"));
        win::set_text(self.font_name_label, t("Font:"));
        win::set_text(self.font_pt_label, t("Size (points):"));
        win::set_text(self.note_6, t("A fixed-width font keeps code in columns."));
        win::set_text(self.format, t("Format a Rust file with rustfmt when it is saved"));
        win::set_text(self.note_7, t("Format Document (Ctrl+K, Ctrl+D) does it by hand."));
        win::set_text(self.note_8, t("Servers for other kinds of file: their errors, completion, hover and Go To Definition."));
        win::set_text(self.srv_ext_label, t("File extensions:"));
        win::set_text(self.srv_cmd_label, t("Command line:"));
        win::set_text(self.srv_add, t("Add"));
        win::set_text(self.srv_remove, t("Remove"));
        win::set_text(self.note_9, t("Like: .toml - taplo lsp stdio;  .sql - sqls;  .py - pyright-langserver --stdio"));
        win::set_text(self.note_10, t("The program must be installed - on PATH, or give its whole path."));
        win::set_text(self.note_11, t("Rust files are rust-analyzer's (Text Editor > General)."));
        win::set_text(self.grid_label, t("Grid size (pixels):"));
        win::set_text(self.snap, t("Snap to grid"));
        win::set_text(self.snaplines, t("Snaplines: line controls up with each other"));
        win::set_text(self.save_first, t("Save changes before building"));
        win::set_text(self.output, t("Show Output when a build starts"));
        win::set_text(self.remember, t("Remember Debug or Release for next time"));
        win::set_text(self.cargo_label, t("cargo.exe:"));
        win::set_text(self.note_12, t("Empty: found as usual - PATH, CARGO_HOME, then .cargo\\bin in your folder."));
        win::set_text(self.git, t("Take the Phai libraries from GitHub, at this Phai Studio's release"));
        win::set_text(self.note_13, t("Off: from this machine, beside Phai Studio."));
        win::set_text(self.note_14, t("On: a project builds on any machine, the same next year."));
        win::set_text(self.panic, t("Break when a Rust program panics"));
        win::set_text(self.note_15, t("Which Windows exceptions stop it: Debug > Exception Settings."));
        win::set_text(self.blame, t("Show who last changed each line (blame)"));
        win::set_text(self.copilot, t("Turn on GitHub Copilot: suggestions as you type, and Copilot in the AI Assistant"));
        win::set_text(self.copilot_suggest, t("Show Copilot's suggestions as you type (Tab takes one, Esc puts it away)"));
        win::set_text(self.note_16, t("Needs a GitHub account with Copilot - Copilot Free is enough (github.com/settings/copilot)."));
        win::set_text(self.note_17, t("Phai Studio gets GitHub's Copilot Language Server once (about 110 MB) and checks it."));
        win::set_text(self.note_18, t("Sign in from Copilot on the status bar; GitHub's server keeps the sign-in, not Phai Studio."));
        win::set_text(self.note_19, t("What Copilot does counts against your Copilot plan, under GitHub's terms."));
        win::set_text(self.export, t("Export..."));
        win::set_text(self.import, t("Import..."));
        win::set_text(self.ok, t("OK"));
        win::set_text(self.cancel, t("Cancel"));
    }

    /// Shows the controls of pages's chosen page and hides its others.
    /// Drawn once when all have changed, so the page does not flicker.
    fn show_page(&self, page: usize) {
        win::without_flicker(self.hwnd, || {
            win::show_on_page(self.theme_label, page == 0);
            win::show_on_page(self.theme, page == 0);
            win::show_on_page(self.language_label, page == 0);
            win::show_on_page(self.language, page == 0);
            win::show_on_page(self.recent_label, page == 0);
            win::show_on_page(self.recent, page == 0);
            win::show_on_page(self.startup_label, page == 1);
            win::show_on_page(self.startup, page == 1);
            win::show_on_page(self.updates, page == 1);
            win::show_on_page(self.tabbed, page == 2);
            win::show_on_page(self.detect, page == 3);
            win::show_on_page(self.reload, page == 3);
            win::show_on_page(self.errors_forward, page == 4);
            win::show_on_page(self.show_errors, page == 4);
            win::show_on_page(self.show_warnings, page == 4);
            win::show_on_page(self.note_1, page == 4);
            win::show_on_page(self.note_2, page == 4);
            win::show_on_page(self.first_error, page == 4);
            win::show_on_page(self.build_sound, page == 4);
            win::show_on_page(self.build_flash, page == 4);
            win::show_on_page(self.note_3, page == 5);
            win::show_on_page(self.start_tab_0, page == 5);
            win::show_on_page(self.start_tab_1, page == 5);
            win::show_on_page(self.start_tab_2, page == 5);
            win::show_on_page(self.start_tab_3, page == 5);
            win::show_on_page(self.start_tab_4, page == 5);
            win::show_on_page(self.start_tab_5, page == 5);
            win::show_on_page(self.start_tab_6, page == 5);
            win::show_on_page(self.start_tab_7, page == 5);
            win::show_on_page(self.start_tab_8, page == 5);
            win::show_on_page(self.start_tab_9, page == 5);
            win::show_on_page(self.remember_tabs, page == 5);
            win::show_on_page(self.note_4, page == 5);
            win::show_on_page(self.numbers, page == 6);
            win::show_on_page(self.lenses, page == 6);
            win::show_on_page(self.braces, page == 6);
            win::show_on_page(self.analyzer, page == 6);
            win::show_on_page(self.note_5, page == 6);
            win::show_on_page(self.tab_size_label, page == 7);
            win::show_on_page(self.tab_size, page == 7);
            win::show_on_page(self.indent_label, page == 7);
            win::show_on_page(self.indent, page == 7);
            win::show_on_page(self.font_name_label, page == 8);
            win::show_on_page(self.font_name, page == 8);
            win::show_on_page(self.font_pt_label, page == 8);
            win::show_on_page(self.font_pt, page == 8);
            win::show_on_page(self.note_6, page == 8);
            win::show_on_page(self.format, page == 9);
            win::show_on_page(self.note_7, page == 9);
            win::show_on_page(self.note_8, page == 10);
            win::show_on_page(self.srv_list, page == 10);
            win::show_on_page(self.srv_ext_label, page == 10);
            win::show_on_page(self.srv_ext, page == 10);
            win::show_on_page(self.srv_cmd_label, page == 10);
            win::show_on_page(self.srv_cmd, page == 10);
            win::show_on_page(self.srv_add, page == 10);
            win::show_on_page(self.srv_remove, page == 10);
            win::show_on_page(self.note_9, page == 10);
            win::show_on_page(self.note_10, page == 10);
            win::show_on_page(self.note_11, page == 10);
            win::show_on_page(self.grid_label, page == 11);
            win::show_on_page(self.grid, page == 11);
            win::show_on_page(self.snap, page == 11);
            win::show_on_page(self.snaplines, page == 11);
            win::show_on_page(self.save_first, page == 12);
            win::show_on_page(self.output, page == 12);
            win::show_on_page(self.remember, page == 12);
            win::show_on_page(self.cargo_label, page == 12);
            win::show_on_page(self.cargo, page == 12);
            win::show_on_page(self.note_12, page == 12);
            win::show_on_page(self.git, page == 13);
            win::show_on_page(self.note_13, page == 13);
            win::show_on_page(self.note_14, page == 13);
            win::show_on_page(self.panic, page == 14);
            win::show_on_page(self.note_15, page == 14);
            win::show_on_page(self.blame, page == 15);
            win::show_on_page(self.copilot, page == 16);
            win::show_on_page(self.copilot_suggest, page == 16);
            win::show_on_page(self.note_16, page == 16);
            win::show_on_page(self.note_17, page == 16);
            win::show_on_page(self.note_18, page == 16);
            win::show_on_page(self.note_19, page == 16);
        });
    }
}

extern "system" fn proc_<E: OptionsEvents + 'static>(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == wm::WM_GETMINMAXINFO {
        phai_ui::form::min_max(hwnd, l, Some((664, 401)), None, false);
        return LRESULT(0);
    }
    let Some(host) = (unsafe { win::state::<Host<E>>(hwnd) }) else { return win::def(hwnd, msg, w, l) };
    match msg {
        wm::WM_SIZE => {
            host.ui.layout.apply(hwnd);
            LRESULT(0)
        }
        wm::WM_COMMAND => {
            let (id, code) = (win::loword(w.0) as i32, win::hiword(w.0));
            let Host { ui, events, .. } = host;
            match id {
                1 => phai_ui::form::click(ui.ok.hwnd()), // Enter: AcceptButton
                2 => phai_ui::form::click(ui.cancel.hwnd()), // Escape: CancelButton
                CONTROL_FIND if code == 0x0300 => events.find_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_PAGES => { ui.show_page(code as usize); }
                CONTROL_SRV_EXT if code == 0x0300 => events.srv_ext_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_SRV_CMD if code == 0x0300 => events.srv_cmd_changed(ui), // EN_CHANGE, win::VALUE_CHANGED
                CONTROL_SRV_ADD if code == 0 => events.srv_add_clicked(ui),
                CONTROL_SRV_REMOVE if code == 0 => events.srv_remove_clicked(ui),
                CONTROL_EXPORT if code == 0 => events.export_clicked(ui),
                CONTROL_IMPORT if code == 0 => events.import_clicked(ui),
                CONTROL_OK if code == 0 => events.ok_clicked(ui),
                CONTROL_CANCEL if code == 0 => { phai_ui::form::close_with(hwnd, phai_ui::form::DialogResult::Cancel); }
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_NOTIFY => {
            use windows::Win32::UI::Controls as cc;
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            let Host { ui, events, .. } = host;
            if hdr.idFrom == CONTROL_TREE as usize && hdr.code == (-451i32) as u32 { // TVN_SELCHANGEDW
                events.page_chosen(ui);
            }
            if hdr.idFrom == CONTROL_SRV_LIST as usize && hdr.code == cc::LVN_ITEMCHANGED {
                let it = unsafe { &*(l.0 as *const cc::NMLISTVIEW) };
                if it.uNewState & cc::LVIS_SELECTED.0 != 0 && it.uOldState & cc::LVIS_SELECTED.0 == 0 {
                    events.server_chosen(ui);
                }
            }
            win::def(hwnd, msg, w, l)
        }
        phai_ui::events::WM_SHOWN => {
            host.events.shown(&host.ui);
            LRESULT(0)
        }
        phai_ui::invoke::WM_INVOKE => {
            // Work handed over from another thread (begin_invoke, invoke).
            LRESULT(unsafe { phai_ui::invoke::run(l, &mut host.events, &host.ui) })
        }
        0x02E0 => {
            // WM_DPICHANGED: the window, its font and its icons at the new scale.
            let r = unsafe { &*(l.0 as *const RECT) };
            unsafe {
                let _ = wm::SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);
                let _ = Gdi::DeleteObject(host.ui.font.into());
            }
            host.ui.font = win::font(hwnd, 0, false);
            win::set_font_all(hwnd, host.ui.font);
            win::retheme(hwnd);
            host.ui.layout.apply(hwnd);
            LRESULT(0)
        }
        wm::WM_DESTROY => {
            host.events.closed(&host.ui);
            // The program ends with its main window; a window shown over another only closes.
            if host.main {
                unsafe { wm::PostQuitMessage(0) };
            }
            LRESULT(0)
        }
        wm::WM_NCDESTROY => {
            if let Some(host) = unsafe { win::take_state::<Host<E>>(hwnd) } {
                unsafe {
                    let _ = Gdi::DeleteObject(host.ui.font.into());
                }
                // Given back to show_dialog_for, when it asked.
                phai_ui::form::keep(hwnd, Box::new(host.events));
            }
            win::def(hwnd, msg, w, l)
        }
        _ => win::def(hwnd, msg, w, l),
    }
}
