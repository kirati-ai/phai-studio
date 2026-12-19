//! The heap and its garbage collector (จ1).
//!
//! Every value that lives on the heap (a string, a symbol, a BigInt, an object, a shape) is a
//! [`Cell`] in one vector of slots, and is reached through a [`Handle`]: the slot's index and the
//! slot's generation. A handle is plain data (`Copy`), so the engine needs no `unsafe` and no
//! reference counting; the generation makes a handle to a freed and reused slot detectable.
//!
//! Collection is mark and sweep, at safe points only: allocation never collects. The one who runs
//! code (the interpreter, จ2) calls [`Heap::collect`] where every value it still needs is in a
//! place it names as a root (its stack, its frames); native code between two safe points may hold
//! handles in Rust locals freely. Embedders hold values across safe points with [`Heap::add_root`].
//!
//! Marking walks an explicit work list, never the Rust stack: a linked list of a million objects
//! is marked without recursion. Two tables are weak: interned strings (the atoms property keys
//! use) and shapes' transitions; after marking, their dead entries are dropped, so neither grows
//! past what is alive.

use std::collections::HashMap;

use super::object::{ObjectData, ObjectKind};
use super::shape::ShapeData;
use super::string::JsString;
use super::value::Value;
use crate::bigint::BigInt;

/// A cell's place in the heap: its slot and the slot's generation when it was allocated.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Handle {
    pub(crate) index: u32,
    pub(crate) gen: u32,
}

impl Handle {
    /// The slot's index: with [`Handle::generation`], what a host may keep as plain bits (an
    /// embedding's pointer-sized id, จ7) and give back to [`Heap::find`].
    pub fn index(self) -> u32 {
        self.index
    }

    /// The slot's generation when the cell was made.
    pub fn generation(self) -> u32 {
        self.gen
    }
}

macro_rules! typed_ref {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub struct $name(pub(crate) Handle);
        impl $name {
            pub fn handle(self) -> Handle {
                self.0
            }
        }
    };
}

typed_ref!(
    /// A String value (6.1.4) on the heap.
    StrRef
);
typed_ref!(
    /// A Symbol value (6.1.5).
    SymRef
);
typed_ref!(
    /// A BigInt value (6.1.6.2).
    BigRef
);
typed_ref!(
    /// An Object (6.1.7).
    ObjRef
);
typed_ref!(
    /// A shape: the layout of an object's named properties (see shape.rs).
    ShapeRef
);
typed_ref!(
    /// An environment record (9.1, vm/env.rs).
    EnvRef
);

/// A Symbol's one field, [[Description]] (6.1.5).
#[derive(Debug)]
pub struct SymbolData {
    pub description: Option<StrRef>,
}

/// What a slot holds.
pub(crate) enum Cell {
    /// An empty slot: the next empty slot's index, or [`NONE`].
    Free(u32),
    String(JsString),
    Symbol(SymbolData),
    BigInt(BigInt),
    Object(ObjectData),
    Shape(ShapeData),
    Env(crate::vm::env::EnvData),
}

const NONE: u32 = u32::MAX;

struct Slot {
    gen: u32,
    mark: bool,
    /// When the cell was made ([`Heap::serial`] then): what a nested run must not free.
    born: u64,
    cell: Cell,
}

/// A value kept alive across collections until [`Heap::remove_root`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RootId(u32);

/// What the collector has done, for tests and for tuning.
#[derive(Clone, Copy, Default, Debug)]
pub struct GcStats {
    pub collections: u64,
    pub freed: u64,
    /// Cells alive after the last collection.
    pub live: usize,
    /// About how many bytes they hold (their slots and what they own).
    pub live_bytes: usize,
}

/// Collect when this many bytes have been allocated since the last collection, at least.
const MIN_GC_BYTES: usize = 4 << 20;

