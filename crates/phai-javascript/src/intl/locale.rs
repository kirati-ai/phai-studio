//! Language tags: ECMA-402's IsStructurallyValidLanguageTag (6.2.1, the unicode_bcp47_locale_id
//! of UTS #35 3.2.1 without "root" or a tag that starts with a script) and CanonicalizeUnicodeLocaleId
//! (6.2.2: UTS #35 Annex C, the alias data of CLDR), and the likely subtags (UTS #35 4.4,
//! Add Likely Subtags and Remove Likely Subtags) Intl.Locale's maximize and minimize use.
//!
//! Every subtag is ASCII; a tag longer than [`MAX_TAG`] is not valid (nothing in BCP 47 needs
//! one so long, and canonicalizing it stays cheap). Alias replacement repeats until nothing
//! changes, at most a few rounds (each rule makes the tag "more canonical"; the bound guards
//! against a cycle in the data).

use std::collections::HashMap;
use std::sync::OnceLock;

use super::data;

pub const MAX_TAG: usize = 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanguageId {
    pub language: String,
    pub script: Option<String>,
    pub region: Option<String>,
    pub variants: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanguageTag {
    pub id: LanguageId,
    /// -u-: attributes, then (key, value) keywords ("" for a key with no value).
    pub u_attributes: Vec<String>,
    pub u_keywords: Vec<(String, String)>,
    pub has_u: bool,
    /// -t-: tlang and (tkey, tvalue) fields.
    pub t_lang: Option<LanguageId>,
    pub t_fields: Vec<(String, String)>,
    pub has_t: bool,
    /// Other extensions: (singleton, its subtags joined by "-").
    pub other: Vec<(char, String)>,
    /// -x-: its subtags joined by "-".
    pub private: Option<String>,
}

fn alpha(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphabetic())
}
fn alnum(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphanumeric())
}
fn digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

pub fn is_language(s: &str) -> bool {
    matches!(s.len(), 2 | 3 | 5..=8) && alpha(s)
}
pub fn is_script(s: &str) -> bool {
    s.len() == 4 && alpha(s)
}
pub fn is_region(s: &str) -> bool {
    (s.len() == 2 && alpha(s)) || (s.len() == 3 && digits(s))
}
pub fn is_variant(s: &str) -> bool {
    ((5..=8).contains(&s.len()) && alnum(s)) || (s.len() == 4 && s.as_bytes()[0].is_ascii_digit() && alnum(s))
}

