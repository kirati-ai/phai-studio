//! The Rust Lovers Community (ชุมชนคนรัก Rust) at /board, a question-and-answer board: topics in
//! groups, anyone may start one or answer, no sign-up and no waiting for approval. What is not
//! fit is deleted afterwards in its back office, /board/admin. Moved from the PHP site's board.php
//! (2026-12-18): the same pages, words, checks and limits.
//!
//! The back office's people: `board-admins` in the site's data folder, a line `name:hash` each
//! (bcrypt `$2y$` as monrak.net's back office keeps them, or SHA-512-crypt `$6$` as `phs` makes
//! them); a wrong password waits longer each time (phs's `req.login`).

use phs::prelude::*;

use crate::phs_site::site::{en, is_bot, Db};

/// A group: key, icon, name, what goes there; `admin`: only the back office starts topics.
pub struct Group {
    pub key: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub admin: bool,
}

const GROUPS: [(&str, &str, &str, &str, &str, &str, bool); 11] = [
    ("news", "ti-speakerphone", "ประกาศและข่าว", "News", "รุ่นใหม่และความสามารถใหม่ของ Phai Studio", "New releases and what they bring", true),
    ("start", "ti-plant", "มือใหม่เริ่มต้น", "Getting started", "ติดตั้ง สร้างโปรเจกต์แรก ถามได้ทุกเรื่อง", "Installing, the first project - ask anything", false),
    ("design", "ti-layout", "ออกแบบหน้าจอ", "Designing forms", "ฟอร์ม control การจัดวาง และธีม CSS", "Forms, controls, layout and CSS themes", false),
    ("rust", "ti-code", "เขียนโค้ด Rust", "Rust code", "ภาษา Rust, error จากคอมไพเลอร์, event", "The Rust language, compiler errors, events", false),
    ("data", "ti-database", "ฐานข้อมูลและรายงาน", "Data and reports", "SQLite, MySQL, PostgreSQL, ตาราง, พิมพ์และ PDF", "SQLite, MySQL, PostgreSQL, grids, printing and PDF", false),
    ("mobile", "ti-device-mobile", "แอปมือถือและเว็บ", "Phone apps and web", "แอปมือถือ (PWA) และ phai-web", "Phone apps (PWA) and phai-web", false),
    ("tips", "ti-bulb", "เคล็ดลับและบทเรียน", "Tips and lessons", "แบ่งปันวิธีทำและตัวอย่างโค้ด", "Ways of doing things and code to share", false),
    ("show", "ti-photo", "อวดผลงาน", "Show your program", "โปรแกรมที่ทำด้วย Phai Studio", "Programs made with Phai Studio", false),
    ("bugs", "ti-bug", "แจ้งปัญหา", "Problems", "เจอปัญหา บอกวิธีทำให้เกิดซ้ำ", "Something wrong - how to make it happen", false),
    ("ideas", "ti-sparkles", "เสนอความสามารถ", "Ideas", "อยากให้ Phai Studio ทำอะไรเพิ่ม", "What Phai Studio should do next", false),
    ("chat", "ti-coffee", "พูดคุยทั่วไป", "General talk", "เรื่องอื่น ๆ", "Anything else", false),
];

pub fn groups(req: &Request) -> Vec<Group> {
    let en = en(req);
    GROUPS
        .iter()
        .map(|g| Group { key: g.0, icon: g.1, name: if en { g.3 } else { g.2 }, about: if en { g.5 } else { g.4 }, admin: g.6 })
        .collect()
}

pub fn group(req: &Request, key: &str) -> Option<Group> {
    groups(req).into_iter().find(|g| g.key == key)
}

/// The board's words, Thai and English.
pub struct L {
    pub title: &'static str, pub lead: &'static str, pub close: &'static str, pub topics: &'static str, pub replies: &'static str,
    pub views: &'static str, pub latest: &'static str, pub new: &'static str, pub none: &'static str, pub name: &'static str,
    pub subject: &'static str, pub body: &'static str, pub reply: &'static str, pub send: &'static str, pub post: &'static str,
    pub group: &'static str, pub anon: &'static str, pub code: &'static str, pub back: &'static str, pub home: &'static str,
    pub all: &'static str, pub not_found: &'static str, pub admin: &'static str, pub login: &'static str, pub user: &'static str,
    pub pass: &'static str, pub logout: &'static str, pub delete: &'static str, pub sure: &'static str, pub recent_replies: &'static str,
    pub page: &'static str, pub by: &'static str, pub rules: &'static str, pub cap: &'static str, pub cap_hint: &'static str,
    pub guide: &'static str,
}

