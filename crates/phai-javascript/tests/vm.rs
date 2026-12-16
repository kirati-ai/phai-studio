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
    // Something the engine cannot do yet stops the run as Unsupported (import() until จ6).
    let r = run("eval('(class { m() { return import(\"x\") } })')");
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
