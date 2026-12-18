//! Nothing slips past Phai Studio (the owner, 2026-12-06: "ฉันให้ phai studio เป็นพี่ใหญ่สุดเลยใน
//! project ของฉันทั้งหมด ทุกอย่างต้องมาผ่าน phai studio", "ใหญ่สุดแล้ว จะต้องรอดสายตาเราไม่ได้").
//! For a workspace (`Phai.phw`) Studio looks over every project and says:
//! - a project beside the workspace that is not in it (a folder with a Cargo.toml or a `.phj`),
//!   and one that looks like a copy of a project in it (its `.phj` names the same project);
//! - a project of the workspace that is not there, or has no `.phj`;
//! - a form whose `_ui.rs` is not what Studio writes (code edited by hand, or a form changed
//!   without Studio), or a form Studio cannot read;
//! - a form for Phai OS's string tables (`topbar.en.phs`): words not translated yet, keys the form
//!   has no more, lines that do not read, and a language its project's other forms have and it lacks;
//! - the requests other projects wrote to Studio (docs/requests.md, "รอทำ") still waiting;
//! - a project of the Phai family, a repository of its own, whose `LICENSE` is not the one Phai License
//!   (the owner, 2026-12-17: "เราจะต้องมี phai license ตัวเดียว ทุก project"): it must be a copy of Studio's
//!   `LICENSES/Phai-License-1.1.md`, CRLF and LF counted the same (a checkout may turn one into the other).
//!   A folder inside another repository (no `.git` of its own) is that repository's, and a project whose
//!   `.phj` says `family = "false"` (a client's job, as HELIX) is not the family's: neither is looked at.
//! - a Rust project whose workspace's Cargo.toml does not say how much a debug build keeps
//!   (`[profile.dev] debug`): Studio's projects keep `"line-tables-only"`, line numbers and not every
//!   variable, the target folder about half the size (the owner, 2026-12-18); another value written
//!   there is the project's choice, and is not said.
//!
//! After looking, `phai-studio check` takes away the older builds Cargo left in each project's target
//! folder (sweep.rs: one build of each part, a new build takes the old one's place; the owner,
//! 2026-12-18), so a project built by `cargo` alone is kept as Studio's own builds are. What it freed
//! is said; it is no thing seen (the exit code does not count it).
//!
//! Folders the owner keeps out (`outside = "phai-sql-fast, ..."` in the `.phw`) are not said.
//!
//! `phai-studio check [WORKSPACE.phw]` prints them and ends with 1 when there is one; opening a
//! workspace in Studio writes them in Output. A folder with neither a Cargo.toml nor a `.phj` is
//! no project yet (phai-suite, the owner: "ยังก่อน มันเป็น project เริ่มแรก"), nor are hidden
//! folders and `target`.

use std::path::{Path, PathBuf};

use crate::projfile::{self, Workspace};

/// One thing Studio saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The project it is in (its folder's name).
    pub project: String,
    /// What it is, in Thai.
    pub what: String,
    pub path: PathBuf,
}

fn name_of(dir: &Path) -> String {
    dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// The project name a folder's `.phj` gives, if it has one.
fn phj_name(dir: &Path) -> Option<String> {
    let file = projfile::project_file_in(dir)?;
    let p = projfile::Project::read(&file).ok()?;
    Some(if p.name.trim().is_empty() { name_of(dir) } else { p.name })
}

/// Same folder, however it is written (`a/../b`, slashes, case on Windows; on Linux `App` and `app` are two).
fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    norm(a) == norm(b)
}

/// The folder workspace `file` is in: `.` for a bare `Phai.phw` (its parent is empty, which no folder is
/// read as: `check Phai.phw` run beside it once saw no project beside the workspace).
fn folder_of(file: &Path) -> PathBuf {
    file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf()
}

/// The one licence's file in Phai Studio's repository.
pub const LICENSE_FILE: &str = "LICENSES/Phai-License-1.1.md";

