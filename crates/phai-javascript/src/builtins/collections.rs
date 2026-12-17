//! Map and Set (24.1, 24.2), and their iterators.
//!
//! Entries are kept in insertion order; a delete leaves a hole, and once the holes outnumber
//! the live entries they are cleared out, so a Map used as a queue stays the size of what it
//! holds. A compaction leaves a note of where the holes were, so an iterator (or a running
//! forEach) made before it finds its place again; a note lives only while something holds it.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). MIT licensed.

use std::collections::HashMap;
use std::sync::{Arc as Rc, Mutex};

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::{Handle, ObjRef, StrRef, SymRef};
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

/// A key by SameValueZero: strings by content (interned), -0 as +0, one NaN.
#[derive(Hash, PartialEq, Eq, Clone, Copy)]
pub enum MapKey {
    Undefined,
    Null,
    Bool(bool),
    Num(u64),
    Str(StrRef),
    Sym(SymRef),
    Obj(ObjRef),
    Big(StrRef),
}

/// A layout of the entry list; a compaction links it to the next one and the holes it cleared.
#[derive(Default)]
pub struct Layout {
    next: Mutex<Option<(Rc<Layout>, Vec<usize>)>>,
}

/// A place in the entry list, kept right across compactions.
pub struct Cursor {
    layout: Rc<Layout>,
    pos: usize,
}

impl Cursor {
    fn sync(&mut self) {
        loop {
            let step = self.layout.next.lock().unwrap().as_ref().map(|(n, holes)| (n.clone(), holes.partition_point(|&h| h < self.pos)));
            let Some((next, before)) = step else { return };
            self.pos -= before;
            self.layout = next;
        }
    }
}

type Entry = Option<(MapKey, Value, Value)>;

#[derive(Default)]
pub struct MapData {
    entries: Vec<Entry>,
    index: HashMap<MapKey, usize>,
    live: usize,
    layout: Rc<Layout>,
}

impl MapData {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        for (k, a, b) in self.entries.iter().flatten() {
            if let MapKey::Big(s) = k {
                out.push(s.0);
            }
            a.trace(out);
            b.trace(out);
        }
    }

    fn cursor(&self) -> Cursor {
        Cursor { layout: self.layout.clone(), pos: 0 }
    }

    fn next_from(&self, c: &mut Cursor) -> Option<(Value, Value)> {
        c.sync();
        while c.pos < self.entries.len() {
            let e = self.entries[c.pos];
            c.pos += 1;
            if let Some((_, k, v)) = e {
                return Some((k, v));
            }
        }
        None
    }

    /// Clears the holes out: the next layout, and the holes' places for older cursors.
    fn compact(&mut self) {
        let holes: Vec<usize> = (0..self.entries.len()).filter(|&i| self.entries[i].is_none()).collect();
        self.entries.retain(|e| e.is_some());
        self.index = self.entries.iter().enumerate().map(|(i, e)| (e.unwrap().0, i)).collect();
        let next = Rc::new(Layout::default());
        *self.layout.next.lock().unwrap() = Some((next.clone(), holes));
        self.layout = next;
    }

    fn get(&self, k: MapKey) -> Option<Value> {
        self.index.get(&k).and_then(|&i| self.entries[i]).map(|e| e.2)
    }

    fn set(&mut self, k: MapKey, key: Value, v: Value) {
        if let Some(&i) = self.index.get(&k) {
            if let Some(e) = &mut self.entries[i] {
                e.2 = v;
            }
            return;
        }
        self.index.insert(k, self.entries.len());
        self.entries.push(Some((k, key, v)));
        self.live += 1;
    }

    fn delete(&mut self, k: MapKey) -> bool {
        let Some(i) = self.index.remove(&k) else { return false };
        self.entries[i] = None;
        self.live -= 1;
        let holes = self.entries.len() - self.live;
        if holes > 16 && holes > self.live {
            self.compact();
        }
        true
    }

    fn clear(&mut self) {
        for e in &mut self.entries {
            *e = None;
        }
        self.live = 0;
        self.compact();
    }
}

