//! Test262 run for phai-javascript's interpreter (จ2 on).
//!
//! Runs every test under the chosen folders as INTERPRETING.md says: a fresh realm per run, the
//! harness (sta.js, assert.js and the test's `includes`, not for `raw` tests) as scripts before
//! it, sloppy and strict as the flags ask, `negative` tests must throw the named error in the
//! named phase. `module` tests run once as a module (its key the file's path: fixtures load
//! from beside it), recorded as SpiderMonkey's run records them (not strict). A run that asks
//! for what the engine cannot do yet (`Unsupported`) fails, its reason tallied.
//!
//! ```text
//! cargo run --bin test262-run -- [--test262 DIR] [--threads N] [--fails FILE] [--compare-with SM.jsonl] [PATH...]
//! ```
//! PATH is a folder or file under `test/` (default `language`). Each run's result is compared
//! with SpiderMonkey's (phai-browser's runner, servo-deps/test262-results), run by run.

#[path = "test262_parse.rs"]
#[allow(dead_code)]
mod parse;

#[path = "test262_agent.rs"]
mod agents;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use parse::{collect, parse_meta, read_spidermonkey, Meta, DEFAULT_TEST262};
use phai_javascript::runtime::shape::Attrs;
use phai_javascript::runtime::{Agent, JsResult, ObjRef, Value};
use phai_javascript::vm::interp::ScriptError;
use phai_javascript::vm::module::ModuleHost;

/// Loads modules from files: a specifier is a path relative to the importing module's file
/// (or, from a script, to the test's own folder); the key is the normalized path.
struct FileHost {
    base: PathBuf,
}

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl ModuleHost for FileHost {
    fn resolve(&mut self, referrer: Option<&str>, specifier: &str) -> Result<String, String> {
        let dir = match referrer {
            Some(r) => Path::new(r).parent().map(|p| p.to_path_buf()).unwrap_or_default(),
            None => self.base.clone(),
        };
        Ok(normalize(&dir.join(specifier)).to_string_lossy().replace('\\', "/"))
    }

    fn source(&mut self, key: &str) -> Result<String, String> {
        read_source(Path::new(key)).map_err(|e| format!("Cannot load module '{key}': {e}"))
    }
}

/// The files Test262 stores with LF line ends (`git ls-files --eol`: i/lf), by their path under
/// the checkout's root, and that root: a checkout made with `core.autocrlf` writes them with CRLF,
/// so they are read back as Test262 has them (a test like line-terminator-normalisation-LF sees the
/// bytes it was written with). Files stored with CR, CRLF or mixed ends are read as they are.
static LF_FILES: std::sync::OnceLock<(String, std::collections::HashSet<String>)> = std::sync::OnceLock::new();

