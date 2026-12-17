//! Text segmentation (UAX #29, Unicode 17): grapheme clusters, words and sentences, on the
//! break properties of `data/segment.z` (`tools/gen_segment.py`), for Intl.Segmenter. Thai
//! (and Lao, Khmer, Myanmar) words are written without spaces: within a run of Thai letters
//! the word breaks come from [`thai_words`], maximal matching over a Thai word list
//! (`data/thaiwords.z`: CLDR's Thai words and tools/thai_common.txt) on Thai character
//! cluster boundaries; Lao, Khmer and Myanmar runs stay whole until they have word lists.
//!
//! Every rule looks at a bounded window around the position, except the regional-indicator
//! pairs and the sentence rules' Close*/Sp* runs, which are counted as they pass: one pass over
//! the text, linear in its length.

use std::sync::OnceLock;

use super::data::text as data_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Granularity {
    Grapheme,
    Word,
    Sentence,
}

struct Props {
    g: Vec<(u32, u32, u8)>,
    w: Vec<(u32, u32, u8)>,
    s: Vec<(u32, u32, u8)>,
    pict: Vec<(u32, u32, u8)>,
    incb: Vec<(u32, u32, u8)>,
}

// Grapheme_Cluster_Break values.
const G_CR: u8 = 1;
const G_LF: u8 = 2;
const G_CONTROL: u8 = 3;
const G_EXTEND: u8 = 4;
const G_ZWJ: u8 = 5;
const G_RI: u8 = 6;
const G_PREPEND: u8 = 7;
const G_SPACING: u8 = 8;
const G_L: u8 = 9;
const G_V: u8 = 10;
const G_T: u8 = 11;
const G_LV: u8 = 12;
const G_LVT: u8 = 13;

// Word_Break values.
const W_CR: u8 = 1;
const W_LF: u8 = 2;
const W_NEWLINE: u8 = 3;
const W_EXTEND: u8 = 4;
const W_ZWJ: u8 = 5;
const W_RI: u8 = 6;
const W_FORMAT: u8 = 7;
const W_KATAKANA: u8 = 8;
const W_HEBREW: u8 = 9;
const W_ALETTER: u8 = 10;
const W_SQUOTE: u8 = 11;
const W_DQUOTE: u8 = 12;
const W_MIDNUMLET: u8 = 13;
const W_MIDLETTER: u8 = 14;
const W_MIDNUM: u8 = 15;
const W_NUMERIC: u8 = 16;
const W_EXTENDNUMLET: u8 = 17;
const W_WSEGSPACE: u8 = 18;

// Sentence_Break values.
const S_CR: u8 = 1;
const S_LF: u8 = 2;
const S_EXTEND: u8 = 3;
const S_SEP: u8 = 4;
const S_FORMAT: u8 = 5;
const S_SP: u8 = 6;
const S_LOWER: u8 = 7;
const S_UPPER: u8 = 8;
const S_OLETTER: u8 = 9;
const S_NUMERIC: u8 = 10;
const S_ATERM: u8 = 11;
const S_STERM: u8 = 12;
const S_CLOSE: u8 = 13;
const S_SCONTINUE: u8 = 14;

// Indic_Conjunct_Break values.
const I_CONSONANT: u8 = 1;
const I_EXTEND: u8 = 2;
const I_LINKER: u8 = 3;