pub static L_TH: L = L {
    title: "ชุมชนคนรัก Rust", lead: "ถาม ตอบ และแบ่งปันความรู้เรื่อง Rust และ Phai Studio ใครก็เขียนได้ ไม่ต้องสมัคร", close: "ปิด",
    topics: "กระทู้", replies: "ตอบ", views: "อ่าน", latest: "กระทู้ล่าสุด", new: "ตั้งกระทู้ใหม่", none: "ยังไม่มีกระทู้ในหมวดนี้ เริ่มเป็นคนแรกได้เลย",
    name: "ชื่อ (ไม่ใส่ก็ได้)", subject: "หัวข้อ", body: "รายละเอียด", reply: "ตอบกระทู้", send: "ส่ง", post: "ตั้งกระทู้", group: "หมวด",
    anon: "ไม่ระบุชื่อ", code: "ใส่โค้ดระหว่าง ``` สองชุด จะขึ้นเป็นกรอบโค้ด", back: "กลับไปหน้ารวม", home: "หน้าหลัก", all: "ทุกหมวด",
    not_found: "ไม่พบกระทู้นี้ อาจถูกลบไปแล้ว", admin: "หลังบ้าน", login: "เข้าสู่ระบบ", user: "ผู้ใช้", pass: "รหัสผ่าน", logout: "ออกจากระบบ", delete: "ลบ", sure: "ลบจริงไหม?",
    recent_replies: "คำตอบล่าสุด", page: "หน้า", by: "โดย", rules: "เขียนอย่างสุภาพ ข้อความที่ไม่เหมาะสมจะถูกลบ",
    cap: "คำถามกันสแปม", cap_hint: "ตอบเป็นตัวเลข", guide: "คู่มือ",
};

pub static L_EN: L = L {
    title: "Rust Lovers Community", lead: "Ask, answer and share what you know about Rust and Phai Studio - anyone may write, no sign-up.", close: "Close",
    topics: "topics", replies: "replies", views: "views", latest: "Latest topics", new: "New topic", none: "No topic here yet - start the first.",
    name: "Name (optional)", subject: "Subject", body: "Details", reply: "Reply", send: "Send", post: "Post topic", group: "Group",
    anon: "Anonymous", code: "Put code between two ``` lines to show it as code", back: "All groups", home: "Home", all: "All groups",
    not_found: "No such topic - it may have been deleted", admin: "Back office", login: "Sign in", user: "User", pass: "Password", logout: "Sign out", delete: "Delete", sure: "Delete it?",
    recent_replies: "Latest replies", page: "Page", by: "by", rules: "Be kind - what is not fit will be deleted",
    cap: "Anti-spam question", cap_hint: "answer with a number", guide: "Guide",
};

pub fn l(req: &Request) -> &'static L {
    if en(req) {
        &L_EN
    } else {
        &L_TH
    }
}

/// What went wrong with a post, said on the page it came back to (`?e=`), in its language.
pub fn error_text(req: &Request) -> Option<&'static str> {
    let th = !en(req);
    Some(match req.query("e")? {
        "many" => if th { "ส่งบ่อยเกินไป รอสักครู่แล้วลองใหม่" } else { "Too many posts - wait a little and try again" },
        "fast" => if th { "ส่งเร็วเกินไป ลองอีกครั้ง" } else { "Sent too quickly - try again" },
        "empty" => if th { "ใส่หัวข้อและรายละเอียดก่อนส่ง" } else { "Give a subject and some details first" },
        "links" => if th { "ใส่ลิงก์ได้ไม่เกิน 3 ลิงก์" } else { "At most 3 links in a post" },
        "stale" => if th { "หน้านี้เปิดไว้นานเกินไป ลองส่งอีกครั้ง" } else { "This page was open too long - send it again" },
        "cap" => if th { "คำตอบคำถามกันสแปมไม่ถูก ลองข้อใหม่" } else { "The anti-spam answer was wrong - try the new one" },
        "admin" => if th { "หมวดนี้ตั้งกระทู้ได้เฉพาะผู้ดูแล" } else { "Only the back office starts topics here" },
        "wrong" => if th { "ผู้ใช้หรือรหัสผ่านไม่ถูก" } else { "Wrong user or password" },
        "locked" => if th { "ลองผิดหลายครั้ง รอสักครู่แล้วลองใหม่" } else { "Too many tries - wait a while and try again" },
        _ => return None,
    })
}

