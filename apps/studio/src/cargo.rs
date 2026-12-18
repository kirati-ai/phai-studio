//! Building and running a project with Cargo, on a thread of its own, its findings posted back to
//! the window. Cargo is asked for JSON (`--message-format=json`): every diagnostic comes with its
//! file, line and column, and the built program's path comes with it - nothing is guessed from
//! text meant for people.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::host::Quiet;

use serde::Deserialize;
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging as wm;

#[cfg(windows)]
/// Posted to the window when a build ends; `LPARAM` is a `Box<Outcome>` to take back.
pub const WM_BUILD_DONE: u32 = wm::WM_APP + 0x0B01;
#[cfg(windows)]
/// Posted for each line Cargo says while it works; `LPARAM` is a `Box<String>` to take back.
pub const WM_BUILD_LINE: u32 = wm::WM_APP + 0x0B02;

#[cfg(windows)]
/// A line of a program Studio runs (not cargo's) to the window's Output, as it comes.
pub fn post_output(target: isize, line: String) {
    post_line(target, line);
}

#[cfg(windows)]
/// A line to the window, as it comes.
fn post_line(target: isize, line: String) {
    let boxed = Box::into_raw(Box::new(line));
    unsafe {
        if wm::PostMessageW(Some(HWND(target as *mut _)), WM_BUILD_LINE, WPARAM(0), LPARAM(boxed as isize)).is_err() {
            drop(Box::from_raw(boxed));
        }
    }
}

/// What a build says as it goes, and its end: each line as it comes, then the outcome once.
pub enum Report {
    Line(String),
    Done(Box<Outcome>),
}

/// Where a build's [`Report`]s go, from its thread: Windows' IDE posts them to its window ([`to_window`]); Linux's
/// main window hands them to the window's thread (frame.rs).
pub type Sink = std::sync::Arc<dyn Fn(Report) + Send + Sync>;

#[cfg(windows)]
/// The window `target` told as before: [`WM_BUILD_LINE`] for a line, [`WM_BUILD_DONE`] at the end.
pub fn to_window(target: isize) -> Sink {
    std::sync::Arc::new(move |r: Report| match r {
        Report::Line(l) => post_line(target, l),
        Report::Done(out) => {
            let boxed = Box::into_raw(out);
            unsafe {
                if wm::PostMessageW(Some(HWND(target as *mut _)), WM_BUILD_DONE, WPARAM(0), LPARAM(boxed as isize)).is_err() {
                    drop(Box::from_raw(boxed));
                }
            }
        }
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub error: bool,
    /// Its code (`E0308`, `unused_variables`, `clippy::needless_return`): the Error List's Code column.
    pub code: Option<String>,
    pub message: String,
    pub file: Option<PathBuf>,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    /// The program that was built, when one was.
    pub executable: Option<PathBuf>,
    pub seconds: f32,
    /// Cargo could not be started at all.
    pub no_cargo: bool,
    /// Cargo's own words when it failed before compiling anything (a broken Cargo.toml).
    pub cargo_error: Option<String>,
    /// Run the program when the build succeeds.
    pub then_run: bool,
    /// What was done.
    pub job: Job,
    /// Run All Tests: each test and how it went.
    pub tests: Vec<TestResult>,
}

/// What the Build menu asks of Cargo, as Visual Studio's Build menu asks of MSBuild.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Job {
    #[default]
    Build,
    /// Clean, then build.
    Rebuild,
    /// What was built goes.
    Clean,
    /// `cargo clippy`: Run Code Analysis.
    Analyse,
    /// `cargo test`: Run All Tests.
    Test,
}

/// One test as `cargo test` reported it.
#[derive(Clone, Debug, PartialEq)]
pub struct TestResult {
    /// Its path in the crate: `model::tests::undo_works`.
    pub name: String,
    /// `ok`, `FAILED` or `ignored`.
    pub outcome: String,
    /// Why it failed: the panic's first words.
    pub message: String,
}

/// The tests in what `cargo test` printed: each `test NAME ... RESULT` line, with a failure's
/// panic message from its `---- NAME stdout ----` section.
pub fn tests_of(lines: &[String]) -> Vec<TestResult> {
    let mut out: Vec<TestResult> = Vec::new();
    for l in lines {
        let Some(rest) = l.strip_prefix("test ") else { continue };
        let Some((name, outcome)) = rest.rsplit_once(" ... ") else { continue };
        let outcome = outcome.split([' ', ',']).next().unwrap_or_default();
        if matches!(outcome, "ok" | "FAILED" | "ignored") {
            out.push(TestResult { name: name.trim().to_string(), outcome: outcome.to_string(), message: String::new() });
        }
    }
    let mut current: Option<String> = None;
    let mut panicked = false;
    for l in lines {
        if let Some(n) = l.strip_prefix("---- ").and_then(|r| r.strip_suffix(" stdout ----")) {
            current = Some(n.trim().to_string());
            panicked = false;
            continue;
        }
        let Some(n) = &current else { continue };
        if l.contains("panicked at") {
            panicked = true;
            continue;
        }
        if panicked && !l.trim().is_empty() {
            if let Some(t) = out.iter_mut().find(|t| &t.name == n && t.message.is_empty()) {
                t.message = l.trim().to_string();
            }
            current = None;
        }
    }
    out
}

/// A project's package name, from its `Cargo.toml`.
pub fn package_name(project: &Path) -> Option<String> {
    let text = std::fs::read_to_string(project.join("Cargo.toml")).ok()?;
    let mut in_package = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package {
            if let Some(v) = line.strip_prefix("name") {
                let v = v.trim_start().strip_prefix('=')?.trim().trim_matches('"');
                return Some(v.to_string());
            }
        }
    }
    None
}

/// A project's version, from its `Cargo.toml` - `version.workspace = true` taken from the
/// workspace's own.
pub fn package_version(project: &Path) -> Option<String> {
    let read = |p: &Path, section: &str| -> Option<String> {
        let text = std::fs::read_to_string(p.join("Cargo.toml")).ok()?;
        let mut inside = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                inside = line == section;
            } else if inside {
                if let Some(v) = line.strip_prefix("version") {
                    let v = v.trim_start().strip_prefix('=')?.trim();
                    return Some(v.trim_matches('"').to_string());
                }
            }
        }
        None
    };
    match read(project, "[package]") {
        Some(v) if !v.contains("workspace") && !v.starts_with('{') => Some(v),
        _ => {
            let ws = workspace_of(&project.join("Cargo.toml"))?;
            read(&ws, "[workspace.package]")
        }
    }
}

/// A `[package]` field of a project's Cargo.toml as written: `name`, `edition`, `description`...
/// - its value without quotes; `authors` as the list's items joined by commas.
pub fn package_field(project: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(project.join("Cargo.toml")).ok()?;
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[package]";
        } else if inside {
            let Some(rest) = line.strip_prefix(key) else { continue };
            let Some(v) = rest.trim_start().strip_prefix('=') else { continue };
            let v = v.trim();
            if v.starts_with('[') {
                return Some(v.trim_matches(['[', ']']).split(',').map(|s| s.trim().trim_matches('"')).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "));
            }
            return Some(v.trim_matches('"').to_string());
        }
    }
    None
}

/// The text of a Cargo.toml with a `[package]` field set (`value` empty: taken out). Its other
/// lines, comments and order kept; a new field goes after the last one of `[package]`.
pub fn with_package_field(text: &str, key: &str, value: &str, list: bool) -> String {
    let quoted = |v: &str| format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
    let line = if list {
        format!("{key} = [{}]", value.split(',').map(str::trim).filter(|s| !s.is_empty()).map(quoted).collect::<Vec<_>>().join(", "))
    } else {
        format!("{key} = {}", quoted(value))
    };
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut done, mut last_field) = (false, false, None);
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if inside && !done && !value.trim().is_empty() {
                let at = last_field.map(|i: usize| i + 1).unwrap_or(out.len());
                out.insert(at, line.clone());
                done = true;
            }
            inside = t == "[package]";
        } else if inside {
            let is_key = t.strip_prefix(key).is_some_and(|r| r.trim_start().starts_with('=') || r.starts_with('.'));
            if is_key {
                if !value.trim().is_empty() && !done {
                    out.push(line.clone());
                }
                done = true;
                continue;
            }
            if !t.is_empty() && !t.starts_with('#') {
                last_field = Some(out.len());
            }
        }
        out.push(l.to_string());
    }
    if inside && !done && !value.trim().is_empty() {
        let at = last_field.map(|i| i + 1).unwrap_or(out.len());
        out.insert(at, line);
    }
    out.join("\n") + "\n"
}

