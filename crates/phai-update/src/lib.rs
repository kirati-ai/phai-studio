//! **phai-update** - Help > Check for Updates for a program made with Phai Studio.
//!
//! The program's newest release - on its own website (`site`: its `latest.json`), or else on
//! GitHub Releases (`repo`) - its `-setup.exe` downloaded through Windows' own curl.exe and
//! checked against the SHA-256 given for it, then run. The program closes so the setup can write
//! over it. A program whose repository is private publishes on its site: GitHub's releases of a
//! private repository cannot be seen without a login.
//!
//! A site's `latest.json`:
//! `{"version": "1.0.1", "file": "X-1.0.1-setup.exe", "url": "https://site/files/X-1.0.1-setup.exe", "sha256": "..."}`
//! - the installer from the site itself, its SHA-256 required.
//!
//! ```text
//! const APP: phai_update::App = phai_update::App { name: "Phai Database Studio", repo: "kirati-ai/phai-database-studio", site: "https://phai-dbstudio.monrak.net/", version: env!("CARGO_PKG_VERSION") };
//! fn check_for_updates(&mut self, ui: &MainWindowUi) {
//!     if phai_update::check(ui.hwnd, &APP) {
//!         ui.close();
//!     }
//! }
//! ```
//!
//! **Signed by its maker** ([`download_signed`]): GitHub's or the site's SHA-256 says only that the
//! file is the one the server has; whoever holds the server (or the account) could put another
//! there. A program that keeps its maker's public key checks `<setup>.sig` beside the setup: the
//! hex of an ed25519 signature (RFC 8032, phai-os's phai-crypto) over [`signed_message`], which
//! names the file (and so its version: no older setup passes for a newer one). The maker signs
//! with `cargo run -p phai-update --example sign -- <seed file> <setup.exe>`.
//!
//! [`newer_quietly`] looks without asking anything (a thread of its own, as the program starts),
//! for a program that offers a newer one when there is one.
//!
//! Without the `ui` feature (default-features = false) only the core is here: [`latest`],
//! [`newer_quietly`], [`download`], [`is_newer`] - for a program that draws its own window and
//! asks in its own way (Phai Browser offers it in its ⋮ menu, as Chrome does).

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

#[cfg(feature = "ui")]
use phai_ui::form::{message_box, DialogResult, MessageBoxButtons, MessageBoxIcon};
#[cfg(feature = "ui")]
use phai_ui::text::{t, tf};
#[cfg(feature = "ui")]
use windows::Win32::Foundation::HWND;

/// Without phai-ui: the words as they are (the program says them in its own language).
#[cfg(not(feature = "ui"))]
fn t(s: &str) -> &str {
    s
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The program asking: its name as people see it, where its releases are, its version now.
#[derive(Clone, Copy, Debug)]
pub struct App {
    /// "Phai Database Studio".
    pub name: &'static str,
    /// "kirati-ai/phai-database-studio": its GitHub Releases, asked when `site` is empty.
    pub repo: &'static str,
    /// "https://phai-dbstudio.monrak.net/": its website's `latest.json`, asked first. Empty: GitHub.
    pub site: &'static str,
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
    /// Lower-case hex; empty when GitHub gave none (a site must give it).
    pub sha256: String,
}

static THAI: &[(&str, &str)] = &[
    ("Check for Updates", "ตรวจหารุ่นใหม่"),
    ("Asking for the newest {0}...", "กำลังถามหา {0} รุ่นล่าสุด..."),
    ("You have the newest {0} ({1}).", "{0} ที่ใช้อยู่เป็นรุ่นล่าสุดแล้ว ({1})"),
    ("{0} has no release yet - you have {1}.", "{0} ยังไม่มีรุ่นออก - ที่ใช้อยู่คือ {1}"),
    ("{0} {1} is out - you have {2}.\n\nDownload and install it now? {0} closes for the setup.", "{0} รุ่น {1} ออกแล้ว - ที่ใช้อยู่คือ {2}\n\nดาวน์โหลดและติดตั้งเลยไหม? {0} จะปิดเพื่อให้ตัวติดตั้งทำงาน"),
    ("Downloading {0} {1}...", "กำลังดาวน์โหลด {0} {1}..."),
    ("The download is not the file described - it was deleted. Try again later.", "ไฟล์ที่ดาวน์โหลดมาไม่ตรงกับที่บอกไว้ - ลบทิ้งแล้ว ลองใหม่ภายหลัง"),
    ("The newest version could not be asked for - is the computer online?", "ถามหารุ่นล่าสุดไม่ได้ - เครื่องต่ออินเทอร์เน็ตอยู่ไหม?"),
    ("The answer has no setup program", "คำตอบไม่มีตัวติดตั้ง"),
    ("The download is not signed by its maker - it was deleted.", "ไฟล์ที่ดาวน์โหลดมาไม่มีลายเซ็นของผู้สร้าง - ลบทิ้งแล้ว"),
];

/// One of this crate's messages in Thai (the text as it came, when it is not one): for a program
/// that draws its own window without phai-ui's string tables.
pub fn in_thai(english: &str) -> &str {
    THAI.iter().find(|(en, _)| *en == english).map_or(english, |(_, th)| *th)
}

fn words() {
    #[cfg(feature = "ui")]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| phai_ui::text::add(THAI));
    }
    #[cfg(not(feature = "ui"))]
    let _ = THAI;
}

