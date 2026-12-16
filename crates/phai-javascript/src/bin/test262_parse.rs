//! Test262's syntax part for phai-javascript's reader (จ0).
//!
//! Parses every test under the chosen folders of Test262 and checks the outcome against the
//! test's frontmatter (INTERPRETING.md): `negative: phase: parse` must fail with a SyntaxError,
//! every other test must parse. `flags`: `module` (parse as a Module), `onlyStrict` (only with
//! `"use strict";` before it), `noStrict` / `raw` (only as written, sloppy); without those, both
//! ways. Tests of proposals (features.txt, "Proposed language features") are counted apart.
//!
//! ```text
//! cargo run --release --bin test262-parse -- [--test262 DIR] [--all] [--fails FILE] [--threads N] [--compare | --compare-with SM.jsonl] [PATH...]
//! ```
//! PATH is a folder or file under `test/` (default `language` and `annexB/language`).
//!
//! The frontmatter reader and the walk over the files are phai-browser's (its Test262 runner,
//! crates/phai-browser/src/conformance.rs), lifted. `--compare` reads SpiderMonkey's results from
//! that runner (servo-deps/test262-results, one JSON line per run) and checks test by test that
//! what SpiderMonkey passes, we pass too.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub const DEFAULT_TEST262: &str = "D:/Project.Rust/phai-browser/servo-deps/test262";

#[derive(Default, Clone, Debug)]
pub struct Meta {
    pub flags: Vec<String>,
    pub features: Vec<String>,
    pub negative_phase: Option<String>,
    pub negative_type: Option<String>,
    /// Harness files the test needs besides sta.js and assert.js (test262-run).
    pub includes: Vec<String>,
}

/// A YAML list written `[a, b]` or as `- a` lines under the key. Lifted from phai-browser's
/// Test262 runner (crates/phai-browser/src/conformance.rs, `list`), unchanged.
fn list(block: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines = block.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(rest) = line.trim_start().strip_prefix(&format!("{key}:")) else { continue };
        let rest = rest.trim();
        if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.split(']').next()) {
            out.extend(inner.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
        } else {
            while let Some(next) = lines.peek() {
                match next.trim_start().strip_prefix("- ") {
                    Some(item) => {
                        out.push(item.trim().to_string());
                        lines.next();
                    }
                    None => break,
                }
            }
        }
        break;
    }
    out
}

/// Reads the frontmatter between `/*---` and `---*/` (the keys used here). Lifted from
/// phai-browser's runner (`meta`), with `features` and the negative phase added.
pub fn parse_meta(source: &str) -> Meta {
    // a file written with CR alone between lines (Function.prototype.toString's
    // line-terminator tests) has its block read as lines too
    let source = &source.replace("\r\n", "\n").replace('\r', "\n");
    let Some(start) = source.find("/*---") else { return Meta::default() };
    let Some(len) = source[start..].find("---*/") else { return Meta::default() };
    let block = &source[start + 5..start + len];
    let mut m = Meta {
        flags: list(block, "flags"),
        features: list(block, "features"),
        includes: list(block, "includes"),
        ..Meta::default()
    };
    if let Some(at) = block.find("negative:") {
        let after = &block[at..];
        let field =
            |k: &str| after.lines().find_map(|l| l.trim().strip_prefix(&format!("{k}:")).map(|v| v.trim().to_string()));
        m.negative_phase = field("phase");
        m.negative_type = field("type");
    }
    m
}

