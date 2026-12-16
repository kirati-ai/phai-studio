# phai-javascript

Phai's own JavaScript engine, written from ECMA-262 (the ECMAScript Language Specification, current
edition: ES2026 with explicit resource management) and nothing else: no code from another engine,
no dependencies. Its plan is phai-browser's `docs/blueprint-rust.md`, บ4 (จ0-จ8). This crate is
**จ0, the reader of code**:

- `lexer`: chapter 12. Unicode identifiers (ID_Start / ID_Continue, `\u` escapes), every numeric
  literal (decimal, `0x` `0o` `0b`, legacy octal, `08`, separators `1_000`, BigInt `1n`), strings
  with every escape (UTF-16 values, lone surrogates kept), templates (cooked and raw, NotEscapeSequence),
  regular-expression literals with flags, line terminators, comments, hashbang, and Annex B.1.1
  HTML-like comments in scripts. It reads in the InputElementDiv goal; the parser asks it to re-read
  a `/` as a regular expression and a `}` as a template continuation where the grammar says so.
- `parser`: chapters 13-16 for Script and Module, sloppy and strict, with every early error:
  declarations and scopes (`let`/`const`/`class`/`using` against `var`, parameters, catch parameters,
  B.3.2.4 block functions), labels, `break`/`continue`/`return`, reserved words by context
  (`yield`, `await`, strict words, escaped keywords), assignment targets, the cover grammars
  (CoverInitializedName, arrow parameters, async arrow heads), classes (constructors, private
  names declared once and used only where declared, `super`, `arguments` in fields), modules
  (duplicate exports, undeclared local exports, import attributes), `using` / `await using`, and
  Annex B.3 (labelled and `if` functions, `for (var x = 1 in o)`, `var` redeclaring a catch
  parameter, calls as assignment targets in sloppy code). The result is the `ast`, every node
  with its byte span; `SyntaxError::line_column` gives line and UTF-16 column.
- `regexp`: the early errors of regular-expression literals (22.2.1): the pattern grammar with
  `u` and `v` modes, named groups (duplicates in different alternatives), modifiers `(?i:)`,
  `\p{...}` names (Unicode 17 PropertyValueAliases), and the Annex B.1.2 grammar without `u`/`v`.

```rust
use phai_javascript::{parse_module, parse_script, ParseOptions};
let program = parse_script("let x = 1 + 2;", &ParseOptions::default()).unwrap();
let err = parse_module("let await;", &ParseOptions::default()).unwrap_err();
```

`ParseOptions`: `strict` (start in strict mode code), `annex_b` (on by default: a web browser host),
`max_stack_bytes` (how much stack the parser may use before it ends in a SyntaxError "nested too
deeply"; 384 KiB by default, safe on a 1 MiB thread).

## Safe on any input

- Deep nesting ends in a SyntaxError, never a stack overflow (the parser measures its stack).
- Chains built in loops (`a + b + ...`, `a.b.c...`, `f()()()`, `a ** b ** ...`) are read without
  recursion and dropped without recursion (`impl Drop for Expr`).
- One pass, linear in the input; scopes, labels and private names are hash maps.
- `tests/robust.rs`: deep nesting of every kind, 200,000-long chains, 4x input = at most ~4x time,
  and a fuzzer (mutations of seed programs and token soup; 20,000 rounds by default,
  `PHAI_FUZZ_ROUNDS` for more).

## Measured (2026-12-16)

Test262 (`servo-deps/test262` of phai-browser, commit b0f0d09 of 2026-12-04), `test/language` and
`test/annexB/language`, every mode a test asks for (sloppy, strict, module):

| | passed | |
|---|---|---|
| ECMA-262 (no proposals) | 24145 / 24145 | 100 % |
| of which must be a SyntaxError (`negative: phase: parse`) | 4236 / 4236 | 100 % |
| stage-3 proposals (decorators, source phase, defer), apart | 510 / 532 | |
| all of `test/` (built-ins too), no proposals | 51236 / 51236 | 100 % |
| panics | 0 | |

Test by test against SpiderMonkey (phai-browser's own Test262 run of 2026-12-10, its results in
`servo-deps/test262-results`): of the 103,400 runs both made over all of `test/`, SpiderMonkey
passed 101,997 and we pass every one of those (in `language` + `annexB/language`: 45,102 of
45,102), and no test that must be a SyntaxError is missed by either. The runner's frontmatter reader and file walk are
lifted from phai-browser's (`crates/phai-browser/src/conformance.rs`).

The identifier and white-space tables are Unicode 17, made by `tools/gen_unicode.py` from the
Unicode Character Database's own files (DerivedCoreProperties.txt, DerivedGeneralCategory.txt,
taken from unicode.org into `tools/ucd/17.0.0/`, not kept in git; the script says where from).

Speed (release, a loaded machine): 28 MB/s over 4.4 MB of real scripts (WPT's testharness and
idlharness, MathJax `tex-svg.js` minified, ReSpec, math.js), all parsed. It is allocation-bound
(a Box per node); an arena comes with จ1/จ8.

## Tests

```
cargo test --offline                                # everything short: ~5 s
cargo test --offline --test test262 -- --ignored    # the whole Test262 syntax sweep: ~5 s
cargo run --offline --bin test262-parse -- --fails fails.txt [--all] [--compare] [PATH under test/]
cargo run --offline --release --example parse_files -- FILE.js ...
PHAI_FUZZ_ROUNDS=500000 cargo test --offline --release --test robust fuzz
```

Licence: MIT (see LICENSE). Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun).
