//! Colours for code: Rust, TOML, CSS, SQL and PHS pages split into tokens a line at a time, as
//! Monaco's Monarch tokenizer does, with the one state that crosses lines - inside a `/* */` comment,
//! or inside a PHS tag - carried from line to line.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Plain,
    Keyword,
    Type,
    String,
    Number,
    Comment,
    Macro,
    Attribute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
    Toml,
    Css,
    /// SQL: keywords in any case, `--` and `/* */` comments, 'strings', "names", `names`, [names].
    Sql,
    /// A page of ภาษาไผ่ · PHS (phai-phs docs/phs.md): HTML with `<?= ?>`, `<?phs ?>`... the tags as
    /// keywords, the Rust inside them as Rust, HTML's tag names as types.
    Phs,
    Text,
}

impl Language {
    pub fn of(path: &str) -> Language {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".rs") {
            Language::Rust
        } else if lower.ends_with(".toml") || lower.ends_with(".phf") || lower.ends_with(".phaiform") {
            Language::Toml
        } else if lower.ends_with(".css") {
            Language::Css
        } else if lower.ends_with(".sql") {
            Language::Sql
        } else if lower.ends_with(".phs") && !is_translation(&lower) {
            Language::Phs
        } else {
            Language::Text
        }
    }
}

impl Language {
    /// A language by its name in a form (`language = "sql"`), else plain text.
    pub fn named(name: &str) -> Language {
        match name.to_ascii_lowercase().as_str() {
            "rust" => Language::Rust,
            "toml" => Language::Toml,
            "css" => Language::Css,
            "sql" => Language::Sql,
            "phs" => Language::Phs,
            _ => Language::Text,
        }
    }

    /// What starts a line comment (Ctrl+/ puts it in).
    pub fn comment_mark(self) -> &'static str {
        match self {
            Language::Toml => "#",
            Language::Phs => "<?#",
            Language::Sql => "--",
            _ => "//",
        }
    }
}

/// A form's words in another language, `main.en.phs` (to move to `.pht`: phai-phs blueprint ร-ข):
/// text, not a page.
fn is_translation(lower: &str) -> bool {
    let name = lower.rsplit(['/', '\\']).next().unwrap_or(lower);
    let stem = &name[..name.len() - 4];
    stem.rsplit_once('.').is_some_and(|(_, lang)| (2..=3).contains(&lang.len()) && lang.bytes().all(|b| b.is_ascii_lowercase()))
}

/// A PHS page's line: HTML outside the tags, Rust inside. `open` says the line starts inside a tag
/// that began on an earlier line (a long `<?phs ... ?>`); it says the same of the next line.
fn phs_line_tokens(line: &str, mut open: bool) -> (Vec<(usize, usize, Token)>, bool) {
    let mut out: Vec<(usize, usize, Token)> = Vec::new();
    let plain = |out: &mut Vec<(usize, usize, Token)>, a: usize, b: usize| {
        if a < b {
            match out.last_mut() {
                Some(last) if last.2 == Token::Plain && last.1 == a => last.1 = b,
                _ => out.push((a, b, Token::Plain)),
            }
        }
    };
    let mut i = 0;
    let b = line.as_bytes();
    while i < b.len() {
        if open {
            // Rust up to `?>`
            let end = line[i..].find("?>").map(|k| i + k).unwrap_or(b.len());
            let (toks, _) = line_tokens(Language::Rust, &line[i..end], false);
            out.extend(toks.into_iter().map(|(a, z, t)| (a + i, z + i, t)));
            if end < b.len() {
                out.push((end, end + 2, Token::Keyword));
                open = false;
                i = end + 2;
            } else {
                i = end;
            }
            continue;
        }
        if line[i..].starts_with("<?#") {
            let end = line[i..].find("?>").map(|k| i + k + 2).unwrap_or(b.len());
            out.push((i, end, Token::Comment));
            i = end;
            continue;
        }
        if line[i..].starts_with("<?") {
            let name_len = ["<?=", "<?raw", "<?phs", "<?part", "<?debug", "<?slot"].iter().find(|t| line[i..].starts_with(**t)).map(|t| t.len()).unwrap_or(2);
            out.push((i, i + name_len, Token::Keyword));
            i += name_len;
            open = true;
            continue;
        }
        if line[i..].starts_with("<!--") {
            let end = line[i..].find("-->").map(|k| i + k + 3).unwrap_or(b.len());
            out.push((i, end, Token::Comment));
            i = end;
            continue;
        }
        if b[i] == b'<' && b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'/' || *c == b'!') {
            let start = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'/' || b[i] == b'!' || b[i] == b'-') {
                i += 1;
            }
            out.push((start, i, Token::Type));
            continue;
        }
        if b[i] == b'"' {
            // an attribute's value, up to its quote or a tag inside it
            let start = i;
            i += 1;
            while i < b.len() && b[i] != b'"' && !line[i..].starts_with("<?") {
                i += 1;
            }
            if i < b.len() && b[i] == b'"' {
                i += 1;
            }
            out.push((start, i, Token::String));
            continue;
        }
        let start = i;
        i += line[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        plain(&mut out, start, i);
    }
    (out, open)
}

