//! PhpConvert: Tools > Convert a PHP Site... (the owner, 2026-12-13: "เขียนเป็น form ไว้เป็น tools ด้วยนะ").
//! The window is php_convert.phf (php_convert_ui.rs, written by Studio); here is what it does: it runs
//! phai-phs's `phs convert` (and `phs convert-db` when the database goes too) in the background and
//! shows what they print, line by line, as they print it. Nothing of the site is changed: the PHP
//! site is only read (phs convert refuses to write into it), the new one goes where one chooses.
//!
//! What if: phs is not installed (said, nothing runs); a run is going and Convert is pressed again
//! (the button is off while it runs); the window is closed while it runs (the run is stopped, never
//! left behind); Stop (the program killed, said so); a password (given to convert-db in its
//! environment only, never on its command line, in a file or in the log); output that is not UTF-8
//! (shown with U+FFFD, never a stop); a long run (the log is cut to its last 2,000 lines, so it does
//! not grow without end); a folder with spaces or Thai (each argument passed as it is, no shell).

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use crate::php_convert_ui::{PhpConvertEvents, PhpConvertUi};
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// The log keeps this many lines at most.
const LOG_LINES: usize = 2000;

/// What a run tells the window: lines to show, and that it ended.
#[derive(Default)]
struct Shared {
    lines: Vec<String>,
    /// `Some(true)`: every step finished well; `Some(false)`: one failed or was stopped.
    done: Option<bool>,
    /// The program running now, for Stop.
    child: Option<Child>,
    stopped: bool,
}

#[derive(Default)]
pub struct PhpConvert {
    run: Option<Arc<Mutex<Shared>>>,
    /// The folder `out` was filled from, while one has not typed one of one's own.
    out_from: Option<String>,
    /// The log's lines, kept to cut it to `LOG_LINES`.
    shown: usize,
    /// The report to open when the window has closed (Open the report): Studio opens it in its editor.
    pub open: Option<PathBuf>,
}

impl PhpConvert {
    /// The window starting at this PHP site (Studio gives the folder open, if it is one).
    pub fn at(src: Option<&Path>) -> PhpConvert {
        let mut p = PhpConvert::default();
        p.out_from = src.map(|s| s.display().to_string());
        p
    }

    fn say(&mut self, ui: &PhpConvertUi, line: &str) {
        if self.shown >= LOG_LINES {
            let all = ui.log.text();
            let keep: Vec<&str> = all.split("\r\n").collect();
            let from = keep.len().saturating_sub(LOG_LINES / 2);
            ui.log.set_text(&keep[from..].join("\r\n"));
            self.shown = keep.len() - from;
        }
        let first = ui.log.text().is_empty();
        ui.log.append_text(&format!("{}{line}", if first { "" } else { "\r\n" }));
        self.shown += 1;
    }

    fn running(&self) -> bool {
        self.run.is_some()
    }

    fn set_running(&self, ui: &PhpConvertUi, on: bool) {
        ui.convert.set_enabled(!on);
        ui.stop.set_enabled(on);
        for e in [&ui.src, &ui.out, &ui.db_src, &ui.db_pass, &ui.db_file] {
            e.set_enabled(!on);
        }
        if on {
            ui.pump.start();
        } else {
            ui.pump.stop();
        }
    }

    fn db_on(&self, ui: &PhpConvertUi) {
        let on = ui.with_db.checked();
        for c in [&ui.db_src, &ui.db_pass, &ui.db_file] {
            c.set_enabled(on);
        }
        ui.browse_dump.set_enabled(on);
        ui.browse_db.set_enabled(on);
    }
}

/// The new site's folder suggested for a PHP site: beside it, `<name>-phs`.
fn out_for(src: &str) -> String {
    let p = Path::new(src.trim().trim_end_matches(['\\', '/']));
    match (p.parent(), p.file_name()) {
        (Some(dir), Some(name)) if !name.is_empty() => dir.join(format!("{}-phs", name.to_string_lossy())).display().to_string(),
        _ => String::new(),
    }
}

/// `phs convert`'s arguments for what the window says.
fn convert_args(src: &str, platform: Option<usize>, vendor: bool, out: &str) -> Vec<String> {
    let mut a = vec!["convert".to_string(), src.to_string()];
    match platform {
        Some(1) => a.extend(["--platform".into(), "pure".into()]),
        Some(2) => a.extend(["--platform".into(), "yii".into()]),
        _ => {}
    }
    if vendor {
        a.push("--vendor".into());
    }
    if !out.is_empty() {
        a.extend(["--out".into(), out.to_string()]);
    }
    a
}

