//! What Phai Studio asks of the system that is not a screen: where its settings live, running other
//! programs quietly (cargo, git, the program being made), ending a program with all it started, the console
//! a command-line mode prints to, the clipboard's words, and opening a link or a folder. Each has a Windows
//! side (lifted from Studio's own code as it was) and a Linux side (std, and the commands every Linux has),
//! so the code above it is the same on both (docs/studio-on-linux.md, step 1).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where Phai Studio keeps its settings (`settings.txt`, the recent files...): `PHAI_SETTINGS_DIR` for a
/// test of its own; else `%APPDATA%\Phai Studio` on Windows, `$XDG_CONFIG_HOME/phai-studio` (or
/// `~/.config/phai-studio`) on Linux. `None` when the system names no such place.
pub fn settings_dir() -> Option<PathBuf> {
    settings_dir_with(|name| std::env::var_os(name))
}

/// [`settings_dir`] with the environment's variables asked of `var` (a test gives its own).
fn settings_dir_with(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    // `PHAI_SETTINGS_DIR`: settings of a test's own, the person's left alone.
    if let Some(d) = var("PHAI_SETTINGS_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    #[cfg(windows)]
    {
        Some(PathBuf::from(var("APPDATA")?).join("Phai Studio"))
    }
    #[cfg(not(windows))]
    {
        // XDG's rule: a relative XDG_CONFIG_HOME is not to be used
        let base = var("XDG_CONFIG_HOME").filter(|d| Path::new(d).is_absolute()).map(PathBuf::from);
        let base = base.or_else(|| var("HOME").filter(|h| Path::new(h).is_absolute()).map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("phai-studio"))
    }
}

/// A remembered setting: the `name=value` line of `settings.txt`.
pub fn setting(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(settings_dir()?.join("settings.txt")).ok()?;
    setting_in(&text, name)
}

fn setting_in(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix(&format!("{name}=")).map(str::to_string))
}

/// A setting remembered, its old line replaced.
pub fn remember_setting(name: &str, value: &str) {
    if let Some(dir) = settings_dir() {
        remember_in(&dir, name, value);
    }
}

fn remember_in(dir: &Path, name: &str, value: &str) {
    let path = dir.join("settings.txt");
    let mut lines: Vec<String> = std::fs::read_to_string(&path).unwrap_or_default().lines().filter(|l| !l.starts_with(&format!("{name}="))).map(str::to_string).collect();
    lines.push(format!("{name}={value}"));
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(path, lines.join("\n"));
}

/// Windows' `CREATE_NO_WINDOW`: a console program run from Studio opens no console window of its own.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A program run quietly: no console window flashing up on Windows (Linux opens none).
pub trait Quiet {
    fn quiet(&mut self) -> &mut Self;
    /// Quiet, and below the person's own work in the processor's queue (a background check).
    fn quiet_low(&mut self) -> &mut Self;
}

impl Quiet for Command {
    fn quiet(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(CREATE_NO_WINDOW);
        }
        self
    }

    fn quiet_low(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            self.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        }
        #[cfg(unix)]
        {
            // nice(1)'s 10 for the program and what it starts, as Windows' below-normal class
            use std::os::unix::process::CommandExt;
            unsafe {
                self.pre_exec(|| {
                    unsafe extern "C" {
                        fn nice(inc: i32) -> i32;
                    }
                    // the answer is the new niceness, or -1 with errno: either way the program runs
                    nice(10);
                    Ok(())
                });
            }
        }
        self
    }
}

