//! CLDR plural rules (UTS #35 part 3, "Language Plural Rules"): the rule syntax and its operands
//! (n i v w f t c e), for Intl.PluralRules and the plural forms of number formats. The rules
//! of every locale come from `data::plural()`.

use super::data;
use super::decimal::Dec;

/// The operands of a formatted number (its text as the format wrote it, digits only).
#[derive(Clone, Debug)]
pub struct Operands {
    /// The integer digits and the fraction digits as written (trailing zeros kept).
    pub int: Vec<u8>,
    pub frac: Vec<u8>,
    /// The compact exponent (c, e).
    pub exp: u32,
}

impl Operands {
    /// From text like "1.50", "1000", "0.3".
    pub fn from_text(s: &str) -> Operands {
        let (a, b) = s.split_once('.').unwrap_or((s, ""));
        let int: Vec<u8> = a.bytes().filter(|c| c.is_ascii_digit()).map(|c| c - b'0').collect();
        let frac: Vec<u8> = b.bytes().filter(|c| c.is_ascii_digit()).map(|c| c - b'0').collect();
        Operands { int, frac, exp: 0 }
    }

    fn value(&self, op: char) -> Dec {
        let int_dec = |d: &[u8]| Dec::from_integer_text(false, &d.iter().map(|x| (b'0' + x) as char).collect::<String>());
        let trimmed: Vec<u8> = {
            let mut t = self.frac.clone();
            while t.last() == Some(&0) {
                t.pop();
            }
            t
        };
        match op {
            'n' => {
                let mut d = self.int.clone();
                d.extend(&self.frac);
                let mut x = int_dec(&d).scale(-(self.frac.len() as i64));
                x.neg = false;
                x.scale(self.exp as i64)
            }
            'i' => {
                if self.exp > 0 {
                    let mut d = self.int.clone();
                    d.extend(&self.frac);
                    let x = int_dec(&d).scale(self.exp as i64 - self.frac.len() as i64);
                    // The integer part of n.
                    let r = x.round_at(0, 1, super::decimal::Mode::Trunc);
                    return r;
                }
                int_dec(&self.int)
            }
            'v' => Dec::from_integer_text(false, &self.frac.len().to_string()),
            'w' => Dec::from_integer_text(false, &trimmed.len().to_string()),
            'f' => int_dec(&self.frac),
            't' => int_dec(&trimmed),
            'c' | 'e' => Dec::from_integer_text(false, &self.exp.to_string()),
            _ => Dec::zero(false),
        }
    }
}

/// x mod m for x ≥ 0 (exact on the digits).
fn modulo(x: &Dec, m: u64) -> Dec {
    if x.is_zero() || m == 0 {
        return x.clone();
    }
    let int = x.round_at(0, 1, super::decimal::Mode::Trunc);
    let mut r = 0u64;
    let mag = int.magnitude();
    if !int.is_zero() {
        for p in (0..=mag).rev() {
            r = (r * 10 + int.digit_at(p) as u64) % m;
        }
    }
    // Add the fraction back.
    let mut frac_digits = Vec::new();
    let mut p = -1;
    while p >= x.e && x.e < 0 {
        frac_digits.push(x.digit_at(p));
        p -= 1;
    }
    let mut d: Vec<u8> = r.to_string().bytes().map(|b| b - b'0').collect();
    let flen = frac_digits.len() as i64;
    d.extend(frac_digits);
    Dec::from_integer_text(false, &d.iter().map(|x| (b'0' + x) as char).collect::<String>()).scale(-flen)
}

fn small(x: &Dec) -> Option<i128> {
    if !x.is_integer() || x.magnitude() > 30 {
        return None;
    }
    let mut v: i128 = 0;
    if x.is_zero() {
        return Some(0);
    }
    for p in (0..=x.magnitude()).rev() {
        v = v * 10 + x.digit_at(p) as i128;
    }
    Some(v)
}

/// Whether one condition text holds ("" always holds: the "other" category).
fn holds(cond: &str, ops: &Operands) -> bool {
    let cond = cond.trim();
    if cond.is_empty() {
        return true;
    }
    cond.split(" or ").any(|and| and.split(" and ").all(|rel| relation(rel.trim(), ops)))
}