fn value_of(kind: &str, v: &str) -> u8 {
    match (kind, v) {
        ("G", "CR") => G_CR,
        ("G", "LF") => G_LF,
        ("G", "Control") => G_CONTROL,
        ("G", "Extend") => G_EXTEND,
        ("G", "ZWJ") => G_ZWJ,
        ("G", "Regional_Indicator") => G_RI,
        ("G", "Prepend") => G_PREPEND,
        ("G", "SpacingMark") => G_SPACING,
        ("G", "L") => G_L,
        ("G", "V") => G_V,
        ("G", "T") => G_T,
        ("G", "LV") => G_LV,
        ("G", "LVT") => G_LVT,
        ("W", "CR") => W_CR,
        ("W", "LF") => W_LF,
        ("W", "Newline") => W_NEWLINE,
        ("W", "Extend") => W_EXTEND,
        ("W", "ZWJ") => W_ZWJ,
        ("W", "Regional_Indicator") => W_RI,
        ("W", "Format") => W_FORMAT,
        ("W", "Katakana") => W_KATAKANA,
        ("W", "Hebrew_Letter") => W_HEBREW,
        ("W", "ALetter") => W_ALETTER,
        ("W", "Single_Quote") => W_SQUOTE,
        ("W", "Double_Quote") => W_DQUOTE,
        ("W", "MidNumLet") => W_MIDNUMLET,
        ("W", "MidLetter") => W_MIDLETTER,
        ("W", "MidNum") => W_MIDNUM,
        ("W", "Numeric") => W_NUMERIC,
        ("W", "ExtendNumLet") => W_EXTENDNUMLET,
        ("W", "WSegSpace") => W_WSEGSPACE,
        ("S", "CR") => S_CR,
        ("S", "LF") => S_LF,
        ("S", "Extend") => S_EXTEND,
        ("S", "Sep") => S_SEP,
        ("S", "Format") => S_FORMAT,
        ("S", "Sp") => S_SP,
        ("S", "Lower") => S_LOWER,
        ("S", "Upper") => S_UPPER,
        ("S", "OLetter") => S_OLETTER,
        ("S", "Numeric") => S_NUMERIC,
        ("S", "ATerm") => S_ATERM,
        ("S", "STerm") => S_STERM,
        ("S", "Close") => S_CLOSE,
        ("S", "SContinue") => S_SCONTINUE,
        ("I", "Consonant") => I_CONSONANT,
        ("I", "Extend") => I_EXTEND,
        ("I", "Linker") => I_LINKER,
        _ => 0,
    }
}

static SEGMENT_Z: &[u8] = include_bytes!("data/segment.z");

fn props() -> &'static Props {
    static P: OnceLock<Props> = OnceLock::new();
    P.get_or_init(|| {
        let mut p = Props { g: Vec::new(), w: Vec::new(), s: Vec::new(), pict: Vec::new(), incb: Vec::new() };
        for line in data_text(SEGMENT_Z).lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 3 {
                continue;
            }
            let a = u32::from_str_radix(f[1], 16).unwrap_or(0);
            let b = u32::from_str_radix(f[2], 16).unwrap_or(0);
            let v = value_of(f[0], f.get(3).copied().unwrap_or(""));
            match f[0] {
                "G" => p.g.push((a, b, v)),
                "W" => p.w.push((a, b, v)),
                "S" => p.s.push((a, b, v)),
                "P" => p.pict.push((a, b, 1)),
                "I" => p.incb.push((a, b, v)),
                _ => {}
            }
        }
        p
    })
}

