//! The libraries a project made with Phai Studio builds with (phai-ui, phai-data, phai-web and the
//! rest), packed by Studio's downloads beside Studio, side by side (`phai-ui/`, `phai-image/`,
//! `phai-display/`...): every crate they take by path, wherever it lives (Studio's crates, phai-os's,
//! phai-sql), followed through `[dependencies]`, `[build-dependencies]` and every target's - optional
//! ones too, as Cargo resolves those whether a feature asks for them or not - each Cargo.toml made to
//! stand alone: its workspace's values filled in, its paths `../<folder>`, its examples, tests and
//! benches (and their folders) left out, as a dependency's are never built.
//!
//! Before 2026-12-17 the setup packed seven folders by name: phai-ui's own path crates since the
//! phai-ui merge (phai-gzip, phai-image, phai-surface, phai-os's phai-display...) were missing, so a
//! project made by the installed Studio did not build.

use std::path::{Path, PathBuf};

/// The Rust the setups install first when a computer has none: the version of the compiler this is
/// built with (`rustc 1.100.0 (...)`: `1.100.0`), so the one Studio is built and tested with.
pub fn rust_version() -> String {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let said = std::process::Command::new(rustc).arg("-V").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let v = said.split_whitespace().nth(1).unwrap_or("").to_string();
    assert!(!v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.'), "rustc -V said {said:?}: not a released version");
    v
}

/// The libraries projects name directly.
pub const ROOTS: [&str; 7] = ["phai-ui", "phai-data", "phai-web", "phai-chart", "phai-counter", "phai-webview", "phai-theme"];

/// Folders of a crate never packed: Cargo's output, what only the crate's own work uses.
const LEFT_OUT: [&str; 10] = ["target", "tests", "benches", "examples", "fuzz", "docs", "dist", "site", "packaging", "node_modules"];

/// A crate packed: its folder on this computer and the folder name it gets.
pub struct Lib {
    pub dir: PathBuf,
    pub name: String,
}

/// `[section]` headers that hold dependencies a build of the crate as a dependency resolves.
fn dependency_table(header: &str) -> bool {
    let h = header.trim_matches(|c| c == '[' || c == ']').replace(' ', "");
    !h.contains("dev-dependencies") && (h == "dependencies" || h == "build-dependencies" || (h.starts_with("target.") && (h.ends_with(".dependencies") || h.ends_with(".build-dependencies"))) || h == "workspace.dependencies")
}

/// The `path = "..."` in a line, when it names a folder (not `path = "src/lib.rs"`).
fn path_in(line: &str) -> Option<&str> {
    let at = line.find("path")?;
    let rest = line[at + 4..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
    let p = &rest[..rest.find('"')?];
    (!p.ends_with(".rs")).then_some(p)
}

fn folder_name(dir: &Path) -> String {
    dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

fn norm(p: &Path) -> PathBuf {
    p.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or_else(|_| p.to_path_buf())
}

/// Every crate the roots (in `crates`) take by path, roots first. Two different crates of one folder
/// name stop it: side by side they would be one.
pub fn closure(crates: &Path) -> Vec<Lib> {
    let mut out: Vec<Lib> = Vec::new();
    let mut todo: Vec<PathBuf> = ROOTS.iter().map(|r| norm(&crates.join(r))).collect();
    todo.reverse();
    while let Some(d) = todo.pop() {
        if out.iter().any(|l| l.dir == d) {
            continue;
        }
        let name = folder_name(&d);
        if let Some(other) = out.iter().find(|l| l.name == name) {
            panic!("two crates named {name}: {} and {}", other.dir.display(), d.display());
        }
        let text = std::fs::read_to_string(d.join("Cargo.toml")).unwrap_or_else(|e| panic!("{}: {e}", d.join("Cargo.toml").display()));
        let mut deps = false;
        for l in text.lines() {
            let t = l.trim();
            if t.starts_with('[') {
                deps = dependency_table(t);
                continue;
            }
            if deps {
                if let Some(p) = path_in(t) {
                    let q = norm(&d.join(p));
                    if q.join("Cargo.toml").is_file() {
                        todo.push(q);
                    }
                }
            }
        }
        out.push(Lib { dir: d, name });
    }
    out
}

/// The workspace a crate is in: the nearest Cargo.toml with `[workspace]`, its own or above it.
fn workspace_of(dir: &Path) -> Option<(PathBuf, String)> {
    let mut d = Some(dir);
    while let Some(x) = d {
        if let Ok(t) = std::fs::read_to_string(x.join("Cargo.toml")) {
            if t.lines().any(|l| l.trim() == "[workspace]") {
                return Some((x.to_path_buf(), t));
            }
        }
        d = x.parent();
    }
    None
}

/// The value of `key` in `[table]` of a Cargo.toml, as written (one line).
fn value_in(text: &str, table: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            inside = t == format!("[{table}]");
            continue;
        }
        if inside {
            if let Some(v) = t.strip_prefix(key).map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// The quoted words after `key =` in an inline table: `1.0` of `{ version = "1.0", features = [..] }`.
fn quoted_after(text: &str, key: &str) -> Option<String> {
    let at = text.find(key)?;
    let rest = text[at + key.len()..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

/// A crate's Cargo.toml standing alone among the packed ones (see the module's words).
pub fn standalone(dir: &Path, libs: &[Lib]) -> String {
    let text = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default();
    let ws = workspace_of(dir);
    let ws_text = ws.as_ref().map(|w| w.1.as_str()).unwrap_or("");
    let mut out = Vec::new();
    let mut skipping = false;
    let mut deps = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            // examples, tests and benches are never built for a dependency; their files are not packed
            skipping = matches!(t, "[[example]]" | "[[test]]" | "[[bench]]") || t.contains("dev-dependencies");
            deps = dependency_table(t);
            if skipping {
                continue;
            }
            out.push(l.to_string());
            if t == "[package]" {
                out.push("autoexamples = false\nautotests = false\nautobenches = false".to_string());
            }
            continue;
        }
        if skipping {
            continue;
        }
        if matches!(t.split(['=', ' ']).next(), Some("autoexamples" | "autotests" | "autobenches")) {
            continue;
        }
        // `version.workspace = true` and its kind: the workspace's value
        if let Some(key) = t.strip_suffix(".workspace = true") {
            let v = value_in(ws_text, "workspace.package", key).unwrap_or_else(|| panic!("{}: {key} not in its workspace", dir.display()));
            out.push(format!("{key} = {v}"));
            continue;
        }
        let mut line = l.to_string();
        // `name = { workspace = true, ...`: the workspace's version (or path) in its place
        if deps {
            if let Some(at) = line.find("{ workspace = true") {
                let name = line[..at].trim().trim_end_matches('=').trim().to_string();
                let w = value_in(ws_text, "workspace.dependencies", &name).unwrap_or_else(|| panic!("{}: {name} not in its workspace", dir.display()));
                let inner = if w.starts_with('"') {
                    format!("version = {w}")
                } else if let Some(p) = path_in(&w) {
                    let q = norm(&ws.as_ref().map(|x| x.0.clone()).unwrap_or_default().join(p));
                    format!("path = \"../{}\"", folder_name(&q))
                } else {
                    quoted_after(&w, "version").map(|v| format!("version = \"{v}\"")).unwrap_or_default()
                };
                line = line.replacen("{ workspace = true", &format!("{{ {inner}"), 1);
            }
            if let Some(p) = path_in(&line) {
                let q = norm(&dir.join(p));
                if let Some(lib) = libs.iter().find(|x| x.dir == q) {
                    line = line.replacen(&format!("\"{p}\""), &format!("\"../{}\"", lib.name), 1);
                }
            }
        }
        out.push(line);
    }
    out.join("\n") + "\n"
}

/// Every file of a crate to pack, by its path under the crate with `/` (Cargo.toml made to stand alone).
pub fn files_of(lib: &Lib, libs: &[Lib]) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, base: &Path, top: bool, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            let name = folder_name(&p);
            if p.is_dir() {
                if !name.starts_with('.') && !(top && LEFT_OUT.contains(&name.as_str())) && name != "target" {
                    walk(&p, base, false, out);
                }
            } else if let (Ok(data), Ok(rel)) = (std::fs::read(&p), p.strip_prefix(base)) {
                out.push((rel.to_string_lossy().replace('\\', "/"), data));
            }
        }
    }
    let mut out = Vec::new();
    walk(&lib.dir, &lib.dir, true, &mut out);
    for f in out.iter_mut().filter(|f| f.0 == "Cargo.toml") {
        f.1 = standalone(&lib.dir, libs).into_bytes();
    }
    // a lock of its own is not a dependency's
    out.retain(|f| f.0 != "Cargo.lock");
    bring_in(lib, &mut out);
    out
}

/// A path's `.` and `..` taken as written (links not followed), with `/`: `src/../../a` is `../a`.
fn tidy(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// Whether a packed file is built when the crate is a dependency: not its binaries (`src/main.rs`,
/// `src/bin/`), not a tests file (`tests.rs`, a `tests/` folder).
fn built(rel: &str) -> bool {
    rel == "build.rs" || (rel.starts_with("src/") && rel.ends_with(".rs") && rel != "src/main.rs" && !rel.starts_with("src/bin/") && !rel.ends_with("/tests.rs") && !rel.contains("/tests/"))
}

/// The paths a file of the crate reads from above the crate's folder: (the string as written, the path
/// from the crate's folder). A build.rs's `"../..."` are from the crate's folder (its working folder and
/// `CARGO_MANIFEST_DIR`); an `include_str!`/`include_bytes!`/`include!` of `"../..."` is from the file's
/// folder. A file's tests (from its first `#[cfg(test)]`) are not built for a dependency and are passed by.
fn above(rel: &str, text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    if !built(rel) {
        return found;
    }
    let file_dir = rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let mut rest = text.split("#[cfg(test)]").next().unwrap_or("");
    while let Some(at) = rest.find("\"../") {
        let lit = &rest[at + 1..];
        let end = lit.find('"').unwrap_or(lit.len());
        let written = &lit[..end];
        let include = ["include_str!(", "include_bytes!(", "include!("].iter().any(|m| rest[..at].trim_end().ends_with(m));
        let from = if rel == "build.rs" { Some("") } else if include { Some(file_dir) } else { None };
        if let Some(from) = from {
            let path = tidy(&format!("{from}/{written}"));
            if path.starts_with("../") {
                found.push((written.to_string(), path));
            }
        }
        rest = &lit[end..];
    }
    found
}

/// Folder of the files a crate reads from above itself, packed into it.
pub const BROUGHT: &str = "brought";

/// Installed alone a crate has only its own folder, so what it reads from above it (phai-wayland's
/// build.rs: phai-os's `desktop/protocol`; phai-display: phai-os's `assets/`; phai-install: `roles/`)
/// is packed into it under `brought/`, by its path below the folders it climbs (`../../assets/x.svg`:
/// `brought/assets/x.svg`), and the string that names it is written to name the copy. Only the files
/// named are packed (a folder named: its files). A file named and not there stops the packing.
fn bring_in(lib: &Lib, files: &mut Vec<(String, Vec<u8>)>) {
    let mut taken: Vec<(String, String)> = Vec::new();
    for (rel, data) in files.iter_mut() {
        let Ok(text) = std::str::from_utf8(data) else { continue };
        let found = above(rel, text);
        if found.is_empty() {
            continue;
        }
        let depth = rel.matches('/').count();
        let mut text = text.to_string();
        for (written, path) in found {
            let below = path.trim_start_matches("../");
            let dest = format!("{BROUGHT}/{below}");
            text = text.replace(&format!("\"{written}\""), &format!("\"{}{dest}\"", "../".repeat(depth)));
            taken.push((path, dest));
        }
        *data = text.into_bytes();
    }
    taken.sort();
    taken.dedup();
    for (path, dest) in taken {
        let src = lib.dir.join(&path);
        let mut add = |from: &Path, to: String| {
            if !files.iter().any(|f| f.0 == to) {
                files.push((to, std::fs::read(from).unwrap_or_else(|e| panic!("{}: {e}", from.display()))));
            }
        };
        if src.is_dir() {
            let mut inside: Vec<PathBuf> = std::fs::read_dir(&src).unwrap_or_else(|e| panic!("{}: {e}", src.display())).flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
            inside.sort();
            for f in inside {
                add(&f, format!("{dest}/{}", folder_name(&f)));
            }
        } else {
            add(&src, dest);
        }
    }
}

/// What the packed files of a crate still read from above it (`file: path`): none, or a project built
/// with the installed libraries does not build.
pub fn reaches_outside(lib: &Lib, files: &[(String, Vec<u8>)]) -> Vec<String> {
    files.iter().filter_map(|(rel, data)| Some((rel, std::str::from_utf8(data).ok()?))).flat_map(|(rel, text)| above(rel, text).into_iter().map(move |(w, _)| format!("{}/{rel}: {w}", lib.name))).collect()
}