/// The back office's name in this session, when signed in.
pub fn admin(req: &Request) -> Option<String> {
    req.session("board_admin")
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// `5 นาทีที่แล้ว`, `2 days ago`, or the date after 30 days.
pub fn ago(req: &Request, at: i64) -> String {
    let th = !en(req);
    let d = now() - at;
    if d < 60 {
        return (if th { "เมื่อสักครู่" } else { "just now" }).to_string();
    }
    if d < 3600 {
        return if th { format!("{} นาทีที่แล้ว", d / 60) } else { format!("{} min ago", d / 60) };
    }
    if d < 86400 {
        return if th { format!("{} ชั่วโมงที่แล้ว", d / 3600) } else { format!("{} h ago", d / 3600) };
    }
    if d < 86400 * 30 {
        return if th { format!("{} วันที่แล้ว", d / 86400) } else { format!("{} days ago", d / 86400) };
    }
    let (y, m, dd) = civil(at.div_euclid(86400));
    if th {
        format!("{dd:02}/{m:02}/{y}")
    } else {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        format!("{dd:02} {} {y}", MONTHS[(m as usize).clamp(1, 12) - 1])
    }
}

/// Days since 1970 to (year, month, day) (Howard Hinnant's civil_from_days).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#039;"),
            c => o.push(c),
        }
    }
    o
}

/// A post's words for the page: plain text, its lines kept, links made links, ``` blocks as code.
pub fn text(s: &str) -> Html {
    let mut html = String::new();
    for (i, p) in s.split("```").enumerate() {
        if i % 2 == 1 {
            html.push_str("<pre class=\"code\"><code>");
            html.push_str(&esc(p.trim_matches(|c| c == '\r' || c == '\n')));
            html.push_str("</code></pre>");
            continue;
        }
        if p.trim_matches(|c| c == '\r' || c == '\n').is_empty() {
            continue;
        }
        let t = esc(p);
        // links: http:// or https:// up to a space or an escaped < > " ' (as the PHP's [^\s<>"'])
        let mut rest = t.as_str();
        while let Some(at) = rest.find("http") {
            let tail = &rest[at..];
            let scheme = if tail.starts_with("https://") { 8 } else if tail.starts_with("http://") { 7 } else { 0 };
            let end = if scheme > 0 { link_end(tail) } else { 0 };
            if end <= scheme {
                push_lines(&mut html, &rest[..at + 4]);
                rest = &rest[at + 4..];
                continue;
            }
            push_lines(&mut html, &rest[..at]);
            let url = &tail[..end];
            html.push_str(&format!("<a href=\"{url}\" rel=\"nofollow ugc noopener\" target=\"_blank\">{url}</a>"));
            rest = &tail[end..];
        }
        push_lines(&mut html, rest);
    }
    Html::trusted(html)
}

/// Text with a `<br />` before each line break, as PHP's nl2br.
fn push_lines(html: &mut String, t: &str) {
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' || c == '\n' {
            html.push_str("<br />");
            html.push(c);
            if c == '\r' && chars.peek() == Some(&'\n') {
                html.push(chars.next().unwrap_or('\n'));
            }
        } else {
            html.push(c);
        }
    }
}

/// The link's end in escaped text: a space, or `&lt;` `&gt;` `&quot;` `&#039;`.
pub fn link_end(t: &str) -> usize {
    let mut i = 0;
    while i < t.len() {
        let r = &t[i..];
        let c = r.chars().next().unwrap_or(' ');
        if c.is_whitespace() || r.starts_with("&lt;") || r.starts_with("&gt;") || r.starts_with("&quot;") || r.starts_with("&#039;") {
            return i;
        }
        i += c.len_utf8();
    }
    t.len()
}

// ---- the anti-spam question -----------------------------------------------------------------

