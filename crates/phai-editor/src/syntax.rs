//! Colours for code: Rust, TOML, CSS and SQL split into tokens a line at a time, as Monaco's Monarch
//! tokenizer does, with the one state that crosses lines - inside a `/* */` comment - carried from
//! line to line.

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
            _ => Language::Text,
        }
    }

    /// What starts a line comment (Ctrl+/ puts it in).
    pub fn comment_mark(self) -> &'static str {
        match self {
            Language::Toml => "#",
            Language::Sql => "--",
            _ => "//",
        }
    }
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
    fn toml_and_css() {
        assert!(kinds(Language::Toml, r#"name = "x" # note"#).contains(&("# note".into(), Token::Comment)));
        assert!(kinds(Language::Css, "button { color: #12855f; }").contains(&("#12855f".into(), Token::Number)));
        assert_eq!(Language::of("a/b/main.rs"), Language::Rust);
        assert_eq!(Language::of("theme.css"), Language::Css);
    }
}
