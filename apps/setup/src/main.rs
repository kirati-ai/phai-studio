//! Phai's setup program. Its own file carries what it installs (see `phai-pack`): it reads itself,
//! asks where (`%LOCALAPPDATA%\Programs\<name>` by default - for this user, so no administrator is
//! needed), writes the files, makes Start menu and desktop shortcuts, and puts the program in
//! Windows' list of apps with an uninstaller.
//!
//! `setup.exe [/S] [/D=folder] [/NOSHORTCUTS] [/NOREG] [/NORUST] [/BUILDTOOLS]` installs (Rust too, when
//! the package carries it and the computer has none; Microsoft's Build Tools when ticked or asked
//! for); the uninstaller it leaves is
//! the same program, run as `uninstall.exe /uninstall [/S]`.
#![windows_subsystem = "windows"]

use std::path::{Path, PathBuf};

use phai_pack::Manifest;
use phai_ui::win;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry as reg;
use windows::Win32::UI::Shell::{IShellLinkW, SHGetKnownFolderPath, ShellLink, FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_ProgramFiles, FOLDERID_Programs, FOLDERID_PublicDesktop, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging as wm;

fn thai() -> bool {
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() == 0x041E }
}

/// The words, Thai on a Thai Windows.
fn tr(en: &'static str) -> &'static str {
    if !thai() {
        return en;
    }
    match en {
        "Install {0} {1}" => "ติดตั้ง {0} {1}",
        "Installing for everyone needs an administrator." => "การติดตั้งให้ทุกคนในเครื่องต้องใช้สิทธิ์ผู้ดูแลระบบ",
        "From {0}" => "จาก {0}",
        "Install to:" => "ติดตั้งที่:",
        "A shortcut in the Start menu" => "ทางลัดในเมนู Start",
        "A shortcut on the desktop" => "ทางลัดบนเดสก์ท็อป",
        "Install" => "ติดตั้ง",
        "Cancel" => "ยกเลิก",
        "Installing..." => "กำลังติดตั้ง...",
        "{0} is installed." => "ติดตั้ง {0} เรียบร้อยแล้ว",
        "Start {0} now" => "เปิด {0} เลย",
        "Finish" => "เสร็จสิ้น",
        "Setup" => "ติดตั้งโปรแกรม",
        "This setup carries nothing to install." => "ตัวติดตั้งนี้ไม่มีโปรแกรมให้ติดตั้ง",
        "Remove {0} from this computer?" => "ถอนการติดตั้ง {0} ออกจากเครื่องนี้?",
        "{0} has been removed." => "ถอนการติดตั้ง {0} แล้ว",
        "Could not install: {0}" => "ติดตั้งไม่สำเร็จ: {0}",
        "Open .{0} files ({1}) with {2}" => "เปิดไฟล์ .{0} ({1}) ด้วย {2}",
        "{0} needs {1}, which is not on this computer yet. Install {1} now?" => "{0} ต้องใช้ {1} ซึ่งเครื่องนี้ยังไม่มี ติดตั้ง {1} เลยไหม?",
        "{1} is not installed, so {0} may not work fully." => "ยังไม่ได้ติดตั้ง {1} {0} จึงอาจทำงานได้ไม่ครบ",
        "Install Rust {0} (to build programs)" => "ติดตั้ง Rust {0} (ใช้สร้างโปรแกรม)",
        "Rust is on this computer already" => "เครื่องนี้มี Rust แล้ว",
        "Microsoft C++ Build Tools (downloaded from Microsoft)" => "Microsoft C++ Build Tools (ดาวน์โหลดจาก Microsoft)",
        "Rust could not be installed: {0}" => "ติดตั้ง Rust ไม่สำเร็จ: {0}",
        "Microsoft C++ Build Tools could not be installed: {0}" => "ติดตั้ง Microsoft C++ Build Tools ไม่สำเร็จ: {0}",
        _ => en,
    }
}

/// `PHAI_SETUP_TRACE=FILE`: each step the setup takes, a line in FILE (a quiet setup has no window to
/// say where it is; tests and a person whose setup seems stuck read it).
fn trace(step: &str) {
    if let Some(f) = std::env::var_os("PHAI_SETUP_TRACE") {
        use std::io::Write;
        if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(o, "{step}");
        }
    }
}

fn fill(t: &str, args: &[&str]) -> String {
    let mut s = t.to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

/// Where its shortcuts go, named as people see it (`เบราว์เซอร์ไผ่ · Phai Browser.lnk`: the Start menu
/// shows the file's name).
fn shortcut_paths(m: &Manifest) -> (Option<PathBuf>, Option<PathBuf>) {
    shortcuts_named(m, &m.safe_shown())
}

/// The shortcuts a version before its title had (named by its name, `Phai Browser.lnk`), when they
/// are not the ones it makes now: taken away as it installs over that version, and as it goes.
fn old_shortcut_paths(m: &Manifest) -> Vec<PathBuf> {
    if m.safe_name() == m.safe_shown() {
        return Vec::new();
    }
    let (start, desk) = shortcuts_named(m, &m.safe_name());
    [start, desk].into_iter().flatten().collect()
}

fn shortcuts_named(m: &Manifest, file: &str) -> (Option<PathBuf>, Option<PathBuf>) {
    let name = format!("{file}.lnk");
    // For everyone: the Start menu and desktop every user sees.
    let (programs, desktop) = if m.all_users { (&FOLDERID_CommonPrograms, &FOLDERID_PublicDesktop) } else { (&FOLDERID_Programs, &FOLDERID_Desktop) };
    (known_folder(programs).map(|d| d.join(&name)), known_folder(desktop).map(|d| d.join(&name)))
}

/// Where the list of apps keeps it: this user's part of the registry, or the computer's.
fn root(m: &Manifest) -> reg::HKEY {
    if m.all_users {
        reg::HKEY_LOCAL_MACHINE
    } else {
        reg::HKEY_CURRENT_USER
    }
}

/// Whether this program runs as an administrator.
fn elevated() -> bool {
    unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }
}

/// For everyone, and not an administrator yet: run again asking Windows for one (its own
/// prompt, answered by the person). True when this one should stop.
fn elevate(me: &Path, args: &[String]) -> bool {
    let params: Vec<String> = args.iter().skip(1).map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect();
    let r = unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, &HSTRING::from("runas"), &HSTRING::from(me.as_os_str()), &HSTRING::from(params.join(" ")), PCWSTR::null(), wm::SW_SHOWNORMAL) };
    r.0 as isize > 32
}

fn make_shortcut(at: &Path, target: &Path, dir: &Path, about: &str) -> Result<(), String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        link.SetPath(&HSTRING::from(target.as_os_str())).map_err(|e| e.to_string())?;
        link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str())).map_err(|e| e.to_string())?;
        link.SetDescription(&HSTRING::from(about)).map_err(|e| e.to_string())?;
        let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        file.Save(&HSTRING::from(at.as_os_str()), true).map_err(|e| e.to_string())
    }
}

fn uninstall_key(m: &Manifest) -> String {
    format!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Phai-{}", m.safe_name())
}

