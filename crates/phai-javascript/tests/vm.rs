//! จ2: scripts run by the interpreter, checked by their completion values.

use phai_javascript::runtime::Agent;
use phai_javascript::runtime::Value;
use phai_javascript::vm::interp::ScriptError;

/// Runs `src` and gives its completion value as text (`String(v)`; thrown: "throw: ...").
fn run(src: &str) -> String {
    let mut a = Agent::new();
    run_in(&mut a, src)
}

fn run_in(a: &mut Agent, src: &str) -> String {
    match a.eval_script(src) {
        Ok(v) => show(a, v),
        Err(ScriptError::Thrown(v)) => {
            let text = match v {
                Value::Object(o) => {
                    let km = a.names.message;
                    let m = a.get_prop(o, km).unwrap_or(Value::Undefined);
                    let kn = a.names.name;
                    let n = a.get_prop(o, kn).unwrap_or(Value::Undefined);
                    format!("{}: {}", show(a, n), show(a, m))
                }
                v => show(a, v),
            };
            format!("throw: {text}")
        }
        Err(e) => format!("{e:?}"),
    }
}

fn show(a: &mut Agent, v: Value) -> String {
    match v {
        Value::Object(_) => "[object]".to_string(),
        Value::Symbol(_) => "[symbol]".to_string(),
        v => {
            let s = a.to_string(v).unwrap();
            a.heap.to_rust_string(s)
        }
    }
}

#[test]
fn arithmetic_and_strings() {
    assert_eq!(run("1 + 2 * 3"), "7");
    assert_eq!(run("'a' + 1 + 2"), "a12");
    assert_eq!(run("1 + 2 + 'a'"), "3a");
    assert_eq!(run("2 ** 10"), "1024");
    assert_eq!(run("7 % -3"), "1");
    assert_eq!(run("-1 >>> 28"), "15");
    assert_eq!(run("10n ** 20n"), "100000000000000000000");
    assert_eq!(run("1n + 1"), "throw: TypeError: Cannot mix BigInt and other types, use explicit conversions");
    assert_eq!(run("typeof 1 + typeof 'x' + typeof undefined + typeof null + typeof {}"), "numberstringundefinedobjectobject");
    assert_eq!(run("`a${1 + 1}b${'c'}`"), "a2bc");
    assert_eq!(run("'ไผ่'.length"), "3");
    assert_eq!(run("'ไผ่'[1]"), "ผ");
}

#[test]
fn variables_and_scopes() {
    assert_eq!(run("var x = 1; x = x + 1; x"), "2");
    assert_eq!(run("let x = 1; { let x = 2; } x"), "1");
    assert_eq!(run("const c = 1; c = 2"), "throw: TypeError: Assignment to constant variable 'c'");
    assert_eq!(run("{ x; let x = 1; }"), "throw: ReferenceError: Cannot access 'x' before initialization");
    assert_eq!(run("y"), "throw: ReferenceError: y is not defined");
    assert_eq!(run("z = 5; z"), "5");
    assert_eq!(run("'use strict'; w = 5"), "throw: ReferenceError: w is not defined");
    assert_eq!(run("typeof nothing"), "undefined");
    assert_eq!(run("var g = 3; globalThis.g"), "3");
    assert_eq!(run("let l = 3; globalThis.l"), "undefined");
    assert_eq!(run("undefined = 1; NaN = 2; typeof undefined + (NaN !== NaN)"), "undefinedtrue");
    assert_eq!(run("'use strict'; undefined = 1"), "throw: TypeError: Cannot assign to read only property 'undefined'");
    assert_eq!(run("let undefined = 1"), "throw: SyntaxError: Identifier 'undefined' has already been declared");
}

#[test]
fn control_flow() {
    assert_eq!(run("var s = 0; for (var i = 0; i < 10; i++) s += i; s"), "45");
    assert_eq!(run("var s = 0, i = 0; while (true) { if (++i > 5) break; if (i == 2) continue; s += i; } s"), "13");
    assert_eq!(run("var n = 0; do { n++ } while (n < 3); n"), "3");
    assert_eq!(run("outer: for (var i = 0; i < 3; i++) { for (var j = 0; j < 3; j++) { if (j == 1) continue outer; if (i == 2) break outer; } } i + ':' + j"), "2:0");
    assert_eq!(run("function f(x) { switch (x) { case 1: return 'one'; case 2: case 3: return 'few'; default: return 'many'; } } f(1) + f(3) + f(9)"), "onefewmany");
    assert_eq!(run("var r = ''; switch (2) { case 1: r += 'a'; default: r += 'd'; case 2: r += 'b'; case 3: r += 'c'; break; case 4: r += 'e' } r"), "bc");
    assert_eq!(run("var r = ''; switch (5) { case 1: r += 'a'; default: r += 'd'; case 2: r += 'b'; break; } r"), "db");
    assert_eq!(run("1; if (false) 2;"), "undefined");
    assert_eq!(run("var k = []; var o = {a: 1, b: 2}; for (var p in o) k[k.length] = p; k.length + k[0] + k[1]"), "2ab");
    assert_eq!(run("var c = 0; for (var p in null) c++; c"), "0");
}

#[test]
fn functions_and_closures() {
    assert_eq!(run("function add(a, b) { return a + b } add(2, 3)"), "5");
    assert_eq!(run("function counter() { var n = 0; return function () { return ++n } } var c = counter(); c(); c(); c()"), "3");
    assert_eq!(run("var fs = []; for (let i = 0; i < 3; i++) fs[i] = () => i; fs[0]() + fs[1]() + fs[2]()"), "3");
    assert_eq!(run("function fact(n) { return n <= 1 ? 1 : n * fact(n - 1) } fact(10)"), "3628800");
    assert_eq!(run("hoisted(); function hoisted() { return 1 }"), "1");
    assert_eq!(run("var f = function g() { return typeof g }; f()"), "function");
    assert_eq!(run("var f = function () {}; f.name"), "f");
    assert_eq!(run("var o = { m() { return this.v }, v: 7 }; o.m()"), "7");
    assert_eq!(run("function f(a, b = a + 1, ...r) { return a + b + r.length } f(1) + ':' + f(1, 5, 0, 0)"), "3:8");
    assert_eq!(run("function f() { return arguments.length } f(1, 2, 3)"), "3");
    assert_eq!(run("function P(x) { this.x = x } var p = new P(4); p.x"), "4");
    assert_eq!(run("function P() {} new P() instanceof P"), "true");
    assert_eq!(run("function f() { return f() } f()"), "throw: RangeError: Maximum call stack size exceeded");
    assert_eq!(run("var o = { get x() { return 9 } }; o.x"), "9");
    assert_eq!(run("var a = 1; var o = { a, ['b' + 1]: 2 }; o.a + o.b1"), "3");
    assert_eq!(run("var o = null; o?.x"), "undefined");
    assert_eq!(run("var o = { f() { return 1 } }; o.f?.() + (o.g?.() === undefined)"), "2");
}

#[test]
fn exceptions_and_finally() {
    assert_eq!(run("try { throw 1 } catch (e) { e + 1 }"), "2");
    assert_eq!(run("var r = ''; try { r += 'a'; } finally { r += 'b'; } r"), "ab");
    assert_eq!(run("function f() { try { return 1 } finally { g = 2 } } f() + g"), "3");
    assert_eq!(run("function f() { try { return 1 } finally { return 2 } } f()"), "2");
    assert_eq!(run("var r = ''; for (var i = 0; i < 3; i++) { try { if (i == 1) break; r += i } finally { r += 'f' } } r"), "0ff");
    assert_eq!(run("var r = ''; a: { try { try { break a; } finally { r += '1' } } finally { r += '2' } } r"), "12");
    assert_eq!(run("function f() { try { try { return 'x' } finally { r = 1 } } finally { r += 1 } } var r; f() + r"), "x2");
    assert_eq!(run("try { null.x } catch (e) { typeof e }"), "object");
    assert_eq!(run("try { try { throw 1 } finally { t = 1 } } catch (e) { e + t }"), "2");
    assert_eq!(run("function thrower() { throw 'deep' } function mid() { return thrower() } try { mid() } catch (e) { e }"), "deep");
}

#[test]
fn objects_and_arrays() {
    assert_eq!(run("var a = [1, , 3]; a.length + ':' + a[2]"), "3:3");
    assert_eq!(run("var o = {}; o.x = 1; delete o.x; 'x' in o"), "false");
    assert_eq!(run("var o = {__proto__: {p: 1}}; o.p"), "1");
    assert_eq!(run("var o = {a: 1}; var c = {...o, b: 2}; c.a + c.b"), "3");
    assert_eq!(run("var o = {n: 1}; o.n++; ++o.n; o['n'] += 10; o.n"), "13");
    assert_eq!(run("var o = {n: 1}; var old = o.n++; old + ':' + o.n"), "1:2");
    assert_eq!(run("var x; x ??= 4; x ||= 5; x &&= 6; x"), "6");
}

#[test]
fn a_long_loop_collects() {
    // Many objects made and dropped: the collector keeps the heap small.
    let mut a = Agent::new();
    let r = run_in(&mut a, "var keep; for (var i = 0; i < 200000; i++) { keep = {i: i, s: 'x' + i} } keep.i");
    assert_eq!(r, "199999");
    assert!(a.heap.stats.collections > 0, "no collection ran");
    assert!(a.heap.cell_count() < 200_000, "the heap kept {} cells", a.heap.cell_count());
}

#[test]
fn step_budget_stops_endless_loops() {
    let mut a = Agent::new();
    a.vm.step_budget = Some(10_000);
    let r = run_in(&mut a, "while (true) { try { } catch (e) { } }");
    assert!(r.contains("ran out of steps"), "{r}");
    // And a catch does not keep it running.
    a.vm.step_budget = Some(10_000);
    let r = run_in(&mut a, "for (;;) { try { for (;;) {} } catch (e) { } }");
    assert!(r.contains("ran out of steps"), "{r}");
}

#[test]
fn destructuring_spread_and_for_of() {
    assert_eq!(run("var [a, , b = 5, ...r] = [1, 2, undefined, 4, 5]; a + ':' + b + ':' + r.length + r[1]"), "1:5:25");
    assert_eq!(run("let {x, y: {z = 3} = {}, ...rest} = {x: 1, q: 2, w: 3}; x + ':' + z + ':' + Object.keys(rest).join()"), "1:3:q,w");
    assert_eq!(run("var a, b; [a, b] = [b = 1, 2]; a + b"), "3");
    assert_eq!(run("var o = {}; ({a: o.p, b: o['q'] = 9} = {a: 1}); o.p + o.q"), "10");
    assert_eq!(run("function f([a, b], {c}) { return a + b + c } f([1, 2], {c: 3})"), "6");
    assert_eq!(run("var s = 0; for (const [k, v] of [[1, 2], [3, 4]]) s += k * v; s"), "14");
    assert_eq!(run("var r = ''; for (var ch of 'ไผ่😀') r += ch + '|'; r"), "ไ|ผ|่|😀|");
    assert_eq!(run("Math = 0; function f(...a) { return a.length } f(...[1, 2], 3, ...'ab')"), "5");
    assert_eq!(run("[...'abc', ...[1]].join('')"), "abc1");
    assert_eq!(run("var {a} = null"), "throw: TypeError: Cannot destructure undefined or null");
    assert_eq!(run("var [a] = 1"), "throw: TypeError: object is not iterable");
    assert_eq!(run("function f() { return [...arguments].length } f(1, 2)"), "2");
    // Closing: a break, a return, and a throw out of the loop all call return() once.
    let it = "var closed = 0; var it = { [Symbol.iterator]() { var n = 0; return { next() { return {value: n++, done: false} }, return() { closed++; return {} } } } };";
    assert_eq!(run(&format!("{it} for (var x of it) {{ if (x == 2) break; }} closed")), "1");
    assert_eq!(run(&format!("{it} function f() {{ for (var x of it) return x; }} f() + closed")), "1");
    assert_eq!(run(&format!("{it} try {{ for (var x of it) throw 1; }} catch (e) {{}} closed")), "1");
    assert_eq!(run(&format!("{it} var [a, b] = it; a + b + closed")), "2");
    assert_eq!(run(&format!("{it} outer: for (var y of [1]) {{ for (var x of it) {{ try {{ continue outer; }} finally {{ }} }} }} closed")), "1");
}

