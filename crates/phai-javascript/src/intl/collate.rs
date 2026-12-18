//! The Unicode Collation Algorithm (UTS #10) with CLDR's root order (LDML part 5) and the
//! tailorings in `data/collation.z` (`tools/gen_collation.py`): Thai (the Royal Institute order,
//! Thai first among scripts, punctuation ignored by default) and German phonebook.
//!
//! Text is put in NFD, then cut into collation elements (longest contraction first, then the
//! discontiguous matches of S2.1.1-3), implicit weights for what the table leaves out (S2.2,
//! 10.1.3). Weights are kept scaled (each of the table's by 256) so a tailoring can place a
//! character between two of the table's neighbours. Comparison goes level by level (primary;
//! secondary; case; tertiary) without building whole sort keys; all of it linear in the length.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::inflate::inflate;
use super::normalize::{ccc, code_points, decompose};

static COLLATION_Z: &[u8] = include_bytes!("data/collation.z");

const SCALE: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ce {
    pub p: u32,
    pub s: u32,
    pub t: u32,
    pub var: bool,
}

const COMMON_S: u32 = 0x20 << SCALE;
const COMMON_T: u32 = 0x02 << SCALE;

/// A table of collation elements: single code points, and contractions by their first one
/// (longest first).
#[derive(Default, Clone)]
pub struct Table {
    single: HashMap<u32, Vec<Ce>>,
    contractions: HashMap<u32, Vec<(Vec<u32>, Vec<Ce>)>>,
}

impl Table {
    fn insert(&mut self, cps: &[u32], ces: Vec<Ce>) {
        if cps.len() == 1 {
            self.single.insert(cps[0], ces);
        } else {
            let list = self.contractions.entry(cps[0]).or_default();
            list.retain(|(rest, _)| rest[..] != cps[1..]);
            list.push((cps[1..].to_vec(), ces));
            list.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        }
    }

    fn get_seq(&self, cps: &[u32]) -> Option<&Vec<Ce>> {
        if cps.len() == 1 {
            return self.single.get(&cps[0]);
        }
        self.contractions.get(&cps[0])?.iter().find(|(r, _)| r[..] == cps[1..]).map(|(_, c)| c)
    }
}

struct Root {
    table: Table,
    implicit: Vec<(u32, u32, u32)>,
    unified: Vec<(u32, u32)>,
    rules: HashMap<(String, String), String>,
    /// Primaries of the digits 0-9 (for numeric collation).
    digit_primaries: [u32; 10],
}

fn root() -> &'static Root {
    static R: OnceLock<Root> = OnceLock::new();
    R.get_or_init(|| {
        let bytes = inflate(COLLATION_Z, 8 << 20).expect("built-in collation data is damaged");
        let text = String::from_utf8(bytes).expect("collation data is not UTF-8");
        let mut r = Root {
            table: Table::default(),
            implicit: Vec::new(),
            unified: Vec::new(),
            rules: HashMap::new(),
            digit_primaries: [0; 10],
        };
        let hex = |s: &str| u32::from_str_radix(s, 16).unwrap_or(0);
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "E" => {
                    let cps: Vec<u32> = f[1].split(' ').map(hex).collect();
                    let ces: Vec<Ce> = f[2]
                        .split(' ')
                        .filter(|s| !s.is_empty())
                        .map(|e| {
                            let (var, e) = match e.strip_prefix('*') {
                                Some(x) => (true, x),
                                None => (false, e),
                            };
                            let mut w = e.split('.').map(hex);
                            Ce {
                                p: w.next().unwrap_or(0) << SCALE,
                                s: w.next().unwrap_or(0) << SCALE,
                                t: w.next().unwrap_or(0) << SCALE,
                                var,
                            }
                        })
                        .collect();
                    r.table.insert(&cps, ces);
                }
                "I" => r.implicit.push((hex(f[1]), hex(f[2]), hex(f[3]))),
                "U" => r.unified.push((hex(f[1]), hex(f[2]))),
                "R" => {
                    r.rules.insert((f[1].to_string(), f[2].to_string()), f[3].replace("\\n", "\n"));
                }
                _ => {}
            }
        }
        for d in 0..10u32 {
            r.digit_primaries[d as usize] = r.table.single.get(&(0x30 + d)).map(|c| c[0].p).unwrap_or(0);
        }
        r
    })
}