fn set_str(key: reg::HKEY, name: &str, value: &str) {
    let v: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2) };
    unsafe {
        let _ = reg::RegSetValueExW(key, &HSTRING::from(name), None, reg::REG_SZ, Some(bytes));
    }
}

fn set_dword(key: reg::HKEY, name: &str, value: u32) {
    unsafe {
        let _ = reg::RegSetValueExW(key, &HSTRING::from(name), None, reg::REG_DWORD, Some(&value.to_le_bytes()));
    }
}

/// The program in Windows' list of apps, removed by its uninstaller.
fn register(m: &Manifest, dir: &Path, size: u64) -> Result<(), String> {
    let mut key = reg::HKEY::default();
    let r = unsafe { reg::RegCreateKeyExW(root(m), &HSTRING::from(uninstall_key(m)), None, PCWSTR::null(), reg::REG_OPTION_NON_VOLATILE, reg::KEY_WRITE, None, &mut key, None) };
    if r.is_err() {
        return Err(format!("registry: {r:?}"));
    }
    let uninstall = dir.join("uninstall.exe");
    set_str(key, "DisplayName", m.shown());
    set_str(key, "DisplayVersion", &m.version);
    set_str(key, "Publisher", &m.publisher);
    set_str(key, "InstallLocation", &dir.to_string_lossy());
    set_str(key, "DisplayIcon", &dir.join(&m.exe).to_string_lossy());
    set_str(key, "UninstallString", &format!("\"{}\" /uninstall", uninstall.display()));
    set_str(key, "QuietUninstallString", &format!("\"{}\" /uninstall /S", uninstall.display()));
    set_dword(key, "EstimatedSize", (size / 1024) as u32);
    set_dword(key, "NoModify", 1);
    set_dword(key, "NoRepair", 1);
    unsafe {
        let _ = reg::RegCloseKey(key);
    }
    Ok(())
}

/// Where Windows keeps the kinds of file: this user's `Software\Classes` (or the computer's, for
/// everyone - the same root as the list of apps).
const CLASSES: &str = "Software\\Classes";

fn create_key(root: reg::HKEY, path: &str) -> Option<reg::HKEY> {
    let mut key = reg::HKEY::default();
    let r = unsafe { reg::RegCreateKeyExW(root, &HSTRING::from(path), None, PCWSTR::null(), reg::REG_OPTION_NON_VOLATILE, reg::KEY_WRITE, None, &mut key, None) };
    r.is_ok().then_some(key)
}

fn close(key: reg::HKEY) {
    unsafe {
        let _ = reg::RegCloseKey(key);
    }
}

/// The words of `name` under `path` (`""` the key's default), when it has some.
fn get_str(root: reg::HKEY, path: &str, name: &str) -> Option<String> {
    let mut buf = vec![0u16; 512];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { reg::RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), reg::RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) };
    if r.is_err() {
        return None;
    }
    let n = (len as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..n.min(buf.len())]))
}

/// Explorer told the kinds of file changed: their icons drawn again.
fn associations_changed() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// The program's kinds of file in `classes` under `root`: each kind (its ProgID) named, with its
/// icon and its open command; each extension that kind's - unless another program already has it -
/// and the kind in its Open with list either way.
fn register_file_types(root: reg::HKEY, classes: &str, m: &Manifest, dir: &Path) {
    let exe = dir.join(&m.exe);
    for t in &m.file_types {
        if t.ext.is_empty() || t.prog_id.is_empty() {
            continue;
        }
        let kind = format!("{classes}\\{}", t.prog_id);
        if let Some(k) = create_key(root, &kind) {
            set_str(k, "", &t.description);
            close(k);
        }
        if let Some(k) = create_key(root, &format!("{kind}\\DefaultIcon")) {
            set_str(k, "", &format!("{},0", dir.join(t.icon.replace('/', "\\")).display()));
            close(k);
        }
        if let Some(k) = create_key(root, &format!("{kind}\\shell\\open\\command")) {
            set_str(k, "", &format!("\"{}\" \"%1\"", exe.display()));
            close(k);
        }
        let ext = format!("{classes}\\.{}", t.ext);
        let theirs = get_str(root, &ext, "").filter(|v| !v.is_empty() && *v != t.prog_id);
        if let Some(k) = create_key(root, &ext) {
            if theirs.is_none() {
                set_str(k, "", &t.prog_id);
            }
            close(k);
        }
        if let Some(k) = create_key(root, &format!("{ext}\\OpenWithProgids")) {
            set_str(k, &t.prog_id, "");
            close(k);
        }
    }
    if !m.file_types.is_empty() {
        associations_changed();
    }
}

/// What [`register_file_types`] wrote taken away: the kinds, the extensions' pointers to them, and
/// an extension's key when nothing else is left in it - another program's say over it stays.
fn unregister_file_types(root: reg::HKEY, classes: &str, m: &Manifest) {
    for t in &m.file_types {
        if t.ext.is_empty() || t.prog_id.is_empty() {
            continue;
        }
        let ext = format!("{classes}\\.{}", t.ext);
        unsafe {
            if get_str(root, &ext, "").as_deref() == Some(t.prog_id.as_str()) {
                let _ = reg::RegDeleteKeyValueW(root, &HSTRING::from(ext.as_str()), PCWSTR::null());
            }
            let _ = reg::RegDeleteKeyValueW(root, &HSTRING::from(format!("{ext}\\OpenWithProgids")), &HSTRING::from(t.prog_id.as_str()));
        }
        for path in [format!("{ext}\\OpenWithProgids"), ext.clone()] {
            if key_is_empty(root, &path) {
                unsafe {
                    let _ = reg::RegDeleteKeyW(root, &HSTRING::from(path.as_str()));
                }
            }
        }
        unsafe {
            let _ = reg::RegDeleteTreeW(root, &HSTRING::from(format!("{classes}\\{}", t.prog_id)));
            let _ = reg::RegDeleteKeyW(root, &HSTRING::from(format!("{classes}\\{}", t.prog_id)));
        }
    }
    if !m.file_types.is_empty() {
        associations_changed();
    }
}

/// A browser's Windows name and its ProgID for web pages and addresses: `Phai Browser`,
/// `PhaiBrowserHTML`.
fn browser_names(m: &Manifest) -> (String, String) {
    let name = m.safe_name();
    let id: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    (name, format!("{id}HTML"))
}