#[test]
fn classes() {
    assert_eq!(run("class A { constructor(x) { this.x = x } get double() { return this.x * 2 } static make() { return new A(3) } } A.make().double"), "6");
    assert_eq!(run("class A { m() { return 'a' } } class B extends A { m() { return super.m() + 'b' } } new B().m()"), "ab");
    assert_eq!(run("class A { constructor(v) { this.v = v } } class B extends A { constructor() { super(5); this.w = this.v + 1 } } var b = new B(); '' + b.v + b.w + (b instanceof A)"), "56true");
    assert_eq!(run("class A { constructor(...a) { this.n = a.length } } class B extends A {} new B(1, 2, 3).n"), "3");
    assert_eq!(run("class B extends Object { constructor() { this.x = 1 } } new B()"), "throw: ReferenceError: Must call super constructor before accessing 'this'");
    assert_eq!(run("class A {} A()"), "throw: TypeError: Class constructor cannot be invoked without 'new'");
    assert_eq!(run("class A { x = 1; y = this.x + 1; static s = 'S'; static { this.t = this.s + 'T' } } var a = new A(); a.x + a.y + A.s + A.t"), "3SST");
    assert_eq!(run("class A { ['m' + 1]() { return 1 } } new A().m1()"), "1");
    assert_eq!(run("class A { m() {} } Object.keys(A.prototype).length + ':' + A.prototype.m.name + ':' + A.name"), "0:m:A");
    assert_eq!(run("var C = class {}; C.name"), "C");
    assert_eq!(run("class A { static x = () => this } A.x() === A"), "true");
    assert_eq!(run("class A { constructor() { return {o: 1} } } new A().o"), "1");
    assert_eq!(run("class A extends null {} typeof A"), "function");
    assert_eq!(run("class A { f = function () {} ; ['g'] = () => 1 } var a = new A(); a.f.name + a.g.name"), "fg");
    assert_eq!(run("var o = { m() { return super.toString === Object.prototype.toString } }; o.m()"), "true");
}

#[test]
fn private_names() {
    assert_eq!(run("class A { #x = 1; get x() { return this.#x } inc() { this.#x++; this.#x += 10; return this.#x } } var a = new A(); a.inc() + ':' + a.x"), "12:12");
    assert_eq!(run("class A { #m() { return 'm' } call() { return this.#m() + this.#m.name } } new A().call()"), "m#m");
    assert_eq!(run("class A { get #g() { return 7 } set #g(v) { this.s = v } t() { this.#g = 3; return this.#g + this.s } } new A().t()"), "10");
    assert_eq!(run("class A { static #s = 5; static #sm() { return A.#s } static t() { return A.#sm() } } A.t()"), "5");
    assert_eq!(run("class A { #x; static has(o) { return #x in o } } A.has(new A()) + ':' + A.has({})"), "true:false");
    assert_eq!(run("class A { #x = 1; static get(o) { return o.#x } } A.get({})"), "throw: TypeError: Cannot read private member #x from an object whose class did not declare it");
    assert_eq!(run("class A { #m() {} t() { this.#m = 1 } } new A().t()"), "throw: TypeError: Private method #m is not writable");
    // Each evaluation of a class makes new names.
    assert_eq!(run("function mk() { return class { #x = 1; static get(o) { return o.#x } } } var C1 = mk(), C2 = mk(); try { C1.get(new C2()) } catch (e) { e instanceof TypeError }"), "true");
    // A constructor returning an object already stamped: the second add throws.
    assert_eq!(run("class B { constructor(o) { return o } } class S extends B { #x = 1 } var o = {}; new S(o); try { new S(o); 'no' } catch (e) { e instanceof TypeError }"), "true");
    // Not properties: no key, no `with` capture.
    assert_eq!(run("var r; with ({ '#x': 9 }) { class A { #x = 1; t() { return this.#x } } r = Object.getOwnPropertyNames(new A()).length + ':' + new A().t() } r"), "0:1");
    assert_eq!(run("class A { m() { return 1 } } class B extends A { m() { var s = super.m; return s.call(this) } } new B().m()"), "1");
    assert_eq!(run("var o = { x: 1, m() { super.x += 1; return this.x } }; Object.setPrototypeOf(o, { x: 10 }); o.m()"), "11");
}

#[test]
fn eval_direct_and_indirect() {
    assert_eq!(run("eval('1 + 2')"), "3");
    assert_eq!(run("eval(5)"), "5");
    assert_eq!(run("function f() { var x = 1; eval('var y = x + 1'); return y } f()"), "2");
    assert_eq!(run("function f() { 'use strict'; eval('var y = 1'); return typeof y } f()"), "undefined");
    assert_eq!(run("var x = 'g'; function f() { var x = 'l'; return [eval('x'), (0, eval)('x')].join() } f()"), "l,g");
    assert_eq!(run("eval('let z = 1'); typeof z"), "undefined");
    assert_eq!(run("eval('var w = 1'); delete w"), "true");
    assert_eq!(run("eval('if (1) { 7 } else { 8 }')"), "7");
    assert_eq!(run("function f() { let a = 1; { eval('var a = 2') } } f()"), "throw: SyntaxError: Identifier 'a' has already been declared");
    assert_eq!(run("eval('new.target')"), "throw: SyntaxError: 'new.target' is only allowed in functions");
    assert_eq!(run("function f() { return eval('new.target') } new f() !== undefined"), "true");
    assert_eq!(run("class A { #x = 4; g() { return eval('this.#x') } } new A().g()"), "4");
    assert_eq!(run("class A { x = eval('arguments') }; new A()").starts_with("throw: SyntaxError"), true);
    assert_eq!(run("function f(a) { return eval('arguments[0]') } f(9)"), "9");
    assert_eq!(run("eval('function q() { return 3 }'); q()"), "3");
    // Something the engine cannot do yet stops the run as Unsupported (source phase imports,
    // a proposal).
    let r = run("eval('(class { m() { return import.source(\"x\") } })')");
    assert!(r.starts_with("Unsupported"), "{r}");
}

#[test]
fn function_bind_and_math() {
    assert_eq!(run("Function('a', 'b', 'return a + b')(2, 3)"), "5");
    assert_eq!(run("new Function('return this')() === globalThis"), "true");
    assert_eq!(run("Function('/*', '*/){')").starts_with("throw: SyntaxError"), true);
    assert_eq!(run("Function('}); (function(){')").starts_with("throw: SyntaxError"), true);
    assert_eq!(run("Function('a){ return 1 }; (function(', '')").starts_with("throw: SyntaxError"), true);
    assert_eq!(run("function f(a, b, c) { return [this.x, a, b, c].join() } var g = f.bind({x: 1}, 2); g(3, 4) + ':' + g.length + ':' + g.name"), "1,2,3,4:2:bound f");
    assert_eq!(run("function P(a, b) { this.s = a + b } var B = P.bind(null, 1); var o = new B(2); o.s + ':' + (o instanceof P) + ':' + (o instanceof B)"), "3:true:true");
    assert_eq!(run("var f = function () { 'use strict'; return this }; var g = f; for (var i = 0; i < 5000; i++) g = g.bind(i); g()"), "0");
    assert_eq!(run("[Math.max(), Math.min(), Math.max(1, NaN, 3), Object.is(Math.max(-0, 0), 0), Object.is(Math.min(0, -0), -0)].join()"), "-Infinity,Infinity,NaN,true,true");
    assert_eq!(run("[Math.round(2.5), Math.round(-2.5), Object.is(Math.round(-0.2), -0), Math.round(0.49999999999999994)].join()"), "3,-2,true,0");
    assert_eq!(run("[Math.hypot(3, 4), Math.hypot(NaN, Infinity), Math.clz32(1), Math.imul(0xffffffff, 5), Math.sign(-3)].join()"), "5,Infinity,31,-5,-1");
    assert_eq!(run("var r = Math.random(); r >= 0 && r < 1"), "true");
    assert_eq!(run("Math.pow(1, Infinity)"), "NaN");
}

#[test]
fn numbers_booleans_and_wrappers() {
    assert_eq!(run("[Number('  12  '), Number(''), Number('0x10'), Number(), new Number(5) + 1, typeof new Number(5)].join()"), "12,0,16,0,6,object");
    assert_eq!(run("[(255).toString(16), (-255).toString(2), (0.5).toString(2), (3).toString()].join()"), "ff,-11111111,0.1,3");
    assert_eq!(run("[parseInt('  0x1F'), parseInt('12px'), parseInt('-0'), Object.is(parseInt('-0'), -0), parseInt('z', 37), parseInt('11', 2)].join()"), "31,12,0,true,NaN,3");
    assert_eq!(run("[parseFloat('3.14abc'), parseFloat('.5'), parseFloat('-Infinityx'), parseFloat('1e'), parseFloat('e1')].join()"), "3.14,0.5,-Infinity,1,NaN");
    assert_eq!(run("[isNaN('x'), isFinite('5'), Number.isNaN('x'), Number.isInteger(5.0), Number.isSafeInteger(2 ** 53)].join()"), "true,true,false,true,false");
    assert_eq!(run("Number.parseInt === parseInt"), "true");
    assert_eq!(run("[Boolean(''), new Boolean(false) ? 'obj' : 'no', Boolean.prototype.valueOf.call(new Boolean(true))].join()"), "false,obj,true");
    assert_eq!(run("var s = new String('ab'); [s.length, s[0], s[1], s[2], Object.keys(s).join(''), typeof s, s + 'c'].join()"), "2,a,b,,01,object,abc");
    assert_eq!(run("var s = new String('ab'); s[0] = 'z'; s[5] = 'q'; Object.getOwnPropertyNames(s).join()"), "0,1,5,length");
    assert_eq!(run("'use strict'; var s = new String('ab'); try { s[0] = 'z'; 'no' } catch (e) { e instanceof TypeError }"), "true");
    assert_eq!(run("Object.prototype.toString.call(new Number(1)) + Object.prototype.toString.call(true)"), "[object Number][object Boolean]");
    assert_eq!(run("var f = function () { return typeof this }; f.call(5)"), "object");
    assert_eq!(run("Object(Symbol.iterator).valueOf() === Symbol.iterator"), "true");
}

#[test]
fn generators() {
    assert_eq!(run("function* g() { yield 1; yield 2; return 3 } var it = g(); [it.next().value, it.next().value, (function (r) { return r.value + '/' + r.done })(it.next()), it.next().done].join()"), "1,2,3/true,true");
    assert_eq!(run("function* g() { var x = yield 1; yield x * 2 } var it = g(); it.next(); it.next(21).value"), "42");
    assert_eq!(run("function* g() { yield* [1, 2]; yield* (function* () { var r = yield 3; return r })(); } var o = []; for (var v of g()) o.push(v); o.join()"), "1,2,3");
    assert_eq!(run("var log = []; function* g() { try { yield 1; yield 2 } finally { log.push('f') } } var it = g(); it.next(); var r = it.return(9); log.join() + ':' + r.value + ':' + r.done + ':' + it.next().done"), "f:9:true:true");
    assert_eq!(run("function* g() { try { yield 1 } catch (e) { yield 'caught ' + e } } var it = g(); it.next(); it.throw('x').value"), "caught x");
    assert_eq!(run("function* g() { yield 1 } var it = g(); try { it.throw(new Error('early')) } catch (e) { e.message + ':' + it.next().done }"), "early:true");
    assert_eq!(run("function* g() { it.next() } var it = g(); try { it.next() } catch (e) { e instanceof TypeError }"), "true");
    assert_eq!(run("function* g(a, b = a + 1) { yield a + b } g(1).next().value"), "3");
    assert_eq!(run("function* g() {} var it = g(); [Object.getPrototypeOf(it) === g.prototype, it[Symbol.iterator]() === it, typeof g.prototype.next, Object.prototype.toString.call(it)].join()"), "true,true,function,[object Generator]");
    assert_eq!(run("function* g() {} try { new g() } catch (e) { e instanceof TypeError }"), "true");
    assert_eq!(run("var [a, b, ...c] = (function* () { yield 1; yield 2; yield 3; yield 4 })(); a + b + c.join()"), "33,4");
    // A long-running generator collected while suspended keeps its frame alive.
    assert_eq!(run("function* g() { var o = { n: 0 }; while (true) { o.n++; yield o.n } } var it = g(); var s = 0; for (var i = 0; i < 20000; i++) { s = it.next().value; [1, 2, 3] } s"), "20000");
    // yield* forwards return and throw to the inner iterator.
    assert_eq!(run("var log = []; var inner = { [Symbol.iterator]() { return this }, next() { return { value: 1, done: false } }, return(v) { log.push('r' + v); return { value: v, done: true } } }; function* g() { yield* inner } var it = g(); it.next(); it.return(5).value + ':' + log.join()"), "5:r5");
}

