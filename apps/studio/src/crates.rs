//! Manage Crates, as Visual Studio's NuGet Package Manager: the project's crates, and a search of
//! crates.io to add more - name, newest version, how many downloads, what it is. Add and Remove
//! are Cargo's own `cargo add` and `cargo remove`. The search goes through the system's own curl.
//!
//! The window is crates.phf (crates_ui.rs on Windows, os/crates_ui.rs on Linux, both written by Studio), the same
//! on both systems: the IDE opens it over itself (Project > Manage Crates), Linux alone with
//! `phai-studio --crates [FOLDER]`.
//!
//! crates.io and Cargo are asked on a thread of their own ([`Crates::start`]): the window stays drawn while the
//! network is slow (at most 20 s) or Cargo works. What if: a search typed again before the first answered (the
//! newer one is shown, the older's answer let go); the window closed while it works (what comes back finds no
//! window and is let go; a `cargo add` already started goes on to its end, as it would from a console); words in
//! Thai or with marks (sent as UTF-8, each byte written %XX); crates.io not reached, curl not on the computer, or
//! an answer that is not crates.io's (said, nothing shown); no Rust installed (said); a Cargo.toml that cannot be
//! read (no crates listed); Add or Remove with nothing chosen (nothing done). `PHAI_CRATES_TEST=name`: searched,
//! the first found added, then removed, each step printed, the window closed; `PHAI_ASK_SHOT=FILE.png` (Windows):
//! photographed once what it asked has answered, then closed.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::crates_ui::{CratesEvents, CratesUi};
use crate::host::Quiet;
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};

/// A crate on crates.io.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub version: String,
    pub downloads: u64,
    pub about: String,
}