/// The newest release of `repo`, asked of GitHub: `None` when it has none yet.
pub fn newest(repo: &str) -> Result<Option<Release>, String> {
    words();
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let (status, body) = curl_status(&["-s", "--max-time", "20", "-H", "Accept: application/vnd.github+json", &url])?;
    match status {
        200 => release_of(&String::from_utf8_lossy(&body), repo).map(Some).ok_or_else(|| t("The answer has no setup program").to_string()),
        404 => Ok(None),
        _ => Err(t("The newest version could not be asked for - is the computer online?").to_string()),
    }
}

/// The newest release on website `site` (its `latest.json`): `None` when it has none.
pub fn newest_on_site(site: &str) -> Result<Option<Release>, String> {
    words();
    let url = format!("{}/latest.json", site.trim_end_matches('/'));
    let (status, body) = curl_status(&["-s", "-L", "--max-time", "20", &url])?;
    match status {
        200 => site_release_of(&String::from_utf8_lossy(&body), site).map(Some).ok_or_else(|| t("The answer has no setup program").to_string()),
        404 => Ok(None),
        _ => Err(t("The newest version could not be asked for - is the computer online?").to_string()),
    }
}

/// A site's `latest.json` read: only an installer from that site over https, with its SHA-256.
pub fn site_release_of(json: &str, site: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let site = format!("{}/", site.trim_end_matches('/'));
    let url = v["url"].as_str()?.to_string();
    let file = v["file"].as_str()?.to_string();
    let sha256 = v["sha256"].as_str()?.to_ascii_lowercase();
    if !site.starts_with("https://") || !url.starts_with(&site) || !file.ends_with("-setup.exe") || sha256.len() != 64 {
        return None;
    }
    Some(Release { version: v["version"].as_str()?.trim_start_matches('v').to_string(), file, url, sha256 })
}

/// The newest release of `app`: on its site when it has one, else on GitHub.
pub fn latest(app: &App) -> Result<Option<Release>, String> {
    if app.site.is_empty() {
        newest(app.repo)
    } else {
        newest_on_site(app.site)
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
        return Err(t("The newest version could not be asked for - is the computer online?").to_string());
    }
    let data = std::fs::read(&to).map_err(|e| e.to_string())?;
    if !r.sha256.is_empty() && sha256_hex(&data) != r.sha256 {
        let _ = std::fs::remove_file(&to);
        return Err(t("The download is not the file described - it was deleted. Try again later.").to_string());
    }
    Ok(to)
}

/// What a setup's signature is over: a line naming the kind and the file, then every byte of it.
pub fn signed_message(file: &str, data: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(data.len() + file.len() + 16);
    m.extend_from_slice(b"PHAISETUP1\n");
    m.extend_from_slice(file.as_bytes());
    m.push(b'\n');
    m.extend_from_slice(data);
    m
}

/// The signature of setup `file` (its bytes `data`) by the maker's secret `seed`: 128 hex digits,
/// the text of `<file>.sig`.
pub fn sign_hex(seed: &[u8; 32], file: &str, data: &[u8]) -> String {
    phai_crypto::hex(&phai_crypto::ed25519::sign(seed, &signed_message(file, data)))
}