/// Features of proposals not yet in ECMA-262 (features.txt before "Standard language features").
pub fn proposal_features(test262: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    if let Ok(t) = std::fs::read_to_string(test262.join("features.txt")) {
        for line in t.lines() {
            if line.starts_with("## Standard") {
                break;
            }
            let l = line.trim();
            if !l.is_empty() && !l.starts_with('#') {
                out.insert(l.to_string());
            }
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Pass,
    /// Should have parsed, did not.
    FalseError,
    /// Should have failed, parsed.
    Missed,
    Panic,
}

/// Runs one test file: all its modes must give the expected outcome.
pub fn run_one(src: &str, meta: &Meta) -> (Outcome, String) {
    run_modes(src, meta)
        .into_iter()
        .find(|r| r.1 != Outcome::Pass)
        .map(|r| (r.1, r.2))
        .unwrap_or((Outcome::Pass, String::new()))
}

/// Runs one test file in each mode its flags ask for: `(strict prefix, outcome, why)` per mode, in
/// the order phai-browser's runner records them (sloppy, then strict; a module once, not strict).
pub fn run_modes(src: &str, meta: &Meta) -> Vec<(bool, Outcome, String)> {
    let mut out = Vec::new();
    let module = meta.flags.iter().any(|f| f == "module");
    let only_strict = meta.flags.iter().any(|f| f == "onlyStrict");
    let sloppy_only = meta.flags.iter().any(|f| f == "noStrict" || f == "raw");
    let expect_fail = meta.negative_phase.as_deref() == Some("parse");
    let opts = phai_javascript::ParseOptions { max_stack_bytes: 48 << 20, ..Default::default() };
    let mut modes: Vec<(bool, bool)> = Vec::new(); // (module, strict prefix)
    if module {
        modes.push((true, false));
    } else {
        if !only_strict {
            modes.push((false, false));
        }
        if !sloppy_only {
            modes.push((false, true));
        }
    }
    for (is_module, strict) in modes {
        let text;
        let code: &str = if strict {
            text = format!("\"use strict\";\n{}", src);
            &text
        } else {
            src
        };
        let r = std::panic::catch_unwind(|| {
            if is_module {
                phai_javascript::parse_module(code, &opts).map(|_| ())
            } else {
                phai_javascript::parse_script(code, &opts).map(|_| ())
            }
        });
        let mode = if is_module {
            "module"
        } else if strict {
            "strict"
        } else {
            "sloppy"
        };
        out.push(match r {
            Err(_) => (strict, Outcome::Panic, format!("{}: panic", mode)),
            Ok(Ok(())) if expect_fail => (strict, Outcome::Missed, format!("{}: parsed, expected SyntaxError", mode)),
            Ok(Err(e)) if !expect_fail => {
                let (l, c) = e.line_column(code);
                (strict, Outcome::FalseError, format!("{}: {} at {}:{}", mode, e.message, l, c))
            }
            _ => (strict, Outcome::Pass, String::new()),
        });
    }
    out
}

/// Every test file under `dir` (not the `_FIXTURE` files tests import), or `dir` itself when it
/// is a file. Lifted from phai-browser's runner (`tests_in`).
pub fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|e| e == "js") && !p.to_string_lossy().contains("_FIXTURE") {
            out.push(p);
        }
    }
}

#[derive(Default, Debug, Clone)]
pub struct Tally {
    pub total: usize,
    pub passed: usize,
    pub neg_total: usize,
    pub neg_passed: usize,
    pub false_errors: usize,
    pub missed: usize,
    pub panics: usize,
}

pub struct Report {
    /// Per group (the first two path parts under test/, e.g. `language/expressions`).
    pub groups: BTreeMap<String, Tally>,
    pub standard: Tally,
    pub proposals: Tally,
    pub failures: Vec<(String, String)>,
    /// Every run: (path under test/, strict prefix, outcome, why, proposal), for [`compare`].
    pub runs: Vec<(String, bool, Outcome, String, bool)>,
}