fn lookup(t: &[(u32, u32, u8)], c: u32) -> u8 {
    match t.binary_search_by(|&(a, b, _)| {
        if b < c {
            std::cmp::Ordering::Less
        } else if a > c {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    }) {
        Ok(i) => t[i].2,
        Err(_) => 0,
    }
}

/// The code points of UTF-16 text with their offsets (lone surrogates kept as themselves).
pub fn code_points(units: &[u16]) -> (Vec<u32>, Vec<usize>) {
    let mut cps = Vec::with_capacity(units.len());
    let mut at = Vec::with_capacity(units.len());
    let mut i = 0;
    while i < units.len() {
        let u = units[i] as u32;
        at.push(i);
        if (0xD800..0xDC00).contains(&u) && i + 1 < units.len() && (0xDC00..0xE000).contains(&(units[i + 1] as u32)) {
            cps.push(0x10000 + ((u - 0xD800) << 10) + (units[i + 1] as u32 - 0xDC00));
            i += 2;
        } else {
            cps.push(u);
            i += 1;
        }
    }
    (cps, at)
}

fn is_pict(c: u32) -> bool {
    lookup(&props().pict, c) != 0
}

/// Grapheme cluster boundaries (GB rules), as code point indices (0 and n included).
fn grapheme_breaks(cps: &[u32]) -> Vec<usize> {
    let p = props();
    let n = cps.len();
    let gb: Vec<u8> = cps.iter().map(|&c| lookup(&p.g, c)).collect();
    let mut out = vec![0];
    let mut ri_run = 0usize; // regional indicators just before the position
    // GB11: the last ExtPict Extend* ZWJ state; GB9c: consonant Extend/Linker* with a linker.
    let mut pict_seq = false;
    let mut incb_state = 0u8; // 0 none, 1 after consonant, 2 after consonant ... linker
    for i in 1..n {
        let (a, b) = (gb[i - 1], gb[i]);
        let prev = cps[i - 1];
        // Track the states up to i-1.
        if a == G_RI {
            ri_run += 1;
        } else {
            ri_run = 0;
        }
        if is_pict(prev) {
            pict_seq = true;
        } else if !(a == G_EXTEND || (a == G_ZWJ && pict_seq)) {
            pict_seq = false;
        }
        let ic = lookup(&p.incb, prev);
        incb_state = match ic {
            I_CONSONANT => 1,
            I_LINKER if incb_state >= 1 => 2,
            I_EXTEND if incb_state >= 1 => incb_state,
            _ => 0,
        };
        let brk = if a == G_CR && b == G_LF {
            false
        } else if matches!(a, G_CONTROL | G_CR | G_LF) || matches!(b, G_CONTROL | G_CR | G_LF) {
            true
        } else if a == G_L && matches!(b, G_L | G_V | G_LV | G_LVT) {
            false
        } else if matches!(a, G_LV | G_V) && matches!(b, G_V | G_T) {
            false
        } else if matches!(a, G_LVT | G_T) && b == G_T {
            false
        } else if matches!(b, G_EXTEND | G_ZWJ | G_SPACING) || a == G_PREPEND {
            false
        } else if incb_state == 2 && lookup(&p.incb, cps[i]) == I_CONSONANT {
            false
        } else if a == G_ZWJ && pict_seq && is_pict(cps[i]) {
            false
        } else {
            !(a == G_RI && b == G_RI && ri_run % 2 == 1)
        };
        if brk {
            out.push(i);
        }
    }
    if n > 0 {
        out.push(n);
    }
    out
}

fn is_thai_like(c: u32) -> bool {
    matches!(c, 0x0E00..=0x0E7F | 0x0E80..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x19E0..=0x19FF | 0xAA60..=0xAA7F)
}

/// Word boundaries (WB rules); Thai-like runs split by [`thai_words`].
fn word_breaks(cps: &[u32]) -> Vec<usize> {
    let p = props();
    let n = cps.len();
    let wb: Vec<u8> = cps.iter().map(|&c| lookup(&p.w, c)).collect();
    let ignorable = |v: u8| matches!(v, W_EXTEND | W_FORMAT | W_ZWJ);
    let ahl = |v: u8| v == W_ALETTER || v == W_HEBREW;
    let midletq = |v: u8| v == W_MIDLETTER || v == W_MIDNUMLET || v == W_SQUOTE;
    let midnumq = |v: u8| v == W_MIDNUM || v == W_MIDNUMLET || v == W_SQUOTE;
    // The next non-ignorable property after index j (exclusive), skipping Extend/Format/ZWJ.
    let next_after = |j: usize| -> Option<u8> {
        let mut k = j + 1;
        while k < n && ignorable(wb[k]) {
            k += 1;
        }
        if k < n { Some(wb[k]) } else { None }
    };
    let mut out = vec![0];
    // The last two non-ignorable properties before the position (WB4 view).
    let mut last: Option<u8> = None;
    let mut before_last: Option<u8> = None;
    let mut ri_run = 0usize;
    for i in 1..n {
        let a_raw = wb[i - 1];
        let b = wb[i];
        // Update the WB4 view with i-1.
        if !(ignorable(a_raw) && last.is_some() && !matches!(last, Some(W_CR | W_LF | W_NEWLINE))) {
            before_last = last;
            last = Some(a_raw);
            if a_raw == W_RI {
                ri_run += 1;
            } else {
                ri_run = 0;
            }
        }
        let a = last.unwrap_or(a_raw);
        let brk = if a_raw == W_CR && b == W_LF {
            false
        } else if matches!(a_raw, W_NEWLINE | W_CR | W_LF) || matches!(b, W_NEWLINE | W_CR | W_LF) {
            true
        } else if a_raw == W_ZWJ && is_pict(cps[i]) {
            false
        } else if a_raw == W_WSEGSPACE && b == W_WSEGSPACE {
            false
        } else if ignorable(b) {
            false
        } else if ahl(a) && ahl(b) {
            false
        } else if ahl(a) && midletq(b) && next_after(i).is_some_and(ahl) {
            false
        } else if midletq(a) && before_last.is_some_and(ahl) && ahl(b) {
            false
        } else if a == W_HEBREW && b == W_SQUOTE {
            false
        } else if a == W_HEBREW && b == W_DQUOTE && next_after(i) == Some(W_HEBREW) {
            false
        } else if a == W_DQUOTE && before_last == Some(W_HEBREW) && b == W_HEBREW {
            false
        } else if a == W_NUMERIC && b == W_NUMERIC {
            false
        } else if ahl(a) && b == W_NUMERIC {
            false
        } else if a == W_NUMERIC && ahl(b) {
            false
        } else if midnumq(a) && before_last == Some(W_NUMERIC) && b == W_NUMERIC {
            false
        } else if a == W_NUMERIC && midnumq(b) && next_after(i) == Some(W_NUMERIC) {
            false
        } else if a == W_KATAKANA && b == W_KATAKANA {
            false
        } else if matches!(a, W_ALETTER | W_HEBREW | W_NUMERIC | W_KATAKANA | W_EXTENDNUMLET) && b == W_EXTENDNUMLET {
            false
        } else if a == W_EXTENDNUMLET && matches!(b, W_ALETTER | W_HEBREW | W_NUMERIC | W_KATAKANA) {
            false
        } else {
            !(a == W_RI && b == W_RI && ri_run % 2 == 1)
        };
        if brk {
            out.push(i);
        }
    }
    if n > 0 {
        out.push(n);
    }
    // Runs of Thai-like letters: breaks inside them come from the Thai word rules, and none
    // fall inside a cluster.
    let thai = |c: u32| is_thai_like(c) && (char::from_u32(c).is_some_and(|ch| ch.is_alphabetic()) || lookup(&p.w, c) == W_EXTEND);
    let mut i = 0;
    let mut extra: Vec<usize> = Vec::new();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    while i < n {
        if thai(cps[i]) {
            let s = i;
            while i < n && thai(cps[i]) {
                i += 1;
            }
            runs.push((s, i));
            for b in thai_words(&cps[s..i]) {
                extra.push(s + b);
            }
        } else {
            i += 1;
        }
    }
    if !runs.is_empty() {
        // Drop the UAX #29 breaks strictly inside a run, in one sweep (both lists are sorted).
        let mut r = 0;
        out.retain(|&b| {
            while r < runs.len() && runs[r].1 <= b {
                r += 1;
            }
            !(r < runs.len() && runs[r].0 < b && b < runs[r].1)
        });
    }
    if !extra.is_empty() {
        out.extend(extra);
        out.sort_unstable();
        out.dedup();
    }
    out
}

static THAIWORDS_Z: &[u8] = include_bytes!("data/thaiwords.z");

/// The Thai word list (`tools/gen_thaiwords.py`) and its longest word, in characters.
fn thai_dict() -> &'static (std::collections::HashSet<String>, usize) {
    static D: OnceLock<(std::collections::HashSet<String>, usize)> = OnceLock::new();
    D.get_or_init(|| {
        let text = data_text(THAIWORDS_Z);
        let set: std::collections::HashSet<String> = text.lines().filter(|l| !l.is_empty()).map(String::from).collect();
        let longest = set.iter().map(|w| w.chars().count()).max().unwrap_or(1).min(40);
        (set, longest)
    })
}