#[test]
fn promises_and_async() {
    assert_eq!(run("var log = []; Promise.resolve(1).then(v => log.push('a' + v)); log.push('sync'); var r; Promise.resolve().then(() => { r = log.join() }); 0; "), "0");
    assert_eq!(run("var out = ''; Promise.resolve(1).then(v => { out += v; return v + 1 }).then(v => { out += v }); out"), "");
    // Jobs run after the script: a second script sees their effects.
    let mut agent = phai_javascript::runtime::Agent::new();
    agent.eval_script("var out = []; async function f(x) { out.push('in'); var y = await x; out.push('got ' + y); return y * 2 } var p = f(Promise.resolve(21)); out.push('after call'); p.then(v => out.push('done ' + v));").unwrap();
    let v = agent.eval_script("out.join()").unwrap();
    assert_eq!(show(&mut agent, v), "in,after call,got 21,done 42");
    agent.eval_script("var e2; (async () => { throw new Error('boom') })().catch(e => { e2 = e.message });").unwrap();
    let v = agent.eval_script("e2").unwrap();
    assert_eq!(show(&mut agent, v), "boom");
    agent.eval_script("var t = []; async function g() { try { await Promise.reject('r') } catch (e) { t.push('c ' + e) } finally { t.push('f') } return 'end' } g().then(v => t.push(v));").unwrap();
    let v = agent.eval_script("t.join()").unwrap();
    assert_eq!(show(&mut agent, v), "c r,f,end");
    agent.eval_script("var order = []; Promise.resolve().then(() => order.push(1)); (async () => { order.push(0); await null; order.push(2) })(); Promise.resolve().then(() => order.push(3));").unwrap();
    let v = agent.eval_script("order.join()").unwrap();
    assert_eq!(show(&mut agent, v), "0,1,2,3");
    agent.eval_script("var th; new Promise((res, rej) => { res({ then(r) { r('thenable') } }) }).then(v => th = v);").unwrap();
    let v = agent.eval_script("th").unwrap();
    assert_eq!(show(&mut agent, v), "thenable");
    assert_eq!(run("try { Promise() } catch (e) { e instanceof TypeError }"), "true");
    assert_eq!(run("var p = Promise.resolve(); [Promise.resolve(p) === p, Object.prototype.toString.call(p), typeof (async function () {})().then].join()"), "true,[object Promise],function");
}

#[test]
fn promise_combinators() {
    let mut a = Agent::new();
    a.eval_script("var r = {}; Promise.all([1, Promise.resolve(2), { then(f) { f(3) } }]).then(v => r.all = v.join()); Promise.allSettled([1, Promise.reject('x')]).then(v => r.settled = v.map(o => o.status + ':' + (o.value || o.reason)).join()); Promise.any([Promise.reject(1), Promise.reject(2)]).catch(e => r.any = e.constructor.name + ':' + e.errors.join()); Promise.race([new Promise(() => {}), Promise.resolve('fast')]).then(v => r.race = v); Promise.resolve(5).finally(() => 'ignored').then(v => r.fin = v); Promise.reject('e').finally(() => {}).catch(e => r.fin2 = e); var w = Promise.withResolvers(); w.promise.then(v => r.w = v); w.resolve('wr'); Promise.all([]).then(v => r.empty = v.length);").unwrap();
    let v = a.eval_script("[r.all, r.settled, r.any, r.race, r.fin, r.fin2, r.w, r.empty].join('|')").unwrap();
    assert_eq!(show(&mut a, v), "1,2,3|fulfilled:1,rejected:x|AggregateError:1,2|fast|5|e|wr|0");
}

#[test]
fn async_function_prototype() {
    assert_eq!(run("var AF = Object.getPrototypeOf(async function () {}); [AF !== Function.prototype, Object.getPrototypeOf(AF) === Function.prototype, AF[Symbol.toStringTag], (async () => {}).hasOwnProperty('prototype')].join()"), "true,true,AsyncFunction,false");
}

#[test]
fn async_generators() {
    let mut a = Agent::new();
    a.eval_script("var log = []; async function* g(x) { log.push('start ' + x); var y = yield 1; log.push('got ' + y); yield await Promise.resolve(2); try { yield 3 } finally { log.push('fin') } return 'r'; } var it = g('a'); log.push(typeof it.next); it.next().then(r => log.push(r.value + ':' + r.done)); it.next('Y').then(r => log.push(r.value + ':' + r.done)); it.next().then(r => log.push(r.value + ':' + r.done)); it.return('early').then(r => log.push(r.value + ':' + r.done)); it.next().then(r => log.push(r.value + ':' + r.done));").unwrap();
    let v = a.eval_script("log.join()").unwrap();
    assert_eq!(show(&mut a, v), "function,start a,got Y,1:false,2:false,3:false,fin,early:true,undefined:true");
    a.eval_script("var t = []; async function* h() { throw new Error('bad') } var i2 = h(); i2.next().catch(e => t.push(e.message)); i2.next().then(r => t.push(r.done)); var i3 = h(); i3.throw('x').catch(e => t.push('thrown ' + e)); var i4 = h(); i4.return(Promise.resolve('rv')).then(r => t.push(r.value + ':' + r.done));").unwrap();
    let v = a.eval_script("t.join()").unwrap();
    assert_eq!(show(&mut a, v), "bad,true,thrown x,rv:true");
    assert_eq!(run("async function* f() {} var AGF = Object.getPrototypeOf(f); var AGP = Object.getPrototypeOf(f.prototype); [AGF[Symbol.toStringTag], AGP[Symbol.toStringTag], AGF.prototype === AGP, typeof Object.getPrototypeOf(AGP)[Symbol.asyncIterator], f().toString()].join()"), "AsyncGeneratorFunction,AsyncGenerator,true,function,[object AsyncGenerator]");
}

#[test]
fn dynamic_function_kinds() {
    assert_eq!(run("var GF = Object.getPrototypeOf(function* () {}).constructor; var g = new GF('a', 'yield a; yield a * 2'); var it = g(3); [GF.name, GF === Function, Object.getPrototypeOf(GF) === Function, it.next().value, it.next().value, Object.getPrototypeOf(g) === GF.prototype].join()"), "GeneratorFunction,false,true,3,6,true");
    let mut a = Agent::new();
    a.eval_script("var AF = (async () => {}).constructor; var out; AF('x', 'return await x + 1')(41).then(v => out = v); var AGF = Object.getPrototypeOf(async function* () {}).constructor; var g2 = AGF('yield 7'); g2().next().then(r => out += ',' + r.value + ',' + AF.name + ',' + AGF.name);").unwrap();
    let v = a.eval_script("out").unwrap();
    assert_eq!(show(&mut a, v), "42,7,AsyncFunction,AsyncGeneratorFunction");
    assert_eq!(run("try { Object.getPrototypeOf(function* () {}).constructor('yield', '') } catch (e) { e instanceof SyntaxError }"), "true");
}

#[test]
fn for_await_and_async_yield_star() {
    let mut a = Agent::new();
    a.eval_script("var log = []; async function* src() { try { yield 1; yield 2; yield 3 } finally { log.push('closed') } } (async () => { for await (const x of src()) { log.push(x); if (x == 2) break } for await (const y of [Promise.resolve('p'), 'q']) log.push(y); async function* outer() { var r = yield* src(); yield* ['s']; return r } for await (const z of outer()) log.push('z' + z); var it = outer(); await it.next(); var rr = await it.return('R'); log.push(rr.value + rr.done); })().then(() => log.push('end'), e => log.push('err ' + e));").unwrap();
    let v = a.eval_script("log.join()").unwrap();
    assert_eq!(show(&mut a, v), "1,2,closed,p,q,z1,z2,z3,closed,zs,closed,Rtrue,end");
    a.eval_script("var t = []; (async () => { try { for await (const x of { [Symbol.asyncIterator]() { return { next() { return Promise.reject('no') } } } }) {} } catch (e) { t.push('caught ' + e) } })();").unwrap();
    let v = a.eval_script("t.join()").unwrap();
    assert_eq!(show(&mut a, v), "caught no");
}

#[test]
fn tagged_templates() {
    assert_eq!(run("function tag(s, ...v) { return s.join('|') + '/' + s.raw.join('|') + '/' + v.join() } tag`a${1}b\\n${2}`"), "a|b\n|/a|b\\n|/1,2");
    assert_eq!(run("function id(s) { return s } function f() { return id`x` } var a = f(), b = f(); [a === b, a === id`x`, Object.isFrozen(a), Object.isFrozen(a.raw), Array.isArray(a), Object.getOwnPropertyDescriptor(a, 'raw').enumerable].join()"), "true,false,true,true,true,false");
    assert_eq!(run("var o = { n: 5, t(s, x) { return this.n + x } }; o.t`${2}`"), "7");
    assert_eq!(run("(s => s[0] === undefined && s.raw[0] === '\\\\unicode')`\\unicode`"), "true");
}

#[test]
fn eval_in_parameters() {
    assert_eq!(run("function f(p = eval('var arguments')) {} try { f(); 'no' } catch (e) { e.constructor.name }"), "SyntaxError");
    assert_eq!(run("function f(a, p = eval('var a = 2')) {} try { f(); 'no' } catch (e) { e.constructor.name }"), "SyntaxError");
    assert_eq!(run("var probe; function f(p = eval('var x = 1'), q = () => x) { var x; probe = q; return x } [f(), probe()].join()"), ",1");
    assert_eq!(run("function f(a = this) { return a } f.call(7) instanceof Number"), "true");
}

#[test]
fn async_parameter_errors_reject() {
    let mut a = Agent::new();
    a.eval_script("var r = []; async function f(p = eval('var arguments')) {} var pr = f(); r.push(pr instanceof Promise); pr.catch(e => r.push(e.constructor.name)); (async (x = (() => { throw 'arrow' })()) => {})().catch(e => r.push(e));").unwrap();
    let v = a.eval_script("r.join()").unwrap();
    assert_eq!(show(&mut a, v), "true,SyntaxError,arrow");
}

#[test]
fn reflect() {
    assert_eq!(run("var o = { a: 1 }; [Reflect.has(o, 'a'), Reflect.get(o, 'a'), Reflect.set(o, 'b', 2), o.b, Reflect.ownKeys(o).join(), Reflect.deleteProperty(o, 'a'), Reflect.getPrototypeOf(o) === Object.prototype, Reflect.defineProperty(Object.freeze({}), 'x', { value: 1 })].join()"), "true,1,true,2,a,b,true,true,false");
    assert_eq!(run("class A { constructor(x) { this.x = x; this.nt = new.target } } class B {} var b = Reflect.construct(A, [5], B); [b.x, b instanceof B, b.nt === B, Reflect.apply(Math.max, null, [1, 7, 3])].join()"), "5,true,true,7");
    assert_eq!(run("var g = { get v() { return this.w } }; Reflect.get(g, 'v', { w: 'recv' })"), "recv");
    assert_eq!(run("try { Reflect.apply(1) } catch (e) { e instanceof TypeError }"), "true");
}