/// The table of Cargo.toml the web app's settings are kept in - cargo itself leaves it alone.
pub const WEB_APP_TABLE: &str = "[package.metadata.phai-web]";
/// The project's own settings Phai Studio keeps: the program file's icon.
pub const PHAI_TABLE: &str = "[package.metadata.phai]";

/// A field of `table` (`[package.metadata.phai-web]`) in a Cargo.toml's text, without quotes.
pub fn table_field(text: &str, table: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == table;
        } else if inside {
            let Some(rest) = line.strip_prefix(key) else { continue };
            let Some(v) = rest.trim_start().strip_prefix('=') else { continue };
            let v = v.trim();
            let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
            return Some(v.replace("\\\"", "\"").replace("\\\\", "\\"));
        }
    }
    None
}

/// A project's own way to build, from its Cargo.toml: `[package.metadata.phai.build]` (or
/// `[workspace.metadata.phai.build]` in a workspace's), and `.env` under it. A project built on
/// another's work (Phai Browser on Servo's) says where that work is built and what it needs, so
/// Studio's Build reuses it, as fast as the project's own script (the owner, 2026-12-04: "ถ้า build
/// ผ่าน phai studio จะเร็วนะ"):
///
/// ```toml
/// [workspace.metadata.phai.build]
/// target_dir = "servo/target"        # CARGO_TARGET_DIR, from the project's folder
/// path = "C:/Program Files/LLVM/bin; servo/target/dependencies/gstreamer/1.0/msvc_x86_64/bin"
/// release = true                     # always Release (a Debug build of it would take hours)
/// hide_folders = false               # keep RUSTFLAGS as they are: changing them builds it all again
/// [workspace.metadata.phai.build.env]
/// LIBCLANG_PATH = "C:/Program Files/LLVM/lib"
/// ```
/// `${NAME}` in a value is that environment variable (`${USERNAME}`).
#[derive(Debug, Clone, PartialEq)]
pub struct BuildSetup {
    pub target_dir: Option<PathBuf>,
    /// Folders put before the PATH, in order.
    pub path: Vec<PathBuf>,
    pub env: Vec<(String, String)>,
    pub release: bool,
    pub hide_folders: bool,
}

impl Default for BuildSetup {
    fn default() -> BuildSetup {
        BuildSetup { target_dir: None, path: Vec::new(), env: Vec::new(), release: false, hide_folders: true }
    }
}

/// `${NAME}` in `s` as the environment variable NAME (empty when it is not set).
fn expand(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("${") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        match after.find('}') {
            Some(j) => {
                out.push_str(&std::env::var(&after[..j]).unwrap_or_default());
                rest = &after[j + 1..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// A folder named in the setup: as it is when whole, else from the project's folder.
fn place(s: &str, project: &Path) -> PathBuf {
    let p = PathBuf::from(expand(s.trim()));
    if p.is_absolute() {
        p
    } else {
        project.join(p)
    }
}

/// The build setup in a Cargo.toml's text (`project`: its folder).
pub fn parse_build_setup(text: &str, project: &Path) -> BuildSetup {
    let mut b = BuildSetup::default();
    for table in ["[package.metadata.phai.build]", "[workspace.metadata.phai.build]"] {
        let field = |k: &str| table_field(text, table, k);
        if let Some(t) = field("target_dir").filter(|t| !t.is_empty()) {
            b.target_dir = Some(place(&t, project));
        }
        if let Some(p) = field("path") {
            b.path.extend(p.split(';').filter(|x| !x.trim().is_empty()).map(|x| place(x, project)));
        }
        if let Some(r) = field("release") {
            b.release = r == "true";
        }
        if let Some(h) = field("hide_folders") {
            b.hide_folders = h != "false";
        }
        let env_table = format!("{}.env]", &table[..table.len() - 1]);
        let mut inside = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                inside = line == env_table;
            } else if inside {
                if let Some((k, v)) = line.split_once('=') {
                    let v = v.trim();
                    let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
                    b.env.push((k.trim().to_string(), expand(v)));
                }
            }
        }
    }
    b
}

/// The project's build setup (none: Cargo as it is).
pub fn build_setup(project: &Path) -> BuildSetup {
    std::fs::read_to_string(project.join("Cargo.toml")).map(|t| parse_build_setup(&t, project)).unwrap_or_default()
}

/// Cargo's environment as the setup says.
fn apply_setup(cmd: &mut Command, b: &BuildSetup) {
    if let Some(t) = &b.target_dir {
        cmd.env("CARGO_TARGET_DIR", t);
    }
    if !b.path.is_empty() {
        let mut all: Vec<PathBuf> = b.path.clone();
        all.extend(std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default());
        if let Ok(p) = std::env::join_paths(all) {
            cmd.env("PATH", p);
        }
    }
    for (k, v) in &b.env {
        cmd.env(k, v);
    }
}

/// A step's arguments as the setup says: `--release` added when the project always builds Release.
pub fn setup_args(args: &[String], b: &BuildSetup) -> Vec<String> {
    let mut a = args.to_vec();
    if b.release && matches!(a.first().map(String::as_str), Some("build" | "test" | "clippy" | "clean")) && !a.iter().any(|x| x == "--release") {
        a.push("--release".into());
    }
    a
}

/// The text with `key` of `table` set (`value` empty: taken out); the table added at the end
/// when there is none.
pub fn with_table_field(text: &str, table: &str, key: &str, value: &str) -> String {
    let line = format!("{key} = \"{}\"", value.trim().replace('\\', "\\\\").replace('"', "\\\""));
    let set = !value.trim().is_empty();
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut found_table, mut done, mut last_field) = (false, false, false, None);
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if inside && !done && set {
                let at = last_field.map(|i: usize| i + 1).unwrap_or(out.len());
                out.insert(at, line.clone());
                done = true;
            }
            inside = t == table;
            if inside {
                found_table = true;
                last_field = Some(out.len());
            }
        } else if inside {
            if t.strip_prefix(key).is_some_and(|r| r.trim_start().starts_with('=')) {
                if set && !done {
                    out.push(line.clone());
                }
                done = true;
                continue;
            }
            if !t.is_empty() && !t.starts_with('#') {
                last_field = Some(out.len());
            }
        }
        out.push(l.to_string());
    }
    if inside && !done && set {
        let at = last_field.map(|i| i + 1).unwrap_or(out.len());
        out.insert(at, line.clone());
        done = true;
    }
    if !found_table && set && !done {
        while out.last().is_some_and(|l| l.trim().is_empty()) {
            out.pop();
        }
        out.push(String::new());
        out.push(table.to_string());
        out.push(line);
    }
    out.join("\n") + "\n"
}

#[cfg(test)]
mod web_app_tests {
    use super::*;

    #[test]
    fn the_web_app_s_table_set_changed_and_taken_out() {
        let toml = "[package]\nname = \"shop\"\n\n[dependencies]\nserde = \"1\"\n";
        let t = with_table_field(toml, WEB_APP_TABLE, "name", "ร้าน \"ดี\"");
        assert!(t.ends_with("[package.metadata.phai-web]\nname = \"ร้าน \\\"ดี\\\"\"\n"), "{t}");
        assert_eq!(table_field(&t, WEB_APP_TABLE, "name").as_deref(), Some("ร้าน \"ดี\""));
        let t = with_table_field(&t, WEB_APP_TABLE, "orientation", "portrait");
        let t = with_table_field(&t, WEB_APP_TABLE, "name", "Shop");
        assert!(t.contains("[package.metadata.phai-web]\nname = \"Shop\"\norientation = \"portrait\"\n"), "{t}");
        assert!(t.contains("[dependencies]\nserde = \"1\"\n"), "the rest kept: {t}");
        let t = with_table_field(&t, WEB_APP_TABLE, "name", "");
        assert_eq!(table_field(&t, WEB_APP_TABLE, "name"), None);
        assert_eq!(table_field(&t, WEB_APP_TABLE, "orientation").as_deref(), Some("portrait"));
        assert_eq!(table_field(&t, "[package]", "name").as_deref(), Some("shop"));
    }
}

