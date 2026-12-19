//! The host API (จ7): how a program that runs scripts gives them objects and functions of its
//! own. Any Phai program uses it; nothing here knows what the program is.
//!
//! - A **host function** ([`Agent::new_host_function`]) is a Rust closure a script calls, or
//!   constructs. It is told the function object, `this`, the arguments and NewTarget ([`HostCall`]).
//! - A **host object** ([`Agent::new_host_object`]) is an ordinary object that also holds a Rust
//!   value (`Rc<dyn HostObject>`). Its behaviour is that value's methods, all optional: what it
//!   keeps alive ([`HostObject::trace`]), properties made when first asked for
//!   ([`HostObject::resolve`]), being called, and being told when the object is gone
//!   ([`HostObject::finalize`]).
//! - A host object whose [`HostObject::exotic`] gives a [`HostExotic`] answers the internal
//!   methods (6.1.7.2) itself, as a Proxy does with Rust in place of the handler: a list whose
//!   items are computed, an object with named entries, a guard in front of another object.
//! - A **root tracer** ([`Agent::add_root_tracer`]) names what the host's own structures keep alive,
//!   for a host that holds many values; for a few, `Heap::add_root` is enough.
//!
//! What a host must know about the collector: it runs only at safe points, inside scripts and at
//! [`Agent::collect`], never in the middle of a host function that does not call back into the
//! engine. A value held only in a Rust local while the host calls a script from outside any
//! script must be rooted.
//!
//! An agent stays on the thread that made it: host values are `Rc`, as a program's own tree usually
//! is. A program with scripts on several threads makes an agent on each.
//!
//! The rules that keep it safe, whatever the script does:
//! - A host value is never borrowed while its method runs (it is an `Rc`, cloned first), so a
//!   method may call scripts that use, change or drop the same object.
//! - `trace` and `finalize` get no agent: they cannot run scripts or make objects. `finalize`
//!   runs after the collection, when the heap is whole again.
//! - Calls into host code count against the native depth and the stack limit, as built-ins do.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use std::any::Any;
use std::ops::ControlFlow;
use std::rc::Rc;

use crate::runtime::agent::MAX_NATIVE_DEPTH;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::shape::Attrs;
use crate::runtime::{Agent, Handle, JsResult, ObjRef, PropertyDescriptor, PropertyKey, RootId, Value};
use crate::vm::env::EnvKind;

/// One call of a host function.
pub struct HostCall<'a> {
    /// The function object called.
    pub callee: ObjRef,
    /// The `this` value; undefined for a construction.
    pub this: Value,
    pub args: &'a [Value],
    /// NewTarget: Some for `new F()`, the constructor `new` was used on (a subclass, perhaps).
    pub new_target: Option<ObjRef>,
}

impl HostCall<'_> {
    /// The argument at `i`, undefined when it was not given.
    pub fn arg(&self, i: usize) -> Value {
        self.args.get(i).copied().unwrap_or(Value::Undefined)
    }
}

/// A host function's steps.
pub type HostFn = Rc<dyn Fn(&mut Agent, &HostCall) -> JsResult<Value>>;

/// What the collector collects references into: see [`HostObject::trace`].
pub struct Tracer<'a> {
    pub(crate) out: &'a mut Vec<Handle>,
    /// Values named by the bits a host kept (`Handle::index`, `Handle::generation`).
    pub(crate) ids: &'a mut Vec<(u32, u32, u32)>,
}

impl Tracer<'_> {
    /// The host keeps `v` alive.
    pub fn value(&mut self, v: Value) {
        v.trace(self.out);
    }

    pub fn object(&mut self, o: ObjRef) {
        self.out.push(o.0);
    }

    /// The host keeps alive the cell it knows as slot `index` with the low `gen_bits` bits of its
    /// generation `gen_low` (`Heap::find`). An id of a cell that is gone keeps nothing.
    pub fn id(&mut self, index: u32, gen_low: u32, gen_bits: u32) {
        self.ids.push((index, gen_low, gen_bits));
    }
}

/// The Rust value inside a host object.
pub trait HostObject: Any {
    /// What the object is, for messages and for debugging.
    fn class_name(&self) -> &str {
        "Object"
    }

    /// Names every engine value this holds. What it does not name may be collected.
    fn trace(&self, _tracer: &mut Tracer) {}

    /// The object is gone: runs once, after the collection that freed it, or when the agent is
    /// dropped. `object` is the id it had, for the host's own tables; it is no longer live.
    fn finalize(&self, _object: ObjRef) {}

