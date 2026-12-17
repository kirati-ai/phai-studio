//! The lexer: ECMA-262 chapter 12 (ECMAScript Language: Lexical Grammar), with Annex B.1.1
//! (HTML-like comments) for scripts.
//!
//! 12 says which goal symbol is used depends on the syntactic context: InputElementDiv where a
//! `/` divides, InputElementRegExp where a regular expression may start, and the
//! TemplateTail variants after a substitution. The lexer reads in InputElementDiv by default;
//! the parser asks it to read the current token again as a regular expression
//! (`rescan_regexp`) or as a template continuation (`rescan_template`) where the grammar says
//! so. Everything is one pass over the text: linear in its length.

use crate::error::{Span, SyntaxError};
use crate::token::{Token, Value, T};
use crate::unicode::{is_identifier_part, is_identifier_start, is_line_terminator, is_whitespace};

type LResult<T> = Result<T, SyntaxError>;

#[derive(Clone)]
pub struct Lexer<'a> {
    src: &'a str,
    b: &'a [u8],
    pos: usize,
    /// Annex B.1.1 HTML-like comments are read (scripts only; never in modules).
    pub html_comments: bool,
    /// A token has been read: `-->` at the very start (InputElementHashbangOrRegExp) is a
    /// comment only before the first token.
    seen_token: bool,
    /// Where the source's lone surrogates were put (`crate::source_from_units`): a code point
    /// in `base..base + 0x800` stands for the surrogate `0xD800 + (it - base)` in literals.
    pub lone_base: Option<u32>,
}

fn err<T>(msg: &str, start: usize, end: usize) -> LResult<T> {
    Err(SyntaxError::new(msg, Span::new(start as u32, end as u32)))
}

