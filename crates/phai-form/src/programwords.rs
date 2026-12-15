//! A program's own words (its messages, the menus and windows it fills in its code), collected for a string table
//! in another language: `phai-studio --program-words en <crate>` writes `<crate>/<name>.en.phs` (docs/phaiform.md
//! "ตารางคำ"). Each Thai text in the program's code, outside its tests, is a line keyed by the text itself
//! (`phai_surface::words::text_key`); a text with holes (a format string, `พบ {n} รายการ`) is a pattern, its Thai
//! kept under `<key>.th` so the program can read the values back (`phai_surface::words::say_in`).
//!
//! 2026-12-15, phai-office's session (เอกสารไผ่ in English: 424 messages and the menus it builds were Thai still).

use phai_surface::words::{escape, has_thai, parse, pattern_key, pieces, text_key, Piece};

/// One of a program's texts: its words as the program has them at run time, and whether it is a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub words: String,
    pub pattern: bool,
}

/// `src` with each test module (`#[cfg(test)] mod x { ... }`) left out.
fn without_tests(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(at) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..at]);
        let after = &rest[at + "#[cfg(test)]".len()..];
        let t = after.trim_start();
        let t = t.strip_prefix("pub").map(str::trim_start).unwrap_or(t);
        let Some(m) = t.strip_prefix("mod").filter(|m| m.starts_with(char::is_whitespace)) else {
            out.push_str("#[cfg(test)]");
            rest = after;
            continue;
        };
        let Some(open) = m.find(['{', ';']) else { break };
        if m.as_bytes()[open] == b';' {
            rest = &m[open + 1..];
            continue;
        }
        // to the matching brace, past strings, chars and comments
        let body = &m[open + 1..];
        let end = skip_block(body);
        rest = &body[end..];
    }
    out.push_str(rest);
    out
}