    /// Called when `key` is looked for and the object has no such own property: it may define it
    /// (a property made lazily). True when it did something, so the property is looked up again.
    /// It is not asked again for the same key while it is answering it.
    fn resolve(&self, _agent: &mut Agent, _object: ObjRef, _key: PropertyKey) -> JsResult<bool> {
        Ok(false)
    }

    /// Called before the object's keys are listed: defines the properties `resolve` would make.
    fn enumerate(&self, _agent: &mut Agent, _object: ObjRef) -> JsResult<()> {
        Ok(())
    }

    /// Whether the object is a function (`typeof` "function", callable). Fixed for its life.
    fn callable(&self) -> bool {
        false
    }

    /// Whether `new` works on it. Fixed for its life; only for one that is callable.
    fn constructor(&self) -> bool {
        false
    }

    /// [[Call]], or [[Construct]] when `call.new_target` is Some.
    fn call(&self, agent: &mut Agent, _call: &HostCall) -> JsResult<Value> {
        Err(agent.type_error("not a function"))
    }

    /// The internal methods the object answers itself; None for an ordinary one. Fixed for its life.
    fn exotic(&self) -> Option<&dyn HostExotic> {
        None
    }
}

/// The internal methods (6.1.7.2) of an exotic host object. Each one left out does what an
/// ordinary object does, with the object's own properties, through the ones given: an object that
/// answers only `get_own_property` and `own_keys` has `get`, `has` and `set` that agree with them.
///
/// The invariants of 6.1.7.3 are the host's to keep, as for any exotic object.
pub trait HostExotic {
    fn get_prototype_of(&self, agent: &mut Agent, o: ObjRef) -> JsResult<Option<ObjRef>> {
        Ok(agent.host_stored_prototype(o))
    }

    fn set_prototype_of(&self, agent: &mut Agent, o: ObjRef, proto: Option<ObjRef>) -> JsResult<bool> {
        Ok(agent.host_store_prototype(o, proto))
    }

    fn is_extensible(&self, agent: &mut Agent, o: ObjRef) -> JsResult<bool> {
        Ok(agent.heap.obj(o).extensible)
    }

    fn prevent_extensions(&self, agent: &mut Agent, o: ObjRef) -> JsResult<bool> {
        agent.heap.obj_mut(o).extensible = false;
        Ok(true)
    }

    fn get_own_property(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey) -> JsResult<Option<PropertyDescriptor>> {
        Ok(agent.host_own_property(o, key))
    }

    fn define_own_property(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey, desc: PropertyDescriptor) -> JsResult<bool> {
        Ok(agent.host_define_own_property(o, key, desc))
    }

    fn has_property(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        agent.host_has_property(o, key)
    }

    fn get(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey, receiver: Value) -> JsResult<Value> {
        agent.host_get(o, key, receiver)
    }

    fn set(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey, value: Value, receiver: Value) -> JsResult<bool> {
        agent.host_set(o, key, value, receiver)
    }

    fn delete(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        Ok(agent.host_delete(o, key))
    }

    fn own_keys(&self, agent: &mut Agent, o: ObjRef) -> JsResult<Vec<PropertyKey>> {
        Ok(agent.host_own_keys(o))
    }
}

/// What an object of kind `ObjectKind::Host` holds.
pub struct HostData {
    pub(crate) host: Rc<dyn HostObject>,
    pub(crate) callable: bool,
    pub(crate) constructor: bool,
    pub(crate) exotic: bool,
    /// The keys `resolve` is answering now: it is not asked again for them.
    pub(crate) resolving: Vec<PropertyKey>,
}

impl HostData {
    fn new(host: Rc<dyn HostObject>) -> HostData {
        let callable = host.callable();
        HostData {
            callable,
            constructor: callable && host.constructor(),
            exotic: host.exotic().is_some(),
            resolving: Vec::new(),
            host,
        }
    }
}

/// What an object of kind `ObjectKind::HostFunction` holds.
pub struct HostFunctionData {
    pub(crate) call: HostFn,
    pub(crate) constructor: bool,
    /// Values the function keeps alive, which the host reads by index.
    pub(crate) slots: Vec<Value>,
}

/// Names what the host's own structures keep alive (see [`Agent::add_root_tracer`]).
pub type RootTracer = Rc<dyn Fn(&mut Tracer)>;

/// One root tracer, to take it away again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RootTracerId(u64);

/// The host's part of the agent.
#[derive(Default)]
pub struct HostState {
    pub(crate) tracers: Vec<(RootTracerId, RootTracer)>,
    next_tracer: u64,
}

