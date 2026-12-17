//! Intl.ListFormat (13), Intl.RelativeTimeFormat (17), Intl.DisplayNames (12).

use super::*;

pub struct ListFormatData {}
pub struct RelativeTimeFormatData {}
pub struct DisplayNamesData {}

pub(crate) fn install(_agent: &mut Agent, _intl: ObjRef) {}

/// The language-sensitive mappings of SpecialCasing.txt (tr, az, lt), applied before the
/// general case mapping: the text with them made, whose general mapping is then the result;
/// `None` when the language has none or the text needs none.
pub(crate) fn special_casing(lang: &str, s: &[u16], upper: bool) -> Option<Vec<u16>> {
    use crate::intl::normalize::{ccc, code_points, to_utf16};
    if !matches!(lang, "tr" | "az" | "lt") {
        return None;
    }
    let cps = code_points(s);
    // Soft_Dotted (PropList.txt), the ones a Lithuanian text meets.
    let soft_dotted = |c: u32| {
        matches!(c, 0x69 | 0x6A | 0x12F | 0x249 | 0x268 | 0x29D | 0x2B2 | 0x3F3 | 0x456 | 0x458 | 0x1D62 | 0x1D96 | 0x1DA4 | 0x1DA8 | 0x1E2D | 0x1ECB | 0x2071 | 0x2148 | 0x2149 | 0x2C7C)
    };
    // Before_Dot: a U+0307 follows with only marks of other classes than 0 and 230 between.
    let before_dot = |i: usize| {
        for &c in &cps[i + 1..] {
            if c == 0x307 {
                return true;
            }
            let k = ccc(c);
            if k == 0 || k == 230 {
                return false;
            }
        }
        false
    };
    // More_Above: a mark of class 230 follows with no starter between.
    let more_above = |i: usize| {
        for &c in &cps[i + 1..] {
            let k = ccc(c);
            if k == 0 {
                return false;
            }
            if k == 230 {
                return true;
            }
        }
        false
    };
    // After_Soft_Dotted / After_I: what comes before, past marks of other classes than 0 and 230.
    let after = |i: usize, f: &dyn Fn(u32) -> bool| {
        for &c in cps[..i].iter().rev() {
            if f(c) {
                return true;
            }
            let k = ccc(c);
            if k == 0 || k == 230 {
                return false;
            }
        }
        false
    };
    let mut out: Vec<u32> = Vec::with_capacity(cps.len());
    let mut changed = false;
    for (i, &c) in cps.iter().enumerate() {
        let rep: Option<&[u32]> = match (lang, upper, c) {
            ("tr" | "az", false, 0x130) => Some(&[0x69]),
            ("tr" | "az", false, 0x307) if after(i, &|x| x == 0x49) => Some(&[]),
            ("tr" | "az", false, 0x49) if !before_dot(i) => Some(&[0x131]),
            ("tr" | "az", false, 0x49) => Some(&[0x69]),
            ("tr" | "az", true, 0x69) => Some(&[0x130]),
            ("lt", false, 0x49) if more_above(i) => Some(&[0x69, 0x307]),
            ("lt", false, 0x4A) if more_above(i) => Some(&[0x6A, 0x307]),
            ("lt", false, 0x12E) if more_above(i) => Some(&[0x12F, 0x307]),
            ("lt", false, 0xCC) => Some(&[0x69, 0x307, 0x300]),
            ("lt", false, 0xCD) => Some(&[0x69, 0x307, 0x301]),
            ("lt", false, 0x128) => Some(&[0x69, 0x307, 0x303]),
            ("lt", true, 0x307) if after(i, &soft_dotted) => Some(&[]),
            _ => None,
        };
        match rep {
            Some(r) => {
                out.extend_from_slice(r);
                changed = true;
            }
            None => out.push(c),
        }
    }
    changed.then(|| to_utf16(&out))
}