/// Runs `phs` with `args` to its end, each line it prints (out and err) given to `shared`;
/// `env` given to it alone. Ok(true) when it ended well.
fn run_one(phs: &Path, args: &[String], env: &[(&str, String)], shared: &Arc<Mutex<Shared>>) -> bool {
    let mut cmd = Command::new(phs);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            shared.lock().unwrap().lines.push(format!("{}: {e}", phs.display()));
            return false;
        }
    };
    let readers: Vec<_> = [child.stdout.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|e| Box::new(e) as Box<dyn std::io::Read + Send>)]
        .into_iter()
        .flatten()
        .map(|r| {
            let shared = shared.clone();
            std::thread::spawn(move || {
                use std::io::BufRead;
                let mut r = std::io::BufReader::new(r);
                let mut line = Vec::new();
                while r.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                    let text = String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_string();
                    shared.lock().unwrap().lines.push(text);
                    line.clear();
                }
            })
        })
        .collect();
    shared.lock().unwrap().child = Some(child);
    // waited for a little at a time, so Stop can take the program away meanwhile
    let ok = loop {
        let mut s = shared.lock().unwrap();
        let Some(c) = s.child.as_mut() else { break false };
        match c.try_wait() {
            Ok(Some(status)) => {
                s.child = None;
                break status.success();
            }
            Ok(None) => {}
            Err(_) => {
                s.child = None;
                break false;
            }
        }
        drop(s);
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    for r in readers {
        let _ = r.join();
    }
    ok
}

impl PhpConvertEvents for PhpConvert {
    fn loaded(&mut self, ui: &PhpConvertUi) {
        ui.platform.set_selected_index(Some(0));
        if let Some(src) = self.out_from.take() {
            ui.src.set_text(&src);
            self.src_changed(ui);
        }
        self.db_on(ui);
        if crate::phs::find().is_none() {
            ui.convert.set_enabled(false);
            self.say(ui, &crate::phs::not_found());
        } else {
            self.say(ui, t("The PHP site is only read; the new site goes to its own folder. Every place the converter cannot do is written in CONVERT.md with its code."));
        }
        // the form's own test (`--php-convert FOLDER` with PHAI_PHP_CONVERT_TEST=FILE.png):
        // converted at once, photographed when it has finished, closed
        if std::env::var_os("PHAI_PHP_CONVERT_TEST").is_some() {
            self.convert_clicked(ui);
        }
    }

    fn src_changed(&mut self, ui: &PhpConvertUi) {
        // the new site's folder follows the PHP site's, until one types one of one's own
        let src = ui.src.text();
        let out = ui.out.text();
        let followed = self.out_from.as_deref().map(out_for);
        if out.is_empty() || followed.as_deref() == Some(out.as_str()) {
            ui.out.set_text(&out_for(&src));
            if ui.db_file.text().is_empty() || ui.db_file.text().ends_with("site.phdb") {
                let o = out_for(&src);
                ui.db_file.set_text(&if o.is_empty() { String::new() } else { Path::new(&o).join("data").join("site.phdb").display().to_string() });
            }
        }
        self.out_from = Some(src);
    }

    fn browse_src_clicked(&mut self, ui: &PhpConvertUi) {
        if let Some(d) = ui.folder_dialog.show_dialog() {
            ui.src.set_text(&d.display().to_string());
            self.src_changed(ui);
        }
    }

    fn browse_out_clicked(&mut self, ui: &PhpConvertUi) {
        if let Some(d) = ui.folder_dialog.show_dialog() {
            ui.out.set_text(&d.display().to_string());
        }
    }

    fn with_db_clicked(&mut self, ui: &PhpConvertUi) {
        self.db_on(ui);
    }

    fn browse_dump_clicked(&mut self, ui: &PhpConvertUi) {
        if let Some(f) = ui.dump_dialog.show_dialog() {
            ui.db_src.set_text(&f.display().to_string());
        }
    }

    fn browse_db_clicked(&mut self, ui: &PhpConvertUi) {
        if let Some(f) = ui.db_dialog.show_dialog_named("site.phdb") {
            ui.db_file.set_text(&f.display().to_string());
        }
    }

