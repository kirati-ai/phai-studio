//! Git Changes, as Visual Studio's: the branch, the files changed since the last commit, a box for the commit's
//! message, and Commit All, Stage, Unstage, Pull and Push. A double-click on a file shows how it changed.
//! Everything is Git's own command line, run in the repository the open file is in.
//!
//! The window is git_changes.phf (git_changes_ui.rs on Windows, os/git_changes_ui.rs on Linux, both written by
//! Studio), the same on both systems: the IDE opens it over itself (Git > Git Changes), Linux alone with
//! `phai-studio --git [FOLDER]`.
//!
//! Git runs on a thread of its own, never on the window's: a status of 10,000 files, a pull that waits on the
//! network, a diff of a big file leave the window drawn and movable, its buttons greyed until Git answers
//! ([`GitChanges::start`]). What if: the window is closed while Git works (what Git answers finds no window and is
//! let go; a commit or a push already asked for goes on to its end, as it would from a console); two things asked
//! at once (the buttons are greyed while one runs; a Refresh asked meanwhile is the one answered last); Git is not
//! installed, or the folder is no repository any more (said in the box under the buttons); a path in Thai, with
//! spaces or quotes (read from `git status -z`, never Git's quoted form); thousands of files chosen for Stage (given
//! to Git on its standard input, never on a command line that has a limit); more changed files than
//! [`SHOWN_MOST`] (the first shown, how many more said); a diff of more than [`DIFF_MOST`] lines, or a new file of
//! gigabytes (its first lines, how many more said); Pull or Push that would ask for a password (Git is told there
//! is no terminal: it says so and stops, never waits); `PHAI_GIT_STAGE=n` (the n-th file staged first),
//! `PHAI_GIT_SHOW=n` (how the n-th file changed, as a double-click shows it) and
//! `PHAI_GIT_TEST=message` (committed at once, what Git said printed, the window closed) for tests;
//! `PHAI_ASK_SHOT=FILE.png` (Windows): photographed once Git has answered, then closed.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use std::io::BufRead;
use std::path::{Path, PathBuf};

use crate::git_changes_ui::{GitChangesEvents, GitChangesUi};
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};

/// The most changed files the list shows; past them, how many more is said.
pub const SHOWN_MOST: usize = 50_000;
/// The most lines of a diff or a new file shown.
pub const DIFF_MOST: usize = 5_000;
/// The longest line shown, in letters (a minified file's one line).
const LINE_MOST: usize = 2_000;

/// A changed file: Git's two-letter status and its path in the repository.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub code: String,
    pub path: String,
}

impl Change {
    /// Staged: its change is in the index, to go in the next commit.
    pub fn staged(&self) -> bool {
        let x = self.code.chars().next().unwrap_or(' ');
        x != ' ' && x != '?'
    }
}

/// What `git status --porcelain=v1 -z -b` says, read: the branch line (without `## `) and each changed file. Paths
/// come as they are (Thai, spaces, quotes), never quoted; a rename keeps its new name.
pub fn status_of(z: &[u8]) -> (String, Vec<Change>) {
    let mut branch = String::new();
    let mut out = Vec::new();
    let mut parts = z.split(|b| *b == 0).filter(|p| !p.is_empty());
    while let Some(p) = parts.next() {
        let s = String::from_utf8_lossy(p);
        if let Some(b) = s.strip_prefix("## ") {
            branch = b.to_string();
            continue;
        }
        if s.len() < 4 {
            continue;
        }
        let code = s[..2].to_string();
        // a rename or a copy: the old name follows, its own part
        if code.starts_with(['R', 'C']) {
            parts.next();
        }
        out.push(Change { code, path: s[3..].to_string() });
    }
    (branch, out)
}

/// A status in words.
pub fn status_words(code: &str) -> &'static str {
    match code.trim() {
        "??" => t("New"),
        c if c.contains('D') => t("Deleted"),
        c if c.contains('A') => t("Added"),
        c if c.contains('R') => t("Renamed"),
        c if c.contains('U') => t("Conflict"),
        _ => t("Modified"),
    }
}

/// Git's own command line run in a folder (host.rs, the same on every system).
pub use crate::host::git;

/// The repository a file or folder is in, if any.
pub fn repository_of(p: &Path) -> Option<PathBuf> {
    let dir = if p.is_dir() { p.to_path_buf() } else { p.parent()?.to_path_buf() };
    let dir = std::path::absolute(if dir.as_os_str().is_empty() { Path::new(".") } else { &dir }).ok()?;
    let (ok, out) = git(&dir, &["rev-parse", "--show-toplevel"]);
    ok.then(|| PathBuf::from(out.trim()))
}

