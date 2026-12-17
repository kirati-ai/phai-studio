//! The Unicode Normalization Forms (UAX #15) for String.prototype.normalize (ECMA-262 22.1.3.15)
//! and for collation: decomposition (canonical or compatibility), the canonical ordering of
//! combining marks, and canonical composition. Tables from the UCD (`normalize_tables.rs`,
//! `tools/gen_normalize.py`); Hangul syllables by the algorithm of 3.12 of the Unicode Standard.
//!
//! Strings are UTF-16 code units; a lone surrogate is a code point of its own with class 0 that
//! nothing decomposes or composes, so it passes through unchanged. All of it is linear in the
//! length but for the sort of each run of combining marks (n log n in the run's length).

use super::normalize_tables::{CANONICAL, CCC, COMPAT, COMPOSE, POOL};

const S_BASE: u32 = 0xAC00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = V_COUNT * T_COUNT;
const S_COUNT: u32 = L_COUNT * N_COUNT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Nfc,
    Nfd,
    Nfkc,
    Nfkd,
}

/// Canonical_Combining_Class.
pub fn ccc(c: u32) -> u8 {
    if c < 0x300 {
        return 0;
    }
    match CCC.binary_search_by(|&(lo, hi, _)| {
        if hi < c {
            std::cmp::Ordering::Less
        } else if lo > c {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    }) {
        Ok(i) => CCC[i].2,
        Err(_) => 0,
    }
}

fn lookup(table: &[(u32, u16, u8)], c: u32) -> Option<&'static [u32]> {
    let i = table.binary_search_by_key(&c, |e| e.0).ok()?;
    let (_, at, len) = table[i];
    Some(&POOL[at as usize..at as usize + len as usize])
}

/// Appends the full decomposition of `c` to `out`.
fn decompose_char(c: u32, compat: bool, out: &mut Vec<u32>) {
    if c < 0xA0 {
        out.push(c);
        return;
    }
    if (S_BASE..S_BASE + S_COUNT).contains(&c) {
        let s = c - S_BASE;
        out.push(L_BASE + s / N_COUNT);
        out.push(V_BASE + (s % N_COUNT) / T_COUNT);
        let t = s % T_COUNT;
        if t != 0 {
            out.push(T_BASE + t);
        }
        return;
    }
    if compat {
        if let Some(d) = lookup(&COMPAT, c) {
            out.extend_from_slice(d);
            return;
        }
    }
    match lookup(&CANONICAL, c) {
        Some(d) => out.extend_from_slice(d),
        None => out.push(c),
    }
}

/// UTF-16 to code points (lone surrogates kept as themselves).
pub fn code_points(units: &[u16]) -> Vec<u32> {
    let mut out = Vec::with_capacity(units.len());
    let mut i = 0;
    while i < units.len() {
        let u = units[i] as u32;
        if (0xD800..0xDC00).contains(&u) && i + 1 < units.len() && (0xDC00..0xE000).contains(&units[i + 1]) {
            out.push(0x10000 + ((u - 0xD800) << 10) + (units[i + 1] as u32 - 0xDC00));
            i += 2;
        } else {
            out.push(u);
            i += 1;
        }
    }
    out
}

pub fn to_utf16(cps: &[u32]) -> Vec<u16> {
    let mut out = Vec::with_capacity(cps.len());
    for &c in cps {
        if c >= 0x10000 {
            let v = c - 0x10000;
            out.push(0xD800 + (v >> 10) as u16);
            out.push(0xDC00 + (v & 0x3FF) as u16);
        } else {
            out.push(c as u16);
        }
    }
    out
}

/// The canonical ordering algorithm: each run of non-starters sorted by class, stably.
fn reorder(cps: &mut [u32]) {
    let mut i = 0;
    while i < cps.len() {
        if ccc(cps[i]) == 0 {
            i += 1;
            continue;
        }
        let start = i;
        while i < cps.len() && ccc(cps[i]) != 0 {
            i += 1;
        }
        if i - start > 1 {
            cps[start..i].sort_by_key(|&c| ccc(c));
        }
    }
}