fn hex_val(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        b'A'..=b'F' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

fn push_cp(out: &mut Vec<u16>, cp: u32) {
    if cp >= 0x10000 {
        let c = cp - 0x10000;
        out.push(0xD800 + (c >> 10) as u16);
        out.push(0xDC00 + (c & 0x3FF) as u16);
    } else {
        out.push(cp as u16);
    }
}

impl<'a> Lexer<'a> {
    /// A character of the source text as UTF-16, a lone surrogate given back as itself.
    fn push_src(&self, out: &mut Vec<u16>, ch: char) {
        match self.lone_base {
            Some(b) if (b..b + 0x800).contains(&(ch as u32)) => out.push(0xD800 + (ch as u32 - b) as u16),
            _ => push_cp(out, ch as u32),
        }
    }

    /// Source text as UTF-16, as `push_src` gives each character.
    fn units(&self, s: &str) -> Box<[u16]> {
        let mut v = Vec::with_capacity(s.len());
        for ch in s.chars() {
            self.push_src(&mut v, ch);
        }
        v.into_boxed_slice()
    }

    pub fn new(src: &'a str) -> Lexer<'a> {
        Lexer { src, b: src.as_bytes(), pos: 0, html_comments: true, seen_token: false, lone_base: None }
    }

    pub fn source(&self) -> &'a str {
        self.src
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    fn peek_char(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn char_at(&self, at: usize) -> Option<char> {
        self.src.get(at..).and_then(|s| s.chars().next())
    }

    fn byte(&self, at: usize) -> u8 {
        *self.b.get(at).unwrap_or(&0)
    }

    /// Skips WhiteSpace, LineTerminator and Comment (12.2-12.5, B.1.1). Returns whether a
    /// line terminator was crossed.
    fn skip_trivia(&mut self, mut nl: bool) -> LResult<bool> {
        // 12.5 HashbangComment: only at the very start of a Script or Module.
        if self.pos == 0 && self.b.starts_with(b"#!") {
            self.pos = 2;
            self.skip_line_comment();
        }
        loop {
            let c = self.byte(self.pos);
            match c {
                b' ' | b'\t' | 0x0B | 0x0C => self.pos += 1,
                b'\n' | b'\r' => {
                    self.pos += 1;
                    nl = true;
                }
                b'/' => match self.byte(self.pos + 1) {
                    b'/' => {
                        self.pos += 2;
                        self.skip_line_comment();
                    }
                    b'*' => {
                        if self.skip_block_comment()? {
                            nl = true;
                        }
                    }
                    _ => return Ok(nl),
                },
                // B.1.1 SingleLineHTMLOpenComment :: `<!--` SingleLineCommentChars_opt
                b'<' if self.html_comments && self.b[self.pos..].starts_with(b"<!--") => {
                    self.pos += 4;
                    self.skip_line_comment();
                }
                // B.1.1 SingleLineHTMLCloseComment :: LineTerminatorSequence HTMLCloseComment,
                // and MultiLineComment with a line terminator followed by HTMLCloseComment.
                // HTMLCloseComment :: WhiteSpaceSequence_opt SingleLineDelimitedCommentSequence_opt `-->` ...
                // so only whitespace and single-line delimited comments may precede `-->` on its line.
                b'-' if self.html_comments && (nl || !self.seen_token) && self.b[self.pos..].starts_with(b"-->") => {
                    self.pos += 3;
                    self.skip_line_comment();
                }
                c if c >= 0x80 => {
                    let ch = self.peek_char().unwrap();
                    if is_line_terminator(ch) {
                        nl = true;
                        self.pos += ch.len_utf8();
                    } else if is_whitespace(ch) {
                        self.pos += ch.len_utf8();
                    } else {
                        return Ok(nl);
                    }
                }
                _ => return Ok(nl),
            }
        }
    }

    fn skip_line_comment(&mut self) {
        while self.pos < self.b.len() {
            let c = self.b[self.pos];
            if c == b'\n' || c == b'\r' {
                return;
            }
            if c >= 0x80 {
                let ch = self.peek_char().unwrap();
                if is_line_terminator(ch) {
                    return;
                }
                self.pos += ch.len_utf8();
            } else {
                self.pos += 1;
            }
        }
    }

    /// 12.4 MultiLineComment. Returns whether it holds a line terminator.
    fn skip_block_comment(&mut self) -> LResult<bool> {
        let start = self.pos;
        self.pos += 2;
        let mut nl = false;
        loop {
            if self.pos >= self.b.len() {
                return err("unterminated comment", start, self.pos);
            }
            let c = self.b[self.pos];
            if c == b'*' && self.byte(self.pos + 1) == b'/' {
                self.pos += 2;
                return Ok(nl);
            }
            if c == b'\n' || c == b'\r' {
                nl = true;
                self.pos += 1;
            } else if c >= 0x80 {
                let ch = self.peek_char().unwrap();
                if is_line_terminator(ch) {
                    nl = true;
                }
                self.pos += ch.len_utf8();
            } else {
                self.pos += 1;
            }
        }
    }

    fn tok(&self, kind: T, start: usize, nl: bool) -> Token {
        Token {
            kind,
            span: Span::new(start as u32, self.pos as u32),
            nl_before: nl,
            escaped: false,
            legacy_octal: false,
            template_head: false,
            template_tail: false,
            template_error: None,
            value: Value::None,
        }
    }

    /// The next token in the InputElementDiv goal (12): `/` is a punctuator, `}` ends a block.
    pub fn next_token(&mut self) -> LResult<Token> {
        let nl = self.skip_trivia(false)?;
        self.seen_token = true;
        let start = self.pos;
        if self.pos >= self.b.len() {
            let mut t = Token::eof(self.pos as u32);
            t.nl_before = true;
            return Ok(t);
        }
        let c = self.b[self.pos];
        let p = |lx: &mut Self, n: usize, k: T| -> LResult<Token> {
            lx.pos += n;
            Ok(lx.tok(k, start, nl))
        };
        let at = |lx: &Self, i: usize| lx.byte(lx.pos + i);
        match c {
            b'{' => p(self, 1, T::LBrace),
            b'}' => p(self, 1, T::RBrace),
            b'(' => p(self, 1, T::LParen),
            b')' => p(self, 1, T::RParen),
            b'[' => p(self, 1, T::LBracket),
            b']' => p(self, 1, T::RBracket),
            b';' => p(self, 1, T::Semi),
            b',' => p(self, 1, T::Comma),
            b':' => p(self, 1, T::Colon),
            b'~' => p(self, 1, T::Tilde),
            b'.' => {
                if at(self, 1).is_ascii_digit() {
                    self.read_number(start, nl)
                } else if at(self, 1) == b'.' && at(self, 2) == b'.' {
                    p(self, 3, T::Ellipsis)
                } else {
                    p(self, 1, T::Dot)
                }
            }
            b'<' => match (at(self, 1), at(self, 2)) {
                (b'<', b'=') => p(self, 3, T::ShlEq),
                (b'<', _) => p(self, 2, T::Shl),
                (b'=', _) => p(self, 2, T::LtEq),
                _ => p(self, 1, T::Lt),
            },
            b'>' => match (at(self, 1), at(self, 2), at(self, 3)) {
                (b'>', b'>', b'=') => p(self, 4, T::UShrEq),
                (b'>', b'>', _) => p(self, 3, T::UShr),
                (b'>', b'=', _) => p(self, 3, T::ShrEq),
                (b'>', _, _) => p(self, 2, T::Shr),
                (b'=', _, _) => p(self, 2, T::GtEq),
                _ => p(self, 1, T::Gt),
            },
            b'=' => match (at(self, 1), at(self, 2)) {
                (b'=', b'=') => p(self, 3, T::EqEqEq),
                (b'=', _) => p(self, 2, T::EqEq),
                (b'>', _) => p(self, 2, T::Arrow),
                _ => p(self, 1, T::Eq),
            },
            b'!' => match (at(self, 1), at(self, 2)) {
                (b'=', b'=') => p(self, 3, T::NotEqEq),
                (b'=', _) => p(self, 2, T::NotEq),
                _ => p(self, 1, T::Bang),
            },
            b'+' => match at(self, 1) {
                b'+' => p(self, 2, T::PlusPlus),
                b'=' => p(self, 2, T::PlusEq),
                _ => p(self, 1, T::Plus),
            },
            b'-' => match at(self, 1) {
                b'-' => p(self, 2, T::MinusMinus),
                b'=' => p(self, 2, T::MinusEq),
                _ => p(self, 1, T::Minus),
            },
            b'*' => match (at(self, 1), at(self, 2)) {
                (b'*', b'=') => p(self, 3, T::StarStarEq),
                (b'*', _) => p(self, 2, T::StarStar),
                (b'=', _) => p(self, 2, T::StarEq),
                _ => p(self, 1, T::Star),
            },
            b'%' => match at(self, 1) {
                b'=' => p(self, 2, T::PercentEq),
                _ => p(self, 1, T::Percent),
            },
            b'&' => match (at(self, 1), at(self, 2)) {
                (b'&', b'=') => p(self, 3, T::AmpAmpEq),
                (b'&', _) => p(self, 2, T::AmpAmp),
                (b'=', _) => p(self, 2, T::AmpEq),
                _ => p(self, 1, T::Amp),
            },
            b'|' => match (at(self, 1), at(self, 2)) {
                (b'|', b'=') => p(self, 3, T::PipePipeEq),
                (b'|', _) => p(self, 2, T::PipePipe),
                (b'=', _) => p(self, 2, T::PipeEq),
                _ => p(self, 1, T::Pipe),
            },
            b'^' => match at(self, 1) {
                b'=' => p(self, 2, T::CaretEq),
                _ => p(self, 1, T::Caret),
            },
            b'?' => match (at(self, 1), at(self, 2)) {
                (b'?', b'=') => p(self, 3, T::QQEq),
                (b'?', _) => p(self, 2, T::QQ),
                // 12.8 OptionalChainingPunctuator :: `?.` [lookahead ∉ DecimalDigit]
                (b'.', d) if !d.is_ascii_digit() => p(self, 2, T::QuestionDot),
                _ => p(self, 1, T::Question),
            },
            b'/' => match at(self, 1) {
                b'=' => p(self, 2, T::SlashEq),
                _ => p(self, 1, T::Slash),
            },
            b'0'..=b'9' => self.read_number(start, nl),
            b'"' | b'\'' => self.read_string(start, nl),
            b'`' => {
                self.pos += 1;
                self.read_template(start, nl, true)
            }
            b'#' => {
                // 12.7 PrivateIdentifier :: `#` IdentifierName
                self.pos += 1;
                let name_start = self.pos;
                let (name, escaped) = match self.read_identifier_name(start)? {
                    Some(x) => x,
                    None => return err("'#' must start a private name", start, start + 1),
                };
                let name = name.unwrap_or_else(|| self.src[name_start..self.pos].to_string());
                let mut t = self.tok(T::PrivateName, start, nl);
                t.escaped = escaped;
                t.value = Value::Name(name.into_boxed_str());
                Ok(t)
            }
            _ => {
                let id_start = self.pos;
                match self.read_identifier_name(start)? {
                    Some((name, escaped)) => {
                        let mut t = self.tok(T::Ident, id_start, nl);
                        if let Some(name) = name {
                            t.escaped = escaped;
                            t.value = Value::Name(name.into_boxed_str());
                        }
                        Ok(t)
                    }
                    None => {
                        let ch = self.peek_char().unwrap();
                        err(&format!("unexpected character U+{:04X}", ch as u32), start, start + ch.len_utf8())
                    }
                }
            }
        }
    }

    /// 12.7 IdentifierName :: IdentifierStart | IdentifierName IdentifierPart, with
    /// `\` UnicodeEscapeSequence (whose value must itself be an IdentifierStartChar or
    /// IdentifierPartChar: 12.7.1 Early Errors). Returns None when no IdentifierStart is here.
    /// The name is returned only when escapes made it differ from the source text.
    fn read_identifier_name(&mut self, tok_start: usize) -> LResult<Option<(Option<String>, bool)>> {
        let start = self.pos;
        let mut escaped = false;
        let mut out: Option<String> = None;
        let mut first = true;
        loop {
            let c = self.byte(self.pos);
            if c == b'\\' {
                let esc_start = self.pos;
                if self.byte(self.pos + 1) != b'u' {
                    return err("invalid escape in identifier", esc_start, self.pos + 1);
                }
                self.pos += 2;
                let cp = self.read_unicode_escape_body(esc_start)?;
                let ch = match char::from_u32(cp) {
                    Some(ch) => ch,
                    None => return err("escape is not an identifier character", esc_start, self.pos),
                };
                let ok = if first { is_identifier_start(ch) } else { is_identifier_part(ch) };
                if !ok {
                    return err("escape is not an identifier character", esc_start, self.pos);
                }
                let s = out.get_or_insert_with(|| self.src[start..esc_start].to_string());
                s.push(ch);
                escaped = true;
            } else if c < 0x80 {
                let ok = if first {
                    c.is_ascii_alphabetic() || c == b'$' || c == b'_'
                } else {
                    c.is_ascii_alphanumeric() || c == b'$' || c == b'_'
                };
                if !ok {
                    break;
                }
                if let Some(s) = out.as_mut() {
                    s.push(c as char);
                }
                self.pos += 1;
            } else {
                let ch = self.peek_char().unwrap();
                let ok = if first { is_identifier_start(ch) } else { is_identifier_part(ch) };
                if !ok {
                    break;
                }
                if let Some(s) = out.as_mut() {
                    s.push(ch);
                }
                self.pos += ch.len_utf8();
            }
            first = false;
        }
        let _ = tok_start;
        if first {
            return Ok(None);
        }
        Ok(Some((out, escaped)))
    }

    /// After `\u`: Hex4Digits | `{` CodePoint `}` (12.9.4 UnicodeEscapeSequence).
    fn read_unicode_escape_body(&mut self, esc_start: usize) -> LResult<u32> {
        match self.try_unicode_escape_body() {
            Some(v) => Ok(v),
            None => err("invalid Unicode escape", esc_start, self.pos.max(esc_start + 2)),
        }
    }

    fn try_unicode_escape_body(&mut self) -> Option<u32> {
        if self.byte(self.pos) == b'{' {
            let mut p = self.pos + 1;
            let mut v: u32 = 0;
            let mut n = 0;
            while let Some(d) = hex_val(self.byte(p)) {
                v = v.saturating_mul(16).saturating_add(d);
                if v > 0x10FFFF {
                    v = 0x110000;
                }
                p += 1;
                n += 1;
            }
            if n == 0 || self.byte(p) != b'}' || v > 0x10FFFF {
                // Leave pos where the error is, for the message.
                self.pos = p;
                return None;
            }
            self.pos = p + 1;
            Some(v)
        } else {
            let mut v = 0;
            for i in 0..4 {
                match hex_val(self.byte(self.pos + i)) {
                    Some(d) => v = v * 16 + d,
                    None => {
                        self.pos += i;
                        return None;
                    }
                }
            }
            self.pos += 4;
            Some(v)
        }
    }

    // ---------------------------------------------------------------------------------------
    // 12.9.3 Numeric Literals
    // ---------------------------------------------------------------------------------------

    /// Reads digits of `radix` with NumericLiteralSeparator `_` allowed between two digits
    /// when `sep` (12.9.3: DecimalDigits[Sep] :: DecimalDigits NumericLiteralSeparator DecimalDigit).
    /// Appends the digits to `out`; returns how many digits were read.
    fn digits(&mut self, radix: u32, sep: bool, out: &mut String) -> LResult<usize> {
        let mut n = 0;
        loop {
            let c = self.byte(self.pos);
            if c == b'_' {
                let next_ok = (self.byte(self.pos + 1) as char).is_digit(radix);
                if !sep || n == 0 || !next_ok {
                    return err("numeric separator must be between digits", self.pos, self.pos + 1);
                }
                self.pos += 1;
                continue;
            }
            if (c as char).is_digit(radix) {
                out.push(c as char);
                n += 1;
                self.pos += 1;
            } else {
                return Ok(n);
            }
        }
    }

    fn read_number(&mut self, start: usize, nl: bool) -> LResult<Token> {
        let c0 = self.byte(self.pos);
        let c1 = self.byte(self.pos + 1);
        let mut legacy = false;
        let mut digits = String::new();
        // NonDecimalIntegerLiteral[Sep]: 0b / 0o / 0x
        if c0 == b'0' && matches!(c1 | 0x20, b'b' | b'o' | b'x') {
            let radix = match c1 | 0x20 {
                b'b' => 2,
                b'o' => 8,
                _ => 16,
            };
            self.pos += 2;
            if self.byte(self.pos) == b'_' {
                return err("numeric separator must be between digits", self.pos, self.pos + 1);
            }
            let n = self.digits(radix, true, &mut digits)?;
            if n == 0 {
                return err("missing digits after the radix prefix", start, self.pos);
            }
            if self.byte(self.pos) == b'n' {
                self.pos += 1;
                self.check_after_number()?;
                let mut t = self.tok(T::BigInt, start, nl);
                t.value = Value::BigInt(digits.into_boxed_str(), radix);
                return Ok(t);
            }
            self.check_after_number()?;
            let v = radix_to_f64(&digits, radix);
            let mut t = self.tok(T::Num, start, nl);
            t.value = Value::Number(v);
            return Ok(t);
        }
        // LegacyOctalIntegerLiteral :: 0 OctalDigit ... / NonOctalDecimalIntegerLiteral :: 0 NonOctalDigit ...
        if c0 == b'0' && c1.is_ascii_digit() {
            self.pos += 1;
            let mut octal = true;
            while self.byte(self.pos).is_ascii_digit() {
                if self.byte(self.pos) >= b'8' {
                    octal = false;
                }
                digits.push(self.byte(self.pos) as char);
                self.pos += 1;
            }
            if self.byte(self.pos) == b'_' {
                return err("numeric separators are not allowed in legacy octal-like literals", self.pos, self.pos + 1);
            }
            if self.byte(self.pos) == b'n' {
                return err("a BigInt literal cannot start with 0", start, self.pos + 1);
            }
            legacy = true;
            if octal {
                // A LegacyOctalIntegerLiteral has no fraction or exponent.
                self.check_after_number()?;
                let v = radix_to_f64(&digits, 8);
                let mut t = self.tok(T::Num, start, nl);
                t.value = Value::Number(v);
                t.legacy_octal = true;
                return Ok(t);
            }
            // NonOctalDecimalIntegerLiteral: may go on as a DecimalLiteral (fraction, exponent).
        } else if c0 != b'.' {
            // DecimalIntegerLiteral :: 0 | NonZeroDigit NumericLiteralSeparator_opt DecimalDigits[+Sep]
            if c0 == b'0' {
                digits.push('0');
                self.pos += 1;
                if self.byte(self.pos) == b'_' {
                    return err("numeric separator must be between digits", self.pos, self.pos + 1);
                }
            } else {
                self.digits(10, true, &mut digits)?;
            }
            if self.byte(self.pos) == b'n' {
                // DecimalBigIntegerLiteral
                self.pos += 1;
                self.check_after_number()?;
                let mut t = self.tok(T::BigInt, start, nl);
                t.value = Value::BigInt(digits.into_boxed_str(), 10);
                return Ok(t);
            }
        }
        // Fraction: `.` DecimalDigits[+Sep]_opt
        if self.byte(self.pos) == b'.' {
            self.pos += 1;
            digits.push('.');
            if self.byte(self.pos) == b'_' {
                return err("numeric separator must be between digits", self.pos, self.pos + 1);
            }
            let sep_ok = !legacy;
            let n = self.digits(10, sep_ok, &mut digits)?;
            if c0 == b'.' && n == 0 {
                return err("invalid number", start, self.pos);
            }
        }
        // ExponentPart :: ExponentIndicator SignedInteger[+Sep]
        if self.byte(self.pos) | 0x20 == b'e' {
            let save = self.pos;
            self.pos += 1;
            digits.push('e');
            if matches!(self.byte(self.pos), b'+' | b'-') {
                digits.push(self.byte(self.pos) as char);
                self.pos += 1;
            }
            if self.byte(self.pos) == b'_' {
                return err("numeric separator must be between digits", self.pos, self.pos + 1);
            }
            let n = self.digits(10, !legacy, &mut digits)?;
            if n == 0 {
                return err("missing exponent digits", save, self.pos);
            }
        }
        if self.byte(self.pos) == b'n' {
            return err("a BigInt literal must be an integer", start, self.pos + 1);
        }
        self.check_after_number()?;
        let v: f64 = if digits.starts_with('.') {
            format!("0{}", digits).parse().unwrap_or(f64::NAN)
        } else if digits.ends_with('.') {
            digits[..digits.len() - 1].parse().unwrap_or(f64::NAN)
        } else {
            digits.replace(".e", "e").replace(".E", "e").parse().unwrap_or(f64::NAN)
        };
        let mut t = self.tok(T::Num, start, nl);
        t.value = Value::Number(v);
        t.legacy_octal = legacy;
        Ok(t)
    }

    /// 12.9.3: "The SourceCharacter immediately following a NumericLiteral must not be an
    /// IdentifierStart or DecimalDigit."
    fn check_after_number(&mut self) -> LResult<()> {
        let c = self.byte(self.pos);
        let bad = if c == b'\\' {
            true
        } else if c < 0x80 {
            c.is_ascii_alphanumeric() || c == b'$' || c == b'_'
        } else {
            self.peek_char().map(is_identifier_start).unwrap_or(false)
        };
        if bad {
            return err("an identifier or digit cannot directly follow a number", self.pos, self.pos + 1);
        }
        Ok(())
    }

    // ---------------------------------------------------------------------------------------
    // 12.9.4 String Literals
    // ---------------------------------------------------------------------------------------

    fn read_string(&mut self, start: usize, nl: bool) -> LResult<Token> {
        let quote = self.b[self.pos];
        self.pos += 1;
        let mut out: Vec<u16> = Vec::new();
        let mut legacy = false;
        loop {
            if self.pos >= self.b.len() {
                return err("unterminated string", start, self.pos);
            }
            let c = self.b[self.pos];
            if c == quote {
                self.pos += 1;
                break;
            }
            match c {
                b'\n' | b'\r' => return err("unterminated string", start, self.pos),
                b'\\' => {
                    let esc = self.pos;
                    self.pos += 1;
                    match self.read_escape(false)? {
                        Escape::Units(u) => out.extend_from_slice(&u),
                        Escape::None => {}
                        Escape::Legacy(u) => {
                            legacy = true;
                            out.extend_from_slice(&u);
                        }
                        Escape::Invalid(msg) => return err(msg, esc, self.pos.max(esc + 2)),
                    }
                }
                c if c < 0x80 => {
                    out.push(c as u16);
                    self.pos += 1;
                }
                _ => {
                    // LS and PS are allowed in string literals (12.9.4, ES2019).
                    let ch = self.peek_char().unwrap();
                    self.push_src(&mut out, ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        let mut t = self.tok(T::Str, start, nl);
        t.legacy_octal = legacy;
        t.value = Value::Str(out.into_boxed_slice());
        Ok(t)
    }

    /// After a `\` in a string (`template == false`) or template: EscapeSequence,
    /// LineContinuation, and in strings the legacy forms (12.9.4, B... now in the main grammar
    /// as LegacyOctalEscapeSequence and NonOctalDecimalEscapeSequence). In templates those
    /// legacy forms and bad `\x`/`\u` are NotEscapeSequence (12.9.6).
    fn read_escape(&mut self, template: bool) -> LResult<Escape> {
        let Some(ch) = self.peek_char() else {
            return Ok(Escape::Invalid("unterminated escape"));
        };
        self.pos += ch.len_utf8();
        let one = |u: u16| Ok(Escape::Units(vec![u]));
        match ch {
            // LineContinuation :: `\` LineTerminatorSequence
            '\r' => {
                if self.byte(self.pos) == b'\n' {
                    self.pos += 1;
                }
                Ok(Escape::None)
            }
            '\n' | '\u{2028}' | '\u{2029}' => Ok(Escape::None),
            '\'' => one(0x27),
            '"' => one(0x22),
            '\\' => one(0x5C),
            'b' => one(0x08),
            'f' => one(0x0C),
            'n' => one(0x0A),
            'r' => one(0x0D),
            't' => one(0x09),
            'v' => one(0x0B),
            '0' if !self.byte(self.pos).is_ascii_digit() => one(0),
            '0'..='7' => {
                if template {
                    return Ok(Escape::Invalid("octal escapes are not allowed in templates"));
                }
                // LegacyOctalEscapeSequence (12.9.4)
                let d0 = ch as u32 - '0' as u32;
                let mut v = d0;
                let is_oct = |b: u8| (b'0'..=b'7').contains(&b);
                if is_oct(self.byte(self.pos)) {
                    v = v * 8 + (self.byte(self.pos) - b'0') as u32;
                    self.pos += 1;
                    if d0 <= 3 && is_oct(self.byte(self.pos)) {
                        v = v * 8 + (self.byte(self.pos) - b'0') as u32;
                        self.pos += 1;
                    }
                }
                Ok(Escape::Legacy(vec![v as u16]))
            }
            '8' | '9' => {
                if template {
                    return Ok(Escape::Invalid("\\8 and \\9 are not allowed in templates"));
                }
                // NonOctalDecimalEscapeSequence
                Ok(Escape::Legacy(vec![ch as u16]))
            }
            'x' => {
                let (a, b) = (hex_val(self.byte(self.pos)), hex_val(self.byte(self.pos + 1)));
                match (a, b) {
                    (Some(a), Some(b)) => {
                        self.pos += 2;
                        one((a * 16 + b) as u16)
                    }
                    _ => Ok(Escape::Invalid("invalid hexadecimal escape")),
                }
            }
            'u' => {
                let save = self.pos;
                match self.try_unicode_escape_body() {
                    Some(cp) => {
                        let mut v = Vec::new();
                        push_cp(&mut v, cp);
                        Ok(Escape::Units(v))
                    }
                    None => {
                        if !template {
                            self.pos = self.pos.max(save);
                        }
                        Ok(Escape::Invalid("invalid Unicode escape"))
                    }
                }
            }
            c => {
                let mut v = Vec::new();
                self.push_src(&mut v, c);
                Ok(Escape::Units(v))
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // 12.9.6 Template Literal Lexical Components
    // ---------------------------------------------------------------------------------------

    /// Reads TemplateCharacters after `` ` `` (head) or `}` (middle/tail) up to `` ` `` or `${`.
    fn read_template(&mut self, start: usize, nl: bool, head: bool) -> LResult<Token> {
        let mut cooked: Vec<u16> = Vec::new();
        let mut raw = String::new();
        let mut error: Option<(Span, &'static str)> = None;
        let mut seg = self.pos; // start of raw text not yet copied
        let tail;
        loop {
            if self.pos >= self.b.len() {
                return err("unterminated template", start, self.pos);
            }
            let c = self.b[self.pos];
            match c {
                b'`' => {
                    raw.push_str(&self.src[seg..self.pos]);
                    self.pos += 1;
                    tail = true;
                    break;
                }
                b'$' if self.byte(self.pos + 1) == b'{' => {
                    raw.push_str(&self.src[seg..self.pos]);
                    self.pos += 2;
                    tail = false;
                    break;
                }
                b'\\' => {
                    let esc = self.pos;
                    self.pos += 1;
                    let e = self.read_escape(true)?;
                    // TRV keeps the escape as written, with line terminators normalised.
                    raw.push_str(&self.src[seg..esc]);
                    push_raw_normalised(&mut raw, &self.src[esc..self.pos]);
                    seg = self.pos;
                    match e {
                        Escape::Units(u) => cooked.extend_from_slice(&u),
                        Escape::None => {}
                        Escape::Legacy(_) => unreachable!(),
                        Escape::Invalid(msg) => {
                            if error.is_none() {
                                error = Some((Span::new(esc as u32, self.pos.max(esc + 2) as u32), msg));
                            }
                        }
                    }
                }
                b'\r' => {
                    // 12.9.6.1: TV and TRV of <CR><LF> and <CR> are <LF>.
                    raw.push_str(&self.src[seg..self.pos]);
                    raw.push('\n');
                    cooked.push(0x0A);
                    self.pos += 1;
                    if self.byte(self.pos) == b'\n' {
                        self.pos += 1;
                    }
                    seg = self.pos;
                }
                c if c < 0x80 => {
                    cooked.push(c as u16);
                    self.pos += 1;
                }
                _ => {
                    let ch = self.peek_char().unwrap();
                    self.push_src(&mut cooked, ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        let mut t = self.tok(T::Template, start, nl);
        t.template_head = head;
        t.template_tail = tail;
        t.template_error = error;
        t.value = Value::Template {
            cooked: if error.is_some() { None } else { Some(cooked.into_boxed_slice()) },
            raw: self.units(&raw),
        };
        Ok(t)
    }

    /// The parser met `}` where a template substitution ends: read it again as
    /// TemplateMiddle or TemplateTail (12: InputElementTemplateTail).
    pub fn rescan_template(&mut self, tok: &Token) -> LResult<Token> {
        debug_assert_eq!(tok.kind, T::RBrace);
        self.pos = tok.span.start as usize + 1;
        self.read_template(tok.span.start as usize, tok.nl_before, false)
    }

    /// The parser met `/` or `/=` where an expression starts: read it again as a
    /// RegularExpressionLiteral (12.9.5).
    pub fn rescan_regexp(&mut self, tok: &Token) -> LResult<Token> {
        let start = tok.span.start as usize;
        self.pos = start + 1;
        let mut in_class = false;
        // RegularExpressionBody :: RegularExpressionFirstChar RegularExpressionChars
        loop {
            if self.pos >= self.b.len() {
                return err("unterminated regular expression", start, self.pos);
            }
            let c = self.b[self.pos];
            match c {
                b'\n' | b'\r' => return err("unterminated regular expression", start, self.pos),
                b'\\' => {
                    // RegularExpressionBackslashSequence :: `\` RegularExpressionNonTerminator
                    self.pos += 1;
                    match self.peek_char() {
                        None => return err("unterminated regular expression", start, self.pos),
                        Some(ch) if is_line_terminator(ch) => {
                            return err("unterminated regular expression", start, self.pos)
                        }
                        Some(ch) => self.pos += ch.len_utf8(),
                    }
                }
                b'[' => {
                    in_class = true;
                    self.pos += 1;
                }
                b']' => {
                    in_class = false;
                    self.pos += 1;
                }
                b'/' if !in_class => break,
                c if c < 0x80 => self.pos += 1,
                _ => {
                    let ch = self.peek_char().unwrap();
                    if is_line_terminator(ch) {
                        return err("unterminated regular expression", start, self.pos);
                    }
                    self.pos += ch.len_utf8();
                }
            }
        }
        let body_end = self.pos;
        self.pos += 1;
        let body = &self.src[start + 1..body_end];
        // RegularExpressionFirstChar excludes `*` (and `/`, which made a comment).
        if body.starts_with('*') || body.is_empty() {
            return err("invalid regular expression", start, self.pos);
        }
        // RegularExpressionFlags :: IdentifierPartChar*
        let flags_start = self.pos;
        loop {
            let c = self.byte(self.pos);
            if c == b'\\' {
                return err("escapes are not allowed in regular expression flags", self.pos, self.pos + 1);
            }
            if c < 0x80 {
                if c.is_ascii_alphanumeric() || c == b'$' || c == b'_' {
                    self.pos += 1;
                    continue;
                }
                break;
            }
            match self.peek_char() {
                Some(ch) if is_identifier_part(ch) => self.pos += ch.len_utf8(),
                _ => break,
            }
        }
        let flags = &self.src[flags_start..self.pos];
        let mut t = self.tok(T::RegExp, start, tok.nl_before);
        t.value = Value::RegExp { body: self.units(body), flags: flags.into() };
        Ok(t)
    }

    /// The text after the current position, for the parser's look at the next character.
    pub fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    pub fn char_at_pub(&self, at: usize) -> Option<char> {
        self.char_at(at)
    }
}

fn push_raw_normalised(out: &mut String, s: &str) {
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\r' {
            if it.peek() == Some(&'\n') {
                it.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
}

enum Escape {
    Units(Vec<u16>),
    /// A legacy octal or `\8` `\9` escape (strict mode error in strings).
    Legacy(Vec<u16>),
    /// A line continuation: no characters.
    None,
    Invalid(&'static str),
}

/// The Number nearest to an integer written in a power-of-two radix (or 8 for legacy octal; any
/// other radix parseInt gives is accumulated),
/// rounded half to even (6.1.6.1 and 12.9.3.3: "rounded as described below" to the nearest
/// representable value).
pub(crate) fn radix_to_f64(digits: &str, radix: u32) -> f64 {
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return 0.0;
    }
    if radix == 10 {
        return digits.parse().unwrap_or(f64::NAN);
    }
    if !radix.is_power_of_two() || !(2..=32).contains(&radix) {
        // parseInt with another radix (19.2.5 step 16: the value may be approximated past 20
        // significant digits): accumulated.
        return digits.chars().fold(0.0, |n, c| n * radix as f64 + c.to_digit(radix).unwrap_or(0) as f64);
    }
    let bits_per = radix.trailing_zeros() as usize;
    // Collect the bits, most significant first.
    let mut bits: Vec<u8> = Vec::with_capacity(digits.len() * bits_per);
    for c in digits.bytes() {
        let d = (c as char).to_digit(radix).unwrap_or(0);
        for i in (0..bits_per).rev() {
            bits.push(((d >> i) & 1) as u8);
        }
    }
    let first = bits.iter().position(|&b| b == 1).unwrap();
    let bits = &bits[first..];
    let n = bits.len();
    if n <= 53 {
        let mut v: u64 = 0;
        for &b in bits {
            v = v << 1 | b as u64;
        }
        return v as f64;
    }
    if n > 1024 {
        return f64::INFINITY;
    }
    let mut mant: u64 = 0;
    for &b in &bits[..53] {
        mant = mant << 1 | b as u64;
    }
    let round_bit = bits[53] == 1;
    let sticky = bits[54..].iter().any(|&b| b == 1);
    if round_bit && (sticky || mant & 1 == 1) {
        mant += 1;
    }
    // mant * 2^(n-53); mant may be 2^53 after rounding, still exact.
    let exp = (n - 53) as i32;
    let v = mant as f64 * 2f64.powi(exp);
    v
}