/// Kept in the session as `t:answer` pairs, the last 20 forms' answers.
fn caps(req: &Request) -> Vec<(String, u32)> {
    req.session("cap")
        .unwrap_or_default()
        .split(';')
        .filter_map(|p| p.split_once(':').and_then(|(t, a)| Some((t.to_string(), a.parse().ok()?))))
        .collect()
}

fn keep_caps(req: &Request, list: &[(String, u32)]) {
    let from = list.len().saturating_sub(20);
    req.set_session("cap", list[from..].iter().map(|(t, a)| format!("{t}:{a}")).collect::<Vec<_>>().join(";"));
}

fn random_below(n: u64) -> u64 {
    let t = phs::secure::token();
    let x = t.bytes().fold(0u64, |h, b| h.wrapping_mul(131).wrapping_add(b as u64));
    x % n
}

/// A form's time (when it was shown, ×100 plus a random two digits: the key its answer is kept
/// under) and its question: two numbers in words, added.
pub fn question(req: &Request) -> (String, String) {
    let stamp = now() * 100 + random_below(100) as i64;
    let a = 1 + random_below(9) as u32;
    let b = 1 + random_below(9) as u32;
    let mut list = caps(req);
    list.push((stamp.to_string(), a + b));
    keep_caps(req, &list);
    const TH: [&str; 10] = ["ศูนย์", "หนึ่ง", "สอง", "สาม", "สี่", "ห้า", "หก", "เจ็ด", "แปด", "เก้า"];
    const EN: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    let q = if en(req) {
        format!("What is {} plus {}?", EN[a as usize], EN[b as usize])
    } else {
        format!("{} บวก {} เท่ากับเท่าไร?", TH[a as usize], TH[b as usize])
    };
    (stamp.to_string(), q)
}

/// The form a page shows: its time and question, made once for the page.
pub struct Form {
    pub stamp: String,
    pub question: String,
    pub saved_name: String,
}

pub fn form(req: &Request) -> Form {
    let (stamp, question) = if admin(req).is_some() { (format!("{}", now() * 100), String::new()) } else { question(req) };
    Form { stamp, question, saved_name: req.cookie("board_name").unwrap_or_default() }
}

// ---- posting --------------------------------------------------------------------------------

form! {
    pub struct Post {
        grp: Option<String>,
        title: Option<String>,
        body: Option<String>,
        name: Option<String>,
        t: Option<String>,
        cap: Option<String>,
        website: Option<String>,
    }
}

fn cut(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}

fn ip(req: &Request) -> String {
    req.ip().map(|i| i.to_string()).unwrap_or_default().chars().take(45).collect()
}

/// A post's checks: a person (the hidden field empty, a few seconds on the page, not a robot), not
/// too often from one address, its words within bounds. `Err(code)` for `?e=`.
fn check(req: &Request, db: &Db, f: &Post, body: &str, title: &str) -> std::result::Result<(), &'static str> {
    if f.website.as_deref().unwrap_or("") != "" || is_bot(req) {
        return Err("fast");
    }
    let shown: i64 = f.t.as_deref().unwrap_or("").trim().parse().unwrap_or(0);
    let at = shown / 100;
    if shown <= 0 || now() - at < 3 {
        return Err("fast");
    }
    if now() - at > 86400 {
        return Err("stale");
    }
    if body.trim().is_empty() || title.trim().is_empty() {
        return Err("empty");
    }
    let lower = body.to_ascii_lowercase();
    if lower.matches("http://").count() + lower.matches("https://").count() > 3 {
        return Err("links");
    }
    let admin = admin(req).is_some();
    if !admin {
        let mut list = caps(req);
        let want = list.iter().position(|(t, _)| *t == shown.to_string()).map(|i| list.remove(i).1);
        keep_caps(req, &list);
        let got: String = f
            .cap
            .as_deref()
            .unwrap_or("")
            .trim()
            .chars()
            .map(|c| match c {
                '๐'..='๙' => char::from(b'0' + (c as u32 - '๐' as u32) as u8),
                c => c,
            })
            .collect();
        if want.is_none_or(|w| got != w.to_string()) {
            return Err("cap");
        }
        let n: i64 = db.0.value("SELECT COUNT(*) FROM posts WHERE ip = ? AND at > ?", &[&ip(req), &(now() - 600)]).ok().flatten().unwrap_or(0);
        if n >= 5 {
            return Err("many");
        }
    }
    Ok(())
}

