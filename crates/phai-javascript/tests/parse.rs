//! The reader's results: tokens' values, AST shapes, spans, and early errors by chapter.

use phai_javascript::ast::*;
use phai_javascript::{parse_module, parse_script, ParseOptions};

fn ok(src: &str) -> Program {
    match parse_script(src, &ParseOptions::default()) {
        Ok(p) => p,
        Err(e) => panic!("{:?} should parse: {}", src, e),
    }
}

fn err(src: &str) {
    assert!(parse_script(src, &ParseOptions::default()).is_err(), "{:?} should be a SyntaxError", src);
}

fn ok_strict(src: &str) {
    let o = ParseOptions { strict: true, ..Default::default() };
    if let Err(e) = parse_script(src, &o) {
        panic!("{:?} should parse in strict mode code: {}", src, e);
    }
}

fn err_strict(src: &str) {
    let o = ParseOptions { strict: true, ..Default::default() };
    assert!(parse_script(src, &o).is_err(), "{:?} should be a SyntaxError in strict mode code", src);
}

fn ok_module(src: &str) {
    if let Err(e) = parse_module(src, &ParseOptions::default()) {
        panic!("{:?} should parse as a module: {}", src, e);
    }
}

fn err_module(src: &str) {
    assert!(parse_module(src, &ParseOptions::default()).is_err(), "{:?} should be a SyntaxError in a module", src);
}

fn first_expr(p: &Program) -> &Expr {
    match &p.body[0].kind {
        StmtKind::Expr { expr, .. } => expr,
        k => panic!("not an expression statement: {:?}", k),
    }
}

fn num(src: &str) -> f64 {
    match &first_expr(&ok(src)).kind {
        ExprKind::Num(n) => *n,
        k => panic!("not a number: {:?}", k),
    }
}

fn string(src: &str) -> Vec<u16> {
    match &first_expr(&ok(src)).kind {
        ExprKind::Str(s) => s.to_vec(),
        k => panic!("not a string: {:?}", k),
    }
}

#[test]
fn numeric_literals() {
    assert_eq!(num("0"), 0.0);
    assert_eq!(num("1_000_000"), 1e6);
    assert_eq!(num(".5"), 0.5);
    assert_eq!(num("5."), 5.0);
    assert_eq!(num("1e3"), 1000.0);
    assert_eq!(num("1E-3"), 0.001);
    assert_eq!(num("0x1F"), 31.0);
    assert_eq!(num("0o17"), 15.0);
    assert_eq!(num("0b101"), 5.0);
    assert_eq!(num("010"), 8.0);
    assert_eq!(num("08.5"), 8.5);
    assert_eq!(num("09"), 9.0);
    assert_eq!(num("1e400"), f64::INFINITY);
    assert_eq!(num("0.1"), 0.1);
    // 2^53 + 1 rounds to even, 2^53 + 3 rounds up.
    assert_eq!(num("0x20000000000001"), 9007199254740992.0);
    assert_eq!(num("0x20000000000003"), 9007199254740996.0);
    assert_eq!(num("0xFFFFFFFFFFFFFFFFF"), 295147905179352825856.0);
    for bad in [
        "1_", "1__0", "0_1", "0x_1", "1._5", "1e_1", "08_1", "0b2", "0o8", "3in []", "1n_", "1.5n", "01n", "1e3n",
        "0x", "3\\u0061",
    ] {
        err(bad);
    }
    match &first_expr(&ok("0x_F".replace('_', "").as_str())).kind {
        ExprKind::Num(n) => assert_eq!(*n, 15.0),
        _ => unreachable!(),
    }
    match &first_expr(&ok("1_0n")).kind {
        ExprKind::BigInt(d, r) => {
            assert_eq!(&**d, "10");
            assert_eq!(*r, 10);
        }
        k => panic!("{:?}", k),
    }
    err_strict("010");
    err_strict("08");
    ok_strict("0");
    ok_strict("0.5");
}