/// The computers a build is for (Build > Platform; the owner, 2026-12-08: "rust เป็น universal
/// compiler ... compile เป็น win หรือ linux"): this Windows, or Linux on x86-64 or 64-bit ARM as
/// Rust names them. Linux is musl's: one static program, needing nothing on the computer it is
/// copied to (Alpine, Phai OS, any other), linked by Rust's own linker - no C tools on Windows.
#[cfg(windows)]
pub const PLATFORMS: [(&str, &str, Option<&str>); 3] = [
    ("windows", "Windows", None),
    ("linux", "Linux (x86-64)", Some("x86_64-unknown-linux-musl")),
    ("linux-arm64", "Linux (ARM64)", Some("aarch64-unknown-linux-musl")),
];

/// On Linux the first is this computer, as on Windows: a program for this Linux, then the others. Windows' from
/// here is the GNU one (Microsoft's linker is Windows' own); it needs its target added and a MinGW linker.
#[cfg(not(windows))]
pub const PLATFORMS: [(&str, &str, Option<&str>); 3] = [
    ("linux", "Linux", None),
    ("linux-arm64", "Linux (ARM64)", Some("aarch64-unknown-linux-musl")),
    ("windows", "Windows", Some("x86_64-pc-windows-gnu")),
];

/// The platform by its key in settings (`windows` for anything unknown).
pub fn platform_of(key: &str) -> usize {
    PLATFORMS.iter().position(|p| p.0 == key).unwrap_or(0)
}

/// What a build for `triple` adds to Cargo's words: `--target` and, unless the project's own
/// `.cargo/config.toml` names a linker for it, Rust's own (`rust-lld`), as phai-os does.
pub fn target_args(triple: Option<&str>, project: &Path) -> Vec<String> {
    let Some(t) = triple else { return Vec::new() };
    let mut a = vec!["--target".to_string(), t.to_string()];
    if !own_linker(project, t) {
        a.push("--config".into());
        a.push(format!("target.{t}.linker=\"rust-lld\""));
    }
    a
}

/// Whether a `.cargo/config.toml` (or `config`) in the project's folder or one above it names a
/// linker for `triple`: Cargo reads those too, and the project's choice stays.
pub fn own_linker(project: &Path, triple: &str) -> bool {
    let head = format!("[target.{triple}]");
    project.ancestors().any(|d| {
        ["config.toml", "config"].iter().any(|n| {
            let text = std::fs::read_to_string(d.join(".cargo").join(n)).unwrap_or_default();
            let Some(at) = text.find(&head) else { return false };
            // the table's own lines: up to the next table
            let rest = &text[at + head.len()..];
            let end = rest.find("\n[").unwrap_or(rest.len());
            rest[..end].lines().any(|l| l.trim_start().starts_with("linker"))
        })
    })
}

#[cfg(windows)]
/// `rustup target add triple` in the background, its words in Output as they come, then a line
/// saying whether it was added (a download: the window stays free meanwhile).
pub fn add_target(window: HWND, triple: &'static str) {
    let target = window.0 as isize;
    std::thread::spawn(move || {
        let mut cmd = Command::new("rustup");
        cmd.args(["target", "add", triple]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        #[cfg(windows)]
        {
            cmd.quiet();
        }
        post_line(target, format!("> rustup target add {triple}"));
        match cmd.output() {
            Ok(o) => {
                for l in String::from_utf8_lossy(&o.stderr).lines().chain(String::from_utf8_lossy(&o.stdout).lines()) {
                    post_line(target, l.to_string());
                }
            }
            Err(e) => post_line(target, format!("rustup: {e}")),
        }
        let words = if target_installed(triple) == Some(true) { phai_ui::text::tf("{0} added: build again.", &[&triple]) } else { phai_ui::text::tf("rustup could not add {0}. In a terminal: rustup target add {0}", &[&triple]) };
        post_line(target, words);
    });
}

/// Whether Rust has the standard library for `triple` on this computer (`rustup target add` puts
/// it in the toolchain's `lib/rustlib/<triple>`); None when rustc cannot be asked.
pub fn target_installed(triple: &str) -> Option<bool> {
    let mut cmd = Command::new("rustc");
    cmd.args(["--print", "sysroot"]);
    #[cfg(windows)]
    {
        cmd.quiet();
    }
    let out = cmd.output().ok().filter(|o| o.status.success())?;
    let root = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    Some(root.join("lib").join("rustlib").join(triple).join("lib").is_dir())
}

/// Why a project cannot be built for Linux yet, or None: it takes phai-ui or the `windows` crate
/// (Windows forms, drawn by Win32), as its Cargo.toml says. Forms for Phai OS (`platform =
/// "phai"`, phai-surface) and programs without windows build for Linux.
pub fn windows_only(project: &Path) -> Option<&'static str> {
    windows_only_in(&std::fs::read_to_string(project.join("Cargo.toml")).unwrap_or_default())
}

/// [`windows_only`] of a Cargo.toml's words: only what the program is built of counts (its
/// `[dependencies]`, and `[target.X.dependencies]` but for Windows' own X), not its metadata.
pub fn windows_only_in(text: &str) -> Option<&'static str> {
    let mut deps = false;
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if l.starts_with('[') {
            let table = l.trim_matches(|c| c == '[' || c == ']').replace(' ', "");
            let for_windows = table.contains("cfg(windows)") || table.contains("target_os=\"windows\"") || table.contains("-windows-");
            deps = (table == "dependencies" || table == "build-dependencies" || (table.starts_with("target.") && table.ends_with(".dependencies"))) && !for_windows;
            continue;
        }
        if !deps || !l.contains('=') {
            continue;
        }
        match l.split(['=', ' ', '.']).next().unwrap_or("") {
            // phai-ui's forms Phai draws itself (feature `drawn`, without Windows' own): Linux's (linux.rs)
            "phai-ui" if l.contains("\"drawn\"") && l.contains("default-features = false") => {}
            "phai-ui" => return Some("phai-ui"),
            "windows" | "windows-sys" => return Some("windows"),
            _ => {}
        }
    }
    None
}

/// Cargo's arguments for one step of a job: the subcommand and its flags. `whole` is every
/// project of the workspace (Visual Studio's Solution), else the one project `package`.
pub fn job_args(job: Job, whole: bool, package: Option<&str>, release: bool) -> Vec<Vec<String>> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    let mut clean = s(&["clean"]);
    if !whole {
        if let Some(p) = package {
            clean.extend(s(&["-p", p]));
        }
    }
    #[allow(unused_mut)]
    let mut build = s(&[if job == Job::Analyse { "clippy" } else { "build" }, "--message-format=json"]);
    if whole {
        build.push("--workspace".into());
    }
    if release {
        build.push("--release".into());
        clean.push("--release".into());
    }
    match job {
        Job::Build | Job::Analyse => vec![build],
        Job::Test => {
            build[0] = "test".into();
            if !whole {
                if let Some(p) = package {
                    build.extend(s(&["-p", p]));
                }
            }
            vec![build]
        }
        Job::Rebuild => vec![clean, build],
        Job::Clean => vec![clean],
    }
}

