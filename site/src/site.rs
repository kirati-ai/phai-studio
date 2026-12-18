//! What every page of phai-studio.monrak.net sees: the language, the release, the download and
//! visitor counts, the board's database.

use phs::prelude::*;

pub use crate::words::{Words, EN, TH};

/// The site's address, for links that leave the page (canonical, og:image, the phone's share).
pub const BASE: &str = "https://phai-studio.monrak.net/";
pub const GITHUB: &str = "https://github.com/kirati-ai/phai-studio";

// ---- the language ---------------------------------------------------------------------------

/// English for this answer? `?lang=` first, then PHS's own cookie (both are `req.lang()`), then the
/// PHP site's `lang` cookie (people who chose before the move), then the browser's language, as
/// the PHP site did; Thai otherwise.
pub fn en(req: &Request) -> bool {
    if matches!(req.query("lang"), Some("th" | "en")) {
        return req.lang() == "en";
    }
    let https = req.header("x-forwarded-proto").is_some_and(|p| p.eq_ignore_ascii_case("https"));
    for name in [phs::secure::cookie_name(phs::lang::LANG_COOKIE, https), phs::lang::LANG_COOKIE.to_string()] {
        if let Some(l) = req.cookie(&name) {
            if l == "th" || l == "en" {
                return l == "en";
            }
        }
    }
    match req.cookie("lang").as_deref() {
        Some("en") => return true,
        Some("th") => return false,
        _ => {}
    }
    req.header("accept-language").is_some_and(|a| a.trim().to_ascii_lowercase().starts_with("en"))
}

/// `th` or `en`, for `<html lang>`.
pub fn lang(req: &Request) -> &'static str {
    if en(req) {
        "en"
    } else {
        "th"
    }
}

/// The words in this answer's language.
pub fn tr<'a>(req: &Request, th: &'a str, en_: &'a str) -> &'a str {
    if en(req) {
        en_
    } else {
        th
    }
}

/// The home page's words in this answer's language.
pub fn words(req: &Request) -> &'static Words {
    if en(req) {
        &EN
    } else {
        &TH
    }
}

/// The link that changes the language: this page, `?lang=` the other one.
pub fn other_lang(req: &Request) -> String {
    req.lang_href(if en(req) { "th" } else { "en" })
}

/// The label of that link.
pub fn other_label(req: &Request) -> &'static str {
    if en(req) {
        "ไทย"
    } else {
        "EN"
    }
}

/// A phone or a tablet: Phai Studio installs on a computer, so it gets a way to send the page to one.
pub fn is_phone(req: &Request) -> bool {
    let ua = req.header("user-agent").unwrap_or("").to_ascii_lowercase();
    ["android", "iphone", "ipad", "ipod", "mobile"].iter().any(|w| ua.contains(w))
}

/// A crawler, a script or an AI collecting pages: counted as nobody (the PHP site's list).
pub fn is_bot(req: &Request) -> bool {
    let ua = req.header("user-agent").unwrap_or("").to_ascii_lowercase();
    const BOTS: &[&str] = &[
        "bot", "crawl", "spider", "slurp", "curl", "wget", "python", "httpclient", "java/", "go-http", "headless", "preview", "scan",
        "monitor", "fetch", "gptbot", "claude", "perplexity", "bytespider", "facebookexternal", "whatsapp", "telegram", "discord", "slack",
    ];
    ua.is_empty() || BOTS.iter().any(|b| ua.contains(b))
}

// ---- the release ----------------------------------------------------------------------------

/// The newest release, as build.py read it from GitHub into src/release.txt (`key=value` lines;
/// `linux=ARCH|FILE|SIZE|SHA256` once for each Linux file).
// phs-audit: ok src/release.txt is this site's own, written by build.py from GitHub's answer (key=value lines)
const RELEASE: &str = include_str!("release.txt");

pub struct Linux {
    pub arch: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

impl Linux {
    /// `ARM64` or `x86-64`, as the page names them.
    pub fn name(&self) -> &'static str {
        if self.arch == "aarch64" {
            "ARM64"
        } else {
            "x86-64"
        }
    }
    pub fn url(&self) -> String {
        format!("{GITHUB}/releases/download/v{}/{}", release().version, self.file)
    }
    pub fn mb(&self) -> String {
        mb(self.size)
    }
}