/// The branch and the changed files, from Git; what went wrong in words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub branch: String,
    pub changes: Vec<Change>,
    pub error: Option<String>,
}

/// `git status` of `repo`, read.
pub fn read_status(repo: &Path) -> Status {
    let (ok, out, err) = crate::host::git_with(repo, &["status", "--porcelain=v1", "-z", "-b", "-uall"], None);
    if !ok {
        return Status { error: Some(err.trim().to_string()), ..Status::default() };
    }
    let (branch, changes) = status_of(&out);
    Status { branch, changes, error: None }
}

/// At most `most` lines of `text`, each at most [`LINE_MOST`] letters; how many more said after them.
pub fn first_lines(text: &str, most: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    for l in text.lines() {
        if n == most {
            let more = text.lines().count() - most;
            out.push_str(&tf("… {0} more lines", &[&more]));
            return out;
        }
        out.push_str(&cut(l));
        out.push('\n');
        n += 1;
    }
    out
}

fn cut(l: &str) -> String {
    match l.char_indices().nth(LINE_MOST) {
        Some((i, _)) => format!("{}…", &l[..i]),
        None => l.to_string(),
    }
}

/// How `c` changed: the diff against the last commit, or a new file's first lines, each with `+` (read a line at a
/// time: a new file of gigabytes costs its first lines).
pub fn diff_of(repo: &Path, c: &Change) -> String {
    if c.code.trim() == "??" {
        let Ok(f) = std::fs::File::open(repo.join(&c.path)) else { return tf("{0} cannot be read", &[&c.path]) };
        let mut out = String::new();
        let mut lines = std::io::BufReader::new(f).split(b'\n');
        for (n, l) in lines.by_ref().enumerate() {
            if n == DIFF_MOST {
                out.push_str(t("… more lines"));
                break;
            }
            let Ok(l) = l else { break };
            out.push('+');
            out.push_str(&cut(String::from_utf8_lossy(&l).trim_end_matches('\r')));
            out.push('\n');
        }
        return out;
    }
    let (_, out, err) = crate::host::git_with(repo, &["diff", "HEAD", "--", &c.path], None);
    let text = String::from_utf8_lossy(&out);
    if text.trim().is_empty() {
        return err;
    }
    first_lines(&text, DIFF_MOST)
}

/// Stage (`on`) or Unstage the files `paths`: given to Git on its standard input, so thousands go as one.
pub fn stage(repo: &Path, paths: &[String], on: bool) -> (bool, String) {
    let input: Vec<u8> = paths.iter().flat_map(|p| p.as_bytes().iter().copied().chain([0])).collect();
    let args: &[&str] = if on { &["add", "--pathspec-from-file=-", "--pathspec-file-nul"] } else { &["restore", "--staged", "--pathspec-from-file=-", "--pathspec-file-nul"] };
    let (ok, out, err) = crate::host::git_with(repo, args, Some(&input));
    (ok, format!("{}{err}", String::from_utf8_lossy(&out)))
}

/// Commit: nothing staged, every change goes in; some staged, only they.
pub fn commit(repo: &Path, message: &str, any_staged: bool) -> (bool, String) {
    if !any_staged {
        let (ok, out, err) = crate::host::git_with(repo, &["add", "-A"], None);
        if !ok {
            return (false, err);
        }
    }
    let (ok, out, err) = crate::host::git_with(repo, &["commit", "-F", "-"], Some(message.as_bytes()));
    (ok, format!("{}{err}", String::from_utf8_lossy(&out)))
}

/// The words a box shows: Windows' boxes end a line with `\r\n`.
fn boxed(text: &str) -> String {
    let text = text.trim_end().replace("\r\n", "\n");
    if cfg!(windows) {
        text.replace('\n', "\r\n")
    } else {
        text
    }
}

/// What Git answered, for the window's thread.
pub struct Done {
    /// What to say under the buttons.
    said: Option<String>,
    /// The files again.
    status: Option<Status>,
    /// The commit went in: its message box emptied.
    committed: bool,
}

#[derive(Default)]
pub struct GitChanges {
    repo: PathBuf,
    changes: Vec<Change>,
    /// Git is working: the buttons are greyed.
    busy: bool,
    /// The last work asked: what an older one answers does not change the files.
    asked: u64,
    /// The window has closed: nothing more to do.
    gone: bool,
    /// When it opened, until the files are first shown (`PHAI_GIT_TIMING` prints how long that took).
    opened: Option<std::time::Instant>,
}

