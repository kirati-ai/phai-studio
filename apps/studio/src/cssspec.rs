//! F1 on a CSS name: its definition in the W3C specification, read from a copy on this computer
//! (the CSS Working Group's drafts, `csswg-drafts`, each spec's source in `<spec>/Overview.bs`), so
//! it works offline. Lifted from what phai-browser's session did by hand on 2026-12-14 (the owner:
//! "อะไรที่ ai ทำได้ phai studio ก็ต้องทำได้เหมือนๆ กัน"): before writing a CSS rule, read the spec.
//!
//! The specs are found, in order: `PHAI_CSS_SPECS`; `specs\csswg-drafts` beside Phai Studio; the
//! source tree's sibling `phai-browser\servo-deps\csswg-drafts` (a developer's machine). The index of
//! every definition is made once a session, on the first F1 (one pass over the `.bs` files).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Where a name is defined: the spec's source file and the line (from 0).
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub file: PathBuf,
    pub line: usize,
}

/// What kind of definition a line is, in the order one is preferred over another for a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// `<pre class=propdef>` or `descdef` with `Name: a, b`: a whole definition.
    Full,
    /// `<pre class="propdef partial">`: a level that only adds to an earlier one.
    Partial,
    /// `<dfn ...>name</dfn>` anywhere: a value, a function, a term.
    Term,
}

/// One candidate: kind, the spec's level (higher wins among equals), where.
type Candidate = (Kind, u32, Definition);

/// The folder holding the specs, if there is one.
pub fn specs_root() -> Option<PathBuf> {
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("PHAI_CSS_SPECS") {
        places.push(PathBuf::from(p));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        places.push(dir.join("specs").join("csswg-drafts"));
    }
    // The source tree: apps/studio -> phai-studio -> its parent, beside phai-browser.
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    if let Some(garden) = source.ancestors().nth(3) {
        places.push(garden.join("phai-browser").join("servo-deps").join("csswg-drafts"));
    }
    places.into_iter().find(|p| p.join("css2").is_dir() || p.join("css-flexbox-1").is_dir())
}

/// The level of a spec folder's name: `css-flexbox-1` is 1, `css2` is 2, none is 0.
fn level_of(folder: &str) -> u32 {
    let digits: String = folder.chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    digits.chars().rev().collect::<String>().parse().unwrap_or(0)
}

/// The names a `Name:` line of a definition table gives (`Name: row-gap, column-gap`).
fn names_of_line(line: &str) -> Option<Vec<String>> {
    let rest = line.trim_start().strip_prefix("Name:")?;
    Some(rest.split(',').map(|n| n.trim().to_ascii_lowercase()).filter(|n| !n.is_empty()).collect())
}

/// The text of each `<dfn ...>text</dfn>` on a line (lower case, entities and tags left as they are).
fn dfns_of_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(i) = rest.find("<dfn") {
        rest = &rest[i + 4..];
        let Some(open_end) = rest.find('>') else { break };
        let after = &rest[open_end + 1..];
        let Some(close) = after.find("</dfn>") else { break };
        let text = after[..close].trim();
        if !text.is_empty() && !text.contains('<') {
            out.push(text.to_ascii_lowercase());
        }
        rest = &after[close..];
    }
    out
}

/// The candidates one spec source gives, by name.
fn scan(text: &str, file: &Path, level: u32, into: &mut HashMap<String, Vec<Candidate>>) {
    // inside a `<pre class=propdef>` / `descdef` block, and whether it is partial
    let mut table: Option<Kind> = None;
    for (line_no, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("<pre class") && (trimmed.contains("propdef") || trimmed.contains("descdef")) {
            table = Some(if trimmed.contains("partial") { Kind::Partial } else { Kind::Full });
            continue;
        }
        if trimmed.starts_with("</pre>") {
            table = None;
            continue;
        }
        let at = || Definition { file: file.to_path_buf(), line: line_no };
        if let Some(kind) = table {
            if let Some(names) = names_of_line(trimmed) {
                for name in names {
                    into.entry(name).or_default().push((kind, level, at()));
                }
            }
            continue;
        }
        for name in dfns_of_line(line) {
            into.entry(name).or_default().push((Kind::Term, level, at()));
        }
    }
}

/// Every spec's definitions under `root`, best first for each name.
pub fn index(root: &Path) -> HashMap<String, Vec<Definition>> {
    let mut all: HashMap<String, Vec<Candidate>> = HashMap::new();
    let Ok(folders) = std::fs::read_dir(root) else { return HashMap::new() };
    for folder in folders.flatten() {
        let name = folder.file_name().to_string_lossy().to_string();
        let source = folder.path().join("Overview.bs");
        let Ok(text) = std::fs::read_to_string(&source) else { continue };
        scan(&text, &source, level_of(&name), &mut all);
    }
    all.into_iter()
        .map(|(name, mut found)| {
            // a whole definition before a partial one before a term; then the higher level
            found.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
            (name, found.into_iter().map(|c| c.2).collect())
        })
        .collect()
}

