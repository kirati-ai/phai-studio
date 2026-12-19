# phai-javascript

Phai's own JavaScript engine, written from ECMA-262 (the ECMAScript Language Specification, current
edition: ES2026 with explicit resource management) and nothing else: no code from another engine,
no dependencies. Its plan is phai-browser's `docs/blueprint-rust.md`, บ4 (จ0-จ8). Done so far:
**จ0, the reader of code**, and **จ1, the values it runs on** (below).

## จ0: reading code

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
deeply"; 384 KiB by default, safe on a 1 MiB thread). The interpreter parses scripts, modules and
evals with what is left of the stack its host allows (`VmState::max_stack_bytes`, 512 KiB unless the
host says more; the Test262 runner, on 64 MiB threads, allows 16 MiB). Each nested function costs
the parser about 10 KiB in a debug build, so the default holds some 40 levels.

## จ1: values, objects, shapes and the collector (`runtime`)

- `gc`: one heap of cells (strings, symbols, BigInts, objects, shapes) reached by handles: a slot's
  index and its generation, plain `Copy` data, so the engine has no `unsafe`; a handle to a freed
  slot is caught. Mark and sweep, only at safe points (`Agent::maybe_collect(roots)`), so code between
  two safe points may keep handles in Rust locals; `Heap::add_root` for embedders. Marking uses a work
  list, not recursion. Interned strings and shape transitions are weak.
- `string`: String values (6.1.4) as Latin-1 or UTF-16 code units (lone surrogates kept); `+` makes a
  rope, flattened when read, so `s += x` in a loop is linear; at most 2^30 - 2 units (then an error).
  Property-key strings are interned, so keys compare by handle.
- `value`: `Value` (6.1, 16 bytes) and `PropertyKey`: array indices as numbers (`"5"` and `5` are one
  key), other strings interned, symbols.
- `number`: Number operations (6.1.6.1: `**`, `%`, shifts, bitwise, sameValue...), ToInt32 and the
  other integer conversions (7.1.5-7.1.12, 7.1.20), StringToNumber (7.1.4.1.1).
- `bigint`: the BigInt type's arithmetic (6.1.6.2), StringToBigInt (7.1.14).
- `shape`, `object`: an object's named properties are values plus a shape shared by objects built
  alike (a tree of transitions); past 64 properties, after a delete or a change of attributes, the
  object has its own ordered dictionary. Indexed properties are a dense vector (holes allowed) or a
  sparse map (far indices, other attributes), never 4 billion slots for `a[4e9]`.
- `ops`: the internal methods (10.1 ordinary objects: [[GetPrototypeOf]] ... [[OwnPropertyKeys]],
  ValidateAndApplyPropertyDescriptor; 10.4.2 Array exotic objects with ArraySetLength) and the
  operations on objects of 7.3 (CreateDataProperty, DefinePropertyOrThrow, GetMethod,
  SetIntegrityLevel, ArrayCreate, LengthOfArrayLike...). Walks along prototype chains are loops.
- `convert`: ToPrimitive, ToBoolean, ToNumeric, ToNumber, ToBigInt, ToString, ToPropertyKey (7.1),
  SameValue, IsStrictlyEqual, IsLooselyEqual, IsLessThan (7.2).
- `agent`: the agent and its realm: well-known symbols, the bare intrinsic prototypes the methods
  need, built-in functions written in Rust (`new_native_function`; getters and setters run through
  them), Call and Construct, thrown errors (`type_error`, `range_error`). Built-ins calling one
  another past 2000 deep end in a RangeError, not a stack overflow.

## A program's own objects in scripts (`host`)

Any program can run scripts over its own data; nothing in `host` knows what the program is.

