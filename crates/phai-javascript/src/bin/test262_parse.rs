//! Test262's syntax part for phai-javascript's reader (จ0).
//!
//! Parses every test under the chosen folders of Test262 and checks the outcome against the
//! test's frontmatter (INTERPRETING.md): `negative: phase: parse` must fail with a SyntaxError,
//! every other test must parse. `flags`: `module` (parse as a Module), `onlyStrict` (only with
//! `"use strict";` before it), `noStrict` / `raw` (only as written, sloppy); without those, both
//! ways. Tests of proposals (features.txt, "Proposed language features") are counted apart.
//!
//! ```text
//! cargo run --release --bin test262-parse -- [--test262 DIR] [--all] [--fails FILE] [--threads N] [PATH...]
//! ```
//! PATH is a folder or file under `test/` (default `language` and `annexB/language`).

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
}

/// Reads the YAML frontmatter between `/*---` and `---*/` (only the keys used here).
pub fn parse_meta(src: &str) -> Meta {
    let mut m = Meta::default();
    let Some(a) = src.find("/*---") else { return m };
    let Some(b) = src[a..].find("---*/") else { return m };
    let yaml = &src[a + 5..a + b];
    let mut key = String::new();
    for line in yaml.lines() {
        let indented = line.starts_with(' ') || line.starts_with('\t');
        let t = line.trim();
        if !indented {
            if let Some((k, v)) = t.split_once(':') {
                key = k.trim().to_string();
                let v = v.trim();
                if v.starts_with('[') {
                    let items: Vec<String> = v
                        .trim_start_matches('[')
                        .trim_end_matches(']')
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    match key.as_str() {
                        "flags" => m.flags = items,
                        "features" => m.features = items,
                        _ => {}
                    }
                }
            }
            continue;
        }
        match key.as_str() {
            "negative" => {
                if let Some((k, v)) = t.split_once(':') {
                    match k.trim() {
                        "phase" => m.negative_phase = Some(v.trim().to_string()),
                        "type" => m.negative_type = Some(v.trim().to_string()),
                        _ => {}
                    }
                }
            }
            "features" | "flags" => {
                if let Some(item) = t.strip_prefix("- ") {
                    let item = item.trim().to_string();
                    if key == "features" {
                        m.features.push(item);
                    } else {
                        m.flags.push(item);
                    }
                }
            }
            _ => {}
        }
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
        match r {
            Err(_) => return (Outcome::Panic, format!("{}: panic", mode)),
            Ok(Ok(())) if expect_fail => return (Outcome::Missed, format!("{}: parsed, expected SyntaxError", mode)),
            Ok(Err(e)) if !expect_fail => {
                let (l, c) = e.line_column(code);
                return (Outcome::FalseError, format!("{}: {} at {}:{}", mode, e.message, l, c));
            }
            _ => {}
        }
    }
    (Outcome::Pass, String::new())
}

pub fn collect(root: &Path, out: &mut Vec<PathBuf>) {
    if root.is_file() {
        out.push(root.to_path_buf());
        return;
    }
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|e| e == "js") {
            let name = p.file_name().unwrap().to_string_lossy();
            // Fixtures are modules imported by other tests, not tests.
            if !name.contains("_FIXTURE") {
                out.push(p);
            }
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
    let results: Arc<Mutex<Vec<(usize, Outcome, String, bool, bool)>>> = Arc::new(Mutex::new(Vec::new()));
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
                    let (o, why) = run_one(&src, &meta);
                    local.push((i, o, why, is_proposal, negative));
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
    };
    for (i, o, why, is_prop, neg) in results {
        let rel = files[i].strip_prefix(&test_dir).unwrap_or(&files[i]).to_string_lossy().replace('\\', "/");
        let group: String = rel.split('/').take(2).collect::<Vec<_>>().join("/");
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

fn main() {
    let mut args = std::env::args().skip(1);
    let mut test262 = PathBuf::from(std::env::var("PHAI_TEST262").unwrap_or_else(|_| DEFAULT_TEST262.to_string()));
    let mut paths: Vec<String> = Vec::new();
    let mut fails: Option<PathBuf> = None;
    let mut all = false;
    let mut threads = 4usize;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--test262" => test262 = PathBuf::from(args.next().expect("--test262 DIR")),
            "--fails" => fails = Some(PathBuf::from(args.next().expect("--fails FILE"))),
            "--threads" => threads = args.next().and_then(|n| n.parse().ok()).unwrap_or(4),
            "--all" => all = true,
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
    if let Some(f) = fails {
        let mut out = String::new();
        for (p, why) in &rep.failures {
            out.push_str(&format!("{}\t{}\n", p, why));
        }
        std::fs::write(&f, out).expect("write fails");
        println!("failures written to {}", f.display());
    }
}