/// The name a post is signed with, and the cookie that remembers it (a year).
fn signed(req: &Request, f: &Post) -> String {
    let n = cut(f.name.as_deref().unwrap_or(""), 40);
    if n.is_empty() {
        l(req).anon.to_string()
    } else {
        n
    }
}

fn remember(req: &Request, r: Reply, n: &str) -> Reply {
    if n == l(req).anon {
        return r;
    }
    let mut v = String::new();
    for b in n.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            v.push(b as char);
        } else {
            v.push_str(&format!("%{b:02X}"));
        }
    }
    r.with("Set-Cookie", &format!("board_name={v}; Max-Age=31536000; Path=/; SameSite=Lax"))
}

/// Back to `page` with the form open and what went wrong.
fn again(page: &str, code: &str) -> Reply {
    let sep = if page.contains('?') { '&' } else { '?' };
    Reply::redirect(&format!("{page}{sep}write=1&e={code}"))
}

/// A new topic, from the board's front page or a group's (`back`: where it came from).
pub fn post_topic(req: &Request, db: &Db, f: Post, back: &str) -> Result<Reply> {
    let grp = f.grp.clone().unwrap_or_default();
    let title = cut(f.title.as_deref().unwrap_or(""), 120);
    let body = cut(f.body.as_deref().unwrap_or(""), 8000);
    let Some(g) = group(req, &grp) else { return Ok(again(back, "empty")) };
    if let Err(code) = check(req, db, &f, &body, &title) {
        return Ok(again(back, code));
    }
    let admin = admin(req).is_some();
    if g.admin && !admin {
        return Ok(again(back, "admin"));
    }
    let n = if admin && f.name.as_deref().unwrap_or("").trim().is_empty() { "Phai Studio".to_string() } else { signed(req, &f) };
    let at = now();
    let ip = ip(req);
    let id: i64 = db.0.transaction(|| {
        db.0.execute("INSERT INTO topics (grp, title, body, name, ip, at, last_at) VALUES (?, ?, ?, ?, ?, ?, ?)", &[&grp, &title, &body, &n, &ip, &at, &at])?;
        let id = db.0.last_insert_id()?;
        db.0.execute("INSERT INTO posts (ip, at) VALUES (?, ?)", &[&ip, &at])?;
        Ok(id)
    })?;
    Ok(remember(req, Reply::redirect(&format!("/board/t/{id}")), &n))
}

/// A reply to topic `id`.
pub fn post_reply_to(req: &Request, db: &Db, f: Post, id: i64) -> Result<Reply> {
    let back = format!("/board/t/{id}");
    let body = cut(f.body.as_deref().unwrap_or(""), 8000);
    if let Err(code) = check(req, db, &f, &body, "x") {
        return Ok(again(&back, code));
    }
    let exists: i64 = db.0.value("SELECT COUNT(*) FROM topics WHERE id = ?", &[&id])?.unwrap_or(0);
    if exists != 1 {
        return Err(not_found());
    }
    let n = signed(req, &f);
    let at = now();
    let ip = ip(req);
    let rid: i64 = db.0.transaction(|| {
        db.0.execute("INSERT INTO replies (topic, body, name, ip, at) VALUES (?, ?, ?, ?, ?)", &[&id, &body, &n, &ip, &at])?;
        let rid = db.0.last_insert_id()?;
        db.0.execute("UPDATE topics SET replies = replies + 1, last_at = ? WHERE id = ?", &[&at, &id])?;
        db.0.execute("INSERT INTO posts (ip, at) VALUES (?, ?)", &[&ip, &at])?;
        db.0.execute("DELETE FROM posts WHERE at < ?", &[&(at - 86400)])?;
        Ok(rid)
    })?;
    Ok(remember(req, Reply::redirect(&format!("/board/t/{id}#r{rid}")), &n))
}

// ---- reading --------------------------------------------------------------------------------

pub struct Topic {
    pub id: i64,
    pub grp: String,
    pub title: String,
    pub body: String,
    pub name: String,
    pub ip: String,
    pub at: i64,
    pub last_at: i64,
    pub replies: i64,
    pub views: i64,
}

