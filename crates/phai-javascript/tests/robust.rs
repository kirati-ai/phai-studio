//! What odd or huge input does to the reader: it must end in Ok or a SyntaxError, never a
//! panic or a stack overflow, and its time must grow linearly with the input.

use phai_javascript::{parse_module, parse_script, ParseOptions};
use std::time::Instant;

fn opts() -> ParseOptions {
    ParseOptions::default()
}

fn run_both(src: &str) -> bool {
    let a = parse_script(src, &opts()).is_ok();
    let _ = parse_module(src, &opts());
    a
}

fn too_deep(src: &str) {
    let r = parse_script(src, &opts());
    match r {
        Ok(_) => {}
        Err(e) => assert!(e.message.contains("nested too deeply") || !e.message.is_empty(), "unexpected error {:?}", e),
    }
}

#[test]
fn deep_nesting_ends_in_syntax_error() {
    let n = 100_000;
    let cases: Vec<String> = vec![
        format!("{}x{}", "(".repeat(n), ")".repeat(n)),
        format!("{}{}", "[".repeat(n), "]".repeat(n)),
        format!("{}{}", "{".repeat(n), "}".repeat(n)),
        format!("x = {}1{}", "{a:".repeat(n), "}".repeat(n)),
        format!("{}x", "!".repeat(n)),
        format!("{}x", "-".repeat(n / 2) + &"+".repeat(n / 2)),
        format!("{}x", "a = ".repeat(n)),
        format!("{}x", "x => ".repeat(n)),
        format!("{};", "if (1) ".repeat(n)),
        format!("{}", "function f(){".repeat(n) + &"}".repeat(n)),
        format!("{}", "class A { m() {".repeat(n / 4) + &"}}".repeat(n / 4)),
        format!("{}x{}", "`${".repeat(n / 4), "}`".repeat(n / 4)),
        format!("{}0{}", "a ? ".repeat(n), " : 0".repeat(n)),
        format!("{}", "new ".repeat(n) + "x"),
        format!("{}", "typeof ".repeat(n) + "x"),
        format!("{}", "L: ".repeat(n) + ";"),
        format!("{}x", "yield ".repeat(n)),
        format!("function* g(){{ {}x }}", "yield ".repeat(n)),
        format!("async function g(){{ {}x }}", "await ".repeat(n)),
        format!("[{}] = x", "[".repeat(n / 2) + &"]".repeat(n / 2)),
        format!("({}) => 1", "[".repeat(n / 2) + &"]".repeat(n / 2)),
        format!("var {} = x", "[".repeat(n / 2) + &"]".repeat(n / 2)),
        format!("/{}{}/", "(".repeat(n), ")".repeat(n)),
    ];
    for c in &cases {
        too_deep(c);
        let _ = parse_module(c, &opts());
    }
}

#[test]
fn long_flat_chains_parse_and_drop() {
    let n = 200_000;
    let cases: Vec<String> = vec![
        format!("x{}", " + x".repeat(n)),
        format!("x{}", " && x".repeat(n)),
        format!("x{}", " ?? x".repeat(n)),
        format!("x{}", ".y".repeat(n)),
        format!("x{}", "[0]".repeat(n)),
        format!("x{}", "()".repeat(n)),
        format!("x{}", "?.y".repeat(n)),
        format!("x{}", "``".repeat(n)),
        format!("x{}", ", x".repeat(n)),
        format!("x{}", " ** x".repeat(n)),
        format!("[{}]", "x, ".repeat(n)),
        format!("({{{}}})", "a: 1, ".repeat(n)),
        "x;".repeat(n),
        format!("'{}'", "a".repeat(n)),
        format!("`{}`", "${x}".repeat(n)),
    ];
    for c in &cases {
        assert!(run_both(c), "should parse: {}...", &c[..40.min(c.len())]);
    }
}