/// A web browser registered with Windows, as Microsoft's "Registering Programs with Client Types"
/// and Default Programs describe it: `software`\Clients\StartMenuInternet\NAME (its icon, its
/// command, its Capabilities: http, https, .htm, .html), `software`\RegisteredApplications, and
/// the ProgID for pages and addresses in `classes`. Settings > Default apps then offers it; it
/// takes nothing away from the browser the person has chosen.
fn register_browser(root: reg::HKEY, software: &str, classes: &str, m: &Manifest, dir: &Path, chosen: &[String]) {
    let (name, prog_id) = browser_names(m);
    let exe = dir.join(&m.exe);
    let icon = format!("{},0", exe.display());
    let client = format!("{software}\\Clients\\StartMenuInternet\\{name}");
    let put = |path: &str, values: &[(&str, &str)]| {
        if let Some(k) = create_key(root, path) {
            for (n, v) in values {
                set_str(k, n, v);
            }
            close(k);
        }
    };
    put(&client, &[("", m.shown())]);
    put(&format!("{client}\\DefaultIcon"), &[("", &icon)]);
    put(&format!("{client}\\shell\\open\\command"), &[("", &format!("\"{}\"", exe.display()))]);
    let caps = format!("{client}\\Capabilities");
    put(&caps, &[("ApplicationName", m.shown()), ("ApplicationDescription", m.shown()), ("ApplicationIcon", &icon)]);
    put(&format!("{caps}\\URLAssociations"), &[("http", &prog_id), ("https", &prog_id)]);
    put(&format!("{caps}\\FileAssociations"), &[(".htm", &prog_id), (".html", &prog_id)]);
    // the kinds the person chose in the setup: offered in Default apps and in "Open with"
    for ext in chosen {
        put(&format!("{caps}\\FileAssociations"), &[(&format!(".{ext}"), &prog_id)]);
        put(&format!("{classes}\\.{ext}\\OpenWithProgids"), &[(&prog_id, "")]);
    }
    put(&format!("{caps}\\StartMenu"), &[("StartMenuInternet", &name)]);
    put(&format!("{software}\\RegisteredApplications"), &[(&name, &caps)]);
    let kind = format!("{classes}\\{prog_id}");
    put(&kind, &[("", &format!("{} HTML Document", m.shown())), ("URL Protocol", "")]);
    put(&format!("{kind}\\DefaultIcon"), &[("", &icon)]);
    put(&format!("{kind}\\shell\\open\\command"), &[("", &format!("\"{}\" \"%1\"", exe.display()))]);
    associations_changed();
}

/// What [`register_browser`] wrote taken away.
fn unregister_browser(root: reg::HKEY, software: &str, classes: &str, m: &Manifest) {
    let (name, prog_id) = browser_names(m);
    unsafe {
        for o in &m.opens {
            let _ = reg::RegDeleteKeyValueW(root, &HSTRING::from(format!("{classes}\\.{}\\OpenWithProgids", o.ext)), &HSTRING::from(prog_id.as_str()));
        }
        let _ = reg::RegDeleteTreeW(root, &HSTRING::from(format!("{software}\\Clients\\StartMenuInternet\\{name}")));
        let _ = reg::RegDeleteKeyW(root, &HSTRING::from(format!("{software}\\Clients\\StartMenuInternet\\{name}")));
        let _ = reg::RegDeleteKeyValueW(root, &HSTRING::from(format!("{software}\\RegisteredApplications")), &HSTRING::from(name.as_str()));
        let _ = reg::RegDeleteTreeW(root, &HSTRING::from(format!("{classes}\\{prog_id}")));
        let _ = reg::RegDeleteKeyW(root, &HSTRING::from(format!("{classes}\\{prog_id}")));
    }
    associations_changed();
}

/// Whether the key at `path` has nothing in it: no values (its default unset), no keys under it.
fn key_is_empty(root: reg::HKEY, path: &str) -> bool {
    let mut key = reg::HKEY::default();
    if unsafe { reg::RegOpenKeyExW(root, &HSTRING::from(path), None, reg::KEY_READ, &mut key) }.is_err() {
        return false;
    }
    let (mut subkeys, mut values) = (0u32, 0u32);
    let r = unsafe { reg::RegQueryInfoKeyW(key, None, None, None, Some(&mut subkeys), None, None, Some(&mut values), None, None, None, None) };
    close(key);
    r.is_ok() && subkeys == 0 && values == 0
}

struct Options {
    dir: PathBuf,
    start_menu: bool,
    desktop: bool,
    registry: bool,
    /// The kinds of file (`m.opens`) the person chose to open with the program.
    opens: Vec<String>,
    /// Install Rust first (`m.rust`): rustup-init fetched from rust-lang.org and run.
    rust: bool,
    /// Fetch and run Microsoft's Build Tools installer (the C++ linker Rust on Windows needs).
    build_tools: bool,
}

/// Whether cargo is on this computer: on PATH, in `CARGO_HOME\bin`, or in `~\.cargo\bin` (rustup's).
fn has_rust() -> bool {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend(std::env::var_os("CARGO_HOME").map(|c| PathBuf::from(c).join("bin")));
    dirs.extend(std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".cargo").join("bin")));
    dirs.iter().any(|d| d.join("cargo.exe").is_file())
}

/// Whether Microsoft's linker for x64 is here: vswhere asked first, then the usual places.
fn has_linker() -> bool {
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    if let Ok(o) = hidden(&mut std::process::Command::new(phai_pack::rust::vswhere_path(&pf86))).args(phai_pack::rust::vswhere_args()).output() {
        if String::from_utf8_lossy(&o.stdout).lines().map(str::trim).filter(|l| !l.is_empty()).any(|l| phai_pack::rust::installation_has_linker(Path::new(l))) {
            return true;
        }
    }
    let pf: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    !phai_pack::rust::known_linkers(&pf).is_empty()
}

/// A console program run with no window of its own.
fn hidden(c: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}

/// The programs run to fetch and install Microsoft's Build Tools: Windows' own curl (in System32
/// since Windows 10 1803) fetches Microsoft's installer from Microsoft into `temp`, then it runs
/// with only the C++ tools Rust needs (`phai_pack::rust::build_tools_args`).
fn build_tools_steps(temp: &Path) -> Vec<(PathBuf, Vec<String>)> {
    let file = temp.join("vs_BuildTools.exe");
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    vec![
        (system.join("System32").join("curl.exe"), vec!["-L".into(), "--fail".into(), "-o".into(), file.display().to_string(), phai_pack::rust::BUILD_TOOLS_URL.into()]),
        (file, phai_pack::rust::build_tools_args().iter().map(|s| s.to_string()).collect()),
    ]
}

/// The steps that install Rust: Windows' own curl fetches rustup-init and the SHA-256 beside it from
/// rust-lang.org into `temp`; rustup-init runs (minimal profile, `version`) only after its SHA-256 is
/// the one said ([`run_rustup_init`] checks between the two).
fn rustup_steps(temp: &Path, version: &str) -> (PathBuf, Vec<(PathBuf, Vec<String>)>, Vec<String>) {
    let init = temp.join("rustup-init.exe");
    let curl = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32").join("curl.exe");
    let url = phai_pack::rust::RUSTUP_INIT_URL;
    let fetch = |to: &Path, from: String| (curl.clone(), vec!["-L".into(), "--fail".into(), "--proto".into(), "=https".into(), "-o".into(), to.display().to_string(), from]);
    (init.clone(), vec![fetch(&init, url.into()), fetch(&temp.join("rustup-init.exe.sha256"), format!("{url}.sha256"))], phai_pack::rust::rustup_init_args(version))
}

/// A file's SHA-256 (small letters), by Windows' own certutil.
fn sha256_of(file: &Path) -> Option<String> {
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let o = hidden(&mut std::process::Command::new(system.join("System32").join("certutil.exe"))).arg("-hashfile").arg(file).arg("SHA256").output().ok()?;
    certutil_hash(&String::from_utf8_lossy(&o.stdout))
}