```rust
use phai_javascript::{host::HostObject, runtime::{Agent, Value}};
use std::rc::Rc;

struct Till { open: bool }
impl HostObject for Till {}

let mut agent = Agent::new();
let proto = agent.new_plain_object();
let is_open = Rc::new(|a: &mut Agent, c: &phai_javascript::host::HostCall| match a.host_value::<Till>(c.this) {
    Some(t) => Ok(Value::Bool(t.open)),
    None => Err(a.type_error("not a Till")),
});
assert!(agent.define_host_accessor(proto, "open", is_open, None).is_ok());
let till = agent.new_host_object(Some(proto), Rc::new(Till { open: true }));
let (global, key) = (agent.global_object(), agent.key("till"));
assert!(agent.create_data_property_or_throw(global, key, Value::Object(till)).is_ok());
assert!(matches!(agent.eval_script("till.open"), Ok(Value::Bool(true))));
```

- `new_host_function`, `define_host_method`, `define_host_accessor`: Rust closures a script calls or constructs.
- `HostObject`: what an object of the host's does: `trace` (values it keeps alive), `resolve` and `enumerate`
  (properties made when first asked for), `call`, `finalize` (the object was collected).
- `HostExotic`: an object that answers the internal methods itself, as a Proxy with its handler in Rust.
- `attach_host` makes a realm's global object the host's; `set_global_this` gives the realm another `this`.
- `add_root_tracer`: a host that keeps many values names them itself at each collection.
- `examples/host_object.rs` is a whole small program; `tests/host.rs` shows each rule.

An agent stays on the thread that made it. A value held only in Rust while a script is called from outside any script must be rooted. Not here yet: the
host's own job queue, asynchronous module loading, structured clone, freeing a realm.

## Safe on any input

- Deep nesting ends in a SyntaxError, never a stack overflow (the parser measures its stack).
- Chains built in loops (`a + b + ...`, `a.b.c...`, `f()()()`, `a ** b ** ...`) are read without
  recursion and dropped without recursion (`impl Drop for Expr`).
- One pass, linear in the input; scopes, labels and private names are hash maps.
- `tests/robust.rs`: deep nesting of every kind, 200,000-long chains, 4x input = at most ~4x time,
  and a fuzzer (mutations of seed programs and token soup; 20,000 rounds by default,
  `PHAI_FUZZ_ROUNDS` for more).

## Shared memory and agents (จ7)