/// Word boundaries inside a run of Thai letters (offsets inside the run, without 0 and its
/// end): the fewest unknown letters, then the fewest words, over the word list (maximal
/// matching by dynamic programming, linear in the run). Breaks fall only between Thai
/// character clusters: never before a vowel sign, tone mark or following vowel (ะ า ำ ๅ),
/// never after a leading vowel (เ แ โ ใ ไ). Letters no word covers stay together.
pub fn thai_words(run: &[u32]) -> Vec<usize> {
    let n = run.len();
    if n < 2 || !run.iter().all(|&c| (0x0E00..=0x0E7F).contains(&c)) {
        return Vec::new();
    }
    let can_break = |i: usize| -> bool {
        if i == 0 || i >= n {
            return true;
        }
        let c = run[i];
        let p = run[i - 1];
        !(matches!(c, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x0E30 | 0x0E32 | 0x0E33 | 0x0E45) || (0x0E40..=0x0E44).contains(&p))
    };
    let (dict, longest) = thai_dict();
    let text: Vec<char> = run.iter().map(|&c| char::from_u32(c).unwrap_or('\u{fffd}')).collect();
    // best[i]: (unknown letters, words, previous position, whether the step was a word).
    const INF: (usize, usize) = (usize::MAX, usize::MAX);
    let mut best: Vec<((usize, usize), usize, bool)> = vec![(INF, 0, false); n + 1];
    best[0] = ((0, 0), 0, false);
    let mut key = String::new();
    for i in 0..n {
        if best[i].0 == INF || !can_break(i) {
            continue;
        }
        let (unk, words) = best[i].0;
        // Dictionary words from i.
        key.clear();
        for j in i + 1..=(i + *longest).min(n) {
            key.push(text[j - 1]);
            if can_break(j) && dict.contains(key.as_str()) {
                let c = (unk, words + 1);
                if c < best[j].0 {
                    best[j] = (c, i, true);
                }
            }
        }
        // One cluster unknown.
        let mut k = i + 1;
        while k < n && !can_break(k) {
            k += 1;
        }
        let c = (unk + (k - i), words + 1);
        if c < best[k].0 {
            best[k] = (c, i, false);
        }
    }
    // Walk back, joining runs of unknown clusters into one piece.
    let mut cuts: Vec<(usize, bool)> = Vec::new();
    let mut at = n;
    while at > 0 {
        let (_, prev, word) = best[at];
        cuts.push((at, word));
        at = prev;
    }
    cuts.reverse();
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        let (pos, word) = w[0];
        let (_, next_word) = w[1];
        // A break at pos unless both sides are unknown letters.
        if word || next_word {
            out.push(pos);
        }
    }
    out
}