/// The same text, whatever its line ends: CRLF and LF are one (a checkout with core.autocrlf turns one
/// into the other), nothing else is.
pub fn same_text(a: &[u8], b: &[u8]) -> bool {
    let no_cr = |t: &[u8]| t.iter().copied().filter(|&c| c != b'\r').collect::<Vec<u8>>();
    no_cr(a) == no_cr(b)
}

/// What is wrong with the licence of the project in `dir`, if it is a repository of the Phai family:
/// its `LICENSE` missing or not `one`. Nothing for a folder that is no repository of its own, or a
/// project whose `.phj` says it is not of the family.
pub fn license_problem(dir: &Path, one: &[u8]) -> Option<String> {
    if !dir.join(".git").exists() {
        return None;
    }
    let family = projfile::project_file_in(dir).and_then(|f| projfile::Project::read(&f).ok()).map_or(true, |p| p.is_family());
    if !family {
        return None;
    }
    match std::fs::read(dir.join("LICENSE")) {
        Err(_) => Some(format!("ไม่มี LICENSE: ทุกโปรเจกต์ของไผ่ใช้ใบอนุญาตไผ่ 1.1 ฉบับเดียว - คัดลอก {LICENSE_FILE} ของ phai-studio มาเป็น LICENSE (no LICENSE: every Phai project carries the one Phai License 1.1)")),
        Ok(have) if !same_text(&have, one) => Some(format!("LICENSE ไม่ใช่ใบอนุญาตไผ่ 1.1 ฉบับเดียว - คัดลอก {LICENSE_FILE} ของ phai-studio มาทับ ใบอนุญาตเดิมของรุ่นที่ออกไปแล้วเก็บใน LICENSES/ และบอกใน NOTICE (LICENSE is not the one Phai License 1.1)")),
        Ok(_) => None,
    }
}

/// What a debug build keeps, as Studio's projects have it (sweep.rs, project.rs's new Cargo.toml).
pub const DEBUG_KEPT: &str = "line-tables-only";

/// What is wrong with the debug builds of the Rust project in `dir`: its Cargo workspace's Cargo.toml
/// (where Cargo reads profiles; a member's own are not read) says nothing of `[profile.dev] debug`.
/// `done`: the workspaces said of already (each once).
pub fn debug_unsaid(dir: &Path, done: &mut Vec<PathBuf>) -> Option<String> {
    let root = crate::cargo::workspace_of(&dir.join("Cargo.toml"))?;
    let toml = root.join("Cargo.toml");
    let text = std::fs::read_to_string(&toml).ok()?;
    if done.iter().any(|d| same_dir(d, &root)) {
        return None;
    }
    done.push(root);
    if crate::cargo::table_field(&text, "[profile.dev]", "debug").is_some() {
        return None;
    }
    Some(format!("Cargo.toml ยังไม่บอกว่า build แบบ debug เก็บอะไร: ใส่ [profile.dev] debug = \"{DEBUG_KEPT}\" (เก็บเลขบรรทัดไว้บอกที่ผิด ไม่เก็บตัวแปรทุกตัว target เล็กลงราวครึ่ง; F5 ใน Studio ยังเห็นตัวแปรของโปรแกรม) ({} says nothing of [profile.dev] debug)", toml.display()))
}