/// Implicit weights (UTS #10 10.1.3) for a code point the table leaves out.
fn implicit(r: &Root, c: u32) -> [Ce; 2] {
    let unified = r.unified.iter().any(|&(lo, hi)| (lo..=hi).contains(&c));
    let (aaaa, bbbb) = if unified {
        let base = if (0x4E00..=0x9FFF).contains(&c) || (0xF900..=0xFAFF).contains(&c) { 0xFB40 } else { 0xFB80 };
        (base + (c >> 15), (c & 0x7FFF) | 0x8000)
    } else if let Some(&(lo, _, base)) = r.implicit.iter().find(|&&(lo, hi, _)| (lo..=hi).contains(&c)) {
        (base, (c - lo) | 0x8000)
    } else {
        (0xFBC0 + (c >> 15), (c & 0x7FFF) | 0x8000)
    };
    [
        Ce { p: aaaa << SCALE, s: COMMON_S, t: COMMON_T, var: false },
        Ce { p: bbbb << SCALE, s: 0, t: 0, var: false },
    ]
}

/// A collator's table and settings, from a locale and its collation type.
#[derive(Clone)]
pub struct Tailoring {
    table: Table,
    /// Primaries moved by [reorder]: (from, to, by) — p in from..=to moves to p - from + by, and
    /// the primaries from `by` up to `from` move up past them.
    reorder: Option<(u32, u32, u32)>,
    pub shifted_default: bool,
}

/// The tailoring for a locale's language and a CLDR collation type ("standard", "phonebook"),
/// if the engine has it.
pub fn tailoring(language: &str, typ: &str) -> Option<&'static Tailoring> {
    static T: OnceLock<std::sync::Mutex<HashMap<(String, String), &'static Tailoring>>> = OnceLock::new();
    let r = root();
    let rules = r.rules.get(&(language.to_string(), typ.to_string()))?;
    let m = T.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let mut m = m.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = m.get(&(language.to_string(), typ.to_string())) {
        return Some(t);
    }
    // Built once per (language, type) for the life of the process: a handful at most.
    let t: &'static Tailoring = Box::leak(Box::new(build_tailoring(r, rules)));
    m.insert((language.to_string(), typ.to_string()), t);
    Some(t)
}

/// Which types a language has (besides the standard one), as CLDR names them.
pub fn has_tailoring(language: &str, typ: &str) -> bool {
    root().rules.contains_key(&(language.to_string(), typ.to_string()))
}

