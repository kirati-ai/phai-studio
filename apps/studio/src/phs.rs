//! Websites of ภาษาไผ่ · PHS (phai-phs, docs/phs.md there) in Phai Studio: File > New Project's
//! "เว็บไซต์ไผ่" makes one with `phs new`, Start (F5, Ctrl+F5) runs it with `phs dev` - its lines in
//! Output, the browser opened at its address, built again by `phs` on every save. Studio speaks to
//! the `phs` program only: where the site's crate is, how a page becomes Rust, are phs's to know.
//!
//! What if: `phs` is not installed - New Project and Start say where it is looked for (the `PHS`
//! setting, PATH, beside Phai Studio) and do nothing else; the port is taken between choosing and
//! `phs dev` starting - phs says so in Output; Stop - `phs dev` and the site it started end together
//! (the whole tree), never a site left answering; the site never answers - Output has phs's lines,
//! the browser is not opened.

use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Whether the Cargo project in `dir` is a site of ภาษาไผ่ (`[package.metadata.phs]`, as `phs new`
/// writes it).
pub fn is_site(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("Cargo.toml")).is_ok_and(|t| t.lines().any(|l| l.trim() == "[package.metadata.phs]"))
}

/// The `phs` program: the `PHS` setting (a path to phs.exe), else on PATH, else beside Phai Studio.
pub fn find() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PHS").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let on_path = std::env::var_os("PATH").into_iter().flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).map(|d| d.join("phs.exe"));
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("phs.exe")));
    on_path.chain(beside).find(|p| p.is_file())
}

/// What to tell a person when `phs` is not there.
pub fn not_found() -> String {
    phai_ui::text::t("ภาษาไผ่ (phs) is not installed: put phs.exe on PATH or beside Phai Studio, or set PHS to its path (phai-phs: cargo build --release -p phs)").to_string()
}

/// A new site in `dir` (empty, or not yet there) named `name`, made by `phs new`; its first page.
pub fn new_site(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let phs = find().ok_or_else(|| std::io::Error::other(not_found()))?;
    if dir.join("Cargo.toml").exists() {
        return Err(std::io::Error::other(phai_ui::text::t("this folder already has a Cargo.toml")));
    }
    let out = Command::new(&phs).arg("new").arg(dir).arg(name).creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(std::io::Error::other(if said.is_empty() { format!("phs new: {}", out.status) } else { said }));
    }
    let first = dir.join("pages").join("index.phs");
    if !first.is_file() {
        return Err(std::io::Error::other(format!("phs new made no {}", first.display())));
    }
    Ok(first)
}

/// A new web-form site in `dir` (เว็บฟอร์มไผ่): `phs new --form` makes the site and its first form
/// `pages/index.phf`, then Studio writes the form's code and page (`index_ui.rs`, `index.phs`), as
/// it does on every save. Returns the form, to open first.
pub fn new_form_site(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let phs = find().ok_or_else(|| std::io::Error::other(not_found()))?;
    if dir.join("Cargo.toml").exists() {
        return Err(std::io::Error::other(phai_ui::text::t("this folder already has a Cargo.toml")));
    }
    let out = Command::new(&phs).arg("new").arg(dir).arg(name).arg("--form").creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(std::io::Error::other(if said.is_empty() { format!("phs new --form: {}", out.status) } else { said }));
    }
    let form = dir.join("pages").join("index.phf");
    if !form.is_file() {
        return Err(std::io::Error::other(format!("phs new --form made no {}", form.display())));
    }
    let done = crate::gen::run(std::slice::from_ref(&form), false);
    if let Some((f, e)) = done.failed.first() {
        return Err(std::io::Error::other(format!("{}: {e}", f.display())));
    }
    Ok(form)
}

/// A free place on this machine to listen at: 127.0.0.1 and a port no one has now.
pub fn free_address() -> String {
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).unwrap_or(8080);
    format!("127.0.0.1:{port}")
}