fn title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, c) in s.chars().enumerate() {
        out.push(if i == 0 { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
    }
    out
}

/// Reads a unicode_language_id from `parts[*i..]` (lower-cased subtags), the language first.
fn parse_id(parts: &[String], i: &mut usize) -> Option<LanguageId> {
    let lang = parts.get(*i)?;
    if !is_language(lang) {
        return None;
    }
    let mut id = LanguageId { language: lang.clone(), ..Default::default() };
    *i += 1;
    if let Some(p) = parts.get(*i) {
        if is_script(p) {
            id.script = Some(title(p));
            *i += 1;
        }
    }
    if let Some(p) = parts.get(*i) {
        if is_region(p) {
            id.region = Some(p.to_ascii_uppercase());
            *i += 1;
        }
    }
    while let Some(p) = parts.get(*i) {
        if !is_variant(p) {
            break;
        }
        if id.variants.contains(p) {
            return None; // duplicate variant
        }
        id.variants.push(p.clone());
        *i += 1;
    }
    Some(id)
}

/// IsStructurallyValidLanguageTag (6.2.1), parsing it with the case regularized.
pub fn parse(tag: &str) -> Option<LanguageTag> {
    if tag.is_empty() || tag.len() > MAX_TAG || !tag.is_ascii() {
        return None;
    }
    let parts: Vec<String> = tag.split('-').map(|p| p.to_ascii_lowercase()).collect();
    if parts.iter().any(|p| p.is_empty() || p.len() > 8 || !alnum(p)) {
        return None;
    }
    let mut i = 0;
    let id = parse_id(&parts, &mut i)?;
    let mut t = LanguageTag { id, ..Default::default() };
    let mut seen = Vec::new();
    while i < parts.len() {
        let p = &parts[i];
        if p.len() != 1 {
            return None;
        }
        let s = p.as_bytes()[0] as char;
        if s == 'x' {
            i += 1;
            let start = i;
            while i < parts.len() {
                if parts[i].is_empty() || parts[i].len() > 8 {
                    return None;
                }
                i += 1;
            }
            if start == i {
                return None;
            }
            t.private = Some(parts[start..].join("-"));
            break;
        }
        if seen.contains(&s) {
            return None;
        }
        seen.push(s);
        i += 1;
        match s {
            'u' => {
                t.has_u = true;
                let start = i;
                while i < parts.len() && (3..=8).contains(&parts[i].len()) {
                    t.u_attributes.push(parts[i].clone());
                    i += 1;
                }
                while i < parts.len() && parts[i].len() == 2 {
                    let k = &parts[i];
                    if !k.as_bytes()[1].is_ascii_alphabetic() {
                        return None;
                    }
                    i += 1;
                    let vs = i;
                    while i < parts.len() && (3..=8).contains(&parts[i].len()) {
                        i += 1;
                    }
                    t.u_keywords.push((k.clone(), parts[vs..i].join("-")));
                }
                if i == start {
                    return None;
                }
            }
            't' => {
                t.has_t = true;
                let start = i;
                if i < parts.len() && is_language(&parts[i]) {
                    t.t_lang = Some(parse_id(&parts, &mut i)?);
                }
                while i < parts.len() && parts[i].len() == 2 {
                    let k = &parts[i];
                    let kb = k.as_bytes();
                    if !(kb[0].is_ascii_alphabetic() && kb[1].is_ascii_digit()) {
                        return None;
                    }
                    i += 1;
                    let vs = i;
                    while i < parts.len() && (3..=8).contains(&parts[i].len()) {
                        i += 1;
                    }
                    if vs == i {
                        return None;
                    }
                    t.t_fields.push((k.clone(), parts[vs..i].join("-")));
                }
                if i == start {
                    return None;
                }
            }
            _ => {
                let start = i;
                while i < parts.len() && (2..=8).contains(&parts[i].len()) {
                    i += 1;
                }
                if start == i {
                    return None;
                }
                t.other.push((s, parts[start..i].join("-")));
            }
        }
    }
    Some(t)
}

impl LanguageId {
    pub fn to_tag(&self) -> String {
        let mut s = self.language.clone();
        if let Some(x) = &self.script {
            s.push('-');
            s.push_str(x);
        }
        if let Some(x) = &self.region {
            s.push('-');
            s.push_str(x);
        }
        for v in &self.variants {
            s.push('-');
            s.push_str(v);
        }
        s
    }

    /// The same with "_" (CLDR's data keys).
    fn key(&self) -> String {
        self.to_tag().replace('-', "_")
    }
}

impl LanguageTag {
    /// The tag as a string (its parts in the order they are kept).
    pub fn to_tag(&self) -> String {
        let mut s = self.id.to_tag();
        let mut exts: Vec<(char, String)> = self.other.clone();
        if self.has_t {
            let mut b = Vec::new();
            if let Some(l) = &self.t_lang {
                b.push(l.to_tag().to_ascii_lowercase());
            }
            for (k, v) in &self.t_fields {
                b.push(format!("{k}-{v}"));
            }
            exts.push(('t', b.join("-")));
        }
        if self.has_u && (!self.u_attributes.is_empty() || !self.u_keywords.is_empty()) {
            let mut b: Vec<String> = self.u_attributes.clone();
            for (k, v) in &self.u_keywords {
                b.push(if v.is_empty() { k.clone() } else { format!("{k}-{v}") });
            }
            exts.push(('u', b.join("-")));
        }
        exts.sort_by_key(|e| e.0);
        for (c, b) in exts {
            s.push('-');
            s.push(c);
            s.push('-');
            s.push_str(&b);
        }
        if let Some(p) = &self.private {
            s.push_str("-x-");
            s.push_str(p);
        }
        s
    }

    /// The value of a -u- keyword ("" for one with no value, i.e. "true").
    pub fn keyword(&self, key: &str) -> Option<&str> {
        self.u_keywords.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn set_keyword(&mut self, key: &str, value: &str) {
        let v = if value == "true" { String::new() } else { value.to_string() };
        self.has_u = true;
        if let Some(e) = self.u_keywords.iter_mut().find(|(k, _)| k == key) {
            e.1 = v;
        } else {
            self.u_keywords.push((key.to_string(), v));
            self.u_keywords.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }

    pub fn remove_keyword(&mut self, key: &str) {
        self.u_keywords.retain(|(k, _)| k != key);
        if self.u_keywords.is_empty() && self.u_attributes.is_empty() {
            self.has_u = false;
        }
    }

    /// The tag without its -u- extension (ECMA-402's "locale with no Unicode locale extension
    /// sequences").
    pub fn without_u(&self) -> LanguageTag {
        let mut t = self.clone();
        t.has_u = false;
        t.u_attributes.clear();
        t.u_keywords.clear();
        t
    }
}

// ---------------------------------------------------------------------------- canonicalization

struct AliasRule {
    from: LanguageId,
    to: LanguageId,
}

/// Language alias rules by the language they match ("und" rules under "und").
fn language_rules() -> &'static HashMap<String, Vec<AliasRule>> {
    static R: OnceLock<HashMap<String, Vec<AliasRule>>> = OnceLock::new();
    R.get_or_init(|| {
        let mut m: HashMap<String, Vec<AliasRule>> = HashMap::new();
        for (from, to) in &data::locale().language_alias {
            let (Some(f), Some(t)) = (parse_cldr_id(from), parse_cldr_id(to)) else { continue };
            m.entry(f.language.clone()).or_default().push(AliasRule { from: f, to: t });
        }
        // Most specific first: more variants, then a region, then a script, then a language.
        for v in m.values_mut() {
            v.sort_by(|a, b| {
                let rank = |r: &AliasRule| {
                    (r.from.variants.len(), r.from.region.is_some(), r.from.script.is_some(), r.from.language != "und")
                };
                rank(b).cmp(&rank(a)).then_with(|| a.from.key().cmp(&b.from.key()))
            });
        }
        m
    })
}

/// A CLDR id ("sgn_BE_FR", "und_hepburn_heploc", "zh_Hans"); `None` for one with private use or
/// that is not structurally valid.
fn parse_cldr_id(s: &str) -> Option<LanguageId> {
    let parts: Vec<String> = s.split('_').map(|p| p.to_ascii_lowercase()).collect();
    if parts.iter().any(|p| p == "x") {
        return None;
    }
    let mut i = 0;
    let id = parse_id(&parts, &mut i)?;
    if i != parts.len() {
        return None;
    }
    Some(id)
}

fn rule_matches(r: &LanguageId, src: &LanguageId) -> bool {
    (r.language == "und" || r.language == src.language)
        && r.script.as_ref().is_none_or(|s| src.script.as_ref() == Some(s))
        && r.region.as_ref().is_none_or(|s| src.region.as_ref() == Some(s))
        && r.variants.iter().all(|v| src.variants.contains(v))
}

/// One round of alias replacement on a unicode_language_id; whether anything changed.
fn replace_aliases(id: &mut LanguageId) -> bool {
    let d = data::locale();
    let rules = language_rules();
    // Language (with what it says of script, region and variants).
    for lang in [id.language.clone(), "und".to_string()] {
        let Some(list) = rules.get(&lang) else { continue };
        if let Some(r) = list.iter().find(|r| rule_matches(&r.from, id)) {
            if r.from.script.is_some() {
                id.script = None;
            }
            if r.from.region.is_some() {
                id.region = None;
            }
            id.variants.retain(|v| !r.from.variants.contains(v));
            if r.to.language != "und" || r.from.language != "und" {
                id.language = r.to.language.clone();
            }
            if id.script.is_none() {
                id.script = r.to.script.clone();
            }
            if id.region.is_none() {
                id.region = r.to.region.clone();
            }
            for v in &r.to.variants {
                if !id.variants.contains(v) {
                    id.variants.push(v.clone());
                }
            }
            id.variants.sort();
            return true;
        }
    }
    if let Some(s) = &id.script {
        if let Some(to) = d.script_alias.get(s) {
            id.script = Some(to.clone());
            return true;
        }
    }
    if let Some(r) = &id.region {
        if let Some(to) = d.region_alias.get(r) {
            let pick = if to.len() == 1 {
                to[0].clone()
            } else {
                // The likely region of the language and script, if it is one of them.
                let probe = LanguageId { language: id.language.clone(), script: id.script.clone(), region: None, variants: vec![] };
                match add_likely(&probe).and_then(|m| m.region) {
                    Some(lr) if to.contains(&lr) => lr,
                    _ => to[0].clone(),
                }
            };
            id.region = Some(pick);
            return true;
        }
    }
    for i in 0..id.variants.len() {
        if let Some(to) = d.variant_alias.get(&id.variants[i]) {
            let to = to.to_ascii_lowercase();
            if id.variants.contains(&to) {
                id.variants.remove(i);
            } else {
                id.variants[i] = to;
            }
            id.variants.sort();
            return true;
        }
    }
    false
}

fn canonicalize_id(id: &mut LanguageId) {
    id.variants.sort();
    for _ in 0..16 {
        if !replace_aliases(id) {
            break;
        }
    }
}

/// The canonical value of -u- key `k`'s value `v` (aliases, "true" removed).
fn canonical_u_value(k: &str, v: &str) -> String {
    let d = data::locale();
    let mut v = v.to_string();
    if let Some(to) = d.value_alias.get(&('u', k.to_string(), v.clone())) {
        v = to.clone();
    }
    if (k == "rg" || k == "sd") && !v.is_empty() {
        if let Some(to) = d.subdivision_alias.get(&v) {
            if let Some(first) = to.first() {
                v = first.to_ascii_lowercase();
                // A region code alone ("FR") stands for the whole region: "frzzzz".
                if v.len() == 2 {
                    v.push_str("zzzz");
                }
            }
        }
    }
    if v == "true" {
        v.clear();
    }
    v
}

/// CanonicalizeUnicodeLocaleId (6.2.2) of a structurally valid tag.
pub fn canonicalize(t: &mut LanguageTag) {
    canonicalize_id(&mut t.id);
    // -u-: attributes in order without repeats; the first of each key, sorted; values canonical.
    let mut attrs: Vec<String> = Vec::new();
    for a in &t.u_attributes {
        if !attrs.contains(a) {
            attrs.push(a.clone());
        }
    }
    attrs.sort();
    t.u_attributes = attrs;
    let mut kw: Vec<(String, String)> = Vec::new();
    for (k, v) in &t.u_keywords {
        if kw.iter().any(|(x, _)| x == k) {
            continue;
        }
        kw.push((k.clone(), canonical_u_value(k, v)));
    }
    kw.sort_by(|a, b| a.0.cmp(&b.0));
    t.u_keywords = kw;
    // -t-: tlang canonical (and lower case when written), fields sorted, values' aliases.
    if let Some(l) = &mut t.t_lang {
        canonicalize_id(l);
    }
    let d = data::locale();
    let mut tf: Vec<(String, String)> = Vec::new();
    for (k, v) in &t.t_fields {
        if tf.iter().any(|(x, _)| x == k) {
            continue;
        }
        let v = d.value_alias.get(&('t', k.clone(), v.clone())).cloned().unwrap_or_else(|| v.clone());
        tf.push((k.clone(), v));
    }
    tf.sort_by(|a, b| a.0.cmp(&b.0));
    t.t_fields = tf;
}

/// Parses and canonicalizes; `None` if not structurally valid.
pub fn canonical_tag(s: &str) -> Option<String> {
    let mut t = parse(s)?;
    canonicalize(&mut t);
    Some(t.to_tag())
}

// ---------------------------------------------------------------------------- likely subtags

fn lookup_likely(lang: &str, script: Option<&str>, region: Option<&str>) -> Option<LanguageId> {
    let mut k = lang.to_string();
    if let Some(s) = script {
        k.push('_');
        k.push_str(s);
    }
    if let Some(r) = region {
        k.push('_');
        k.push_str(r);
    }
    let to = data::locale().likely.get(&k)?;
    parse_cldr_id(to)
}

/// Add Likely Subtags (UTS #35 4.4.1); `None` when nothing matches (the tag stays as it is).
pub fn add_likely(id: &LanguageId) -> Option<LanguageId> {
    let lang = id.language.as_str();
    let script = id.script.as_deref();
    let region = id.region.as_deref();
    let tries: [(&str, Option<&str>, Option<&str>); 6] = [
        (lang, script, region),
        (lang, script, None),
        (lang, None, region),
        (lang, None, None),
        ("und", script, region),
        ("und", script, None),
    ];
    for (l, s, r) in tries {
        if (s.is_none() && script.is_some() && l == "und") || (l == "und" && s.is_none() && r.is_none()) {
            continue;
        }
        if s.is_none() && r.is_none() && l != lang {
            continue;
        }
        if let Some(m) = lookup_likely(l, s, r) {
            let mut out = id.clone();
            if out.language == "und" {
                out.language = m.language;
            }
            if out.script.is_none() {
                out.script = m.script;
            }
            if out.region.is_none() {
                out.region = m.region;
            }
            return Some(out);
        }
    }
    if lang == "und" && script.is_none() {
        if let Some(m) = lookup_likely("und", None, region) {
            let mut out = id.clone();
            out.language = m.language;
            out.script = m.script;
            if out.region.is_none() {
                out.region = m.region;
            }
            return Some(out);
        }
        if let Some(m) = lookup_likely("und", None, None) {
            let mut out = id.clone();
            out.language = m.language;
            out.script = m.script;
            if out.region.is_none() {
                out.region = m.region;
            }
            return Some(out);
        }
    }
    None
}

/// Remove Likely Subtags (UTS #35 4.4.2), favoring the region ("favor region").
pub fn remove_likely(id: &LanguageId) -> LanguageId {
    let Some(max) = add_likely(id) else { return id.clone() };
    let base = |l: &str, s: Option<&str>, r: Option<&str>| LanguageId {
        language: l.to_string(),
        script: s.map(String::from),
        region: r.map(String::from),
        variants: vec![],
    };
    let target = (max.language.clone(), max.script.clone(), max.region.clone());
    for (s, r) in [(None, None), (None, max.region.as_deref()), (max.script.as_deref(), None)] {
        let trial = base(&max.language, s, r);
        if let Some(m) = add_likely(&trial) {
            if (m.language, m.script, m.region) == target {
                let mut out = trial;
                out.variants = id.variants.clone();
                return out;
            }
        }
    }
    let mut out = max;
    out.variants = id.variants.clone();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_forms() {
        let c = |s: &str| canonical_tag(s);
        assert_eq!(c("TH-th").as_deref(), Some("th-TH"));
        assert_eq!(c("cmn-hans-cn").as_deref(), Some("zh-Hans-CN"));
        assert_eq!(c("sgn-GR").as_deref(), Some("gss"));
        assert_eq!(c("de-DD").as_deref(), Some("de-DE"));
        assert_eq!(c("sh").as_deref(), Some("sr-Latn"));
        assert_eq!(c("sh-Cyrl").as_deref(), Some("sr-Cyrl"));
        assert_eq!(c("cnr-BA").as_deref(), Some("sr-BA"));
        assert_eq!(c("ru-SU").as_deref(), Some("ru-RU"));
        assert_eq!(c("hy-SU").as_deref(), Some("hy-AM"));
        assert_eq!(c("ja-latn-hepburn-heploc").as_deref(), Some("ja-Latn-alalc97"));
        assert_eq!(c("art-lojban").as_deref(), Some("jbo"));
        assert_eq!(c("und-u-ca-ethiopic-amete-alem").as_deref(), Some("und-u-ca-ethioaa"));
        assert_eq!(c("und-u-kn-true").as_deref(), Some("und-u-kn"));
        assert_eq!(c("und-u-tz-eire").as_deref(), Some("und-u-tz-iedub"));
        assert_eq!(c("und-NO-u-sd-no23").as_deref(), Some("und-NO-u-sd-no50"));
        assert_eq!(c("sl-t-sl-rozaj-biske-1994").as_deref(), Some("sl-t-sl-1994-biske-rozaj"));
        assert_eq!(c("DE-T-M0-DIN-K0-QWERTZ").as_deref(), Some("de-t-k0-qwertz-m0-din"));
        assert_eq!(c("en-t-iw").as_deref(), Some("en-t-he"));
        assert_eq!(c("und-Latn-t-und-hani-m0-names").as_deref(), Some("und-Latn-t-und-hani-m0-prprname"));
        assert_eq!(c("en-a-bar-u-baz-x-u-foo").as_deref(), Some("en-a-bar-u-baz-x-u-foo"));
        for bad in ["", "i", "x", "u", "419", "u-nu-latn-cu-bob", "hans-cmn-cn", "cmn-hans-cn-u-u", "cmn-hans-cn-t-u-ca-u", "de-gregory-gregory", "en-US-", "root", "en-u-ca-", "a-b-c"] {
            assert_eq!(c(bad), None, "{bad}");
        }
    }

    #[test]
    fn likely() {
        let l = |s: &str| {
            let t = parse(s).unwrap();
            add_likely(&t.id).map(|i| i.to_tag())
        };
        assert_eq!(l("th").as_deref(), Some("th-Thai-TH"));
        assert_eq!(l("und").as_deref(), Some("en-Latn-US"));
        assert_eq!(l("und-Thai").as_deref(), Some("th-Thai-TH"));
        let m = |s: &str| remove_likely(&parse(s).unwrap().id).to_tag();
        assert_eq!(m("th-Thai-TH"), "th");
        assert_eq!(m("zh-Hant-TW"), "zh-TW");
        assert_eq!(m("en-Latn-US"), "en");
    }
}
