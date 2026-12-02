//! **phai-update** - Help > Check for Updates for a program made with Phai Studio.
//!
//! The program's newest release on GitHub (`kirati-ai/phai-database-studio`), its `-setup.exe`
//! downloaded through Windows' own curl.exe and checked against the SHA-256 GitHub gives for it,
//! then run. The program closes so the setup can write over it.
//!
//! ```text
//! const APP: phai_update::App = phai_update::App { name: "Phai Database Studio", repo: "kirati-ai/phai-database-studio", version: env!("CARGO_PKG_VERSION") };
//! fn check_for_updates(&mut self, ui: &MainWindowUi) {
//!     if phai_update::check(ui.hwnd, &APP) {
//!         ui.close();
//!     }
//! }
//! ```
//!
//! [`newer_quietly`] looks without asking anything (a thread of its own, as the program starts),
//! for a program that offers a newer one when there is one.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use phai_ui::form::{message_box, DialogResult, MessageBoxButtons, MessageBoxIcon};
use phai_ui::text::{t, tf};
use windows::Win32::Foundation::HWND;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The program asking: its name as people see it, its GitHub repository, its version now.
#[derive(Clone, Copy, Debug)]
pub struct App {
    /// "Phai Database Studio".
    pub name: &'static str,
    /// "kirati-ai/phai-database-studio".
    pub repo: &'static str,
    /// `env!("CARGO_PKG_VERSION")`.
    pub version: &'static str,
}

/// A release: its version and its setup program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// Without the `v`: `1.0.1`.
    pub version: String,
    pub file: String,
    pub url: String,
    /// Lower-case hex; empty when GitHub gave none.
    pub sha256: String,
}

static THAI: &[(&str, &str)] = &[
    ("Check for Updates", "ตรวจหารุ่นใหม่"),
    ("Asking GitHub for the newest {0}...", "กำลังถาม GitHub หา {0} รุ่นล่าสุด..."),
    ("You have the newest {0} ({1}).", "{0} ที่ใช้อยู่เป็นรุ่นล่าสุดแล้ว ({1})"),
    ("{0} has no release on GitHub yet - you have {1}.", "{0} ยังไม่มีรุ่นออกบน GitHub - ที่ใช้อยู่คือ {1}"),
    ("{0} {1} is out - you have {2}.\n\nDownload and install it now? {0} closes for the setup.", "{0} รุ่น {1} ออกแล้ว - ที่ใช้อยู่คือ {2}\n\nดาวน์โหลดและติดตั้งเลยไหม? {0} จะปิดเพื่อให้ตัวติดตั้งทำงาน"),
    ("Downloading {0} {1}...", "กำลังดาวน์โหลด {0} {1}..."),
    ("The download is not the file GitHub describes - it was deleted. Try again later.", "ไฟล์ที่ดาวน์โหลดมาไม่ตรงกับที่ GitHub บอกไว้ - ลบทิ้งแล้ว ลองใหม่ภายหลัง"),
    ("GitHub could not be reached - is the computer online?", "ติดต่อ GitHub ไม่ได้ - เครื่องต่ออินเทอร์เน็ตอยู่ไหม?"),
    ("GitHub's answer has no setup program", "คำตอบของ GitHub ไม่มีตัวติดตั้ง"),
];

fn words() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| phai_ui::text::add(THAI));
}

/// The newest release of `repo`, asked of GitHub: `None` when it has none yet.
pub fn newest(repo: &str) -> Result<Option<Release>, String> {
    words();
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let (status, body) = curl_status(&["-s", "--max-time", "20", "-H", "Accept: application/vnd.github+json", &url])?;
    match status {
        200 => release_of(&String::from_utf8_lossy(&body), repo).map(Some).ok_or_else(|| t("GitHub's answer has no setup program").to_string()),
        404 => Ok(None),
        _ => Err(t("GitHub could not be reached - is the computer online?").to_string()),
    }
}