/// `phs dev` of the site in `dir` at `listen`: each line it says goes to `line`; the first time
/// it says the site is ready (`http://...`), `ready` is told the address.
pub fn dev(dir: &Path, listen: &str, line: impl Fn(String) + Send + Clone + 'static, ready: impl FnOnce(String) + Send + 'static) -> std::io::Result<Child> {
    let phs = find().ok_or_else(|| std::io::Error::other(not_found()))?;
    let mut child = Command::new(phs).arg("dev").arg(dir).arg("--listen").arg(listen).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW).spawn()?;
    let url = format!("http://{listen}/");
    if let Some(out) = child.stdout.take() {
        let line = line.clone();
        std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(&line));
    }
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || {
            let mut ready = Some(ready);
            for l in BufReader::new(err).lines().map_while(Result::ok) {
                // "phs dev: พร้อมใน ... ที่ http://127.0.0.1:PORT/ / ready in ..." (not "(not answering yet)")
                if l.contains(&url) && !l.contains("not answering") {
                    if let Some(r) = ready.take() {
                        r(url.clone());
                    }
                }
                line(l);
            }
        });
    }
    Ok(child)
}

/// What `phs dev` says about a build, read line by line into the Error List: a page's own mistakes
/// (`pages/x.phs:3:9: ไทย` then `    English`, from phs-compile) and Rust's, placed back at the `.phs`
/// line they came from (`error[E0425]: ...` then `  --> pages/x.phs:3:9   (phs: ...)`). A build
/// ends with "พร้อม" (built: the list emptied) or "แก้แล้วบันทึก" (failed: what was found).
#[derive(Debug, Default)]
pub struct Errors {
    found: Vec<crate::cargo::Diagnostic>,
    /// The `error:` or `warning:` line waiting for its `-->`.
    head: Option<(bool, String)>,
}

impl Errors {
    /// One line of phs dev's; Some when a build ended: everything it found, files under `dir`.
    pub fn take(&mut self, dir: &Path, line: &str) -> Option<Vec<crate::cargo::Diagnostic>> {
        let place = |file: &str, l: &str, c: &str| -> Option<(PathBuf, u32, u32)> { Some((dir.join(file.trim()), l.trim().parse().ok()?, c.trim().parse().ok()?)) };
        if line.starts_with("phs dev: ") && line.contains("http://") && !line.contains("not answering") || line.starts_with("phs dev: พร้อม") {
            self.head = None;
            self.found.clear();
            return Some(Vec::new());
        }
        if line.starts_with("phs dev: แก้แล้วบันทึก") {
            self.head = None;
            return Some(std::mem::take(&mut self.found));
        }
        // Rust's: its head, then where
        for (kind, error) in [("error", true), ("warning", false)] {
            if let Some(rest) = line.strip_prefix(kind) {
                let msg = rest.trim_start_matches(|c: char| c != ':').trim_start_matches(':').trim();
                let starts_right = rest.starts_with(':') || rest.starts_with('[');
                // what only counts ("could not compile", "aborting due to", "N warnings emitted") is no place
                if starts_right && !msg.is_empty() && !msg.starts_with("could not compile") && !msg.starts_with("aborting due to") && !msg.contains("warning emitted") && !msg.contains("warnings emitted") {
                    self.head = Some((error, msg.to_string()));
                } else {
                    self.head = None;
                }
                return None;
            }
        }
        if let Some(at) = line.trim_start().strip_prefix("--> ") {
            if let Some((error, msg)) = self.head.take() {
                let at = at.split("   (phs:").next().unwrap_or(at);
                let mut p = at.rsplitn(3, ':');
                if let (Some(c), Some(l), Some(f)) = (p.next(), p.next(), p.next()) {
                    if let Some((file, line, column)) = place(f, l, c) {
                        self.found.push(crate::cargo::Diagnostic { error, message: msg, file: Some(file), line, column });
                    }
                }
            }
            return None;
        }
        // a page's own: `pages/x.phs:3:9: ไทย` (its English on the next line, indented)
        if let Some((head, msg)) = line.split_once(": ").filter(|(h, _)| h.ends_with(|c: char| c.is_ascii_digit()) && !h.starts_with(' ')) {
            let mut p = head.rsplitn(3, ':');
            if let (Some(c), Some(l), Some(f)) = (p.next(), p.next(), p.next()) {
                if f.ends_with(".phs") || f.ends_with(".rs") {
                    if let Some((file, line, column)) = place(f, l, c) {
                        self.found.push(crate::cargo::Diagnostic { error: true, message: msg.trim().to_string(), file: Some(file), line, column });
                    }
                }
            }
        }
        None
    }
}