pub fn run(test262: &Path, paths: &[PathBuf], threads: usize) -> Report {
    let mut files = Vec::new();
    for p in paths {
        collect(p, &mut files);
    }
    let proposals = proposal_features(test262);
    let test_dir = test262.join("test");
    let files = Arc::new(files);
    let next = Arc::new(AtomicUsize::new(0));
    let results: Arc<Mutex<Vec<(usize, Vec<(bool, Outcome, String)>, bool, bool)>>> = Arc::new(Mutex::new(Vec::new()));
    let mut handles = Vec::new();
    for _ in 0..threads.max(1) {
        let files = files.clone();
        let next = next.clone();
        let results = results.clone();
        let proposals = proposals.clone();
        let h = std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || {
                let mut local = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= files.len() {
                        break;
                    }
                    let Ok(bytes) = std::fs::read(&files[i]) else { continue };
                    let src = String::from_utf8_lossy(&bytes).into_owned();
                    let meta = parse_meta(&src);
                    let is_proposal = meta.features.iter().any(|f| proposals.contains(f));
                    let negative = meta.negative_phase.as_deref() == Some("parse");
                    local.push((i, run_modes(&src, &meta), is_proposal, negative));
                }
                results.lock().unwrap().extend(local);
            })
            .expect("thread");
        handles.push(h);
    }
    for h in handles {
        let _ = h.join();
    }
    let mut results = Arc::try_unwrap(results).unwrap().into_inner().unwrap();
    results.sort_by_key(|r| r.0);
    let mut rep = Report {
        groups: BTreeMap::new(),
        standard: Tally::default(),
        proposals: Tally::default(),
        failures: Vec::new(),
        runs: Vec::new(),
    };
    for (i, modes, is_prop, neg) in results {
        let rel = files[i].strip_prefix(&test_dir).unwrap_or(&files[i]).to_string_lossy().replace('\\', "/");
        let group: String = rel.split('/').take(2).collect::<Vec<_>>().join("/");
        let (o, why) = modes
            .iter()
            .find(|r| r.1 != Outcome::Pass)
            .map(|r| (r.1, r.2.clone()))
            .unwrap_or((Outcome::Pass, String::new()));
        rep.runs.extend(modes.into_iter().map(|(strict, o, why)| (rel.clone(), strict, o, why, is_prop)));
        for t in [rep.groups.entry(group).or_default(), if is_prop { &mut rep.proposals } else { &mut rep.standard }] {
            t.total += 1;
            if neg {
                t.neg_total += 1;
            }
            match o {
                Outcome::Pass => {
                    t.passed += 1;
                    if neg {
                        t.neg_passed += 1;
                    }
                }
                Outcome::FalseError => t.false_errors += 1,
                Outcome::Missed => t.missed += 1,
                Outcome::Panic => t.panics += 1,
            }
        }
        if o != Outcome::Pass {
            let tag = if is_prop { " [proposal]" } else { "" };
            rep.failures.push((format!("{}{}", rel, tag), why));
        }
    }
    rep
}

fn pct(a: usize, b: usize) -> f64 {
    if b == 0 {
        100.0
    } else {
        a as f64 * 100.0 / b as f64
    }
}

pub fn summary(rep: &Report) -> String {
    let mut s = String::new();
    let line = |name: &str, t: &Tally| {
        format!(
            "{:<38} {:>6}/{:<6} {:>6.2} %   (parse-negative {}/{}; wrong errors {}, missed errors {}, panics {})\n",
            name,
            t.passed,
            t.total,
            pct(t.passed, t.total),
            t.neg_passed,
            t.neg_total,
            t.false_errors,
            t.missed,
            t.panics
        )
    };
    for (g, t) in &rep.groups {
        s.push_str(&line(g, t));
    }
    s.push_str(&line("ALL (ECMA-262, no proposals)", &rep.standard));
    s.push_str(&line("proposals (stage 3, apart)", &rep.proposals));
    s
}

/// SpiderMonkey's results from phai-browser's `--test262` run (one JSON line per run:
/// `{"path":"test/...","strict":false,"pass":true,"message":"..."}`), the newest whole run.
pub const DEFAULT_SPIDERMONKEY: &str =
    "D:/Project.Rust/phai-browser/servo-deps/test262-results/2026-12-10-waitasync.jsonl";

/// What one run of SpiderMonkey's says against ours.
#[derive(Default, Debug)]
pub struct Comparison {
    /// Our runs that SpiderMonkey's file has.
    pub matched: usize,
    /// Of those, SpiderMonkey passed; and of those, we passed too.
    pub sm_passed: usize,
    pub both_passed: usize,
    /// SpiderMonkey passed and we did not: (path, strict, why, proposal). Must be empty, but for
    /// known gaps.
    pub behind: Vec<(String, bool, String, bool)>,
    /// SpiderMonkey failed a `negative: phase: parse` test (no SyntaxError) and we passed it.
    pub ahead: Vec<(String, bool)>,
    /// Our runs SpiderMonkey's file does not have (its runner skips `CanBlockIsTrue`).
    pub unmatched: usize,
}

/// Reads SpiderMonkey's results: (path, strict) -> passed. The lines are plain (no escapes in
/// paths, `pass` before `message`), so no JSON reader is needed.
pub fn read_spidermonkey(file: &Path) -> Option<std::collections::HashMap<(String, bool), bool>> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut out = std::collections::HashMap::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("{\"path\":\"") else { continue };
        let Some(end) = rest.find('"') else { continue };
        let path = rest[..end].strip_prefix("test/").unwrap_or(&rest[..end]).to_string();
        let tail = &rest[end..];
        let strict = tail.starts_with("\",\"strict\":true");
        let pass = tail.find("\"pass\":").is_some_and(|k| tail[k + 7..].starts_with("true"));
        out.insert((path, strict), pass);
    }
    Some(out)
}

