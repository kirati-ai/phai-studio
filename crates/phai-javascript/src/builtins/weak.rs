//! WeakMap (24.3), WeakSet (24.4), WeakRef (26.1) and FinalizationRegistry (26.2).
//!
//! What they hold weakly the collector does not trace (gc.rs's `mark` treats a WeakMap's entries
//! as ephemerons: a value lives only while its key does, found in time linear in the entries).
//! After marking, `prune` drops the entries whose keys died, clears dead WeakRefs, and moves a
//! FinalizationRegistry's dead cells' held values to its `dead` list; a cleanup job then calls
//! its callback with each (HostEnqueueFinalizationRegistryCleanupJob, 9.13).
//!
//! Keys are objects and symbols that are not in the global registry (CanBeHeldWeakly, 9.13).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::collections::HashMap;

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::{Handle, ObjRef};
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// A WeakMap's or WeakSet's entries, by the key's cell (a Handle names one cell for its life).
#[derive(Default)]
pub struct WeakData {
    pub map: HashMap<Handle, Value>,
}

/// A FinalizationRegistry's [[Cells]], [[CleanupCallback]], and the held values whose targets
/// died, waiting for the cleanup job.
pub struct Registry {
    pub callback: Value,
    pub cells: Vec<Cell>,
    pub dead: Vec<Value>,
}

pub struct Cell {
    pub target: Handle,
    pub held: Value,
    pub token: Option<Handle>,
}

impl Registry {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        self.callback.trace(out);
        for c in &self.cells {
            c.held.trace(out);
        }
        for v in &self.dead {
            v.trace(out);
        }
    }
}

/// The cell a weakly held value names: an object or a symbol.
pub(crate) fn weak_handle(v: Value) -> Option<Handle> {
    match v {
        Value::Object(o) => Some(o.0),
        Value::Symbol(s) => Some(s.0),
        _ => None,
    }
}

/// CanBeHeldWeakly (9.13).
pub(crate) fn can_be_held_weakly(agent: &Agent, v: Value) -> Option<Handle> {
    match v {
        Value::Object(o) => Some(o.0),
        Value::Symbol(s) if !agent.symbol_keys.contains_key(&s) => Some(s.0),
        _ => None,
    }
}

// ---------------------------------------------------------------------------- WeakMap, WeakSet

fn weak_data<'a>(agent: &'a mut Agent, this: Value, set: bool, method: &str) -> JsResult<&'a mut WeakData> {
    let ok = matches!(this, Value::Object(o) if match &agent.heap.obj(o).kind {
        ObjectKind::WeakMap(_) => !set,
        ObjectKind::WeakSet(_) => set,
        _ => false,
    });
    if !ok {
        let what = if set { "WeakSet" } else { "WeakMap" };
        return Err(agent.type_error(&format!("{what}.prototype.{method} called on an incompatible receiver")));
    }
    let Value::Object(o) = this else { unreachable!() };
    match &mut agent.heap.obj_mut(o).kind {
        ObjectKind::WeakMap(d) | ObjectKind::WeakSet(d) => Ok(d),
        _ => unreachable!(),
    }
}

fn weak_ctor(agent: &mut Agent, args: &[Value], nt: Option<ObjRef>, set: bool) -> JsResult<Value> {
    let what = if set { "WeakSet" } else { "WeakMap" };
    let Some(nt) = nt else { return Err(agent.type_error(&format!("Constructor {what} requires 'new'"))) };
    let fallback = if set { agent.intrinsics.weak_set_prototype } else { agent.intrinsics.weak_map_prototype };
    let proto = super::array::proto_from_ctor(agent, Some(nt), fallback)?;
    let kind = if set { ObjectKind::WeakSet(WeakData::default()) } else { ObjectKind::WeakMap(WeakData::default()) };
    let o = agent.new_object_of(Some(proto), kind);
    super::collections::add_entries_from(agent, o, arg(args, 0), set)?;
    Ok(Value::Object(o))
}

fn weak_map_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    weak_ctor(agent, args, nt, false)
}
fn weak_set_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    weak_ctor(agent, args, nt, true)
}

fn wm_get(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let k = can_be_held_weakly(agent, arg(args, 0));
    let d = weak_data(agent, this, false, "get")?;
    Ok(k.and_then(|k| d.map.get(&k).copied()).unwrap_or(Value::Undefined))
}

fn wm_set(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    weak_data(agent, this, false, "set")?;
    let Some(k) = can_be_held_weakly(agent, arg(args, 0)) else {
        return Err(agent.type_error("WeakMap key must be an object or a non-registered symbol"));
    };
    weak_data(agent, this, false, "set")?.map.insert(k, arg(args, 1));
    Ok(this)
}