/// The hash in certutil's words: the line of 64 hex digits (older Windows put spaces between pairs).
fn certutil_hash(said: &str) -> Option<String> {
    said.lines().map(|l| l.replace(' ', "")).find(|l| l.len() == 64 && l.chars().all(|c| c.is_ascii_hexdigit())).map(|l| l.to_ascii_lowercase())
}

/// Rust installed first: rustup-init fetched from rust-lang.org, its SHA-256 checked, run for
/// `version`; its console shown unless `quiet`. Nothing of it is kept.
fn run_rustup_init(version: &str, quiet: bool) -> Result<(), String> {
    let temp = std::env::temp_dir().join(format!("phai-rustup-{}", std::process::id()));
    std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let result = (|| {
        let (init, fetches, args) = rustup_steps(&temp, version);
        for (program, a) in fetches {
            let st = hidden(&mut std::process::Command::new(&program)).args(&a).status().map_err(|e| format!("{}: {e}", program.display()))?;
            if !st.success() {
                return Err(format!("{} {}: {st}", program.display(), a.last().map(String::as_str).unwrap_or("")));
            }
        }
        let said = std::fs::read_to_string(temp.join("rustup-init.exe.sha256")).ok().and_then(|t| phai_pack::rust::sha256_said(&t));
        let have = sha256_of(&init);
        if said.is_none() || said != have {
            return Err(format!("rustup-init.exe: SHA-256 {} is not the one rust-lang.org says ({})", have.unwrap_or_default(), said.unwrap_or_default()));
        }
        let mut c = std::process::Command::new(&init);
        c.args(&args);
        if quiet {
            hidden(&mut c);
        }
        let st = c.status().map_err(|e| format!("{}: {e}", init.display()))?;
        if st.success() { Ok(()) } else { Err(format!("rustup-init: {st}")) }
    })();
    let _ = std::fs::remove_dir_all(&temp);
    result
}

/// Microsoft's Build Tools fetched and run ([`build_tools_steps`]); the installer is taken away after.
fn run_build_tools(quiet: bool) -> Result<(), String> {
    let temp = std::env::temp_dir().join(format!("phai-buildtools-{}", std::process::id()));
    std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let mut result = Ok(());
    for (i, (program, args)) in build_tools_steps(&temp).into_iter().enumerate() {
        let mut c = std::process::Command::new(&program);
        c.args(&args);
        if quiet || i == 0 {
            hidden(&mut c);
        }
        match c.status() {
            Ok(s) if s.success() => {}
            Ok(s) => {
                result = Err(format!("{}: {s}", program.display()));
                break;
            }
            Err(e) => {
                result = Err(format!("{}: {e}", program.display()));
                break;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&temp);
    result
}

/// Whether a packed file is written: what the setup runs (`needs/`) never.
fn writes(path: &str) -> bool {
    !path.starts_with("needs/")
}

/// Whether need `n` is on the computer: one of the files it looks for is there.
fn has(n: &phai_pack::Need) -> bool {
    n.look.iter().any(|p| Path::new(&phai_pack::expand(p)).is_file())
}

/// What the program needs first and is missing (Phai Web Runtime): each one's own setup, packed
/// beside the program's files, run and waited for - asked first unless `quiet` (then run quietly
/// too). What is still missing afterwards is said, and the program installed all the same.
fn install_needs(m: &Manifest, me: &[u8], quiet: bool, owner: Option<HWND>) {
    for n in m.needs.iter().filter(|n| !has(n)) {
        let mut found = None;
        let _ = phai_pack::each_file(me, |p, d| {
            if p == n.setup {
                found = Some(d);
                return Ok(false);
            }
            Ok(true)
        });
        let Some(data) = found else { continue };
        if !quiet && win::message(owner, &fill(tr("{0} needs {1}, which is not on this computer yet. Install {1} now?"), &[m.shown(), &n.name]), tr("Setup"), wm::MB_YESNO | wm::MB_ICONQUESTION) != wm::IDYES {
            continue;
        }
        let file = std::env::temp_dir().join(format!("phai-need-{}-{}", std::process::id(), n.setup.rsplit('/').next().unwrap_or("setup.exe")));
        if std::fs::write(&file, &data).is_ok() {
            let mut c = std::process::Command::new(&file);
            if quiet {
                c.arg("/S");
            }
            let _ = c.status();
            let _ = std::fs::remove_file(&file);
        }
        if !has(n) && !quiet {
            win::message(owner, &fill(tr("{1} is not installed, so {0} may not work fully."), &[m.shown(), &n.name]), tr("Setup"), wm::MB_ICONWARNING);
        }
    }
}

/// Everything installed: Rust first when chosen (rustup-init from rust-lang.org), then files (unpacked
/// one at a time), the uninstaller, shortcuts, the entry in the list of apps, and Microsoft's Build
/// Tools when chosen (each said when it fails; the program is installed all the same).
fn install(me: &[u8], m: &Manifest, o: &Options, quiet: bool) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    if o.rust && !m.rust.is_empty() {
        if let Err(e) = run_rustup_init(&m.rust, quiet) {
            warnings.push(fill(tr("Rust could not be installed: {0}"), &[&e]));
        }
    }
    std::fs::create_dir_all(&o.dir).map_err(|e| format!("{}: {e}", o.dir.display()))?;
    let mut size = 0u64;
    let mut written: Vec<String> = Vec::new();
    let unpacked = phai_pack::each_file(me, |path, data| {
        if !writes(path) {
            return Ok(true);
        }
        let at = o.dir.join(path.replace('/', "\\"));
        if let Some(p) = at.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::write(&at, &data).map_err(|e| format!("{}: {e}", at.display()))?;
        size += data.len() as u64;
        written.push(path.to_string());
        Ok(true)
    });
    unpacked?;
    // The uninstaller: this program again, with only the list of what to take away.
    let mut listed = m.clone();
    listed.files = written.clone();
    for x in &mut listed.opens {
        x.on = o.opens.contains(&x.ext);
    }
    let uninstaller = phai_pack::pack(phai_pack::strip(me), &listed, &[]);
    std::fs::write(o.dir.join("uninstall.exe"), &uninstaller).map_err(|e| e.to_string())?;
    let exe = o.dir.join(&m.exe);
    let (start, desk) = shortcut_paths(m);
    for old in old_shortcut_paths(m) {
        let _ = std::fs::remove_file(old);
    }
    // a part other programs use: nothing to start, so no shortcuts
    if o.start_menu && !m.component {
        if let Some(p) = start {
            make_shortcut(&p, &exe, &o.dir, m.shown())?;
        }
    }
    if o.desktop && !m.component {
        if let Some(p) = desk {
            make_shortcut(&p, &exe, &o.dir, m.shown())?;
        }
    }
    if o.registry {
        register(m, &o.dir, size + uninstaller.len() as u64)?;
        register_file_types(root(m), CLASSES, m, &o.dir);
        if m.browser {
            register_browser(root(m), "Software", CLASSES, m, &o.dir, &o.opens);
        }
    }
    if o.build_tools {
        if let Err(e) = run_build_tools(quiet) {
            warnings.push(fill(tr("Microsoft C++ Build Tools could not be installed: {0}"), &[&e]));
        }
    }
    Ok(warnings)
}

/// The uninstaller's work: run from a copy of itself in TEMP, so the folder can go too.
/// Whether the copy in `dir` is the one Windows' entry names (`InstallLocation`): no entry, or one
/// that names no folder, is this one's to take away as before.
fn registered_here(location: Option<&str>, dir: &Path) -> bool {
    let norm = |p: &str| p.trim().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    match location {
        Some(l) if !l.trim().is_empty() => norm(l) == norm(&dir.to_string_lossy()),
        _ => true,
    }
}

fn uninstall(m: &Manifest, dir: &Path, quiet: bool, wait_for: Option<u32>) {
    if let Some(pid) = wait_for {
        // The copy waits for the uninstaller in the folder to end.
        unsafe {
            if let Ok(p) = windows::Win32::System::Threading::OpenProcess(windows::Win32::System::Threading::PROCESS_SYNCHRONIZE, false, pid) {
                windows::Win32::System::Threading::WaitForSingleObject(p, 10_000);
                let _ = windows::Win32::Foundation::CloseHandle(p);
            }
        }
    }
    trace(&format!("uninstall: {} files from {}", m.files.len(), dir.display()));
    for f in &m.files {
        let _ = std::fs::remove_file(dir.join(f.replace('/', "\\")));
    }
    let _ = std::fs::remove_file(dir.join("uninstall.exe"));
    trace("uninstall: files removed");
    // Folders left empty go; anything the person put there stays.
    let mut dirs: Vec<PathBuf> = Vec::new();
    for f in &m.files {
        // every folder up to the install folder (rust\lib\rustlib\<host>\lib: its parents hold no file)
        let mut d = dir.join(f.replace('/', "\\")).parent().map(Path::to_path_buf);
        while let Some(x) = d.filter(|x| x.starts_with(dir) && x != dir) {
            if !dirs.contains(&x) {
                dirs.push(x.clone());
            }
            d = x.parent().map(Path::to_path_buf);
        }
    }
    dirs.push(dir.to_path_buf());
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = std::fs::remove_dir(d);
    }
    trace("uninstall: folders removed");
    // Windows' entry, the shortcuts and the file types are named by the program, not by its folder: a
    // second copy (a test, a portable one, /NOREG) going leaves the copy Windows knows registered.
    let registered = get_str(root(m), &uninstall_key(m), "InstallLocation");
    if !registered_here(registered.as_deref(), dir) {
        trace("uninstall: Windows knows another copy; its entry, shortcuts and file types stay");
        if !quiet {
            win::message(None, &fill(tr("{0} has been removed."), &[m.shown()]), tr("Setup"), wm::MB_ICONINFORMATION);
        }
        return;
    }
    let (start, desk) = shortcut_paths(m);
    for p in [start, desk].into_iter().flatten().chain(old_shortcut_paths(m)) {
        let _ = std::fs::remove_file(p);
    }
    trace("uninstall: shortcuts removed");
    unsafe {
        let _ = reg::RegDeleteTreeW(root(m), &HSTRING::from(uninstall_key(m)));
    }
    unregister_file_types(root(m), CLASSES, m);
    trace("uninstall: registry done");
    if m.browser {
        unregister_browser(root(m), "Software", CLASSES, m);
    }
    if !quiet {
        win::message(None, &fill(tr("{0} has been removed."), &[m.shown()]), tr("Setup"), wm::MB_ICONINFORMATION);
    }
}