pub struct ReplyRow {
    pub id: i64,
    pub topic: i64,
    pub title: String,
    pub body: String,
    pub name: String,
    pub ip: String,
    pub at: i64,
}

fn topic_of(r: &phs_db::Row) -> Result<Topic> {
    Ok(Topic {
        id: r.get("id")?,
        grp: r.get("grp")?,
        title: r.get("title")?,
        body: r.get("body")?,
        name: r.get("name")?,
        ip: r.get("ip")?,
        at: r.get("at")?,
        last_at: r.get("last_at")?,
        replies: r.get("replies")?,
        views: r.get("views")?,
    })
}

impl Db {
    pub fn latest(&self, n: i64) -> Result<Vec<Topic>> {
        self.0.rows("SELECT id, grp, title, body, name, ip, at, last_at, replies, views FROM topics ORDER BY last_at DESC LIMIT ?", &[&n])?.iter().map(topic_of).collect()
    }
    pub fn newest(&self, n: i64) -> Result<Vec<Topic>> {
        self.0.rows("SELECT id, grp, title, body, name, ip, at, last_at, replies, views FROM topics ORDER BY at DESC LIMIT ?", &[&n])?.iter().map(topic_of).collect()
    }
    pub fn in_group(&self, grp: &str, n: i64, skip: i64) -> Result<Vec<Topic>> {
        self.0.rows("SELECT id, grp, title, body, name, ip, at, last_at, replies, views FROM topics WHERE grp = ? ORDER BY last_at DESC LIMIT ? OFFSET ?", &[&grp, &n, &skip])?.iter().map(topic_of).collect()
    }
    pub fn topic(&self, id: i64) -> Result<Option<Topic>> {
        self.0.row("SELECT id, grp, title, body, name, ip, at, last_at, replies, views FROM topics WHERE id = ?", &[&id])?.as_ref().map(topic_of).transpose()
    }
    /// How many topics each group has.
    pub fn group_counts(&self) -> Result<Vec<(String, i64)>> {
        self.0.rows("SELECT grp, COUNT(*) AS n FROM topics GROUP BY grp", &[])?.iter().map(|r| Ok((r.get("grp")?, r.get("n")?))).collect()
    }
    pub fn seen(&self, id: i64) -> Result<()> {
        self.0.execute("UPDATE topics SET views = views + 1 WHERE id = ?", &[&id])?;
        Ok(())
    }
    pub fn replies_of(&self, id: i64) -> Result<Vec<ReplyRow>> {
        self.0
            .rows("SELECT id, topic, body, name, ip, at FROM replies WHERE topic = ? ORDER BY id", &[&id])?
            .iter()
            .map(|r| Ok(ReplyRow { id: r.get("id")?, topic: r.get("topic")?, title: String::new(), body: r.get("body")?, name: r.get("name")?, ip: r.get("ip")?, at: r.get("at")? }))
            .collect()
    }
    pub fn newest_replies(&self, n: i64) -> Result<Vec<ReplyRow>> {
        self.0
            .rows("SELECT r.id AS id, r.topic AS topic, t.title AS title, r.body AS body, r.name AS name, r.ip AS ip, r.at AS at FROM replies r JOIN topics t ON t.id = r.topic ORDER BY r.at DESC LIMIT ?", &[&n])?
            .iter()
            .map(|r| Ok(ReplyRow { id: r.get("id")?, topic: r.get("topic")?, title: r.get("title")?, body: r.get("body")?, name: r.get("name")?, ip: r.get("ip")?, at: r.get("at")? }))
            .collect()
    }
    /// The back office deletes a topic (with its replies) or a reply.
    pub fn delete(&self, kind: &str, id: i64) -> Result<()> {
        self.0.transaction(|| {
            if kind == "topic" {
                self.0.execute("DELETE FROM replies WHERE topic = ?", &[&id])?;
                self.0.execute("DELETE FROM topics WHERE id = ?", &[&id])?;
            } else {
                let topic: i64 = self.0.value("SELECT topic FROM replies WHERE id = ?", &[&id])?.unwrap_or(0);
                self.0.execute("DELETE FROM replies WHERE id = ?", &[&id])?;
                self.0.execute("UPDATE topics SET replies = (SELECT COUNT(*) FROM replies WHERE topic = ?) WHERE id = ?", &[&topic, &topic])?;
            }
            Ok(())
        })
    }
}