/// The public key of a secret `seed`, in hex: what a program keeps to check its updates.
pub fn public_hex(seed: &[u8; 32]) -> String {
    phai_crypto::hex(&phai_crypto::ed25519::public_key(seed))
}

/// 32 or 64 bytes from hex (spaces and line ends around it ignored): `None` for anything else.
fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let t = text.trim().as_bytes();
    if t.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, pair) in t.chunks(2).enumerate() {
        out[i] = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}

/// A public key written in hex (64 digits), as a program keeps it.
pub fn key_of_hex(text: &str) -> Option<[u8; 32]> {
    unhex::<32>(text)
}

/// Whether `sig` (the text of a `.sig`) is a signature of setup `file` by one of `keys`. No key,
/// a signature not 128 hex digits, or one over other bytes or another file name: false.
pub fn signed_by(file: &str, data: &[u8], sig: &str, keys: &[[u8; 32]]) -> bool {
    let Some(sig) = unhex::<64>(sig) else { return false };
    let message = signed_message(file, data);
    keys.iter().any(|k| phai_crypto::ed25519::verify(k, &message, &sig))
}

/// [`download`], then the setup checked against its maker's signature (`<url>.sig`) by one of
/// `keys`: a setup with no signature, a wrong one, or whose name does not carry the release's
/// version, is deleted and refused.
pub fn download_signed(r: &Release, keys: &[[u8; 32]]) -> Result<PathBuf, String> {
    words();
    let refused = || t("The download is not signed by its maker - it was deleted.").to_string();
    // the version is signed through the name: a newer tag over an older signed setup is refused
    if keys.is_empty() || r.version.is_empty() || !r.file.contains(&r.version) || r.file.contains(['/', '\\']) {
        return Err(refused());
    }
    let sig_url = format!("{}.sig", r.url);
    let (status, sig) = curl_status(&["-s", "-L", "--max-time", "60", "--max-filesize", "4096", &sig_url])?;
    if status != 200 {
        return Err(refused());
    }
    let sig = String::from_utf8_lossy(&sig).into_owned();
    let to = download(r)?;
    let data = std::fs::read(&to).map_err(|e| e.to_string())?;
    if !signed_by(&r.file, &data, &sig, keys) {
        let _ = std::fs::remove_file(&to);
        return Err(refused());
    }
    Ok(to)
}

/// A newer release than `app`'s, looked for without asking anything: `None` when there is none,
/// or its site (or GitHub) cannot be reached. For a thread of its own as the program starts.
pub fn newer_quietly(app: &App) -> Option<Release> {
    latest(app).ok().flatten().filter(|r| is_newer(&r.version, app.version))
}