#[test]
fn string_literals() {
    assert_eq!(string("'a\\nb'"), "a\nb".encode_utf16().collect::<Vec<_>>());
    assert_eq!(string("'\\x41\\u0042\\u{43}'"), "ABC".encode_utf16().collect::<Vec<_>>());
    assert_eq!(string("'\\u{1F600}'"), vec![0xD83D, 0xDE00]);
    assert_eq!(string("'\\uD800'"), vec![0xD800]);
    assert_eq!(string("'a\\\nb'"), "ab".encode_utf16().collect::<Vec<_>>());
    assert_eq!(string("'\\101'"), vec![0x41]);
    assert_eq!(string("'\\0'"), vec![0]);
    assert_eq!(string("'\u{2028}'"), vec![0x2028]);
    for bad in ["'a\nb'", "'\\x4'", "'\\u12'", "'\\u{110000}'", "'abc"] {
        err(bad);
    }
    err_strict("'\\01'");
    err_strict("'\\8'");
    ok_strict("'\\0'");
    // A legacy octal escape before "use strict" in the same prologue.
    err("function f() { '\\01'; 'use strict'; }");
    ok("function f() { '\\01'; }");
}

#[test]
fn templates() {
    let p = ok("`a${b}c\\n${d}`");
    match &first_expr(&p).kind {
        ExprKind::Template(t) => {
            assert_eq!(t.quasis.len(), 3);
            assert_eq!(t.exprs.len(), 2);
            assert_eq!(String::from_utf16_lossy(&t.quasis[1].raw), "c\\n");
            assert_eq!(t.quasis[1].cooked.as_deref(), Some(&"c\n".encode_utf16().collect::<Vec<_>>()[..]));
        }
        k => panic!("{:?}", k),
    }
    // CR LF is LF in both TV and TRV.
    match &first_expr(&ok("`a\r\nb`")).kind {
        ExprKind::Template(t) => assert_eq!(String::from_utf16_lossy(&t.quasis[0].raw), "a\nb"),
        k => panic!("{:?}", k),
    }
    // NotEscapeSequence: an error untagged, undefined cooked tagged.
    err("`\\unicode`");
    match &first_expr(&ok("tag`\\unicode`")).kind {
        ExprKind::TaggedTemplate { quasi, .. } => assert!(quasi.quasis[0].cooked.is_none()),
        k => panic!("{:?}", k),
    }
    err("a?.b`x`");
    ok("`${`${`deep`}`}`");
}

#[test]
fn regular_expressions() {
    match &first_expr(&ok("/a[/]b/gi")).kind {
        ExprKind::RegExp { pattern, flags } => {
            assert_eq!(String::from_utf16_lossy(pattern), "a[/]b");
            assert_eq!(&**flags, "gi");
        }
        k => panic!("{:?}", k),
    }
    ok("x = a / b / c");
    ok("x = a\n/b/g");
    ok("if (x) /re/.test(y)");
    ok("[/a/, /b/]");
    err("/a/gg");
    err("/(/");
    err("/a/\\u0067");
    err("/a\n/");
    ok("/(?<n>a)\\k<n>/");
    err("/(?<n>a)(?<n>b)/");
    ok("/(?<n>a)|(?<n>b)/");
}

#[test]
fn asi() {
    let p = ok("a\nb");
    assert_eq!(p.body.len(), 2);
    let p = ok("return_ = 1\n++b");
    assert_eq!(p.body.len(), 2);
    ok("function f() { return\n1 }");
    err("a b");
    err("throw\n1");
    ok("do x; while (y) z");
    ok("x\n++\ny");
    err("for (a\nb;;) {}");
    ok("let \n x = 1");
    ok("var a = 1\n(function(){})"); // a call, not two statements
    let p = ok("a = b\n(c)");
    assert_eq!(p.body.len(), 1);
}

#[test]
fn spans_and_errors() {
    let p = ok("  foo + 12;");
    let e = first_expr(&p);
    assert_eq!((e.span.start, e.span.end), (2, 10));
    let src = "let a;\nlet b;\nlet a;";
    let e = parse_script(src, &Default::default()).unwrap_err();
    assert_eq!(e.line_column(src), (3, 5));
    // Columns count UTF-16 units.
    let src = "'😀'; @";
    let e = parse_script(src, &Default::default()).unwrap_err();
    assert_eq!(e.line_column(src), (1, 7));
}