A SharedArrayBuffer's bytes are one `SharedBlock` (buffer.rs) that every agent holding it shares:
each agent runs on a thread of its own with its own `Agent`, and makes its own SharedArrayBuffer over
the block (`buffer::shared_block`, `buffer::shared_from_block`: how a worker's postMessage or
`$262.agent.broadcast` hands it over). Every access, plain or Atomics, takes the block's lock, so
each is sequentially consistent (the memory model allows stronger than unordered) and a
read-modify-write is one step. `Atomics.wait` and `notify` share one waiter list for all agents
(25.4.1's single critical section): the value is compared and the waiter listed in one step, and a
notify from any agent wakes it. `waitAsync` waiters resolve between jobs and when the queue runs dry.
An agent alone with its block may not wait for ever (a RangeError rather than a hang); a host stops an
agent from another thread with `VmState::interrupt` (seen at every safe point and by a waiting
`Atomics.wait`). An agent's waiters leave the list when it is dropped. `tests/atomics.rs` runs agents
on threads: shared bytes, wait woken by another agent, no lost update under four agents, waitAsync
resolved by another agent or by its timeout while jobs keep coming, the host's interrupt.

The Test262 runner has `$262.agent` (`src/bin/test262_agent.rs`, INTERPRETING.md): `start` runs a
script in a new agent on its own thread, `broadcast` hands every agent the block and a number and
returns once each has taken it (or throws after 30 s), `getReport`, `sleep`, `monotonicNow`; an
agent has `receiveBroadcast`, `report`, `leaving`. When a run ends its agents are stopped and
joined, and a run that started agents is stopped after 120 s however it waits (other runs keep only
the step budget, so a slow machine never stops a long but finite test).

## Arguments, source text and the newer Math

- A sloppy function with simple parameters has a mapped arguments object (10.4.4): its
  [[ParameterMap]] (`object::ParameterMap`: the parameters' environment and the name at each index
  below both counts, the later of two equal names) makes `arguments[i]` and the parameter one
  binding while mapped; `writable: false` (keeping the value), an accessor or a delete unmaps an
  index. Strict code and non-simple parameter lists keep the unmapped object, whose `callee` is
  %ThrowTypeError%.
- Function.prototype.toString gives an ECMAScript function's [[SourceText]] (20.2.3.5): each
  `Code` holds its span and the text it was compiled from (one `Arc<str>` per script, module,
  eval or `Function()`, `compile::attach_source`); a method's text starts after `static`, a class
  constructor's is the whole class. Built-ins and bound functions keep the native form.
- Math.sumPrecise (21.3.2.34) sums exactly (a fixed-point integer in units of 2^-1074, wide
  enough for 2^53 of the largest double) and rounds once; Math.f16round rounds through binary16.

## Scopes, references, tail calls and `using`

- Annex B.3.2: a function declared in a block of sloppy code is also a var of its function,
  script or eval (`names::annex_b_functions` finds those whose var would clash with no lexical
  name or parameter, nor `arguments` in a function); its evaluation copies the block's binding
  to it (`Op::AnnexBCopy`). At the global level and in an eval, a name the global object refuses
  or a lexical declaration holds is skipped (`Code::annex_b_skipped`). A catch clause's plain
  parameter does not stop an eval's `var` of the same name (B.3.4). The global record keeps no
  [[VarNames]] (removed from the specification): a var an eval made is a configurable property,
  which a later script's `let` may shadow.
- A name's Reference is resolved before an assignment's right side when the binding may move
  meanwhile (13.15.2, 6.2.5.6): inside a `with`, and in a sloppy function with a direct eval
  (compiled twice: the second time keeping references). `Op::ResolveRef` keeps the record found
  (`ObjectKind::Reference`, never seen by scripts), `GetRef` and `PutRef` read and write it; the
  same for compound assignments, `++`/`--`, `var x = e` and destructuring targets. A null base of
  `o[k] op= v` is a TypeError before ToPropertyKey(k) and the right side.
- Proper tail calls (15.10): in strict code of a function that is not async, a generator or a
  class constructor, a call in tail position (the `return` value or an arrow's body, through
  `?:`, `&&`, `||`, `??`, the comma's last, a tagged template) is `Op::TailCall`: when the callee
  is an ECMAScript function the caller's frame goes first, so a chain of them runs in constant
  space. A `return` inside a protected `try` block, a catch or try with a `finally`, or a for-in/of
  body is not in tail position.
- `using` and `await using` (Explicit Resource Management): a block, function body, module, try,
  catch or finally block, `for (using ...;;)` loop or `for (using x of ...)` iteration that declares
  them is compiled as a try whose finally runs DisposeResources over the scope's
  [[DisposeCapability]] (a stack object in a slot of the operand stack): in reverse order, however
  the scope ends, an error thrown while another is pending wrapped in a SuppressedError; `await
  using` awaits each disposal (a rejection is the resource's error) and once for a null resource.
- A `finally` that breaks or continues out gives its own completion value, or undefined
  (14.15.3); one that ends normally keeps the try's. A class's inner binding is initialized before
  its static fields and blocks run (15.7.14). `(a?.b)()` keeps `a` as `this`; `eval(...args)`
  is a direct eval. With expressions in the parameters, `arguments` belongs to the parameters'
  scope even when the body declares `let arguments` (10.2.11 steps 15-18). `delete super.x`
  evaluates the reference (`this` must be bound, the key expression runs) and is a ReferenceError.
- In strict code, an assignment to a name the code and the code around it do not declare checks
  before its right side whether the name resolves (6.2.5.6: a ReferenceError even when the right
  side then makes it, as a global object's property). Names declared at the top of the function,
  script or module, or of one around it, always resolve and are not checked (compile.rs `KNOWN`, a
  chain of each code's names: nesting costs nothing per outer name).
- Annex B.3.6 [[IsHTMLDDA]] (a browser's `document.all`): an object the host marks with
  `Agent::make_html_dda` is false to ToBoolean, `typeof` "undefined", and `==` null and undefined.
  Test262's `$262.IsHTMLDDA` is one, returning null when called.

## A host's ids for values (จ7)

`Heap::find(index, generation, bits)` gives back the string, symbol, BigInt or object at a slot when
the low `bits` bits of its generation are the ones the host kept (`Handle::index`,
`Handle::generation`), and None for a slot freed or reused since. A host that keeps values as plain
bits, as the bridge under Servo's script keeps them in a 64-bit JSVal (phai-browser's
docs/blueprint-rust.md, จ7), gets them back this way, and a stale id is seen, never followed.

## Speed suite (จ8)

`bench/suite.js` holds ten kinds of work pages do most (calls, a loop of arithmetic, object
properties, arrays and sort, strings, closures, JSON, regular expressions, classes, Map and Set),
each returning a checksum so an engine that skips work is seen. `phai-js FILE...` runs scripts in
one realm with `print()`:

```
CARGO_TARGET_DIR=target/js cargo build --offline --release --bin phai-js
target/js/release/phai-js bench/suite.js bench/run.js
node -e "eval(require('fs').readFileSync('bench/suite.js','utf8')); for (const r of runBenches(3)) console.log(r.join('\t'))"
```

and `bench/index.html` runs the same suite in a browser's engine (SpiderMonkey in Phai Browser).

First measured on 2026-12-18, the three one after another on one machine while other work kept its
CPU 72-85 % busy (so rough), the best of 3 rounds in ms, every checksum the same in all three:

| case | phai-js | SpiderMonkey (Phai Browser) | V8 (Node) |
|---|---|---|---|
| calls (fib 27) | 5,259 | 7 | 5 |
| arithmetic loop | 9,852 | 47 | 17 |
| object properties | 3,981 | 1 | 5 |
| arrays (push, sort) | 55,944 | 378 | 351 |
| strings (build, split, join) | 4,947 | 57 | 17 |
| closures (map, filter, reduce) | 17,594 | 9 | 13 |
| JSON (stringify, parse) | 2,079 | 48 | 25 |
| regular expressions | 8,222 | 114 | 27 |
| classes and methods | 42,511 | 56 | 10 |
| Map and Set | 7,418 | 420 | 95 |

phai-javascript is about 240 times slower than SpiderMonkey (the geometric mean of the ratios; 18
times on Map and Set, about 2,000 on closures). An empty loop of a million turns takes seconds:
every name is resolved through hashed environment records at each use. The order of the work is
phai-browser's docs/blueprint-rust.md จ8: variables in a frame's slots first, then inline caches.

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

## จ2-จ6: running it, Intl, Temporal and modules (measured 2026-12-18)

`test262-run` runs Test262 on the interpreter as INTERPRETING.md says (a fresh realm per run, the
harness first, sloppy and strict as the flags ask, modules once with their fixtures loaded from
beside them) and compares every run with SpiderMonkey's results of phai-browser's run. It reads
each file with the line ends Test262 stores it with (`git ls-files --eol` of the checkout, once):
a checkout made with `core.autocrlf` writes LF files with CRLF, and a test such as
line-terminator-normalisation-LF sees the bytes it was written with.

```
CARGO_TARGET_DIR=target/js cargo build --offline --release --bin test262-run
target/js/release/test262-run --threads 12 --fails FILE intl402        # or built-ins, language, a folder, a file
```

| `test/` | before จ5 (2026-12-17) | now | |
|---|---|---|---|
| `language/` (with `annexB` parts the runner walks) | 42,244 of 43,892 runs (817 module runs skipped) | 45,171 of 45,604 (with `annexB/language`; 43,807 of 44,709 without it before) | modules run; what does not pass is proposals only: source-phase and deferred imports (294 runs and 89 more of import defer), decorators 38, import bytes 5, nonextensible-applies-to-private 2 |
| `built-ins/` | 37,683 of 47,468 | 47,349 of 47,481 | Temporal 9,252 of 9,252; Atomics 774 of 774 and SharedArrayBuffer 208 of 208 with `$262.agent` (จ7); what fails is ShadowRealm (124 runs) and AbstractModuleSource (8), both proposals |
| `annexB/built-ins/` | | 482 of 482 | |
| `intl402/` | 46 of 6,818 | 6,818 of 6,818 | Temporal 4,108 of 4,108 |

In `intl402/`, runs passed of each folder's runs: NumberFormat 502/502, PluralRules 106/106,
Segmenter 158/158, ListFormat 162/162, RelativeTimeFormat 160/160, DisplayNames 114/114,
DurationFormat 220/220, Collator 130/130, Locale 382/382,
DateTimeFormat 492/492, Intl 132/132,
String 38/38, Date 24/24, Number 14/14, BigInt 22/22, Array 4/4, TypedArray 2/2.
Temporal 4,108/4,108.

Locale data each `Intl.Locale` getter reads, all from CLDR 49: the week (supplementalData's
weekData: th-TH starts on Sunday, fa-IR's weekend is Friday; `tools/gen_weeks.py`), a script's
direction (scriptMetadata.txt; none for a script it does not know; `tools/gen_scripts.py`), the
numbering systems (a locale's default, then its native one: ar latn and arab, ar-SA arab), the
hour cycles of the language in the region first (fr-CA 24 hours, en-CA 12) and the collations
(root's emoji and eor, which every locale has, and its own). A locale whose numbers default to
another numbering system writes it everywhere (ar-EG ١٬٢٣٤٫٥, its dates too), with that system's
symbols. Times are written with an ordinary space before AM/PM where CLDR 42 and later have
U+202F, as the web's engines do.

What locales each part knows: NumberFormat every base language CLDR has (the 18 locales of
gen_dates.py in full, the others without currency and unit names), RelativeTimeFormat and
ListFormat the same 262, DisplayNames and zone names the 18, DateTimeFormat the 18 and Arabic
with the region locales CLDR has numbers for (ar-EG...) (Thai and English first; DateTimeFormat in all 16 calendars of Temporal, with CLDR's month, era and cyclic year
names: 2019己亥年, Adar I 5784, Ramadan 1445 AH, 8 Reiwa, a leap month 6bis), PluralRules and Segmenter every language.

What the Intl part is made of, from the Unicode Consortium's own files (downloaded into `tools/`,
not kept in git; each `tools/gen_*.py` says where from and writes raw-DEFLATE data that is read on
first use with the crate's own inflater):

- Unicode 17 (unicode.org/Public/17.0.0/ucd, uca): UnicodeData, CompositionExclusions,
  NormalizationTest (all lines pass), the break properties and BreakTests of UAX #29 (all lines
  pass), emoji-data, DUCET allkeys and CollationTest (210,186 lines, 9 out of order).
- CLDR 49 (unicode.org/Public/cldr/49/cldr-common-49.zip): locales, likely subtags, aliases,
  plural rules, collation tailorings (Thai first; root's emoji and eor orders), week data, script
  metadata, numbers with their numbering systems, dates (gregorian and buddhist: a th-TH
  date is พ.ศ.), list patterns, and the Thai words of its names and annotations, with
  `tools/thai_common.txt`, for cutting Thai text into words.

Time zones: the IANA time zone database, release **2025b** (data.iana.org, public domain).
`tools/get_tzdata.sh` fetches the release into `tools/tzdata/` (not in git) and `tools/gen_tz.py`
compiles it as zic would into `src/intl/data/zones.z` (435 zones, 162 links, 18,631 transitions,
33 KB; backzone's own histories for the zones zone.tab lists, as `PACKRATDATA=backzone
PACKRATLIST=zone.tab`, which ECMA-402 asks for, so Asia/Chongqing is Asia/Shanghai all through): each zone's transitions up to the year its rules stop changing,
then the rules that go on for ever, worked out for the year asked (any Date's year). Offsets keep
their seconds (New York's local mean time, GMT-4:56:02, until 1883). tests/tz.rs checks the moments
zones change (summer time in Los Angeles, London, Sydney, Dublin's save below zero, Lord Howe's half
hour, Ramadan in Casablanca, Samoa's skipped day). A newer release: `sh tools/get_tzdata.sh 2026a`,
`python -I tools/gen_tz.py tools/tzdata/2026a`, then change the version in tests/tz.rs and run it.
Zone names come from CLDR's metazones (`tools/gen_tznames.py`): PDT and Pacific Daylight Time
in American English, เวลาออมแสงแปซิฟิกในอเมริกาเหนือ in Thai, British Summer Time for London;
where a locale has no name (en-GB's PDT, Thai's short ones) the offset stands, GMT-7. The zone
data marks daylight time (Dublin's and Casablanca's saves below zero as CLDR names them).

Temporal (`builtins/temporal/`, from the Temporal proposal as merged into ECMA-262 and ECMA-402):
Instant, ZonedDateTime, PlainDate, PlainTime, PlainDateTime, PlainYearMonth, PlainMonthDay,
Duration and Now, on the zones above (Temporal.Now's zone is UTC: the host gives no other yet).
Times are exact: epoch nanoseconds and time durations are i128, never floats; a duration's
total() divides exactly and rounds once (the quotient written out in decimal, then read as a
Number). Strings follow RFC 9557 and ISO 8601's grammar as Temporal limits it (annotations,
critical flags, offsets to the nanosecond, at most 9 fraction digits, years ±999999), checked in
one pass; nothing in the parser grows faster than the string. Calendars (`calendar.rs`, each
from its rules, none from tables): iso8601, gregory (eras ce/bce), buddhist (era be: the year
2026 is 2569, so a th-TH date reads as Thai people write it), roc, japanese (eras meiji to reiwa,
each from its first day), coptic, ethiopic, ethioaa, persian (the 33-year arithmetic, matching
293 Nowruz dates), indian (Saka), islamic-civil and islamic-tbla (the 30-year cycle), hebrew
(the molad and the four postponements; Tishri is M01, Adar I is M05L), chinese and dangi
(astronomical: new moons by Meeus's series with its planetary terms, the sun's longitude by
Bretagnon and Simon's 49 terms with aberration and nutation, ΔT by Espenak and Meeus; months
from the winter solstice, the leap month the first with no major solar term; Beijing's local
mean time before 1929, Seoul's zones by their dates). islamic-umalqura takes its month lengths
for AH 1300-1600 from ICU's table (`src/intl/data/umalqura.txt`, with its source, commit and
licence; the one calendar not computed, as Umm al-Qura is published, not derived), and is
islamic-civil outside them, where the table meets civil's years at both ends; islamic and
islamic-rgsa raise RangeError, as ECMA-402 asks. Adding and
subtracting follow NonISODateAdd and NonISODateUntil (a leap month a year lacks constrains to its
common month or throws under reject); the counts start from estimates, so a 200-year difference
in months is not walked month by month, and years past what the formulas bear throw at once. Rounding relative to a date takes the zone's real days (23 or 25
hours across summer time; a day that starts twice, Antarctica/Casey 2010). Intl.DateTimeFormat
formats each Temporal type with the fields it has (a PlainTime with dateStyle is a TypeError),
plain values on their own wall clock whatever the format's zone, a ZonedDateTime in its own zone;
Intl.DurationFormat takes a Temporal.Duration's own fields and duration strings. tests/temporal.rs
checks the Buddhist calendar, the other calendars against dates known from outside (2026's
Chinese, Hebrew, Ethiopian and Saka new years, 2025's leap sixth month, Adar I of 5784, Japanese
eras), gaps and repeated hours, durations, the string grammar at its limits and formatting.

Modules (`vm/module.rs`): a host gives a `ModuleHost` (`Agent::set_module_host`) that turns a
specifier into a key and a key into text; `Agent::run_module` parses, loads, links and runs a
graph, `import()` works from scripts and modules. Linking, evaluation and the star-export walks use
explicit stacks (tests/module.rs runs a chain of 5,000 modules on a 1 MB stack).

## Tests

```
cargo test --offline                                # everything short: ~5 s
cargo test --offline --test test262 -- --ignored    # the whole Test262 syntax sweep: ~5 s
cargo run --offline --bin test262-parse -- --fails fails.txt [--all] [--compare] [PATH under test/]
cargo run --offline --release --example parse_files -- FILE.js ...
PHAI_FUZZ_ROUNDS=500000 cargo test --offline --release --test robust fuzz
```

Licence: ใบอนุญาตไผ่ 1.1 · Phai License 1.1 (see LICENSE). Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun).