/// Compares our runs with SpiderMonkey's, test by test: a run SpiderMonkey passes we must pass
/// too (it parsed what must parse, or threw a SyntaxError where one is due).
pub fn compare(
    rep: &Report,
    sm: &std::collections::HashMap<(String, bool), bool>,
    negative: &HashSet<String>,
) -> Comparison {
    let mut c = Comparison::default();
    for (path, strict, o, why, prop) in &rep.runs {
        let Some(&sm_pass) = sm.get(&(path.clone(), *strict)) else {
            c.unmatched += 1;
            continue;
        };
        c.matched += 1;
        let ours = *o == Outcome::Pass;
        if sm_pass {
            c.sm_passed += 1;
            if ours {
                c.both_passed += 1;
            } else {
                c.behind.push((path.clone(), *strict, why.clone(), *prop));
            }
        } else if ours && negative.contains(path) {
            c.ahead.push((path.clone(), *strict));
        }
    }
    c
}

/// The paths (under test/) of the `negative: phase: parse` tests among `rep`'s runs.
pub fn parse_negative_paths(test262: &Path, rep: &Report) -> HashSet<String> {
    let mut out = HashSet::new();
    for (path, ..) in &rep.runs {
        if out.contains(path) {
            continue;
        }
        if let Ok(src) = std::fs::read_to_string(test262.join("test").join(path)) {
            if parse_meta(&src).negative_phase.as_deref() == Some("parse") {
                out.insert(path.clone());
            }
        }
    }
    out
}

pub fn comparison_summary(c: &Comparison) -> String {
    let mut s = format!(
        "SpiderMonkey: {} runs matched ({} not in its file); it passed {}, we passed {} of those ({:.2} %); behind {}, ahead {} (parse-negative it misses)\n",
        c.matched,
        c.unmatched,
        c.sm_passed,
        c.both_passed,
        pct(c.both_passed, c.sm_passed),
        c.behind.len(),
        c.ahead.len()
    );
    for (p, strict, why, prop) in &c.behind {
        s.push_str(&format!(
            "  behind: {}{} [{}] {}\n",
            p,
            if *prop { " [proposal]" } else { "" },
            if *strict { "strict" } else { "sloppy" },
            why
        ));
    }
    for (p, strict) in &c.ahead {
        s.push_str(&format!("  ahead:  {} [{}]\n", p, if *strict { "strict" } else { "sloppy" }));
    }
    s
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut test262 = PathBuf::from(std::env::var("PHAI_TEST262").unwrap_or_else(|_| DEFAULT_TEST262.to_string()));
    let mut paths: Vec<String> = Vec::new();
    let mut fails: Option<PathBuf> = None;
    let mut all = false;
    let mut threads = 4usize;
    let mut against: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--test262" => test262 = PathBuf::from(args.next().expect("--test262 DIR")),
            "--fails" => fails = Some(PathBuf::from(args.next().expect("--fails FILE"))),
            "--threads" => threads = args.next().and_then(|n| n.parse().ok()).unwrap_or(4),
            "--all" => all = true,
            "--compare" => against = Some(PathBuf::from(DEFAULT_SPIDERMONKEY)),
            "--compare-with" => against = Some(PathBuf::from(args.next().expect("--compare-with SM.jsonl"))),
            p => paths.push(p.to_string()),
        }
    }
    if paths.is_empty() {
        if all {
            paths.push(String::new());
        } else {
            paths.push("language".into());
            paths.push("annexB/language".into());
        }
    }
    let roots: Vec<PathBuf> = paths.iter().map(|p| test262.join("test").join(p)).collect();
    let t0 = std::time::Instant::now();
    let rep = run(&test262, &roots, threads);
    print!("{}", summary(&rep));
    println!("time: {:.1} s, {} threads", t0.elapsed().as_secs_f64(), threads);
    if let Some(file) = against {
        match read_spidermonkey(&file) {
            Some(sm) => print!("{}", comparison_summary(&compare(&rep, &sm, &parse_negative_paths(&test262, &rep)))),
            None => println!("SpiderMonkey's results not found: {}", file.display()),
        }
    }
    if let Some(f) = fails {
        let mut out = String::new();
        for (p, why) in &rep.failures {
            out.push_str(&format!("{}\t{}\n", p, why));
        }
        std::fs::write(&f, out).expect("write fails");
        println!("failures written to {}", f.display());
    }
}