#[test]
fn directives() {
    let p = ok("'use strict'; x");
    assert!(p.strict);
    let p = ok("'use\\x20strict'; x");
    assert!(!p.strict);
    let p = ok("('use strict'); x");
    assert!(!p.strict);
    let p = ok("'a'\n'use strict'\nwith_ = 1");
    assert!(p.strict);
    err("'use strict'; with (a) b");
    err("function f(a = 1) { 'use strict' }");
    err("function f(eval) { 'use strict' }");
    err("function eval() { 'use strict' }");
    err("function f(a, a) { 'use strict' }");
    ok("function f(a, a) { }");
    err("(a, a) => 1");
    err("(eval) => { 'use strict' }");
}

#[test]
fn declarations() {
    err("let a; let a;");
    err("let a; var a;");
    err("var a; let a;");
    err("{ var a; } let a;");
    ok("var a; var a;");
    ok("function f() {} var f;");
    ok("function f() {} function f() {}");
    err("let f; function f() {}");
    ok("{ function f() {} function f() {} }");
    err("'use strict'; { function f() {} function f() {} }");
    err("{ function* f() {} function f() {} }");
    err("const a;");
    err("let [a];");
    ok("for (const a of b) {}");
    err("for (let a;;) { var a; }");
    ok("for (let a;;) { let a; }");
    err("try {} catch (e) { let e; }");
    ok("try {} catch (e) { var e; }");
    err("try {} catch ([e]) { var e; }");
    err("function f(a) { let a; }");
    ok("function f(a) { var a; }");
    err("let let = 1");
    err("switch (x) { case 1: let a; case 2: let a; }");
    err_module("function f() {} var f;");
    err_module("import a from 'b'; let a;");
    err("let a, a;");
}

#[test]
fn labels_break_continue() {
    ok("a: for (;;) { break a; }");
    ok("a: b: while (1) { continue a; }");
    err("a: { continue a; }");
    err("a: a: ;");
    err("break;");
    err("continue;");
    err("a: function f() { break a; }");
    ok("switch (x) { case 1: break; }");
    err("switch (x) { case 1: continue; }");
    ok("a: function f() {}");
    err("'use strict'; a: function f() {}");
    err("while (1) a: function f() {}");
    ok("if (1) function f() {}");
    err("if (1) function* f() {}");
    err("while (1) function f() {}");
}

#[test]
fn identifiers_and_keywords() {
    ok("var yield, let, static, await, async, of, get, set;");
    err_strict("var yield");
    err_strict("var let");
    err_strict("var static");
    err("var if");
    err("var \\u0069f");
    ok("x.if; ({ if: 1, class: 2 }).class");
    ok("var \\u0061wait");
    err_module("var await");
    err("function* g() { var yield; }");
    err("async function f() { var await; }");
    err("async function f() { \\u0061wait x; }");
    ok("var ಠ_ಠ = 1, $ = 2, _ = 3, \\u{1d400} = 4, กขค = 5;");
    err("({ g\\u0065t x() {} })");
    err("new.t\\u0061rget");
    err_strict("eval = 1");
    err_strict("arguments++");
    err_strict("[eval] = x");
    err_strict("({ eval = 1 } = x)");
    err_strict("delete x");
    ok("delete x");
    err_strict("delete ((x))");
}

