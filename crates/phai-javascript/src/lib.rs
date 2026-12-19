//! # phai-javascript
//!
//! Phai's own JavaScript engine, written from ECMA-262 (the ECMAScript Language Specification)
//! and nothing else. This is step จ0 of its plan (phai-browser docs/blueprint-rust.md, บ4):
//! the reader of code.
//!
//! - [`lexer`]: chapter 12, with Annex B.1.1 HTML-like comments for scripts.
//! - [`parser`]: chapters 13-16 for Script and Module, sloppy and strict, with every early
//!   error, producing the [`ast`] with source positions.
//! - [`regexp`]: the early errors of regular expression literals (22.2.1).
//! - [`runtime`] (จ1): values, objects and shapes, the conversions of chapter 7, and the heap
//!   with its garbage collector.
//! - [`bigint`]: the BigInt type's arithmetic (6.1.6.2).
//! - [`host`] (จ7): objects and functions a program gives its scripts.
//!
//! ```
//! let program = phai_javascript::parse_script("let x = 1 + 2;", &Default::default()).unwrap();
//! assert_eq!(program.body.len(), 1);
//! assert!(phai_javascript::parse_module("await 1; let await;", &Default::default()).is_err());
//! ```

pub mod ast;
pub mod bigint;
pub mod builtins;
pub mod error;
pub mod host;
pub mod intl;
pub mod lexer;
pub mod parser;
pub mod regexp;
pub mod regex_engine;
mod regex_props;
pub mod runtime;
pub mod token;
pub mod unicode;
pub mod vm;
mod unicode_tables;

pub use error::{Span, SyntaxError};
pub use parser::{EvalContext, ParseOptions};

/// Parses `source` as a Script (16.1). `options.strict` starts it in strict mode code.
pub fn parse_script(source: &str, options: &ParseOptions) -> Result<ast::Program, SyntaxError> {
    parser::Parser::new(source, false, options).parse_program()
}

/// Parses `source` as a Module (16.2): always strict, `await` reserved, imports and exports.
pub fn parse_module(source: &str, options: &ParseOptions) -> Result<ast::Program, SyntaxError> {
    parser::Parser::new(source, true, options).parse_program()
}

/// Where source text taken from JS strings can carry its lone surrogates: a range of 0x800
/// private-use code points none of the texts uses (None when no text has a lone surrogate,
/// or, failing all three ranges, when each is used: the surrogates are then U+FFFD).
pub(crate) fn lone_surrogate_base(texts: &[&[u16]]) -> Option<u32> {
    let lone = |t: &[u16]| {
        let mut i = 0;
        while i < t.len() {
            match t[i] {
                0xD800..=0xDBFF if t.get(i + 1).is_some_and(|n| (0xDC00..0xE000).contains(n)) => i += 2,
                0xD800..=0xDFFF => return true,
                _ => i += 1,
            }
        }
        false
    };
    if !texts.iter().any(|t| lone(t)) {
        return None;
    }
    [0xF0000u32, 0x100000, 0x10F000].into_iter().find(|&b| {
        texts.iter().all(|t| char::decode_utf16(t.iter().copied()).all(|c| !c.is_ok_and(|c| (b..b + 0x800).contains(&(c as u32)))))
    })
}

/// A JS string as source text, its lone surrogates put at `base` (see `lone_surrogate_base`).
pub(crate) fn source_from_units(t: &[u16], base: Option<u32>) -> String {
    char::decode_utf16(t.iter().copied())
        .map(|c| match (c, base) {
            (Ok(c), _) => c,
            (Err(e), Some(b)) => char::from_u32(b + (e.unpaired_surrogate() as u32 - 0xD800)).unwrap_or('\u{FFFD}'),
            (Err(_), None) => '\u{FFFD}',
        })
        .collect()
}

/// Number::toString(x) with radix 10 (6.1.6.1.20), used for property keys written as numbers.
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x < 0.0 {
        return format!("-{}", number_to_string(-x));
    }
    // The shortest digits that round-trip (Rust's `{:e}` gives them), as s × 10^(n-k).
    let e = format!("{:e}", x);
    let (mant, exp) = e.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let k = digits.len() as i32;
    let n = exp + 1;
    if k <= n && n <= 21 {
        let mut s = digits.clone();
        s.extend(std::iter::repeat('0').take((n - k) as usize));
        s
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{}", "0".repeat((-n) as usize), digits)
    } else {
        let sign = if n - 1 < 0 { '-' } else { '+' };
        if k == 1 {
            format!("{}e{}{}", digits, sign, (n - 1).abs())
        } else {
            format!("{}.{}e{}{}", &digits[..1], &digits[1..], sign, (n - 1).abs())
        }
    }
}