#[test]
fn huge_input_is_linear() {
    let unit = "var a = [1, 2.5, 'x', `t${y}`, /r+/g, {b: c => c * 2}];\nfunction f(x, y = 3) { if (x) return y; else { for (let i of x) z += i; } }\n";
    let small = unit.repeat(2_000);
    let big = unit.repeat(8_000);
    let t0 = Instant::now();
    assert!(parse_script(&small, &opts()).is_ok());
    let t_small = t0.elapsed().as_secs_f64();
    let t0 = Instant::now();
    assert!(parse_script(&big, &opts()).is_ok());
    let t_big = t0.elapsed().as_secs_f64();
    // Four times the input: allow up to eight times the time (noise), not sixteen (quadratic).
    assert!(t_big < t_small * 8.0 + 0.05, "not linear: {:.3}s for 1x, {:.3}s for 4x", t_small, t_big);
}

#[test]
fn many_names_and_scopes_stay_linear() {
    // Many declarations, many nested blocks with vars (vars walk up to their function),
    // many labels and private names.
    let mut s = String::new();
    for i in 0..20_000 {
        s.push_str(&format!("let v{} = {};\n", i, i));
    }
    s.push_str("function g() {");
    // As deep as the default stack allows in a debug build, many vars each.
    for i in 0..60 {
        s.push_str(&format!("{{ var w{} = 1; var x{} = 2; let y{} = 3;", i, i, i));
    }
    s.push_str(&"}".repeat(60));
    s.push('}');
    s.push_str("class C {");
    for i in 0..5_000 {
        s.push_str(&format!("#p{} = 1; m{}() {{ return this.#p{}; }}\n", i, i, i));
    }
    s.push('}');
    let t0 = Instant::now();
    assert!(parse_script(&s, &opts()).is_ok());
    assert!(t0.elapsed().as_secs_f64() < 10.0);
}

/// A small deterministic random source (xorshift).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const SEEDS: &[&str] = &[
    "var a = 1, b = [c, ...d], {e, f: [g = 2]} = h;",
    "let x = async (a, {b}, ...c) => { await a; for await (const q of c) yield* q; };",
    "class A extends B { #x = 1; static { this.#x; } get y() { return super.y; } constructor() { super(); } }",
    "label: for (;;) { switch (x) { case 1: continue label; default: break label; } }",
    "function* g() { try { yield 1 } catch ({message}) { } finally { return } }",
    "x = a ?? b; y ||= c; z &&= d; w ??= e; v **= 2; u = `a${b}c${`d${e}`}`;",
    "if (a) b; else if (c) d; else { e }; do x; while (y) z",
    "import a, {b as c, 'd' as e} from 'f' with {type: 'json'}; export * as ns from 'g'; export default class {}",
    "o = {a, b: 1, [c]: 2, d() {}, get e() {}, set e(v) {}, async *f() {}, ...g, __proto__: null};",
    "r = /[a-z]+(?<n>\\d)\\k<n>/giu.test('x'); s = 0x1F_FF + 0o7_7 + 0b1_0 + 1_000n + .5e-3 + 08.5;",
    "<!-- html\nx --> 1\n--> comment\n",
    "a\n++b\nreturn\nx\n=>\n`unterminated",
    "'\\u{10FFFF}\\x41\\0\\\n\\8' + \"\\uD800\"",
    "using x = y; await using z = w;",
    "new.target; import.meta; super.x; arguments; eval = 1; delete x; with (a) b;",
];

fn mutate(rng: &mut Rng, s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<char> = chars.clone();
    let pool: Vec<char> =
        "(){}[]<>;,.:?=+-*/%!&|^~`'\"\\#@$_ \n\u{2028}0123456789abcnxuyield\u{0E01}\u{10000}".chars().collect();
    for _ in 0..1 + rng.below(4) {
        if out.is_empty() {
            out.push(pool[rng.below(pool.len())]);
        }
        let i = rng.below(out.len());
        match rng.below(5) {
            0 => {
                out.remove(i);
            }
            1 => out.insert(i, pool[rng.below(pool.len())]),
            2 => {
                let j = (i + rng.below(8)).min(out.len());
                let piece: Vec<char> = out[i..j].to_vec();
                for (k, c) in piece.into_iter().enumerate() {
                    out.insert(j + k, c);
                }
            }
            3 => {
                let j = (i + rng.below(12)).min(out.len());
                out.drain(i..j);
            }
            _ => {
                let other: Vec<char> = SEEDS[rng.below(SEEDS.len())].chars().collect();
                let a = rng.below(other.len());
                let b = (a + rng.below(20)).min(other.len());
                for (k, c) in other[a..b].iter().enumerate() {
                    out.insert(i + k, *c);
                }
            }
        }
    }
    out.into_iter().collect()
}