/// One test to run, for the next test job: a ▶ clicked in the editor's margin.
pub static TEST_FILTER: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// A program's file name on this system: `cargo.exe` on Windows, `cargo` on Linux.
pub fn exe_name(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// Where Cargo is: on the PATH, in `CARGO_HOME`, in the usual place, or in `D:\Tools\Rust`.
pub fn find_cargo() -> Option<PathBuf> {
    // The one Tools > Options names, when it is there.
    if let Some(own) = crate::setting_pub("cargo_path").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(own);
    }
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        places.extend(std::env::split_paths(&path));
    }
    if let Some(home) = std::env::var_os("CARGO_HOME") {
        places.push(PathBuf::from(home).join("bin"));
    }
    // the person's home: USERPROFILE on Windows, HOME on Linux
    if let Some(user) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        places.push(PathBuf::from(user).join(".cargo").join("bin"));
    }
    if cfg!(windows) {
        places.push(PathBuf::from(r"D:\Tools\Rust\cargo\bin"));
    }
    places.into_iter().map(|d| d.join(exe_name("cargo"))).find(|p| p.is_file())
}

/// This computer's folders and the short names a Release build gives them instead, so the
/// program handed to others does not carry `C:\Users\<name>\...`: a panic's place, the paths
/// of the libraries and of Rust's own library read `app\src\..`, `cargo\registry\..`,
/// `rustup\toolchains\..`. The home folder is `~` for anything else under it (a library of the
/// project's own next to it). The wider folders come first, since rustc takes the last that fits.
pub fn hidden_folders(project: &Path) -> Vec<(PathBuf, &'static str)> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let mut pairs: Vec<(PathBuf, &'static str)> = Vec::new();
    if let Some(h) = &home {
        pairs.push((h.clone(), "~"));
    }
    if let Some(c) = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(".cargo"))) {
        pairs.push((c, "cargo"));
    }
    if let Some(r) = std::env::var_os("RUSTUP_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(".rustup"))) {
        pairs.push((r, "rustup"));
    }
    if let Some(libs) = crate::web::phai_web_path().parent() {
        pairs.push((libs.to_path_buf(), "phai"));
    }
    if let Some(t) = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from) {
        pairs.push((t, "target"));
    }
    pairs.push((project.to_path_buf(), "app"));
    // Each as it was given and as the disk names it (a junction followed), once.
    let mut out: Vec<(PathBuf, &'static str)> = Vec::new();
    for (p, to) in pairs {
        let disk = p.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or_else(|_| p.clone());
        for form in [p, disk] {
            if form.is_absolute() && !out.iter().any(|(q, _)| q == &form) {
                out.push((form, to));
            }
        }
    }
    out.sort_by_key(|(p, _)| p.components().count());
    out
}

/// `--config` for cargo that adds rustc flags to the project's own (its .cargo/config's are kept;
/// RUSTFLAGS would replace them), each a TOML string so a folder with spaces stays one flag.
pub fn rustflags_config(flags: &[String]) -> String {
    let items: Vec<String> = flags.iter().map(|f| format!("\"{}\"", f.replace('\\', "\\\\").replace('"', "\\\""))).collect();
    format!("build.rustflags = [{}]", items.join(", "))
}

/// A Release build's cargo command given [`hidden_folders`]. Set RUSTFLAGS or
/// CARGO_ENCODED_RUSTFLAGS win over `--config`, so then the flags go on the end of those.
pub fn hide_folders(cmd: &mut Command, project: &Path) {
    let flags: Vec<String> = hidden_folders(project).iter().map(|(from, to)| format!("--remap-path-prefix={}={to}", from.display())).collect();
    if let Some(own) = std::env::var("CARGO_ENCODED_RUSTFLAGS").ok().filter(|s| !s.is_empty()) {
        let mut all = vec![own];
        all.extend(flags);
        cmd.env("CARGO_ENCODED_RUSTFLAGS", all.join("\u{1f}"));
    } else if let Some(own) = std::env::var("RUSTFLAGS").ok().filter(|s| !s.trim().is_empty()) {
        // Spaces split RUSTFLAGS: such a folder keeps its name.
        let mut all = vec![own];
        all.extend(flags.into_iter().filter(|f| !f.contains(' ')));
        cmd.env("RUSTFLAGS", all.join(" "));
    } else {
        cmd.arg("--config").arg(rustflags_config(&flags));
    }
}

/// A file a Release build's message names by its short name (`phai\phai-ui\src\grid.rs`) as
/// it is on this computer, so the Error List still opens it.
pub fn unhide(file: &Path, project: &Path) -> Option<PathBuf> {
    let mut parts = file.components();
    let first = parts.next()?.as_os_str().to_str()?.to_string();
    let rest = parts.as_path();
    hidden_folders(project).into_iter().rev().filter(|(_, to)| *to == first).map(|(from, _)| from.join(rest)).find(|p| p.exists())
}