pub struct Release {
    pub version: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
    /// `YYYY-MM-DD`, the day in Thailand.
    pub date: String,
    pub linux: Vec<Linux>,
}

impl Release {
    /// The Windows installer on GitHub.
    pub fn setup_url(&self) -> String {
        format!("{GITHUB}/releases/download/v{}/{}", self.version, self.file)
    }
    pub fn mb(&self) -> String {
        mb(self.size)
    }
    /// `18/12/2026` in Thai, `18 Dec 2026` in English, as the PHP site showed it.
    pub fn date_for(&self, en: bool) -> String {
        let mut p = self.date.split('-');
        let (y, m, d) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
        if !en {
            return format!("{d}/{m}/{y}");
        }
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let name = m.parse::<usize>().ok().and_then(|m| MONTHS.get(m.wrapping_sub(1))).copied().unwrap_or(m);
        format!("{d} {name} {y}")
    }
}

/// `30.9`: megabytes with one decimal, as PHP's number_format did.
pub fn mb(size: u64) -> String {
    let tenths = (size as f64 / 1_048_576.0 * 10.0).round() as u64;
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// `1,234`: a whole number with thousands marked.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn release() -> &'static Release {
    // phs-audit: ok read once from the text built in; the same for every request, holds no request's data
    static R: std::sync::OnceLock<Release> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        let mut r = Release { version: String::new(), file: String::new(), size: 0, sha256: String::new(), date: String::new(), linux: Vec::new() };
        for line in RELEASE.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "version" => r.version = v.to_string(),
                "file" => r.file = v.to_string(),
                "size" => r.size = v.parse().unwrap_or(0),
                "sha256" => r.sha256 = v.to_string(),
                "date" => r.date = v.to_string(),
                "linux" => {
                    let f: Vec<&str> = v.split('|').collect();
                    if f.len() == 4 {
                        r.linux.push(Linux { arch: f[0].into(), file: f[1].into(), size: f[2].parse().unwrap_or(0), sha256: f[3].into() });
                    }
                }
                _ => {}
            }
        }
        r
    })
}

// ---- the counts -----------------------------------------------------------------------------

/// How many times the installer was downloaded, and how many people came: `counts.json` in the
/// site's data folder, `{"visitors":N,"downloads":N}` as the PHP site kept it in storage/.
#[derive(Clone, Copy, Default)]
pub struct Counts {
    pub downloads: u64,
    pub visitors: u64,
}

fn data_dir() -> std::path::PathBuf {
    std::env::var_os("PHS_DATA").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("data"))
}

/// The number after `"key":`; `None` when it is not there or not a number that fits.
fn number_after(text: &str, key: &str) -> Option<u64> {
    let at = text.find(&format!("\"{key}\""))?;
    let rest = text[at + key.len() + 2..].trim_start().strip_prefix(':')?.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).take(21).collect();
    digits.parse().ok()
}

/// One writer at a time in this program; the file is written whole beside it and renamed over
/// it, so a reader never sees half of it and a crash leaves the old one. (While phs serve swaps
/// two versions of the site both run for a moment: a count made in that moment may be lost,
/// never the file.)
// phs-audit: ok one writer of counts.json at a time; it holds no request's data
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn counts() -> Counts {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    read_counts().unwrap_or_default()
}

/// The counts; nothing yet when there is no file; `None` when the file is there but not ours to
/// read (damaged, too big, unreadable): it is then never written over, so no count goes back to 0.
fn read_counts() -> Option<Counts> {
    use std::io::Read;
    let f = match std::fs::File::open(data_dir().join("counts.json")) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Counts::default()),
        Err(_) => return None,
    };
    // a file of more than 4 KiB is not ours
    let mut text = String::new();
    f.take(4097).read_to_string(&mut text).ok()?;
    if text.len() > 4096 {
        return None;
    }
    Some(Counts { downloads: number_after(&text, "downloads")?, visitors: number_after(&text, "visitors")? })
}

/// Adds to the counts and keeps them; a damaged file is left as it is (and said in the log).
pub fn count(downloads: u64, visitors: u64) {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut c) = read_counts() else {
        eprintln!("phai-studio-website: counts.json cannot be read; left as it is, this count not kept");
        return;
    };
    c.downloads = c.downloads.saturating_add(downloads);
    c.visitors = c.visitors.saturating_add(visitors);
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let tmp = dir.join("counts.json.new");
    let text = format!("{{\"visitors\":{},\"downloads\":{}}}", c.visitors, c.downloads);
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join("counts.json"));
    }
}