fn rule_tokens(text: &str) -> Vec<String> {
    // Splits rules into tokens: operators (&, <, <<, <<<, =), [settings], and text.
    let mut out = Vec::new();
    let cs: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.is_empty() {
            out.push(std::mem::take(cur));
        }
    };
    while i < cs.len() {
        let c = cs[i];
        match c {
            ' ' | '\t' | '\n' | '\r' => {
                flush(&mut cur, &mut out);
                i += 1;
            }
            '[' => {
                flush(&mut cur, &mut out);
                let mut depth = 0;
                let mut s = String::new();
                while i < cs.len() {
                    s.push(cs[i]);
                    if cs[i] == '[' {
                        depth += 1;
                    } else if cs[i] == ']' {
                        depth -= 1;
                        if depth == 0 {
                            i += 1;
                            break;
                        }
                    }
                    i += 1;
                }
                out.push(s);
            }
            '&' => {
                flush(&mut cur, &mut out);
                out.push(c.to_string());
                i += 1;
            }
            '=' => {
                flush(&mut cur, &mut out);
                i += 1;
                if cs.get(i) == Some(&'*') {
                    i += 1;
                    out.push("=*".into());
                } else {
                    out.push("=".into());
                }
            }
            '<' => {
                flush(&mut cur, &mut out);
                let mut n = 0;
                while i < cs.len() && cs[i] == '<' && n < 4 {
                    n += 1;
                    i += 1;
                }
                let mut op = "<".repeat(n);
                if cs.get(i) == Some(&'*') {
                    i += 1;
                    op.push('*');
                }
                out.push(op);
            }
            '\'' => {
                i += 1;
                while i < cs.len() && cs[i] != '\'' {
                    cur.push(cs[i]);
                    i += 1;
                }
                i += 1;
            }
            _ => {
                cur.push(c);
                i += 1;
            }
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn build_tailoring(r: &Root, rules: &str) -> Tailoring {
    let mut t = Tailoring { table: r.table.clone(), reorder: None, shifted_default: false };
    let toks = rule_tokens(rules);
    let mut last: Vec<Ce> = Vec::new();
    let mut before = false;
    let mut ignorable = false;
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i].as_str();
        i += 1;
        if tok.starts_with('[') {
            let inner = tok.trim_start_matches('[').trim_end_matches(']').trim();
            if inner == "alternate shifted" {
                t.shifted_default = true;
            } else if let Some(scr) = inner.strip_prefix("reorder ") {
                if scr.trim() == "Thai" {
                    t.reorder = thai_reorder(r);
                }
            }
            continue;
        }
        if tok == "&" {
            before = false;
            if i < toks.len() && toks[i].starts_with("[before") {
                before = true;
                i += 1;
            }
            let Some(text) = toks.get(i) else { break };
            i += 1;
            // Special reset positions (LDML part 5, 3.6): [last primary ignorable] is the
            // greatest secondary weight with no primary; [last tertiary ignorable] has no
            // weights at all (what is put equal to it is ignored). U+FDD1 before a currency
            // sign is the first primary of the currency group (CLDR's root collation), which
            // is ¤ U+00A4's.
            last = match text.as_str() {
                "[last primary ignorable]" => {
                    let s = r.table.single.values().flatten().filter(|e| e.p == 0 && e.s != 0).map(|e| e.s).max().unwrap_or(COMMON_S);
                    vec![Ce { p: 0, s, t: COMMON_T, var: false }]
                }
                "[last tertiary ignorable]" => Vec::new(),
                _ if text.starts_with('\u{FDD1}') => elements_with(r, &t.table, &[0xA4]),
                _ => {
                    let cps: Vec<u32> = decompose(&text.chars().map(|c| c as u32).collect::<Vec<_>>(), false);
                    elements_with(r, &t.table, &cps)
                }
            };
            ignorable = text == "[last tertiary ignorable]";
            continue;
        }
        // A starred operator (<*, <<*, <<<*, =*) is the plain one between each code point of
        // its text, one after another.
        let (op, star) = match tok.strip_suffix('*') {
            Some(o) => (o, true),
            None => (tok, false),
        };
        let strength = match op {
            "<" => 1,
            "<<" => 2,
            "<<<" => 3,
            "=" => 4,
            _ => continue,
        };
        let Some(text) = toks.get(i) else { break };
        i += 1;
        let items: Vec<String> = if star { text.chars().map(String::from).collect() } else { vec![text.clone()] };
        for item in items {
            let cps: Vec<u32> = decompose(&item.chars().map(|c| c as u32).collect::<Vec<_>>(), false);
            if ignorable && strength == 4 {
                // Put equal to [last tertiary ignorable]: no weights.
                if !cps.is_empty() {
                    t.table.insert(&cps, Vec::new());
                }
                continue;
            }
            if last.is_empty() {
                continue;
            }
            let mut ces = last.clone();
            let n = ces.len() - 1;
            let e = &mut ces[n];
            // Each weight of the root sits 1 << SCALE apart: a tailored one goes in the gap after
            // its reset (before it, from the gap's middle, with [before 1]).
            match strength {
                1 if before => {
                    e.p = e.p.saturating_sub(1 << (SCALE - 1));
                    e.s = COMMON_S;
                    e.t = COMMON_T;
                }
                1 => {
                    e.p += 1;
                    e.s = COMMON_S;
                    e.t = COMMON_T;
                }
                2 => {
                    e.s += 1;
                    e.t = COMMON_T;
                }
                3 => e.t += 1,
                _ => {}
            }
            // Only the first item after a [before 1] reset goes before it; the ones after follow
            // that item ("&[before 1]x < a < b" is a < b < x).
            if strength == 1 {
                before = false;
            }
            if !cps.is_empty() {
                t.table.insert(&cps, ces.clone());
            }
            last = ces;
        }
    }
    t
}

/// [reorder Thai]: the Thai letters' primaries go before the first script's (Latin's "a").
fn thai_reorder(r: &Root) -> Option<(u32, u32, u32)> {
    let mut lo = u32::MAX;
    let mut hi = 0;
    // The consonants and vowels (not the baht sign U+0E3F, a currency symbol, nor MAIYAMOK
    // U+0E46, which the root order puts among the modifier letters).
    for c in (0x0E01..=0x0E45u32).filter(|&c| c != 0x0E3F) {
        if let Some(ces) = r.table.single.get(&c) {
            for e in ces {
                if e.p != 0 && !e.var {
                    lo = lo.min(e.p);
                    hi = hi.max(e.p);
                }
            }
        }
    }
    let first = r.table.single.get(&0x61)?.first()?.p;
    if lo > hi || first >= lo {
        return None;
    }
    // Room for tailored primaries just past the last Thai one.
    Some((lo, hi + 255, first))
}