/// Everything Studio sees in workspace `file`.
pub fn check(file: &Path) -> Result<Vec<Seen>, String> {
    let ws = Workspace::read(file)?;
    let base = folder_of(file);
    let dirs = ws.project_dirs(file);
    let mut seen = Vec::new();
    // the one licence: Studio's own file in this workspace, else the one this Studio was built with
    let one = dirs.iter().find(|d| d.join("apps").join("studio").is_dir()).and_then(|d| std::fs::read(d.join(LICENSE_FILE)).ok()).unwrap_or_else(|| phai_ui::license::TEXT.as_bytes().to_vec());
    // the workspace's own projects: there, with a .phj, their forms as Studio writes them
    let mut names: Vec<(String, PathBuf)> = Vec::new();
    // a `.phj` the workspace names that is not there while its folder is: the project file was
    // renamed (yadana-ems.phj became helix.phj, 2026-12-07) and Phai.phw still names the old one
    for p in &ws.projects {
        let full = base.join(p.replace('\\', "/"));
        let Some(dir) = full.parent() else { continue };
        if projfile::is_project_file(&full) && !full.is_file() && dir.is_dir() {
            let now = projfile::project_file_in(dir).map(|f| format!(" (ในโฟลเดอร์มี {})", name_of(&f))).unwrap_or_default();
            seen.push(Seen { project: name_of(dir), what: format!("Phai.phw ชี้ไปที่ {} ซึ่งไม่มีแล้ว{now} - แก้ path ใน Phai.phw", p), path: full.clone() });
        }
    }
    let mut profiled: Vec<PathBuf> = Vec::new();
    for d in &dirs {
        if let Some(what) = debug_unsaid(d, &mut profiled) {
            seen.push(Seen { project: name_of(d), what, path: d.join("Cargo.toml") });
        }
        if !d.is_dir() {
            seen.push(Seen { project: name_of(d), what: "ไม่พบโฟลเดอร์ของโปรเจกต์นี้ (Phai.phw ชี้ไว้)".into(), path: d.clone() });
            continue;
        }
        if let Some(what) = license_problem(d, &one) {
            seen.push(Seen { project: name_of(d), what, path: d.join("LICENSE") });
        }
        match phj_name(d) {
            Some(n) => names.push((n, d.clone())),
            None => seen.push(Seen { project: name_of(d), what: "ไม่มีไฟล์โปรเจกต์ .phj (Studio สร้างให้ได้: File > Open แล้วเลือกโฟลเดอร์)".into(), path: d.clone() }),
        }
        // a `templates` folder's forms are Studio's raw material for new projects: not counted
        let forms: Vec<PathBuf> = crate::gen::project_forms(d);
        let out = crate::gen::run(&forms, true);
        for ui in out.stale {
            seen.push(Seen { project: name_of(d), what: "โค้ดของฟอร์มไม่ตรงกับที่ Studio รุ่นนี้เขียน (แก้ _ui.rs ด้วยมือ แก้ฟอร์มนอก Studio หรือเขียนโดย Studio รุ่นเก่า) - เปิดฟอร์มใน Studio แล้วบันทึก หรือ phai-studio --gen".into(), path: ui });
        }
        for (form, why) in out.failed {
            seen.push(Seen { project: name_of(d), what: format!("ฟอร์มที่ Studio อ่านไม่ได้: {why}"), path: form });
        }
        // a form's words in other languages (its `.phs` tables): what is not translated yet, keys
        // the form has no more, lines that do not read; a language its other forms have and it has not
        for (table, r) in out.words {
            let some = |keys: &[String]| {
                let mut s = keys.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
                if keys.len() > 5 {
                    s += &format!(" และอีก {}", keys.len() - 5);
                }
                s
            };
            let mut parts = Vec::new();
            if !r.missing.is_empty() {
                parts.push(format!("ยังไม่แปล {} คำ ({})", r.missing.len(), some(&r.missing)));
            }
            if !r.stale.is_empty() {
                parts.push(format!("มีกุญแจที่ฟอร์มไม่มีแล้ว {} ตัว ({})", r.stale.len(), some(&r.stale)));
            }
            for p in r.problems.iter().take(3) {
                parts.push(format!("บรรทัด {}: {}", p.line, p.what));
            }
            seen.push(Seen { project: name_of(d), what: format!("ตารางคำภาษา {}: {}", r.lang, parts.join("; ")), path: table });
        }
        for (form, lang) in out.untranslated {
            seen.push(Seen { project: name_of(d), what: format!("ฟอร์มนี้ยังไม่มีตารางคำภาษา {lang} (ฟอร์มอื่นของโปรเจกต์มีแล้ว): Studio เขียนให้ได้ - phai-studio --words {lang} <ฟอร์ม>"), path: form });
        }
        // one line a project: its forms are built on a phai-ui this Studio did not write
        if let Some((_, pin)) = out.pinned.first() {
            let toml = d.join("Cargo.toml");
            seen.push(Seen { project: name_of(d), what: format!("ใช้ phai-ui ที่ปักรุ่นไว้ ({pin}) ไม่ใช่ของ Studio รุ่นนี้: ฟอร์ม {} ตัวเป็นโค้ดของ Studio รุ่นนั้น Studio จึงไม่เขียนทับ (เขียนทับแล้ว build ไม่ผ่าน) จะให้เป็นรุ่นนี้ ให้ย้าย phai-ui ใน Cargo.toml มาที่ Studio รุ่นนี้ก่อน (ดาวน์โหลดรุ่นใหม่ หรือชี้ path) แล้วเปิดโปรเจกต์ใน Studio", out.pinned.len()), path: toml });
        }
        for (form, want) in out.misnamed {
            seen.push(Seen { project: name_of(d), what: format!("ชื่อไฟล์ของฟอร์มไม่ตรงกับชื่อฟอร์ม: Studio ตั้งชื่อโค้ดของฟอร์มตามชื่อฟอร์ม ไฟล์จึงต้องเป็น {want} (เปลี่ยนชื่อ .rs, _ui.rs และบรรทัด mod ให้ตรงด้วย) Studio จึงไม่เขียนโค้ดให้ฟอร์มนี้"), path: form });
        }
        // its theme and the theme packs it carries (docs/theme-plan.md 6): each must read
        let sheet = d.join("theme.css");
        if sheet.is_file() {
            if let Err(e) = phai_ui::theme::load(&sheet) {
                seen.push(Seen { project: name_of(d), what: format!("ธีมของโปรเจกต์อ่านไม่ได้: {}", e.message), path: sheet });
            }
        }
        for why in phai_ui::theme::pack::packs_in(&d.join("themes")).into_iter().filter_map(Result::err) {
            seen.push(Seen { project: name_of(d), what: format!("ชุดธีมที่อ่านไม่ได้: {why}"), path: d.join("themes") });
        }
    }
    // the folders beside the workspace that are projects but not in it
    let mut beside: Vec<PathBuf> = std::fs::read_dir(&base).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    beside.sort();
    for d in beside {
        let n = name_of(&d);
        // kept out by the owner (the .phw's `outside`): said nothing of
        if n.starts_with('.') || n == "target" || dirs.iter().any(|w| same_dir(w, &d)) || ws.outside.iter().any(|o| o.eq_ignore_ascii_case(&n)) {
            continue;
        }
        let has_phj = projfile::project_file_in(&d).is_some();
        if !has_phj && !d.join("Cargo.toml").is_file() {
            continue;
        }
        let copy = phj_name(&d).and_then(|pn| names.iter().find(|(wn, _)| *wn == pn).map(|(_, wd)| name_of(wd)));
        let what = match copy {
            Some(of) => format!("ไม่อยู่ใน workspace และดูเป็นสำเนาของ {of} (.phj ชื่อเดียวกัน)"),
            None => "เป็นโปรเจกต์ (มี Cargo.toml หรือ .phj) แต่ไม่อยู่ใน workspace".into(),
        };
        seen.push(Seen { project: n, what, path: d });
    }
    // the requests to Studio still waiting
    if let Some((_, studio)) = names.iter().find(|(_, d)| d.join("docs").join("requests.md").is_file() && d.join("apps").join("studio").is_dir()) {
        let path = studio.join("docs").join("requests.md");
        let waiting = waiting_requests(&std::fs::read_to_string(&path).unwrap_or_default());
        for r in waiting {
            seen.push(Seen { project: name_of(studio), what: format!("คำขอที่ยังรอ: {r}"), path: path.clone() });
        }
    }
    Ok(seen)
}

