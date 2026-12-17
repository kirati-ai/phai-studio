//! **Phai Studio** - design Windows programs in Rust: drag controls onto a form, and get real
//! Win32 Rust that is small, needs no runtime and shows Thai right.
//!
//! The window: a toolbox on the left, the form on its canvas in the middle, the chosen control's
//! properties on the right. Saving writes the `.phf`, the `<name>_ui.rs` generated from it,
//! and - once - the programmer's `<name>.rs`.
//!
//! `phai-studio [form.phf] [--dark] [--thai]`; `PHAI_SHOT=out.png` photographs it and ends.
//!
//! Built for Windows and Linux from the same source (docs/studio-on-linux.md). The command-line modes
//! (`--gen`, `check`, `linux`, `web`, `--words`, `--program-words`) run on both; the IDE (ide.rs, its windows still
//! drawn with GDI) is Windows' own until each window becomes a form.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// On Linux the IDE's windows are not built yet, and much of the shared code is there for them: unused there
// until they come (step 2 on), not a fault.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

// What is not a screen, each with a Windows side and a Linux side: files and folders, processes, the
// clipboard, settings, opening a link or a folder (docs/studio-on-linux.md, step 1).
mod host;

// Built on every system: the forms' code written, projects read and checked, made ready for Linux and the web.
// The rest, marked cfg(windows), are the IDE's windows (GDI) and what only they use.
#[cfg(windows)]
mod bottom;
#[cfg(windows)]
mod cssspec;
#[cfg(windows)]
mod gallery;
#[cfg(windows)]
mod look;
#[cfg(windows)]
mod helpdata;
#[cfg(windows)]
mod canvas;
// A grid's Edit Columns... (Grid Columns) and its Format Rules: forms of Studio's own (grid_columns.phf,
// format_rules.phf), on Windows and Linux
mod grid_columns;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/grid_columns_ui.rs")]
mod grid_columns_ui;
mod format_rules;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/format_rules_ui.rs")]
mod format_rules_ui;
#[cfg(windows)]
mod seriesedit;
#[cfg(windows)]
mod menudesign;
#[cfg(windows)]
mod tooldesign;
#[cfg(windows)]
mod explorer;
mod cargo;
mod linux;
mod project;
mod projfile;
#[cfg(windows)]
mod preview;
#[cfg(windows)]
mod props;
mod text;
#[cfg(windows)]
mod toolbox;
#[cfg(windows)]
mod autohide;
#[cfg(windows)]
mod docking;
#[cfg(windows)]
mod servers;
#[cfg(windows)]
mod designer;
// Git > Git Changes: a form of Studio's own (git_changes.phf), on Windows and Linux
mod git_changes;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/git_changes_ui.rs")]
mod git_changes_ui;
// The start window: a form of Studio's own (start_window.phf), on Windows and Linux
mod start_window;
#[cfg_attr(target_os = "linux", path = "os/start_window_ui.rs")]
mod start_window_ui;
#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod iconedit;
#[cfg(windows)]
mod outline;
#[cfg(windows)]
mod phaiview;
#[cfg(windows)]
mod gotoall;
// Project > Manage Crates: a form of Studio's own (crates.phf), on Windows and Linux
mod crates;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/crates_ui.rs")]
mod crates_ui;
#[cfg(windows)]
mod diag;
#[cfg(windows)]
mod attach;
#[cfg(windows)]
mod avail;
#[cfg(windows)]
mod githistory;
#[cfg(windows)]
mod merge;
#[cfg(windows)]
mod coverage;
#[cfg(windows)]
mod themeedit;
#[cfg(windows)]
mod colortray;
// Add Connection (Server Explorer, Data Sources): a form of Studio's own (add_connection.phf), on Windows and Linux
#[cfg_attr(not(windows), allow(dead_code))]
mod add_connection;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/add_connection_ui.rs")]
mod add_connection_ui;
#[cfg(windows)]
mod menuicons;
// Output (the bottom panel's Output tab): a form of Studio's own (output.phf), on Windows and Linux
#[cfg_attr(not(windows), allow(dead_code))]
mod output;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/output_ui.rs")]
mod output_ui;
// Error List (the bottom panel's Error List tab): a form of Studio's own (error_list.phf); Windows' IDE takes its
// rows (error_list::rows) and keeps its own list until its bottom panel holds the form
mod error_list;
#[cfg_attr(windows, allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/error_list_ui.rs")]
mod error_list_ui;
// Tools > Options: a form of Studio's own (options.phf), on Windows and Linux
mod options;
#[cfg_attr(target_os = "linux", path = "os/options_ui.rs")]
mod options_ui;
#[cfg(windows)]
mod terminal;
mod web;
#[cfg(windows)]
mod repdesign;
#[cfg(windows)]
mod qr;
#[cfg(windows)]
mod phone;
#[cfg(windows)]
mod devices;
// Search (Ctrl+Q): a form of Studio's own (search.phf), on Windows and Linux
#[cfg_attr(not(windows), allow(dead_code))]
mod search;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/search_ui.rs")]
mod search_ui;
#[cfg(windows)]
mod winlayout;
#[cfg(windows)]
mod changes;
// Tools > Keyboard Shortcuts: a form of Studio's own (keymap.phf), on Windows and Linux
mod keymap;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/keymap_ui.rs")]
mod keymap_ui;
// File > New Project: a form of Studio's own (new_project.phf), on Windows and Linux
mod new_project;
#[cfg_attr(target_os = "linux", path = "os/new_project_ui.rs")]
mod new_project_ui;
mod templates;
#[cfg(windows)]
mod switcher;
#[cfg(windows)]
mod dbgwin;
#[cfg(windows)]
mod vsextra;
#[cfg(windows)]
mod update;
// Help > About: a form of Studio's own (about.phf), on Windows and Linux (docs/studio-on-linux.md, step 2)
mod about;
#[cfg_attr(target_os = "linux", path = "os/about_ui.rs")]
mod about_ui;
#[cfg(windows)]
mod support;
#[cfg(windows)]
mod ai;
#[cfg(windows)]
mod acp;
#[cfg(windows)]
mod copilot;
#[cfg(windows)]
mod extend;
#[cfg(windows)]
mod diskuse;
// The IDE's commands, the same on every system: their ids, the bars, the menu bar as data (step 5)
mod commands;
#[allow(unused_imports)]
use commands::*;
// Linux's main window: the IDE's frame as a form (frame.phf, step 5); its documents, Explorer and the rest that
// decides are in workspace.rs, the same on every system
#[cfg(not(windows))]
mod frame;
#[cfg(not(windows))]
#[path = "os/frame_ui.rs"]
mod frame_ui;
#[cfg_attr(windows, allow(dead_code))]
mod workspace;
// The design surface's decisions, the same on every system (docs/studio-on-linux.md, step 4)
#[cfg_attr(windows, allow(dead_code))]
mod design;
// The design surface drawn through phai-surface's painter: the form as the program draws it, and Studio's layer over it
#[cfg_attr(windows, allow(dead_code))]
mod design_view;
// Properties of what is chosen on the design surface, the same on every system
#[cfg_attr(windows, allow(dead_code))]
mod design_props;
// The Toolbox's tools: names, groups (Windows' Toolbox pane and the Form Designer's)
mod tools;
// The design surface as a control: drawn, pressed, dragged, keys (the Form Designer's middle)
#[cfg_attr(windows, allow(dead_code))]
mod design_surface;
mod gen;
mod watch;
// One build of each part: an older build Cargo left goes (sweep.rs)
mod sweep;
mod phs;
// Tools > Convert a PHP Site...: a form of Studio's own (php_convert.phf), its code in php_convert.rs
mod php_convert;
#[cfg_attr(target_os = "linux", path = "os/php_convert_ui.rs")]
mod php_convert_ui;
// FormDesigner: show it from another window with FormDesignerUi::show(ui.hwnd, form_designer::FormDesigner::default())
// (or FormDesignerUi::show_dialog(...) to wait until it is closed).
#[allow(dead_code)]
mod form_designer;
#[allow(dead_code)]
#[cfg_attr(target_os = "linux", path = "os/form_designer_ui.rs")]
mod form_designer_ui;
// Find in Files (Ctrl+Shift+F) and its Find Results tab of the bottom panel: a form of Studio's own (find_results.phf);
// Windows' IDE takes its search (find_results::find) and keeps its own list until its bottom panel holds the form
mod find_results;
#[cfg_attr(windows, allow(dead_code))]
#[cfg_attr(target_os = "linux", path = "os/find_results_ui.rs")]
mod find_results_ui;