/// A Map or Set iterator: its collection (none once done), its place and what it gives.
pub struct CollectionIter {
    target: Option<ObjRef>,
    cursor: Option<Cursor>,
    kind: u8,
}

impl CollectionIter {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        if let Some(t) = self.target {
            out.push(t.0);
        }
    }
}

const KEYS: u8 = 0;
const VALUES: u8 = 1;
const ENTRIES: u8 = 2;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// A new Map holding `entries` in order (Map.groupBy's result, 24.1.2.1).
pub(crate) fn new_map_from(agent: &mut Agent, entries: Vec<(MapKey, Value, Value)>) -> ObjRef {
    let mut d = MapData::default();
    for (k, key, v) in entries {
        d.set(k, key, v);
    }
    let mp = agent.intrinsics.map_prototype;
    agent.new_object_of(Some(mp), ObjectKind::Map(d))
}

/// The key and the value to store for it (CanonicalizeKeyedCollectionKey: -0 is +0).
pub(crate) fn key_of(agent: &mut Agent, v: Value) -> JsResult<(MapKey, Value)> {
    Ok(match v {
        Value::Undefined => (MapKey::Undefined, v),
        Value::Null => (MapKey::Null, v),
        Value::Bool(b) => (MapKey::Bool(b), v),
        Value::Number(n) => {
            let n = if n == 0.0 { 0.0 } else { n };
            let bits = if n.is_nan() { f64::NAN.to_bits() } else { n.to_bits() };
            (MapKey::Num(bits), Value::Number(n))
        }
        Value::String(s) => {
            let s = agent.heap.intern(s);
            (MapKey::Str(s), Value::String(s))
        }
        Value::Symbol(s) => (MapKey::Sym(s), v),
        Value::Object(o) => (MapKey::Obj(o), v),
        Value::BigInt(_) => {
            let s = agent.to_string(v)?;
            let s = agent.heap.intern(s);
            (MapKey::Big(s), v)
        }
    })
}

fn data<'a>(agent: &'a mut Agent, this: Value, set: bool, method: &str) -> JsResult<&'a mut MapData> {
    let ok = match this {
        Value::Object(o) => match &agent.heap.obj(o).kind {
            ObjectKind::Map(_) => !set,
            ObjectKind::Set(_) => set,
            _ => false,
        },
        _ => false,
    };
    if !ok {
        let what = if set { "Set" } else { "Map" };
        return Err(agent.type_error(&format!("{what}.prototype.{method} called on an incompatible receiver")));
    }
    let Value::Object(o) = this else { unreachable!() };
    match &mut agent.heap.obj_mut(o).kind {
        ObjectKind::Map(d) | ObjectKind::Set(d) => Ok(d),
        _ => unreachable!(),
    }
}

fn proto_from(agent: &mut Agent, nt: ObjRef, fallback: ObjRef) -> JsResult<ObjRef> {
    let kp = agent.names.prototype;
    Ok(match agent.get_prop(nt, kp)? {
        Value::Object(p) => p,
        _ => fallback,
    })
}

/// The constructors (24.1.1.1, 24.2.2.1): the entries of an iterable added through the new
/// object's own "set" / "add".
fn collection_ctor(agent: &mut Agent, args: &[Value], nt: Option<ObjRef>, set: bool) -> JsResult<Value> {
    let what = if set { "Set" } else { "Map" };
    let Some(nt) = nt else { return Err(agent.type_error(&format!("Constructor {what} requires 'new'"))) };
    let fallback = if set { agent.intrinsics.set_prototype } else { agent.intrinsics.map_prototype };
    let proto = proto_from(agent, nt, fallback)?;
    let kind = if set { ObjectKind::Set(MapData::default()) } else { ObjectKind::Map(MapData::default()) };
    let o = agent.new_object_of(Some(proto), kind);
    add_entries_from(agent, o, arg(args, 0), set)?;
    Ok(Value::Object(o))
}