impl Agent {
    /// A function object running `call`, with its "length" and "name" (10.3.4); `constructor`:
    /// whether `new` works on it.
    pub fn new_host_function(&mut self, name: &str, length: u32, constructor: bool, call: HostFn) -> ObjRef {
        let key = self.key(name);
        self.new_host_function_for_key(key, length, constructor, call)
    }

    /// The same, named by a property key (a symbol's description in brackets, 10.2.9).
    pub fn new_host_function_for_key(&mut self, name: PropertyKey, length: u32, constructor: bool, call: HostFn) -> ObjRef {
        let text = match name {
            PropertyKey::Symbol(s) => match self.heap.symbol(s).description {
                Some(d) => format!("[{}]", self.heap.to_rust_string(d)),
                None => String::new(),
            },
            k => self.heap.key_text(k),
        };
        let proto = self.intrinsics.function_prototype;
        let data = HostFunctionData { call, constructor, slots: Vec::new() };
        let f = self.new_object_of(Some(proto), ObjectKind::HostFunction(Box::new(data)));
        let attrs = Attrs::data(false, false, true);
        let (kl, kn) = (self.names.length, self.names.name);
        self.heap.own_put(f, kl, attrs, PropValue::Data(Value::Number(length as f64)));
        let name = Value::String(self.heap.intern_str(&text));
        self.heap.own_put(f, kn, attrs, PropValue::Data(name));
        f
    }

    /// A value a host function keeps (undefined when it was never set, or `f` is not one).
    pub fn host_function_slot(&self, f: ObjRef, i: usize) -> Value {
        match &self.heap.obj(f).kind {
            ObjectKind::HostFunction(d) => d.slots.get(i).copied().unwrap_or(Value::Undefined),
            _ => Value::Undefined,
        }
    }

    /// Gives a host function a value to keep alive at `i` (below 256); false when `f` is not a
    /// host function or `i` is past the end.
    pub fn set_host_function_slot(&mut self, f: ObjRef, i: usize, v: Value) -> bool {
        let ObjectKind::HostFunction(d) = &mut self.heap.obj_mut(f).kind else { return false };
        if i >= 256 {
            return false;
        }
        if i >= d.slots.len() {
            d.slots.resize(i + 1, Value::Undefined);
        }
        d.slots[i] = v;
        true
    }

    /// An object holding `host`, with prototype `proto`.
    pub fn new_host_object(&mut self, proto: Option<ObjRef>, host: Rc<dyn HostObject>) -> ObjRef {
        self.new_object_of(proto, ObjectKind::Host(Box::new(HostData::new(host))))
    }

    /// Makes an ordinary object the engine already made (a realm's global object, above all) a
    /// host object, its properties and prototype kept. False, and nothing changed, for any other
    /// kind of object: an Array or a function cannot also be the host's.
    pub fn attach_host(&mut self, o: ObjRef, host: Rc<dyn HostObject>) -> bool {
        let kind = &mut self.heap.obj_mut(o).kind;
        if !matches!(kind, ObjectKind::Ordinary) {
            return false;
        }
        *kind = ObjectKind::Host(Box::new(HostData::new(host)));
        true
    }

    /// Gives the running realm another global `this` (9.3.3 SetRealmGlobalObject's thisValue),
    /// which `globalThis` names too. Names are still looked up in the global object itself.
    pub fn set_global_this(&mut self, this: ObjRef) -> JsResult<()> {
        let realm = self.vm.realm;
        if let EnvKind::Global { global_this, .. } = &mut self.heap.env_mut(realm.global_env).kind {
            *global_this = this;
        }
        let k = self.key("globalThis");
        self.define_property_or_throw(realm.global_object, k, PropertyDescriptor::data(Value::Object(this), true, false, true))
    }

    /// The Rust value inside a host object; None for any other object.
    pub fn host_object(&self, o: ObjRef) -> Option<Rc<dyn HostObject>> {
        match &self.heap.obj(o).kind {
            ObjectKind::Host(d) => Some(d.host.clone()),
            _ => None,
        }
    }

    /// The Rust value inside `v` when it is a host object holding a `T`: what a host function
    /// does first with its `this`.
    pub fn host_value<T: HostObject>(&self, v: Value) -> Option<Rc<T>> {
        let host = self.host_object(v.as_object()?)?;
        let any: Rc<dyn Any> = host;
        any.downcast::<T>().ok()
    }

    /// Calls `tracer` in every collection: it names what the host's structures keep alive.
    pub fn add_root_tracer(&mut self, tracer: RootTracer) -> RootTracerId {
        let id = RootTracerId(self.host.next_tracer);
        self.host.next_tracer += 1;
        self.host.tracers.push((id, tracer));
        id
    }