impl GitChanges {
    pub fn new(repo: PathBuf) -> GitChanges {
        GitChanges { repo, ..GitChanges::default() }
    }

    /// `work` run on a thread of its own with the repository, `words` said meanwhile and the buttons greyed; what it
    /// answers comes back to the window's thread ([`GitChanges::finished`]), unless the window has gone.
    fn start(&mut self, ui: &GitChangesUi, words: &str, work: impl FnOnce(&Path) -> Done + Send + 'static) {
        self.busy = true;
        self.asked += 1;
        let asked = self.asked;
        self.buttons(ui);
        if !words.is_empty() {
            ui.output.set_text(&boxed(words));
        }
        let repo = self.repo.clone();
        let inv = ui.invoker();
        std::thread::spawn(move || {
            let done = work(&repo);
            // no window any more: what Git said is let go
            let _ = GitChangesUi::begin_invoke(inv, move |me: &mut GitChanges, ui| me.finished(ui, asked, done));
        });
    }

    fn finished(&mut self, ui: &GitChangesUi, asked: u64, done: Done) {
        if self.gone {
            return;
        }
        if asked == self.asked {
            self.busy = false;
        }
        if let Some(s) = done.said.filter(|s| !s.trim().is_empty()) {
            ui.output.set_text(&boxed(&s));
        }
        if done.committed {
            ui.message.set_text("");
        }
        if let Some(s) = done.status.filter(|_| asked == self.asked) {
            let n = s.changes.len();
            self.show(ui, s);
            if let Some(t0) = self.opened.take().filter(|_| std::env::var_os("PHAI_GIT_TIMING").is_some()) {
                println!("git-changes: {n} files shown {} ms after it opened", t0.elapsed().as_millis());
            }
        }
        self.buttons(ui);
        if !self.busy {
            self.after_first(ui);
        }
    }

    /// The branch and the files as Git said.
    fn show(&mut self, ui: &GitChangesUi, s: Status) {
        ui.branch.set_text(&tf("Branch: {0}", &[&s.branch]));
        if let Some(e) = &s.error {
            ui.output.set_text(&boxed(e));
        }
        self.changes = s.changes;
        ui.files.begin_update();
        ui.files.items_clear();
        for c in self.changes.iter().take(SHOWN_MOST) {
            ui.files.items_add(&[status_words(&c.code), if c.staged() { "✓" } else { "" }, &c.path]);
        }
        ui.files.end_update();
        if self.changes.len() > SHOWN_MOST {
            ui.output.set_text(&boxed(&tf("{0} files changed: the first {1} are shown", &[&self.changes.len(), &SHOWN_MOST])));
        }
    }

    /// The buttons greyed while Git works; Commit's words say what it commits.
    fn buttons(&self, ui: &GitChangesUi) {
        let n = self.changes.len();
        let staged = self.changes.iter().filter(|c| c.staged()).count();
        // Some staged: only they go in the commit, as Visual Studio's Commit Staged.
        let label = if staged > 0 { tf("Commit Staged ({0})", &[&staged]) } else if n == 0 { t("Commit All").to_string() } else { tf("Commit All ({0})", &[&n]) };
        ui.commit.set_text(&label);
        for b in [ui.commit, ui.stage, ui.unstage, ui.pull, ui.push, ui.refresh] {
            b.set_enabled(!self.busy);
        }
    }

    fn refresh(&mut self, ui: &GitChangesUi) {
        self.start(ui, "", |repo| Done { said: None, status: Some(read_status(repo)), committed: false });
    }

    /// The files chosen in the list.
    fn chosen(&self, ui: &GitChangesUi) -> Vec<String> {
        ui.files.selected_indices().into_iter().filter_map(|i| self.changes.get(i).map(|c| c.path.clone())).collect()
    }

    fn stage_chosen(&mut self, ui: &GitChangesUi, on: bool) {
        let files = self.chosen(ui);
        if files.is_empty() {
            ui.output.set_text(t("Choose the files first."));
            return;
        }
        self.start(ui, "", move |repo| {
            let (_, said) = stage(repo, &files, on);
            Done { said: Some(said), status: Some(read_status(repo)), committed: false }
        });
    }

