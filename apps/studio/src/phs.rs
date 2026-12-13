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
}