pub struct Heap {
    /// The running realm: every object made is of it (its [[Realm]] if it is a function).
    pub(crate) current_realm: u16,
    slots: Vec<Slot>,
    free_head: u32,
    /// Slots in use (alive, or dead and not yet swept).
    in_use: usize,
    /// Bytes allocated since the last collection (about), and the amount that asks for one.
    since_bytes: usize,
    next_bytes: usize,
    roots: Vec<Option<Value>>,
    free_roots: Vec<u32>,
    /// Interned strings by the hash of their code units (weak).
    pub(crate) atoms: HashMap<u64, Vec<StrRef>>,
    pub stats: GcStats,
    /// FinalizationRegistries with held values waiting for their cleanup job (the agent queues
    /// one job for each).
    pub(crate) finalize: Vec<ObjRef>,
    /// Host objects the last collection freed: the agent tells each value once the heap is whole.
    pub(crate) dead_hosts: Vec<(ObjRef, std::rc::Rc<dyn crate::host::HostObject>)>,
    /// The most bytes the live cells may hold (about); `None`: no limit.
    pub limit_bytes: Option<usize>,
    /// Cells made so far: the next cell's birth.
    serial: u64,
    /// The births at which the running nested runs began (innermost last): see [`Heap::enter_nested`].
    nested: Vec<u64>,
}

impl Default for Heap {
    fn default() -> Self {
        Heap::new()
    }
}

impl Heap {
    pub fn new() -> Heap {
        Heap {
            slots: Vec::new(),
            free_head: NONE,
            in_use: 0,
            since_bytes: 0,
            next_bytes: MIN_GC_BYTES,
            roots: Vec::new(),
            free_roots: Vec::new(),
            atoms: HashMap::new(),
            stats: GcStats::default(),
            finalize: Vec::new(),
            dead_hosts: Vec::new(),
            limit_bytes: None,
            serial: 0,
            nested: Vec::new(),
            current_realm: 0,
        }
    }

    /// The value whose cell is at slot `index`, if that cell is a string, symbol, BigInt or
    /// object and the low `gen_bits` bits of its generation are `gen_low`: how a host turns the
    /// bits it kept (`Handle::index`, `Handle::generation`) back into a value. A freed slot, or one
    /// reused since (another generation), gives None, so a stale id is seen, not followed.
    pub fn find(&self, index: u32, gen_low: u32, gen_bits: u32) -> Option<Value> {
        let slot = self.slots.get(index as usize)?;
        let mask = if gen_bits >= 32 { u32::MAX } else { (1u32 << gen_bits) - 1 };
        if slot.gen & mask != gen_low & mask {
            return None;
        }
        let h = Handle { index, gen: slot.gen };
        match &slot.cell {
            Cell::String(_) => Some(Value::String(StrRef(h))),
            Cell::Symbol(_) => Some(Value::Symbol(SymRef(h))),
            Cell::BigInt(_) => Some(Value::BigInt(BigRef(h))),
            Cell::Object(_) => Some(Value::Object(ObjRef(h))),
            Cell::Free(_) | Cell::Shape(_) | Cell::Env(_) => None,
        }
    }

    pub(crate) fn alloc(&mut self, cell: Cell) -> Handle {
        self.since_bytes += cell_bytes(&cell);
        self.in_use += 1;
        if self.free_head != NONE {
            let index = self.free_head;
            let slot = &mut self.slots[index as usize];
            self.free_head = match slot.cell {
                Cell::Free(next) => next,
                _ => unreachable!("the free list points at a used slot"),
            };
            slot.cell = cell;
            slot.mark = false;
            slot.born = self.serial;
            self.serial += 1;
            return Handle { index, gen: slot.gen };
        }
        let index = self.slots.len() as u32;
        assert!(index != NONE, "heap full: 2^32 - 1 cells");
        self.slots.push(Slot { gen: 0, mark: false, born: self.serial, cell });
        self.serial += 1;
        Handle { index, gen: 0 }
    }

    /// The cell `h` names. A handle to a freed slot is an engine bug: it panics with "stale handle".
    pub(crate) fn cell(&self, h: Handle) -> &Cell {
        match self.slots.get(h.index as usize) {
            Some(s) if s.gen == h.gen && !matches!(s.cell, Cell::Free(_)) => &s.cell,
            _ => panic!("stale handle {:?}", h),
        }
    }

    pub(crate) fn cell_mut(&mut self, h: Handle) -> &mut Cell {
        match self.slots.get_mut(h.index as usize) {
            Some(s) if s.gen == h.gen && !matches!(s.cell, Cell::Free(_)) => &mut s.cell,
            _ => panic!("stale handle {:?}", h),
        }
    }