    /// Takes a root tracer away; nothing when it is already gone.
    pub fn remove_root_tracer(&mut self, id: RootTracerId) {
        self.host.tracers.retain(|t| t.0 != id);
    }

    /// Runs `each` on every value of `iterable`, as `for (value of iterable)` does: `Break` ends the
    /// walk and closes the iterator, an error closes it and is given back. False, with nothing run,
    /// when the value has no `Symbol.iterator`. The iterator and the value are kept alive meanwhile.
    pub fn for_each_value(
        &mut self,
        iterable: Value,
        each: &mut dyn FnMut(&mut Agent, Value) -> JsResult<ControlFlow<()>>,
    ) -> JsResult<bool> {
        if iterable.is_nullish() {
            return Ok(false);
        }
        let root = self.heap.add_root(iterable);
        let item = self.heap.add_root(Value::Undefined);
        let result = self.walk_values(iterable, root, item, each);
        self.heap.remove_root(item);
        self.heap.remove_root(root);
        result
    }

    fn walk_values(
        &mut self,
        iterable: Value,
        root: RootId,
        item: RootId,
        each: &mut dyn FnMut(&mut Agent, Value) -> JsResult<ControlFlow<()>>,
    ) -> JsResult<bool> {
        let method = self.get_v(iterable, PropertyKey::Symbol(self.symbols.iterator))?;
        if method.is_nullish() {
            return Ok(false);
        }
        if !self.is_callable(method) {
            return Err(self.type_error("object is not iterable"));
        }
        let record = self.get_iterator_from_method(iterable, method)?;
        self.heap.set_root(root, Value::Object(record));
        while let Some(v) = self.iterator_step_value(record)? {
            self.heap.set_root(item, v);
            match each(self, v) {
                Ok(ControlFlow::Continue(())) => {}
                Ok(ControlFlow::Break(())) => {
                    self.iterator_close(record, true)?;
                    break;
                }
                Err(e) => {
                    self.heap.set_root(item, e);
                    if !self.vm.aborting {
                        self.iterator_close(record, false)?;
                    }
                    return Err(e);
                }
            }
        }
        Ok(true)
    }

    // ---- defining a host's interface ----

    /// Defines `name` on `o` as a method: a host function, writable, configurable, not enumerable.
    pub fn define_host_method(&mut self, o: ObjRef, name: &str, length: u32, call: HostFn) -> JsResult<ObjRef> {
        let f = self.new_host_function(name, length, false, call);
        let key = self.key(name);
        self.define_property_or_throw(o, key, PropertyDescriptor::data(Value::Object(f), true, false, true))?;
        Ok(f)
    }

    /// Defines `name` on `o` as an accessor; without `set` an assignment is refused.
    pub fn define_host_accessor(&mut self, o: ObjRef, name: &str, get: HostFn, set: Option<HostFn>) -> JsResult<()> {
        let g = self.new_host_function(&format!("get {name}"), 0, false, get);
        let s = match set {
            Some(s) => Value::Object(self.new_host_function(&format!("set {name}"), 1, false, s)),
            None => Value::Undefined,
        };
        let key = self.key(name);
        self.define_property_or_throw(o, key, PropertyDescriptor::accessor(Value::Object(g), s, true, true))
    }

    // ---- the engine's side ----

    pub(crate) fn host_exotic(&self, o: ObjRef) -> Option<Rc<dyn HostObject>> {
        match &self.heap.obj(o).kind {
            ObjectKind::Host(d) if d.exotic => Some(d.host.clone()),
            _ => None,
        }
    }

    /// Asks an ordinary host object for a property it lacks; true when it is to be looked up again.
    pub(crate) fn host_resolve(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        let ObjectKind::Host(d) = &mut self.heap.obj_mut(o).kind else { return Ok(false) };
        if d.exotic || d.resolving.contains(&key) {
            return Ok(false);
        }
        d.resolving.push(key);
        let host = d.host.clone();
        let r = self.check_native_stack().and_then(|()| host.resolve(self, o, key));
        if let ObjectKind::Host(d) = &mut self.heap.obj_mut(o).kind {
            if let Some(i) = d.resolving.iter().rposition(|k| *k == key) {
                d.resolving.remove(i);
            }
        }
        r
    }

    pub(crate) fn host_enumerate(&mut self, o: ObjRef) -> JsResult<()> {
        match &self.heap.obj(o).kind {
            ObjectKind::Host(d) if !d.exotic => {
                let host = d.host.clone();
                self.check_native_stack()?;
                host.enumerate(self, o)
            }
            _ => Ok(()),
        }
    }