/// Where the block that `s` is inside of ends (just past its `}`), strings, chars and comments not counted.
fn skip_block(s: &str) -> usize {
    let b = s.as_bytes();
    let (mut depth, mut i) = (1usize, 0usize);
    while i < b.len() {
        match b[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            b'"' | b'r' if literal_at(s, i).is_some() => {
                i = literal_at(s, i).map(|l| l.1).unwrap_or(i + 1);
                continue;
            }
            b'\'' => {
                i = char_end(b, i);
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = s[i..].find('\n').map(|n| i + n).unwrap_or(b.len());
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = s[i + 2..].find("*/").map(|n| i + n + 4).unwrap_or(b.len());
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// Past a char literal at `i` (`'a'`, `'\n'`, `'\u{e01}'`), or one byte on for a lifetime (`'a`).
fn char_end(b: &[u8], i: usize) -> usize {
    if b.get(i + 1) == Some(&b'\\') {
        let mut j = i + 2;
        while j < b.len() && b[j] != b'\'' && j < i + 12 {
            j += 1;
        }
        return if b.get(j) == Some(&b'\'') { j + 1 } else { i + 1 };
    }
    // one character (up to 4 bytes) then a quote
    for len in 1..=4 {
        if b.get(i + 1 + len) == Some(&b'\'') {
            return i + 2 + len;
        }
    }
    i + 1
}

/// A string literal starting at byte `i` (`"..."`, `r"..."`, `r#"..."#`, and with `b`/`c` before them not counted):
/// its words as the program has them, and where it ends. None when no literal starts there.
fn literal_at(s: &str, i: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    // a raw string: r, hashes, a quote; not the r ending a name (`for"`: never in Rust, `bar"`: never)
    if b[i] == b'r' {
        if i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_') {
            return None;
        }
        let mut j = i + 1;
        while b.get(j) == Some(&b'#') {
            j += 1;
        }
        if b.get(j) != Some(&b'"') {
            return None;
        }
        let close = format!("\"{}", "#".repeat(j - i - 1));
        let start = j + 1;
        let end = s[start..].find(&close)? + start;
        return Some((s[start..end].to_string(), end + close.len()));
    }
    if b[i] != b'"' {
        return None;
    }
    let mut out = String::new();
    let mut it = s[i + 1..].char_indices();
    while let Some((k, c)) = it.next() {
        match c {
            '"' => return Some((out, i + 1 + k + 1)),
            '\\' => match it.next().map(|x| x.1) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('0') => out.push('\0'),
                Some('u') => {
                    let mut hex = String::new();
                    for (_, c) in it.by_ref() {
                        if c == '}' {
                            break;
                        }
                        if c != '{' {
                            hex.push(c);
                        }
                    }
                    if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        out.push(c);
                    }
                }
                // a line ended in the literal: the next line's leading spaces are not in it
                Some('\n') => {
                    let spaces = it.clone().take_while(|(_, c)| c.is_whitespace()).count();
                    for _ in 0..spaces {
                        it.next();
                    }
                }
                Some(c) => out.push(c),
                None => return None,
            },
            _ => out.push(c),
        }
    }
    None
}

/// The Thai texts of a program's source file, outside its tests and comments, in order (each once).
pub fn texts_of(src: &str) -> Vec<Text> {
    let src = without_tests(src);
    let b = src.as_bytes();
    let mut out: Vec<Text> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = src[i..].find('\n').map(|n| i + n).unwrap_or(b.len());
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = src[i + 2..].find("*/").map(|n| i + n + 4).unwrap_or(b.len());
            }
            b'\'' => i = char_end(b, i),
            b'"' | b'r' => match literal_at(&src, i) {
                Some((words, end)) => {
                    // a byte string (`b"..."`) is no words for people
                    let bytes = i > 0 && b[i - 1] == b'b' && !(i > 1 && (b[i - 2].is_ascii_alphanumeric() || b[i - 2] == b'_'));
                    if !bytes && has_thai(&words) && !out.iter().any(|t| t.words == words) {
                        let pattern = pieces(&words).is_some_and(|p| p.iter().any(|x| matches!(x, Piece::Hole(h) if is_hole(h))));
                        out.push(Text { words, pattern });
                    }
                    i = end;
                }
                None => i += 1,
            },
            _ => i += 1,
        }
    }
    out
}

/// Whether `h` is a format string's hole (`{}`, `{n}`, `{0}`, `{:.1}`, `{name:>3}`), not braces in words.
fn is_hole(h: &str) -> bool {
    let inner = &h[1..h.len() - 1];
    let name = inner.split(':').next().unwrap_or("");
    name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !inner.contains(char::is_whitespace)
}

/// A program's table in `lang` for `texts`: each text's Thai as a note over its line, a pattern's Thai under
/// `<key>.th`; the words of `old` kept, keys no text has any more moved to the end.
pub fn write_table(name: &str, lang: &str, texts: &[Text], old: Option<&str>) -> String {
    let parsed = old.map(parse).unwrap_or_default();
    let mut o = format!("# {name}'s own words in {lang}: key = words, a line each (phai-studio --program-words, docs/phaiform.md \"ตารางคำ\").\n");
    o.push_str("# A key is made from the Thai text. A pattern's `.th` line is its Thai with its holes ({n}, {}):\n");
    o.push_str("# leave it as it is, and write the same holes in its words. An empty one shows the Thai.\n\n");
    let mut keys = std::collections::HashSet::new();
    for t in texts {
        o.push_str(&format!("# {}\n", escape(&t.words)));
        if t.pattern {
            let k = pattern_key(&t.words);
            o.push_str(&format!("{k}.th = {}\n", escape(&t.words)));
            o.push_str(&format!("{k} = {}\n", parsed.get(&k).map(escape).unwrap_or_default()));
            keys.insert(format!("{k}.th"));
            keys.insert(k);
        } else {
            let k = text_key(&t.words);
            o.push_str(&format!("{k} = {}\n", parsed.get(&k).map(escape).unwrap_or_default()));
            keys.insert(k);
        }
    }
    let stale: Vec<&(String, String)> = parsed.words.iter().filter(|(k, v)| !keys.contains(k) && !v.is_empty() && !k.ends_with(".th")).collect();
    if !stale.is_empty() {
        o.push_str("\n# The program has these no more:\n");
        for (k, v) in stale {
            o.push_str(&format!("{k} = {}\n", escape(v)));
        }
    }
    o
}