/// GitHub's description of a release of `repo` read: its tag and its `-setup.exe` - only one
/// downloaded from `repo`'s own releases.
pub fn release_of(json: &str, repo: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    let asset = v["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("-setup.exe")))?;
    let url = asset["browser_download_url"].as_str()?.to_string();
    if !url.starts_with(&format!("https://github.com/{repo}/releases/download/")) {
        return None;
    }
    Some(Release {
        version,
        file: asset["name"].as_str()?.to_string(),
        url,
        sha256: asset["digest"].as_str().unwrap_or("").trim_start_matches("sha256:").to_ascii_lowercase(),
    })
}

/// Whether version `theirs` comes after `ours`: `0.2.10` after `0.2.9`.
pub fn is_newer(theirs: &str, ours: &str) -> bool {
    let parts = |s: &str| s.split(['.', '-']).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (a, b) = (parts(theirs), parts(ours));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// The release's setup downloaded into the temporary folder and checked: its path.
pub fn download(r: &Release) -> Result<PathBuf, String> {
    words();
    let to = std::env::temp_dir().join(&r.file);
    let _ = std::fs::remove_file(&to);
    let path = to.to_string_lossy().to_string();
    let (status, _) = curl_status(&["-s", "-L", "--max-time", "600", "-o", &path, &r.url])?;
    if status != 200 {
        let _ = std::fs::remove_file(&to);
        return Err(t("GitHub could not be reached - is the computer online?").to_string());
    }
    let data = std::fs::read(&to).map_err(|e| e.to_string())?;
    if !r.sha256.is_empty() && sha256_hex(&data) != r.sha256 {
        let _ = std::fs::remove_file(&to);
        return Err(t("The download is not the file GitHub describes - it was deleted. Try again later.").to_string());
    }
    Ok(to)
}

/// A newer release than `app`'s, looked for without asking anything: `None` when there is none,
/// GitHub has none, or GitHub cannot be reached. For a thread of its own as the program starts.
pub fn newer_quietly(app: &App) -> Option<Release> {
    newest(app.repo).ok().flatten().filter(|r| is_newer(&r.version, app.version))
}

/// Help > Check for Updates, whole: GitHub asked (a Cancel shown meanwhile), the person told
/// there is nothing newer or asked whether to install the newer one, its setup downloaded,
/// checked and started. True when the setup is running: the program is to close now.
pub fn check(owner: HWND, app: &App) -> bool {
    words();
    let repo = app.repo.to_string();
    let Some(answer) = phai_ui::dialogs::wait_for(Some(owner), t("Check for Updates"), &tf("Asking GitHub for the newest {0}...", &[&app.name]), move |_| newest(&repo)) else { return false };
    let r = match answer {
        Ok(Some(r)) => r,
        Ok(None) => {
            message_box(owner, &tf("{0} has no release on GitHub yet - you have {1}.", &[&app.name, &app.version]), t("Check for Updates"), MessageBoxButtons::Ok, MessageBoxIcon::Information);
            return false;
        }
        Err(e) => {
            message_box(owner, &e, t("Check for Updates"), MessageBoxButtons::Ok, MessageBoxIcon::Warning);
            return false;
        }
    };
    if !is_newer(&r.version, app.version) {
        message_box(owner, &tf("You have the newest {0} ({1}).", &[&app.name, &app.version]), t("Check for Updates"), MessageBoxButtons::Ok, MessageBoxIcon::Information);
        return false;
    }
    offer(owner, app, r)
}

/// A newer release offered: on Yes downloaded, checked and its setup started. True when the
/// setup is running: the program is to close now.
pub fn offer(owner: HWND, app: &App, r: Release) -> bool {
    words();
    let ask = tf("{0} {1} is out - you have {2}.\n\nDownload and install it now? {0} closes for the setup.", &[&app.name, &r.version, &app.version]);
    if message_box(owner, &ask, t("Check for Updates"), MessageBoxButtons::YesNo, MessageBoxIcon::Information) != DialogResult::Yes {
        return false;
    }
    let what = tf("Downloading {0} {1}...", &[&app.name, &r.version]);
    let Some(got) = phai_ui::dialogs::wait_for(Some(owner), t("Check for Updates"), &what, move |_| download(&r)) else { return false };
    let started = got.and_then(|setup| Command::new(&setup).spawn().map(|_| ()).map_err(|e| e.to_string()));
    match started {
        Ok(()) => true,
        Err(e) => {
            message_box(owner, &e, t("Check for Updates"), MessageBoxButtons::Ok, MessageBoxIcon::Warning);
            false
        }
    }
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// curl.exe run: the HTTP status it got and what came. An error only when curl could not run or
/// reach anything.
fn curl_status(args: &[&str]) -> Result<(u16, Vec<u8>), String> {
    let out = Command::new("curl.exe")
        .arg("-A")
        .arg(concat!("phai-update/", env!("CARGO_PKG_VERSION")))
        .args(["-w", "\n%{http_code}"])
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    let mut body = out.stdout;
    let cut = body.iter().rposition(|b| *b == b'\n').unwrap_or(0);
    let status = String::from_utf8_lossy(&body[cut..]).trim().parse::<u16>().unwrap_or(0);
    body.truncate(cut);
    if status == 0 {
        return Err(t("GitHub could not be reached - is the computer online?").to_string());
    }
    Ok((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("0.2.10", "0.2.9"));
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("1.1", "1.0.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "1.0.0"));
    }

    #[test]
    fn github_s_answer_is_read() {
        let repo = "kirati-ai/phai-database-studio";
        let json = r#"{"tag_name":"v1.0.1","assets":[{"name":"notes.txt","browser_download_url":"https://github.com/kirati-ai/phai-database-studio/releases/download/v1.0.1/notes.txt"},
            {"name":"Phai-Database-Studio-1.0.1-setup.exe","digest":"sha256:ABC123","browser_download_url":"https://github.com/kirati-ai/phai-database-studio/releases/download/v1.0.1/Phai-Database-Studio-1.0.1-setup.exe"}]}"#;
        let r = release_of(json, repo).unwrap();
        assert_eq!(r.version, "1.0.1");
        assert_eq!(r.file, "Phai-Database-Studio-1.0.1-setup.exe");
        assert_eq!(r.sha256, "abc123");
        assert!(release_of(json, "kirati-ai/phai-studio").is_none(), "only the program's own releases");
        assert!(release_of(r#"{"tag_name":"v1","assets":[]}"#, repo).is_none());
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn every_word_has_its_thai() {
        for (en, th) in THAI {
            assert_eq!(en.matches('{').count(), th.matches('{').count(), "{en}");
            assert!(!th.is_empty());
        }
    }

    /// The real thing, against GitHub: Phai Studio's newest release found and its setup's
    /// SHA-256 given; a repository with no release says so.
    #[test]
    #[ignore]
    fn github_asked() {
        let r = newest("kirati-ai/phai-studio").unwrap().unwrap();
        assert!(!r.sha256.is_empty());
        assert!(is_newer(&r.version, "0.0.1"));
        assert_eq!(newest("kirati-ai/phai-database-studio"), Ok(None), "no release yet");
    }
}