/// Folders of this computer still in a built program (a Publish's check): the home folder and
/// the project, as bytes and as UTF-16.
pub fn folders_left_in(program: &[u8], project: &Path) -> Vec<PathBuf> {
    let has = |s: &str| {
        let wide: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        program.windows(s.len()).any(|w| w.eq_ignore_ascii_case(s.as_bytes())) || program.windows(wide.len()).any(|w| w.eq_ignore_ascii_case(&wide))
    };
    let mut out = Vec::new();
    for p in [std::env::var_os("USERPROFILE").map(PathBuf::from), Some(project.to_path_buf())].into_iter().flatten() {
        let s = p.to_string_lossy().to_string();
        if s.len() > 3 && has(&s) && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Rust code as rustfmt writes it - the project's edition, its `rustfmt.toml` if it has one.
pub fn rustfmt(code: &str, file: &Path) -> Result<String, String> {
    use std::io::Write;
    let exe = find_cargo().map(|c| c.with_file_name(exe_name("rustfmt"))).filter(|p| p.is_file()).ok_or("rustfmt is not installed: rustup component add rustfmt")?;
    let project = project_of(file);
    let edition = project
        .as_ref()
        .and_then(|d| std::fs::read_to_string(d.join("Cargo.toml")).ok())
        .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("edition").and_then(|v| v.trim_start().strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_string())))
        .filter(|e| e.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or_else(|| "2021".into());
    let mut c = std::process::Command::new(exe);
    c.args(["--edition", &edition, "--emit", "stdout", "--quiet"]);
    if let Some(d) = &project {
        c.current_dir(d);
    }
    {
        c.quiet();
    }
    let mut child = c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    child.stdin.take().ok_or("no stdin")?.write_all(code.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().find(|l| l.starts_with("error")).unwrap_or("rustfmt could not read this code").to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"))
}

/// The folder with the `Cargo.toml` that holds `file`.
pub fn project_of(file: &Path) -> Option<PathBuf> {
    file.parent()?.ancestors().find(|d| d.join("Cargo.toml").is_file()).map(Path::to_path_buf)
}

/// The Cargo workspace a file is in: the folder whose `Cargo.toml` has `[workspace]` above it, or
/// its own project when it is in none.
pub fn workspace_of(file: &Path) -> Option<PathBuf> {
    let own = project_of(file)?;
    let top = own.ancestors().filter(|d| std::fs::read_to_string(d.join("Cargo.toml")).is_ok_and(|t| t.lines().any(|l| l.trim() == "[workspace]"))).last();
    Some(top.map(Path::to_path_buf).unwrap_or(own))
}

/// Whether a file is someone else's code - the standard library, or a crate Cargo fetched - which
/// the language server of the project that uses it already knows.
pub fn is_library(file: &Path) -> bool {
    let p = file.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    ["\\toolchains\\", "\\registry\\src\\", "\\git\\checkouts\\"].iter().any(|m| p.contains(m))
}

#[derive(Deserialize)]
struct Line {
    reason: String,
    #[serde(default)]
    message: Option<Message>,
    #[serde(default)]
    executable: Option<PathBuf>,
    #[serde(default)]
    success: Option<bool>,
    #[serde(default)]
    manifest_path: Option<PathBuf>,
}

#[derive(Deserialize)]
struct Message {
    level: String,
    message: String,
    #[serde(default)]
    spans: Vec<Span>,
    /// rustc's or clippy's code for it (`E0308`, `clippy::needless_return`), when it has one.
    #[serde(default)]
    code: Option<Code>,
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Span {
    file_name: String,
    line_start: u32,
    column_start: u32,
    is_primary: bool,
}

/// What one line of Cargo's JSON adds to `out`. Lines that are not JSON are Cargo's own words.
pub fn take_line(line: &str, project: &Path, wanted_manifest: &Path, out: &mut Outcome, other: &mut Vec<String>) {
    let Ok(l) = serde_json::from_str::<Line>(line) else {
        if !line.trim().is_empty() {
            other.push(line.trim().to_string());
        }
        return;
    };
    match l.reason.as_str() {
        "compiler-message" => {
            let Some(m) = l.message else { return };
            let error = m.level == "error";
            if !error && m.level != "warning" {
                return;
            }
            // "aborting due to 2 previous errors" and "N warnings emitted" say nothing new.
            if m.spans.is_empty() && (m.message.starts_with("aborting due to") || m.message.contains("warning emitted") || m.message.contains("warnings emitted")) {
                return;
            }
            let span = m.spans.iter().find(|s| s.is_primary).or(m.spans.first());
            let d = Diagnostic {
                error,
                code: m.code.map(|c| c.code).filter(|c| !c.is_empty()),
                message: m.message,
                file: span.map(|s| {
                    let p = PathBuf::from(&s.file_name);
                    if p.is_absolute() {
                        p
                    } else if project.join(&p).exists() {
                        project.join(p)
                    } else {
                        // A Release build names this computer's folders by their short names.
                        unhide(&p, project).unwrap_or_else(|| project.join(p))
                    }
                }),
                line: span.map(|s| s.line_start).unwrap_or(0),
                column: span.map(|s| s.column_start).unwrap_or(0),
            };
            if !out.diagnostics.contains(&d) {
                out.diagnostics.push(d);
            }
        }
        "compiler-artifact" => {
            if l.executable.is_some() && l.manifest_path.as_deref().is_none_or(|m| same_file(m, wanted_manifest)) {
                out.executable = l.executable;
            }
        }
        "build-finished" => out.ok = l.success.unwrap_or(false),
        _ => {}
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// The next build is for Start Debugging (F5): the project's own package built with full debug
/// information, so the debugger shows its variables, whatever `[profile.dev] debug` says (Phai's
/// projects keep `"line-tables-only"`: line numbers for errors, a target folder half the size; the
/// owner, 2026-12-18). Only the project's package: its libraries stay the ones every build shares.
pub static FULL_DEBUG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What `cargo build` is told for F5: the package's own profile set to full debug information (a
/// setting given to Cargo wins over the project's Cargo.toml).
pub fn full_debug_args(package: &str) -> [String; 2] {
    ["--config".to_string(), format!("profile.dev.package.\"{package}\".debug = \"full\"")]
}

/// The cargo of the build going on, its process id; and whether it was cancelled.
static BUILDING: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);
static CANCELLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Build > Cancel Build (Ctrl+Break): the cargo building now ended with everything it started
/// (rustc too), the steps after it not taken. Whether a build was going on.
pub fn cancel() -> bool {
    let Some(pid) = *BUILDING.lock().unwrap_or_else(|e| e.into_inner()) else { return false };
    CANCELLED.store(true, std::sync::atomic::Ordering::Relaxed);
    // Its whole tree: cargo's rustc and build scripts would go on without it.
    crate::host::end_tree(pid);
    true
}

#[cfg(windows)]
/// Does `job` to `project` (all of its workspace when `whole`) on another thread, each step in
/// turn, and posts [`WM_BUILD_DONE`] to `window` when it ends.
/// `triple`: the platform built for ([`PLATFORMS`]; None: this Windows). Tests always run here: a
/// test is a program too, and a Linux one cannot run on Windows.
pub fn run_job(window: HWND, project: PathBuf, job: Job, whole: bool, then_run: bool, release: bool, triple: Option<&'static str>) {
    run_job_to(to_window(window.0 as isize), project, job, whole, then_run, release, triple);
}

/// [`run_job`] told to `sink`, on every system: its lines as they come, its outcome at the end.
pub fn run_job_to(sink: Sink, project: PathBuf, job: Job, whole: bool, then_run: bool, release: bool, triple: Option<&'static str>) {
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let mut out = Outcome { then_run, job, ok: true, ..Default::default() };
        let package = package_name(&project);
        let one = if job == Job::Test { TEST_FILTER.lock().unwrap_or_else(|e| e.into_inner()).take() } else { None };
        // a project with its own way to build (Servo under it) is built as it says
        let full_debug = FULL_DEBUG.swap(false, std::sync::atomic::Ordering::Relaxed) && !release && build_setup(&project) == BuildSetup::default();
        CANCELLED.store(false, std::sync::atomic::Ordering::Relaxed);
        for mut args in job_args(job, whole, package.as_deref(), release) {
            if job != Job::Test {
                args.extend(target_args(triple, &project));
            }
            if full_debug && args.first().is_some_and(|a| a == "build") {
                if let Some(p) = &package {
                    args.extend(full_debug_args(p));
                }
            }
            // One test only: its path ends so (`web::tests::name` in `app::web::tests::name`).
            if let Some(name) = &one {
                args.push(name.clone());
            }
            step(&sink, &project, &args, &mut out);
            if CANCELLED.swap(false, std::sync::atomic::Ordering::Relaxed) {
                out.ok = false;
                out.then_run = false;
                out.cargo_error = None;
                sink(Report::Line(phai_ui::text::t("Build cancelled").to_string()));
                break;
            }
            if !out.ok || out.no_cargo {
                break;
            }
        }
        out.seconds = started.elapsed().as_secs_f32();
        let swept = out.ok && !out.no_cargo;
        sink(Report::Done(Box::new(out)));
        if swept {
            sweep_after(&sink, &project);
        }
    });
}

/// After a build that went through, behind it: the target folder's older builds taken away
/// (sweep.rs: a new build takes the old one's place), said in Output when something went.
fn sweep_after(sink: &Sink, project: &Path) {
    if let Some(t) = crate::sweep::target_of(project) {
        if let Some(l) = crate::sweep::sweep(&t, std::time::SystemTime::now()).line(&t) {
            sink(Report::Line(l));
        }
    }
}

/// The projects of a workspace: the folders its `[workspace] members` name (a `*` at the end of
/// one taken as every folder with a Cargo.toml there), or the workspace itself when it is a
/// package with none.
pub fn workspace_members(ws: &Path) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(ws.join("Cargo.toml")).unwrap_or_default();
    let mut out = Vec::new();
    if let Some(i) = text.find("members") {
        let rest = &text[i..];
        if let (Some(a), Some(b)) = (rest.find('['), rest.find(']')) {
            for m in rest[a + 1..b].split(',').map(|s| s.trim().trim_matches('"')).filter(|s| !s.is_empty()) {
                if let Some(dir) = m.strip_suffix("/*") {
                    let mut found: Vec<PathBuf> = std::fs::read_dir(ws.join(dir)).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.join("Cargo.toml").is_file()).collect()).unwrap_or_default();
                    found.sort();
                    out.extend(found);
                } else if ws.join(m).join("Cargo.toml").is_file() {
                    out.push(ws.join(m));
                }
            }
        }
    }
    if out.is_empty() && package_name(ws).is_some() {
        out.push(ws.to_path_buf());
    }
    out
}

#[cfg(windows)]
/// Batch Build: each (project, Release?) built one after another with `job`, as one outcome -
/// every diagnostic, ok only when all were.
pub fn run_batch(window: HWND, list: Vec<(PathBuf, bool)>, job: Job, triple: Option<&'static str>) {
    let target = window.0 as isize;
    let sink = to_window(target);
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let mut all = Outcome { job, ok: true, ..Default::default() };
        for (project, release) in list {
            let mut out = Outcome { job, ok: true, ..Default::default() };
            let package = package_name(&project);
            let on = PLATFORMS.iter().find(|p| p.2 == triple).map_or("Windows", |p| p.1);
            post_line(target, format!("------ {} {} {on} ------", package.as_deref().unwrap_or("?"), if release { "Release" } else { "Debug" }));
            for mut args in job_args(job, false, package.as_deref(), release) {
                if job != Job::Test {
                    args.extend(target_args(triple, &project));
                }
                step(&sink, &project, &args, &mut out);
                if !out.ok || out.no_cargo {
                    break;
                }
            }
            if out.ok && !out.no_cargo {
                sweep_after(&sink, &project);
            }
            all.ok &= out.ok;
            all.no_cargo |= out.no_cargo;
            all.diagnostics.extend(out.diagnostics);
            if out.cargo_error.is_some() {
                all.cargo_error = out.cargo_error;
            }
            if out.no_cargo {
                break;
            }
        }
        all.seconds = started.elapsed().as_secs_f32();
        let boxed = Box::into_raw(Box::new(all));
        unsafe {
            if wm::PostMessageW(Some(HWND(target as *mut _)), WM_BUILD_DONE, WPARAM(0), LPARAM(boxed as isize)).is_err() {
                drop(Box::from_raw(boxed));
            }
        }
    });
}