/// Sentence boundaries (SB rules).
fn sentence_breaks(cps: &[u32]) -> Vec<usize> {
    let p = props();
    let n = cps.len();
    let sb: Vec<u8> = cps.iter().map(|&c| lookup(&p.s, c)).collect();
    let ignorable = |v: u8| v == S_EXTEND || v == S_FORMAT;
    let para = |v: u8| matches!(v, S_SEP | S_CR | S_LF);
    let sterm_or_aterm = |v: u8| v == S_ATERM || v == S_STERM;
    // The non-ignorable properties (SB5), and the index each began at.
    let mut out = vec![0];
    // Collapse: positions of non-ignorable characters.
    let idx: Vec<usize> = (0..n).filter(|&i| i == 0 || !ignorable(sb[i]) || para(sb[i - 1])).collect();
    let vals: Vec<u8> = idx.iter().map(|&i| sb[i]).collect();
    let m = vals.len();
    // For each collapsed position j (a break before idx[j]), decide.
    // The state of "SATerm Close* Sp*" ending at j-1.
    for j in 1..m {
        let a = vals[j - 1];
        let b = vals[j];
        let brk = if a == S_CR && b == S_LF && idx[j] == idx[j - 1] + 1 {
            false
        } else if para(a) {
            true
        } else {
            // Look back over Sp* then Close* to find an SATerm.
            let mut k = j;
            let mut sps = 0;
            while k > 0 && vals[k - 1] == S_SP {
                k -= 1;
                sps += 1;
            }
            let mut closes = 0;
            while k > 0 && vals[k - 1] == S_CLOSE {
                k -= 1;
                closes += 1;
            }
            let term = if k > 0 && sterm_or_aterm(vals[k - 1]) { Some(vals[k - 1]) } else { None };
            match term {
                None => false,
                Some(t) => {
                    let before_term = if k >= 2 { Some(vals[k - 2]) } else { None };
                    if t == S_ATERM && closes == 0 && sps == 0 && b == S_NUMERIC {
                        false
                    } else if t == S_ATERM
                        && closes == 0
                        && sps == 0
                        && b == S_UPPER
                        && matches!(before_term, Some(S_UPPER | S_LOWER))
                    {
                        false
                    } else if t == S_ATERM && {
                        // SB8: ¬(OLetter|Upper|Lower|ParaSep|SATerm)* Lower
                        let mut q = j;
                        while q < m && !matches!(vals[q], S_OLETTER | S_UPPER | S_LOWER | S_SEP | S_CR | S_LF | S_ATERM | S_STERM) {
                            q += 1;
                        }
                        q < m && vals[q] == S_LOWER
                    } {
                        false
                    } else if matches!(b, S_SCONTINUE | S_ATERM | S_STERM) {
                        false
                    } else if sps == 0 && matches!(b, S_CLOSE | S_SP) || para(b) {
                        false
                    } else {
                        !(b == S_SP)
                    }
                }
            }
        };
        if brk {
            out.push(idx[j]);
        }
    }
    if n > 0 {
        out.push(n);
    }
    out
}