    fn sync(&mut self, ui: &GitChangesUi, args: &'static [&'static str]) {
        let asked = format!("> git {}", args.join(" "));
        let words = asked.clone();
        self.start(ui, &words, move |repo| {
            let (_, out, err) = crate::host::git_with(repo, args, None);
            Done { said: Some(format!("{asked}\n{}{err}", String::from_utf8_lossy(&out))), status: Some(read_status(repo)), committed: false }
        });
    }

    /// Once the first status is in: what tests asked for (`PHAI_GIT_STAGE`, `PHAI_GIT_TEST`), the picture.
    fn after_first(&mut self, ui: &GitChangesUi) {
        if let Some(n) = std::env::var("PHAI_GIT_STAGE").ok().and_then(|n| n.parse::<usize>().ok()) {
            std::env::remove_var("PHAI_GIT_STAGE");
            if n < self.changes.len() {
                ui.files.select(n);
                self.stage_chosen(ui, true);
                return;
            }
        }
        // `PHAI_GIT_SHOW=n`: how the n-th file changed, as a double-click on it shows it
        if let Some(n) = std::env::var("PHAI_GIT_SHOW").ok().and_then(|n| n.parse::<usize>().ok()) {
            std::env::remove_var("PHAI_GIT_SHOW");
            if n < self.changes.len() {
                ui.files.select(n);
                self.file_opened(ui);
                return;
            }
        }
        if let Ok(m) = std::env::var("PHAI_GIT_TEST") {
            std::env::remove_var("PHAI_GIT_TEST");
            std::env::set_var("PHAI_GIT_TEST_DONE", "1");
            ui.message.set_text(&m);
            self.commit_clicked(ui);
            return;
        }
        if std::env::var_os("PHAI_GIT_TEST_DONE").is_some() {
            println!("{}", git(&self.repo, &["log", "-1", "--format=%s"]).1.trim());
            println!("left: {}", self.changes.len());
            if std::env::var_os("PHAI_ASK_SHOT").is_none() {
                ui.close();
                return;
            }
        }
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed once Git has answered, then closed
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            std::env::remove_var("PHAI_ASK_SHOT");
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&to));
            ui.close();
        }
    }
}

impl GitChangesEvents for GitChanges {
    fn loaded(&mut self, ui: &GitChangesUi) {
        ui.set_title(&tf("Git Changes - {0}", &[&self.repo.file_name().unwrap_or_default().to_string_lossy()]));
        ui.branch.set_text(t("Reading the repository..."));
        self.opened = Some(std::time::Instant::now());
        self.refresh(ui);
        ui.message.focus();
    }

    fn closed(&mut self, ui: &GitChangesUi) {
        self.gone = true;
    }

    fn file_opened(&mut self, ui: &GitChangesUi) {
        let Some(c) = ui.files.selected_index().and_then(|i| self.changes.get(i).cloned()) else { return };
        // a diff of a big file is Git's work too: on its thread, the files kept as they are
        self.start(ui, "", move |repo| Done { said: Some(diff_of(repo, &c)), status: None, committed: false });
    }

    fn commit_clicked(&mut self, ui: &GitChangesUi) {
        let message = ui.message.text().replace("\r\n", "\n").trim().to_string();
        if message.is_empty() {
            ui.output.set_text(t("Write a message first: what this commit does."));
            return;
        }
        if self.changes.is_empty() {
            ui.output.set_text(t("Nothing to commit: no file has changed."));
            return;
        }
        let any_staged = self.changes.iter().any(|c| c.staged());
        self.start(ui, "", move |repo| {
            let (ok, said) = commit(repo, &message, any_staged);
            Done { said: Some(said), status: Some(read_status(repo)), committed: ok }
        });
    }

    fn stage_clicked(&mut self, ui: &GitChangesUi) {
        self.stage_chosen(ui, true);
    }

    fn unstage_clicked(&mut self, ui: &GitChangesUi) {
        self.stage_chosen(ui, false);
    }

    fn pull_clicked(&mut self, ui: &GitChangesUi) {
        self.sync(ui, &["pull", "--ff-only"]);
    }

    fn push_clicked(&mut self, ui: &GitChangesUi) {
        self.sync(ui, &["push"]);
    }

    fn refresh_clicked(&mut self, ui: &GitChangesUi) {
        self.refresh(ui);
    }

