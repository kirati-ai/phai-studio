//! `$262.agent` (INTERPRETING.md): the agents a test starts, each a fresh Agent on a thread of
//! its own, and what the test's own agent does with them.
//!
//! - `start(source)` runs the source in a new agent and returns once it runs. That agent's
//!   `$262.agent` has `receiveBroadcast(callback)`, `report(message)`, `sleep(ms)`, `leaving()`
//!   and `monotonicNow()`; once its script is done it waits for broadcasts and calls the
//!   callback with each (a SharedArrayBuffer of its own over the same block, and the number).
//! - `broadcast(sab, number)` hands the block and number to every agent started, and returns
//!   once each has taken it.
//! - `getReport()` gives the oldest report not yet read, or null.
//!
//! What may go wrong is bounded: an agent that never takes a broadcast makes `broadcast` throw
//! after `BROADCAST_WAIT`; when the test ends ([`Hub`]'s drop) every agent is told to stop
//! (`VmState::interrupt`: seen at its next safe point, and by Atomics.wait) and is joined; a
//! panic in an agent ends that agent only.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use phai_javascript::bigint::BigInt;
use phai_javascript::builtins::buffer::{self, SharedBlock};
use phai_javascript::runtime::shape::Attrs;
use phai_javascript::runtime::{Agent, JsResult, ObjRef, Value};

/// How long `broadcast` waits for every agent to take the message.
const BROADCAST_WAIT: Duration = Duration::from_secs(30);
/// The longest `sleep`.
const MAX_SLEEP_MS: f64 = 30_000.0;

/// The number a broadcast carries.
#[derive(Clone)]
enum Num {
    Number(f64),
    Big(BigInt),
}

#[derive(Clone)]
struct Message {
    block: Arc<SharedBlock>,
    max: Option<usize>,
    num: Num,
}

/// What a started agent and the test's agent share.
#[derive(Default)]
struct Inbox {
    state: Mutex<InboxState>,
    cv: Condvar,
}

#[derive(Default)]
struct InboxState {
    /// Its script has started.
    running: bool,
    /// The message not yet taken, and how many were sent and taken.
    message: Option<Message>,
    sent: u64,
    taken: u64,
}

struct Worker {
    inbox: Arc<Inbox>,
    handle: Option<std::thread::JoinHandle<()>>,
}

/// The agents the running test started, its report queue and the flag that stops them.
pub struct Hub {
    workers: Vec<Worker>,
    reports: Arc<Mutex<VecDeque<String>>>,
    stop: Arc<AtomicBool>,
}

impl Hub {
    fn new() -> Hub {
        Hub { workers: Vec::new(), reports: Arc::default(), stop: Arc::new(AtomicBool::new(false)) }
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for w in &self.workers {
            w.inbox.cv.notify_all();
        }
        for w in &mut self.workers {
            if let Some(h) = w.handle.take() {
                let _ = h.join();
            }
        }
    }
}

thread_local! {
    /// The test agent's hub (on the test's thread).
    static HUB: RefCell<Option<Hub>> = const { RefCell::new(None) };
    /// A started agent's own side (on its thread).
    static SIDE: RefCell<Option<Side>> = const { RefCell::new(None) };
}

struct Side {
    inbox: Arc<Inbox>,
    reports: Arc<Mutex<VecDeque<String>>>,
    stop: Arc<AtomicBool>,
    leaving: bool,
}

/// How long a run that starts agents may take, waits and sleeps included, before it is stopped.
/// Only such a run can wait on another thread for ever; any other is held by the step budget
/// alone, so a slow machine never stops a long but finite test.
const AGENT_RUN_LIMIT: Duration = Duration::from_secs(120);

/// Sets `flag` once `limit` has passed (one watchdog thread for all runs): a run's
/// `VmState::interrupt`, so a run that sleeps and polls for ever (a report that never comes)
/// ends too, not only one that loops (the step budget) or waits (Atomics.wait sees it).
fn watch(flag: &Arc<AtomicBool>, limit: Duration) {
    type List = Vec<(Instant, std::sync::Weak<AtomicBool>)>;
    static LIST: Mutex<List> = Mutex::new(Vec::new());
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(100));
            let now = Instant::now();
            LIST.lock().unwrap_or_else(|e| e.into_inner()).retain(|(d, w)| match w.upgrade() {
                None => false,
                Some(f) if now >= *d => {
                    f.store(true, Ordering::Relaxed);
                    false
                }
                Some(_) => true,
            });
        });
    });
    LIST.lock().unwrap_or_else(|e| e.into_inner()).push((Instant::now() + limit, Arc::downgrade(flag)));
}