#[test]
fn map_and_set() {
    assert_eq!(run("var m = new Map([[1, 'a'], ['k', 'b']]); m.set(NaN, 'n').set(-0, 'z'); [m.size, m.get(1), m.get('k'), m.get(NaN), m.get(0), m.has('x'), m.delete('k'), m.size, [...m.keys()].join()].join('|')"), "4|a|b|n|z|false|true|3|1,NaN,0");
    assert_eq!(run("var s = new Set('hello'); [s.size, [...s].join(''), s.has('l'), s.keys === s.values, Set.prototype[Symbol.iterator] === s.values].join()"), "4,helo,true,true,true");
    // An iterator sees what is added while it walks, and skips what is deleted.
    assert_eq!(run("var m = new Map([[1, 1], [2, 2], [3, 3]]); var seen = []; for (var [k] of m) { seen.push(k); if (k == 1) { m.delete(2); m.set(4, 4) } } seen.join()"), "1,3,4");
    // Used as a queue far past the compaction threshold, with an iterator held across it.
    assert_eq!(run("var q = new Map(); for (var i = 0; i < 10; i++) q.set(i, i); var it = q.keys(); it.next(); for (var i = 10; i < 5000; i++) { q.set(i, i); q.delete(i - 10) } var ks = [...q.keys()]; [q.size, it.next().value, ks[0] + ',' + ks[1]].join('|')"), "10|4990|4990,4991");
    assert_eq!(run("var s = new Set([1, 2]); var it = s.values(); s.clear(); s.add(9); [it.next().value, it.next().done].join()"), "9,true");
    assert_eq!(run("var out = []; new Map([['a', 1]]).forEach(function (v, k, m) { out.push(k + v + (m instanceof Map) + this.t) }, { t: '!' }); out[0]"), "a1true!");
    assert_eq!(run("[Object.prototype.toString.call(new Map().entries()), typeof Map.prototype[Symbol.iterator], Map[Symbol.species] === Map].join()"), "[object Map Iterator],function,true");
}

#[test]
fn parse_int_every_radix() {
    // Every radix from 2 to 36 (radix 3, 5, 36... once reached an unreachable!() in the lexer).
    assert_eq!(run("var out = []; for (var r = 2; r <= 36; r++) out.push(parseInt('10', r)); out.join()"), (2..=36).map(|r| r.to_string()).collect::<Vec<_>>().join(","));
    assert_eq!(run("[parseInt('zz', 36), parseInt('ZZ', 36), parseInt('3333', 4), parseInt('vv', 32), parseInt('121', 3)].join()"), "1295,1295,255,1023,16");
}

#[test]
fn native_temporaries_survive_collection() {
    // map's new array, Map's new map, a promise list: held only by Rust while a callback runs.
    let churn = "function churn() { var x; for (var j = 0; j < 3000; j++) x = { a: [j, j], b: 'k' + j }; return x }";
    assert_eq!(run(&format!("{churn} var r = [1, 2, 3, 4, 5, 6, 7, 8].map(function (v) {{ churn(); return {{ v: v }} }}); r.map(function (o) {{ return o.v }}).join()")), "1,2,3,4,5,6,7,8");
    assert_eq!(run(&format!("{churn} var m = new Map((function* () {{ for (var i = 0; i < 6; i++) {{ churn(); yield [i, {{ i: i }}] }} }})()); var s = 0; m.forEach(function (v) {{ s += v.i }}); s")), "15");
}