/// The boundaries of `units` (UTF-16 offsets, 0 and the length included).
pub fn breaks(units: &[u16], g: Granularity) -> Vec<usize> {
    let (cps, at) = code_points(units);
    let b = match g {
        Granularity::Grapheme => grapheme_breaks(&cps),
        Granularity::Word => word_breaks(&cps),
        Granularity::Sentence => sentence_breaks(&cps),
    };
    let mut out: Vec<usize> = b.into_iter().map(|i| if i < at.len() { at[i] } else { units.len() }).collect();
    if out.is_empty() || out[0] != 0 {
        out.insert(0, 0);
    }
    if *out.last().unwrap_or(&0) != units.len() {
        out.push(units.len());
    }
    out.dedup();
    out
}

/// Whether a word segment is "word-like" (letters, digits, ideographs, kana: not spaces or
/// punctuation alone).
pub fn is_word_like(units: &[u16]) -> bool {
    let (cps, _) = code_points(units);
    cps.iter().any(|&c| char::from_u32(c).is_some_and(|ch| ch.is_alphanumeric()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(s: &str, g: Granularity) -> Vec<String> {
        let u: Vec<u16> = s.encode_utf16().collect();
        let b = breaks(&u, g);
        b.windows(2).map(|w| String::from_utf16_lossy(&u[w[0]..w[1]])).collect()
    }

    #[test]
    fn basics() {
        assert_eq!(seg("e\u{301}👨‍👩‍👧🇹🇭🇺🇸", Granularity::Grapheme), vec!["e\u{301}", "👨‍👩‍👧", "🇹🇭", "🇺🇸"]);
        assert_eq!(seg("Hello, world 3.14!", Granularity::Word), vec!["Hello", ",", " ", "world", " ", "3.14", "!"]);
        assert_eq!(seg("Hi there. How are you? Fine.", Granularity::Sentence), vec!["Hi there. ", "How are you? ", "Fine."]);
        assert_eq!(seg("ภาษาไทยง่าย", Granularity::Word), vec!["ภาษา", "ไทย", "ง่าย"]);
    }
}