/// SQL's keywords, written in capitals here; matched in any case.
pub const SQL_KEYWORDS: &[&str] = &[
    "ADD", "ALL", "ALTER", "ANALYZE", "AND", "AS", "ASC", "ATTACH", "AUTOINCREMENT", "BEGIN", "BETWEEN", "BY", "CASCADE", "CASE", "CAST", "CHECK", "COLLATE", "COLUMN", "COMMIT", "CONFLICT", "CONSTRAINT", "CREATE", "CROSS", "CURRENT_DATE", "CURRENT_TIME", "CURRENT_TIMESTAMP", "DATABASE", "DEFAULT", "DEFERRABLE", "DELETE", "DESC", "DETACH", "DISTINCT", "DO", "DROP", "EACH", "ELSE", "END", "ESCAPE", "EXCEPT", "EXISTS", "EXPLAIN", "FALSE", "FILTER", "FOR", "FOREIGN", "FROM", "FULL", "GLOB", "GROUP", "HAVING", "IF", "IGNORE", "IN", "INDEX", "INNER", "INSERT", "INSTEAD", "INTERSECT", "INTO", "IS", "ISNULL", "JOIN", "KEY", "LEFT", "LIKE", "LIMIT", "MATCH", "NATURAL", "NO", "NOT", "NOTHING", "NOTNULL", "NULL", "OF", "OFFSET", "ON", "OR", "ORDER", "OUTER", "OVER", "PARTITION", "PLAN", "PRAGMA", "PRIMARY", "QUERY", "RECURSIVE", "REFERENCES", "REGEXP", "REINDEX", "RELEASE", "RENAME", "REPLACE", "RESTRICT", "RETURNING", "RIGHT", "ROLLBACK", "ROW", "ROWS", "SAVEPOINT", "SELECT", "SET", "TABLE", "TEMP", "TEMPORARY", "THEN", "TO", "TRANSACTION", "TRIGGER", "TRUE", "UNION", "UNIQUE", "UPDATE", "USING", "VACUUM", "VALUES", "VIEW", "VIRTUAL", "WHEN", "WHERE", "WINDOW", "WITH", "WITHOUT",
];

/// SQL's types, coloured as types.
const SQL_TYPES: &[&str] = &["BIGINT", "BLOB", "BOOLEAN", "CHAR", "DATE", "DATETIME", "DECIMAL", "DOUBLE", "FLOAT", "INT", "INTEGER", "NUMERIC", "REAL", "SMALLINT", "TEXT", "TIME", "TIMESTAMP", "TINYINT", "VARCHAR"];

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while",
];