/// WeakMap.prototype.getOrInsert (upsert, ES2026).
fn wm_get_or_insert(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    weak_data(agent, this, false, "getOrInsert")?;
    let Some(k) = can_be_held_weakly(agent, arg(args, 0)) else {
        return Err(agent.type_error("WeakMap key must be an object or a non-registered symbol"));
    };
    let d = weak_data(agent, this, false, "getOrInsert")?;
    Ok(*d.map.entry(k).or_insert(arg(args, 1)))
}

/// WeakMap.prototype.getOrInsertComputed (upsert, ES2026).
fn wm_get_or_insert_computed(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    weak_data(agent, this, false, "getOrInsertComputed")?;
    let f = arg(args, 1);
    if !agent.is_callable(f) {
        return Err(agent.type_error("WeakMap.prototype.getOrInsertComputed: the callback is not a function"));
    }
    let key = arg(args, 0);
    let Some(k) = can_be_held_weakly(agent, key) else {
        return Err(agent.type_error("WeakMap key must be an object or a non-registered symbol"));
    };
    if let Some(v) = weak_data(agent, this, false, "getOrInsertComputed")?.map.get(&k) {
        return Ok(*v);
    }
    let v = agent.call(f, Value::Undefined, &[key])?;
    weak_data(agent, this, false, "getOrInsertComputed")?.map.insert(k, v);
    Ok(v)
}

fn ws_add(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    weak_data(agent, this, true, "add")?;
    let Some(k) = can_be_held_weakly(agent, arg(args, 0)) else {
        return Err(agent.type_error("WeakSet value must be an object or a non-registered symbol"));
    };
    weak_data(agent, this, true, "add")?.map.insert(k, Value::Undefined);
    Ok(this)
}

fn weak_has(agent: &mut Agent, this: Value, args: &[Value], set: bool) -> JsResult<Value> {
    let k = can_be_held_weakly(agent, arg(args, 0));
    let d = weak_data(agent, this, set, "has")?;
    Ok(Value::Bool(k.is_some_and(|k| d.map.contains_key(&k))))
}

fn weak_delete(agent: &mut Agent, this: Value, args: &[Value], set: bool) -> JsResult<Value> {
    let k = can_be_held_weakly(agent, arg(args, 0));
    let d = weak_data(agent, this, set, "delete")?;
    Ok(Value::Bool(k.is_some_and(|k| d.map.remove(&k).is_some())))
}

fn wm_has(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    weak_has(agent, this, args, false)
}
fn ws_has(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    weak_has(agent, this, args, true)
}
fn wm_delete(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    weak_delete(agent, this, args, false)
}
fn ws_delete(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    weak_delete(agent, this, args, true)
}

// ---------------------------------------------------------------------------- WeakRef

fn weak_ref_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor WeakRef requires 'new'")) };
    let target = arg(args, 0);
    if can_be_held_weakly(agent, target).is_none() {
        return Err(agent.type_error("WeakRef: target must be an object or a non-registered symbol"));
    }
    let fallback = agent.intrinsics.weak_ref_prototype;
    let proto = super::array::proto_from_ctor(agent, Some(nt), fallback)?;
    agent.kept_objects.push(target);
    Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::WeakRef(Some(target)))))
}

/// WeakRef.prototype.deref (26.1.3.2): the target, kept alive to the end of this job.
fn deref(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let t = match this {
        Value::Object(o) => match agent.heap.obj(o).kind {
            ObjectKind::WeakRef(t) => t,
            _ => return Err(agent.type_error("WeakRef.prototype.deref called on an incompatible receiver")),
        },
        _ => return Err(agent.type_error("WeakRef.prototype.deref called on an incompatible receiver")),
    };
    match t {
        Some(v) => {
            agent.kept_objects.push(v);
            Ok(v)
        }
        None => Ok(Value::Undefined),
    }
}

// ---------------------------------------------------------------------------- FinalizationRegistry

fn registry_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor FinalizationRegistry requires 'new'")) };
    let callback = arg(args, 0);
    if !agent.is_callable(callback) {
        return Err(agent.type_error("FinalizationRegistry: the cleanup callback is not a function"));
    }
    let fallback = agent.intrinsics.finalization_registry_prototype;
    let proto = super::array::proto_from_ctor(agent, Some(nt), fallback)?;
    let r = Registry { callback, cells: Vec::new(), dead: Vec::new() };
    Ok(Value::Object(agent.new_object_of(Some(proto), ObjectKind::FinalizationRegistry(Box::new(r)))))
}