fn reorder_p(t: Option<&Tailoring>, p: u32) -> u32 {
    let Some((lo, hi, first)) = t.and_then(|t| t.reorder) else { return p };
    if (lo..=hi).contains(&p) {
        p - lo + first
    } else if (first..lo).contains(&p) {
        p + (hi - lo + 1)
    } else {
        p
    }
}

/// The collation elements of NFD text with a table (S2.1-S2.2).
fn elements_with(r: &Root, table: &Table, cps: &[u32]) -> Vec<Ce> {
    let mut out = Vec::with_capacity(cps.len() + 4);
    // Non-starters taken by a discontiguous match (S2.1.3), skipped when reached.
    let mut taken = vec![false; cps.len()];
    let mut i = 0;
    while i < cps.len() {
        if taken[i] {
            i += 1;
            continue;
        }
        let c = cps[i];
        let mut ces: Option<&Vec<Ce>> = None;
        let mut used = 1;
        if let Some(list) = table.contractions.get(&c) {
            for (rest, v) in list {
                let end = i + 1 + rest.len();
                if end <= cps.len() && cps[i + 1..end] == rest[..] && !taken[i + 1..end].contains(&true) {
                    ces = Some(v);
                    used = 1 + rest.len();
                    break;
                }
            }
            // S2.1.1-3: unblocked non-starters after the match that extend it.
            let mut matched: Vec<u32> = cps[i..i + used].to_vec();
            let mut last_cc = 0u8;
            let mut j = i + used;
            while j < cps.len() && j < i + used + 64 {
                let cc = ccc(cps[j]);
                if cc == 0 {
                    break;
                }
                if !taken[j] {
                    if last_cc < cc {
                        matched.push(cps[j]);
                        if let Some(v) = table.get_seq(&matched) {
                            ces = Some(v);
                            taken[j] = true;
                            j += 1;
                            continue;
                        }
                        matched.pop();
                    }
                    last_cc = cc;
                }
                j += 1;
            }
        }
        match ces.or_else(|| table.single.get(&c)) {
            Some(v) => out.extend_from_slice(v),
            None => out.extend(implicit(r, c)),
        }
        i += used;
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    /// base: primary only.
    Base,
    /// accent: primary and secondary.
    Accent,
    /// case: primary and case.
    Case,
    /// variant: all three (and case).
    Variant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseFirst {
    Off,
    Upper,
    Lower,
}

#[derive(Clone)]
pub struct Options {
    pub tailoring: Option<&'static Tailoring>,
    pub strength: Strength,
    pub shifted: bool,
    pub numeric: bool,
    pub case_first: CaseFirst,
}

fn is_upper_t(t: u32) -> bool {
    matches!(t >> SCALE, 0x08..=0x0C | 0x0E | 0x11 | 0x12 | 0x1D)
}

/// The elements of UTF-16 text under the options, with variable ones removed when shifted
/// and digit runs turned into numeric weights.
fn key_elements(o: &Options, units: &[u16]) -> Vec<Ce> {
    let r = root();
    let table = o.tailoring.map(|t| &t.table).unwrap_or(&r.table);
    let cps = decompose(&code_points(units), false);
    let raw = elements_with(r, table, &cps);
    let mut out = Vec::with_capacity(raw.len());
    let mut after_var = false;
    let mut i = 0;
    while i < raw.len() {
        let e = raw[i];
        if o.shifted {
            if e.var {
                after_var = true;
                i += 1;
                continue;
            }
            if e.p == 0 && after_var {
                i += 1;
                continue;
            }
            if e.p != 0 {
                after_var = false;
            }
        }
        if o.numeric && e.p != 0 {
            if let Some(_) = r.digit_primaries.iter().position(|&d| d == e.p) {
                // A run of digits: its value's length (without leading zeros), then each digit.
                let mut digits = Vec::new();
                while i < raw.len() {
                    let x = raw[i];
                    if x.p == 0 {
                        i += 1;
                        continue;
                    }
                    match r.digit_primaries.iter().position(|&d| d == x.p) {
                        Some(v) => digits.push(v as u32),
                        None => break,
                    }
                    i += 1;
                }
                let first_nz = digits.iter().position(|&d| d != 0).unwrap_or(digits.len() - 1);
                let sig = &digits[first_nz..];
                let base = r.digit_primaries[0];
                let len = sig.len() as u32;
                for b in [(len >> 16) & 0xFF, (len >> 8) & 0xFF, len & 0xFF] {
                    out.push(Ce { p: base + b, s: COMMON_S, t: COMMON_T, var: false });
                }
                for &d in sig {
                    out.push(Ce { p: base + d, s: COMMON_S, t: COMMON_T, var: false });
                }
                continue;
            }
        }
        out.push(Ce { p: if e.p != 0 { reorder_p(o.tailoring, e.p) } else { 0 }, ..e });
        i += 1;
    }
    out
}

fn cmp_level(a: &[Ce], b: &[Ce], f: impl Fn(&Ce) -> Option<u32>) -> std::cmp::Ordering {
    let mut x = a.iter().filter_map(&f);
    let mut y = b.iter().filter_map(&f);
    loop {
        match (x.next(), y.next()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(p), Some(q)) if p != q => return p.cmp(&q),
            _ => {}
        }
    }
}

/// Compares two UTF-16 strings.
pub fn compare(o: &Options, a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    use std::cmp::Ordering::Equal;
    if a == b {
        return Equal;
    }
    let x = key_elements(o, a);
    let y = key_elements(o, b);
    let c = cmp_level(&x, &y, |e| (e.p != 0).then_some(e.p));
    if c != Equal {
        return c;
    }
    if matches!(o.strength, Strength::Accent | Strength::Variant) {
        let c = cmp_level(&x, &y, |e| (e.s != 0).then_some(e.s));
        if c != Equal {
            return c;
        }
    }
    let case_level = o.strength == Strength::Case || (o.strength == Strength::Variant && o.case_first != CaseFirst::Off);
    if case_level {
        let upper_first = o.case_first == CaseFirst::Upper;
        let c = cmp_level(&x, &y, |e| {
            (e.p != 0).then(|| if is_upper_t(e.t) != upper_first { 1 } else { 0 })
        });
        if c != Equal {
            return c;
        }
    }
    if o.strength == Strength::Variant {
        let c = cmp_level(&x, &y, |e| (e.t != 0).then_some(e.t));
        if c != Equal {
            return c;
        }
    }
    Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn opts(lang: &str) -> Options {
        let t = tailoring(lang, "standard");
        Options {
            tailoring: t,
            strength: Strength::Variant,
            shifted: t.is_some_and(|t| t.shifted_default),
            numeric: false,
            case_first: CaseFirst::Off,
        }
    }

    #[test]
    fn root_order() {
        let o = opts("en");
        assert_eq!(compare(&o, &u("a"), &u("b")), Less);
        assert_eq!(compare(&o, &u("a"), &u("A")), Less);
        assert_eq!(compare(&o, &u("\u{e9}"), &u("e\u{301}")), Equal);
        assert_eq!(compare(&o, &u("cote"), &u("cot\u{e9}")), Less);
        assert_eq!(compare(&o, &u("Z"), &u("\u{e4}")), Greater);
        let mut n = o.clone();
        n.numeric = true;
        assert_eq!(compare(&n, &u("a10"), &u("a9")), Greater);
        assert_eq!(compare(&o, &u("a10"), &u("a9")), Less);
        let mut b = o.clone();
        b.strength = Strength::Base;
        assert_eq!(compare(&b, &u("a"), &u("\u{e1}")), Equal);
        assert_eq!(compare(&b, &u("a"), &u("A")), Equal);
    }

    #[test]
    fn thai_order() {
        let o = opts("th");
        assert!(o.tailoring.is_some() && o.shifted);
        // Thai before Latin, and the prevowel sorts by the consonant after it.
        assert_eq!(compare(&o, &u("ก"), &u("a")), Less);
        assert_eq!(compare(&o, &u("เก"), &u("กา")), Greater);
        assert_eq!(compare(&o, &u("ข"), &u("เก")), Greater);
        let mut words = vec!["ไก่", "กา", "ข้าว", "เกม", "ก้าง", "กรุง", "ขา", "คน"];
        words.sort_by(|a, b| compare(&o, &u(a), &u(b)));
        assert_eq!(words, vec!["กรุง", "กา", "ก้าง", "เกม", "ไก่", "ขา", "ข้าว", "คน"]);
        // Punctuation is ignored by default in Thai.
        assert_eq!(compare(&o, &u("ก-ข"), &u("กข")), Equal);
    }
}