#[test]
fn expressions_and_covers() {
    ok("({ a = 1 } = x)");
    err("({ a = 1 })");
    err("f({ a = 1 })");
    ok("f = ({ a = 1 }) => a");
    ok("async ({ a = 1 }) => a");
    err("({ a = 1 }).b");
    ok("[{ a = 1 }] = x");
    err("({ __proto__: 1, __proto__: 2 })");
    ok("({ __proto__: a, __proto__: b } = x)");
    ok("({ __proto__: 1, __proto__ })");
    err("[...a,] = b");
    ok("[...a,]");
    err("(...a, b) => 1");
    err("(a,)");
    ok("(a,) => 1");
    err("()");
    err("(a) \n => 1");
    err("async a \n => 1");
    ok("async \n (a)");
    ok("async(a)");
    err("async (...a,) => 1");
    ok("async (...a)");
    err("a ?? b || c");
    ok("(a ?? b) || c");
    err("-a ** b");
    ok("(-a) ** b");
    ok("a ** -b");
    err("1 = 2");
    err("a + 1 = 2");
    ok("(a) = 2");
    err("({a}) = 2");
    err("a?.b = 1");
    err("new a?.b");
    ok("new new a()()");
    ok("a?.[b]?.(c)?.d");
    err("function* g() { (a = yield) => 1 }");
    err("async function f() { (a = await 1) => 1 }");
    err("async (await) => 1");
    ok("async(await)");
    err("function* g() { function* h(a = yield) {} }");
    ok("x = function* yield_() { yield; yield 1; yield* a; }");
    err("x = function* yield() {}");
    ok("for (async of => 1;;) {}");
    err("for (async of []) ;");
    ok("for (\\u0061sync of []) ;");
    err("for (let of x) ;");
    ok("for (let in x) ;");
    err("for (let.x of y) ;");
    ok("for (let.x in y) ;");
    ok("a in b; for (var x = (a in b);;) ;");
    ok("for (var x = 1 in y) ;");
    err_strict("for (var x = 1 in y) ;");
    err("for (let x = 1 in y) ;");
    err("for (var [x] = 1 of y) ;");
}

#[test]
fn functions_and_classes() {
    ok("class A extends B { constructor() { super(); } m() { return super.m(); } static s() {} get g() {} set g(v) {} *gen() {} async am() {} async *ag() {} }");
    err("class A { constructor() { super(); } }");
    err("function f() { super.x }");
    ok("({ m() { super.x } })");
    err("({ m: function () { super.x } })");
    err("class A { constructor() {} constructor() {} }");
    err("class A { get constructor() {} }");
    err("class A { static prototype() {} }");
    err("class A { constructor = 1 }");
    ok("class A { 'constructor'() {} }");
    ok("class A { static constructor() {} }");
    err("class A { #a; #a; }");
    ok("class A { get #a() {} set #a(v) {} }");
    err("class A { static get #a() {} set #a(v) {} }");
    err("class A { #constructor() {} }");
    err("class A { m() { this.#x } }");
    ok("class A { m() { this.#x } #x }");
    ok("class A { #x; m() { class B { n() { this.#x } } } }");
    err("this.#x");
    ok("class A { #x; static is(o) { return #x in o; } }");
    err("class A { #x; m() { delete this.#x } }");
    err("class A { x = arguments }");
    err("class A { x = () => arguments }");
    ok("class A { x = function () { arguments } }");
    err("class A { static { await } }");
    err("class A { static { return } }");
    ok("class A { static { this.x = new.target; super.y; } }");
    err("class A { x = super() }");
    err("({ get a(x) {} })");
    err("({ set a() {} })");
    err("({ set a(...x) {} })");
    ok("({ set a([x] = []) {} })");
    err("class let {}");
    err("class A extends B { m() { super() } }");
    ok("class A extends B { constructor() { () => super() } }");
    err("new.target");
    ok("function f() { new.target; () => new.target }");
    ok("class A { get\n*b() {} }");
    ok("class A { static\nm() {} }");
    ok("class A { x\ny }");
    ok("class A { static async *m() {} 'a' = 1; [b] = 2; 1n() {} }");
    err("class A { async constructor() {} }");
    err("class A { *constructor() {} }");
}

