//! ECMAScript modules (16.2) through an in-memory host: bindings, cycles, top-level await,
//! import(), namespaces, and graphs deep enough to show nothing grows the host's stack.

use std::collections::HashMap;

use phai_javascript::runtime::{Agent, Value};
use phai_javascript::vm::interp::ScriptError;
use phai_javascript::vm::module::ModuleHost;

struct MapHost(HashMap<String, String>);

impl ModuleHost for MapHost {
    fn resolve(&mut self, _referrer: Option<&str>, specifier: &str) -> Result<String, String> {
        Ok(specifier.to_string())
    }
    fn source(&mut self, key: &str) -> Result<String, String> {
        self.0.get(key).cloned().ok_or_else(|| format!("no module {key}"))
    }
}

fn agent_with(files: &[(&str, &str)]) -> Agent {
    let mut a = Agent::new();
    a.set_module_host(Box::new(MapHost(files.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())));
    a.eval_script("var log = [];").unwrap();
    a
}

fn log(a: &mut Agent) -> String {
    match a.eval_script("log.join(',')") {
        Ok(Value::String(s)) => a.heap.to_rust_string(s),
        other => panic!("{other:?}"),
    }
}

fn run(a: &mut Agent, src: &str) {
    // Each run its own entry module (a key that failed to link stays failed in the map).
    let key = format!("main{}", src.len());
    match a.run_module(&key, src) {
        Ok(_) => {}
        Err(ScriptError::Thrown(v)) => {
            let s = a.to_string(v).map(|s| a.heap.to_rust_string(s)).unwrap_or_default();
            panic!("threw {s}")
        }
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn live_bindings_and_defaults() {
    let mut a = agent_with(&[
        ("counter", "export let n = 0; export function inc() { n++; } export default function () { return 'd'; }"),
        ("re", "export { n as count, inc } from 'counter'; export * from 'counter';"),
    ]);
    run(
        &mut a,
        "import d, { n, inc } from 'counter'; import * as ns from 're';
         log.push(n); inc(); log.push(n, ns.count, ns.n, d(), d.name);
         log.push(Object.keys(ns).join('+'), ns[Symbol.toStringTag], Object.isExtensible(ns));
         try { n = 5 } catch (e) { log.push(e.constructor.name) }
         log.push(Reflect.set(ns, 'n', 1), Reflect.deleteProperty(ns, 'n'), 'n' in ns, this === undefined);
         try { delete ns.n } catch (e) { log.push(e.constructor.name) }",
    );
    assert_eq!(log(&mut a), "0,1,1,1,d,default,count+inc+n,Module,false,TypeError,false,false,true,true,TypeError");
}

#[test]
fn cycles_run_each_module_once_in_order() {
    let mut a = agent_with(&[
        ("a", "import { b } from 'b'; log.push('a'); export const a = 'A'; export function getB() { return b; }"),
        ("b", "import { a, getB } from 'a'; log.push('b'); export const b = 'B'; export function late() { return a + getB(); }"),
    ]);
    run(&mut a, "import { late } from 'b'; import 'a'; log.push(late());");
    // b's import of a comes first: a, whose import of b is the cycle back, runs before b.
    assert_eq!(log(&mut a), "a,b,AB");
}

#[test]
fn top_level_await_orders_siblings() {
    let mut a = agent_with(&[
        ("slow", "log.push('slow1'); await 0; await 0; log.push('slow2'); export const s = 1;"),
        ("fast", "log.push('fast');"),
    ]);
    run(&mut a, "import 'slow'; import 'fast'; log.push('main');");
    assert_eq!(log(&mut a), "slow1,fast,slow2,main");
}

#[test]
fn import_call_and_meta() {
    let mut a = agent_with(&[("m", "export const x = 42; export const meta = import.meta;")]);
    a.eval_script("import('m').then(ns => log.push(ns.x, typeof ns.meta, Object.getPrototypeOf(ns.meta))); import('nope').catch(e => log.push(e.constructor.name)); log.push('sync');").unwrap();
    assert_eq!(log(&mut a), "sync,TypeError,42,object,");
}

#[test]
fn link_errors() {
    let mut a = agent_with(&[("x", "export const y = 1;"), ("s1", "export const z = 1;"), ("s2", "export const z = 2;"), ("both", "export * from 's1'; export * from 's2';")]);
    match a.run_module("main", "import { missing } from 'x';") {
        Err(ScriptError::Thrown(v)) => {
            let n = a.to_string(v).map(|s| a.heap.to_rust_string(s)).unwrap();
            assert!(n.starts_with("SyntaxError"), "{n}");
        }
        other => panic!("{other:?}"),
    }
    // An ambiguous star export is left out of the namespace, and importing it fails.
    run(&mut a, "import * as ns from 'both'; log.push('z' in ns);");
    assert_eq!(log(&mut a), "false");
    assert!(matches!(a.run_module("main2", "import { z } from 'both';"), Err(ScriptError::Thrown(_))));
}

#[test]
fn deep_graphs_do_not_grow_the_stack() {
    // A chain of 5,000 modules, each importing the next, and a re-export chain of 1,000.
    let n = 5000;
    let mut files: Vec<(String, String)> = (0..n)
        .map(|i| {
            let body = if i + 1 < n { format!("import {{ v }} from 'm{}'; export const w = v + 1;", i + 1) } else { "export const w = 0;".to_string() };
            // Each module exports its `w` as `v`.
            (format!("m{i}"), format!("{body} export {{ w as v }};"))
        })
        .collect();
    for i in 0..1000 {
        let body = if i + 1 < 1000 { format!("export {{ r }} from 'r{}';", i + 1) } else { "export const r = 'end';".to_string() };
        files.push((format!("r{i}"), body));
    }
    let t = std::time::Instant::now();
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            // An agent stays on the thread that made it (host.rs).
            let refs: Vec<(&str, &str)> = files.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            let mut a = agent_with(&refs);
            run(&mut a, "import { v } from 'm0'; import { r } from 'r0'; log.push(v, r);");
            assert_eq!(log(&mut a), "4999,end");
        })
        .unwrap()
        .join()
        .unwrap();
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
}