use std::path::{Path, PathBuf};

use host::{remember_setting, setting, settings_dir};
use phai_form::codegen;
use phai_form::snake;
use phai_ui::theme;

/// Phai Studio's website: downloads, the guide, what is new.
pub const SITE: &str = "https://phai-studio.monrak.net";

/// The windows' title, its version in it - so a screenshot says which Studio it was.
/// The main window's name, Thai first (the owner, 2026-12-10: ชื่อไทยก่อน แล้วค่อยอังกฤษ).
pub const STUDIO_TITLE: &str = concat!("สตูดิโอไผ่ · Phai Studio ", env!("CARGO_PKG_VERSION"));

/// The Form Designer alone, `form` in it (a new form when none); a file that is no form: said, and ends with 1.
fn design_main(form: Option<PathBuf>) {
    let designer = match form {
        Some(p) => match form_designer::FormDesigner::open(p) {
            Ok(d) => d,
            Err(e) => {
                println!("{e}");
                std::process::exit(1);
            }
        },
        None => form_designer::FormDesigner::default(),
    };
    form_designer_ui::FormDesignerUi::run(designer);
}

fn main() {
    #[cfg(all(windows, debug_assertions))]
    report_crashes();
    let args: Vec<String> = std::env::args().collect();
    // `--fake-copilot --stdio|--acp`: standing in for GitHub Copilot's server, for tests.
    #[cfg(windows)]
    if args.get(1).map(String::as_str) == Some("--fake-copilot") {
        copilot::fake::serve(args.get(2).map(String::as_str) == Some("--acp"));
    }
    // `--gen [--check] <form.phf | folder>...`: the forms' code written without a window (gen.rs);
    // `phai-studio gen FORM.phf` says the same (phai-os asked for it so, docs/requests.md).
    if let Some(i) = args.iter().position(|a| a == "--gen") {
        gen::main(&args[i + 1..]);
    }
    if args.get(1).map(String::as_str) == Some("gen") {
        gen::main(&args[2..]);
    }
    // `--design [FORM.phf]`: the Form Designer alone, on every system (docs/studio-on-linux.md, step 4; since step 5
    // a form named with no flag opens in the main window on Linux, the form in its designer tab); a new form when none is named
    if let Some(i) = args.iter().position(|a| a == "--design") {
        design_main(args.get(i + 1).filter(|a| !a.starts_with("--")).map(PathBuf::from));
        return;
    }
    // `--words LANG <form.phf | folder>...`: a form for Phai OS's string table in LANG written
    // whole beside it, for a person to fill in (gen.rs, docs/phaiform.md "ตารางคำ")
    // `--program-words LANG <crate>`: a program's own words (the Thai in its code) in a table (gen.rs)
    if let Some(i) = args.iter().position(|a| a == "--program-words") {
        gen::program_words_main(&args[i + 1..]);
    }
    if let Some(i) = args.iter().position(|a| a == "--words") {
        gen::words_main(&args[i + 1..]);
    }
    // `phai-studio web FOLDER`: the project built for the web (a PWA in FOLDER/web), as Build >
    // Build for Web (PWA) does, without a window - for a script, and to try a page Studio makes
    if args.get(1).map(String::as_str) == Some("web") {
        gen::attach_console_pub();
        let dir = std::path::PathBuf::from(args.get(2).map(String::as_str).unwrap_or("."));
        match web::build(&dir, |step| println!("{step}")) {
            Ok(b) => {
                println!("{}: ready to serve", b.folder.display());
                for x in b.left_out {
                    println!("not on the web yet: {x}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                println!("error: {e}");
                std::process::exit(1);
            }
        }
    }
    // `phai-studio linux FOLDER`: a Windows-forms project made ready for Linux (phai-ui's drawn forms), as
    // Build > Platform: Linux does before it builds
    if args.get(1).map(String::as_str) == Some("linux") {
        gen::attach_console_pub();
        let dir = std::path::PathBuf::from(args.get(2).map(String::as_str).unwrap_or("."));
        match linux::prepare(&dir) {
            Ok((left_out, changed)) => {
                println!("{}: src/os/ written{}", dir.display(), if changed { ", Cargo.toml and main.rs take phai-ui's drawn forms on Linux" } else { "" });
                for x in left_out {
                    println!("not on Linux yet: {x}");
                }
                std::process::exit(0);
            }
            Err(e) => {
                println!("error: {e}");
                std::process::exit(1);
            }
        }
    }
    // `phai-studio check [Phai.phw]`: every project of the workspace looked over (watch.rs)
    if args.get(1).map(String::as_str) == Some("check") {
        watch::main(&args[2..]);
    }
    // `phai-studio sweep [FOLDER]...`: a target folder's older builds taken away (sweep.rs)
    if args.get(1).map(String::as_str) == Some("sweep") {
        sweep::main(&args[2..]);
    }
    #[cfg(windows)]
    run_ide(args);
    #[cfg(not(windows))]
    {
        // Studio's own windows that are forms already (docs/studio-on-linux.md, step 2), in Studio's words
        phai_ui::text::add(text::THAI);
        phai_ui::text::keep(text::SAME);
        phai_ui::text::set_thai(args.iter().any(|a| a == "--thai") || setting("thai").as_deref() == Some("1"));
        // `--about`: Help > About alone
        if args.iter().any(|a| a == "--about") {
            about_ui::AboutUi::run(about::About::default());
            return;
        }
        // `--connect N`: Add Connection alone, on card N (0 MySQL, 1 PostgreSQL, 2 SQLite), as Windows' IDE opens
        // it for a picture; what it answers waits for Server Explorer (the IDE)
        if let Some(k) = args.iter().position(|a| a == "--connect").and_then(|i| args.get(i + 1)) {
            std::env::set_var("PHAI_CONNECT_KIND", k);
            add_connection_ui::AddConnectionUi::run(add_connection::AddConnection::default());
            return;
        }
        // `--output [FILE]`: Output alone (on Windows the IDE's bottom panel holds it), FILE's lines coming in as a
        // build's do, a few thousand a tick; `--output-test N`: N lines as a build writes them (a file's line, Thai,
        // a path with spaces, a very long line among them), as the IDE's `--output-test` on Windows
        let file = args.iter().position(|a| a == "--output").map(|i| args.get(i + 1).filter(|a| !a.starts_with("--")).cloned());
        let test = args.iter().position(|a| a == "--output-test").and_then(|i| args.get(i + 1)).and_then(|n| n.parse::<usize>().ok());
        if file.is_some() || test.is_some() {
            let mut out = output::Output::new(output::Lines::shared());
            if let Some(n) = test {
                out.feed.extend(output::sample_lines(n));
            }
            if let Some(Some(f)) = file {
                match std::fs::read(&f) {
                    Ok(b) => out.feed.extend(String::from_utf8_lossy(&b).lines().map(|l| (output::OUT_BUILD, l.to_string()))),
                    Err(e) => out.feed.push_back((output::OUT_BUILD, phai_ui::text::tf("{0} could not be read: {1}", &[&f, &e]))),
                }
            }
            output_ui::OutputUi::run(out);
            return;
        }
        // `--search [WORDS]`: Search alone (Ctrl+Q in the IDE), over the Options pages and the files of the folder it
        // runs in (the IDE's menu commands wait for the IDE); an Options page chosen opens Options there, a file
        // chosen is said (opening it waits for the IDE's editor)
        if let Some(i) = args.iter().position(|a| a == "--search") {
            let typed = args.get(i + 1).filter(|a| !a.starts_with("--")).cloned().unwrap_or_default();
            let here = std::env::current_dir().unwrap_or_default();
            let files = search::files_under(&here, search::FILES_MOST);
            let all = search::pages_and_files(Some((&here, files)));
            match search::test_pick(&all) {
                Some(Some(t)) => println!("chosen: {t:?}"),
                Some(None) => println!("chosen: nothing"),
                None => search_ui::SearchUi::run(search::Search::alone(all, &typed)),
            }
            return;
        }
        // `--git [FOLDER]`: Git Changes alone (Git > Git Changes in the IDE), for the repository FOLDER (or the folder
        // it runs in) is in
        if let Some(i) = args.iter().position(|a| a == "--git") {
            let from = args.get(i + 1).filter(|a| !a.starts_with("--")).map(PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
            // no Git on this computer: the window opens on the folder and says so
            let no_git = !host::git(&from, &["--version"]).0;
            match git_changes::repository_of(&from).or_else(|| no_git.then(|| from.clone())) {
                Some(repo) => git_changes_ui::GitChangesUi::run(git_changes::GitChanges::new(repo)),
                None => println!("{}", phai_ui::text::tf("{0} is not in a Git repository (or Git is not installed on this computer).", &[&from.display()])),
            }
            return;
        }
        // `--crates [FOLDER]`: Manage Crates alone (Project > Manage Crates in the IDE), for the project FOLDER (or the
        // folder it runs in) is in
        if let Some(i) = args.iter().position(|a| a == "--crates") {
            let from = args.get(i + 1).filter(|a| !a.starts_with("--")).map(PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
            match cargo::project_of(&from.join("Cargo.toml")).or_else(|| cargo::project_of(&from)) {
                Some(dir) => crates_ui::CratesUi::run(crates::Crates::new(&std::path::absolute(&dir).unwrap_or(dir), cargo::find_cargo())),
                None => println!("{}", phai_ui::text::tf("{0} is not in a Rust project (no Cargo.toml).", &[&from.display()])),
            }
            return;
        }
        // `--keymap [FILE]`: Tools > Keyboard Shortcuts alone, over the commands read from FILE (a line each: id, name,
        // where, keys, by tabs) - the IDE's menus, whose commands it lists there, are Windows' until step 5
        if let Some(i) = args.iter().position(|a| a == "--keymap") {
            let commands = args.get(i + 1).filter(|a| !a.starts_with("--")).map(|f| keymap::commands_of(&std::fs::read_to_string(f).unwrap_or_default())).unwrap_or_default();
            keymap_ui::KeymapUi::run(keymap::Keymap::new(commands));
            return;
        }
        // `--grid-columns FORM.phf [N]`: Grid Columns alone (a grid's Edit Columns... in the IDE) for grid N of the
        // form (its first grid when none is named); OK writes the columns into the form and its code again
        if let Some(i) = args.iter().position(|a| a == "--grid-columns") {
            match args.get(i + 1).filter(|a| !a.starts_with("--")) {
                Some(form) => grid_columns::alone(Path::new(form), args.get(i + 2).and_then(|n| n.parse().ok())),
                None => println!("phai-studio --grid-columns FORM.phf [N]"),
            }
            return;
        }
        if args.iter().any(|a| a == "--help" || a == "-h") {
            println!("{STUDIO_TITLE}");
            println!("phai-studio [--thai] [FOLDER | PROJECT.phj | Cargo.toml | FILE]: the main window, the project (or file) in it;");
            println!("            nothing named: the start window over it");
            println!("phai-studio --gen [--check] FORM.phf|FOLDER, check [Phai.phw], linux FOLDER, web FOLDER,");
            println!("            --words LANG FORM.phf|FOLDER, --program-words LANG CRATE, --about, --connect N,");
            println!("            --output [FILE], --output-test N, --search [WORDS], --git [FOLDER],");
            println!("            --crates [FOLDER], --grid-columns FORM.phf [N], --keymap [FILE]");
            println!("phai-studio --design [FORM.phf]: the Form Designer alone");
            return;
        }
        // the main window (docs/studio-on-linux.md, step 5): the project, file or folder named in it; nothing
        // named, the start window over it (as Windows' IDE)
        let given = args.iter().skip(1).find(|a| !a.starts_with("--")).map(PathBuf::from);
        if let Some(g) = given.as_ref().filter(|g| !g.exists()) {
            println!("{}", phai_ui::text::tf("{0} is not there", &[&g.display()]));
            std::process::exit(1);
        }
        let given = given.map(|g| std::path::absolute(&g).unwrap_or(g));
        frame_ui::FrameUi::run(frame::Frame::new(given.as_deref()));
        host::end_tied();
    }
}

/// File > Recent and the start window list at most this many.
const RECENT_MAX: usize = 9;

/// A recent file taken off the list (the start window's Remove from the list).
pub fn forget_recent_pub(path: &Path) {
    let Some(dir) = settings_dir() else { return };
    let file = dir.join("recent.txt");
    let kept: Vec<String> = std::fs::read_to_string(&file).unwrap_or_default().lines().filter(|l| Path::new(l) != path).map(str::to_string).collect();
    let _ = std::fs::write(&file, kept.join("\n") + "\n");
}

/// The forms opened last, newest first, those still there.
fn recent_files() -> Vec<PathBuf> {
    let Some(dir) = settings_dir() else { return vec![] };
    std::fs::read_to_string(dir.join("recent.txt")).unwrap_or_default().lines().map(PathBuf::from).filter(|p| p.is_file()).take(recent_max()).collect()
}

/// The forms opened last, for the other modules (Linux's main window).
pub fn recent_files_pub() -> Vec<PathBuf> {
    recent_files()
}

/// How many files and projects File > Recent lists (Tools > Options), at most `RECENT_MAX`.
fn recent_max() -> usize {
    setting("recent_max").and_then(|v| v.parse().ok()).unwrap_or(RECENT_MAX).clamp(1, RECENT_MAX)
}

/// Where Studio's settings are (host.rs), for the other modules.
pub fn settings_dir_pub() -> Option<PathBuf> {
    settings_dir()
}

/// A remembered setting (`name=value` lines in `settings.txt`), for the other modules.
pub fn remember_setting_pub(name: &str, value: &str) {
    remember_setting(name, value)
}

/// A setting remembered (host.rs), for the other modules.
pub fn setting_pub(name: &str) -> Option<String> {
    setting(name)
}

/// Where the theme is for the generated code: beside the form for `include_str!`, and from the
/// crate's `Cargo.toml` for a debug build to watch.
pub fn theme_options(form: &Path, theme_file: Option<&str>) -> codegen::Options {
    let here = std::env::current_dir().unwrap_or_default();
    theme_options_from(&here, form, theme_file)
}

/// [`theme_options`] for a form path that may be relative to `here`. The crate's `Cargo.toml`
/// is looked for from the form's absolute folder: `phai-studio --gen .` run inside `src` once
/// found none and wrote code without the theme watch and the Live Inspector, while the same
/// forms generated from the crate's root had them (yadana-ems' session, 2026-12-07).
fn theme_options_from(here: &Path, form: &Path, theme_file: Option<&str>) -> codegen::Options {
    let form = &lexical(&here.join(form));
    let dir = form.with_file_name("");
    let root = dir.ancestors().find(|d| d.join("Cargo.toml").exists()).map(Path::to_path_buf);
    let rel = |p: PathBuf| root.as_ref().and_then(|r| p.strip_prefix(r).ok().map(|p| p.to_string_lossy().replace('\\', "/")));
    // The Live Inspector saves into the form itself.
    let form_file = rel(form.to_path_buf());
    // the form's string tables beside it (`topbar.en.phs`), built into a form for Phai OS; one
    // that cannot be read is left out here and said by `check`
    let words = phai_form::strings::tables_beside(form).into_iter().filter_map(|(lang, p)| Some((lang, std::fs::read_to_string(p).ok()?))).collect();
    let Some(th) = theme_file else { return codegen::Options { form_file, words, ..Default::default() } };
    let th = th.replace('\\', "/");
    codegen::Options { theme_files: theme_imports(&dir, &th), theme_include: Some(th.clone()), theme_watch: rel(lexical(&dir.join(&th))), form_file, words }
}

/// The files theme `th` (seen from `dir`, the form's folder) imports, as deep as they go - a theme
/// pack the project carries: each by the name the sheet asks for, and its path from `dir` for
/// `include_str!`. Phai's own sheets (`phai:ocean`) are built in already; a file that is not there
/// is left for the build to say.
pub fn theme_imports(dir: &Path, th: &str) -> Vec<(String, String)> {
    let Ok(css) = std::fs::read_to_string(dir.join(th)) else { return vec![] };
    let at = match th.rfind('/') {
        Some(k) => format!("{}/", &th[..k]),
        None => String::new(),
    };
    let theme_dir = dir.join(&at);
    let found = std::cell::RefCell::new(Vec::new());
    let _ = theme::flatten(&css, &|n| {
        let text = std::fs::read_to_string(theme_dir.join(n)).map_err(|e| e.to_string());
        if text.is_ok() && !found.borrow().iter().any(|(k, _): &(String, String)| k == n) {
            found.borrow_mut().push((n.to_string(), format!("{at}{n}")));
        }
        text
    });
    found.into_inner()
}

/// `p` with its `.` and `..` taken away by the words alone (`src/../theme.css` is `theme.css`):
/// the theme file a debug build watches, named as a new project names it.
fn lexical(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// main.rs with a new form's two modules declared after the last `mod` line (or at the top), with
/// a line saying how to show it; unchanged if they are there already.
fn declare_form(main_rs: &str, name: &str) -> String {
    let file = snake(name);
    if main_rs.lines().any(|l| l.trim() == format!("mod {file};")) {
        return main_rs.to_string();
    }
    // a program made ready for Linux (`phai-studio linux`) takes each form's code from src/os/ there: this one too
    let os = if main_rs.contains("path = \"os/") { format!("#[cfg_attr(target_os = \"linux\", path = \"os/{file}_ui.rs\")]\n") } else { String::new() };
    let block = format!("// {name}: show it from another window with {name}Ui::show(ui.hwnd, {file}::{name}::default())
// (or {name}Ui::show_dialog(...) to wait until it is closed).
#[allow(dead_code)]
mod {file};
#[allow(dead_code)]
{os}mod {file}_ui;
");
    let lines: Vec<&str> = main_rs.lines().collect();
    // only the file's own `mod` lines: those before its first function (a `mod x;` further down may
    // be inside a string, as in a test that writes a main.rs)
    let head = lines.iter().position(|l| l.starts_with("fn ") || l.starts_with("pub fn ") || l.starts_with("#[cfg(test)]")).unwrap_or(lines.len());
    let at = lines[..head].iter().rposition(|l| l.trim_start().starts_with("mod ") && l.trim_end().ends_with(';')).map(|i| i + 1).unwrap_or(0);
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        if i == at {
            out.push_str(&block);
        }
        out.push_str(l);
        out.push(char::from(10));
    }
    if at >= lines.len() {
        out.push_str(&block);
    }
    out
}

// The IDE's windows, Windows' own until each becomes a form (docs/studio-on-linux.md).
#[cfg(windows)]
include!("ide.rs");
