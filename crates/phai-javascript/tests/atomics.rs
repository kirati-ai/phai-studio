//! Shared memory between agents (จ7): two Agents on two threads hold SharedArrayBuffers over
//! one block. What one writes the other reads; Atomics.wait in one is woken by Atomics.notify
//! in the other; Atomics.add from both never loses an update; Atomics.waitAsync is resolved by
//! another agent's notify; an agent alone may not wait for ever; the host's interrupt ends a
//! wait.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use phai_javascript::builtins::buffer;
use phai_javascript::runtime::shape::Attrs;
use phai_javascript::runtime::{Agent, ObjRef, Value};

fn agent() -> Agent {
    let mut a = Agent::new();
    a.can_block = true;
    a
}

/// Runs `src` and gives its completion value as text (a throw as "throw " and its text).
fn run(a: &mut Agent, src: &str) -> String {
    match a.eval_script(src) {
        Ok(v) => {
            let s = a.to_string(v).unwrap();
            a.heap.to_rust_string(s)
        }
        Err(phai_javascript::vm::interp::ScriptError::Thrown(v)) => {
            let s = a.to_string(v).unwrap();
            format!("throw {}", a.heap.to_rust_string(s))
        }
        Err(e) => format!("{e:?}"),
    }
}

/// A SharedArrayBuffer of `len` bytes in agent `a`, as global `sab`, and its block.
fn shared(a: &mut Agent, len: usize) -> Arc<buffer::SharedBlock> {
    run(a, &format!("var sab = new SharedArrayBuffer({len}); var ia = new Int32Array(sab);"));
    let g = a.global_object();
    let k = a.heap.key("sab");
    let Value::Object(o) = a.get_prop(g, k).unwrap() else { panic!() };
    buffer::shared_block(a, o).unwrap()
}

/// Agent `a` gets its own SharedArrayBuffer over `block`, as global `sab` (and `ia`).
fn hold(a: &mut Agent, block: Arc<buffer::SharedBlock>) {
    let o: ObjRef = buffer::shared_from_block(a, block, None);
    let g = a.global_object();
    a.define_value(g, "sab", Value::Object(o), Attrs::data(true, false, true));
    run(a, "var ia = new Int32Array(sab);");
}

#[test]
fn two_agents_share_bytes() {
    let mut a = agent();
    let block = shared(&mut a, 16);
    let t = std::thread::spawn(move || {
        let mut b = agent();
        hold(&mut b, block);
        run(&mut b, "Atomics.store(ia, 1, 42); ia[2] = 7; sab.byteLength")
    });
    assert_eq!(t.join().unwrap(), "16");
    assert_eq!(run(&mut a, "Atomics.load(ia, 1) + ':' + ia[2]"), "42:7");
}

#[test]
fn wait_is_woken_by_another_agents_notify() {
    let mut a = agent();
    let block = shared(&mut a, 16);
    let t = std::thread::spawn(move || {
        let mut b = agent();
        hold(&mut b, block);
        // Waits with no end: another agent holds the block, so it may.
        run(&mut b, "Atomics.store(ia, 1, 1); Atomics.wait(ia, 0, 0)")
    });
    // Once b waits, notify it.
    let start = Instant::now();
    loop {
        let r = run(&mut a, "Atomics.load(ia, 1) === 1 ? Atomics.notify(ia, 0) : -1");
        if r == "1" {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "the other agent never waited");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(t.join().unwrap(), "ok");
    // A value that differs is not waited on; a short timeout times out.
    assert_eq!(run(&mut a, "Atomics.wait(ia, 0, 5, 1000)"), "not-equal");
    assert_eq!(run(&mut a, "Atomics.wait(ia, 0, 0, 10)"), "timed-out");
}

#[test]
fn no_update_is_lost() {
    let mut a = agent();
    let block = shared(&mut a, 8);
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let block = block.clone();
            std::thread::spawn(move || {
                let mut b = agent();
                hold(&mut b, block);
                run(&mut b, "for (let i = 0; i < 2000; i++) { Atomics.add(ia, 0, 1); Atomics.compareExchange(ia, 1, Atomics.load(ia, 1), Atomics.load(ia, 1)); } 'done'")
            })
        })
        .collect();
    for t in threads {
        assert_eq!(t.join().unwrap(), "done");
    }
    assert_eq!(run(&mut a, "Atomics.load(ia, 0)"), "8000");
}

#[test]
fn wait_async_is_resolved_by_another_agent() {
    let mut a = agent();
    let block = shared(&mut a, 16);
    // b notifies until it wakes someone (a's waiter, once a has made it).
    let t = std::thread::spawn(move || {
        let mut b = agent();
        hold(&mut b, block);
        let start = Instant::now();
        while run(&mut b, "Atomics.notify(ia, 0)") != "1" {
            assert!(start.elapsed() < Duration::from_secs(10), "nobody waited");
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    // The script's job queue runs dry with the waiter pending: a waits there for b's notify.
    let start = Instant::now();
    run(&mut a, "var r = 'none'; var w = Atomics.waitAsync(ia, 0, 0); w.value.then(v => { r = v; });");
    t.join().unwrap();
    a.run_jobs();
    assert_eq!(run(&mut a, "w.async + ':' + r"), "true:ok");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn alone_an_agent_may_not_wait_for_ever_and_the_host_can_stop_a_wait() {
    let mut a = agent();
    shared(&mut a, 16);
    assert_eq!(run(&mut a, "try { Atomics.wait(ia, 0, 0) } catch (e) { e.name }"), "RangeError");
    // With another holder, it waits until the host interrupts it.
    let mut a = agent();
    let block = shared(&mut a, 16);
    let stop = Arc::new(AtomicBool::new(false));
    a.vm.interrupt = Some(stop.clone());
    let keep = block.clone();
    let s2 = stop.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        s2.store(true, Ordering::Relaxed);
    });
    let start = Instant::now();
    let r = run(&mut a, "Atomics.wait(ia, 0, 0)");
    assert!(r.contains("Aborted") || r.starts_with("throw"), "{r}");
    assert!(start.elapsed() < Duration::from_secs(5));
    t.join().unwrap();
    drop(keep);
}

#[test]
fn wait_async_times_out_while_jobs_keep_coming() {
    // A loop of promise jobs never lets the queue run dry; the waiter's 1 ms still ends.
    let mut a = agent();
    shared(&mut a, 16);
    let r = run(
        &mut a,
        "var out = 'none'; var n = 0; var start = Date.now();
         Atomics.waitAsync(ia, 0, 0, 1).value.then(v => { out = v; });
         (function spin() { if (out === 'none' && Date.now() - start < 2000) { n++; Promise.resolve().then(spin); } })();
         'started'",
    );
    assert_eq!(r, "started");
    assert_eq!(run(&mut a, "out"), "timed-out");
}