fn registry<'a>(agent: &'a mut Agent, this: Value, method: &str) -> JsResult<&'a mut Registry> {
    let ok = matches!(this, Value::Object(o) if matches!(agent.heap.obj(o).kind, ObjectKind::FinalizationRegistry(_)));
    if !ok {
        return Err(agent.type_error(&format!("FinalizationRegistry.prototype.{method} called on an incompatible receiver")));
    }
    let Value::Object(o) = this else { unreachable!() };
    match &mut agent.heap.obj_mut(o).kind {
        ObjectKind::FinalizationRegistry(r) => Ok(r),
        _ => unreachable!(),
    }
}

/// FinalizationRegistry.prototype.register (26.2.3.2).
fn register(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    registry(agent, this, "register")?;
    let (target, held, token) = (arg(args, 0), arg(args, 1), arg(args, 2));
    let Some(t) = can_be_held_weakly(agent, target) else {
        return Err(agent.type_error("FinalizationRegistry.prototype.register: invalid target"));
    };
    if agent.same_value(target, held) {
        return Err(agent.type_error("FinalizationRegistry.prototype.register: target and held value must not be the same"));
    }
    let token = match can_be_held_weakly(agent, token) {
        Some(h) => Some(h),
        None if token.is_undefined() => None,
        None => return Err(agent.type_error("FinalizationRegistry.prototype.register: invalid unregister token")),
    };
    registry(agent, this, "register")?.cells.push(Cell { target: t, held, token });
    Ok(Value::Undefined)
}

/// FinalizationRegistry.prototype.unregister (26.2.3.3).
fn unregister(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    registry(agent, this, "unregister")?;
    let Some(t) = can_be_held_weakly(agent, arg(args, 0)) else {
        return Err(agent.type_error("FinalizationRegistry.prototype.unregister: invalid unregister token"));
    };
    let r = registry(agent, this, "unregister")?;
    let before = r.cells.len();
    r.cells.retain(|c| c.token != Some(t));
    Ok(Value::Bool(r.cells.len() != before))
}

/// The cleanup job (CleanupFinalizationRegistry 9.13): the callback with each held value whose
/// target died; on a throw the rest wait for the next job.
pub(crate) fn cleanup(agent: &mut Agent, o: ObjRef) -> JsResult<()> {
    loop {
        let (callback, held) = match &mut agent.heap.obj_mut(o).kind {
            ObjectKind::FinalizationRegistry(r) => match r.dead.pop() {
                Some(h) => (r.callback, h),
                None => return Ok(()),
            },
            _ => return Ok(()),
        };
        agent.call(callback, Value::Undefined, &[held])?;
    }
}

fn tag(agent: &mut Agent, o: ObjRef, text: &str) {
    let k = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let t = agent.string(text);
    agent.heap.own_put(o, k, Attrs::data(false, false, true), PropValue::Data(t));
}

fn class(agent: &mut Agent, g: ObjRef, name: &str, ctor: NativeFn, len: u32, methods: &[(&str, NativeFn, u32)]) -> ObjRef {
    let op = agent.intrinsics.object_prototype;
    let p = agent.new_object(Some(op));
    let c = agent.new_native_function(ctor, name, len, true);
    agent.link_constructor(c, p);
    for (n, f, l) in methods {
        agent.define_builtin(p, n, *f, *l);
    }
    tag(agent, p, name);
    agent.define_value(g, name, Value::Object(c), Attrs::data(true, false, true));
    p
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    agent.intrinsics.weak_map_prototype = class(
        agent,
        g,
        "WeakMap",
        weak_map_ctor,
        0,
        &[
            ("delete", wm_delete, 1),
            ("get", wm_get, 1),
            ("getOrInsert", wm_get_or_insert, 2),
            ("getOrInsertComputed", wm_get_or_insert_computed, 2),
            ("has", wm_has, 1),
            ("set", wm_set, 2),
        ],
    );
    agent.intrinsics.weak_set_prototype =
        class(agent, g, "WeakSet", weak_set_ctor, 0, &[("add", ws_add, 1), ("delete", ws_delete, 1), ("has", ws_has, 1)]);
    agent.intrinsics.weak_ref_prototype = class(agent, g, "WeakRef", weak_ref_ctor, 1, &[("deref", deref, 0)]);
    agent.intrinsics.finalization_registry_prototype = class(
        agent,
        g,
        "FinalizationRegistry",
        registry_ctor,
        1,
        &[("register", register, 2), ("unregister", unregister, 1)],
    );
}