/// The tokens of one line as `(byte start, byte end, token)`, and whether a block comment is still
/// open at its end. `in_comment` says whether one was open at its start.
pub fn line_tokens(lang: Language, line: &str, in_comment: bool) -> (Vec<(usize, usize, Token)>, bool) {
    let mut out = Vec::new();
    if lang == Language::Text {
        out.push((0, line.len(), Token::Plain));
        return (out, false);
    }
    if lang == Language::Phs {
        return phs_line_tokens(line, in_comment);
    }
    let b = line.as_bytes();
    let mut i = 0;
    let mut open = in_comment;
    let line_comment: &[u8] = lang.comment_mark().as_bytes();
    while i < b.len() {
        let start = i;
        if open {
            match line[i..].find("*/") {
                Some(k) => {
                    i += k + 2;
                    open = false;
                }
                None => i = b.len(),
            }
            out.push((start, i, Token::Comment));
            continue;
        }
        let c = b[i];
        if b[i..].starts_with(line_comment) && !(lang == Language::Css && line_comment == b"//") {
            out.push((i, b.len(), Token::Comment));
            break;
        }
        if lang != Language::Toml && b[i..].starts_with(b"/*") {
            open = true;
            i += 2;
            out.push((start, i, Token::Comment));
            continue;
        }
        // SQL's quoted names: "name", `name`, [name].
        if lang == Language::Sql && (c == b'"' || c == b'`' || c == b'[') {
            let close = if c == b'[' { b']' } else { c };
            i += 1;
            while i < b.len() && b[i] != close {
                i += 1;
            }
            i = (i + 1).min(b.len());
            out.push((start, i, Token::Type));
            continue;
        }
        // SQL's strings: a quote doubled stays inside ('it''s'), no backslash escapes.
        if lang == Language::Sql && c == b'\'' {
            i += 1;
            loop {
                while i < b.len() && b[i] != b'\'' {
                    i += 1;
                }
                if i + 1 < b.len() && b[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                break;
            }
            i = (i + 1).min(b.len());
            out.push((start, i, Token::String));
            continue;
        }
        if c == b'"' || (c == b'\'' && lang != Language::Rust) {
            i += 1;
            while i < b.len() && b[i] != c {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(b.len());
            out.push((start, i, Token::String));
            continue;
        }
        if lang == Language::Rust && c == b'#' && b.get(i + 1).is_some_and(|n| *n == b'[' || *n == b'!') {
            let end = line[i..].find(']').map(|k| i + k + 1).unwrap_or(b.len());
            out.push((start, end, Token::Attribute));
            i = end;
            continue;
        }
        if c.is_ascii_digit() || (lang == Language::Css && c == b'#' && b.get(i + 1).is_some_and(|n| n.is_ascii_hexdigit())) {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                i += 1;
            }
            out.push((start, i, Token::Number));
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || (lang == Language::Css && b[i] == b'-')) {
                i += 1;
            }
            let word = &line[start..i];
            let token = match lang {
                Language::Rust if b.get(i) == Some(&b'!') => {
                    i += 1;
                    Token::Macro
                }
                Language::Rust if RUST_KEYWORDS.contains(&word) => Token::Keyword,
                Language::Rust if word.starts_with(|ch: char| ch.is_ascii_uppercase()) => Token::Type,
                Language::Toml if word == "true" || word == "false" => Token::Keyword,
                Language::Css if b.get(i) == Some(&b':') || word.starts_with("var") => Token::Keyword,
                Language::Sql if SQL_KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(word)) => Token::Keyword,
                Language::Sql if SQL_TYPES.iter().any(|k| k.eq_ignore_ascii_case(word)) => Token::Type,
                // A function's name: count(, upper(.
                Language::Sql if b.get(i) == Some(&b'(') => Token::Macro,
                _ => Token::Plain,
            };
            out.push((start, i, token));
            continue;
        }
        // Anything else - punctuation, spaces, Thai - one character as plain.
        i += line[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        match out.last_mut() {
            Some(last) if last.2 == Token::Plain && last.1 == start => last.1 = i,
            _ => out.push((start, i, Token::Plain)),
        }
    }
    (out, open)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lang: Language, line: &str) -> Vec<(String, Token)> {
        line_tokens(lang, line, false).0.into_iter().filter(|t| t.2 != Token::Plain).map(|(a, b, t)| (line[a..b].to_string(), t)).collect()
    }

    #[test]
    fn rust_keywords_types_strings_macros_and_comments() {
        let k = kinds(Language::Rust, r#"pub fn go(x: Option<u32>) { println!("ไทย {}", 42); } // done"#);
        assert!(k.contains(&("pub".into(), Token::Keyword)));
        assert!(k.contains(&("Option".into(), Token::Type)));
        assert!(k.contains(&("println!".into(), Token::Macro)));
        assert!(k.contains(&("\"ไทย {}\"".into(), Token::String)));
        assert!(k.contains(&("42".into(), Token::Number)));
        assert!(k.contains(&("// done".into(), Token::Comment)));
    }

    #[test]
    fn a_block_comment_carries_to_the_next_line() {
        let (_, open) = line_tokens(Language::Rust, "let a = 1; /* starts", false);
        assert!(open);
        let (t, open) = line_tokens(Language::Rust, "still */ let b", true);
        assert!(!open);
        assert_eq!(t[0].2, Token::Comment);
    }

    #[test]
    fn sql_keywords_names_strings_and_comments() {
        let k = kinds(Language::Sql, r#"select "id", `n`, [x], count(*) from t where s = 'it''s ไทย' -- note"#);
        assert!(k.contains(&("select".into(), Token::Keyword)), "{k:?}");
        assert!(k.contains(&("from".into(), Token::Keyword)));
        assert!(k.contains(&("\"id\"".into(), Token::Type)));
        assert!(k.contains(&("`n`".into(), Token::Type)));
        assert!(k.contains(&("[x]".into(), Token::Type)));
        assert!(k.contains(&("count".into(), Token::Macro)));
        assert!(k.contains(&("'it''s ไทย'".into(), Token::String)), "{k:?}");
        assert!(k.contains(&("-- note".into(), Token::Comment)));
        assert!(!k.iter().any(|(w, _)| w == "t"), "a table's name is plain");
        assert!(kinds(Language::Sql, "CREATE TABLE a (b INTEGER)").contains(&("INTEGER".into(), Token::Type)));
        let (_, open) = line_tokens(Language::Sql, "select 1 /* a", false);
        assert!(open);
        assert_eq!(Language::of("query.sql"), Language::Sql);
        assert_eq!(Language::named("SQL"), Language::Sql);
        assert_eq!(Language::Sql.comment_mark(), "--");
    }

    #[test]
    fn phs_pages() {
        let k = kinds(Language::Phs, r#"<a href="/p/<?= p.id ?>"><?phs if let Some(x) = cart { ?> ไผ่ <?# note ?></a>"#);
        assert!(k.contains(&("<a".into(), Token::Type)), "{k:?}");
        assert!(k.contains(&("<?=".into(), Token::Keyword)));
        assert!(k.contains(&("?>".into(), Token::Keyword)));
        assert!(k.contains(&("<?phs".into(), Token::Keyword)));
        assert!(k.contains(&("if".into(), Token::Keyword)));
        assert!(k.contains(&("Some".into(), Token::Type)));
        assert!(k.contains(&("<?# note ?>".into(), Token::Comment)));
        assert!(k.contains(&("</a".into(), Token::Type)));
        // a tag that goes on to the next line
        let (_, open) = line_tokens(Language::Phs, "<?phs for p in", false);
        assert!(open);
        let (t, open) = line_tokens(Language::Phs, "  products { ?><li>", true);
        assert!(!open);
        assert!(t.iter().any(|x| x.2 == Token::Keyword));
        assert_eq!(Language::of("pages/shop.phs"), Language::Phs);
        assert_eq!(Language::of("pages/product/[id].phs"), Language::Phs);
        assert_eq!(Language::of("forms/main.en.phs"), Language::Text, "a form's translation stays text");
        assert_eq!(Language::Phs.comment_mark(), "<?#");
    }

    #[test]
    fn toml_and_css() {
        assert!(kinds(Language::Toml, r#"name = "x" # note"#).contains(&("# note".into(), Token::Comment)));
        assert!(kinds(Language::Css, "button { color: #12855f; }").contains(&("#12855f".into(), Token::Number)));
        assert_eq!(Language::of("a/b/main.rs"), Language::Rust);
        assert_eq!(Language::of("theme.css"), Language::Css);
    }
}