/// The constructors' loop (24.1.1.2 AddEntriesFromIterable, and Set's): each item of the
/// iterable through the new object's own "add" (`set`) or "set"; also WeakMap's and WeakSet's.
pub(crate) fn add_entries_from(agent: &mut Agent, o: ObjRef, iterable: Value, set: bool) -> JsResult<()> {
    let what = if set { "Set" } else { "Map" };
    if iterable.is_nullish() {
        return Ok(());
    }
    let ka = agent.heap.key(if set { "add" } else { "set" });
    let adder = agent.get_prop(o, ka)?;
    if !agent.is_callable(adder) {
        return Err(agent.type_error(&format!("'{}' of the new {what} is not a function", if set { "add" } else { "set" })));
    }
    let rec = agent.get_iterator(iterable)?;
    while let Some(item) = agent.iterator_step_value(rec)? {
        let r = if set {
            agent.call(adder, Value::Object(o), &[item])
        } else {
            match item {
                Value::Object(io) => (|| {
                    let k = agent.get_prop(io, PropertyKey::Index(0))?;
                    let v = agent.get_prop(io, PropertyKey::Index(1))?;
                    agent.call(adder, Value::Object(o), &[k, v])
                })(),
                _ => Err(agent.type_error("Iterator value is not an entry object")),
            }
        };
        if let Err(e) = r {
            if !agent.vm.aborting {
                agent.iterator_close(rec, false)?;
            }
            return Err(e);
        }
    }
    Ok(())
}

fn map_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    collection_ctor(agent, args, nt, false)
}

fn set_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    collection_ctor(agent, args, nt, true)
}

fn map_get(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    data(agent, this, false, "get")?;
    let (k, _) = key_of(agent, arg(args, 0))?;
    Ok(data(agent, this, false, "get")?.get(k).unwrap_or(Value::Undefined))
}

fn map_set(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    data(agent, this, false, "set")?;
    let (k, key) = key_of(agent, arg(args, 0))?;
    data(agent, this, false, "set")?.set(k, key, arg(args, 1));
    Ok(this)
}

/// Map.prototype.getOrInsert (upsert, ES2026).
fn map_get_or_insert(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    data(agent, this, false, "getOrInsert")?;
    let (k, key) = key_of(agent, arg(args, 0))?;
    let d = data(agent, this, false, "getOrInsert")?;
    if let Some(v) = d.get(k) {
        return Ok(v);
    }
    d.set(k, key, arg(args, 1));
    Ok(arg(args, 1))
}

/// Map.prototype.getOrInsertComputed (upsert, ES2026): the callback's value is stored even if
/// the callback itself put another under the key.
fn map_get_or_insert_computed(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    data(agent, this, false, "getOrInsertComputed")?;
    let f = arg(args, 1);
    if !agent.is_callable(f) {
        return Err(agent.type_error("Map.prototype.getOrInsertComputed: the callback is not a function"));
    }
    let (k, key) = key_of(agent, arg(args, 0))?;
    if let Some(v) = data(agent, this, false, "getOrInsertComputed")?.get(k) {
        return Ok(v);
    }
    let v = agent.call(f, Value::Undefined, &[key])?;
    data(agent, this, false, "getOrInsertComputed")?.set(k, key, v);
    Ok(v)
}

fn set_add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    data(agent, this, true, "add")?;
    let (k, key) = key_of(agent, arg(args, 0))?;
    let d = data(agent, this, true, "add")?;
    if d.get(k).is_none() {
        d.set(k, key, key);
    }
    Ok(this)
}

fn has(agent: &mut Agent, this: Value, args: &[Value], set: bool) -> JsResult<Value> {
    data(agent, this, set, "has")?;
    let (k, _) = key_of(agent, arg(args, 0))?;
    Ok(Value::Bool(data(agent, this, set, "has")?.get(k).is_some()))
}

fn delete(agent: &mut Agent, this: Value, args: &[Value], set: bool) -> JsResult<Value> {
    data(agent, this, set, "delete")?;
    let (k, _) = key_of(agent, arg(args, 0))?;
    Ok(Value::Bool(data(agent, this, set, "delete")?.delete(k)))
}

fn clear(agent: &mut Agent, this: Value, set: bool) -> JsResult<Value> {
    data(agent, this, set, "clear")?.clear();
    Ok(Value::Undefined)
}