/// The definition of `name` (a property, descriptor, value or function; `@media`, `flex()` and
/// `<length>` are taken as `@media`, `flex` and `length` too), from the index made once.
pub fn lookup(name: &str) -> Option<Definition> {
    static INDEX: OnceLock<HashMap<String, Vec<Definition>>> = OnceLock::new();
    let index = INDEX.get_or_init(|| specs_root().map(|root| index(&root)).unwrap_or_default());
    find_in(index, name)
}

fn find_in(index: &HashMap<String, Vec<Definition>>, name: &str) -> Option<Definition> {
    let name = name.trim().to_ascii_lowercase();
    let bare = name.trim_end_matches("()").trim_start_matches('<').trim_end_matches('>').to_string();
    [name.clone(), bare.clone(), format!("{bare}()"), format!("&lt;{bare}>"), format!("<{bare}>")]
        .iter()
        .find_map(|n| index.get(n).and_then(|found| found.first().cloned()))
}

/// The CSS name at a place in a line (`col` counted in chars): letters, digits, `-`, `_` and a
/// leading `@` (`@media`), `--custom` names too.
pub fn word_at(line: &str, col: usize) -> Option<String> {
    let chars: Vec<char> = line.chars().collect();
    let part = |c: char| c.is_alphanumeric() || c == '-' || c == '_' || c == '@';
    let mut start = col.min(chars.len());
    // at the end of a word (the caret just after it) the word is the one before
    if start == chars.len() || !part(chars[start]) {
        if start == 0 || !part(chars[start - 1]) {
            return None;
        }
        start -= 1;
    }
    let mut end = start;
    while start > 0 && part(chars[start - 1]) {
        start -= 1;
    }
    while end < chars.len() && part(chars[end]) {
        end += 1;
    }
    let word: String = chars[start..end].iter().collect();
    let word = word.trim_matches('-').to_string();
    (!word.is_empty()).then_some(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLEX: &str = "<h2>Flexibility</h2>\n<pre class=propdef>\nName: flex-grow\nValue: <<number [0,&infin;]>>\n</pre>\n<p>The <dfn value for=display>flex</dfn> value.\n<pre class=\"propdef partial\">\nName: row-gap, column-gap\n</pre>\n";
    const GAPS: &str = "<pre class=propdef>\nName: row-gap, column-gap\nValue: normal\n</pre>\n<dfn function>fit-content()</dfn>\n";

    fn idx() -> HashMap<String, Vec<Definition>> {
        let mut all = HashMap::new();
        scan(FLEX, Path::new("css-flexbox-1/Overview.bs"), 1, &mut all);
        scan(GAPS, Path::new("css-align-3/Overview.bs"), 3, &mut all);
        all.into_iter()
            .map(|(n, mut f)| {
                f.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
                (n, f.into_iter().map(|c| c.2).collect())
            })
            .collect()
    }

    #[test]
    fn a_property_is_found_at_its_name_line() {
        let d = find_in(&idx(), "flex-grow").unwrap();
        assert_eq!(d.file, Path::new("css-flexbox-1/Overview.bs"));
        assert_eq!(d.line, 2);
        assert_eq!(find_in(&idx(), "FLEX-GROW").unwrap().line, 2);
    }

    #[test]
    fn a_whole_definition_wins_over_a_partial_one() {
        // css-flexbox-1 only adds to row-gap; css-align-3 defines it
        let d = find_in(&idx(), "column-gap").unwrap();
        assert_eq!(d.file, Path::new("css-align-3/Overview.bs"));
    }

    #[test]
    fn values_and_functions_are_terms() {
        assert_eq!(find_in(&idx(), "flex").unwrap().line, 5);
        assert!(find_in(&idx(), "fit-content").is_some());
        assert!(find_in(&idx(), "fit-content()").is_some());
        assert!(find_in(&idx(), "no-such-thing").is_none());
    }

    #[test]
    fn the_word_at_the_caret() {
        let line = "  .bar { flex-grow: 1; row-gap: 4px }";
        assert_eq!(word_at(line, 12).as_deref(), Some("flex-grow"));
        // just after the word
        assert_eq!(word_at(line, 18).as_deref(), Some("flex-grow"));
        assert_eq!(word_at(line, 26).as_deref(), Some("row-gap"));
        assert_eq!(word_at("@media (width > 1px)", 3).as_deref(), Some("@media"));
        assert_eq!(word_at("  ", 1), None);
        assert_eq!(word_at("a { color: red }", 3), None);
    }

    #[test]
    fn levels_from_folder_names() {
        assert_eq!(level_of("css-flexbox-1"), 1);
        assert_eq!(level_of("css2"), 2);
        assert_eq!(level_of("selectors-4"), 4);
        assert_eq!(level_of("cssom-view"), 0);
    }

    /// On a machine with the specs: the real flex-grow and display are found where they are.
    #[test]
    fn the_real_specs_when_present() {
        let Some(root) = specs_root() else { return };
        let all = index(&root);
        let d = find_in(&all, "flex-grow").expect("flex-grow");
        assert!(d.file.to_string_lossy().contains("css-flexbox"), "{d:?}");
        let d = find_in(&all, "display").expect("display");
        assert!(d.file.to_string_lossy().contains("css-display"), "{d:?}");
    }
}