    /// Calls or constructs a host function or a callable host object; None when `f` is neither.
    pub(crate) fn host_call(&mut self, f: ObjRef, this: Value, args: &[Value], new_target: Option<ObjRef>) -> Option<JsResult<Value>> {
        enum Callee {
            Function(HostFn),
            Object(Rc<dyn HostObject>),
        }
        let callee = match &self.heap.obj(f).kind {
            ObjectKind::HostFunction(d) => Callee::Function(d.call.clone()),
            ObjectKind::Host(d) if d.callable => Callee::Object(d.host.clone()),
            _ => return None,
        };
        if let Err(e) = self.check_native_stack() {
            return Some(Err(e));
        }
        if self.native_depth >= MAX_NATIVE_DEPTH {
            return Some(Err(self.range_error("too much recursion")));
        }
        self.native_depth += 1;
        let back = self.enter_realm_of(f);
        let call = HostCall { callee: f, this, args, new_target };
        let r = match callee {
            Callee::Function(c) => c(self, &call),
            Callee::Object(o) => o.call(self, &call),
        };
        self.switch_realm(back);
        self.native_depth -= 1;
        Some(r)
    }

    // ---- an ordinary object's internal methods, through the host's where it has them ----

    /// The stored [[Prototype]], as an ordinary object answers.
    pub fn host_stored_prototype(&self, o: ObjRef) -> Option<ObjRef> {
        self.heap.obj(o).proto
    }

    /// OrdinarySetPrototypeOf (10.1.2.1) on the stored [[Prototype]].
    pub fn host_store_prototype(&mut self, o: ObjRef, proto: Option<ObjRef>) -> bool {
        self.ordinary_set_prototype_of(o, proto)
    }

    /// The own property stored in the object itself.
    pub fn host_own_property(&mut self, o: ObjRef, key: PropertyKey) -> Option<PropertyDescriptor> {
        self.own_property(o, key)
    }

    /// OrdinaryDefineOwnProperty (10.1.6.1) on the object's own storage.
    pub fn host_define_own_property(&mut self, o: ObjRef, key: PropertyKey, desc: PropertyDescriptor) -> bool {
        self.ordinary_define_own_property(o, key, desc)
    }

    /// OrdinaryDelete (10.1.10.1) on the object's own storage.
    pub fn host_delete(&mut self, o: ObjRef, key: PropertyKey) -> bool {
        match self.own_property(o, key) {
            None => true,
            Some(d) if d.configurable == Some(true) => {
                self.heap.own_remove(o, key);
                true
            }
            Some(_) => false,
        }
    }

    /// OrdinaryOwnPropertyKeys (10.1.11.1) of the object's own storage.
    pub fn host_own_keys(&mut self, o: ObjRef) -> Vec<PropertyKey> {
        let (mut keys, strings, symbols) = self.heap.own_keys_raw(o);
        keys.extend(strings);
        keys.extend(symbols);
        keys
    }

    /// OrdinaryHasProperty (10.1.7.1) through the object's own [[GetOwnProperty]].
    pub fn host_has_property(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        self.check_native_stack()?;
        if self.get_own_property(o, key)?.is_some() {
            return Ok(true);
        }
        match self.get_prototype_of(o)? {
            Some(p) => self.has_property(p, key),
            None => Ok(false),
        }
    }

    /// OrdinaryGet (10.1.8.1) through the object's own [[GetOwnProperty]].
    pub fn host_get(&mut self, o: ObjRef, key: PropertyKey, receiver: Value) -> JsResult<Value> {
        self.check_native_stack()?;
        match self.get_own_property(o, key)? {
            Some(d) if d.is_accessor() => match d.get {
                Some(g @ Value::Object(_)) => self.call(g, receiver, &[]),
                _ => Ok(Value::Undefined),
            },
            Some(d) => Ok(d.value.unwrap_or(Value::Undefined)),
            None => match self.get_prototype_of(o)? {
                Some(p) => self.get(p, key, receiver),
                None => Ok(Value::Undefined),
            },
        }
    }

    /// OrdinarySet (10.1.9.1) through the object's own [[GetOwnProperty]].
    pub fn host_set(&mut self, o: ObjRef, key: PropertyKey, v: Value, receiver: Value) -> JsResult<bool> {
        self.check_native_stack()?;
        let own = match self.get_own_property(o, key)? {
            Some(d) => d,
            None => match self.get_prototype_of(o)? {
                Some(p) => return self.set(p, key, v, receiver),
                None => PropertyDescriptor::data(Value::Undefined, true, true, true),
            },
        };
        self.set_with_own_descriptor(own, key, v, receiver)
    }
}