/// How many of `texts` the table `src` has no words for.
pub fn missing(texts: &[Text], src: &str) -> usize {
    let p = parse(src);
    texts
        .iter()
        .filter(|t| {
            let k = if t.pattern { pattern_key(&t.words) } else { text_key(&t.words) };
            p.get(&k).is_none_or(str::is_empty)
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_s_thai_is_found_outside_its_tests_and_comments() {
        let src = r##"
fn say() {
    self.say("บันทึกแล้ว"); // "ในหมายเหตุ"
    let n = 3;
    self.say(&format!("พบ {n} รายการ ใน {} หน้า", 2));
    let c = '"';
    let raw = r#"ดิบ "ใน" ราว"#;
    let english = "saved";
    /* "ในก้อนหมายเหตุ" */
    let again = "บันทึกแล้ว";
    let brace = "วงเล็บ {{ไม่ใช่ช่อง}}";
    let esc = "บรรทัด\nสอง \u{0E01}";
}
#[cfg(test)]
mod tests {
    fn t() { assert_eq!(x, "ในเทสต์ { ไม่ปิด"); }
}
fn after() { say("หลังเทสต์"); }
"##;
        let t = texts_of(src);
        let words: Vec<&str> = t.iter().map(|t| t.words.as_str()).collect();
        assert_eq!(words, ["บันทึกแล้ว", "พบ {n} รายการ ใน {} หน้า", "ดิบ \"ใน\" ราว", "วงเล็บ {{ไม่ใช่ช่อง}}", "บรรทัด\nสอง ก", "หลังเทสต์"]);
        assert_eq!(t.iter().filter(|t| t.pattern).map(|t| t.words.as_str()).collect::<Vec<_>>(), ["พบ {n} รายการ ใน {} หน้า"]);
        // the table: a line each, a pattern's Thai kept; words given before are kept
        let table = write_table("x", "en", &t, None);
        let k = pattern_key("พบ {n} รายการ ใน {} หน้า");
        assert!(table.contains(&format!("{k}.th = พบ {{n}} รายการ ใน {{}} หน้า\n{k} = \n")), "{table}");
        assert_eq!(missing(&t, &table), 6);
        let filled = table.replace(&format!("{} = \n", text_key("บันทึกแล้ว")), &format!("{} = Saved\n", text_key("บันทึกแล้ว")));
        assert_eq!(missing(&t, &filled), 5);
        let again = write_table("x", "en", &t[1..], Some(&filled));
        assert!(again.contains("# The program has these no more:") && again.contains("= Saved"), "{again}");
        // what the program reads back
        let parsed = phai_surface::words::parse(&filled.replace(&format!("{k} = \n"), &format!("{k} = Found {{n}} items on {{}} pages\n")));
        let rows: Vec<(&'static str, &'static str)> = parsed.words.into_iter().map(|(a, b)| (&*Box::leak(a.into_boxed_str()), &*Box::leak(b.into_boxed_str()))).collect();
        let tab: phai_surface::words::Table = Box::leak(rows.into_boxed_slice());
        assert_eq!(phai_surface::words::say_in(Some(tab), "พบ 7 รายการ ใน 2 หน้า"), "Found 7 items on 2 pages");
        assert_eq!(phai_surface::words::say_in(Some(tab), "บันทึกแล้ว"), "Saved");
    }
}