/// crates.io's answer to a search, read.
pub fn found_of(json: &str) -> Vec<Found> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return vec![] };
    v["crates"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| {
                    Some(Found {
                        name: c["name"].as_str()?.to_string(),
                        version: c["max_stable_version"].as_str().or(c["max_version"].as_str()).unwrap_or("").to_string(),
                        downloads: c["downloads"].as_u64().unwrap_or(0),
                        about: c["description"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The `[dependencies]` of a Cargo.toml: (name, what it asks for - a version or a path).
pub fn installed_of(toml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut inside = false;
    for l in toml.lines().map(str::trim) {
        if l.starts_with('[') {
            inside = l == "[dependencies]";
            continue;
        }
        if !inside || l.is_empty() || l.starts_with('#') {
            continue;
        }
        let Some((name, rest)) = l.split_once('=') else { continue };
        let rest = rest.trim();
        let what = if rest.starts_with('"') {
            rest.trim_matches('"').to_string()
        } else if let Some(i) = rest.find("version") {
            rest[i..].split('"').nth(1).unwrap_or("").to_string()
        } else if rest.contains("path") {
            t("this computer").to_string()
        } else if rest.contains("workspace") {
            t("the workspace's").to_string()
        } else {
            rest.to_string()
        };
        out.push((name.trim().to_string(), what));
    }
    out
}

/// A count as people read it: 1.2M, 34K.
fn short(n: u64) -> String {
    match n {
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{}K", n / 1000),
        n => n.to_string(),
    }
}

/// Words for an address: letters, digits, `-` and `_` as they are, every other byte of their UTF-8 as `%XX`.
pub fn query_of(words: &str) -> String {
    words.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// crates.io searched for `query`: the best matches.
pub fn search(query: &str) -> Result<Vec<Found>, String> {
    let url = format!("https://crates.io/api/v1/crates?q={}&per_page=40", query_of(query));
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let out = Command::new(curl)
        .args(["-s", "-f", "--max-time", "20", "-A", "phai-studio (crate search)", &url])
        .quiet()
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(t("crates.io could not be reached.").to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    // an answer that is not crates.io's (a proxy's page): nothing found, not a fault
    if serde_json::from_str::<serde_json::Value>(&text).map(|v| v["crates"].is_array()).unwrap_or(false) {
        Ok(found_of(&text))
    } else {
        Err(t("crates.io could not be reached.").to_string())
    }
}

/// `cargo add` or `cargo remove` in `project`: whether it worked, and Cargo's last line (its error's, when not).
pub fn cargo_run(cargo: &Path, project: &Path, args: &[&str]) -> (bool, String) {
    match Command::new(cargo).args(args).current_dir(project).quiet().output() {
        Ok(o) => {
            let words = String::from_utf8_lossy(&o.stderr);
            let line = words.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_string();
            if o.status.success() {
                (true, line)
            } else {
                (false, words.lines().find(|l| l.contains("error")).unwrap_or(&line).trim().to_string())
            }
        }
        Err(e) => (false, e.to_string()),
    }
}

/// What came back from crates.io or Cargo, for the window's thread.
pub enum Done {
    Found(Result<Vec<Found>, String>),
    Cargo(bool, String),
}

#[derive(Default)]
pub struct Crates {
    project: PathBuf,
    cargo: Option<PathBuf>,
    results: Vec<Found>,
    deps: Vec<(String, String)>,
    /// A crate was added or removed: the IDE shows the project again.
    pub changed: bool,
    /// Work out: Add and Remove greyed.
    busy: bool,
    /// The last search asked: an older one's answer is let go.
    asked: u64,
    /// The window has closed.
    gone: bool,
}

impl Crates {
    pub fn new(project: &Path, cargo: Option<PathBuf>) -> Crates {
        Crates { project: project.to_path_buf(), cargo, ..Crates::default() }
    }

    fn refresh_installed(&mut self, ui: &CratesUi) {
        self.deps = installed_of(&std::fs::read_to_string(self.project.join("Cargo.toml")).unwrap_or_default());
        ui.installed.begin_update();
        ui.installed.items_clear();
        for (n, v) in &self.deps {
            ui.installed.items_add(&[n, v]);
        }
        ui.installed.end_update();
    }

    /// `work` on a thread of its own, `words` said meanwhile; what it answers comes back to the window's thread.
    fn start(&mut self, ui: &CratesUi, words: &str, work: impl FnOnce() -> Done + Send + 'static) {
        self.asked += 1;
        let asked = self.asked;
        self.busy = true;
        self.buttons(ui);
        ui.say.set_text(words);
        let inv = ui.invoker();
        std::thread::spawn(move || {
            let done = work();
            let _ = CratesUi::begin_invoke(inv, move |me: &mut Crates, ui| me.finished(ui, asked, done));
        });
    }

    fn finished(&mut self, ui: &CratesUi, asked: u64, done: Done) {
        if self.gone {
            return;
        }
        let last = asked == self.asked;
        if last {
            self.busy = false;
        }
        match done {
            // a search typed again since: this one's answer is not the one wanted
            Done::Found(_) if !last => {}
            Done::Found(Ok(found)) => {
                ui.found.begin_update();
                ui.found.items_clear();
                for f in &found {
                    ui.found.items_add(&[&f.name, &f.version, &short(f.downloads), &f.about]);
                }
                ui.found.end_update();
                if !found.is_empty() {
                    ui.found.select(0);
                }
                ui.say.set_text(&tf("{0} crates found", &[&found.len()]));
                self.results = found;
            }
            Done::Found(Err(e)) => ui.say.set_text(&e),
            Done::Cargo(ok, said) => {
                self.changed |= ok;
                ui.say.set_text(&said);
                self.refresh_installed(ui);
            }
        }
        self.buttons(ui);
        if !self.busy {
            self.after(ui);
        }
    }

    fn buttons(&self, ui: &CratesUi) {
        ui.add.set_enabled(!self.busy);
        ui.remove.set_enabled(!self.busy);
    }

    fn search(&mut self, ui: &CratesUi) {
        let q = ui.query.text().trim().to_string();
        if q.is_empty() {
            return;
        }
        self.start(ui, t("Searching crates.io..."), move || Done::Found(search(&q)));
    }

    /// `cargo add NAME` or `cargo remove NAME` in the project.
    fn cargo(&mut self, ui: &CratesUi, verb: &'static str, name: String) {
        let Some(cargo) = self.cargo.clone() else {
            ui.say.set_text(t("Rust is not installed"));
            return;
        };
        let project = self.project.clone();
        self.start(ui, &format!("cargo {verb} {name}..."), move || {
            let (ok, said) = cargo_run(&cargo, &project, &[verb, &name]);
            Done::Cargo(ok, said)
        });
    }

    /// Once what was asked has answered: the steps `PHAI_CRATES_TEST` asks for, the picture.
    fn after(&mut self, ui: &CratesUi) {
        let step = std::env::var("PHAI_CRATES_STEP").unwrap_or_default();
        match step.as_str() {
            "searched" => {
                println!("found: {}", self.results.iter().take(3).map(|f| format!("{} {}", f.name, f.version)).collect::<Vec<_>>().join(", "));
                match self.results.first().map(|f| f.name.clone()) {
                    Some(name) => {
                        std::env::set_var("PHAI_CRATES_STEP", "added");
                        self.cargo(ui, "add", name);
                    }
                    None => ui.close(),
                }
                return;
            }
            "added" => {
                println!("after add: {:?}", self.deps.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
                std::env::set_var("PHAI_CRATES_STEP", "removed");
                let name = self.results.first().map(|f| f.name.clone()).unwrap_or_default();
                self.cargo(ui, "remove", name);
                return;
            }
            "removed" => {
                println!("after remove: {:?}", self.deps.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
                std::env::remove_var("PHAI_CRATES_STEP");
                ui.close();
                return;
            }
            _ => {}
        }
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed once crates.io has answered, then closed
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            std::env::remove_var("PHAI_ASK_SHOT");
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&to));
            ui.close();
        }
    }
}

impl CratesEvents for Crates {
    fn loaded(&mut self, ui: &CratesUi) {
        let name = crate::cargo::package_name(&self.project).unwrap_or_default();
        ui.set_title(&tf("Manage Crates - {0}", &[&name]));
        self.refresh_installed(ui);
        ui.query.focus();
        // `PHAI_CRATES_TEST=name`: searched, the first found added, then removed - for testing;
        // `PHAI_CRATES_QUERY=words`: those words searched as it opens (a picture of what crates.io answers)
        if let Ok(q) = std::env::var("PHAI_CRATES_TEST") {
            std::env::remove_var("PHAI_CRATES_TEST");
            std::env::set_var("PHAI_CRATES_STEP", "searched");
            ui.query.set_text(&q);
            self.search(ui);
        } else if let Ok(q) = std::env::var("PHAI_CRATES_QUERY") {
            ui.query.set_text(&q);
            self.search(ui);
        }
    }

    fn shown(&mut self, ui: &CratesUi) {
        // nothing asked of crates.io: photographed as it opens
        if !self.busy {
            self.after(ui);
        }
    }

    fn closed(&mut self, ui: &CratesUi) {
        self.gone = true;
    }

    fn search_clicked(&mut self, ui: &CratesUi) {
        self.search(ui);
    }

    fn add_clicked(&mut self, ui: &CratesUi) {
        if self.busy {
            return;
        }
        if let Some(f) = ui.found.selected_index().and_then(|i| self.results.get(i).cloned()) {
            self.cargo(ui, "add", f.name);
        }
    }

    fn remove_clicked(&mut self, ui: &CratesUi) {
        if let Some((n, _)) = ui.installed.selected_index().and_then(|i| self.deps.get(i).cloned()) {
            self.cargo(ui, "remove", n);
        }
    }

    fn close_clicked(&mut self, ui: &CratesUi) {
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crates_io_answers_and_dependencies_are_read() {
        let json = r#"{"crates":[{"name":"regex","max_version":"1.11.1","max_stable_version":"1.11.1","downloads":412000000,"description":"An implementation of\n regular expressions"}],"meta":{"total":1}}"#;
        let f = found_of(json);
        assert_eq!(f[0].name, "regex");
        assert_eq!(f[0].about, "An implementation of regular expressions");
        assert_eq!(short(f[0].downloads), "412.0M");
        let deps = installed_of("[package]\nname = \"a\"\n\n[dependencies]\nregex = \"1\"\nserde = { version = \"1.0\", features = [\"derive\"] }\nphai-ui = { path = \"../ui\" }\n\n[dev-dependencies]\nx = \"1\"\n");
        assert_eq!(deps.len(), 3, "dev-dependencies are not the program's");
        assert_eq!(deps[1], ("serde".to_string(), "1.0".to_string()));
        assert!(found_of("<html>a proxy's page</html>").is_empty(), "not crates.io's answer: nothing");
    }

    /// Cargo's answer read, offline: removing a crate the project does not have is Cargo's error, in its words, and
    /// the project is left as it was.
    #[test]
    fn cargo_s_error_is_said_and_nothing_changes() {
        let Some(cargo) = crate::cargo::find_cargo() else { return };
        let dir = std::env::temp_dir().join(format!("phai-crates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let toml = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n";
        std::fs::write(dir.join("Cargo.toml"), toml).unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
        let (ok, said) = cargo_run(&cargo, &dir, &["remove", "not-a-dependency-here"]);
        assert!(!ok);
        assert!(said.contains("not-a-dependency-here") || said.contains("error"), "{said}");
        assert_eq!(std::fs::read_to_string(dir.join("Cargo.toml")).unwrap(), toml);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Words with Thai or marks go into the address as their UTF-8 bytes (before, each letter was cut to one byte:
    /// ก became %01).
    #[test]
    fn a_search_s_words_go_into_the_address_whole() {
        assert_eq!(query_of("serde_json-x"), "serde_json-x");
        assert_eq!(query_of("a b&c"), "a%20b%26c");
        assert_eq!(query_of("ไทย"), "%E0%B9%84%E0%B8%97%E0%B8%A2");
    }
}