fn size(agent: &mut Agent, this: Value, set: bool) -> JsResult<Value> {
    Ok(Value::Number(data(agent, this, set, "size")?.live as f64))
}

/// forEach (24.1.3.5, 24.2.4.7): entries added during the walk are visited too.
fn for_each(agent: &mut Agent, this: Value, args: &[Value], set: bool) -> JsResult<Value> {
    let mut c = data(agent, this, set, "forEach")?.cursor();
    let f = arg(args, 0);
    if !agent.is_callable(f) {
        return Err(agent.type_error("forEach callback is not a function"));
    }
    let this_arg = arg(args, 1);
    loop {
        let Some((k, v)) = data(agent, this, set, "forEach")?.next_from(&mut c) else { break };
        agent.call(f, this_arg, &[v, k, this])?;
    }
    Ok(Value::Undefined)
}

fn make_iter(agent: &mut Agent, this: Value, set: bool, kind: u8, method: &str) -> JsResult<Value> {
    let c = data(agent, this, set, method)?.cursor();
    let Value::Object(target) = this else { unreachable!() };
    let proto = if set { agent.intrinsics.set_iterator_prototype } else { agent.intrinsics.map_iterator_prototype };
    let it = agent.new_object_of(Some(proto), ObjectKind::CollectionIter(CollectionIter { target: Some(target), cursor: Some(c), kind }));
    Ok(Value::Object(it))
}

/// %MapIteratorPrototype%.next / %SetIteratorPrototype%.next (24.1.5.2.1, 24.2.6.2.1).
fn iter_next(agent: &mut Agent, this: Value, set: bool) -> JsResult<Value> {
    let ok = matches!(this, Value::Object(o) if matches!(&agent.heap.obj(o).kind, ObjectKind::CollectionIter(i)
        if i.target.map_or(true, |t| matches!(agent.heap.obj(t).kind, ObjectKind::Set(_)) == set)));
    if !ok {
        let what = if set { "Set Iterator" } else { "Map Iterator" };
        return Err(agent.type_error(&format!("next method called on an object that is not a {what}")));
    }
    let Value::Object(it) = this else { unreachable!() };
    let (target, mut cursor, kind) = match &mut agent.heap.obj_mut(it).kind {
        ObjectKind::CollectionIter(i) => match (i.target, i.cursor.take()) {
            (Some(t), Some(c)) => (t, c, i.kind),
            _ => return Ok(agent.iter_result(Value::Undefined, true)),
        },
        _ => unreachable!(),
    };
    let next = match &agent.heap.obj(target).kind {
        ObjectKind::Map(d) | ObjectKind::Set(d) => d.next_from(&mut cursor),
        _ => None,
    };
    let Some((k, v)) = next else {
        if let ObjectKind::CollectionIter(i) = &mut agent.heap.obj_mut(it).kind {
            i.target = None;
        }
        return Ok(agent.iter_result(Value::Undefined, true));
    };
    if let ObjectKind::CollectionIter(i) = &mut agent.heap.obj_mut(it).kind {
        i.cursor = Some(cursor);
    }
    let value = match kind {
        KEYS => k,
        VALUES => v,
        _ => Value::Object(agent.create_array_from_list(&[k, v])),
    };
    Ok(agent.iter_result(value, false))
}

macro_rules! natives {
    ($($name:ident = |$a:ident, $t:ident, $args:ident| $body:expr;)*) => {
        $(fn $name($a: &mut Agent, $t: Value, $args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
            let _ = &$args;
            $body
        })*
    };
}