    fn convert_clicked(&mut self, ui: &PhpConvertUi) {
        if self.running() {
            return;
        }
        let Some(phs) = crate::phs::find() else {
            self.say(ui, &crate::phs::not_found());
            return;
        };
        let src = ui.src.text().trim().to_string();
        if src.is_empty() || !Path::new(&src).is_dir() {
            ui.alert(t("Choose the folder of a PHP site first."));
            return;
        }
        let out = ui.out.text().trim().to_string();
        let db = ui.with_db.checked().then(|| (ui.db_src.text().trim().to_string(), ui.db_file.text().trim().to_string(), ui.db_pass.text()));
        if let Some((from, to, _)) = &db {
            if from.is_empty() || to.is_empty() {
                ui.alert(t("Say where the database is and the phai-sql file to write, or untick the database."));
                return;
            }
            if Path::new(to).exists() && !ui.confirm(&tf("{0} is there already. Write it again from the database?", &[to])) {
                return;
            }
        }
        ui.report.set_enabled(false);
        let args = convert_args(&src, ui.platform.selected_index(), ui.vendor.checked(), &out);
        self.say(ui, &format!("> phs {}", args.join(" ")));
        let shared = Arc::new(Mutex::new(Shared::default()));
        self.run = Some(shared.clone());
        self.set_running(ui, true);
        std::thread::spawn(move || {
            let mut ok = run_one(&phs, &args, &[], &shared);
            if ok && !shared.lock().unwrap().stopped {
                if let Some((from, to, pass)) = db {
                    let mut a = vec!["convert-db".to_string(), from, to.clone()];
                    if Path::new(&to).exists() {
                        a.push("--replace".into());
                    }
                    if let Some(dir) = Path::new(&to).parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    shared.lock().unwrap().lines.push(format!("> phs {}", a.join(" ")));
                    let env: Vec<(&str, String)> = if pass.is_empty() { vec![] } else { vec![("PHS_DB_PASSWORD", pass)] };
                    ok = run_one(&phs, &a, &env, &shared);
                }
            }
            shared.lock().unwrap().done = Some(ok);
        });
    }

    fn pump_ticked(&mut self, ui: &PhpConvertUi) {
        let Some(shared) = self.run.clone() else { return };
        let (lines, done, stopped) = {
            let mut s = shared.lock().unwrap();
            (std::mem::take(&mut s.lines), s.done, s.stopped)
        };
        for l in &lines {
            self.say(ui, l);
        }
        let Some(ok) = done else { return };
        self.run = None;
        self.set_running(ui, false);
        let out = ui.out.text();
        let report = Path::new(out.trim()).join("CONVERT.md");
        if stopped {
            self.say(ui, t("Stopped."));
        } else if ok {
            self.say(ui, t("Done."));
        } else {
            self.say(ui, t("It did not finish: see above."));
        }
        ui.report.set_enabled(!out.trim().is_empty() && report.is_file());
        // Windows' picture of the window, for its test (Linux's are PHAI_PICTURE's)
        #[cfg(windows)]
        if let Some(shot) = std::env::var_os("PHAI_PHP_CONVERT_TEST") {
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&shot));
            ui.close();
        }
    }

    fn stop_clicked(&mut self, ui: &PhpConvertUi) {
        if let Some(shared) = &self.run {
            let mut s = shared.lock().unwrap();
            s.stopped = true;
            if let Some(c) = s.child.as_mut() {
                let _ = c.kill();
            }
        }
    }

    fn report_clicked(&mut self, ui: &PhpConvertUi) {
        let report = Path::new(ui.out.text().trim()).join("CONVERT.md");
        if report.is_file() {
            self.open = Some(report);
            ui.close();
        }
    }

    fn closed(&mut self, ui: &PhpConvertUi) {
        // never left running behind a closed window
        self.stop_clicked(ui);
        ui.pump.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_says_what_phs_convert_is_told() {
        assert_eq!(out_for(r"D:\www\phaierp"), r"D:\www\phaierp-phs");
        assert_eq!(out_for(r"D:\www\phaierp\"), r"D:\www\phaierp-phs");
        assert_eq!(out_for("D:/www/ร้านค้า"), Path::new("D:/www").join("ร้านค้า-phs").display().to_string());
        assert_eq!(out_for(""), "");
        assert_eq!(convert_args("a b", Some(0), false, ""), ["convert", "a b"]);
        assert_eq!(convert_args("s", Some(1), true, "o"), ["convert", "s", "--platform", "pure", "--vendor", "--out", "o"]);
        assert_eq!(convert_args("s", Some(2), false, "o"), ["convert", "s", "--platform", "yii", "--out", "o"]);
    }
}