fn slashes(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Asks git once which files the index holds with LF ends (none known when git cannot say).
fn load_lf_files(root: &Path) {
    let mut set = std::collections::HashSet::new();
    if let Ok(out) = std::process::Command::new("git").arg("-C").arg(root).args(["ls-files", "-z", "--eol", "--", "test", "harness"]).output() {
        // -z: entries end with NUL and paths are not quoted.
        for line in String::from_utf8_lossy(&out.stdout).split('\0') {
            // "i/lf    w/crlf  attr/                 \tpath"
            if let Some((info, path)) = line.split_once('\t') {
                if info.starts_with("i/lf ") && info.contains("w/crlf") {
                    set.insert(path.to_string());
                }
            }
        }
    }
    let _ = LF_FILES.set((slashes(root).trim_end_matches('/').to_string(), set));
}

/// Reads a test, harness or module file with the line ends Test262 stores it with.
fn read_source(p: &Path) -> std::io::Result<String> {
    let text = std::fs::read_to_string(p)?;
    if let Some((root, set)) = LF_FILES.get() {
        let s = slashes(p);
        if let Some(rel) = s.strip_prefix(root.as_str()).and_then(|r| r.strip_prefix('/')) {
            if set.contains(rel) && text.contains('\r') {
                return Ok(text.replace("\r\n", "\n"));
            }
        }
    }
    Ok(text)
}

const DEFAULT_SM: &str = "D:/Project.Rust/phai-browser/servo-deps/test262-results/2026-12-10-waitasync.jsonl";
/// Steps a run may take (loop back edges and calls) before it is stopped.
const STEP_BUDGET: u64 = 20_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Outcome {
    Pass,
    Fail(String),
    Unsupported(String),
    Skipped(&'static str),
}

/// `$262.evalScript(source)` (INTERPRETING.md, host-defined functions).
fn eval_script(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let src = match args.first() {
        Some(&Value::String(s)) => agent.heap.to_rust_string(s),
        _ => return Err(agent.type_error("evalScript needs a string")),
    };
    match agent.eval_script(&src) {
        Ok(v) => Ok(v),
        Err(ScriptError::Thrown(v)) => Err(v),
        Err(ScriptError::Syntax(e)) => Err(agent.syntax_error(&e.message)),
        // Not a SyntaxError (a test expecting one would pass): the whole run is unsupported.
        Err(ScriptError::Unsupported(u)) => Err(agent.abort_unsupported(u)),
        Err(ScriptError::Aborted(w)) => Err(agent.range_error(w)),
    }
}

/// `$262.detachArrayBuffer(buffer)` (INTERPRETING.md).
fn detach_array_buffer(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    phai_javascript::builtins::buffer::detach(agent, args.first().copied().unwrap_or(Value::Undefined))?;
    Ok(Value::Null)
}

fn gc(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    agent.collect(&[]);
    Ok(Value::Undefined)
}

thread_local! {
    /// What `print` was given during the run on this thread (async tests report through it).
    static PRINTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn print(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let v = args.first().copied().unwrap_or(Value::Undefined);
    let s = agent.to_string(v)?;
    let t = agent.heap.to_rust_string(s);
    PRINTED.with(|p| p.borrow_mut().push(t));
    Ok(Value::Undefined)
}

/// `$262.createRealm()` (INTERPRETING.md): a new realm with its own `$262`, which it gives.
fn is_html_dda(_: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Null)
}

fn create_realm(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = agent.create_realm()?;
    let back = agent.current_realm();
    agent.switch_realm(r);
    install_host(agent);
    let g = agent.global_object();
    let k = agent.heap.key("$262");
    let host = agent.get_prop(g, k);
    agent.switch_realm(back);
    host
}

/// The host's `$262` and `print` (INTERPRETING.md).
fn install_host(agent: &mut Agent) {
    agent.can_block = true;
    // As SpiderMonkey's run that the results are compared with; PHAI_LOCALE=th-TH for Thai.
    agent.default_locale = std::env::var("PHAI_LOCALE").unwrap_or_else(|_| "en-US".to_string());
    let g = agent.global_object();
    let host = agent.new_plain_object();
    agent.define_builtin(host, "createRealm", create_realm, 0);
    agent.define_builtin(host, "evalScript", eval_script, 1);
    agent.define_builtin(host, "gc", gc, 0);
    agent.define_builtin(host, "detachArrayBuffer", detach_array_buffer, 1);
    // IsHTMLDDA (INTERPRETING.md): an object with [[IsHTMLDDA]] that returns null when called.
    let dda = agent.new_native_function(is_html_dda, "IsHTMLDDA", 0, false);
    agent.make_html_dda(dda);
    agent.define_value(host, "IsHTMLDDA", Value::Object(dda), Attrs::data(true, false, true));
    agent.define_value(host, "global", Value::Object(g), Attrs::data(true, false, true));
    agents::install_main(agent, host);
    agent.define_value(g, "$262", Value::Object(host), Attrs::data(true, false, true));
    agent.define_builtin(g, "print", print, 1);
}

/// The name of a thrown value's constructor (for `negative.type`), or its "name".
fn thrown_name(agent: &mut Agent, v: Value) -> String {
    let Value::Object(o) = v else { return "(a primitive)".to_string() };
    let kc = agent.names.constructor;
    if let Ok(Value::Object(c)) = agent.get_prop(o, kc) {
        let kn = agent.names.name;
        if let Ok(Value::String(s)) = agent.get_prop(c, kn) {
            return agent.heap.to_rust_string(s);
        }
    }
    "(unknown)".to_string()
}

fn describe(agent: &mut Agent, v: Value) -> String {
    let name = thrown_name(agent, v);
    let msg = match v {
        Value::Object(o) => {
            let km = agent.names.message;
            match agent.get_prop(o, km) {
                Ok(Value::String(s)) => agent.heap.to_rust_string(s),
                _ => String::new(),
            }
        }
        Value::String(s) => agent.heap.to_rust_string(s),
        other => match agent.to_string(other) {
            Ok(s) => agent.heap.to_rust_string(s),
            Err(_) => String::new(),
        },
    };
    let mut m = format!("{name}: {msg}");
    m.truncate(300);
    m
}

/// One run of one test in one mode.
fn run_mode(test262: &Path, file: &Path, src: &str, meta: &Meta, strict: bool, harness: &HashMap<String, String>) -> Outcome {
    /// The agents the run started end with it, however it ends (a panic too).
    struct EndAgents;
    impl Drop for EndAgents {
        fn drop(&mut self) {
            agents::end_test();
        }
    }
    let _end = EndAgents;
    let mut agent = Agent::new();
    install_host(&mut agent);
    let is_module = meta.flags.iter().any(|f| f == "module");
    let key = normalize(file).to_string_lossy().replace('\\', "/");
    agent.set_module_host(Box::new(FileHost { base: file.parent().map(|p| p.to_path_buf()).unwrap_or_default() }));
    agent.vm.step_budget = Some(STEP_BUDGET);
    // The runner's threads have 64 MiB of stack (run_all): the engine may use 16 of them.
    agent.vm.max_stack_bytes = 16 << 20;
    PRINTED.with(|p| p.borrow_mut().clear());
    let is_async = meta.flags.iter().any(|f| f == "async");
    if !meta.flags.iter().any(|f| f == "raw") {
        let mut files = vec!["assert.js".to_string(), "sta.js".to_string()];
        if is_async {
            files.push("doneprintHandle.js".to_string());
        }
        files.extend(meta.includes.iter().cloned());
        for f in files {
            let text = match harness.get(&f) {
                Some(t) => t.clone(),
                None => match read_source(&test262.join("harness").join(&f)) {
                    Ok(t) => t,
                    Err(_) => return Outcome::Fail(format!("harness file {f} missing")),
                },
            };
            match agent.eval_script(&text) {
                Ok(_) => {}
                Err(ScriptError::Unsupported(u)) => return Outcome::Unsupported(format!("harness {f}: {u}")),
                Err(ScriptError::Thrown(v)) => {
                    let d = describe(&mut agent, v);
                    return Outcome::Fail(format!("harness {f} threw {d}"));
                }
                Err(e) => return Outcome::Fail(format!("harness {f}: {e:?}")),
            }
        }
    }
    let text;
    let code = if strict && !is_module {
        text = format!("\"use strict\";\n{src}");
        &text
    } else {
        src
    };
    let phase = meta.negative_phase.as_deref();
    let ty = meta.negative_type.as_deref().unwrap_or("");
    let r = if is_module {
        // Parse, then load and link (a SyntaxError there is the "resolution" phase), then run.
        match agent.module_from_source(&key, code) {
            Err(e) => Err(e),
            Ok(m) => match agent.load_requested_modules(m).and_then(|_| agent.link_module(m)) {
                Err(v) => {
                    if phase == Some("resolution") {
                        let name = thrown_name(&mut agent, v);
                        return if name == ty { Outcome::Pass } else { Outcome::Fail(format!("expected {ty} in resolution, threw {name}")) };
                    }
                    Err(ScriptError::Thrown(v))
                }
                Ok(()) => agent.run_module(&key, code),
            },
        }
    } else {
        agent.eval_script(code)
    };
    match (r, phase) {
        (Err(ScriptError::Unsupported(u)), _) => Outcome::Unsupported(u),
        (Err(ScriptError::Syntax(_)), Some("parse")) if ty == "SyntaxError" => Outcome::Pass,
        (Err(ScriptError::Syntax(e)), _) => Outcome::Fail(format!("SyntaxError: {}", e.message)),
        (Ok(_), Some(p)) => Outcome::Fail(format!("expected {ty} in phase {p}, completed")),
        // An async test (INTERPRETING.md): $DONE prints how it ended, once its jobs have run.
        (Ok(_), None) if is_async => {
            let lines = PRINTED.with(|p| p.borrow().clone());
            if lines.iter().any(|l| l == "Test262:AsyncTestComplete") {
                Outcome::Pass
            } else if let Some(l) = lines.iter().find(|l| l.starts_with("Test262:AsyncTestFailure")) {
                let mut m = l.clone();
                m.truncate(300);
                Outcome::Fail(m)
            } else {
                Outcome::Fail("async test did not complete ($DONE never called)".into())
            }
        }
        (Ok(_), None) => Outcome::Pass,
        (Err(ScriptError::Thrown(v)), Some("runtime")) => {
            let name = thrown_name(&mut agent, v);
            if name == ty {
                Outcome::Pass
            } else {
                let d = describe(&mut agent, v);
                Outcome::Fail(format!("expected {ty}, threw {d}"))
            }
        }
        (Err(ScriptError::Thrown(v)), _) => Outcome::Fail(describe(&mut agent, v)),
        (Err(ScriptError::Aborted(w)), _) => Outcome::Fail(format!("stopped: {w}")),
    }
}

/// The modes a test runs in, as (strict prefix), and whether it waits for a later step.
fn modes(meta: &Meta) -> Result<Vec<bool>, &'static str> {
    if meta.flags.iter().any(|f| f == "module") {
        // Once, recorded as not strict (as SpiderMonkey's results are).
        return Ok(vec![false]);
    }
    // The runner's agent can block (Agent::can_block), as a shell's main agent does.
    if meta.flags.iter().any(|f| f == "CanBlockIsFalse") {
        return Err("CanBlockIsFalse (this runner's agent can block)");
    }
    let only_strict = meta.flags.iter().any(|f| f == "onlyStrict");
    let sloppy_only = meta.flags.iter().any(|f| f == "noStrict" || f == "raw");
    let mut m = Vec::new();
    if !only_strict {
        m.push(false);
    }
    if !sloppy_only {
        m.push(true);
    }
    Ok(m)
}

struct RunRecord {
    path: String,
    strict: bool,
    outcome: Outcome,
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |flag: &str| -> Option<String> {
        let i = args.iter().position(|a| a == flag)?;
        args.remove(i);
        if i < args.len() {
            Some(args.remove(i))
        } else {
            None
        }
    };
    let test262 = PathBuf::from(take("--test262").unwrap_or_else(|| DEFAULT_TEST262.to_string()));
    let threads: usize = take("--threads").and_then(|t| t.parse().ok()).unwrap_or(4);
    let fails = take("--fails");
    let sm_file = take("--compare-with").unwrap_or_else(|| DEFAULT_SM.to_string());
    let roots: Vec<String> = if args.is_empty() { vec!["language".to_string()] } else { args };
    let mut paths = Vec::new();
    for r in &roots {
        collect(&test262.join("test").join(r), &mut paths);
    }
    let test_dir = test262.join("test");
    load_lf_files(&test262);
    let mut harness = HashMap::new();
    for f in ["assert.js", "sta.js"] {
        if let Ok(t) = read_source(&test262.join("harness").join(f)) {
            harness.insert(f.to_string(), t);
        }
    }
    let harness = Arc::new(harness);
    let paths = Arc::new(paths);
    let next = Arc::new(AtomicUsize::new(0));
    let records = Arc::new(Mutex::new(Vec::<RunRecord>::new()));
    let started = std::time::Instant::now();
    let mut handles = Vec::new();
    for _ in 0..threads.max(1) {
        let (paths, next, records, harness, test262, test_dir) =
            (paths.clone(), next.clone(), records.clone(), harness.clone(), test262.clone(), test_dir.clone());
        handles.push(
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn(move || loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(p) = paths.get(i) else { break };
                    let rel = p.strip_prefix(&test_dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
                    let Ok(src) = read_source(p) else { continue };
                    let meta = parse_meta(&src);
                    let mut out = Vec::new();
                    match modes(&meta) {
                        Err(why) => out.push(RunRecord { path: rel.clone(), strict: false, outcome: Outcome::Skipped(why) }),
                        Ok(ms) => {
                            for strict in ms {
                                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    run_mode(&test262, p, &src, &meta, strict, &harness)
                                }));
                                let outcome = r.unwrap_or_else(|e| {
                                    let m = e
                                        .downcast_ref::<String>()
                                        .cloned()
                                        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                                        .unwrap_or_default();
                                    Outcome::Fail(format!("PANIC {m}"))
                                });
                                out.push(RunRecord { path: rel.clone(), strict, outcome });
                            }
                        }
                    }
                    records.lock().unwrap().extend(out);
                })
                .unwrap(),
        );
    }
    for h in handles {
        let _ = h.join();
    }
    let mut records = std::mem::take(&mut *records.lock().unwrap());
    records.sort_by(|a, b| (&a.path, a.strict).cmp(&(&b.path, b.strict)));
    let secs = started.elapsed().as_secs_f64();

    // Totals and per folder (two levels under test/).
    let (mut pass, mut fail, mut unsup, mut skipped, mut panics) = (0, 0, 0, 0, 0);
    let mut by_dir: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut reasons: HashMap<String, usize> = HashMap::new();
    let mut fail_reasons: HashMap<String, usize> = HashMap::new();
    for r in &records {
        let dir: String = r.path.split('/').take(2).collect::<Vec<_>>().join("/");
        let e = by_dir.entry(dir).or_default();
        match &r.outcome {
            Outcome::Pass => {
                pass += 1;
                e.0 += 1;
                e.1 += 1;
            }
            Outcome::Fail(m) => {
                fail += 1;
                e.1 += 1;
                if m.starts_with("PANIC") {
                    panics += 1;
                }
                let key: String = m.chars().take(70).collect();
                *fail_reasons.entry(key).or_default() += 1;
            }
            Outcome::Unsupported(u) => {
                unsup += 1;
                e.1 += 1;
                *reasons.entry(u.clone()).or_default() += 1;
            }
            Outcome::Skipped(_) => skipped += 1,
        }
    }
    let runs = pass + fail + unsup;
    println!(
        "test262-run: {} files, {} runs: {} passed ({:.1} %), {} failed ({} panics), {} unsupported; {} skipped (module/async); {:.0} s",
        paths.len(),
        runs,
        pass,
        100.0 * pass as f64 / runs.max(1) as f64,
        fail,
        panics,
        unsup,
        skipped,
        secs
    );
    for (d, (p, t)) in &by_dir {
        println!("  {d:<40} {p:>6} / {t:<6} {:.1} %", 100.0 * *p as f64 / (*t).max(1) as f64);
    }
    let mut rs: Vec<_> = reasons.into_iter().collect();
    rs.sort_by(|a, b| b.1.cmp(&a.1));
    println!("unsupported, most runs first:");
    for (u, n) in rs.iter().take(25) {
        println!("  {n:>6}  {u}");
    }
    let mut fr: Vec<_> = fail_reasons.into_iter().collect();
    fr.sort_by(|a, b| b.1.cmp(&a.1));
    println!("failures, most runs first:");
    for (u, n) in fr.iter().take(40) {
        println!("  {n:>6}  {u}");
    }

    // SpiderMonkey, run by run.
    let mut ahead_list: Vec<String> = Vec::new();
    if let Some(sm) = read_spidermonkey(Path::new(&sm_file)) {
        let (mut both, mut behind, mut ahead, mut sm_pass) = (0, 0, 0, 0);
        for r in &records {
            if matches!(r.outcome, Outcome::Skipped(_)) {
                continue;
            }
            let Some(&smp) = sm.get(&(r.path.clone(), r.strict)) else { continue };
            let ours = r.outcome == Outcome::Pass;
            if smp {
                sm_pass += 1;
            }
            match (smp, ours) {
                (true, true) => both += 1,
                (true, false) => behind += 1,
                (false, true) => {
                    ahead += 1;
                    ahead_list.push(format!("AHEAD\t{}\t{}", r.path, if r.strict { "strict" } else { "sloppy" }));
                }
                _ => {}
            }
        }
        println!(
            "against SpiderMonkey (same runs): it passes {sm_pass}, we pass {both} of those ({:.1} %); behind {behind}, ahead {ahead}",
            100.0 * both as f64 / sm_pass.max(1) as f64
        );
    }
    if let Some(f) = fails {
        let mut text = ahead_list.join("\n");
        text.push('\n');
        for r in &records {
            let (kind, m) = match &r.outcome {
                Outcome::Fail(m) => ("FAIL", m.as_str()),
                Outcome::Unsupported(u) => ("UNSUPPORTED", u.as_str()),
                _ => continue,
            };
            text.push_str(&format!("{}\t{}\t{}\t{}\n", kind, r.path, if r.strict { "strict" } else { "sloppy" }, m));
        }
        let _ = std::fs::write(&f, text);
    }
}