/// The requests under "## รอทำ" (each `### ` heading) until the next `## `.
pub fn waiting_requests(text: &str) -> Vec<String> {
    let mut on = false;
    let mut out = Vec::new();
    for l in text.lines() {
        if let Some(h) = l.strip_prefix("## ") {
            on = h.trim_start().starts_with("รอทำ");
            continue;
        }
        if on {
            if let Some(h) = l.strip_prefix("### ") {
                out.push(h.trim().to_string());
            }
        }
    }
    out
}

/// The lines Output shows, one a thing seen; the first says how many.
pub fn lines(file: &Path, seen: &[Seen]) -> Vec<String> {
    let mut v = vec![format!("Phai Studio ตรวจ {}: {}", file.display(), if seen.is_empty() { "ทุกโปรเจกต์ผ่าน Studio ครบ".to_string() } else { format!("พบ {} เรื่อง", seen.len()) })];
    v.extend(seen.iter().map(|s| format!("  [{}] {} - {}", s.project, s.what, s.path.display())));
    v
}

/// Each target folder of workspace `file`'s projects swept once (sweep.rs); a line for each that freed
/// something or was left because Cargo was building there.
pub fn sweep_workspace(file: &Path) -> Vec<String> {
    let Ok(ws) = Workspace::read(file) else { return Vec::new() };
    let mut done: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for d in ws.project_dirs(file) {
        let Some(t) = crate::sweep::target_of(&d) else { continue };
        // the same folder named two ways (a workspace's projects share one target): swept once
        let same = std::fs::canonicalize(&t).unwrap_or_else(|_| t.clone());
        if done.contains(&same) {
            continue;
        }
        let s = crate::sweep::sweep(&t, std::time::SystemTime::now());
        out.extend(s.line(&t).map(|l| format!("  [{}] {l}", name_of(&d))));
        for b in &s.busy {
            out.push(format!("  [{}] {} กำลัง build อยู่ ยังไม่กวาดงาน build เก่า (Cargo is building there: left for next time)", name_of(&d), b.display()));
        }
        done.push(same);
    }
    out
}