/// A project never built (no Debug program yet - new, or just copied): its first build begun at
/// once, out of sight and at a low priority, while the form is designed. Its libraries - the
/// `windows` crate and Phai's - take about 27 s the first time; F5 then finds them built and takes
/// a second. A build started meanwhile waits for this one, never longer than it would have taken.
pub fn warm_up(project: &Path) {
    // Photographed for the guide or a test: nothing running behind it.
    if std::env::var_os("PHAI_SHOT").is_some() || crate::setting_pub("warm_build").as_deref() == Some("0") {
        return;
    }
    let Some(name) = package_name(project) else { return };
    // a project with its own way to build (Servo under it): never a Debug build behind its back
    if build_setup(project) != BuildSetup::default() {
        return;
    }
    if project.join("target").join("debug").join(exe_name(&name)).is_file() {
        return;
    }
    // Once a project while Studio runs: its forms opened one after another start one build.
    static BEGUN: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    {
        let mut begun = BEGUN.lock().unwrap_or_else(|e| e.into_inner());
        if begun.iter().any(|p| p == project) {
            return;
        }
        begun.push(project.to_path_buf());
    }
    let Some(cargo) = find_cargo() else { return };
    let _ = Command::new(cargo)
        .args(["build", "--quiet", "--manifest-path"])
        .arg(project.join("Cargo.toml"))
        .current_dir(project)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .quiet_low()
        .spawn();
}