// --- the window ------------------------------------------------------------------------------

const ID_DIR: i32 = 10;
const ID_START: i32 = 11;
const ID_DESK: i32 = 12;
const ID_RUN: i32 = 13;
const ID_RUST: i32 = 14;
const ID_TOOLS: i32 = 15;
const ID_OK: i32 = 1;
const ID_CANCEL: i32 = 2;

struct Wizard {
    me: Vec<u8>,
    m: Manifest,
    title: HWND,
    from: HWND,
    label: HWND,
    dir: HWND,
    start: HWND,
    desk: HWND,
    run: HWND,
    /// Install Rust first: ticked when the computer has no cargo (shown when the package names a Rust).
    rust: HWND,
    /// Microsoft's Build Tools: shown and ticked when the linker is missing.
    tools: HWND,
    /// How many of the two Rust rows are shown (the rows below move down by as many).
    rust_rows: i32,
    /// What was offered for Rust as the window opened.
    offer: phai_pack::rust::Offer,
    /// Which of the two rows are shown.
    rust_shown: bool,
    tools_shown: bool,
    /// A box for each kind of file the program can open (`m.opens`).
    opens: Vec<HWND>,
    ok: HWND,
    cancel: HWND,
    installed: bool,
    done: bool,
    /// The program's own icon, large beside the title (the setup carries it as its icon 1).
    icon: Option<wm::HICON>,
}

/// The size the program's icon is drawn on the page, in design pixels.
const ICON: i32 = 48;

fn layout(h: HWND) {
    let Some(s) = (unsafe { win::state::<Wizard>(h) }) else { return };
    let mut r = windows::Win32::Foundation::RECT::default();
    unsafe {
        let _ = wm::GetClientRect(h, &mut r);
    }
    let px = |v| win::px(h, v);
    let (m, row) = (px(16), px(24));
    // Everything in a column beside the icon.
    let x = if s.icon.is_some() { m + px(ICON + 16) } else { m };
    let w = r.right - x - m;
    win::move_to(s.title, x, m, w, px(32));
    win::move_to(s.from, x, m + px(36), w, row);
    // No publisher: the rest moves up into its line.
    let y = m + if s.m.publisher.is_empty() { px(60) } else { px(80) };
    win::move_to(s.label, x, y, w, row);
    win::move_to(s.dir, x, y + px(26), w, row);
    win::move_to(s.start, x, y + px(66), w, row);
    win::move_to(s.desk, x, y + px(94), w, row);
    win::move_to(s.run, x, y + px(66), w, row);
    // Rust's rows under the shortcuts, those shown only
    let mut ry = y + px(122);
    for (b, shown) in [(s.rust, s.rust_shown), (s.tools, s.tools_shown)] {
        if shown {
            win::move_to(b, x, ry, w, row);
            ry += px(28);
        }
    }
    for (i, b) in s.opens.iter().enumerate() {
        win::move_to(*b, x, y + px(128) + px(28) * s.rust_rows + px(26) * i as i32, w, row);
    }
    let (bw, bh) = (px(90), px(28));
    win::move_to(s.cancel, r.right - m - bw, r.bottom - m - bh, bw, bh);
    win::move_to(s.ok, r.right - m - bw * 2 - px(8), r.bottom - m - bh, bw, bh);
}

