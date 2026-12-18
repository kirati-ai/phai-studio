//! Unicode properties for `\p{...}` (22.2.2.9 UnicodeMatchProperty, tables 67-69): the sets
//! of characters (and with `v`, of strings) each property and value names. The tables are
//! `regex_props_tables.rs`, written by tools/gen_regex_props.py from the Unicode Character
//! Database (the same version as the identifier tables).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

#[path = "regex_props_tables.rs"]
mod tables;

use crate::regex_engine::{ClassVal, Ranges};

fn find(table: &'static [(&'static str, &'static [u32])], name: &str) -> Option<&'static [u32]> {
    table.binary_search_by(|(n, _)| (*n).cmp(name)).ok().map(|i| table[i].1)
}

/// Whether `c` has the binary property `name` (Soft_Dotted...), from the same tables.
pub(crate) fn has_binary(name: &str, c: u32) -> bool {
    find(tables::BINARY, name).is_some_and(|t| t.chunks_exact(2).any(|r| r[0] <= c && c <= r[1]))
}

fn ranges(flat: &[u32]) -> Ranges {
    Ranges::new(flat.chunks_exact(2).map(|p| (p[0], p[1])).collect())
}

/// The set `\p{text}` names, `text` being what is between the braces (already checked by the
/// pattern's early errors), or None when no table has it.
pub fn property(text: &str) -> Option<ClassVal> {
    if let Some((name, value)) = text.split_once('=') {
        let table = match name {
            "General_Category" | "gc" => tables::GENERAL_CATEGORY,
            "Script" | "sc" => tables::SCRIPT,
            "Script_Extensions" | "scx" => tables::SCRIPT_EXTENSIONS,
            _ => return None,
        };
        return find(table, value).map(|f| ClassVal::of(ranges(f)));
    }
    if let Some(f) = find(tables::GENERAL_CATEGORY, text).or_else(|| find(tables::BINARY, text)) {
        return Some(ClassVal::of(ranges(f)));
    }
    let (_, chars, strings) = tables::OF_STRINGS.iter().find(|(n, _, _)| *n == text)?;
    let mut v = ClassVal::of(ranges(chars));
    v.strings = strings.iter().map(|s| s.to_vec()).collect();
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::property;

    #[test]
    fn tables() {
        // Sorted, so the binary search finds every name.
        for t in [super::tables::GENERAL_CATEGORY, super::tables::SCRIPT, super::tables::SCRIPT_EXTENSIONS, super::tables::BINARY] {
            assert!(t.windows(2).all(|w| w[0].0 < w[1].0));
        }
        let has = |p: &str, c: u32| property(p).unwrap().chars.0.iter().any(|&(a, b)| a <= c && c <= b);
        assert!(has("Script=Thai", 'ก' as u32) && has("sc=Thai", 0x0E5B) && !has("sc=Thai", 'a' as u32));
        assert!(has("Lu", 'A' as u32) && !has("Lu", 'a' as u32) && has("L", 'ก' as u32));
        assert!(has("White_Space", 0x3000) && has("space", 0x20) && has("Any", 0x10FFFF));
        assert!(has("Script_Extensions=Thai", 0x02BC) && !has("Script=Thai", 0x02BC));
        assert!(!has("Assigned", 0x0378) && has("sc=Unknown", 0x0378));
        assert!(property("RGI_Emoji").unwrap().strings.len() > 2500);
        // Every name the early errors let through has a table.
        for n in crate::regexp::property_names() {
            assert!(property(&n).is_some(), "{n}");
        }
    }
}
