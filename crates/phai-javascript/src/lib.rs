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
pub mod lexer;
pub mod parser;
pub mod regexp;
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