#[test]
fn array_methods() {
    let cases = [
        ("[1, 2, 3, 4].slice(1, -1).join()", "2,3"),
        ("var a = [1, 2, 3, 4, 5]; var r = a.splice(1, 2, 'x', 'y', 'z'); a.join() + '|' + r.join()", "1,x,y,z,4,5|2,3"),
        ("var a = [1, 2, 3]; a.splice(0, 2); a.join()", "3"),
        ("[3, 1, 10, 2].sort().join()", "1,10,2,3"),
        ("[3, 1, 10, 2].sort(function (a, b) { return a - b }).join()", "1,2,3,10"),
        ("var a = [, 'b', undefined, 'a']; a.sort(); [a.length, 1 in a, 2 in a, 3 in a, a[0], a[1]].join()", "4,true,true,false,a,b"),
        ("[5, 1, 4].toSorted().join() + [1, 2, 3].toReversed().join() + [1, 2, 3].with(-1, 9).join()", "1,4,53,2,11,2,9"),
        ("[1, [2, [3, [4]]]].flat(Infinity).join() + '|' + [1, 2].flatMap(function (x) { return [x, x * 2] }).join()", "1,2,3,4|1,2,2,4"),
        ("[1, 2, 3].reduce(function (a, b) { return a + b }) + [1, 2, 3].reduceRight(function (a, b) { return a + '' + b }, '')", "6321"),
        ("[1, 2, 3].filter(function (x) { return x & 1 }).join() + [1, 2].some(function (x) { return x > 1 }) + [1, 2].every(function (x) { return x > 1 })", "1,3truefalse"),
        ("[NaN].includes(NaN) + ',' + [NaN].indexOf(NaN) + ',' + [1, 2, 1].lastIndexOf(1) + ',' + [1, 2, 3].at(-1)", "true,-1,2,3"),
        ("[1, 2, 3].find(function (x) { return x > 1 }) + '' + [1, 2, 3].findLastIndex(function (x) { return x < 3 })", "21"),
        ("var a = [1, 2]; a.unshift(0); a.push(3); [a.shift(), a.pop(), a.join()].join('|')", "0|3|1,2"),
        ("[1, 2, 3, 4, 5].copyWithin(0, 3).join() + '|' + Array(3).fill(7).join()", "4,5,3,4,5|7,7,7"),
        ("[1].concat([2, [3]], 4).length + ',' + [1, 2, 3].reverse().join()", "4,3,2,1"),
        ("Array.from('abc').join() + Array.from({ length: 2 }, function (_, i) { return i * 2 }).join() + Array.of(7, 8).join()", "a,b,c0,27,8"),
        ("Array.from(new Set([1, 1, 2])).join() + ',' + Array.isArray([]) + ',' + Array.isArray({})", "1,2,true,false"),
        ("String([1, [2, 3]]) + '|' + [1, 2].toSpliced(1, 0, 'x').join()", "1,2,3|1,x,2"),
        ("class A extends Array {}; var a = new A(); a.push(1, 2); var m = a.map(function (x) { return x }); [m instanceof A, m.length, Array.prototype[Symbol.unscopables].flat].join()", "true,2,true"),
        ("try { new Array(-1) } catch (e) { e.name }", "RangeError"),
        ("try { [].reduce(function () {}) } catch (e) { e.name }", "TypeError"),
        ("try { [1, 2].sort(1) } catch (e) { e.name }", "TypeError"),
        ("try { [2, 1].sort(function () { throw 'boom' }) } catch (e) { e }", "boom"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn string_methods() {
    let cases = [
        ("'abcdef'.slice(1, -1) + '|' + 'abcdef'.substring(4, 1) + '|' + 'abcdef'.substr(-3, 2)", "bcde|bcd|de"),
        ("'a,b,,c'.split(',').length + '|' + 'abc'.split('').join('-') + '|' + 'a,b,c'.split(',', 2).join()", "4|a-b-c|a,b"),
        ("'aXbXc'.replace('X', '[$&]') + '|' + 'aXbXc'.replaceAll('X', function (m, p) { return p })", "a[X]bXc|a1b3c"),
        ("'abc'.replace('b', '$`$\\'$$') + '|' + 'abc'.replaceAll('', '-')", "aac$c|-a-b-c-"),
        ("'  hi \\n'.trim() + '|' + '  x'.trimStart() + '|' + 'x  '.trimEnd() + '|' + (String.prototype.trimLeft === String.prototype.trimStart)", "hi|x|x|true"),
        ("'abc'.padStart(6, '12') + '|' + 'abc'.padEnd(5) + '|' + 'ab'.repeat(3)", "121abc|abc  |ababab"),
        ("'Straße'.toUpperCase() + '|' + 'ΑΣ'.toLowerCase() + '|' + 'ไทย'.toUpperCase()", "STRASSE|ας|ไทย"),
        ("'abcabc'.indexOf('c', 3) + ',' + 'abcabc'.lastIndexOf('b') + ',' + 'abc'.includes('bc') + ',' + 'abc'.startsWith('b', 1) + ',' + 'abc'.endsWith('b', 2)", "5,4,true,true,true"),
        ("'\\uD83D\\uDE00'.codePointAt(0) + ',' + 'abc'.at(-1) + ',' + 'abc'.charCodeAt(1) + ',' + String.fromCodePoint(128512).length", "128512,c,98,2"),
        ("String.fromCharCode(65, 66) + String.raw`a\\n${1}b` + '\\uD800'.isWellFormed() + '\\uD800x'.toWellFormed().charCodeAt(0)", "ABa\\n1bfalse65533"),
        ("'x'.anchor('a\"b') + 'y'.bold()", "<a name=\"a&quot;b\">x</a><b>y</b>"),
        ("var big = 'a'.repeat(5000) + 'b'; var hay = big.repeat(40); hay.indexOf(big + 'a'.repeat(10)) + ',' + hay.lastIndexOf(big)", "0,195039"),
        ("try { 'x'.repeat(-1) } catch (e) { e.name }", "RangeError"),
        ("try { 'x'.repeat(2 ** 10).padEnd(2 ** 31) } catch (e) { e.name }", "RangeError"),
        ("try { 'abc'.startsWith({ [Symbol.match]: true }) } catch (e) { e.name }", "TypeError"),
        ("try { String.prototype.trim.call(null) } catch (e) { e.name }", "TypeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn json_parse_and_stringify() {
    let cases = [
        (r#"JSON.stringify({ a: [1, 'x', null, true, undefined, function () {}], b: { c: NaN }, d: undefined })"#, r#"{"a":[1,"x",null,true,null,null],"b":{"c":null}}"#),
        (r#"JSON.stringify({ a: 1, b: [2] }, null, 2)"#, "{\n  \"a\": 1,\n  \"b\": [\n    2\n  ]\n}"),
        (r#"JSON.stringify({ a: 1, b: 2, c: 3 }, ['c', 'a'])"#, r#"{"c":3,"a":1}"#),
        (r#"JSON.stringify({ a: 1, b: 'x' }, function (k, v) { return typeof v === 'number' ? v * 2 : v })"#, r#"{"a":2,"b":"x"}"#),
        (r#"JSON.stringify({ toJSON: function (k) { return 'k=' + k } }) + JSON.stringify(new String('s')) + JSON.stringify(' \ud800')"#, r#""k=""s"" \ud800""#),
        (r#"var o = JSON.parse('{"a":[1,2.5e1,-0,{"b":"\\u0041\\n"}],"__proto__":3}'); [o.a[1], 1 / o.a[2], o.a[3].b, Object.keys(o).join()].join('|')"#, "25|-Infinity|A\n|a,__proto__"),
        (r#"JSON.parse('[1,[2,3]]', function (k, v) { return typeof v === 'number' ? v + 1 : v }).join()"#, "2,3,4"),
        (r#"JSON.parse('{"a":1,"b":2}', function (k, v) { return k === 'a' ? undefined : v }).hasOwnProperty('a')"#, "false"),
        (r#"var d = 200000; JSON.parse('['.repeat(d) + ']'.repeat(d)).length"#, "1"),
        (r#"try { var a = []; a[0] = a; JSON.stringify(a) } catch (e) { e.name }"#, "TypeError"),
        (r#"var r = []; for (var t of ['{', '[1,]', '01', '"\t"', '1 2', "'a'", '{"a" 1}', 'nul']) { try { JSON.parse(t); r.push('ok') } catch (e) { r.push(e.name) } } r.join()"#, "SyntaxError,SyntaxError,SyntaxError,SyntaxError,SyntaxError,SyntaxError,SyntaxError,SyntaxError"),
        (r#"Object.prototype.toString.call(JSON)"#, "[object JSON]"),
        (r#"var d = 200000, deep = JSON.parse('['.repeat(d) + ']'.repeat(d)); try { JSON.stringify(deep) } catch (e) { e.name }"#, "RangeError"),
        (r#"var d = 200000; try { JSON.parse('['.repeat(d) + ']'.repeat(d), function (k, v) { return v }) } catch (e) { e.name }"#, "RangeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn proxies() {
    let cases = [
        ("var log = []; var p = new Proxy({ a: 1 }, { get: function (t, k, r) { log.push(String(k)); return k in t ? t[k] : 42 } }); [p.a, p.b, log.join()].join('|')", "1|42|a,b"),
        ("var t = {}; var p = new Proxy(t, {}); p.x = 5; delete p.y; [t.x, 'x' in p, Object.keys(p).join(), Object.getPrototypeOf(p) === Object.prototype].join()", "5,true,x,true"),
        ("var p = new Proxy(function (a, b) { return a + b }, { apply: function (t, th, args) { return t.apply(th, args) * 10 } }); p(1, 2) + ',' + typeof p", "30,function"),
        ("var C = new Proxy(function () { this.v = 1 }, { construct: function (t, args, nt) { return { made: args.length } } }); new C(1, 2).made", "2"),
        ("Object.keys(new Proxy({}, { ownKeys: function () { return ['b', 'a'] }, getOwnPropertyDescriptor: function () { return { value: 1, enumerable: true, configurable: true } } })).join()", "b,a"),
        ("Array.isArray(new Proxy([], {})) + ',' + Object.prototype.toString.call(new Proxy([], {})) + ',' + JSON.stringify(new Proxy([1, 2], {}))", "true,[object Array],[1,2]"),
        ("var r = Proxy.revocable({}, {}); r.revoke(); r.revoke(); try { r.proxy.x } catch (e) { e.name }", "TypeError"),
        ("var t = {}; Object.defineProperty(t, 'k', { value: 1 }); try { new Proxy(t, { get: function () { return 2 } }).k } catch (e) { e.name }", "TypeError"),
        ("try { Object.keys(new Proxy({}, { ownKeys: function () { return ['a', 'a'] } })) } catch (e) { e.name }", "TypeError"),
        ("try { Proxy({}, {}) } catch (e) { e.name }", "TypeError"),
        ("var p = {}; for (var i = 0; i < 100000; i++) p = new Proxy(p, {}); try { p.x } catch (e) { e.name }", "RangeError"),
        ("var p = []; for (var i = 0; i < 100000; i++) p = new Proxy(p, {}); Array.isArray(p)", "true"),
        ("Object.prototype.hasOwnProperty.call(Proxy, 'prototype')", "false"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn object_extras() {
    let cases = [
        ("var o = Object.assign({ a: 1 }, null, { b: 2 }, 'xy'); [o.a, o.b, o[0], o[1]].join()", "1,2,x,y"),
        ("JSON.stringify([Object.entries({ a: 1, b: 2 }), Object.values({ a: 1, b: 2 }), Object.fromEntries([['x', 1], ['y', 2]])])", r#"[[["a",1],["b",2]],[1,2],{"x":1,"y":2}]"#),
        ("Object.hasOwn({ a: 1 }, 'a') + ',' + Object.hasOwn(Object.create({ a: 1 }), 'a') + ',' + Object.getOwnPropertyDescriptors({ a: 1 }).a.writable", "true,false,true"),
        ("var g = Object.groupBy([1, 2, 3, 4], function (x) { return x % 2 ? 'odd' : 'even' }); [Object.getPrototypeOf(g) === null, g.odd.join(), g.even.join()].join('|')", "true|1,3|2,4"),
        ("var m = Map.groupBy([1, -0, 0, 2], function (x) { return x < 1 ? 0 : 1 }); [m.size, m.get(0).length, m.get(1).join()].join()", "2,2,1,2"),
        ("var o = {}; o.__proto__ = Array.prototype; [o instanceof Array, {}.__proto__ === Object.prototype].join()", "true,true"),
        ("var o = {}; o.__defineGetter__('x', function () { return 7 }); [o.x, typeof o.__lookupGetter__('x'), o.__lookupSetter__('x')].join()", "7,function,"),
        ("Symbol.for('k') === Symbol.for('k') && Symbol.keyFor(Symbol.for('k')) === 'k' && Symbol.keyFor(Symbol('k')) === undefined", "true"),
        ("typeof Symbol.dispose + ',' + Symbol.asyncDispose.description + ',' + Error.isError(new TypeError()) + ',' + Error.isError({})", "symbol,Symbol.asyncDispose,true,false"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn iterator_helpers() {
    let cases = [
        ("function* n() { var i = 0; while (true) yield i++ } n().map(function (x) { return x * 2 }).filter(function (x) { return x % 3 }).drop(1).take(3).toArray().join()", "4,8,10"),
        ("[1, 2].values().flatMap(function (x) { return [x, x * 10] }).toArray().join() + '|' + Iterator.from('ab').toArray().join()", "1,10,2,20|a,b"),
        ("var it = [1, 2, 3].values(); [it.reduce(function (a, b) { return a + b }), [1, 2].values().some(function (x) { return x > 1 }), [1, 2].values().find(function (x) { return x > 1 })].join()", "6,true,2"),
        ("var closed = 0; var src = { i: 0, next: function () { return { value: this.i++, done: false } }, return: function () { closed++; return {} } }; var h = Iterator.from(src).map(function (x) { return x }); h.next(); h.return(); h.return(); [closed, JSON.stringify(h.next())].join()", r#"1,{"done":true}"#),
        ("var closed = 0; var src = { next: function () { return { value: 1, done: false } }, return: function () { closed++; return {} } }; try { Iterator.prototype.map.call(src, 1) } catch (e) { e.name + closed }", "TypeError1"),
        ("var h; h = [1, 2].values().map(function () { return h.next() }); try { h.next() } catch (e) { e.name }", "TypeError"),
        ("try { new Iterator() } catch (e) { e.name }", "TypeError"),
        ("class MyIt extends Iterator { next() { return { done: true } } } new MyIt() instanceof Iterator", "true"),
        ("Object.prototype.toString.call([].values().map(function () {})) + ',' + (Iterator.prototype.constructor === Iterator)", "[object Iterator Helper],true"),
        ("try { [].values().take(-1) } catch (e) { e.name }", "RangeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn bigint_global() {
    let cases = [
        ("[BigInt(10), BigInt('0x1f'), BigInt(true), BigInt.asIntN(8, 255n), BigInt.asUintN(8, -1n), (255n).toString(16)].join()", "10,31,1,-1,255,ff"),
        ("typeof Object(1n) + ',' + Object(5n).valueOf() + ',' + Object.prototype.toString.call(1n)", "object,5,[object BigInt]"),
        ("var r = []; for (var f of [function () { new BigInt(1) }, function () { BigInt(1.5) }, function () { BigInt.asIntN(-1, 1n) }, function () { (1n).toString(37) }]) { try { f() } catch (e) { r.push(e.name) } } r.join()", "TypeError,RangeError,RangeError,RangeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn buffers_and_typed_arrays() {
    let cases = [
        ("var a = new Uint8Array([1, 2, 300]); [a.length, a[2], a['-0'], a[5], 5 in a, Object.keys(a).join(' ')].join()", "3,44,,,false,0 1 2"),
        ("var b = new ArrayBuffer(8); var v = new DataView(b); v.setUint16(0, 0x1234); [new Uint8Array(b)[0], v.getUint16(0, true), v.getInt8(1), b.slice(0, 2).byteLength].join()", "18,13330,52,2"),
        ("var f = new Float64Array([3, -0, NaN, 1, 0]); f.sort(); Array.from(f, function (x) { return Object.is(x, -0) ? '-0' : String(x) }).join()", "-0,0,1,3,NaN"),
        ("var i = new Int16Array(4); i.set([1, 2], 1); [i.join(), i.subarray(1, 3).join(), i.map(function (x) { return x * 2 }).join(), i.filter(Boolean).length, i.reverse().join()].join('|')", "0,1,2,0|1,2|0,2,4,0|2|0,2,1,0"),
        ("var big = new BigInt64Array(2); big[0] = -1n; [big[0], new BigUint64Array(big.buffer)[0], typeof big[1]].join()", "-1,18446744073709551615,bigint"),
        ("var r = new ArrayBuffer(4, { maxByteLength: 16 }); var t = new Uint8Array(r); r.resize(8); var l1 = t.length; r.resize(2); [l1, t.length, r.resizable].join()", "8,2,true"),
        ("var b = new ArrayBuffer(4); var t = new Uint8Array(b); var c = b.transfer(); [b.detached, t.length, t[0], c.byteLength].join()", "true,0,,4"),
        ("var h = new Float16Array([1.5, 65504, 65520, 1e-8]); Array.from(h).join()", "1.5,65504,Infinity,0"),
        ("var r = []; for (var f of [function () { Uint8Array(1) }, function () { new Uint8Array(-1) }, function () { new Int32Array(new ArrayBuffer(3)) }, function () { new BigInt64Array([1]) }, function () { Object.freeze(new Uint8Array(1)) }]) { try { f() } catch (e) { r.push(e.name) } } r.join()", "TypeError,RangeError,RangeError,TypeError,TypeError"),
        ("Object.prototype.toString.call(new Uint8ClampedArray(0)) + Object.getPrototypeOf(Int8Array).name + Int32Array.BYTES_PER_ELEMENT + new Uint8ClampedArray([300, -5, 1.5])", "[object Uint8ClampedArray]TypedArray4255,0,2"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn shared_buffers_and_atomics() {
    let cases = [
        ("var s = new SharedArrayBuffer(8, { maxByteLength: 16 }); var a = new Int32Array(s); [Atomics.add(a, 0, 5), Atomics.sub(a, 0, 2), Atomics.load(a, 0), Atomics.compareExchange(a, 0, 3, 7), a[0], Atomics.exchange(a, 1, -1), Atomics.or(a, 1, 0), s.growable, (s.grow(16), a.length)].join()", "0,5,3,3,7,0,-1,true,4"),
        ("var u = new Uint8Array(1); [Atomics.add(u, 0, 300), u[0], Atomics.store(u, 0, -0), Object.is(Atomics.store(u, 0, -0), 0), Atomics.isLockFree(4), Atomics.notify(new Int32Array(4), 0)].join()", "0,44,0,true,true,0"),
        ("var b = new BigInt64Array(new SharedArrayBuffer(16)); [Atomics.add(b, 0, 2n), Atomics.xor(b, 0, 3n), b[0]].join()", "0,2,1"),
        ("var r = []; for (var f of [function () { Atomics.add(new Float64Array(1), 0, 1) }, function () { Atomics.load(new Int8Array(1), 1) }, function () { Atomics.wait(new Int32Array(4), 0, 0, 0) }, function () { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 0) }, function () { ArrayBuffer.prototype.slice.call(new SharedArrayBuffer(1)) }]) { try { f() } catch (e) { r.push(e.name) } } r.join()", "TypeError,RangeError,TypeError,TypeError,TypeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn uri_functions() {
    let cases = [
        ("[encodeURI('a b/ก?#'), encodeURIComponent('a b/?#'), decodeURI('%E0%B8%81%2F%41'), decodeURIComponent('%2F%F0%9F%98%80')].join('|')", "a%20b/%E0%B8%81?#|a%20b%2F%3F%23|ก%2FA|/😀"),
        ("var r = []; for (var s of ['%', '%G0', '%C0%80', '%ED%A0%80', '%F4%90%80%80', '%E0%B8']) { try { decodeURI(s) } catch (e) { r.push(e.name) } } try { encodeURI('\\uD800') } catch (e) { r.push(e.name) } r.length + r[0]", "7URIError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn set_methods() {
    let cases = [
        ("var a = new Set([1, 2, 3]), b = new Set([3, 4]); [[...a.union(b)], [...a.intersection(b)], [...a.difference(b)], [...a.symmetricDifference(b)], a.isSubsetOf(b), new Set([3]).isSubsetOf(b), a.isSupersetOf(new Set([1])), a.isDisjointFrom(new Set([9]))].join('|')", "1,2,3,4|3|1,2|1,2,4|false|true|true|true"),
        ("var like = { size: 2, has: function (x) { return x === 1 }, keys: function () { return [1, -0].values() } }; [...new Set([0, 5]).union(like)].map(function (x) { return Object.is(x, -0) ? '-0' : x }).join()", "0,5,1"),
        ("var r = []; for (var o of [1, { size: NaN, has: function () {}, keys: function () {} }, { size: -1, has: function () {}, keys: function () {} }, { size: 1, has: 1, keys: function () {} }]) { try { new Set().union(o) } catch (e) { r.push(e.name) } } r.join()", "TypeError,TypeError,RangeError,TypeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn weak_collections_follow_the_collector() {
    let mut a = Agent::new();
    let setup = "var wm = new WeakMap(); var ws = new WeakSet(); var keep = {}; var log = [];
        (function () { var k = {}; wm.set(k, { big: 1 }); ws.add(k); var x = {}, y = {}; wm.set(keep, x); wm.set(x, y); wm.set(y, 'end'); })();
        var ref = new WeakRef({}); var fr = new FinalizationRegistry(function (h) { log.push(h) });
        (function () { fr.register({}, 'gone'); fr.register({}, 'unregistered', keep); })();
        fr.register(keep, 'kept'); fr.unregister(keep);
        [ref.deref() !== undefined, ws.has(keep)].join()";
    assert_eq!(run_in(&mut a, setup), "true,false");
    a.run_jobs();
    a.collect(&[]);
    a.run_jobs();
    let g = a.global_object();
    let kw = a.heap.key("wm");
    let Value::Object(wm) = a.get_prop(g, kw).unwrap() else { panic!() };
    let live = match &a.heap.obj(wm).kind {
        phai_javascript::runtime::object::ObjectKind::WeakMap(d) => d.map.len(),
        _ => panic!(),
    };
    // keep -> x -> y -> 'end' stay (an ephemeron chain); the dead key's entry is gone.
    assert_eq!(live, 3);
    assert_eq!(run_in(&mut a, "[wm.get(wm.get(wm.get(keep))), ref.deref(), log.join()].join()"), "end,,gone");
    let cases = [
        ("var r = []; for (var f of [function () { new WeakMap().set(1, 1) }, function () { new WeakSet().add(Symbol.for('x')) }, function () { new WeakRef(1) }, function () { new FinalizationRegistry(function () {}).register(1) }, function () { var o = {}; new FinalizationRegistry(function () {}).register(o, o) }, function () { WeakMap() }]) { try { f() } catch (e) { r.push(e.name) } } r.join()", "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError"),
        ("var s = Symbol('s'); var m = new WeakMap([[s, 1]]); [m.get(s), m.has(1), m.delete(s), m.has(s), new WeakSet([s]).has(s)].join()", "1,false,true,false,true"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn disposable_stacks() {
    let cases = [
        ("var log = []; var s = new DisposableStack(); s.defer(function () { log.push('a') }); s.adopt(1, function (v) { log.push('b' + v) }); s.use({ [Symbol.dispose]() { log.push('c') } }); s.use(null); s.dispose(); s.dispose(); [log.join(), s.disposed].join()", "c,b1,a,true"),
        ("var s = new DisposableStack(); s.defer(function () { throw 1 }); s.defer(function () { throw 2 }); try { s.dispose() } catch (e) { [e.name, e.error, e.suppressed, e instanceof Error].join() }", "SuppressedError,1,2,true"),
        ("var s = new DisposableStack(); var m = s.move(); var r; try { s.defer(function () {}) } catch (e) { r = e.name } [r, m.disposed, s.disposed, new SuppressedError(1, 2, 'x').message].join()", "ReferenceError,false,true,x"),
        ("var log = []; var s = new AsyncDisposableStack(); s.use({ [Symbol.asyncDispose]() { log.push('x'); return Promise.resolve() } }); s.defer(function () { log.push('y') }); s.disposeAsync().then(function () { log.push('done') }); log.push('sync'); var out; Promise.resolve().then(function () {}).then(function () {}).then(function () {}).then(function () { out = log.join() }); 0", "0"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
    let mut a = Agent::new();
    run_in(&mut a, "var log = []; var s = new AsyncDisposableStack(); s.use({ [Symbol.asyncDispose]() { log.push('x'); return Promise.resolve() } }); s.defer(function () { log.push('y') }); s.disposeAsync().then(function () { log.push('done') }); log.push('sync'); 0");
    a.run_jobs();
    assert_eq!(run_in(&mut a, "log.join()"), "y,sync,x,done");
}

#[test]
fn uint8array_base64_and_hex() {
    let cases = [
        ("var u = new Uint8Array([72, 105, 33, 255]); [u.toBase64(), u.toBase64({ alphabet: 'base64url', omitPadding: true }), u.toHex(), Uint8Array.fromBase64('SGkh/w==').join(' '), Uint8Array.fromHex('00ff').join(' ')].join('|')", "SGkh/w==|SGkh_w|486921ff|72 105 33 255|0 255"),
        ("var t = new Uint8Array(4); var r = t.setFromBase64('SGkh SGkh'); var h = new Uint8Array(1); var q = h.setFromHex('abcd'); [r.read, r.written, t.join(' '), q.read, q.written, h[0]].join()", "4,3,72 105 33 0,2,1,171"),
        ("var r = []; for (var f of [function () { return Uint8Array.fromBase64('SGk') }, function () { Uint8Array.fromBase64('SGk', { lastChunkHandling: 'strict' }) }, function () { Uint8Array.fromHex('0') }, function () { Uint8Array.fromBase64(1) }, function () { new Int8Array(1).toHex() }]) { try { r.push(f().length) } catch (e) { r.push(e.name) } } r.join()", "2,SyntaxError,SyntaxError,TypeError,TypeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn number_formatting() {
    let cases = [
        ("[(1.005).toFixed(2), (2.5).toFixed(0), (-1.5).toFixed(0), (0.000001).toFixed(7), (1e21).toFixed(2), (123.456).toFixed(10), (-0).toFixed(2)].join()", "1.00,3,-2,0.0000010,1e+21,123.4560000000,0.00"),
        ("[(123456).toExponential(2), (0).toExponential(), (0).toExponential(2), (1.25).toExponential(1), (0.00015).toExponential(), (-1e-7).toExponential(3), (999).toExponential(1)].join()", "1.23e+5,0e+0,0.00e+0,1.3e+0,1.5e-4,-1.000e-7,1.0e+3"),
        ("[(123.456).toPrecision(4), (0.000123).toPrecision(2), (1e-7).toPrecision(1), (123456).toPrecision(2), (99.99).toPrecision(3), (5e-324).toPrecision(3), (1.5).toPrecision()].join()", "123.5,0.00012,1e-7,1.2e+5,100,4.94e-324,1.5"),
        ("var r = []; for (var f of [function () { (1).toFixed(101) }, function () { (1).toPrecision(0) }, function () { (1).toExponential(-1) }, function () { Number.prototype.toFixed.call('1') }]) { try { f() } catch (e) { r.push(e.name) } } [r.join(), (NaN).toFixed(200 / 0 === Infinity ? 2 : 0), (Infinity).toExponential(1000)].join()", "RangeError,RangeError,RangeError,TypeError,NaN,Infinity"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn from_async_and_promise_try() {
    let mut a = Agent::new();
    run_in(&mut a, "var out = []; async function* g() { yield 1; yield Promise.resolve(2); } Array.fromAsync(g(), function (v, i) { return v * 10 + i }).then(function (r) { out.push(r.join(' ')) }); Array.fromAsync({ length: 2, 0: Promise.resolve('a'), 1: 'b' }).then(function (r) { out.push(r.join(' ')) }); Array.fromAsync([1], 5).catch(function (e) { out.push(e.name) }); var s = Promise.resolve(7); out.push(Promise.try(function () { return s }) === s); Promise.try(function (x) { throw x }, 'boom').catch(function (e) { out.push(e) }); 0");
    a.run_jobs();
    let got = run_in(&mut a, "out.slice().sort().join('|')");
    assert_eq!(got, "10 21|TypeError|a b|boom|true");
}

#[test]
fn iterator_proposals() {
    let cases = [
        ("var it = [1, 2, NaN, 3].values(); [it.includes(NaN), [1, 2, 3].values().includes(1, 1), [0].values().includes(-0)].join()", "true,false,true"),
        ("[[1, null, 'x'].values().join('-'), [].values().join(), [1, 2].values().join()].join('|')", "1--x||1,2"),
        ("JSON.stringify([[1, 2, 3, 4, 5].values().chunks(2).toArray(), [1, 2, 3, 4].values().windows(3).toArray(), [1, 2].values().windows(5, 'allow-partial').toArray(), [1, 2].values().windows(5).toArray()])", "[[[1,2],[3,4],[5]],[[1,2,3],[2,3,4]],[[1,2]],[]]"),
        ("Iterator.concat([1, 2], new Set([3]), 'ab'.split('')).toArray().join()", "1,2,3,a,b"),
        ("JSON.stringify([Iterator.zip([[1, 2, 3], 'ab'.split('')]).toArray(), Iterator.zip([[1], [2, 3]], { mode: 'longest', padding: ['p', 'q'] }).toArray(), Iterator.zipKeyed({ a: [1, 2], b: [3] }).toArray()])", "[[[1,\"a\"],[2,\"b\"]],[[1,2],[\"p\",3]],[{\"a\":1,\"b\":3}]]"),
        ("var r; try { Iterator.zip([[1], [2, 3]], { mode: 'strict' }).toArray() } catch (e) { r = e.name } r", "TypeError"),
        ("var log = []; var it = { next() { return { done: false, value: 1 } }, return() { log.push('ret'); return {} } }; Object.setPrototypeOf(it, Iterator.prototype); it[Symbol.dispose](); var z = Iterator.zip([it, it]); z.next(); z.return(); log.join()", "ret,ret,ret"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn promise_keyed_combinators() {
    let mut a = Agent::new();
    run_in(&mut a, "var out = []; Promise.allKeyed({ a: 1, b: Promise.resolve(2), [Symbol.iterator]: 3 }).then(function (r) { out.push(Object.getPrototypeOf(r) === null, r.a, r.b, r[Symbol.iterator]) }); Promise.allSettledKeyed({ x: Promise.reject('no') }).then(function (r) { out.push(r.x.status, r.x.reason) }); Promise.allKeyed(5).catch(function (e) { out.push(e.name) }); 0");
    a.run_jobs();
    assert_eq!(run_in(&mut a, "out.join()"), "TypeError,true,1,2,3,rejected,no");
}

#[test]
fn json_raw_and_source() {
    let cases = [
        ("var r = JSON.rawJSON('1e1000'); [JSON.isRawJSON(r), JSON.isRawJSON({}), Object.isFrozen(r), Object.getPrototypeOf(r), JSON.stringify({ n: r, s: [JSON.rawJSON('\"x\"')] })].join('|')", "true|false|true||{\"n\":1e1000,\"s\":[\"x\"]}"),
        ("var r = []; for (var t of ['', ' 1', '{}', '[1]', 'x']) { try { JSON.rawJSON(t) } catch (e) { r.push(e.name) } } r.join()", "SyntaxError,SyntaxError,SyntaxError,SyntaxError,SyntaxError"),
        ("var seen = []; JSON.parse('{\"a\": 1.0, \"b\": [ -0, \"x\" ], \"a\": 2e0}', function (k, v, c) { seen.push(k + '=' + c.source); return v }); seen.join(' ')", "a=2e0 0=-0 1=\"x\" b=undefined =undefined"),
        ("var seen = []; JSON.parse('[1, 2]', function (k, v, c) { if (k === '0') this[1] = 3; seen.push(k + '=' + c.source); return v }); seen.join(' ')", "0=1 1=undefined =undefined"),
        ("var deep = '['.repeat(100000) + ']'.repeat(100000); var r; try { JSON.parse(deep, function (k, v) { return v }) } catch (e) { r = e.name } r", "RangeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn immutable_array_buffers() {
    let cases = [
        ("var b = new ArrayBuffer(4); new Uint8Array(b).set([1, 2, 3, 4]); var i = b.transferToImmutable(); [b.detached, i.immutable, i.byteLength, new Uint8Array(i).join(), new ArrayBuffer(4).sliceToImmutable(1, 3).byteLength].join()", "true,true,4,1,2,3,4,2"),
        ("var t = new Uint8Array(new ArrayBuffer(2).transferToImmutable()); var d = Object.getOwnPropertyDescriptor(t, 0); [Reflect.set(t, 0, 5), t[0], d.writable, d.configurable, Reflect.defineProperty(t, 0, { value: 0 }), Reflect.defineProperty(t, 0, { value: 1 })].join()", "false,0,false,false,true,false"),
        ("var t = new Uint8Array(new ArrayBuffer(2).transferToImmutable()); var r = []; for (var f of [function () { t.fill(1) }, function () { t.set([1]) }, function () { t.sort() }, function () { t.reverse() }, function () { Atomics.store(t, 0, 1) }, function () { new DataView(t.buffer).setInt8(0, 1) }, function () { t.buffer.transfer() }, function () { 'use strict'; t[0] = 1 }]) { try { f(); r.push('ok') } catch (e) { r.push(e.name) } } [r.join(), t.subarray(1).length].join('|')", "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError|1"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn realms() {
    let mut a = Agent::new();
    let r = a.create_realm().unwrap();
    // The other realm's global object, as `other` in the first realm.
    a.switch_realm(r);
    let g = a.global_object();
    run_in(&mut a, "var made = function () { return [] }; function sloppy() { return this }");
    a.switch_realm(0);
    let main = a.global_object();
    let k = a.heap.key("other");
    a.set_prop(main, k, Value::Object(g), true).unwrap();
    let cases = [
        ("other.Array !== Array && other.Object.prototype !== Object.prototype", "true"),
        ("Object.getPrototypeOf(other.made()) === other.Array.prototype", "true"),
        ("other.sloppy() === other", "true"),
        ("var C = new other.Function(); C.prototype = null; Object.getPrototypeOf(Reflect.construct(Array, [], C)) === other.Array.prototype", "true"),
        ("var B = Function.prototype.bind.call(C); Object.getPrototypeOf(Reflect.construct(Object, [], B)) === other.Object.prototype", "true"),
        ("try { other.Array.prototype.map.call(null) } catch (e) { [e instanceof other.TypeError, e instanceof TypeError].join() }", "true,false"),
        ("var x = [1]; x.constructor = other.Array; Object.getPrototypeOf(x.map(function (v) { return v })) === Array.prototype", "true"),
        ("Object.getPrototypeOf([]) === Array.prototype", "true"),
    ];
    for (src, want) in cases {
        assert_eq!(run_in(&mut a, src), want, "{src}");
    }
    // A thousand realms and more: a RangeError, not memory without end.
    let mut last = Ok(0);
    for _ in 0..phai_javascript::runtime::agent::MAX_REALMS {
        last = a.create_realm();
        if last.is_err() {
            break;
        }
    }
    assert!(last.is_err());
}

#[test]
fn dates() {
    let cases = [
        ("new Date(0).toISOString()", "1970-01-01T00:00:00.000Z"),
        ("new Date(2026, 11, 17, 9, 30).toString()", "Thu Dec 17 2026 09:30:00 GMT+0000"),
        ("new Date(8.64e15 + 1).getTime()", "NaN"),
        ("new Date(-8.64e15).toISOString()", "-271821-04-20T00:00:00.000Z"),
        ("Date.UTC(99, 0)", "915148800000"),
        ("Date.parse('2026-12-17')", "1797465600000"),
        ("Date.parse('2026-02-30')", "NaN"),
        ("var d = new Date(1797465600000); Date.parse(d.toString()) === d.getTime() && Date.parse(d.toUTCString()) === d.getTime()", "true"),
        ("var d = new Date(2000, 0, 31); d.setMonth(1); [d.getMonth(), d.getDate()].join()", "2,2"),
        ("var d = new Date(NaN); [d.setFullYear(2000), d.getMonth(), String(d)].join()", "946684800000,0,Sat Jan 01 2000 00:00:00 GMT+0000"),
        ("Object.prototype.toString.call(new Date(0)) + (new Date(0) + 1).slice(0, 3)", "[object Date]Thu"),
        ("JSON.stringify({ d: new Date(0), n: new Date(NaN) })", "{\"d\":\"1970-01-01T00:00:00.000Z\",\"n\":null}"),
        ("Date.prototype.toGMTString === Date.prototype.toUTCString", "true"),
        ("Date.parse('x'.repeat(100000))", "NaN"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn regexps() {
    let cases = [
        ("/(\\d+)-(?<m>\\d+)/.exec('on 2026-12').slice(1).concat(/(\\d+)-(?<m>\\d+)/.exec('2026-12').groups.m).join()", "2026,12,12"),
        ("'a1b22c333'.replace(/\\d+/g, function (m) { return '[' + m.length + ']' })", "a[1]b[2]c[3]"),
        ("'2026-12-17'.replace(/(?<y>\\d+)-(?<m>\\d+)-(?<d>\\d+)/, '$<d>/$<m>/$<y>')", "17/12/2026"),
        ("'a, b,c'.split(/\\s*,\\s*/).join('|')", "a|b|c"),
        ("Array.from('x1y2'.matchAll(/\\d/g), function (m) { return m.index }).join()", "1,3"),
        ("/^[\\w.]+@\\w+\\.th$/i.test('Rung@Monrak.TH')", "true"),
        ("/(?<=\\$)\\d+(?!\\d)/.exec('cost $42')[0]", "42"),
        ("/\\u{1F600}/u.test('\\u{1F600}') && /^.$/u.test('\\u{1F600}') && !/^.$/.test('\\u{1F600}')", "true"),
        ("/a/d.exec('xa').indices[0].join()", "1,2"),
        ("/(b)/.exec('abc'); RegExp.$1 + RegExp.leftContext + RegExp['$\\'']", "bac"),
        ("RegExp.escape('1.5+x')", "\\x31\\.5\\+x"),
        ("String(/a\\/b/) + new RegExp('/').source", "/a\\/b/\\/"),
        ("var r = /a/g; r.lastIndex = 5; [r.test('aaa'), r.lastIndex].join()", "false,0"),
        ("new RegExp('(').source", "throw: SyntaxError: Invalid regular expression: missing )"),
    ];
    // A pattern that would backtrack for ever stops at the limit, as a RangeError.
    let mut a = Agent::new();
    a.regex_step_limit = 2_000_000;
    assert_eq!(run_in(&mut a, "try { /(a+)+b/.test('a'.repeat(40)) } catch (e) { e.name }"), "RangeError");
    for (src, want) in cases {
        let got = run(src);
        if want.starts_with("throw: SyntaxError") {
            assert!(got.starts_with("throw: SyntaxError"), "{src}: {got}");
        } else {
            assert_eq!(got, want, "{src}");
        }
    }
}

#[test]
fn regexp_long_strings() {
    // Many matches over a long string, and empty matches through matchAll: each exec reads the
    // string in place, so this stays linear (it was a copy of the whole string per match).
    // A copy per match would be 2e5 x 4e5 units here: hours, not the 15 s this takes in debug
    // (the limit leaves room for a machine loaded with other builds: 62 s was seen so).
    let src = "var s = 'ab'.repeat(200000); \
               [s.replace(/a/g, '').length, Array.from('xyz'.repeat(20000).matchAll(/(?:)/g)).length, \
               '\\u0e01\\u0e02'.repeat(1000).match(/\\u0e02/g).length].join()";
    let t = std::time::Instant::now();
    assert_eq!(run(src), "200000,60001,1000");
    assert!(t.elapsed().as_secs() < 300, "{:?}", t.elapsed());
}

#[test]
fn string_methods_in_place() {
    // A loop of charCodeAt / indexOf from a position / startsWith on a long string reads the
    // string in place: a copy per call would be 2e4 x 3e6 units here.
    let src = "var s = 'ab\\u0e01'.repeat(1000000); var L = 'abc'.repeat(1000000); var h = 0, k = 0, p = 0; \
               for (var i = 0; i < 20000; i++) { h += s.charCodeAt(i) + L.charCodeAt(i); if (s.startsWith('\\u0e01', i)) k++; p = L.indexOf('c', p) + 1; } \
               [h, k, p, s.lastIndexOf('a'), L.indexOf('\\u0e01'), s.codePointAt(2), L.at(-1), s.charAt(1)].join()";
    let t = std::time::Instant::now();
    assert_eq!(run(src), "27157674,6666,60000,2999997,-1,3585,c,b");
    assert!(t.elapsed().as_secs() < 60, "{:?}", t.elapsed());
}

#[test]
fn math_sum_precise_and_f16round() {
    let cases = [
        // The exact sum, rounded once: naive addition gives 0 and 2 here.
        ("Math.sumPrecise([1e20, 0.1, -1e20])", "0.1"),
        ("Math.sumPrecise([1, 1e100, 1, -1e100])", "2"),
        ("Math.sumPrecise([0.1, 0.2])", "0.30000000000000004"),
        ("Object.is(Math.sumPrecise([]), -0)", "true"),
        ("Object.is(Math.sumPrecise([-0, -0]), -0)", "true"),
        ("Object.is(Math.sumPrecise([-0, 0]), 0)", "true"),
        ("Math.sumPrecise([1.7976931348623157e308, 1.7976931348623157e308])", "Infinity"),
        ("Math.sumPrecise([1.7976931348623157e308, 1.7976931348623157e308, -1.7976931348623157e308])", "1.7976931348623157e+308"),
        ("Math.sumPrecise([5e-324, 5e-324, -5e-324])", "5e-324"),
        ("Math.sumPrecise([-5e-324, -5e-324])", "-1e-323"),
        ("Math.sumPrecise([Infinity, -Infinity])", "NaN"),
        ("Math.sumPrecise([2 ** 53, 1, 1])", "9007199254740994"),
        ("Math.sumPrecise([2 ** 53, 1])", "9007199254740992"),
        ("Math.sumPrecise([2 ** 53, 1, 2 ** -100])", "9007199254740994"),
        ("Math.sumPrecise(new Set([3, -1.5]))", "1.5"),
        ("try { Math.sumPrecise(['1']) } catch (e) { e.name }", "TypeError"),
        ("try { Math.sumPrecise() } catch (e) { e.name }", "TypeError"),
        ("Math.f16round(1.337)", "1.3369140625"),
        ("Math.f16round(65520)", "Infinity"),
        ("Math.f16round(5.960464477539063e-8)", "5.960464477539063e-8"),
        ("Object.is(Math.f16round(-0), -0)", "true"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn mapped_arguments_follow_their_parameters() {
    let cases = [
        // Both ways, while mapped (10.4.4).
        ("(function (a) { arguments[0] = 2; return a; })(1)", "2"),
        ("(function (a) { a = 3; return arguments[0]; })(1)", "3"),
        // Not past the arguments given, nor in strict code or with non-simple parameters.
        ("(function (a, b) { b = 5; return arguments[1]; })(1)", "undefined"),
        ("(function (a) { 'use strict'; a = 3; return arguments[0]; })(1)", "1"),
        ("(function (a = 0) { a = 3; return arguments[0]; })(1)", "1"),
        // Of two parameters with one name, the later is mapped.
        ("(function (a, a) { a = 9; return arguments[0] + ',' + arguments[1]; })(1, 2)", "1,9"),
        // writable: false keeps the value and unmaps; deletion unmaps.
        ("(function (a) { Object.defineProperty(arguments, '0', { writable: false }); a = 2; return arguments[0]; })(1)", "1"),
        ("(function (a) { a = 2; Object.defineProperty(arguments, '0', { writable: false }); return arguments[0]; })(1)", "2"),
        ("(function (a) { delete arguments[0]; arguments[0] = 5; return a; })(1)", "1"),
        ("(function (a) { Object.defineProperty(arguments, '0', { value: 7 }); return a; })(1)", "7"),
        ("(function (a) { Object.defineProperty(arguments, '0', { get() { return 4; } }); a = 2; return arguments[0]; })(1)", "4"),
        // Non-configurable but writable: still mapped (mapped-arguments-nonconfigurable-2).
        ("(function (a) { Object.defineProperty(arguments, '0', { configurable: false }); a = 2; return arguments[0]; })(1)", "2"),
        ("(function (a) { Object.freeze(arguments); a = 2; return arguments[0]; })(1)", "1"),
        ("Object.prototype.toString.call((function () { return arguments; })())", "[object Arguments]"),
        // A closure keeps the map's environment alive.
        ("var g = (function (a) { return function () { return arguments.length; }; })(1); g()", "0"),
        ("var args = (function (a) { return arguments; })(1); args[0] = 6; args[0]", "6"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn functions_show_their_source_text() {
    let cases = [
        ("String(function f(a, b) { return a + b; })", "function f(a, b) { return a + b; }"),
        ("String(x => x * 2)", "x => x * 2"),
        ("String({ get a() { return 1; } }.__lookupGetter__('a'))", "get a() { return 1; }"),
        ("String({ [ 'm' + 1 ] () {} }.m1)", "[ 'm' + 1 ] () {}"),
        ("String(class A { static /* c */ m() {} }.m)", "m() {}"),
        ("String(class A { constructor() {} })", "class A { constructor() {} }"),
        ("String(class B {})", "class B {}"),
        ("String(Function('a', 'return a'))", "function anonymous(a\n) {\nreturn a\n}"),
        ("String(eval('(function g() { /* in eval */ })'))", "function g() { /* in eval */ }"),
        ("String('ไผ่'.length && function ไผ่() { return 'ไผ่'; })", "function ไผ่() { return 'ไผ่'; }"),
        // Built-ins and bound functions keep the native form.
        ("String(Math.max)", "function max() { [native code] }"),
        ("String(function f() {}.bind(null))", "function bound f() { [native code] }"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn block_functions_in_sloppy_code_get_a_var() {
    // Annex B.3.2: a function declared in a block is also a var of the function or script,
    // set when the declaration is evaluated, unless a lexical name would clash.
    let cases = [
        ("(function () { var before = typeof f; { function f() { return 1; } } return before + ',' + f(); })()", "undefined,1"),
        ("(function () { if (true) function f() { return 2; } return f(); })()", "2"),
        ("(function () { { function f() { return 1; } } { function f() { return 2; } } return f(); })()", "2"),
        // A clash with a let leaves the outer name alone; strict code has no var at all.
        ("(function () { let f = 5; { function f() {} } return f; })()", "5"),
        ("(function () { 'use strict'; { function f() {} } return typeof f; })()", "undefined"),
        // Not over a parameter, nor `arguments`.
        ("(function (f) { { function f() {} } return f; })(7)", "7"),
        ("(function () { { function arguments() {} } return typeof arguments; })()", "object"),
        ("{ function g262() { return 3; } } g262()", "3"),
        ("eval('{ function h262() { return 4; } }'); h262()", "4"),
        // A catch parameter does not stop an eval's var (B.3.4).
        ("try { throw 1; } catch (e) { eval('var e = 2'); e }", "2"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn references_are_resolved_before_the_right_side() {
    let cases = [
        // In a `with`, the binding found first is the one written (13.15.2, 6.2.5.6).
        ("var x = 0; var s = { get x() { delete this.x; return 2; } }; with (s) { x *= 3; } s.x + ',' + x", "6,0"),
        ("var o = { y: 1 }; with (o) { var y = delete o.y; } o.y + ',' + y", "true,undefined"),
        // A direct eval in the right side that adds a var does not move the target.
        ("(function () { var x = 3; var r = (function () { x *= (eval('var x = 2;'), 4); return x; })(); return r + ',' + x; })()", "2,12"),
        // Unscopables are asked once for x++.
        ("var n = 0; var b = { x: 4, get [Symbol.unscopables]() { n++; return {}; } }; with (b) { x++; } n + ',' + b.x", "1,5"),
        // A null base is a TypeError before the key's ToPropertyKey and the right side.
        ("var r; try { var base = null; base[{ toString() { r = 'key'; } }] *= (r = 'rhs'); } catch (e) { r = (r || '') + e.constructor.name; } r", "TypeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn calls_eval_classes_and_finally() {
    let cases = [
        // `(a?.b)()` keeps a as this; a spread into a direct eval is still direct.
        ("var a = { b() { return this.v; }, v: 42 }; (a?.b)() + ',' + (a?.b)?.()", "42,42"),
        ("var n = null; try { (n?.b)(); 'no' } catch (e) { e.constructor.name }", "TypeError"),
        ("(function () { var x = 'local'; eval(...['x = 1']); return x; })()", "1"),
        // A static block sees its class (15.7.14 step 27).
        ("var p; class C { static #v = 'p'; static { p = C.#v; } } p", "p"),
        // With expressions in the parameters, `arguments` is the parameters' own.
        ("var a; (function (x = a = arguments, y) { let arguments; })(undefined, 9); a[1]", "9"),
        ("(function (p = eval('var arguments')) { let arguments; }); try { (function (p = eval('var arguments')) { let arguments; })(); 'no' } catch (e) { e.constructor.name }", "SyntaxError"),
        // A finally that breaks gives its own completion value, or undefined.
        ("eval('99; do { -99; try { 39 } finally { 42; break; -2 } } while (false);')", "42"),
        ("eval('99; do { -99; try { 39 } finally { break; } } while (false);')", "undefined"),
        ("eval('1; try { 2 } finally { 3 }')", "2"),
        // `(fn) = function () {}` names nothing.
        ("var fn; (fn) = function () {}; fn.name", ""),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn strict_tail_calls_run_in_constant_space() {
    // 15.10: a call in tail position of strict code leaves its caller's frame first, so far
    // more of them chain than frames are allowed (MAX_FRAMES is 10,000).
    let cases = [
        ("'use strict'; function f(n) { return n === 0 ? 'done' : f(n - 1); } f(20000)", "done"),
        ("'use strict'; var g = n => n === 0 ? 1 : (0, g(n - 1)); g(20000)", "1"),
        ("'use strict'; function h(n) { if (n === 0) return 2; try { throw 0; } catch (e) { return h(n - 1); } } h(20000)", "2"),
        ("'use strict'; function k(n) { switch (n) { case 0: return 3; default: return n && k(n - 1); } } k(20000)", "3"),
        // Not in tail position: inside a protected try block, or after a finally.
        ("'use strict'; function t(n) { try { return n === 0 ? 0 : t(n - 1); } catch (e) { return e.constructor.name; } } t(20000)", "RangeError"),
        // Sloppy code keeps its frames; the result still reaches the caller.
        ("function s(n) { return n === 0 ? 4 : s(n - 1); } try { s(20000) } catch (e) { e.constructor.name }", "RangeError"),
        ("'use strict'; function m(o) { return o.v(); } m({ v() { return this === undefined ? 'u' : 'o'; } })", "o"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn scripts_parse_within_the_hosts_stack() {
    // 32 nested functions (S13.2.1_A1_T1) parse within the stack the agent allows by default;
    // the parser's budget for a script comes from VmState::max_stack_bytes, as an eval's does.
    let src = format!("var x; {}x = 32;{}x", "(function(){".repeat(32), "})();".repeat(32));
    assert_eq!(run(&src), "32");
}

#[test]
fn using_declarations_dispose_at_scope_end() {
    // Explicit Resource Management: resources are disposed in reverse order when their scope
    // ends, however it ends; errors pile up as SuppressedErrors.
    let cases = [
        ("var log = []; function r(n) { return { [Symbol.dispose]() { log.push(n); } }; } { using a = r(1), b = r(2); log.push(0); } log.join()", "0,2,1"),
        ("var log = []; function r(n) { return { [Symbol.dispose]() { log.push(n); } }; } (function () { using a = r(1); return log.push('ret'); })(); log.join()", "ret,1"),
        ("var log = []; function r(n) { return { [Symbol.dispose]() { log.push(n); } }; } for (using x of [r(1), r(2)]) { log.push('b'); if (log.length > 2) break; } log.join()", "b,1,b,2"),
        ("var log = []; function r(n) { return { [Symbol.dispose]() { log.push(n); } }; } for (using x = r(1); ;) { log.push('i'); break; } log.join()", "i,1"),
        ("var log = []; function r(n) { return { [Symbol.dispose]() { log.push(n); } }; } switch (1) { case 1: { using a = r(1); log.push('c'); } } log.join()", "c,1"),
        ("{ using n = null, u = undefined; } 'ok'", "ok"),
        ("try { using a = 1; } catch (e) { e.constructor.name }", "TypeError"),
        ("try { using a = {}; } catch (e) { e.constructor.name }", "TypeError"),
        ("var e1 = new Error('1'), e2 = new Error('2'), e3 = new Error('3'); try { using a = { [Symbol.dispose]() { throw e1; } }; using b = { [Symbol.dispose]() { throw e2; } }; throw e3; } catch (e) { [e.error === e1, e.suppressed.error === e2, e.suppressed.suppressed === e3].join() }", "true,true,true"),
        ("try { for (using i = null; i === null; i = {}) {} } catch (e) { e.constructor.name }", "TypeError"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn html_dda_objects_and_strict_assignments() {
    // B.3.6: an object with [[IsHTMLDDA]] (a browser's document.all) is falsy, typeof
    // "undefined" and loosely equal to null and undefined, but not strictly.
    let mut a = Agent::new();
    let dda = a.new_plain_object();
    a.make_html_dda(dda);
    let g = a.global_object();
    a.define_value(g, "all", Value::Object(dda), phai_javascript::runtime::shape::Attrs::data(true, false, true));
    let cases = [
        ("typeof all", "undefined"),
        ("!all", "true"),
        ("[all == null, all == undefined, null == all, all === undefined, all === null].join()", "true,true,true,false,false"),
        ("all ? 1 : 2", "2"),
        ("(all ?? 'n') === all", "true"),
        ("typeof {}", "object"),
    ];
    for (src, want) in cases {
        assert_eq!(run_in(&mut a, src), want, "{src}");
    }
    // 6.2.5.6: in strict code a name that does not resolve before the right side stays a
    // ReferenceError even when the right side makes it; names the code declares are not checked.
    let cases = [
        ("'use strict'; try { undeclared = (globalThis.undeclared = 1, 2); 'no' } catch (e) { e.constructor.name + ',' + globalThis.undeclared }", "ReferenceError,1"),
        ("'use strict'; globalThis.made = 0; made = 5; made", "5"),
        ("'use strict'; var v; v = 3; let l; l = 4; (function () { v = 6; l = 7; })(); v + l", "13"),
        ("undeclared2 = (globalThis.undeclared2 = 1, 2); undeclared2", "2"),
    ];
    for (src, want) in cases {
        assert_eq!(run(src), want, "{src}");
    }
}
