//! Errors of the reader: every one is a SyntaxError of ECMA-262 (an early error, 5.1.4 and
//! the "Static Semantics: Early Errors" clauses, or a grammar that does not match).

use std::fmt;

/// A place in the source: byte offsets into the UTF-8 text, `start..end`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: u32, end: u32) -> Span {
        Span { start, end }
    }
    pub fn to(self, other: Span) -> Span {
        Span { start: self.start, end: other.end }
    }
}

/// A SyntaxError, with where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub message: String,
    pub span: Span,
}

impl SyntaxError {
    pub fn new(message: impl Into<String>, span: Span) -> SyntaxError {
        SyntaxError { message: message.into(), span }
    }

    /// Line and column (both from 1; the column counts UTF-16 code units as editors and
    /// browsers do) of the error's start in `source`.
    pub fn line_column(&self, source: &str) -> (u32, u32) {
        line_column(source, self.span.start)
    }
}

/// Line and column (from 1) of byte offset `at`. Lines end at LF, CR, CR LF, LS and PS (12.3).
pub fn line_column(source: &str, at: u32) -> (u32, u32) {
    let at = (at as usize).min(source.len());
    let mut line = 1u32;
    let mut col = 1u32;
    let mut prev_cr = false;
    for (i, c) in source.char_indices() {
        if i >= at {
            break;
        }
        match c {
            '\n' if prev_cr => {}
            '\n' | '\r' | '\u{2028}' | '\u{2029}' => {
                line += 1;
                col = 1;
            }
            c => col += c.len_utf16() as u32,
        }
        prev_cr = c == '\r';
    }
    (line, col)
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SyntaxError: {} (at {}..{})", self.message, self.span.start, self.span.end)
    }
}

impl std::error::Error for SyntaxError {}
