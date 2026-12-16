//! Test262's syntax part (the runner is `src/bin/test262_parse.rs`).
//!
//! - `sample`: a few folders, a second or two; runs by default.
//! - `full_sweep`: all of `test/language` and `test/annexB/language`
//!   (`cargo test --offline --test test262 -- --ignored`, about 10 s with 4 threads).
//!
//! Test262 is read from `PHAI_TEST262` or phai-browser's copy; without it these tests say so
//! and pass. Both also compare, test by test, with SpiderMonkey's results from phai-browser's own
//! Test262 run (`PHAI_TEST262_SM` or servo-deps/test262-results): what SpiderMonkey passes, we must
//! pass too.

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

/// Every run SpiderMonkey passed must pass here too, but for the known gaps.
fn same_as_spidermonkey(t: &std::path::Path, rep: &runner::Report) {
    let file =
        PathBuf::from(std::env::var("PHAI_TEST262_SM").unwrap_or_else(|_| runner::DEFAULT_SPIDERMONKEY.to_string()));
    let Some(sm) = runner::read_spidermonkey(&file) else {
        eprintln!("SpiderMonkey's results not found at {}: not compared", file.display());
        return;
    };
    let c = runner::compare(rep, &sm, &runner::parse_negative_paths(t, rep));
    eprint!("{}", runner::comparison_summary(&c));
    let behind: Vec<_> = c.behind.iter().filter(|b| !known_gap(&b.0) && !b.3).collect();
    assert!(behind.is_empty(), "SpiderMonkey passes these and we do not: {:#?}", behind);
    assert!(c.matched > 0, "no run matched SpiderMonkey's file");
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
    same_as_spidermonkey(&t, &rep);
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
    same_as_spidermonkey(&t, &rep);
}