natives! {
    map_has = |a, t, args| has(a, t, args, false);
    set_has = |a, t, args| has(a, t, args, true);
    map_delete = |a, t, args| delete(a, t, args, false);
    set_delete = |a, t, args| delete(a, t, args, true);
    map_clear = |a, t, args| clear(a, t, false);
    set_clear = |a, t, args| clear(a, t, true);
    map_size = |a, t, args| size(a, t, false);
    set_size = |a, t, args| size(a, t, true);
    map_for_each = |a, t, args| for_each(a, t, args, false);
    set_for_each = |a, t, args| for_each(a, t, args, true);
    map_keys = |a, t, args| make_iter(a, t, false, KEYS, "keys");
    map_values = |a, t, args| make_iter(a, t, false, VALUES, "values");
    map_entries = |a, t, args| make_iter(a, t, false, ENTRIES, "entries");
    set_values = |a, t, args| make_iter(a, t, true, VALUES, "values");
    set_entries = |a, t, args| make_iter(a, t, true, ENTRIES, "entries");
    map_iter_next = |a, t, args| iter_next(a, t, false);
    set_iter_next = |a, t, args| iter_next(a, t, true);
    species = |a, t, args| { let _ = a; Ok(t) };
}

fn getter(agent: &mut Agent, o: ObjRef, key: PropertyKey, f: NativeFn, name: &str) {
    let g = agent.new_native_function(f, name, 0, false);
    agent.heap.own_put(o, key, Attrs::accessor(false, true), PropValue::Accessor { get: Some(g), set: None });
}

fn tag(agent: &mut Agent, o: ObjRef, text: &str) {
    let k = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let s = agent.string(text);
    agent.heap.own_put(o, k, Attrs::data(false, false, true), PropValue::Data(s));
}

// ---------------------------------------------------------------------------- Set methods (24.2.4)

/// GetSetRecord (24.2.1.2): the other set-like's size, has and keys.
struct SetRecord {
    set: ObjRef,
    size: f64,
    has: Value,
    keys: Value,
}

fn get_set_record(agent: &mut Agent, v: Value) -> JsResult<SetRecord> {
    let Value::Object(o) = v else { return Err(agent.type_error("the argument is not a set-like object")) };
    let ks = agent.heap.key("size");
    let raw = agent.get_prop(o, ks)?;
    let n = agent.to_number(raw)?;
    if n.is_nan() {
        return Err(agent.type_error("the set-like's size is not a number"));
    }
    let size = crate::runtime::number::to_integer_or_infinity(n);
    if size < 0.0 {
        return Err(agent.range_error("the set-like's size is negative"));
    }
    let kh = agent.heap.key("has");
    let has = agent.get_prop(o, kh)?;
    if !agent.is_callable(has) {
        return Err(agent.type_error("the set-like's has is not a function"));
    }
    let kk = agent.heap.key("keys");
    let keys = agent.get_prop(o, kk)?;
    if !agent.is_callable(keys) {
        return Err(agent.type_error("the set-like's keys is not a function"));
    }
    Ok(SetRecord { set: o, size, has, keys })
}

/// GetIteratorFromMethod-like GetKeysIterator (24.2.1.3).
fn keys_iterator(agent: &mut Agent, r: &SetRecord) -> JsResult<ObjRef> {
    let it = agent.call(r.keys, Value::Object(r.set), &[])?;
    let Value::Object(io) = it else { return Err(agent.type_error("keys() did not return an object")) };
    let kn = agent.heap.key("next");
    let next = agent.get_prop(io, kn)?;
    if !agent.is_callable(next) {
        return Err(agent.type_error("the keys iterator's next is not a function"));
    }
    Ok(agent.new_iter_record(it, next))
}

fn this_set(agent: &mut Agent, this: Value, method: &str) -> JsResult<(ObjRef, usize)> {
    let live = data(agent, this, true, method)?.live;
    let Value::Object(o) = this else { unreachable!() };
    Ok((o, live))
}

fn set_data(agent: &mut Agent, o: ObjRef) -> &mut MapData {
    match &mut agent.heap.obj_mut(o).kind {
        ObjectKind::Set(d) => d,
        _ => unreachable!("a Set"),
    }
}

/// A copy of a set's live entries, in order.
fn copy_set(agent: &mut Agent, o: ObjRef) -> MapData {
    let mut d = MapData::default();
    for (k, key, v) in set_data(agent, o).entries.iter().flatten() {
        d.set(*k, *key, *v);
    }
    d
}

fn new_set(agent: &mut Agent, d: MapData) -> Value {
    let sp = agent.intrinsics.set_prototype;
    Value::Object(agent.new_object_of(Some(sp), ObjectKind::Set(d)))
}