/// Ends `child` and everything it started (`phs dev`'s site): taskkill of the whole tree.
pub fn stop(child: &mut Child) {
    let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).creation_flags(CREATE_NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A site is known by its Cargo.toml's table; a Windows program is not one.
    #[test]
    fn a_site_is_known_by_its_cargo_toml() {
        let dir = std::env::temp_dir().join(format!("phai-phs-known-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n\n[package.metadata.phs]\ntitle = \"x\"\n").unwrap();
        assert!(is_site(&dir));
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n\n[package.metadata.phai]\nicon = \"a.ico\"\n").unwrap();
        assert!(!is_site(&dir));
        assert!(!is_site(&dir.join("none")));
        let _ = std::fs::remove_dir_all(dir);
        let a = free_address();
        assert!(a.starts_with("127.0.0.1:") && a != "127.0.0.1:0", "{a}");
    }

    /// phs dev's lines into the Error List: a page's mistakes and Rust's at their `.phs` lines,
    /// warnings as warnings, the lines that only count left out; a good build empties the list.
    #[test]
    fn phs_dev_s_mistakes_go_to_the_error_list() {
        let dir = Path::new("D:/site");
        let mut e = Errors::default();
        let said = "phs: เตือน / warning: pages/old.phs ไม่มีหน้าใช้
pages/shop.phs:3:9: แท็ก <?= ไม่ได้ปิด
    the <?= tag is not closed
error[E0425]: cannot find value `naem` in this scope
  --> pages/index.phs:12:5   (phs: src/pages/index_page.rs:40:17)
   |
warning: unused variable: `x`
  --> src/index.rs:4:9
error: aborting due to 1 previous error
error: could not compile `shop` (bin \"shop\") due to 1 previous error
phs: ผิด 1 ที่ / 1 error(s)
phs dev: แก้แล้วบันทึก จะ build ใหม่เอง (the last good build keeps running)";
        let mut got = None;
        for l in said.lines() {
            if let Some(d) = e.take(dir, l) {
                got = Some(d);
            }
        }
        let got = got.expect("a build ended");
        let short: Vec<(bool, &str, String, u32, u32)> = got.iter().map(|d| (d.error, d.message.as_str(), d.file.as_ref().unwrap().to_string_lossy().replace('\\', "/"), d.line, d.column)).collect();
        assert_eq!(
            short,
            vec![
                (true, "แท็ก <?= ไม่ได้ปิด", "D:/site/pages/shop.phs".to_string(), 3, 9),
                (true, "cannot find value `naem` in this scope", "D:/site/pages/index.phs".to_string(), 12, 5),
                (false, "unused variable: `x`", "D:/site/src/index.rs".to_string(), 4, 9),
            ]
        );
        // built: the list emptied
        assert_eq!(e.take(dir, "phs dev: พร้อมใน 1.20 วินาที (build 1.10) ที่ http://127.0.0.1:5000/ / ready in 1.20 s"), Some(vec![]));
        assert_eq!(e.take(dir, "phs dev: เว็บหยุด (exit code: 1) จะเริ่มใหม่เมื่อมีการแก้ไฟล์"), None);
        assert_eq!(e.take(dir, "GET / 200 1.2 ms"), None);
    }

    /// With `phs` there (PHS set to it): a new site is made, and `phs dev` serves its first page
    /// in Thai at the address chosen; stopping it ends the site too. Builds the site with cargo, so
    /// it takes a minute: `PHS=...\phs.exe cargo test -p phai-studio phs::tests -- --ignored`.
    #[test]
    #[ignore = "needs phs (PHS=path) and builds a site with cargo"]
    fn a_new_site_runs_and_stops() {
        let dir = std::env::temp_dir().join(format!("phai-phs-site-{}", std::process::id())).join("ร้านไผ่");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
        let first = new_site(&dir, "ร้านไผ่").expect("phs new");
        assert!(first.ends_with("pages/index.phs") || first.ends_with("pages\\index.phs"));
        assert!(is_site(&dir));
        assert!(new_site(&dir, "again").is_err(), "a folder with a site is not made again");
        let listen = free_address();
        let (tx, rx) = std::sync::mpsc::channel();
        let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let keep = lines.clone();
        let mut child = dev(&dir, &listen, move |l| keep.lock().unwrap().push(l), move |url| tx.send(url).unwrap()).expect("phs dev");
        let url = rx.recv_timeout(std::time::Duration::from_secs(600)).unwrap_or_else(|_| panic!("never ready: {:?}", lines.lock().unwrap()));
        assert_eq!(url, format!("http://{listen}/"));
        let page = {
            use std::io::{Read, Write};
            let mut s = std::net::TcpStream::connect(&listen).unwrap();
            write!(s, "GET /?name=%E0%B9%84%E0%B8%9C%E0%B9%88 HTTP/1.1\r\nHost: {listen}\r\nConnection: close\r\n\r\n").unwrap();
            let mut b = Vec::new();
            s.read_to_end(&mut b).unwrap();
            String::from_utf8_lossy(&b).to_string()
        };
        assert!(page.starts_with("HTTP/1.1 200"), "{page}");
        assert!(page.contains("สวัสดี ไผ่"), "{page}");
        stop(&mut child);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(std::net::TcpStream::connect(&listen).is_err(), "the site ended with phs dev");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    /// A site made as New Project makes it (its .phj says `language = "phs"`) runs with phs dev and
    /// opens in Phai Web Runtime's window (phai-webapp): the page is asked for by the runtime, and
    /// asked again by itself when a `.phs` is saved and phs builds it again. Needs phs (PHS=path),
    /// phai-webapp built (target/debug) and Phai Web Runtime installed; shows a window for a moment.
    #[test]
    #[ignore = "needs phs, phai-webapp and Phai Web Runtime; builds a site and shows its window"]
    fn a_site_opens_in_phai_web_runtime_and_reloads_itself() {
        let root = std::env::temp_dir().join(format!("phai-phs-runtime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("trysite");
        crate::templates::create(&dir, "phs-site").expect("New Project's site");
        assert_eq!(crate::projfile::language_of(&dir), "phs");
        assert!(std::fs::read_to_string(crate::projfile::project_file_in(&dir).unwrap()).unwrap().contains("language = \"phs\""));
        // each time the page is made, a line: the runtime asked for it
        let hits = root.join("hits.txt");
        let rs = dir.join("pages").join("index.rs");
        let code = std::fs::read_to_string(&rs).unwrap().replacen(
            "pub fn load(req: &Request, _db: &Db) -> Result<Page> {",
            &format!("pub fn load(req: &Request, _db: &Db) -> Result<Page> {{\n    {{ use std::io::Write; let _ = std::fs::OpenOptions::new().create(true).append(true).open({:?}).and_then(|mut f| writeln!(f, \"hit\")); }}", hits),
            1,
        );
        std::fs::write(&rs, code).unwrap();
        let count = || std::fs::read_to_string(&hits).map(|t| t.lines().count()).unwrap_or(0);
        let webapp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/phai-webapp.exe");
        assert!(webapp.is_file(), "build phai-webapp first: {}", webapp.display());
        let listen = free_address();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut phs = dev(&dir, &listen, |_| {}, move |url| tx.send(url).unwrap()).expect("phs dev");
        let url = rx.recv_timeout(std::time::Duration::from_secs(600)).expect("the site answers");
        let mut window = Command::new(&webapp).arg(&url).arg("--title").arg("trysite").spawn().unwrap();
        let wait = |n: usize, secs: u64| {
            let t = std::time::Instant::now();
            while count() < n && t.elapsed().as_secs() < secs {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            count()
        };
        let first = wait(1, 90);
        // saved: phs builds again, the page in the window reloads itself
        let phs_page = dir.join("pages").join("index.phs");
        let text = std::fs::read_to_string(&phs_page).unwrap();
        std::fs::write(&phs_page, text + "\n<p>แก้แล้ว</p>\n").unwrap();
        let again = wait(first + 1, 600);
        let _ = window.kill();
        let _ = window.wait();
        stop(&mut phs);
        let _ = std::fs::remove_dir_all(&root);
        assert!(first >= 1, "Phai Web Runtime never asked for the page");
        assert!(again > first, "the page did not reload itself after the save ({first} then {again})");
    }
}
