//! Deep trees on any stack. Layout recurses: a box's layout calls its children's, so the stack
//! it uses grows with the nesting depth (2 to 4 MB a thousand levels in a debug build). A page
//! may nest ten thousand boxes or more, and the thread layout runs on is the host's, of a size
//! phai-layout does not know. So each step down the tree (`deeper`, called where layout,
//! content sizes and inline layout go down a level) looks at how much stack this layout has
//! used: past a budget, the rest of that subtree is laid out on a new thread with a stack of
//! its own, while this one waits. Only one thread runs at a time, and the work is the same:
//! the results do not depend on where the stack was cut.
//!
//! The budget on the host's thread is `HOST_BUDGET` from where layout was entered (the first
//! `deeper` on that thread with none above it); a host on a small stack may lower it, one on a
//! large stack raise it, with `set_stack_budget`. A new thread reserves `THREAD_STACK` (address
//! space, given memory only as it is used) and goes `THREAD_BUDGET` deep. Normal pages, a few
//! hundred levels at most, never leave the host's thread.
//!
//! What phai-layout keeps per thread (the hosts lent to layout, grid tracks and flex gaps a
//! host asked for, multicol side data) goes with the work to the new thread and comes back
//! with it. A host's own thread-local state does not: a `LayoutHost` called for a box deeper
//! than the budget is called on the new thread (host.rs).

use std::cell::Cell;

/// How much stack layout may use on the host's thread before it goes on on a new thread.
pub const HOST_BUDGET: usize = 512 << 10;
/// The stack a new thread reserves.
const THREAD_STACK: usize = 256 << 20;
/// How deep a new thread goes before the next: room for the deepest single step under it.
const THREAD_BUDGET: usize = THREAD_STACK - (16 << 20);

thread_local! {
    /// The stack address where this thread's budget is counted from (0: layout not entered).
    static BASE: Cell<usize> = const { Cell::new(0) };
    /// The budget, in bytes.
    static BUDGET: Cell<usize> = const { Cell::new(HOST_BUDGET) };
}

/// Set how much stack layout may use on this thread from where it is entered, before it lays
/// out deeper boxes on threads of its own; for a host whose layout thread has a known stack
/// (leave a margin for the host's own frames above and below layout's).
pub fn set_stack_budget(bytes: usize) {
    BUDGET.with(|b| b.set(bytes.max(64 << 10)));
}

/// The address of a local: how far down the stack this call is.
#[inline(always)]
fn here() -> usize {
    let probe = 0u8;
    std::hint::black_box(&probe) as *const u8 as usize
}

/// Run `f`, one step deeper in the tree: on this thread while the budget lasts, otherwise on
/// a new thread with a stack of its own (this thread waits).
#[inline]
pub(crate) fn deeper<R>(f: impl FnOnce() -> R) -> R {
    let at = here();
    let base = BASE.with(Cell::get);
    if base == 0 {
        // Layout entered here: count from this frame, and forget it when this step ends.
        BASE.with(|b| b.set(at));
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                BASE.with(|b| b.set(0));
            }
        }
        let _reset = Reset;
        return f();
    }
    // Stacks grow down on every target Rust supports for layout; a frame above the base (a
    // later entry from a shallower frame) counts as nothing used.
    let used = base.saturating_sub(at);
    if used < BUDGET.with(Cell::get) {
        return f();
    }
    on_new_thread(f)
}

/// Something moved to the new thread while this one waits for it. The tree, the host and the
/// results hold cells: they are not `Send`, because two threads must not use them at once.
/// Here only one runs at a time: this thread does nothing until the new one has ended
/// (`join`), and the thread start and join order every access before and after.
struct Handoff<T>(T);
// SAFETY: see above; the value is used by one thread at a time, handed over at spawn and
// handed back at join.
unsafe impl<T> Send for Handoff<T> {}

#[cold]
#[inline(never)]
fn on_new_thread<R>(f: impl FnOnce() -> R) -> R {
    let state = Handoff(crate::host::take_thread_state());
    let job = Handoff(f);
    let out = std::thread::scope(|s| {
        std::thread::Builder::new()
            .name("phai-layout deep".into())
            .stack_size(THREAD_STACK)
            .spawn_scoped(s, move || {
                let job = job;
                let state = state;
                crate::host::put_thread_state(state.0);
                BUDGET.with(|b| b.set(THREAD_BUDGET));
                BASE.with(|b| b.set(here()));
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job.0));
                Handoff((r, crate::host::take_thread_state()))
            })
            .expect("phai-layout: a thread for a deep tree")
            .join()
    });
    match out {
        Ok(Handoff((r, state))) => {
            crate::host::put_thread_state(state);
            match r {
                Ok(v) => v,
                Err(p) => std::panic::resume_unwind(p),
            }
        }
        // The thread itself failed outside `f` (it catches `f`'s panic): nothing to put back.
        Err(p) => std::panic::resume_unwind(p),
    }
}