/// Process `pid` ended with everything it started (cargo's rustc and build scripts, a site's server).
pub fn end_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).quiet().stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    #[cfg(not(windows))]
    {
        // its children first (pkill -P), each of theirs found the same way, then itself
        let mut todo = vec![pid];
        let mut all = Vec::new();
        while let Some(p) = todo.pop() {
            if all.len() > 10_000 {
                break;
            }
            all.push(p);
            if let Ok(o) = Command::new("pgrep").args(["-P", &p.to_string()]).stderr(Stdio::null()).output() {
                todo.extend(String::from_utf8_lossy(&o.stdout).split_whitespace().filter_map(|s| s.parse::<u32>().ok()));
            }
        }
        for p in all.iter().rev() {
            let _ = Command::new("kill").args(["-KILL", &p.to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    }
}

/// `child` ended when Studio ends (a data server started for a page being tried): on Windows a job that kills
/// its processes when its handle closes, which is never before Studio ends, even by a crash (the handle is
/// returned, to be kept); on Linux it is written down, and [`end_tied`] ends what is written as Studio closes.
pub fn tie_to_studio(child: &std::process::Child) -> isize {
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::System::JobObjects as jo;
        let Ok(job) = jo::CreateJobObjectW(None, None) else { return 0 };
        let mut info = jo::JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = jo::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let _ = jo::SetInformationJobObject(job, jo::JobObjectExtendedLimitInformation, &info as *const _ as *const _, std::mem::size_of_val(&info) as u32);
        let _ = jo::AssignProcessToJobObject(job, windows::Win32::Foundation::HANDLE(child.as_raw_handle()));
        job.0 as isize
    }
    #[cfg(not(windows))]
    {
        let mut tied = TIED.lock().unwrap_or_else(|e| e.into_inner());
        // those that ended already are let go, so the list never grows past what still runs
        tied.retain(|p| std::path::Path::new(&format!("/proc/{p}")).exists());
        tied.push(child.id());
        0
    }
}

#[cfg(not(windows))]
static TIED: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// What [`tie_to_studio`] wrote down, ended (Linux; on Windows the jobs do it themselves).
#[allow(dead_code)]
pub fn end_tied() {
    #[cfg(not(windows))]
    for p in std::mem::take(&mut *TIED.lock().unwrap_or_else(|e| e.into_inner())) {
        end_tree(p);
    }
}

/// A release Phai Studio on Windows is a windowed program, with no console of its own: what a command-line
/// mode prints goes to the console it was started from. On Linux it has its terminal already.
pub fn attach_console() {
    #[cfg(all(windows, not(debug_assertions)))]
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Git's own command line run in `dir`: whether it worked, and what it said (its errors after its output).
pub fn git(dir: &Path, args: &[&str]) -> (bool, String) {
    match Command::new("git").args(args).current_dir(dir).quiet().output() {
        Ok(o) => {
            let mut s = String::from_utf8_lossy(&o.stdout).to_string();
            let e = String::from_utf8_lossy(&o.stderr);
            if !e.trim().is_empty() {
                if !s.is_empty() && !s.ends_with('\n') {
                    s.push('\n');
                }
                s.push_str(&e);
            }
            (o.status.success(), s)
        }
        Err(e) => (false, format!("git: {e}")),
    }
}

/// Git's own command line run in `dir`, `input` given on its standard input (paths, a commit's message): whether it
/// worked, its output as it wrote it (`-z`'s NULs, Thai), and its errors apart. Git is told there is no terminal
/// (`GIT_TERMINAL_PROMPT=0`): a pull or a push that would ask for a password says so and stops, never waits. No Git
/// on this computer: said in words.
pub fn git_with(dir: &Path, args: &[&str], input: Option<&[u8]>) -> (bool, Vec<u8>, String) {
    use std::io::Write;
    let mut c = Command::new("git");
    c.args(args).current_dir(dir).env("GIT_TERMINAL_PROMPT", "0").quiet().stdout(Stdio::piped()).stderr(Stdio::piped());
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (false, vec![], phai_ui::text::t("Git is not installed on this computer.").to_string()),
        Err(e) => return (false, vec![], format!("git: {e}")),
    };
    // what goes in is written on a thread of its own: Git may answer before it has read it all
    let feed = input.map(|b| b.to_vec()).zip(child.stdin.take()).map(|(b, mut w)| std::thread::spawn(move || drop(w.write_all(&b))));
    let out = child.wait_with_output();
    if let Some(f) = feed {
        let _ = f.join();
    }
    match out {
        Ok(o) => (o.status.success(), o.stdout, String::from_utf8_lossy(&o.stderr).to_string()),
        Err(e) => (false, vec![], format!("git: {e}")),
    }
}

/// A file, a folder or a web address, opened by what the system opens it with (Windows' shell; `xdg-open`
/// on Linux). Whether it could be handed over.
pub fn open(what: &str) -> bool {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        let w = phai_ui::win::wide(what);
        let r = unsafe {
            windows::Win32::UI::Shell::ShellExecuteW(None, windows::core::w!("open"), PCWSTR(w.as_ptr()), PCWSTR::null(), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL)
        };
        // ShellExecute's answer is above 32 when it worked
        r.0 as isize > 32
    }
    #[cfg(not(windows))]
    {
        // never through a shell: the address is one argument, whatever it holds
        Command::new("xdg-open").arg(what).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
    }
}