/// One run of Cargo: its output to the Output pane, its JSON diagnostics into `out`.
fn step(sink: &Sink, project: &Path, args: &[String], out: &mut Outcome) {
    {
        match find_cargo() {
            None => out.no_cargo = true,
            Some(cargo) => {
                let manifest = project.join("Cargo.toml");
                // the project's own way to build (Cargo.toml's [package.metadata.phai.build])
                let setup = build_setup(project);
                let args = &setup_args(args, &setup)[..];
                sink(Report::Line(format!("> cargo {} --manifest-path {}", args.join(" "), manifest.display())));
                out.ok = false;
                let mut cmd = Command::new(cargo);
                cmd.args(args).arg("--manifest-path").arg(&manifest);
                apply_setup(&mut cmd, &setup);
                // A Release build is the one handed to others: this computer's folders kept out
                // (unless the project says its RUSTFLAGS must stay: a change builds all again).
                if setup.hide_folders && args.iter().any(|a| a == "--release") && args.first().is_some_and(|a| a != "clean") {
                    hide_folders(&mut cmd, project);
                }
                let child = cmd
                    .current_dir(project)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .quiet()
                    .spawn();
                match child {
                    Err(_) => out.no_cargo = true,
                    Ok(mut child) => {
                        *BUILDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(child.id());
                        // Cargo's progress and its own errors come on stderr; read it alongside.
                        let stderr = child.stderr.take();
                        let to = sink.clone();
                        let errs = std::thread::spawn(move || {
                            let mut kept = Vec::new();
                            if let Some(s) = stderr {
                                for line in BufReader::new(s).lines().map_while(Result::ok) {
                                    to(Report::Line(line.clone()));
                                    kept.push(line);
                                }
                            }
                            kept
                        });
                        let mut other = Vec::new();
                        if let Some(stdout) = child.stdout.take() {
                            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                                take_line(&line, project, &manifest, out, &mut other);
                            }
                        }
                        // A test run's words: shown as they are, and read for each test.
                        for l in &other {
                            sink(Report::Line(l.clone()));
                        }
                        out.tests.extend(tests_of(&other));
                        let status = child.wait().ok();
                        *BUILDING.lock().unwrap_or_else(|e| e.into_inner()) = None;
                        let err_lines = errs.join().unwrap_or_default();
                        out.ok = status.is_some_and(|s| s.success());
                        if !out.ok {
                            out.ok = false;
                            if out.diagnostics.is_empty() {
                                let words: Vec<&String> = err_lines.iter().filter(|l| l.contains("error")).collect();
                                out.cargo_error = Some(if words.is_empty() { err_lines.join("\n") } else { words.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n") });
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(windows)]
/// Starts the built program, its folder as the working one.
pub fn run(exe: &Path, target: HWND) -> std::io::Result<Child> {
    run_to(exe, to_window(target.0 as isize))
}

/// [`run`], what the program prints told to `sink` line by line, on every system.
pub fn run_to(exe: &Path, sink: Sink) -> std::io::Result<Child> {
    let mut c = Command::new(exe);
    if let Some(dir) = exe.parent() {
        c.current_dir(dir);
    }
    // No console window: what the program prints goes to the Output pane, as in Visual Studio.
    let mut child = c.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null()).quiet().spawn()?;
    if let Some(out) = child.stdout.take() {
        let to = sink.clone();
        std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(|l| to(Report::Line(l))));
    }
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || BufReader::new(err).lines().map_while(Result::ok).for_each(|l| sink(Report::Line(l))));
    }
    Ok(child)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_says_how_it_is_built() {
        let toml = "[workspace]\nmembers = [\"crates/phai-browser\"]\n\n[workspace.metadata.phai.build]\ntarget_dir = \"servo/target\"\npath = \"C:/Program Files/LLVM/bin; servo/bin\"\nrelease = true\nhide_folders = false\n\n[workspace.metadata.phai.build.env]\nLIBCLANG_PATH = \"C:/Program Files/LLVM/lib\"\nPYTHON3 = \"python\"\n";
        let project = Path::new("D:/p");
        let b = parse_build_setup(toml, project);
        assert_eq!(b.target_dir, Some(project.join("servo/target")));
        assert_eq!(b.path, vec![PathBuf::from("C:/Program Files/LLVM/bin"), project.join("servo/bin")]);
        assert_eq!(b.env, vec![("LIBCLANG_PATH".to_string(), "C:/Program Files/LLVM/lib".to_string()), ("PYTHON3".to_string(), "python".to_string())]);
        assert!(b.release && !b.hide_folders);
        let a = setup_args(&["build".to_string(), "--message-format=json".to_string()], &b);
        assert_eq!(a.last().map(String::as_str), Some("--release"), "always Release");
        assert_eq!(setup_args(&["build".to_string(), "--release".to_string()], &b).len(), 2, "once");
        assert_eq!(parse_build_setup("[package]\nname = \"x\"\n", project), BuildSetup::default(), "none: Cargo as it is");
        std::env::set_var("PHAI_TEST_NAME", "rung");
        assert_eq!(expand("C:/Users/${PHAI_TEST_NAME}/.local/bin"), "C:/Users/rung/.local/bin");
    }

    #[test]
    fn nothing_building_nothing_to_cancel() {
        assert!(!cancel());
    }

    /// Build > Cancel Build: a build whose build script would take a minute ends within seconds of
    /// Ctrl+Break, cargo and the script both, the build failed. Runs cargo.
    #[test]
    #[ignore]
    fn a_build_is_cancelled() {
        let dir = std::env::temp_dir().join(format!("phai-cancel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]
name = \"slow\"
version = \"0.1.0\"
edition = \"2021\"

[workspace]
").unwrap();
        std::fs::write(dir.join("build.rs"), "fn main() { std::thread::sleep(std::time::Duration::from_secs(60)); }
").unwrap();
        std::fs::write(dir.join("src").join("main.rs"), "fn main() {}
").unwrap();
        let project = dir.clone();
        let started = std::time::Instant::now();
        let builder = std::thread::spawn(move || {
            let mut out = Outcome { ok: true, ..Default::default() };
            step(&(std::sync::Arc::new(|_: Report| {}) as Sink), &project, &["build".to_string()], &mut out);
            out.ok
        });
        // Its build script running.
        while BUILDING.lock().unwrap().is_none() && started.elapsed().as_secs() < 30 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        std::thread::sleep(std::time::Duration::from_secs(5));
        assert!(cancel(), "a build was going on");
        let ok = builder.join().unwrap();
        let took = started.elapsed().as_secs();
        assert!(!ok, "a cancelled build has not succeeded");
        assert!(took < 30, "ended at once, not after the script's minute: {took} s");
        assert!(BUILDING.lock().unwrap().is_none());
        assert!(!cancel(), "nothing left to cancel");
        CANCELLED.store(false, std::sync::atomic::Ordering::Relaxed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cargo_json_becomes_diagnostics_and_the_program_path() {
        let project = Path::new(r"C:\p");
        let manifest = project.join("Cargo.toml");
        let mut out = Outcome::default();
        let mut other = Vec::new();
        let lines = [
            r#"{"reason":"compiler-message","message":{"level":"error","code":{"code":"E0425","explanation":"An unresolved name was used."},"message":"cannot find value `x` in this scope","spans":[{"file_name":"src\\main.rs","line_start":7,"column_start":13,"is_primary":true}]}}"#,
            r#"{"reason":"compiler-message","message":{"level":"warning","code":null,"message":"unused variable: `y`","spans":[{"file_name":"src\\main.rs","line_start":3,"column_start":9,"is_primary":true}]}}"#,
            r#"{"reason":"compiler-message","message":{"level":"error","message":"aborting due to 1 previous error","spans":[]}}"#,
            r#"{"reason":"compiler-message","message":{"level":"note","message":"a note","spans":[]}}"#,
            r#"{"reason":"compiler-artifact","executable":"C:\\p\\target\\debug\\app.exe"}"#,
            r#"{"reason":"build-finished","success":false}"#,
            "   Compiling app v0.1.0",
        ];
        for l in lines {
            take_line(l, project, &manifest, &mut out, &mut other);
        }
        assert_eq!(out.diagnostics.len(), 2, "the error and the warning; not the summary or the note");
        assert!(out.diagnostics[0].error);
        assert_eq!(out.diagnostics[0].file.as_deref(), Some(Path::new(r"C:\p\src\main.rs")));
        assert_eq!((out.diagnostics[0].line, out.diagnostics[0].column), (7, 13));
        assert_eq!(out.diagnostics[0].code.as_deref(), Some("E0425"), "the Error List's code");
        assert_eq!(out.diagnostics[1].code, None, "none given: none");
        assert!(!out.diagnostics[1].error);
        assert_eq!(out.executable.as_deref(), Some(Path::new(r"C:\p\target\debug\app.exe")));
        assert!(!out.ok);
        assert_eq!(other, vec!["Compiling app v0.1.0".to_string()]);
    }

    /// Start Debugging's build: the project's own package with full debug information, its library
    /// with the line tables its Cargo.toml asks for, the library not built again.
    #[test]
    fn start_debugging_builds_the_project_with_its_variables() {
        let Some(cargo) = find_cargo() else { return };
        let dir = std::env::temp_dir().join(format!("phai-full-debug-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("dep/src")).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"my-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\ndep = { path = \"dep\" }\n\n[workspace]\n\n[profile.dev]\ndebug = \"line-tables-only\"\n").unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() { println!(\"{}\", dep::WORD); }\n").unwrap();
        std::fs::write(dir.join("dep/Cargo.toml"), "[package]\nname = \"dep\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").unwrap();
        std::fs::write(dir.join("dep/src/lib.rs"), "pub const WORD: &str = \"hi\";\n").unwrap();
        // each part built: (name, its debug information, built now rather than found built)
        let build = |extra: &[String]| -> Vec<(String, String, bool)> {
            let o = Command::new(&cargo).args(["build", "--offline", "--message-format=json"]).args(extra).env_remove("CARGO_TARGET_DIR").current_dir(&dir).output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .filter(|v| v["reason"] == "compiler-artifact")
                .map(|v| (v["target"]["name"].as_str().unwrap_or("").to_string(), v["profile"]["debuginfo"].to_string(), v["fresh"] == false))
                .collect()
        };
        let plain = build(&[]);
        assert!(plain.iter().all(|(_, d, _)| d == "\"line-tables-only\""), "{plain:?}");
        let f5 = build(&full_debug_args("my-app"));
        let app = f5.iter().find(|(n, _, _)| n == "my-app").unwrap();
        let lib = f5.iter().find(|(n, _, _)| n == "dep").unwrap();
        assert_eq!((app.1.as_str(), app.2), ("2", true), "{f5:?}");
        assert_eq!((lib.1.as_str(), lib.2), ("\"line-tables-only\"", false), "{f5:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_project_is_the_nearest_folder_with_a_cargo_toml() {
        let form = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../sample/src/main_window.phf"));
        let p = project_of(form).unwrap();
        assert!(p.join("Cargo.toml").is_file());
        assert!(p.ends_with("sample"), "{}", p.display());
    }

    #[test]
    fn build_menu_jobs_are_cargos_commands() {
        let a = job_args(Job::Rebuild, false, Some("sample"), false);
        assert_eq!(a[0], ["clean", "-p", "sample"]);
        assert_eq!(a[1], ["build", "--message-format=json"]);
        let a = job_args(Job::Analyse, true, Some("x"), true);
        assert_eq!(a, vec![vec!["clippy", "--message-format=json", "--workspace", "--release"]]);
        assert_eq!(job_args(Job::Clean, true, Some("x"), false), vec![vec!["clean"]]);
    }

    #[test]
    fn test_results_are_read_with_why_they_failed() {
        let lines: Vec<String> = [
            "running 3 tests",
            "test model::tests::adds ... ok",
            "test model::tests::slow ... ignored, needs a database",
            "test model::tests::breaks ... FAILED",
            "failures:",
            "---- model::tests::breaks stdout ----",
            "thread 'model::tests::breaks' panicked at src\\model.rs:9:5:",
            "assertion `left == right` failed",
            "test result: FAILED. 1 passed; 1 failed; 1 ignored",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let t = tests_of(&lines);
        assert_eq!(t.len(), 3);
        assert_eq!((t[0].name.as_str(), t[0].outcome.as_str()), ("model::tests::adds", "ok"));
        assert_eq!(t[1].outcome, "ignored");
        assert_eq!((t[2].outcome.as_str(), t[2].message.as_str()), ("FAILED", "assertion `left == right` failed"));
        assert_eq!(job_args(Job::Test, false, Some("app"), false), vec![vec!["test".to_string(), "--message-format=json".into(), "-p".into(), "app".into()]]);
    }

    #[test]
    fn a_workspace_lists_its_projects() {
        // This repository's own workspace, from the studio's folder.
        let ws = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let names: Vec<String> = workspace_members(&ws).iter().filter_map(|p| package_name(p)).collect();
        for want in ["phai-ui", "phai-studio", "phai-setup", "phai-pack"] {
            assert!(names.iter().any(|n| n == want), "{want} in {names:?}");
        }
    }

    #[test]
    fn package_fields_are_set_in_place() {
        let toml = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nregex = \"1\"\n";
        let t = with_package_field(toml, "version", "1.2.0", false);
        assert!(t.contains("version = \"1.2.0\"") && !t.contains("0.1.0"));
        let t = with_package_field(&t, "description", "A shop", false);
        assert!(t.find("description").unwrap() < t.find("[dependencies]").unwrap(), "a new field stays in [package]");
        let t = with_package_field(&t, "authors", "Monrak Net, Phai", true);
        assert!(t.contains("authors = [\"Monrak Net\", \"Phai\"]"));
        let t = with_package_field(&t, "description", "", false);
        assert!(!t.contains("description"), "empty takes it out");
        assert!(t.contains("regex = \"1\""), "the rest kept");
        // version.workspace = true is replaced by a version of its own.
        let w = with_package_field("[package]\nname = \"a\"\nversion.workspace = true\n", "version", "2.0.0", false);
        assert!(w.contains("version = \"2.0.0\"") && !w.contains("workspace"));
    }

    /// Build > Platform: Linux adds --target and Rust's own linker, Windows nothing; a project
    /// that names its own linker keeps it.
    #[test]
    fn a_build_for_linux_names_its_target_and_linker() {
        let dir = std::env::temp_dir().join(format!("phai-platform-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        let app = dir.join("app");
        assert!(target_args(None, &app).is_empty(), "Windows: as before");
        let a = target_args(PLATFORMS[1].2, &app);
        assert_eq!(a, ["--target", "x86_64-unknown-linux-musl", "--config", "target.x86_64-unknown-linux-musl.linker=\"rust-lld\""]);
        assert_eq!(target_args(PLATFORMS[2].2, &app)[1], "aarch64-unknown-linux-musl");
        // the workspace above says its own linker for x86-64 (not for ARM): that one is kept
        std::fs::create_dir_all(dir.join(".cargo")).unwrap();
        let config = "[target.x86_64-unknown-linux-musl]\nlinker = \"musl-gcc\"\n\n[target.aarch64-unknown-linux-musl]\nrunner = \"qemu\"\n";
        std::fs::write(dir.join(".cargo").join("config.toml"), config).unwrap();
        assert_eq!(target_args(PLATFORMS[1].2, &app), ["--target", "x86_64-unknown-linux-musl"]);
        assert_eq!(target_args(PLATFORMS[2].2, &app).len(), 4, "a runner is no linker");
        assert_eq!(platform_of("linux-arm64"), 2);
        assert_eq!(platform_of("beos"), 0, "unknown: Windows");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What cannot be built for Linux yet: Windows forms (phai-ui) or the windows crate, in what
    /// the program is built of; not when they are only for Windows, nor a word in metadata.
    #[test]
    fn windows_forms_are_told_apart_from_phai_os_forms() {
        let ui = "[package]\nname = \"shop\"\n\n[dependencies]\nphai-ui = { path = \"../phai-ui\" }\n";
        assert_eq!(windows_only_in(ui), Some("phai-ui"));
        assert_eq!(windows_only_in("[dependencies]\nwindows = { version = \"0.62\" }\n"), Some("windows"));
        assert_eq!(windows_only_in("[dependencies]\nphai-ui.workspace = true\n"), Some("phai-ui"));
        let os = "[package]\nname = \"calc\"\n\n[dependencies]\nphai-surface = { path = \"x\" }\n\n[target.'cfg(windows)'.dependencies]\nwindows = \"0.62\"\nphai-ui = { path = \"y\" }\n";
        assert_eq!(windows_only_in(os), None, "Windows' own table");
        assert_eq!(windows_only_in("[package.metadata.phai]\nwindows = \"yes\"\nphai-ui = 1\n"), None, "metadata");
        assert_eq!(windows_only_in("[target.x86_64-pc-windows-msvc.dependencies]\nwindows = \"0.62\"\n"), None);
        assert_eq!(windows_only_in("[target.'cfg(unix)'.dependencies]\nphai-ui = \"1\"\n"), Some("phai-ui"));
        assert_eq!(windows_only_in(""), None);
    }

    /// Rust on this computer answers whether a platform's library is installed.
    #[test]
    fn rust_says_whether_a_platform_is_installed() {
        assert_eq!(target_installed("x86_64-pc-windows-msvc"), Some(true));
        assert_eq!(target_installed("no-such-target-at-all"), Some(false));
    }

    #[test]
    fn release_flags_keep_a_folder_with_spaces_whole_in_toml() {
        let c = rustflags_config(&[r"--remap-path-prefix=C:\Users\A B\x=app".into(), "-Cfoo=\"q\"".into()]);
        assert_eq!(c, r#"build.rustflags = ["--remap-path-prefix=C:\\Users\\A B\\x=app", "-Cfoo=\"q\""]"#);
    }

    #[test]
    fn the_home_folder_first_and_the_project_last() {
        let project = std::env::temp_dir().join("phai-hide-order");
        let f = hidden_folders(&project);
        let names: Vec<&str> = f.iter().map(|(_, t)| *t).collect();
        assert_eq!(names.first(), Some(&"~"), "{f:?}");
        assert_eq!(names.last(), Some(&"app"), "{f:?}");
        let depth: Vec<usize> = f.iter().map(|(p, _)| p.components().count()).collect();
        assert!(depth.windows(2).all(|w| w[0] <= w[1]), "wider folders first: {f:?}");
    }

    #[test]
    fn a_short_name_in_an_error_is_the_file_on_this_computer() {
        let project = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let libs = crate::web::phai_web_path();
        let f = unhide(Path::new(r"phai\phai-web\Cargo.toml"), &project).expect("found");
        assert!(same_file(&f, &libs.join("Cargo.toml")), "{f:?}");
        assert_eq!(unhide(Path::new(r"app\src\main.rs"), &project).as_deref(), Some(project.join("src").join("main.rs").as_path()));
        assert_eq!(unhide(Path::new(r"nowhere\x.rs"), &project), None);
    }

    #[test]
    fn folders_left_in_a_program_found_as_bytes_and_utf16() {
        let project = PathBuf::from(r"D:\Somewhere\shop");
        assert!(folders_left_in(br"..d:\somewhere\SHOP\src\main.rs..", &project).contains(&project));
        let wide: Vec<u8> = r"D:\Somewhere\shop\a.pdb".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert!(folders_left_in(&wide, &project).contains(&project));
        assert!(!folders_left_in(br"app\src\main.rs", &project).contains(&project));
    }

    /// A Release build of a program with a library beside it: none of this computer's folders in
    /// the exe - and without the flags they are (so the test can see one).
    #[test]
    fn a_release_build_keeps_this_computer_s_folders_out() {
        let Some(cargo) = find_cargo() else { return };
        let root = std::env::temp_dir().join(format!("phai-hide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (app, lib) = (root.join("shop"), root.join("helper"));
        std::fs::create_dir_all(app.join("src")).unwrap();
        std::fs::create_dir_all(lib.join("src")).unwrap();
        std::fs::write(lib.join("Cargo.toml"), "[package]\nname = \"helper\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").unwrap();
        std::fs::write(lib.join("src").join("lib.rs"), "pub fn third(v: &[u8]) -> u8 { *v.get(2).expect(\"three\") }\n").unwrap();
        std::fs::write(app.join("Cargo.toml"), format!("[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nhelper = {{ path = {:?} }}\n\n[profile.release]\nstrip = true\n", lib.to_string_lossy().replace('\\', "/"))).unwrap();
        std::fs::write(app.join("src").join("main.rs"), "fn main() { let v: Vec<u8> = std::env::args().map(|a| a.len() as u8).collect(); println!(\"{}\", helper::third(&v)); }\n").unwrap();
        let build = |hide: bool, dir: &str| {
            let target = root.join(dir);
            let mut cmd = Command::new(&cargo);
            cmd.args(["build", "--release", "--quiet"]).current_dir(&app).env("CARGO_TARGET_DIR", &target).env_remove("RUSTFLAGS").env_remove("CARGO_ENCODED_RUSTFLAGS");
            if hide {
                hide_folders(&mut cmd, &app);
            }
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            std::fs::read(target.join("release").join("shop.exe")).unwrap()
        };
        let lib_text = lib.to_string_lossy().to_string();
        let plain = build(false, "plain");
        assert!(plain.windows(lib_text.len()).any(|w| w == lib_text.as_bytes()), "without the flags the library's folder is there");
        let hidden = build(true, "hidden");
        assert!(!hidden.windows(lib_text.len()).any(|w| w == lib_text.as_bytes()), "the library's folder is gone");
        assert_eq!(folders_left_in(&hidden, &app), Vec::<PathBuf>::new());
        for (from, _) in hidden_folders(&app) {
            let s = from.to_string_lossy().to_string();
            assert!(!hidden.windows(s.len()).any(|w| w.eq_ignore_ascii_case(s.as_bytes())), "{s} left in");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