/// Calls the other's has with `e`.
fn other_has(agent: &mut Agent, r: &SetRecord, e: Value) -> JsResult<bool> {
    let v = agent.call(r.has, Value::Object(r.set), &[e])?;
    Ok(agent.to_boolean(v))
}

/// The next key of the other's iterator, canonicalized (-0 is +0).
fn next_key(agent: &mut Agent, it: ObjRef) -> JsResult<Option<(MapKey, Value)>> {
    agent.native_step()?;
    match agent.iterator_step_value(it)? {
        Some(v) => Ok(Some(key_of(agent, v)?)),
        None => Ok(None),
    }
}

fn set_union(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, _) = this_set(agent, this, "union")?;
    let r = get_set_record(agent, arg(args, 0))?;
    let it = keys_iterator(agent, &r)?;
    let mut result = copy_set(agent, o);
    while let Some((k, v)) = next_key(agent, it)? {
        if result.get(k).is_none() {
            result.set(k, v, v);
        }
    }
    Ok(new_set(agent, result))
}

fn set_intersection(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, size) = this_set(agent, this, "intersection")?;
    let r = get_set_record(agent, arg(args, 0))?;
    let mut result = MapData::default();
    if size as f64 <= r.size {
        let mut c = set_data(agent, o).cursor();
        while let Some((e, _)) = set_data(agent, o).next_from(&mut c) {
            agent.native_step()?;
            if other_has(agent, &r, e)? {
                let (k, v) = key_of(agent, e)?;
                if result.get(k).is_none() {
                    result.set(k, v, v);
                }
            }
        }
    } else {
        let it = keys_iterator(agent, &r)?;
        while let Some((k, v)) = next_key(agent, it)? {
            if set_data(agent, o).get(k).is_some() && result.get(k).is_none() {
                result.set(k, v, v);
            }
        }
    }
    Ok(new_set(agent, result))
}

fn set_difference(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, size) = this_set(agent, this, "difference")?;
    let r = get_set_record(agent, arg(args, 0))?;
    let mut result = copy_set(agent, o);
    if size as f64 <= r.size {
        // The copy is walked: nothing the callbacks do can change it.
        let items: Vec<(MapKey, Value)> = result.entries.iter().flatten().map(|(k, v, _)| (*k, *v)).collect();
        for (k, e) in items {
            agent.native_step()?;
            if other_has(agent, &r, e)? {
                result.delete(k);
            }
        }
    } else {
        let it = keys_iterator(agent, &r)?;
        while let Some((k, _)) = next_key(agent, it)? {
            result.delete(k);
        }
    }
    Ok(new_set(agent, result))
}

fn set_symmetric_difference(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, _) = this_set(agent, this, "symmetricDifference")?;
    let r = get_set_record(agent, arg(args, 0))?;
    let it = keys_iterator(agent, &r)?;
    let mut result = copy_set(agent, o);
    while let Some((k, v)) = next_key(agent, it)? {
        let in_result = result.get(k).is_some();
        if set_data(agent, o).get(k).is_some() {
            if in_result {
                result.delete(k);
            }
        } else if !in_result {
            result.set(k, v, v);
        }
    }
    Ok(new_set(agent, result))
}