/// The full decomposition (NFD or NFKD) of code points.
pub fn decompose(cps: &[u32], compat: bool) -> Vec<u32> {
    let mut out = Vec::with_capacity(cps.len() + cps.len() / 4);
    for &c in cps {
        decompose_char(c, compat, &mut out);
    }
    reorder(&mut out);
    out
}

fn compose_pair(a: u32, b: u32) -> Option<u32> {
    // Hangul LV and LVT.
    if (L_BASE..L_BASE + L_COUNT).contains(&a) && (V_BASE..V_BASE + V_COUNT).contains(&b) {
        return Some(S_BASE + ((a - L_BASE) * V_COUNT + (b - V_BASE)) * T_COUNT);
    }
    if (S_BASE..S_BASE + S_COUNT).contains(&a) && (a - S_BASE) % T_COUNT == 0 && (T_BASE + 1..T_BASE + T_COUNT).contains(&b) {
        return Some(a + (b - T_BASE));
    }
    COMPOSE.binary_search_by_key(&(a, b), |e| (e.0, e.1)).ok().map(|i| COMPOSE[i].2)
}

/// Canonical composition of a decomposed, reordered sequence, in place.
fn compose(cps: &mut Vec<u32>) {
    if cps.is_empty() {
        return;
    }
    let mut starter: Option<usize> = None;
    let mut w = 0; // write position
    let mut last_ccc: i32 = -1; // class of the last character kept after the starter; -1 none
    for r in 0..cps.len() {
        let c = cps[r];
        let cc = ccc(c) as i32;
        if let Some(s) = starter {
            // Not blocked: nothing kept since the starter, or the last kept has a lower class.
            let blocked = last_ccc != -1 && (last_ccc >= cc || last_ccc == 0);
            if !blocked {
                if let Some(p) = compose_pair(cps[s], c) {
                    cps[s] = p;
                    continue;
                }
            }
        }
        if cc == 0 {
            starter = Some(w);
            last_ccc = -1;
        } else {
            last_ccc = cc;
        }
        cps[w] = c;
        w += 1;
    }
    cps.truncate(w);
}

/// Normalizes code points to the form.
pub fn normalize_cps(cps: &[u32], form: Form) -> Vec<u32> {
    let compat = matches!(form, Form::Nfkc | Form::Nfkd);
    let mut d = decompose(cps, compat);
    if matches!(form, Form::Nfc | Form::Nfkc) {
        compose(&mut d);
    }
    d
}

/// Normalizes UTF-16 text; `None` when it is already in the form (the common case, checked
/// cheaply for text below U+0300).
pub fn normalize(units: &[u16], form: Form) -> Option<Vec<u16>> {
    let quick = match form {
        Form::Nfc | Form::Nfd => 0x300,
        // Compatibility mappings start at U+00A0 (NO-BREAK SPACE).
        Form::Nfkc | Form::Nfkd => 0xA0,
    };
    // Below U+00C0 nothing decomposes canonically.
    let limit = if matches!(form, Form::Nfd) { 0xC0 } else { quick };
    if units.iter().all(|&u| (u as u32) < limit) {
        return None;
    }
    let out = to_utf16(&normalize_cps(&code_points(units), form));
    if out == units {
        None
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_cases() {
        let n = |s: &str, f| String::from_utf16(&to_utf16(&normalize_cps(&s.chars().map(|c| c as u32).collect::<Vec<_>>(), f))).unwrap();
        assert_eq!(n("e\u{301}", Form::Nfc), "\u{e9}");
        assert_eq!(n("\u{e9}", Form::Nfd), "e\u{301}");
        assert_eq!(n("\u{1e9b}\u{323}", Form::Nfkc), "\u{1e69}");
        assert_eq!(n("\u{ac00}", Form::Nfd), "\u{1100}\u{1161}");
        assert_eq!(n("\u{1100}\u{1161}\u{11a8}", Form::Nfc), "\u{ac01}");
        // Thai: SARA AM decomposes only by compatibility.
        assert_eq!(n("\u{e33}", Form::Nfc), "\u{e33}");
        assert_eq!(n("\u{e33}", Form::Nfkd), "\u{e4d}\u{e32}");
    }
}