extern "system" fn proc_(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(s) = (unsafe { win::state::<Wizard>(h) }) else { return win::def(h, msg, w, l) };
    match msg {
        wm::WM_SIZE => {
            layout(h);
            LRESULT(0)
        }
        wm::WM_PAINT => {
            use windows::Win32::Graphics::Gdi;
            let mut ps = Gdi::PAINTSTRUCT::default();
            unsafe {
                let dc = Gdi::BeginPaint(h, &mut ps);
                if let Some(icon) = s.icon {
                    let (m, size) = (win::px(h, 16), win::px(h, ICON));
                    let _ = wm::DrawIconEx(dc, m, m, icon, size, size, 0, None, wm::DI_NORMAL);
                }
                let _ = Gdi::EndPaint(h, &ps);
            }
            LRESULT(0)
        }
        wm::WM_COMMAND => {
            match win::loword(w.0) as i32 {
                ID_OK if s.installed => {
                    if win::is_checked(s.run) && !s.m.component {
                        let dir = PathBuf::from(win::text_of(s.dir));
                        let _ = std::process::Command::new(dir.join(&s.m.exe)).current_dir(&dir).spawn();
                    }
                    s.done = true;
                }
                ID_OK => {
                    let opens = s.m.opens.iter().zip(&s.opens).filter(|(_, b)| win::is_checked(**b)).map(|(o, _)| o.ext.clone()).collect();
                    let rust = s.offer.rust && win::is_checked(s.rust);
                    let build_tools = s.tools_shown && win::is_checked(s.tools);
                    let o = Options { dir: PathBuf::from(win::text_of(s.dir).trim()), start_menu: win::is_checked(s.start), desktop: win::is_checked(s.desk), registry: true, opens, rust, build_tools };
                    let chose_any = !o.opens.is_empty();
                    win::set_text(s.title, tr("Installing..."));
                    win::enable(s.ok, false);
                    install_needs(&s.m, &s.me, false, Some(h));
                    match install(&s.me, &s.m, &o, false) {
                        Ok(warnings) => {
                            for w in &warnings {
                                win::message(Some(h), w, tr("Setup"), wm::MB_ICONWARNING);
                            }
                            s.installed = true;
                            win::set_text(s.title, &fill(tr("{0} is installed."), &[s.m.shown()]));
                            for c in [s.label, s.dir, s.start, s.desk, s.cancel, s.rust, s.tools].into_iter().chain(s.opens.iter().copied()) {
                                win::show(c, false);
                            }
                            // kinds of file chosen: Windows' own page to confirm them (a program may
                            // not make itself the default; the person does, there)
                            if chose_any && s.m.browser {
                                let (name, _) = browser_names(&s.m);
                                let _ = std::process::Command::new("explorer.exe").arg(format!("ms-settings:defaultapps?registeredAppUser={}", name.replace(' ', "%20"))).spawn();
                            }
                            win::show(s.run, !s.m.component);
                            win::set_text(s.ok, tr("Finish"));
                            win::enable(s.ok, true);
                        }
                        Err(e) => {
                            win::enable(s.ok, true);
                            win::set_text(s.title, &fill(tr("Install {0} {1}"), &[s.m.shown(), &s.m.version]));
                            win::message(Some(h), &fill(tr("Could not install: {0}"), &[&e]), tr("Setup"), wm::MB_ICONWARNING);
                        }
                    }
                }
                ID_CANCEL => s.done = true,
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_CLOSE => {
            s.done = true;
            LRESULT(0)
        }
        _ => win::def(h, msg, w, l),
    }
}

fn wizard(me: Vec<u8>, m: Manifest, dir: PathBuf) {
    win::init();
    let class = win::register("PhaiSetup", Some(proc_), phai_ui::icon::app_icon(32));
    let caption = HSTRING::from(fill(tr("Install {0} {1}"), &[m.shown(), &m.version]));
    unsafe {
        let h = wm::CreateWindowExW(Default::default(), PCWSTR(class.as_ptr()), &caption, wm::WS_OVERLAPPED | wm::WS_CAPTION | wm::WS_SYSMENU | wm::WS_MINIMIZEBOX, wm::CW_USEDEFAULT, wm::CW_USEDEFAULT, 100, 100, None, None, Some(win::instance()), None).unwrap_or_default();
        let font = win::font(h, 0, false);
        let big = win::font(h, 14, false);
        let title = win::label(h, &fill(tr("Install {0} {1}"), &[m.shown(), &m.version]), 0, big);
        let from = win::label(h, &if m.publisher.is_empty() { String::new() } else { fill(tr("From {0}"), &[&m.publisher]) }, 0, font);
        let label = win::label(h, tr("Install to:"), 0, font);
        let dir_box = win::edit(h, &dir.to_string_lossy(), ID_DIR, font, false);
        let start = win::checkbox(h, tr("A shortcut in the Start menu"), ID_START, font, !m.component);
        let desk = win::checkbox(h, tr("A shortcut on the desktop"), ID_DESK, font, m.desktop && !m.component);
        // a part other programs use: no shortcuts to choose
        if m.component {
            win::show(start, false);
            win::show(desk, false);
        }
        let run = win::checkbox(h, &fill(tr("Start {0} now"), &[m.shown()]), ID_RUN, font, true);
        win::show(run, false);
        // each kind of file the program can open: the person ticks those to open with it
        let opens: Vec<HWND> = m.opens.iter().enumerate().map(|(i, o)| win::checkbox(h, &fill(tr("Open .{0} files ({1}) with {2}"), &[&o.ext, &o.description, m.shown()]), 100 + i as i32, font, o.on)).collect();
        // Rust: what is on the computer decides what is ticked (phai_pack::rust::offer)
        let offer = phai_pack::rust::offer(has_rust(), has_linker());
        let rust_shown = !m.rust.is_empty();
        let tools_shown = rust_shown && offer.build_tools;
        let rust_words = if !offer.rust { tr("Rust is on this computer already").to_string() } else { fill(tr("Install Rust {0} (to build programs)"), &[&m.rust]) };
        let rust = win::checkbox(h, &rust_words, ID_RUST, font, offer.rust);
        win::show(rust, rust_shown);
        win::enable(rust, offer.rust);
        let tools = win::checkbox(h, tr("Microsoft C++ Build Tools (downloaded from Microsoft)"), ID_TOOLS, font, offer.build_tools);
        win::show(tools, tools_shown);
        let rust_rows = rust_shown as i32 + tools_shown as i32;
        let extra = 26 * opens.len() as i32 + if opens.is_empty() { 0 } else { 8 } + 28 * rust_rows;
        let ok = win::button(h, tr("Install"), ID_OK, font, true);
        let cancel = win::button(h, tr("Cancel"), ID_CANCEL, font, false);
        win::set_state(h, Box::new(Wizard { me, m, title, from, label, dir: dir_box, start, desk, run, rust, tools, rust_rows, offer, rust_shown, tools_shown, opens, ok, cancel, installed: false, done: false, icon: phai_ui::icon::app_icon(win::px(h, ICON)) }));
        let mut r = windows::Win32::Foundation::RECT { left: 0, top: 0, right: win::px(h, 584), bottom: win::px(h, 300 + extra) };
        let _ = wm::AdjustWindowRect(&mut r, wm::WS_OVERLAPPED | wm::WS_CAPTION | wm::WS_SYSMENU, false);
        let (w, hh) = (r.right - r.left, r.bottom - r.top);
        let (sw, sh) = (wm::GetSystemMetrics(wm::SM_CXSCREEN), wm::GetSystemMetrics(wm::SM_CYSCREEN));
        let _ = wm::SetWindowPos(h, None, (sw - w) / 2, (sh - hh) / 2, w, hh, wm::SWP_NOZORDER);
        win::theme_frame(h);
        win::show_top(h);
        // `PHAI_SHOT=out.png`: photographed, then ends - no keys or mouse taken.
        if std::env::var_os("PHAI_SHOT").is_some() {
            win::run_loop(Some(h));
            return;
        }
        let mut msg = wm::MSG::default();
        while win::state::<Wizard>(h).is_some_and(|s| !s.done) && wm::GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !wm::IsDialogMessageW(h, &msg).as_bool() {
                let _ = wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
            }
        }
    }
}

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let args: Vec<String> = std::env::args().collect();
    let flag = |f: &str| args.iter().any(|a| a.eq_ignore_ascii_case(f));
    let quiet = flag("/S");
    let Ok(me_path) = std::env::current_exe() else { return };
    let me = std::fs::read(&me_path).unwrap_or_default();
    let uninstalling = flag("/uninstall");
    trace(&format!("start: {} bytes, {args:?}", me.len()));
    let m = match phai_pack::each_file(&me, |_, _| Ok(false)) {
        Ok(x) => x,
        Err(_) => {
            if !quiet {
                win::message(None, tr("This setup carries nothing to install."), tr("Setup"), wm::MB_ICONWARNING);
            }
            return;
        }
    };
    trace(&format!("manifest: {} ({} files)", m.name, m.files.len()));
    // For everyone: an administrator is needed - asked for once, by Windows, before anything.
    if m.all_users && !elevated() && std::env::var_os("PHAI_SETUP_NO_ELEVATE").is_none() {
        if elevate(&me_path, &args) {
            return;
        }
        if !quiet {
            win::message(None, tr("Installing for everyone needs an administrator."), tr("Setup"), wm::MB_ICONWARNING);
        }
        return;
    }
    if uninstalling {
        // From the program's folder: a copy in TEMP does the work, so the folder can go too.
        let dir_arg = args.iter().position(|a| a.eq_ignore_ascii_case("/uninstall")).and_then(|i| args.get(i + 1)).filter(|a| !a.starts_with('/')).map(PathBuf::from);
        match dir_arg {
            Some(dir) => {
                let wait = args.iter().find_map(|a| a.strip_prefix("/WAIT=")).and_then(|p| p.parse().ok());
                uninstall(&m, &dir, quiet, wait);
            }
            None => {
                let dir = me_path.parent().map(Path::to_path_buf).unwrap_or_default();
                if !quiet && win::message(None, &fill(tr("Remove {0} from this computer?"), &[m.shown()]), tr("Setup"), wm::MB_YESNO | wm::MB_ICONQUESTION) != wm::IDYES {
                    return;
                }
                let copy = std::env::temp_dir().join(format!("phai-uninstall-{}.exe", std::process::id()));
                if std::fs::copy(&me_path, &copy).is_ok() {
                    let mut c = std::process::Command::new(&copy);
                    c.arg("/uninstall").arg(&dir).arg(format!("/WAIT={}", std::process::id()));
                    if quiet {
                        c.arg("/S");
                    }
                    let _ = c.spawn();
                } else {
                    uninstall(&m, &dir, quiet, None);
                }
            }
        }
        return;
    }
    let program_files = || known_folder(&FOLDERID_ProgramFiles).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let local = || std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let default_dir = match (m.all_users, m.folder.is_empty()) {
        (true, true) => program_files().join(m.safe_name()),
        (false, true) => local().join("Programs").join(m.safe_name()),
        // a folder of its own: where other programs look for it (Phai\WebRuntime)
        (true, false) => program_files().join(&m.folder),
        (false, false) => local().join(&m.folder),
    };
    let dir = args.iter().find_map(|a| a.strip_prefix("/D=")).map(PathBuf::from).unwrap_or(default_dir);
    if quiet {
        let opens = m.opens.iter().filter(|o| o.on).map(|o| o.ext.clone()).collect();
        // Rust when the computer has none, unless /NORUST; Microsoft's Build Tools only when asked
        // (/BUILDTOOLS): a quiet setup fetches nothing from outside by itself
        let rust = !m.rust.is_empty() && !flag("/NORUST") && !has_rust();
        let build_tools = flag("/BUILDTOOLS") && !has_linker();
        let o = Options { dir, start_menu: !flag("/NOSHORTCUTS"), desktop: m.desktop && !flag("/NOSHORTCUTS"), registry: !flag("/NOREG"), opens, rust, build_tools };
        install_needs(&m, &me, true, None);
        match install(&me, &m, &o, true) {
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
            Ok(warnings) => {
                for w in warnings {
                    eprintln!("{w}");
                }
            }
        }
        return;
    }
    wizard(me, m, dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An uninstaller from another folder than the one Windows' entry names leaves that entry alone.
    #[test]
    fn a_second_copy_leaves_windows_entry_to_the_first() {
        let dir = Path::new(r"C:\Users\a\AppData\Local\Programs\Phai Studio");
        assert!(registered_here(None, dir), "no entry: this copy's");
        assert!(registered_here(Some(""), dir));
        assert!(registered_here(Some(r"c:\users\a\appdata\local\programs\phai studio\"), dir), "case and a last slash");
        assert!(!registered_here(Some(r"C:\Temp\สตูดิโอ ไผ่"), dir), "another copy's");
    }

    /// Rust first: rustup-init and its SHA-256 fetched over https from rust-lang.org by Windows' own
    /// curl, then run for the version alone; certutil's words read for the hash; what the setup runs
    /// (needs/) never written - the command lines, not run here.
    #[test]
    fn rust_is_fetched_from_rust_lang_and_checked() {
        let temp = Path::new(r"C:\Temp\phai-rustup-1");
        let (init, fetches, args) = rustup_steps(temp, "1.100.0");
        assert_eq!(init, temp.join("rustup-init.exe"));
        assert!(fetches[0].0.ends_with(r"System32\curl.exe"));
        assert_eq!(fetches[0].1, ["-L", "--fail", "--proto", "=https", "-o", r"C:\Temp\phai-rustup-1\rustup-init.exe", "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe"]);
        assert_eq!(fetches[1].1.last().map(String::as_str), Some("https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe.sha256"));
        assert_eq!(args.join(" "), "-y --profile minimal --default-toolchain 1.100.0");
        let h = "ab".repeat(32);
        assert_eq!(certutil_hash(&format!("SHA256 hash of C:\\x\\rustup-init.exe:\r\n{h}\r\nCertUtil: -hashfile command completed successfully.\r\n")).as_deref(), Some(h.as_str()));
        assert_eq!(certutil_hash("ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab ab\n").as_deref(), Some(h.as_str()), "older Windows: spaces");
        assert_eq!(certutil_hash("CertUtil: error"), None);
        // this computer's own certutil on a file of its own: the SHA-256 of "abc"
        let f = std::env::temp_dir().join(format!("phai-sha-{}.txt", std::process::id()));
        std::fs::write(&f, b"abc").unwrap();
        assert_eq!(sha256_of(&f).as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        let _ = std::fs::remove_file(&f);
        assert!(writes("phai-studio.exe") && !writes("needs/PhaiWebRuntime-setup.exe"));
    }

    /// Microsoft's Build Tools: fetched by Windows' own curl from Microsoft's address into a folder
    /// of the setup's own, then run for the C++ tools alone - the command lines, not run here.
    #[test]
    fn build_tools_are_fetched_from_microsoft_and_run_for_cpp_alone() {
        let temp = Path::new(r"C:\Temp\phai-buildtools-1");
        let steps = build_tools_steps(temp);
        assert_eq!(steps.len(), 2);
        assert!(steps[0].0.ends_with(r"System32\curl.exe"));
        assert_eq!(steps[0].1, ["-L", "--fail", "-o", r"C:\Temp\phai-buildtools-1\vs_BuildTools.exe", "https://aka.ms/vs/17/release/vs_BuildTools.exe"]);
        assert_eq!(steps[1].0, temp.join("vs_BuildTools.exe"));
        assert_eq!(steps[1].1.join(" "), "--passive --wait --norestart --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621");
        // this computer, as the setup sees it (said, whatever it is)
        println!("this computer: Rust {}, Microsoft's linker {}", has_rust(), has_linker());
    }

    /// A browser registered as Windows wants one, and taken away again: in a key of this test's
    /// own, not the real Software.
    #[test]
    fn a_browser_is_registered_and_taken_away() {
        let base = format!("Software\\PhaiSetupBrowserTest-{}", std::process::id());
        let (software, classes) = (format!("{base}\\Software"), format!("{base}\\Classes"));
        let root = reg::HKEY_CURRENT_USER;
        let opens = vec![phai_pack::Opens { ext: "md".into(), description: "Markdown".into(), on: true }, phai_pack::Opens { ext: "svg".into(), description: "SVG".into(), on: false }];
        let m = Manifest { name: "Phai Browser".into(), exe: "phai-browser.exe".into(), browser: true, opens, ..Default::default() };
        let dir = Path::new("C:\\Programs\\Phai Browser");
        // the person chose .md only
        register_browser(root, &software, &classes, &m, dir, &["md".to_string()]);
        let client = format!("{software}\\Clients\\StartMenuInternet\\Phai Browser");
        assert_eq!(get_str(root, &format!("{client}\\Capabilities\\URLAssociations"), "https").as_deref(), Some("PhaiBrowserHTML"));
        assert_eq!(get_str(root, &format!("{client}\\Capabilities\\FileAssociations"), ".html").as_deref(), Some("PhaiBrowserHTML"));
        assert_eq!(get_str(root, &format!("{software}\\RegisteredApplications"), "Phai Browser").as_deref(), Some(format!("{client}\\Capabilities").as_str()));
        assert_eq!(get_str(root, &format!("{classes}\\PhaiBrowserHTML\\shell\\open\\command"), "").as_deref(), Some("\"C:\\Programs\\Phai Browser\\phai-browser.exe\" \"%1\""));
        assert_eq!(get_str(root, &format!("{classes}\\PhaiBrowserHTML"), "URL Protocol").as_deref(), Some(""));
        assert_eq!(get_str(root, &format!("{client}\\Capabilities\\FileAssociations"), ".md").as_deref(), Some("PhaiBrowserHTML"), "the kind chosen");
        assert_eq!(get_str(root, &format!("{classes}\\.md\\OpenWithProgids"), "PhaiBrowserHTML").as_deref(), Some(""), "in Open with");
        assert!(get_str(root, &format!("{client}\\Capabilities\\FileAssociations"), ".svg").is_none(), "not the kind left unticked");
        unregister_browser(root, &software, &classes, &m);
        assert!(get_str(root, &format!("{classes}\\.md\\OpenWithProgids"), "PhaiBrowserHTML").is_none(), "taken away");
        assert!(get_str(root, &format!("{client}\\Capabilities"), "ApplicationName").is_none());
        assert!(get_str(root, &format!("{software}\\RegisteredApplications"), "Phai Browser").is_none());
        assert!(get_str(root, &format!("{classes}\\PhaiBrowserHTML"), "").is_none());
        unsafe {
            let _ = reg::RegDeleteTreeW(root, &HSTRING::from(base.as_str()));
            let _ = reg::RegDeleteKeyW(root, &HSTRING::from(base.as_str()));
        }
    }

    /// A program's kinds of file registered and taken away again - in a key of this test's own
    /// under this user's registry, not the real `Software\Classes`; another program's hold on an
    /// extension is left as it was.
    #[test]
    fn file_types_come_and_go_and_leave_others_alone() {
        let classes = format!("Software\\PhaiSetupTest-{}\\Classes", std::process::id());
        let root = reg::HKEY_CURRENT_USER;
        let t = |ext: &str| phai_pack::FileType { ext: ext.into(), prog_id: "PhaiTest.Form".into(), description: "Phai form".into(), icon: "phf.ico".into() };
        let m = Manifest { name: "Phai Test".into(), exe: "phai-test.exe".into(), file_types: vec![t("phf"), t("phaiform")], ..Default::default() };
        // .phaiform already another program's.
        if let Some(k) = create_key(root, &format!("{classes}\\.phaiform")) {
            set_str(k, "", "Other.Thing");
            close(k);
        }
        let dir = Path::new("C:\\Programs\\Phai Test");
        register_file_types(root, &classes, &m, dir);
        assert_eq!(get_str(root, &format!("{classes}\\.phf"), "").as_deref(), Some("PhaiTest.Form"));
        assert_eq!(get_str(root, &format!("{classes}\\PhaiTest.Form"), "").as_deref(), Some("Phai form"));
        assert_eq!(get_str(root, &format!("{classes}\\PhaiTest.Form\\DefaultIcon"), "").as_deref(), Some("C:\\Programs\\Phai Test\\phf.ico,0"));
        assert_eq!(get_str(root, &format!("{classes}\\PhaiTest.Form\\shell\\open\\command"), "").as_deref(), Some("\"C:\\Programs\\Phai Test\\phai-test.exe\" \"%1\""));
        assert_eq!(get_str(root, &format!("{classes}\\.phaiform"), "").as_deref(), Some("Other.Thing"), "another program's stays");
        assert_eq!(get_str(root, &format!("{classes}\\.phaiform\\OpenWithProgids"), "PhaiTest.Form").as_deref(), Some(""), "ours in its Open with");
        unregister_file_types(root, &classes, &m);
        assert!(get_str(root, &format!("{classes}\\PhaiTest.Form"), "").is_none());
        assert!(!key_is_empty(root, &format!("{classes}\\.phf")) && get_str(root, &format!("{classes}\\.phf"), "").is_none(), "our extension gone");
        assert_eq!(get_str(root, &format!("{classes}\\.phaiform"), "").as_deref(), Some("Other.Thing"));
        assert!(get_str(root, &format!("{classes}\\.phaiform\\OpenWithProgids"), "PhaiTest.Form").is_none());
        unsafe {
            let _ = reg::RegDeleteTreeW(root, &HSTRING::from(format!("Software\\PhaiSetupTest-{}", std::process::id())));
            let _ = reg::RegDeleteKeyW(root, &HSTRING::from(format!("Software\\PhaiSetupTest-{}", std::process::id())));
        }
    }
}