fn set_is_subset_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, size) = this_set(agent, this, "isSubsetOf")?;
    let r = get_set_record(agent, arg(args, 0))?;
    if size as f64 > r.size {
        return Ok(Value::Bool(false));
    }
    let mut c = set_data(agent, o).cursor();
    while let Some((e, _)) = set_data(agent, o).next_from(&mut c) {
        agent.native_step()?;
        if !other_has(agent, &r, e)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

fn set_is_superset_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, size) = this_set(agent, this, "isSupersetOf")?;
    let r = get_set_record(agent, arg(args, 0))?;
    if (size as f64) < r.size {
        return Ok(Value::Bool(false));
    }
    let it = keys_iterator(agent, &r)?;
    while let Some((k, _)) = next_key(agent, it)? {
        if set_data(agent, o).get(k).is_none() {
            agent.iterator_close(it, true)?;
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

fn set_is_disjoint_from(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, size) = this_set(agent, this, "isDisjointFrom")?;
    let r = get_set_record(agent, arg(args, 0))?;
    if size as f64 <= r.size {
        let mut c = set_data(agent, o).cursor();
        while let Some((e, _)) = set_data(agent, o).next_from(&mut c) {
            agent.native_step()?;
            if other_has(agent, &r, e)? {
                return Ok(Value::Bool(false));
            }
        }
    } else {
        let it = keys_iterator(agent, &r)?;
        while let Some((k, _)) = next_key(agent, it)? {
            if set_data(agent, o).get(k).is_some() {
                agent.iterator_close(it, true)?;
                return Ok(Value::Bool(false));
            }
        }
    }
    Ok(Value::Bool(true))
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    let op = agent.intrinsics.object_prototype;
    let ip = agent.intrinsics.iterator_prototype;
    let wc = Attrs::data(true, false, true);
    let sym_it = PropertyKey::Symbol(agent.symbols.iterator);
    let ks = PropertyKey::Symbol(agent.symbols.species);
    for set in [false, true] {
        let proto = agent.new_object_of(Some(op), ObjectKind::Ordinary);
        let iter_proto = agent.new_object_of(Some(ip), ObjectKind::Ordinary);
        let (name, ctor): (&str, NativeFn) = if set { ("Set", set_ctor) } else { ("Map", map_ctor) };
        let c = agent.new_native_function(ctor, name, 0, true);
        agent.link_constructor(c, proto);
        agent.define_value(g, name, Value::Object(c), wc);
        getter(agent, c, ks, species, "get [Symbol.species]");
        let ksize = agent.heap.key("size");
        if set {
            agent.intrinsics.set_prototype = proto;
            agent.intrinsics.set_iterator_prototype = iter_proto;
            for (n, f, len) in [("add", set_add as NativeFn, 1), ("clear", set_clear, 0), ("delete", set_delete, 1), ("entries", set_entries, 0), ("forEach", set_for_each, 1), ("has", set_has, 1)] {
                agent.define_builtin(proto, n, f, len);
            }
            getter(agent, proto, ksize, set_size, "get size");
            for (n, f) in [
                ("difference", set_difference as NativeFn),
                ("intersection", set_intersection),
                ("isDisjointFrom", set_is_disjoint_from),
                ("isSubsetOf", set_is_subset_of),
                ("isSupersetOf", set_is_superset_of),
                ("symmetricDifference", set_symmetric_difference),
                ("union", set_union),
            ] {
                agent.define_builtin(proto, n, f, 1);
            }
            let values = agent.define_builtin(proto, "values", set_values, 0);
            let kk = agent.heap.key("keys");
            agent.heap.own_put(proto, kk, wc, PropValue::Data(Value::Object(values)));
            agent.heap.own_put(proto, sym_it, wc, PropValue::Data(Value::Object(values)));
            agent.define_builtin(iter_proto, "next", set_iter_next, 0);
            tag(agent, iter_proto, "Set Iterator");
        } else {
            agent.intrinsics.map_prototype = proto;
            agent.intrinsics.map_iterator_prototype = iter_proto;
            for (n, f, len) in [("clear", map_clear as NativeFn, 0), ("delete", map_delete, 1), ("forEach", map_for_each, 1), ("get", map_get, 1), ("getOrInsert", map_get_or_insert, 2), ("getOrInsertComputed", map_get_or_insert_computed, 2), ("has", map_has, 1), ("keys", map_keys, 0), ("set", map_set, 2), ("values", map_values, 0)] {
                agent.define_builtin(proto, n, f, len);
            }
            getter(agent, proto, ksize, map_size, "get size");
            let entries = agent.define_builtin(proto, "entries", map_entries, 0);
            agent.heap.own_put(proto, sym_it, wc, PropValue::Data(Value::Object(entries)));
            agent.define_builtin(iter_proto, "next", map_iter_next, 0);
            tag(agent, iter_proto, "Map Iterator");
        }
        tag(agent, proto, name);
    }
}
