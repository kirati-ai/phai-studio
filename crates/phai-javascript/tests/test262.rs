//! Test262's syntax part (the runner is `src/bin/test262_parse.rs`).
//!
//! - `sample`: a few folders, a second or two; runs by default.
//! - `full_sweep`: all of `test/language` and `test/annexB/language`
//!   (`cargo test --offline --test test262 -- --ignored`, about 10 s with 4 threads).
//!
//! Test262 is read from `PHAI_TEST262` or phai-browser's copy; without it these tests say so
//! and pass.

#[path = "../src/bin/test262_parse.rs"]
#[allow(dead_code)]
mod runner;

use std::path::PathBuf;

fn test262() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var("PHAI_TEST262").unwrap_or_else(|_| runner::DEFAULT_TEST262.to_string()));
    if p.join("test").is_dir() {
        Some(p)
    } else {
        eprintln!("Test262 not found at {} (set PHAI_TEST262): skipped", p.display());
        None
    }
}

/// Unicode 17 identifier tests: the identifier tables are generated from Unicode 16 (the
/// newest data on this machine; tools/gen_unicode.py).
fn known_gap(path: &str) -> bool {
    path.contains("unicode-17.0.0")
}

#[test]
fn sample() {
    let Some(t) = test262() else { return };
    let dirs = [
        "language/literals",
        "language/module-code",
        "language/asi",
        "language/comments",
        "language/directive-prologue",
        "language/statements/class/syntax",
        "language/statements/for-in",
        "language/expressions/assignment",
        "language/expressions/async-arrow-function",
        "language/identifiers",
        "annexB/language/comments",
        "annexB/language/statements",
    ];
    let roots: Vec<PathBuf> = dirs.iter().map(|d| t.join("test").join(d)).collect();
    let rep = runner::run(&t, &roots, 4);
    let bad: Vec<_> = rep.failures.iter().filter(|(p, _)| !known_gap(p) && !p.contains("[proposal]")).collect();
    eprint!("{}", runner::summary(&rep));
    assert!(bad.is_empty(), "failures: {:#?}", bad);
    assert!(rep.standard.total > 1500);
}

#[test]
#[ignore]
fn full_sweep() {
    let Some(t) = test262() else { return };
    let roots = vec![t.join("test/language"), t.join("test/annexB/language")];
    let rep = runner::run(&t, &roots, 4);
    eprint!("{}", runner::summary(&rep));
    let bad: Vec<_> = rep.failures.iter().filter(|(p, _)| !known_gap(p) && !p.contains("[proposal]")).collect();
    assert!(bad.is_empty(), "failures: {:#?}", bad);
    assert_eq!(rep.standard.panics + rep.proposals.panics, 0);
}