/// `phai-studio check [WORKSPACE.phw]`: no path, the `.phw` in this folder or the one above it.
pub fn main(args: &[String]) -> ! {
    crate::gen::attach_console_pub();
    let file = args.first().map(PathBuf::from).or_else(|| {
        let here = std::env::current_dir().ok()?;
        [here.clone(), here.parent()?.to_path_buf()].into_iter().find_map(|d| std::fs::read_dir(&d).ok()?.flatten().map(|e| e.path()).find(|p| projfile::is_workspace_file(p)))
    });
    let Some(file) = file else {
        eprintln!("phai-studio check WORKSPACE.phw");
        std::process::exit(2);
    };
    match check(&file) {
        Ok(seen) => {
            for l in lines(&file, &seen) {
                println!("{l}");
            }
            for l in sweep_workspace(&file) {
                println!("{l}");
            }
            std::process::exit(if seen.is_empty() { 0 } else { 1 });
        }
        Err(e) => {
            eprintln!("{}: {e}", file.display());
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_workspace_name_is_in_this_folder() {
        assert_eq!(folder_of(Path::new("Phai.phw")), PathBuf::from("."));
        assert_eq!(folder_of(Path::new("a/Phai.phw")), PathBuf::from("a"));
        assert_eq!(folder_of(Path::new("/w/Phai.phw")), PathBuf::from("/w"));
    }

    /// A workspace that does not say what a debug build keeps: said once, of its Cargo.toml (where Cargo
    /// reads profiles), for each of its projects together; said with any value: nothing.
    #[test]
    fn a_workspace_says_what_a_debug_build_keeps() {
        let root = std::env::temp_dir().join(format!("phai-watch-debug-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("ws/apps/a")).unwrap();
        std::fs::create_dir_all(root.join("ws/apps/b")).unwrap();
        std::fs::write(root.join("ws/Cargo.toml"), "[workspace]\nmembers = [\"apps/*\"]\n\n[profile.release]\nlto = true\n").unwrap();
        for m in ["a", "b"] {
            std::fs::write(root.join(format!("ws/apps/{m}/Cargo.toml")), format!("[package]\nname = \"{m}\"\n\n[profile.dev]\ndebug = \"full\"\n")).unwrap();
        }
        let mut done = Vec::new();
        let a = debug_unsaid(&root.join("ws/apps/a"), &mut done);
        assert!(a.as_deref().is_some_and(|w| w.contains("line-tables-only") && w.contains("ws")), "{a:?}");
        assert_eq!(debug_unsaid(&root.join("ws/apps/b"), &mut done), None, "the same workspace: said once");
        std::fs::write(root.join("ws/Cargo.toml"), "[workspace]\nmembers = [\"apps/*\"]\n\n[profile.dev]\ndebug = \"line-tables-only\"\n").unwrap();
        assert_eq!(debug_unsaid(&root.join("ws/apps/a"), &mut Vec::new()), None);
        // a project of its own, with another value: its choice
        std::fs::create_dir_all(root.join("one")).unwrap();
        std::fs::write(root.join("one/Cargo.toml"), "[package]\nname = \"one\"\n\n[profile.dev]\ndebug = 1\n").unwrap();
        assert_eq!(debug_unsaid(&root.join("one"), &mut Vec::new()), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A project whose `.phj` was renamed while the workspace still names the old one: said, with
    /// the name the folder has now; named right, nothing said.
    #[test]
    fn a_renamed_project_file_is_seen() {
        let root = std::env::temp_dir().join(format!("phai-watch-renamed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("app")).unwrap();
        std::fs::write(root.join("Phai.phw"), "name = \"T\"\n\n[[project]]\npath = \"app/old.phj\"\n").unwrap();
        std::fs::write(root.join("app/new.phj"), "name = \"New\"\n").unwrap();
        let seen = check(&root.join("Phai.phw")).unwrap();
        assert!(seen.iter().any(|s| s.project == "app" && s.what.contains("app/old.phj") && s.what.contains("new.phj")), "{seen:#?}");
        // written with a backslash, as Windows people do: the same file
        std::fs::write(root.join("Phai.phw"), "name = \"T\"\n\n[[project]]\npath = \"app\\\\new.phj\"\n").unwrap();
        let seen = check(&root.join("Phai.phw")).unwrap();
        assert!(!seen.iter().any(|s| s.what.contains("ไม่มีแล้ว")), "{seen:#?}");
        // named right: nothing said
        std::fs::write(root.join("Phai.phw"), "name = \"T\"\n\n[[project]]\npath = \"app/new.phj\"\n").unwrap();
        let seen = check(&root.join("Phai.phw")).unwrap();
        assert!(!seen.iter().any(|s| s.what.contains("ไม่มีแล้ว")), "{seen:#?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The one licence: a family repository whose LICENSE is the one text (with CRLF too) passes; one with
    /// none, or another licence, is said; a folder with no `.git` of its own and a project not of the
    /// family (`family = "false"`) are not looked at.
    #[test]
    fn every_family_repository_carries_the_one_licence() {
        let root = std::env::temp_dir().join(format!("phai-watch-licence-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mk = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let one = "ใบอนุญาตไผ่ 1.1 · Phai License 1.1\n\nline two\n";
        mk("Phai.phw", "name = \"T\"\n\n[[project]]\npath = \"studio/studio.phj\"\n\n[[project]]\npath = \"crlf/crlf.phj\"\n\n[[project]]\npath = \"none/none.phj\"\n\n[[project]]\npath = \"mit/mit.phj\"\n\n[[project]]\npath = \"client/client.phj\"\n\n[[project]]\npath = \"inner/inner.phj\"\n");
        for (p, family) in [("studio", ""), ("crlf", ""), ("none", ""), ("mit", ""), ("client", "family = \"false\"\n"), ("inner", "")] {
            mk(&format!("{p}/{p}.phj"), &format!("name = \"{p}\"\n{family}"));
            if p != "inner" {
                std::fs::create_dir_all(root.join(p).join(".git")).unwrap();
            }
        }
        std::fs::create_dir_all(root.join("studio/apps/studio")).unwrap();
        mk("studio/LICENSES/Phai-License-1.1.md", one);
        mk("studio/LICENSE", one);
        mk("crlf/LICENSE", &one.replace('\n', "\r\n"));
        mk("mit/LICENSE", "MIT License\n");
        let seen = check(&root.join("Phai.phw")).unwrap();
        let said = |p: &str| seen.iter().filter(|s| s.project == p && s.what.contains("LICENSE")).count();
        assert_eq!((said("studio"), said("crlf"), said("client"), said("inner")), (0, 0, 0, 0), "{seen:#?}");
        assert!(seen.iter().any(|s| s.project == "none" && s.what.starts_with("ไม่มี LICENSE")), "{seen:#?}");
        assert!(seen.iter().any(|s| s.project == "mit" && s.what.starts_with("LICENSE ไม่ใช่ใบอนุญาตไผ่")), "{seen:#?}");
        assert_eq!(seen.len(), 2, "{seen:#?}");
        assert!(same_text(b"a\r\nb\r\n", b"a\nb\n") && !same_text(b"a\nb\n", b"a\nc\n"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A workspace with one project, a copy of it beside, a project not in it, a folder that is no
    /// project yet, and a form whose code was edited by hand: each said, nothing else.
    #[test]
    fn nothing_slips_past() {
        let root = std::env::temp_dir().join(format!("phai-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mk = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        mk("Phai.phw", "name = \"T\"\n\n[[project]]\npath = \"app/app.phj\"\n\n[[project]]\npath = \"gone/gone.phj\"\n");
        mk("app/app.phj", "name = \"App\"\n");
        mk("app/Cargo.toml", "[package]\nname = \"app\"\n\n[profile.dev]\ndebug = \"line-tables-only\"\n");
        mk("app/src/main_window.phf", "format = 1\n[form]\nname = \"MainWindow\"\ntitle = \"Main\"\nsize = [300, 200]\n");
        mk("app/src/main_window_ui.rs", "// edited by hand\n");
        mk("app-copy/app.phj", "name = \"App\"\n");
        mk("other/Cargo.toml", "[package]\nname = \"other\"\n");
        mk("early/index.php", "<?php\n");
        mk("app/docs/requests.md", "## รอทำ\n\n### จาก a: one\n\n## ทำแล้ว\n\n### old\n");
        // a theme pack it carries that does not read; a theme that imports a pack that does
        mk("app/themes/broken/theme.css", "button { bogus: 1; }");
        mk("app/themes/harbour/theme.css", "@import \"phai:ocean\";");
        mk("app/theme.css", "@import \"themes/harbour/theme.css\";");
        let seen = check(&root.join("Phai.phw")).unwrap();
        let has = |p: &str, w: &str| seen.iter().any(|s| s.project == p && s.what.contains(w));
        assert!(has("gone", "ไม่พบโฟลเดอร์"), "{seen:#?}");
        assert!(has("app", "ไม่ตรงกับที่ Studio รุ่นนี้เขียน"), "{seen:#?}");
        assert!(has("app-copy", "สำเนาของ app"), "{seen:#?}");
        assert!(has("other", "ไม่อยู่ใน workspace"), "{seen:#?}");
        assert!(!seen.iter().any(|s| s.project == "early"), "no Cargo.toml, no .phj: no project yet");
        assert!(has("app", "ชุดธีมที่อ่านไม่ได้") && seen.iter().any(|s| s.what.contains("bogus")), "{seen:#?}");
        assert!(!has("app", "ธีมของโปรเจกต์อ่านไม่ได้"), "{seen:#?}");
        assert_eq!(seen.len(), 5, "{seen:#?}");
        // the owner keeps the copy and the other out: no more said of them
        mk("Phai.phw", "name = \"T\"\noutside = \"app-copy, Other\"\n\n[[project]]\npath = \"app/app.phj\"\n\n[[project]]\npath = \"gone/gone.phj\"\n");
        let kept = check(&root.join("Phai.phw")).unwrap();
        assert!(!kept.iter().any(|s| s.project == "app-copy" || s.project == "other"), "{kept:#?}");
        assert_eq!(kept.len(), 3);
        let ws = Workspace::read(&root.join("Phai.phw")).unwrap();
        assert_eq!(ws.outside, ["app-copy", "Other"]);
        assert_eq!(Workspace::parse(&ws.write()).unwrap(), ws, "written as read");
        assert_eq!(waiting_requests("## รอทำ\n### a\n### b\n## ทำแล้ว\n### c"), ["a", "b"]);
        // the form's code as Studio writes it: no more said about it
        crate::gen::run(&[root.join("app/src/main_window.phf")], false);
        assert!(!check(&root.join("Phai.phw")).unwrap().iter().any(|s| s.what.contains("ไม่ตรง")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