/// Ends the test's agents (when its run is over): they are stopped and joined.
pub fn end_test() {
    let hub = HUB.with(|h| h.borrow_mut().take());
    drop(hub);
}

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

fn monotonic_ms() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

fn monotonic_now(_: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Number(monotonic_ms()))
}

fn sleep(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ms = agent.to_number(arg(args, 0))?;
    if ms > 0.0 {
        std::thread::sleep(Duration::from_micros((ms.min(MAX_SLEEP_MS) * 1000.0) as u64));
    }
    Ok(Value::Undefined)
}

/// `$262.agent` of the test's agent.
pub fn install_main(agent: &mut Agent, host: ObjRef) {
    let a = agent.new_plain_object();
    agent.define_builtin(a, "start", start, 1);
    agent.define_builtin(a, "broadcast", broadcast, 2);
    agent.define_builtin(a, "getReport", get_report, 0);
    agent.define_builtin(a, "sleep", sleep, 1);
    agent.define_builtin(a, "monotonicNow", monotonic_now, 0);
    agent.define_value(host, "agent", Value::Object(a), Attrs::data(true, false, true));
}

fn start(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = agent.to_string(arg(args, 0))?;
    let source = agent.heap.to_rust_string(s);
    let (reports, stop, first) = HUB.with(|h| {
        let mut h = h.borrow_mut();
        let first = h.is_none();
        let hub = h.get_or_insert_with(Hub::new);
        (hub.reports.clone(), hub.stop.clone(), first)
    });
    if first {
        // From its first agent on, the run may wait on others: its time is watched.
        let flag = agent.vm.interrupt.get_or_insert_with(|| Arc::new(AtomicBool::new(false))).clone();
        watch(&flag, AGENT_RUN_LIMIT);
    }
    let inbox = Arc::new(Inbox::default());
    let side = Side { inbox: inbox.clone(), reports, stop, leaving: false };
    let handle = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || run_worker(side, source))
        .map_err(|_| agent.range_error("$262.agent.start: no thread for the agent"))?;
    // Returns once the agent runs.
    {
        let deadline = Instant::now() + BROADCAST_WAIT;
        let mut st = inbox.state.lock().unwrap_or_else(|e| e.into_inner());
        while !st.running && Instant::now() < deadline && !handle.is_finished() {
            st = inbox.cv.wait_timeout(st, Duration::from_millis(10)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
    HUB.with(|h| h.borrow_mut().as_mut().unwrap().workers.push(Worker { inbox, handle: Some(handle) }));
    Ok(Value::Undefined)
}

fn broadcast(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (block, max) = match arg(args, 0) {
        Value::Object(o) => match buffer::shared_block(agent, o) {
            Some(b) => (b, buffer::buffer(agent, o).and_then(|d| d.max)),
            None => return Err(agent.type_error("$262.agent.broadcast needs a SharedArrayBuffer")),
        },
        _ => return Err(agent.type_error("$262.agent.broadcast needs a SharedArrayBuffer")),
    };
    let num = match arg(args, 1) {
        Value::BigInt(_) => Num::Big(agent.to_bigint(arg(args, 1))?),
        Value::Undefined => Num::Number(0.0),
        v => Num::Number(agent.to_int32(v)? as f64),
    };
    let message = Message { block, max, num };
    let inboxes: Vec<Arc<Inbox>> = HUB.with(|h| h.borrow().as_ref().map(|h| h.workers.iter().map(|w| w.inbox.clone()).collect()).unwrap_or_default());
    let mut want = Vec::with_capacity(inboxes.len());
    for i in &inboxes {
        let mut st = i.state.lock().unwrap_or_else(|e| e.into_inner());
        st.message = Some(message.clone());
        st.sent += 1;
        want.push(st.sent);
        i.cv.notify_all();
    }
    // Blocks until every agent has taken it.
    let deadline = Instant::now() + BROADCAST_WAIT;
    for (i, sent) in inboxes.iter().zip(want) {
        let mut st = i.state.lock().unwrap_or_else(|e| e.into_inner());
        while st.taken < sent {
            if Instant::now() >= deadline {
                drop(st);
                return Err(agent.range_error("$262.agent.broadcast: an agent did not take the message"));
            }
            st = i.cv.wait_timeout(st, Duration::from_millis(10)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
    Ok(Value::Undefined)
}

fn get_report(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let r = HUB.with(|h| h.borrow().as_ref().and_then(|h| h.reports.lock().unwrap_or_else(|e| e.into_inner()).pop_front()));
    Ok(match r {
        Some(s) => agent.string(&s),
        None => Value::Null,
    })
}

// ------------------------------------------------------------------- a started agent's side

/// The name of the global property that keeps a started agent's broadcast callback (rooted
/// there for the collector).
const CALLBACK: &str = "\u{0}$262.agent.callback";

fn receive_broadcast(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let f = arg(args, 0);
    if !agent.is_callable(f) {
        return Err(agent.type_error("$262.agent.receiveBroadcast needs a function"));
    }
    let g = agent.global_object();
    agent.define_value(g, CALLBACK, f, Attrs::data(true, false, true));
    Ok(Value::Undefined)
}

fn report(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = agent.to_string(arg(args, 0))?;
    let text = agent.heap.to_rust_string(s);
    SIDE.with(|s| {
        if let Some(side) = s.borrow().as_ref() {
            side.reports.lock().unwrap_or_else(|e| e.into_inner()).push_back(text);
        }
    });
    Ok(Value::Undefined)
}

fn leaving(_: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    SIDE.with(|s| {
        if let Some(side) = s.borrow_mut().as_mut() {
            side.leaving = true;
        }
    });
    Ok(Value::Undefined)
}

/// A started agent: its script, then each broadcast to its callback, until it leaves or the
/// test ends.
fn run_worker(side: Side, source: String) {
    let inbox = side.inbox.clone();
    let stop = side.stop.clone();
    SIDE.with(|s| *s.borrow_mut() = Some(side));
    let mut agent = Agent::new();
    agent.can_block = true;
    agent.default_locale = "en-US".to_string();
    agent.vm.step_budget = Some(super::STEP_BUDGET);
    agent.vm.interrupt = Some(stop.clone());
    let g = agent.global_object();
    let host = agent.new_plain_object();
    let a = agent.new_plain_object();
    agent.define_builtin(a, "receiveBroadcast", receive_broadcast, 1);
    agent.define_builtin(a, "report", report, 1);
    agent.define_builtin(a, "leaving", leaving, 0);
    agent.define_builtin(a, "sleep", sleep, 1);
    agent.define_builtin(a, "monotonicNow", monotonic_now, 0);
    agent.define_value(host, "agent", Value::Object(a), Attrs::data(true, false, true));
    agent.define_value(g, "$262", Value::Object(host), Attrs::data(true, false, true));
    {
        let mut st = inbox.state.lock().unwrap_or_else(|e| e.into_inner());
        st.running = true;
        inbox.cv.notify_all();
    }
    if agent.eval_script(&source).is_err() {
        return;
    }
    let key = agent.heap.key(CALLBACK);
    loop {
        if stop.load(Ordering::Relaxed) || SIDE.with(|s| s.borrow().as_ref().is_some_and(|s| s.leaving)) {
            return;
        }
        let Ok(cb) = agent.get_prop(g, key) else { return };
        if cb.is_undefined() {
            return;
        }
        let message = {
            let mut st = inbox.state.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(m) = st.message.take() {
                    st.taken += 1;
                    inbox.cv.notify_all();
                    break m;
                }
                st = inbox.cv.wait_timeout(st, Duration::from_millis(20)).unwrap_or_else(|e| e.into_inner()).0;
            }
        };
        let sab = buffer::shared_from_block(&mut agent, message.block, message.max);
        let num = match message.num {
            Num::Number(n) => Value::Number(n),
            Num::Big(b) => Value::BigInt(agent.heap.alloc_bigint(b)),
        };
        if agent.call(cb, Value::Undefined, &[Value::Object(sab), num]).is_err() {
            return;
        }
        agent.run_jobs();
    }
}