// ---- the board's database -------------------------------------------------------------------

/// The Rust Lovers Community's database: `board.phdb` (Phai SQL) in the data folder, unless
/// `PHS_DB` names another; its tables made the first time.
pub struct Db(pub phs_db::Db);

pub fn open_db() -> Result<Db> {
    let at = match std::env::var("PHS_DB") {
        Ok(a) if !a.trim().is_empty() => a,
        _ => phs_db::address().replace("site.phdb", "board.phdb"),
    };
    let db = phs_db::open_at(&at)?;
    // phs-audit: ok one thread at a time makes the tables at start; it holds no request's data
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one_at_a_time = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    if db.rows_max("SELECT id FROM topics", &[], 1).is_err() {
        for sql in [
            "CREATE TABLE IF NOT EXISTS topics (id INTEGER PRIMARY KEY, grp TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, name TEXT NOT NULL, ip TEXT NOT NULL, at INTEGER NOT NULL, last_at INTEGER NOT NULL, replies INTEGER NOT NULL DEFAULT 0, views INTEGER NOT NULL DEFAULT 0)",
            "CREATE INDEX IF NOT EXISTS topics_grp ON topics (grp, last_at)",
            "CREATE TABLE IF NOT EXISTS replies (id INTEGER PRIMARY KEY, topic INTEGER NOT NULL, body TEXT NOT NULL, name TEXT NOT NULL, ip TEXT NOT NULL, at INTEGER NOT NULL)",
            "CREATE INDEX IF NOT EXISTS replies_topic ON replies (topic, id)",
            "CREATE TABLE IF NOT EXISTS posts (ip TEXT NOT NULL, at INTEGER NOT NULL)",
        ] {
            db.execute(sql, &[])?;
        }
    }
    Ok(Db(db))
}

pub use crate::board::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_the_php_wrote_them() {
        assert_eq!(mb(30_872_475), "29.4");
        assert_eq!(mb(0), "0.0");
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn counts_read_from_the_php_file_and_from_odd_ones() {
        assert_eq!(number_after(r#"{"visitors":339,"downloads":62}"#, "downloads"), Some(62));
        assert_eq!(number_after(r#"{"visitors": 339, "downloads" : 62}"#, "visitors"), Some(339));
        assert_eq!(number_after("", "downloads"), None);
        assert_eq!(number_after(r#"{"downloads":"x"}"#, "downloads"), None);
        assert_eq!(number_after(r#"{"downloads":99999999999999999999999}"#, "downloads"), None);
    }

    /// The counts in a folder of their own: none, counted, then a damaged file never written over.
    #[test]
    fn counting_keeps_the_file_and_never_resets_it() {
        let dir = std::env::temp_dir().join(format!("phai-studio-website-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // PHS_DATA is read at each call; this is the one test that sets it
        std::env::set_var("PHS_DATA", &dir);
        assert_eq!(counts().downloads, 0);
        count(1, 0);
        count(0, 1);
        count(1, 0);
        let c = counts();
        assert_eq!((c.downloads, c.visitors), (2, 1));
        assert_eq!(std::fs::read_to_string(dir.join("counts.json")).unwrap(), r#"{"visitors":1,"downloads":2}"#);
        std::fs::write(dir.join("counts.json"), "{\"visitors\":12,\"downl").unwrap();
        count(1, 0);
        assert_eq!(std::fs::read_to_string(dir.join("counts.json")).unwrap(), "{\"visitors\":12,\"downl");
        assert_eq!(counts().downloads, 0, "a damaged file shows 0 and is left as it is");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_release_is_read() {
        let r = release();
        assert!(!r.version.is_empty() && r.file.ends_with("-setup.exe"), "src/release.txt: run build.py");
        assert!(r.setup_url().starts_with("https://github.com/kirati-ai/phai-studio/releases/download/v"));
        let r = Release { version: "1".into(), file: String::new(), size: 0, sha256: String::new(), date: "2026-12-08".into(), linux: Vec::new() };
        assert_eq!(r.date_for(false), "08/12/2026");
        assert_eq!(r.date_for(true), "08 Dec 2026");
    }
}