    fn close_clicked(&mut self, ui: &GitChangesUi) {
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_status_is_read_into_changes() {
        let z = b"## main...origin/main [ahead 1]\0 M src/main.rs\0?? notes.txt\0R  new.rs\0old.rs\0 D gone.rs\0?? src/\xe0\xb8\xa3\xe0\xb9\x89\xe0\xb8\xb2\xe0\xb8\x99 \xe0\xb8\x84\xe0\xb9\x89\xe0\xb8\xb2.rs\0A  \"quoted\".txt\0";
        let (branch, c) = status_of(z);
        assert_eq!(branch, "main...origin/main [ahead 1]");
        assert_eq!(c.len(), 6);
        assert_eq!((c[0].code.as_str(), c[0].path.as_str()), (" M", "src/main.rs"));
        assert_eq!(c[2].path, "new.rs", "a rename keeps its new name, its old one is not a file of its own");
        assert_eq!(status_words(&c[1].code), "New");
        assert_eq!(status_words(&c[3].code), "Deleted");
        assert_eq!(c[4].path, "src/ร้าน ค้า.rs", "Thai and a space as they are, never Git's quoted \\340...");
        assert_eq!(c[5].path, "\"quoted\".txt");
        assert!(c[5].staged() && !c[1].staged());
    }

    /// 10,000 changed files read quickly; a long diff cut, a very long line cut.
    #[test]
    fn many_files_and_long_diffs_stay_bounded() {
        let mut z = b"## main\0".to_vec();
        for k in 0..10_000 {
            z.extend_from_slice(format!(" M src/file{k}.rs\0").as_bytes());
        }
        let started = std::time::Instant::now();
        let (_, c) = status_of(&z);
        assert_eq!(c.len(), 10_000);
        assert!(started.elapsed().as_millis() < 1_000, "{:?}", started.elapsed());
        let long: String = (0..DIFF_MOST + 10).map(|k| format!("+line {k}\n")).collect();
        let shown = first_lines(&long, DIFF_MOST);
        assert_eq!(shown.lines().count(), DIFF_MOST + 1);
        assert!(shown.ends_with("… 10 more lines"), "{}", &shown[shown.len() - 40..]);
        assert!(cut(&"ไผ่".repeat(3_000)).chars().count() == LINE_MOST + 1);
    }

    /// The real Git, when this computer has it: a repository with a Thai file and a file with spaces, staged by
    /// their paths through Git's standard input, committed with a Thai message, the status read again.
    #[test]
    fn a_repository_staged_and_committed_through_git() {
        if !crate::host::git(Path::new("."), &["--version"]).0 {
            return;
        }
        let repo = std::env::temp_dir().join(format!("phai-git-changes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join("src")).unwrap();
        let g = |args: &[&str]| crate::host::git(&repo, args);
        assert!(g(&["init", "-q"]).0);
        g(&["config", "user.email", "t@t"]);
        g(&["config", "user.name", "t"]);
        std::fs::write(repo.join("src/ร้าน ค้า.rs"), "fn main() {}\n").unwrap();
        std::fs::write(repo.join("notes with spaces.txt"), "x\n").unwrap();
        let s = read_status(&repo);
        assert_eq!(s.error, None);
        assert_eq!(s.changes.len(), 2, "{:?}", s.changes);
        assert!(s.changes.iter().all(|c| c.code == "??"));
        let paths: Vec<String> = s.changes.iter().map(|c| c.path.clone()).collect();
        let (ok, said) = stage(&repo, &paths, true);
        assert!(ok, "{said}");
        let s = read_status(&repo);
        assert!(s.changes.iter().all(|c| c.staged()), "{:?}", s.changes);
        assert!(diff_of(&repo, &Change { code: "??".into(), path: "src/ร้าน ค้า.rs".into() }).starts_with("+fn main"));
        let (ok, said) = commit(&repo, "แรก: first", true);
        assert!(ok, "{said}");
        assert_eq!(g(&["log", "-1", "--format=%s"]).1.trim(), "แรก: first");
        assert!(read_status(&repo).changes.is_empty());
        // 2,000 files chosen: more than a command line holds on Windows (32,767 letters), given on Git's input
        std::fs::create_dir_all(repo.join("many")).unwrap();
        let names: Vec<String> = (0..2_000).map(|k| format!("many/a file named at some length number {k:05}.rs")).collect();
        for n in &names {
            std::fs::write(repo.join(n), "").unwrap();
        }
        assert!(names.iter().map(|n| n.len() + 3).sum::<usize>() > 32_767);
        let (ok, said) = stage(&repo, &names, true);
        assert!(ok, "{said}");
        let s = read_status(&repo);
        assert_eq!(s.changes.iter().filter(|c| c.staged()).count(), 2_000);
        let (ok, said) = stage(&repo, &names[..1_000], false);
        assert!(ok, "{said}");
        assert_eq!(read_status(&repo).changes.iter().filter(|c| c.staged()).count(), 1_000, "unstaged as many");
        // no repository: said, not a fault
        let _ = std::fs::remove_dir_all(repo.join(".git"));
        assert!(read_status(&repo).error.is_some() || read_status(&repo).changes.is_empty());
        let _ = std::fs::remove_dir_all(&repo);
    }
}