/// The first 200 letters, for the back office's list.
pub fn excerpt(s: &str) -> String {
    s.chars().take(200).collect()
}

// ---- the back office ------------------------------------------------------------------------

form! {
    pub struct SignIn {
        user: Option<String>,
        pass: Option<String>,
    }
}

form! {
    pub struct Delete {
        kind: Option<String>,
        id: Option<String>,
        back: Option<String>,
    }
}

/// Whether `pass` is `user`'s, from `board-admins` in the data folder.
fn right(user: &str, pass: &str) -> bool {
    let dir = std::env::var_os("PHS_DATA").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("data"));
    let Ok(list) = std::fs::read_to_string(dir.join("board-admins")) else { return false };
    for line in list.lines() {
        let Some((name, hash)) = line.trim().split_once(':') else { continue };
        if name != user || user.is_empty() {
            continue;
        }
        if hash.starts_with("$2") {
            return phs::php::hash::password_verify(&[phs::php::v(pass), phs::php::v(hash)]).truthy();
        }
        return phs::secure::verify_password(pass, hash);
    }
    // the same work for a name not there, so the time does not tell who is an admin
    let _ = phs::secure::verify_password(pass, "$6$rounds=100000$aaaaaaaaaaaaaaaa$x");
    false
}

pub fn login(req: &Request, f: SignIn) -> Reply {
    let user = f.user.as_deref().unwrap_or("").trim().to_string();
    let pass = f.pass.unwrap_or_default();
    match req.login(&user, || right(&user, &pass)) {
        Login_::Signed => {
            req.set_session("board_admin", user);
            Reply::redirect("/board/admin")
        }
        Login_::Wait(_) => Reply::redirect("/board/admin?e=locked"),
        Login_::Wrong => Reply::redirect("/board/admin?e=wrong"),
    }
}

use phs::Login as Login_;

pub fn logout(req: &Request) -> Reply {
    req.end_session();
    Reply::redirect("/board")
}

pub fn delete(req: &Request, db: &Db, f: Delete) -> Result<Reply> {
    if admin(req).is_none() {
        return Ok(Reply::redirect("/board/admin"));
    }
    let id: i64 = f.id.as_deref().unwrap_or("").parse().unwrap_or(0);
    db.delete(f.kind.as_deref().unwrap_or(""), id)?;
    // back to a page of the board only
    let back = f.back.unwrap_or_default();
    Ok(Reply::redirect(if back.starts_with("/board") && !back.contains("//") { &back } else { "/board/admin" }))
}

/// The board's form, in a window over the page so the page itself shows the topics: opened by a
/// button with data-open="write", and at once when the last send failed or the link asks (?write=1).
/// `topic`: a new topic (its group, a subject) rather than a reply; `grp`: the group chosen first.
pub struct Write {
    pub heading: &'static str,
    pub topic: bool,
    pub grp: String,
    pub form: Form,
}

pub fn write_part(req: &Request, heading: &'static str, topic: bool, grp: &str) -> Write {
    Write { heading, topic, grp: grp.to_string(), form: form(req) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(s: &str) -> String {
        text(s).as_str().to_string()
    }

    #[test]
    fn a_post_is_text_with_its_links_and_code() {
        assert_eq!(html("a <b>\nb"), "a &lt;b&gt;<br />\nb");
        assert_eq!(html("see https://x.org/a?b=1&c=2 ok"), "see <a href=\"https://x.org/a?b=1&amp;c=2\" rel=\"nofollow ugc noopener\" target=\"_blank\">https://x.org/a?b=1&amp;c=2</a> ok");
        // a link ends at an escaped quote or bracket, never carries one into href
        assert_eq!(html("https://x.org\"onmouseover=1"), "<a href=\"https://x.org\" rel=\"nofollow ugc noopener\" target=\"_blank\">https://x.org</a>&quot;onmouseover=1");
        assert_eq!(html("http:// alone, httpx"), "http:// alone, httpx");
        assert_eq!(html("```\n<x>\n```"), "<pre class=\"code\"><code>&lt;x&gt;</code></pre>");
        assert_eq!(html("ไทย\r\nบรรทัด"), "ไทย<br />\r\nบรรทัด");
    }

    #[test]
    fn dates_from_days() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_805), (2026, 12, 18));
    }
}
