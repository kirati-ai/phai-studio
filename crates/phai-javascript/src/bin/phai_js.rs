//! `phai-js FILE...`: runs scripts one after another in one realm, as a shell does, with
//! `print(v)` writing a line to standard output. Used by the speed suite (bench/run.js) and to
//! try a script by hand. A thrown value or a syntax error is written to standard error and ends
//! the program with 1.

use phai_javascript::runtime::{Agent, JsResult, ObjRef, Value};
use phai_javascript::vm::interp::ScriptError;

fn print(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let mut line = String::new();
    for (i, v) in args.iter().enumerate() {
        if i > 0 {
            line.push(' ');
        }
        let s = agent.to_string(*v)?;
        line.push_str(&agent.heap.to_rust_string(s));
    }
    println!("{line}");
    Ok(Value::Undefined)
}

fn run(files: Vec<String>) -> i32 {
    let mut agent = Agent::new();
    // A quarter of the thread's 64 MiB, as test262-run allows.
    agent.vm.max_stack_bytes = 16 << 20;
    let g = agent.global_object();
    agent.define_builtin(g, "print", print, 1);
    for f in files {
        let src = match std::fs::read_to_string(&f) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("phai-js: {f}: {e}");
                return 1;
            }
        };
        match agent.eval_script(&src) {
            Ok(_) => {}
            Err(ScriptError::Thrown(v)) => {
                let text = agent.to_string(v).map(|s| agent.heap.to_rust_string(s)).unwrap_or_else(|_| "(a value)".into());
                eprintln!("phai-js: {f}: uncaught {text}");
                return 1;
            }
            Err(e) => {
                eprintln!("phai-js: {f}: {e:?}");
                return 1;
            }
        }
    }
    0
}

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if files.is_empty() {
        eprintln!("usage: phai-js FILE...");
        std::process::exit(2);
    }
    // The parser and the interpreter take what the host's stack allows: a thread of 64 MiB.
    let code = std::thread::Builder::new().stack_size(64 << 20).spawn(move || run(files)).expect("thread").join().unwrap_or(1);
    std::process::exit(code);
}