/// The clipboard's words (phai-ui's, on every system).
#[allow(dead_code)]
pub fn clipboard_text() -> String {
    phai_ui::app::clipboard_text()
}

/// Words put on the clipboard (phai-ui's, on every system).
#[allow(dead_code)]
pub fn set_clipboard_text(text: &str) {
    phai_ui::app::set_clipboard_text(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_found_by_its_whole_name() {
        let text = "theme=2\nthai=1\nthaiish=0\n";
        assert_eq!(setting_in(text, "thai").as_deref(), Some("1"));
        assert_eq!(setting_in(text, "theme").as_deref(), Some("2"));
        assert_eq!(setting_in(text, "the"), None, "a name is not a prefix of another's");
        assert_eq!(setting_in("", "thai"), None);
    }

    #[test]
    fn settings_live_where_each_system_keeps_them() {
        use std::ffi::OsString;
        let env = |pairs: &'static [(&'static str, &'static str)]| move |n: &str| pairs.iter().find(|(k, _)| *k == n).map(|(_, v)| OsString::from(v));
        // a test's own folder first, on every system
        assert_eq!(settings_dir_with(env(&[("PHAI_SETTINGS_DIR", "/t/s"), ("APPDATA", "C:/A"), ("HOME", "/home/a")])), Some(PathBuf::from("/t/s")));
        #[cfg(windows)]
        {
            assert_eq!(settings_dir_with(env(&[("APPDATA", "C:/A")])), Some(PathBuf::from("C:/A").join("Phai Studio")));
            assert_eq!(settings_dir_with(env(&[])), None);
        }
        #[cfg(not(windows))]
        {
            assert_eq!(settings_dir_with(env(&[("XDG_CONFIG_HOME", "/x"), ("HOME", "/home/a")])), Some(PathBuf::from("/x/phai-studio")));
            assert_eq!(settings_dir_with(env(&[("XDG_CONFIG_HOME", "rel"), ("HOME", "/home/a")])), Some(PathBuf::from("/home/a/.config/phai-studio")), "a relative XDG_CONFIG_HOME is not used");
            assert_eq!(settings_dir_with(env(&[("HOME", "")])), None);
        }
    }

    #[test]
    fn a_setting_remembered_replaces_its_old_line() {
        let d = std::env::temp_dir().join(format!("phai-host-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        remember_in(&d, "a", "1");
        remember_in(&d, "b", "x=y");
        remember_in(&d, "a", "2");
        let text = std::fs::read_to_string(d.join("settings.txt")).unwrap();
        assert_eq!(setting_in(&text, "a").as_deref(), Some("2"), "the newer line replaces the older");
        assert_eq!(setting_in(&text, "b").as_deref(), Some("x=y"), "an = in the value is kept");
        assert_eq!(text.lines().count(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn git_says_why_it_could_not_run() {
        // a folder that is no repository: git answers, and its error is in what it said
        let d = std::env::temp_dir();
        let (ok, said) = git(&d, &["--version"]);
        if ok {
            assert!(said.starts_with("git version"), "{said}");
        } else {
            assert!(said.starts_with("git: "), "no git on this machine says so: {said}");
        }
    }
}