/// Help > Check for Updates, whole: the site (or GitHub) asked (a Cancel shown meanwhile), the person told
/// there is nothing newer or asked whether to install the newer one, its setup downloaded,
/// checked and started. True when the setup is running: the program is to close now.
#[cfg(feature = "ui")]
pub fn check(owner: HWND, app: &App) -> bool {
    words();
    let asked = *app;
    let Some(answer) = phai_ui::dialogs::wait_for(Some(owner), t("Check for Updates"), &tf("Asking for the newest {0}...", &[&app.name]), move |_| latest(&asked)) else { return false };
    let r = match answer {
        Ok(Some(r)) => r,
        Ok(None) => {
            message_box(owner, &tf("{0} has no release yet - you have {1}.", &[&app.name, &app.version]), t("Check for Updates"), MessageBoxButtons::Ok, MessageBoxIcon::Information);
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
#[cfg(feature = "ui")]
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
        // https only, a redirect too: never a setup or its signature over plain http
        .args(["--proto", "=https", "--proto-redir", "=https"])
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    let mut body = out.stdout;
    let cut = body.iter().rposition(|b| *b == b'\n').unwrap_or(0);
    let status = String::from_utf8_lossy(&body[cut..]).trim().parse::<u16>().unwrap_or(0);
    body.truncate(cut);
    if status == 0 {
        return Err(t("The newest version could not be asked for - is the computer online?").to_string());
    }
    Ok((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setup_passes_only_with_its_makers_signature() {
        let seed = [7u8; 32];
        let other = [9u8; 32];
        let key = key_of_hex(&public_hex(&seed)).unwrap();
        let data = b"MZ the setup".to_vec();
        let sig = sign_hex(&seed, "Phai-1.0.1-setup.exe", &data);
        assert_eq!(sig.len(), 128);
        assert!(signed_by("Phai-1.0.1-setup.exe", &data, &sig, &[key]));
        assert!(signed_by("Phai-1.0.1-setup.exe", &data, &format!("  {}\r\n", sig.to_uppercase()), &[key]));
        // another byte, another name (an older version), another maker, no key, bad text
        let mut changed = data.clone();
        changed[0] ^= 1;
        assert!(!signed_by("Phai-1.0.1-setup.exe", &changed, &sig, &[key]));
        assert!(!signed_by("Phai-1.0.2-setup.exe", &data, &sig, &[key]));
        assert!(!signed_by("Phai-1.0.1-setup.exe", &data, &sign_hex(&other, "Phai-1.0.1-setup.exe", &data), &[key]));
        assert!(!signed_by("Phai-1.0.1-setup.exe", &data, &sig, &[]));
        assert!(!signed_by("Phai-1.0.1-setup.exe", &data, &sig[..127], &[key]));
        assert!(!signed_by("Phai-1.0.1-setup.exe", &data, "zz", &[key]));
        assert!(key_of_hex("12").is_none());
        assert_eq!(in_thai("The download is not signed by its maker - it was deleted."), "ไฟล์ที่ดาวน์โหลดมาไม่มีลายเซ็นของผู้สร้าง - ลบทิ้งแล้ว");
        assert_eq!(in_thai("curl: gone"), "curl: gone");
        // a second key kept (the maker's next) passes too
        let key2 = key_of_hex(&public_hex(&other)).unwrap();
        assert!(signed_by("Phai-1.0.1-setup.exe", &data, &sig, &[key2, key]));
    }

    #[test]
    fn a_release_whose_name_lacks_its_version_is_refused_before_downloading() {
        let r = Release { version: "2.0.0".into(), file: "Phai-1.0.0-setup.exe".into(), url: "https://example.invalid/Phai-1.0.0-setup.exe".into(), sha256: String::new() };
        assert!(download_signed(&r, &[[1u8; 32]]).is_err());
        let r = Release { version: "1.0.0".into(), file: "Phai-1.0.0-setup.exe".into(), url: "https://example.invalid/x".into(), sha256: String::new() };
        assert!(download_signed(&r, &[]).is_err());
    }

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
    fn a_site_s_answer_is_read() {
        let site = "https://phai-dbstudio.monrak.net/";
        let sha = "64dbbc0018772e9bf3d9a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f6";
        let json = format!(r#"{{"version":"1.0.1","file":"Phai-Database-Studio-1.0.1-setup.exe","url":"https://phai-dbstudio.monrak.net/files/Phai-Database-Studio-1.0.1-setup.exe","sha256":"{}"}}"#, sha.to_uppercase());
        let r = site_release_of(&json, site).unwrap();
        assert_eq!((r.version.as_str(), r.file.as_str(), r.sha256.as_str()), ("1.0.1", "Phai-Database-Studio-1.0.1-setup.exe", sha));
        assert!(site_release_of(&json, "https://phai-dbstudio.monrak.net").is_some(), "with or without its last slash");
        assert!(site_release_of(&json.replace("phai-dbstudio.monrak.net/files", "example.com/files"), site).is_none(), "only from the site itself");
        assert!(site_release_of(&json.replace(&sha.to_uppercase(), ""), site).is_none(), "its SHA-256 required");
        assert!(site_release_of(&json, "http://phai-dbstudio.monrak.net/").is_none(), "https only");
        assert!(site_release_of(&json.replace("-setup.exe\",\"url", ".zip\",\"url"), site).is_none(), "a setup program only");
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
        assert_eq!(newest("kirati-ai/phai-database-studio"), Ok(None), "a private repository: none seen");
        let r = newest_on_site("https://phai-dbstudio.monrak.net/").unwrap().unwrap();
        assert!(r.url.starts_with("https://phai-dbstudio.monrak.net/files/") && r.sha256.len() == 64, "{r:?}");
    }
}