#[test]
fn modules() {
    ok_module("import a, * as b from 'c'; import {d, e as f, 'g h' as i} from 'j'; import 'k'; export {a, f as 'z'}; export * from 'l'; export * as m from 'n'; export default 1;");
    ok_module("export var v = 1; export let w = 2; export const x = 3; export function f() {} export class C {} export async function g() {}");
    ok_module("export default function () {} ");
    ok_module("export default class {}");
    ok_module("import j from './a.json' with { type: 'json' };");
    err_module("import j from './a.json' with { type: 'json', type: 'json' };");
    err_module("export {a}");
    err_module("export default 1; export default 2;");
    err_module("export {a as b, c as b}; var a, c;");
    err_module("export {'a'}");
    err_module("import {'a'} from 'b'");
    err_module("export {if}");
    ok_module("export {if} from 'a'");
    err_module("export {a as '\\uD800'}; var a;");
    ok_module("await 1; for await (x of y) ;");
    err_module("<!-- x");
    err_module("with (a) b");
    ok_module("import.meta.url");
    err("import.meta");
    err("import a from 'b'");
    ok("import('a'); import('a', { with: {} });");
    err("new import('a')");
    err_module("function f() { import a from 'b' }");
    err_module("{ export var a; }");
}

#[test]
fn using_declarations() {
    ok("{ using a = b; }");
    ok("async function f() { await using a = b; for (await using x of y) ; }");
    err("using a = b;");
    ok_module("using a = b;");
    ok("{ using [a] = b; }"); // `using[a] = b`, a member assignment
    err("{ using {a} = b; }");
    err("{ using a; }");
    ok("{ using \n a = b }");
    ok("using\na = b");
    err("switch (x) { case 1: using a = b; }");
    err("{ for (using x in y) ; }");
    ok("{ for (using x of y) ; }");
    ok("for (using of []) ;");
    err_module("export using a = b;");
}

#[test]
fn annex_b() {
    ok("<!-- html comment\nx = 1;\n--> but here");
    err("x = 1; --> mid-line is `--` and `>`");
    ok("x = 1; /* a\n */ --> comment");
    ok("--> at start");
    err_module("x\n--> y");
    ok("f() = 1");
    err_strict("f() = 1");
    err("f() &&= 1");
    ok("for (f() in x) ;");
    let no_b = ParseOptions { annex_b: false, ..Default::default() };
    assert!(parse_script("if (1) function f() {}", &no_b).is_err());
    assert!(parse_script("<!-- x", &no_b).is_err());
    assert!(parse_script("try {} catch (e) { var e; }", &no_b).is_err());
}

#[test]
fn ast_shapes() {
    let p = ok("var {a, b: [c = 1, ...d], ...e} = f;");
    match &p.body[0].kind {
        StmtKind::Var(v) => {
            assert_eq!(v.kind, VarKind::Var);
            let mut names = Vec::new();
            v.decls[0].target.bound_names(&mut names);
            let names: Vec<&str> = names.iter().map(|i| &*i.name).collect();
            assert_eq!(names, ["a", "c", "d", "e"]);
        }
        k => panic!("{:?}", k),
    }
    let p = ok("a = b ? c : d, e");
    match &first_expr(&p).kind {
        ExprKind::Seq(v) => assert_eq!(v.len(), 2),
        k => panic!("{:?}", k),
    }
    let p = ok("a + b * c ** d ** e");
    match &first_expr(&p).kind {
        ExprKind::Binary { op: BinaryOp::Add, right, .. } => match &right.kind {
            ExprKind::Binary { op: BinaryOp::Mul, right, .. } => match &right.kind {
                ExprKind::Binary { op: BinaryOp::Exp, right, .. } => {
                    assert!(matches!(right.kind, ExprKind::Binary { op: BinaryOp::Exp, .. }))
                }
                k => panic!("{:?}", k),
            },
            k => panic!("{:?}", k),
        },
        k => panic!("{:?}", k),
    }
    let p = ok("async (a, ...b) => a");
    match &first_expr(&p).kind {
        ExprKind::Arrow(a) => {
            assert!(a.is_async);
            assert_eq!(a.params.items.len(), 1);
            assert!(a.params.rest.is_some());
        }
        k => panic!("{:?}", k),
    }
    let p = ok("a?.b.c()");
    assert!(matches!(first_expr(&p).kind, ExprKind::OptionalChain(_)));
    assert_eq!(phai_javascript::number_to_string(1e21), "1e+21");
    assert_eq!(phai_javascript::number_to_string(123.456), "123.456");
    assert_eq!(phai_javascript::number_to_string(0.000001), "0.000001");
    assert_eq!(phai_javascript::number_to_string(1e-7), "1e-7");
}