fn relation(rel: &str, ops: &Operands) -> bool {
    // expr ("=" | "!=" | "is" | "is not" | "in" | "not in" | "within" | "not within") ranges
    let (lhs, negate, within, rhs) = if let Some((l, r)) = rel.split_once("!=") {
        (l, true, false, r)
    } else if let Some((l, r)) = rel.split_once('=') {
        (l, false, false, r)
    } else if let Some((l, r)) = rel.split_once(" is not ") {
        (l, true, false, r)
    } else if let Some((l, r)) = rel.split_once(" is ") {
        (l, false, false, r)
    } else if let Some((l, r)) = rel.split_once(" not within ") {
        (l, true, true, r)
    } else if let Some((l, r)) = rel.split_once(" within ") {
        (l, false, true, r)
    } else if let Some((l, r)) = rel.split_once(" not in ") {
        (l, true, false, r)
    } else if let Some((l, r)) = rel.split_once(" in ") {
        (l, false, false, r)
    } else {
        return false;
    };
    let lhs = lhs.trim();
    let (op, m) = match lhs.split_once('%') {
        Some((o, m)) => (o.trim(), m.trim().parse::<u64>().ok()),
        None => (lhs, None),
    };
    let Some(opc) = op.chars().next() else { return false };
    let mut val = ops.value(opc);
    if let Some(m) = m {
        val = modulo(&val, m);
    }
    let int = small(&val);
    let mut found = false;
    for item in rhs.split(',') {
        let item = item.trim();
        let (lo, hi) = match item.split_once("..") {
            Some((a, b)) => (a.trim().parse::<i128>().unwrap_or(0), b.trim().parse::<i128>().unwrap_or(0)),
            None => {
                let v = item.parse::<i128>().unwrap_or(i128::MIN);
                (v, v)
            }
        };
        let hit = match int {
            Some(v) => v >= lo && v <= hi,
            None if within => {
                let f = val.to_f64();
                f >= lo as f64 && f <= hi as f64
            }
            None => false,
        };
        if hit {
            found = true;
            break;
        }
    }
    found != negate
}

/// The rules for a locale ("cardinal" or "ordinal"), by the most specific CLDR id there is.
pub fn rules_for(locale: &str, ordinal: bool) -> Vec<(String, String)> {
    let d = data::plural();
    let m = if ordinal { &d.ordinal } else { &d.cardinal };
    let parts: Vec<&str> = locale.split('-').collect();
    let lang = parts.first().copied().unwrap_or("");
    for cand in [locale.replace('-', "_"), lang.to_string(), "root".to_string()] {
        if let Some(r) = m.get(&cand) {
            return r.clone();
        }
    }
    vec![("other".to_string(), String::new())]
}

/// The categories a locale has, in CLDR's order (zero one two few many other).
pub fn categories(locale: &str, ordinal: bool) -> Vec<String> {
    let order = ["zero", "one", "two", "few", "many", "other"];
    let rules = rules_for(locale, ordinal);
    order.iter().filter(|c| rules.iter().any(|(k, _)| k == *c)).map(|s| s.to_string()).collect()
}

/// PluralRuleSelect: the category of a formatted number.
pub fn select(locale: &str, ordinal: bool, ops: &Operands) -> String {
    for (cat, cond) in rules_for(locale, ordinal) {
        if cat != "other" && holds(&cond, ops) {
            return cat;
        }
    }
    "other".to_string()
}

/// The category of a range (CLDR pluralRanges), from its ends' categories.
pub fn select_range(locale: &str, start: &str, end: &str) -> String {
    let d = data::plural();
    let lang = locale.split('-').next().unwrap_or("");
    if let Some(m) = d.ranges.get(lang) {
        if let Some(r) = m.get(&(start.to_string(), end.to_string())) {
            return r.clone();
        }
    }
    end.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_and_others() {
        let s = |l: &str, t: &str| select(l, false, &Operands::from_text(t));
        assert_eq!(s("en", "1"), "one");
        assert_eq!(s("en", "1.0"), "other");
        assert_eq!(s("en", "2"), "other");
        assert_eq!(s("th", "1"), "other");
        assert_eq!(s("ru", "21"), "one");
        assert_eq!(s("ru", "22"), "few");
        assert_eq!(s("ru", "25"), "many");
        assert_eq!(s("ar", "0"), "zero");
        assert_eq!(s("ar", "103"), "few");
        let o = |l: &str, t: &str| select(l, true, &Operands::from_text(t));
        assert_eq!(o("en", "1"), "one");
        assert_eq!(o("en", "2"), "two");
        assert_eq!(o("en", "3"), "few");
        assert_eq!(o("en", "11"), "other");
        assert_eq!(o("en", "23"), "few");
        assert_eq!(categories("en", false), vec!["one", "other"]);
        assert_eq!(categories("th", false), vec!["other"]);
    }
}