    /// Every live host object, taken out of its cell (the agent is being dropped).
    pub(crate) fn take_hosts(&mut self) -> Vec<(ObjRef, std::rc::Rc<dyn crate::host::HostObject>)> {
        let mut out = std::mem::take(&mut self.dead_hosts);
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if let Cell::Object(o) = &mut slot.cell {
                if matches!(o.kind, ObjectKind::Host(_)) {
                    let ObjectKind::Host(d) = std::mem::replace(&mut o.kind, ObjectKind::Ordinary) else { unreachable!() };
                    out.push((ObjRef(Handle { index: i as u32, gen: slot.gen }), d.host));
                }
            }
        }
        out
    }

    /// Whether `h` still names a live cell (false once it has been collected).
    pub fn is_live(&self, h: Handle) -> bool {
        matches!(self.slots.get(h.index as usize), Some(s) if s.gen == h.gen && !matches!(s.cell, Cell::Free(_)))
    }

    /// Cells in use now (alive or not yet collected).
    pub fn cell_count(&self) -> usize {
        self.in_use
    }

    /// Whether enough has been allocated since the last collection for a safe point to collect.
    pub fn wants_collection(&self) -> bool {
        self.since_bytes >= self.next_bytes
            || self.limit_bytes.is_some_and(|l| self.since_bytes + self.stats.live_bytes > l)
    }

    /// Whether what one built-in call has made (it cannot collect midway) has taken the heap
    /// past twice its limit: the run is stopped as if out of memory.
    pub(crate) fn far_past_limit(&self) -> bool {
        self.limit_bytes.is_some_and(|l| self.since_bytes + self.stats.live_bytes > l.saturating_mul(2))
    }

    /// Whether what is alive after the last collection is past [`Heap::limit_bytes`].
    pub fn over_limit(&self) -> bool {
        self.limit_bytes.is_some_and(|l| self.stats.live_bytes > l)
    }

    pub fn add_root(&mut self, v: Value) -> RootId {
        match self.free_roots.pop() {
            Some(i) => {
                self.roots[i as usize] = Some(v);
                RootId(i)
            }
            None => {
                self.roots.push(Some(v));
                RootId(self.roots.len() as u32 - 1)
            }
        }
    }

    pub fn root(&self, id: RootId) -> Value {
        self.roots[id.0 as usize].expect("removed root")
    }

    pub fn set_root(&mut self, id: RootId, v: Value) {
        self.roots[id.0 as usize] = Some(v);
    }

    pub fn remove_root(&mut self, id: RootId) {
        if self.roots[id.0 as usize].take().is_some() {
            self.free_roots.push(id.0);
        }
    }

    /// A run of the loop begins that Rust code below it waits on (a built-in calling back into
    /// JS, a getter, a generator resumed by `next()`): until [`Heap::leave_nested`], no cell
    /// made before now is freed. Whatever that Rust code holds in its locals (a new array that
    /// `map` fills, the operands of `+` while `valueOf` runs) was got before the run began, so
    /// it stays alive without each place rooting it; what the run itself makes is collected as
    /// always, so a long callback loop does not grow.
    pub(crate) fn enter_nested(&mut self) {
        self.nested.push(self.serial);
    }

    pub(crate) fn leave_nested(&mut self) {
        self.nested.pop();
    }

    /// Collects everything not reachable from the persistent roots, `extra`, and what `more` pushes.
    pub fn collect(&mut self, extra: &[Value], more: &mut dyn FnMut(&mut Vec<Handle>)) {
        let mut work: Vec<Handle> = Vec::new();
        if let Some(&before) = self.nested.last() {
            for (i, slot) in self.slots.iter().enumerate() {
                if slot.born < before && !matches!(slot.cell, Cell::Free(_)) {
                    work.push(Handle { index: i as u32, gen: slot.gen });
                }
            }
        }
        for v in self.roots.iter().flatten().chain(extra.iter()) {
            v.trace(&mut work);
        }
        more(&mut work);
        work.extend(self.finalize.iter().map(|r| r.0));
        self.mark(work);
        self.prune_weak();
        self.sweep();
    }

    /// Marks what `work` reaches. A WeakMap's entry is an ephemeron: its value is marked once
    /// its key is, whichever is reached first (an entry whose key is not marked yet waits under
    /// that key), so a chain of them costs one pass, not one pass per link.
    fn mark(&mut self, mut work: Vec<Handle>) {
        let epoch = self.stats.collections + 1;
        let mut waiting: HashMap<Handle, Vec<Handle>> = HashMap::new();
        let mut entries: Vec<(Handle, Value)> = Vec::new();
        let mut ids: Vec<(u32, u32, u32)> = Vec::new();
        while let Some(h) = work.pop() {
            let Some(slot) = self.slots.get_mut(h.index as usize) else { continue };
            if slot.gen != h.gen || slot.mark || matches!(slot.cell, Cell::Free(_)) {
                continue;
            }
            slot.mark = true;
            slot.cell.trace(&mut work, epoch);
            let mut host = None;
            if let Cell::Object(o) = &slot.cell {
                match &o.kind {
                    ObjectKind::WeakMap(d) => entries.extend(d.map.iter().map(|(k, v)| (*k, *v))),
                    ObjectKind::Host(d) => host = Some(d.host.clone()),
                    _ => {}
                }
            }
            if let Some(host) = host {
                host.trace(&mut crate::host::Tracer { out: &mut work, ids: &mut ids });
                self.resolve_ids(&mut ids, &mut work);
            }
            if !waiting.is_empty() {
                if let Some(values) = waiting.remove(&h) {
                    work.extend(values);
                }
            }
            for (k, v) in entries.drain(..) {
                let mut vs = Vec::new();
                v.trace(&mut vs);
                if vs.is_empty() {
                    continue;
                }
                if self.marked(k) {
                    work.extend(vs);
                } else {
                    waiting.entry(k).or_default().extend(vs);
                }
            }
        }
    }

    /// The cells a host named by the bits it kept (`host::Tracer::id`), as handles.
    pub(crate) fn resolve_ids(&self, ids: &mut Vec<(u32, u32, u32)>, out: &mut Vec<Handle>) {
        for (index, gen_low, gen_bits) in ids.drain(..) {
            if let Some(v) = self.find(index, gen_low, gen_bits) {
                v.trace(out);
            }
        }
    }

    fn marked(&self, h: Handle) -> bool {
        matches!(self.slots.get(h.index as usize), Some(s) if s.gen == h.gen && s.mark)
    }

    /// Drops the weak tables' entries whose cells were not marked: interned strings, shape
    /// transitions, WeakMap / WeakSet entries, WeakRef targets, FinalizationRegistry cells.
    fn prune_weak(&mut self) {
        for i in 0..self.slots.len() {
            if !self.slots[i].mark {
                continue;
            }
            let Cell::Object(o) = &self.slots[i].cell else { continue };
            if !matches!(
                o.kind,
                ObjectKind::WeakMap(_) | ObjectKind::WeakSet(_) | ObjectKind::WeakRef(_) | ObjectKind::FinalizationRegistry(_)
            ) {
                continue;
            }
            let Cell::Object(o) = &mut self.slots[i].cell else { unreachable!() };
            let mut kind = std::mem::replace(&mut o.kind, ObjectKind::Ordinary);
            let mut newly_dead = false;
            match &mut kind {
                ObjectKind::WeakMap(d) | ObjectKind::WeakSet(d) => d.map.retain(|k, _| self.marked(*k)),
                ObjectKind::WeakRef(t) => {
                    if t.and_then(crate::builtins::weak::weak_handle).is_some_and(|h| !self.marked(h)) {
                        *t = None;
                    }
                }
                ObjectKind::FinalizationRegistry(r) => {
                    let had = r.dead.len();
                    let mut keep = Vec::with_capacity(r.cells.len());
                    for mut c in std::mem::take(&mut r.cells) {
                        if !self.marked(c.target) {
                            r.dead.push(c.held);
                            continue;
                        }
                        if c.token.is_some_and(|t| !self.marked(t)) {
                            c.token = None;
                        }
                        keep.push(c);
                    }
                    r.cells = keep;
                    newly_dead = had == 0 && !r.dead.is_empty();
                }
                _ => unreachable!(),
            }
            let gen = self.slots[i].gen;
            let Cell::Object(o) = &mut self.slots[i].cell else { unreachable!() };
            o.kind = kind;
            if newly_dead {
                self.finalize.push(ObjRef(Handle { index: i as u32, gen }));
            }
        }
        let mut atoms = std::mem::take(&mut self.atoms);
        atoms.retain(|_, list| {
            list.retain(|s| self.marked(s.0));
            !list.is_empty()
        });
        self.atoms = atoms;
        for i in 0..self.slots.len() {
            if !self.slots[i].mark {
                continue;
            }
            let Cell::Shape(shape) = &mut self.slots[i].cell else { continue };
            if shape.transitions.is_empty() {
                continue;
            }
            let mut t = std::mem::take(&mut shape.transitions);
            t.retain(|_, child| self.marked(child.0));
            t.shrink_to_fit();
            let Cell::Shape(shape) = &mut self.slots[i].cell else { unreachable!() };
            shape.transitions = t;
        }
    }

    fn sweep(&mut self) {
        let mut free_head = NONE;
        let (mut live, mut live_bytes, mut freed) = (0usize, 0usize, 0u64);
        // From the top down, so the free list hands out low slots first.
        for i in (0..self.slots.len()).rev() {
            let slot = &mut self.slots[i];
            if matches!(slot.cell, Cell::Free(_)) {
                slot.cell = Cell::Free(free_head);
                free_head = i as u32;
            } else if slot.mark {
                slot.mark = false;
                live += 1;
                live_bytes += cell_bytes(&slot.cell);
            } else {
                let dead = std::mem::replace(&mut slot.cell, Cell::Free(free_head));
                if let Cell::Object(ObjectData { kind: ObjectKind::Host(d), .. }) = dead {
                    self.dead_hosts.push((ObjRef(Handle { index: i as u32, gen: slot.gen }), d.host));
                }
                slot.gen = slot.gen.wrapping_add(1);
                free_head = i as u32;
                freed += 1;
            }
        }
        self.free_head = free_head;
        self.in_use = live;
        self.since_bytes = 0;
        self.next_bytes = live_bytes.max(MIN_GC_BYTES);
        self.stats.collections += 1;
        self.stats.freed += freed;
        self.stats.live = live;
        self.stats.live_bytes = live_bytes;
    }
}