#[test]
fn fuzz_never_panics() {
    let rounds: usize = std::env::var("PHAI_FUZZ_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000);
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for s in SEEDS {
        let _ = run_both(s);
    }
    for _ in 0..rounds {
        let seed = SEEDS[rng.below(SEEDS.len())];
        let src = mutate(&mut rng, seed);
        let _ = run_both(&src);
        let src2 = mutate(&mut rng, &src);
        let _ = run_both(&src2);
    }
    // Random token soup.
    let words = [
        "a", "yield", "await", "async", "let", "of", "in", "function", "class", "(", ")", "{", "}", "[", "]", "=>",
        "=", "...", ",", ";", "?.", "?", ":", "/", "`", "${", "#x", "new", "super", ".", "static", "get", "1", "'s'",
        "\n", "import", "export", "for", "if", "else", "return", "/a/g", "--", "++", "**", "??",
    ];
    for _ in 0..rounds / 4 {
        let n = 1 + rng.below(30);
        let mut s = String::new();
        for _ in 0..n {
            s.push_str(words[rng.below(words.len())]);
            s.push(' ');
        }
        let _ = run_both(&s);
    }
}

/// จ2: code nested as deep as the parser takes is compiled or refused, and calls from Rust into
/// JS that nest without end stop with a RangeError: never a stack overflow, on a 1 MiB thread.
#[test]
fn deep_code_and_deep_native_calls_end_cleanly() {
    let t = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(|| {
            let mut out = Vec::new();
            for (open, mid, close) in [("(", "1", ")"), ("[", "1", "]"), ("- ", "1", ""), ("a?", "1", ":0"), ("function f(){", "", "}"), ("{", "", "}"), ("x=>", "1", ""), ("[", "a", "]=[1]")] {
                for depth in [50, 200, 500, 2_000, 20_000] {
                    let src = format!("var a; {}{}{}", open.repeat(depth), mid, close.repeat(depth));
                    let mut agent = phai_javascript::runtime::Agent::new();
                    let r = agent.eval_script(&src);
                    let why = match &r {
                        Ok(_) => "ran".to_string(),
                        Err(phai_javascript::vm::interp::ScriptError::Syntax(e)) => format!("parser: {}", e.message),
                        Err(phai_javascript::vm::interp::ScriptError::Unsupported(u)) => format!("compiler: {u}"),
                        Err(e) => format!("{e:?}").chars().take(60).collect(),
                    };
                    out.push(format!("{open} x{depth}: {why}"));
                }
            }
            // A getter that reads itself: nested runs of the loop, each a Rust call.
            let mut agent = phai_javascript::runtime::Agent::new();
            let r = agent.eval_script("var o = { get x() { return this.x } }; try { o.x; 'no' } catch (e) { e instanceof RangeError }");
            out.push(format!("getter: {:?}", r.map(|v| matches!(v, phai_javascript::runtime::Value::Bool(true)))));
            out
        })
        .unwrap();
    let out = t.join().expect("no stack overflow");
    eprintln!("{out:#?}");
    assert!(out.iter().any(|l| l.ends_with("ran")), "{out:?}");
    assert_eq!(out.last().unwrap(), "getter: Ok(true)", "{out:?}");
}

#[test]
fn array_writes_far_past_the_end_stay_small() {
    // Each write lands twice as far as the last: with growth by doubling this asked for 2^30
    // dense slots (16 GiB) and aborted the process.
    let mut agent = phai_javascript::runtime::Agent::new();
    let r = agent.eval_script("var a = [1]; for (var i = 1; i < 2 ** 32 - 1; i = i * 2 + 1) a[i] = i; [a.length, a[1], a[2 ** 31 - 1], Object.keys(a).length].join()");
    let v = r.expect("runs");
    let s = agent.to_string(v).unwrap();
    assert_eq!(agent.heap.to_rust_string(s), "2147483648,1,2147483647,32");
}