/// About how many bytes a cell holds: its slot and what it owns outside it.
fn cell_bytes(cell: &Cell) -> usize {
    std::mem::size_of::<Slot>()
        + match cell {
            Cell::String(s) => s.owned_bytes(),
            Cell::BigInt(b) => b.bit_length() as usize / 8,
            Cell::Object(o) => o.owned_bytes(),
            Cell::Shape(s) => s.transitions.len() * 32,
            Cell::Env(e) => e.owned_bytes(),
            Cell::Free(_) | Cell::Symbol(_) => 0,
        }
}

impl Cell {
    /// Pushes the handles this cell holds strongly. `epoch` names this collection (compiled code
    /// shared by many functions is traced once in it).
    fn trace(&self, out: &mut Vec<Handle>, epoch: u64) {
        match self {
            Cell::Free(_) | Cell::BigInt(_) => {}
            Cell::String(s) => s.trace(out),
            Cell::Symbol(s) => {
                if let Some(d) = s.description {
                    out.push(d.0);
                }
            }
            Cell::Object(o) => o.trace(out, epoch),
            Cell::Shape(s) => s.trace(out),
            Cell::Env(e) => e.trace(out),
        }
    }
}

impl Value {
    /// Pushes the handle this value holds, if any.
    pub fn trace(&self, out: &mut Vec<Handle>) {
        match *self {
            Value::String(s) => out.push(s.0),
            Value::Symbol(s) => out.push(s.0),
            Value::BigInt(b) => out.push(b.0),
            Value::Object(o) => out.push(o.0),
            Value::Undefined | Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}

impl Heap {
    pub fn alloc_symbol(&mut self, description: Option<StrRef>) -> SymRef {
        SymRef(self.alloc(Cell::Symbol(SymbolData { description })))
    }

    pub fn symbol(&self, s: SymRef) -> &SymbolData {
        match self.cell(s.0) {
            Cell::Symbol(d) => d,
            _ => panic!("not a symbol"),
        }
    }

    pub fn alloc_bigint(&mut self, b: BigInt) -> BigRef {
        BigRef(self.alloc(Cell::BigInt(b)))
    }

    pub fn bigint(&self, b: BigRef) -> &BigInt {
        match self.cell(b.0) {
            Cell::BigInt(d) => d,
            _ => panic!("not a BigInt"),
        }
    }
}
