//! Objects (6.1.7) and their storage: named properties in a shape or a dictionary, indexed
//! properties in a dense vector or a sparse map. The internal methods of ordinary objects (10.1)
//! and of Array exotic objects (10.4.2) are in [`super::ops`]; this file keeps the storage.

use std::collections::{BTreeMap, HashMap};

use super::agent::NativeFn;
use super::gc::{Cell, Handle, Heap, ObjRef, ShapeRef};
use super::shape::{Attrs, MAX_SHAPED};
use super::value::{PropertyKey, Value};

/// What a property holds: a value, or a getter and a setter (undefined when `None`).
#[derive(Clone, Copy, Debug)]
pub enum PropValue {
    Data(Value),
    Accessor { get: Option<ObjRef>, set: Option<ObjRef> },
}

impl PropValue {
    fn trace(&self, out: &mut Vec<Handle>) {
        match self {
            PropValue::Data(v) => v.trace(out),
            PropValue::Accessor { get, set } => {
                if let Some(g) = get {
                    out.push(g.0);
                }
                if let Some(s) = set {
                    out.push(s.0);
                }
            }
        }
    }
}

/// Named properties.
pub(crate) enum Props {
    /// The keys and attributes in a shared shape, the values here (slot i = the shape's i-th key).
    Shaped { shape: ShapeRef, values: Vec<PropValue> },
    /// An object's own table: it has many properties, or deleted or reshaped one.
    Dict(Dict),
}

/// An insertion-ordered table: entries in the order added, a map from key to entry.
#[derive(Default)]
pub(crate) struct Dict {
    entries: Vec<Option<(PropertyKey, Attrs, PropValue)>>,
    index: HashMap<PropertyKey, usize>,
    holes: usize,
}

impl Dict {
    fn get(&self, k: PropertyKey) -> Option<(Attrs, PropValue)> {
        let i = *self.index.get(&k)?;
        self.entries[i].map(|(_, a, v)| (a, v))
    }

    fn set(&mut self, k: PropertyKey, a: Attrs, v: PropValue) {
        match self.index.get(&k) {
            Some(&i) => self.entries[i] = Some((k, a, v)),
            None => {
                self.index.insert(k, self.entries.len());
                self.entries.push(Some((k, a, v)));
            }
        }
    }

    fn remove(&mut self, k: PropertyKey) {
        if let Some(i) = self.index.remove(&k) {
            self.entries[i] = None;
            self.holes += 1;
            if self.holes > 16 && self.holes * 2 > self.entries.len() {
                self.entries.retain(|e| e.is_some());
                self.holes = 0;
                self.index.clear();
                for (i, e) in self.entries.iter().enumerate() {
                    self.index.insert(e.unwrap().0, i);
                }
            }
        }
    }

    fn keys(&self) -> impl Iterator<Item = PropertyKey> + '_ {
        self.entries.iter().flatten().map(|e| e.0)
    }

    fn len(&self) -> usize {
        self.index.len()
    }
}

/// Indexed properties (keys that are array indices).
pub(crate) enum Elements {
    /// Writable, enumerable, configurable data at each index; `None` is a hole (no property).
    Dense(Vec<Option<Value>>),
    /// Any attributes, any spread.
    Sparse(BTreeMap<u32, (Attrs, PropValue)>),
}

/// A dense vector may grow to hold index `i` when it is at most this far past its end. The
/// gap is fixed (not one that grows with the array), so a write adds at most a constant to
/// the memory: growth by doubling let thirty writes (a[1], a[3], a[7]...) ask for 2^30
/// slots, 16 GiB.
const DENSE_GAP: usize = 64;

/// The [[ParameterMap]] of a mapped arguments object (10.4.4.7): the environment of the
/// parameters and, at each index still mapped, the name of its parameter.
pub struct ParameterMap {
    pub env: crate::runtime::gc::EnvRef,
    pub names: Vec<Option<crate::runtime::gc::StrRef>>,
}

/// What kind of object: ordinary, or an exotic kind with internal slots of its own.
pub enum ObjectKind {
    Ordinary,
    /// An arguments object (10.4.4). Unmapped (None): ordinary, but `Object.prototype.toString`
    /// names it. Mapped: its [[ParameterMap]], whose indices read and write the parameters.
    Arguments(Option<Box<ParameterMap>>),
    /// A name's Reference resolved before an assignment's right side inside a `with`
    /// (`Op::ResolveRef`): the environment record it resolved to. Never seen by scripts.
    Reference(crate::runtime::gc::EnvRef),
    /// An Array exotic object (10.4.2): its "length" lives here, not among the properties.
    Array {
        length: u32,
        length_writable: bool,
    },
    /// A built-in function object (10.3), written in Rust.
    Native(NativeFunction),
    /// An Error instance ([[ErrorData]], 20.5.1.1).
    Error,
    /// An ECMAScript function object (10.2): its code and the environment it closes over.
    Function(crate::vm::function::JsFunction),
    /// The state of a for-in enumeration (14.7.5.9, internal, never seen by code).
    ForInIterator(crate::vm::function::ForInState),
    /// An Iterator Record (7.4.1) on the operand stack (internal, never seen by code).
    IterRecord(crate::vm::function::IterRecord),
    /// An Array Iterator (23.1.5) or a String Iterator (22.1.5): what it walks and where.
    ArrayIterator(crate::vm::function::ArrayIter),
    /// A bound function exotic object (10.4.1).
    BoundFunction(BoundFunction),
    /// A wrapper of a primitive ([[BooleanData]], [[NumberData]], [[SymbolData]],
    /// [[BigIntData]]); of a string, a String exotic object (10.4.3).
    Primitive(Value),
    /// A Date's [[DateValue]] (21.4): a time value, NaN when invalid.
    Date(f64),
    /// A RegExp's slots (22.2.3.2).
    RegExp(Box<crate::builtins::regexp::RegExpData>),
    RegExpStringIter(Box<crate::builtins::regexp::RxIter>),
    /// A generator object (27.5).
    Generator(crate::vm::interp::Generator),
    /// An Async-from-Sync Iterator (27.1.6): its [[SyncIteratorRecord]], a record object.
    AsyncFromSync(ObjRef),
    /// A Map or a Set (24.1, 24.2) and their iterators.
    Map(crate::builtins::collections::MapData),
    Set(crate::builtins::collections::MapData),
    CollectionIter(crate::builtins::collections::CollectionIter),
    /// A Promise (27.2.6).
    Promise(crate::builtins::promise::PromiseData),
    /// A built-in function holding values (resolving functions, capability executors).
    Closure(crate::builtins::promise::Closure),
    /// A Proxy exotic object (10.5).
    Proxy(super::proxy::ProxyData),
    /// An Iterator Helper (27.1.2.1) and a wrapped iterator of Iterator.from ([[Iterated]]).
    IteratorHelper(Box<crate::builtins::iterator::Helper>),
    IterWrap(ObjRef),
    /// What JSON.rawJSON makes ([[IsRawJSON]]): a frozen null-prototype object.
    RawJSON,
    /// ArrayBuffer (25.1), DataView (25.3), and an Integer-Indexed exotic object (10.4.5).
    ArrayBuffer(crate::builtins::buffer::BufferData),
    DataView(crate::builtins::buffer::ViewData),
    TypedArray(crate::builtins::typed::TypedData),
    /// WeakMap, WeakSet (their entries are ephemerons: gc.rs), WeakRef's target (None once it
    /// died), and a FinalizationRegistry.
    WeakMap(crate::builtins::weak::WeakData),
    WeakSet(crate::builtins::weak::WeakData),
    WeakRef(Option<Value>),
    FinalizationRegistry(Box<crate::builtins::weak::Registry>),
    /// DisposableStack and AsyncDisposableStack (and an async disposal's running state).
    DisposableStack(Box<crate::builtins::disposable::DisposeData>),
    /// An ECMA-402 object (Intl.Collator, Intl.NumberFormat, Intl.Locale...).
    Intl(Box<crate::builtins::intl::IntlObject>),
    /// A Temporal object (Temporal.PlainDate, Temporal.Instant...): plain data, no references.
    Temporal(Box<crate::builtins::temporal::TemporalData>),
    /// A module namespace exotic object (10.4.6).
    Namespace(Box<crate::vm::module::NamespaceData>),
    /// An object of the host holding a Rust value, and a function of the host (host.rs).
    Host(Box<crate::host::HostData>),
    HostFunction(Box<crate::host::HostFunctionData>),
}

/// [[BoundTargetFunction]], [[BoundThis]], [[BoundArguments]] (10.4.1); `constructor` is
/// whether the target was one when it was bound (it cannot change).
pub struct BoundFunction {
    pub target: ObjRef,
    pub this: Value,
    pub args: Vec<Value>,
    pub constructor: bool,
}

/// A built-in function: its steps, and whether it is a constructor.
#[derive(Clone, Copy)]
pub struct NativeFunction {
    pub call: NativeFn,
    pub constructor: bool,
}

pub struct ObjectData {
    pub(crate) proto: Option<ObjRef>,
    pub(crate) extensible: bool,
    /// [[IsHTMLDDA]] (B.3.6): falsy, `typeof` "undefined", `== null` (a browser's
    /// `document.all`). Set only by the host (`Agent::make_html_dda`).
    pub(crate) html_dda: bool,
    /// The realm it was made in (a function's [[Realm]]).
    pub(crate) realm: u16,
    pub(crate) props: Props,
    pub(crate) elements: Elements,
    pub kind: ObjectKind,
    /// [[PrivateElements]] (6.2.10), apart from the properties: no internal method sees them.
    pub(crate) private: Option<Box<Vec<(super::gc::SymRef, PrivateElement)>>>,
}

/// A PrivateElement (6.2.10): a field, a method, or an accessor.
#[derive(Clone, Copy, Debug)]
pub enum PrivateElement {
    Field(Value),
    Method(ObjRef),
    Accessor { get: Option<ObjRef>, set: Option<ObjRef> },
}

impl PrivateElement {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        match self {
            PrivateElement::Field(v) => v.trace(out),
            PrivateElement::Method(m) => out.push(m.0),
            PrivateElement::Accessor { get, set } => {
                if let Some(g) = get {
                    out.push(g.0);
                }
                if let Some(s) = set {
                    out.push(s.0);
                }
            }
        }
    }
}

impl ObjectData {
    /// Whether this is an Array exotic object.
    pub fn kind_is_array(&self) -> bool {
        matches!(self.kind, ObjectKind::Array { .. })
    }

    pub(crate) fn trace(&self, out: &mut Vec<Handle>, epoch: u64) {
        match &self.kind {
            ObjectKind::Function(f) => f.trace(out, epoch),
            ObjectKind::ForInIterator(f) => f.trace(out),
            ObjectKind::IterRecord(r) => {
                r.iterator.trace(out);
                r.next.trace(out);
            }
            ObjectKind::ArrayIterator(a) => {
                if let Some(t) = a.target {
                    t.trace(out);
                }
            }
            ObjectKind::Primitive(v) => v.trace(out),
            ObjectKind::Reference(e) => out.push(e.0),
            ObjectKind::Arguments(Some(m)) => {
                out.push(m.env.0);
                for n in m.names.iter().flatten() {
                    out.push(n.0);
                }
            }
            ObjectKind::Generator(g) => g.trace(epoch, out),
            ObjectKind::AsyncFromSync(r) => out.push(r.0),
            ObjectKind::Map(d) | ObjectKind::Set(d) => d.trace(out),
            ObjectKind::CollectionIter(i) => i.trace(out),
            ObjectKind::Promise(p) => p.trace(out),
            ObjectKind::Proxy(p) => p.trace(out),
            ObjectKind::Namespace(n) => n.trace(out),
            ObjectKind::IteratorHelper(h) => h.trace(out),
            ObjectKind::IterWrap(r) => out.push(r.0),
            ObjectKind::DataView(v) => out.push(v.buffer.0),
            ObjectKind::TypedArray(t) => out.push(t.buffer.0),
            ObjectKind::FinalizationRegistry(r) => r.trace(out),
            ObjectKind::DisposableStack(d) => d.trace(out),
            ObjectKind::RegExp(d) => d.trace(out),
            ObjectKind::Intl(d) => d.trace(out),
            ObjectKind::RegExpStringIter(i) => i.trace(out),
            ObjectKind::Closure(c) => {
                for v in &c.slots {
                    v.trace(out);
                }
            }
            // A host object's own references are named by its value (Heap::mark).
            ObjectKind::HostFunction(f) => {
                for v in &f.slots {
                    v.trace(out);
                }
            }
            ObjectKind::BoundFunction(b) => {
                out.push(b.target.0);
                b.this.trace(out);
                for a in &b.args {
                    a.trace(out);
                }
            }
            _ => {}
        }
        if let Some(p) = self.proto {
            out.push(p.0);
        }
        if let Some(list) = &self.private {
            for (s, e) in list.iter() {
                out.push(s.0);
                e.trace(out);
            }
        }
        match &self.props {
            Props::Shaped { shape, values } => {
                out.push(shape.0);
                for v in values {
                    v.trace(out);
                }
            }
            Props::Dict(d) => {
                for (k, _, v) in d.entries.iter().flatten() {
                    k.trace(out);
                    v.trace(out);
                }
            }
        }
        match &self.elements {
            Elements::Dense(v) => {
                for x in v.iter().flatten() {
                    x.trace(out);
                }
            }
            Elements::Sparse(m) => {
                for (_, v) in m.values() {
                    v.trace(out);
                }
            }
        }
    }

    pub(crate) fn owned_bytes(&self) -> usize {
        let props = match &self.props {
            Props::Shaped { values, .. } => values.capacity() * 24,
            Props::Dict(d) => d.entries.capacity() * 40 + d.index.capacity() * 32,
        };
        let elements = match &self.elements {
            Elements::Dense(v) => v.capacity() * 16,
            Elements::Sparse(m) => m.len() * 48,
        };
        let buffer = match &self.kind {
            // A shared block is counted by each agent that holds it.
            ObjectKind::ArrayBuffer(b) => b.bytes.as_ref().map_or(0, |v| v.len()),
            _ => 0,
        };
        props + elements + buffer
    }
}

impl Heap {
    pub(crate) fn alloc_object(&mut self, proto: Option<ObjRef>, shape: ShapeRef, kind: ObjectKind) -> ObjRef {
        ObjRef(self.alloc(Cell::Object(ObjectData {
            proto,
            extensible: true,
            html_dda: false,
            realm: self.current_realm,
            props: Props::Shaped { shape, values: Vec::new() },
            elements: Elements::Dense(Vec::new()),
            kind,
            private: None,
        })))
    }

    pub fn obj(&self, o: ObjRef) -> &ObjectData {
        match self.cell(o.0) {
            Cell::Object(d) => d,
            _ => panic!("not an object"),
        }
    }

    pub fn obj_mut(&mut self, o: ObjRef) -> &mut ObjectData {
        match self.cell_mut(o.0) {
            Cell::Object(d) => d,
            _ => panic!("not an object"),
        }
    }

    /// The own property `key` as stored (an Array's "length" is not stored: see ops.rs).
    pub(crate) fn own_raw(&self, o: ObjRef, key: PropertyKey) -> Option<(Attrs, PropValue)> {
        let d = self.obj(o);
        match key {
            PropertyKey::Index(i) => match &d.elements {
                Elements::Dense(v) => {
                    v.get(i as usize).copied().flatten().map(|x| (Attrs::DEFAULT, PropValue::Data(x)))
                }
                Elements::Sparse(m) => m.get(&i).copied(),
            },
            _ => match &d.props {
                Props::Shaped { shape, values } => {
                    let (slot, attrs) = self.shape_find(*shape, key)?;
                    Some((attrs, values[slot as usize]))
                }
                Props::Dict(t) => t.get(key),
            },
        }
    }

    /// Stores `key` with `attrs` and `value`, adding it or replacing what is there.
    pub(crate) fn own_put(&mut self, o: ObjRef, key: PropertyKey, attrs: Attrs, value: PropValue) {
        if let PropertyKey::Index(i) = key {
            return self.put_element(o, i, attrs, value);
        }
        let existing = match &self.obj(o).props {
            Props::Shaped { shape, .. } => self.shape_find(*shape, key),
            Props::Dict(_) => None,
        };
        let d = self.obj(o);
        match (&d.props, existing) {
            (Props::Shaped { .. }, Some((slot, a))) if a == attrs => {
                let Props::Shaped { values, .. } = &mut self.obj_mut(o).props else { unreachable!() };
                values[slot as usize] = value;
            }
            (Props::Shaped { .. }, Some(_)) => {
                // Attributes change: the object leaves the shape tree.
                self.to_dict(o);
                self.own_put(o, key, attrs, value);
            }
            (Props::Shaped { shape, values }, None) => {
                if values.len() as u32 >= MAX_SHAPED {
                    self.to_dict(o);
                    return self.own_put(o, key, attrs, value);
                }
                let next = self.shape_with(*shape, key, attrs);
                let Props::Shaped { shape, values } = &mut self.obj_mut(o).props else { unreachable!() };
                *shape = next;
                values.push(value);
            }
            (Props::Dict(_), _) => {
                let Props::Dict(t) = &mut self.obj_mut(o).props else { unreachable!() };
                t.set(key, attrs, value);
            }
        }
    }

    /// Removes own property `key` (it may be absent).
    pub(crate) fn own_remove(&mut self, o: ObjRef, key: PropertyKey) {
        if let PropertyKey::Index(i) = key {
            match &mut self.obj_mut(o).elements {
                Elements::Dense(v) => {
                    if let Some(x) = v.get_mut(i as usize) {
                        *x = None;
                    }
                    while matches!(v.last(), Some(None)) {
                        v.pop();
                    }
                }
                Elements::Sparse(m) => {
                    m.remove(&i);
                }
            }
            return;
        }
        if matches!(self.obj(o).props, Props::Shaped { .. }) {
            if self.own_raw(o, key).is_none() {
                return;
            }
            self.to_dict(o);
        }
        let Props::Dict(t) = &mut self.obj_mut(o).props else { unreachable!() };
        t.remove(key);
    }

    /// Moves an object's named properties out of its shape into a dictionary of its own.
    fn to_dict(&mut self, o: ObjRef) {
        let Props::Shaped { shape, .. } = &self.obj(o).props else { return };
        let entries = self.shape_entries(*shape);
        let Props::Shaped { values, .. } = std::mem::replace(&mut self.obj_mut(o).props, Props::Dict(Dict::default()))
        else {
            unreachable!()
        };
        let Props::Dict(t) = &mut self.obj_mut(o).props else { unreachable!() };
        for ((k, a), v) in entries.into_iter().zip(values) {
            t.set(k, a, v);
        }
    }

    fn put_element(&mut self, o: ObjRef, i: u32, attrs: Attrs, value: PropValue) {
        let dense_ok = attrs == Attrs::DEFAULT && matches!(value, PropValue::Data(_));
        let d = self.obj_mut(o);
        if let Elements::Dense(v) = &mut d.elements {
            let i = i as usize;
            if dense_ok && i <= v.len() + DENSE_GAP {
                let PropValue::Data(x) = value else { unreachable!() };
                if i >= v.len() {
                    v.resize(i + 1, None);
                }
                v[i] = Some(x);
                return;
            }
            // To sparse: keep what is there.
            let mut m = BTreeMap::new();
            for (j, x) in v.iter().enumerate() {
                if let Some(x) = x {
                    m.insert(j as u32, (Attrs::DEFAULT, PropValue::Data(*x)));
                }
            }
            d.elements = Elements::Sparse(m);
        }
        let Elements::Sparse(m) = &mut d.elements else { unreachable!() };
        m.insert(i, (attrs, value));
    }

    /// The own keys as stored, in the order of 10.1.11.1 OrdinaryOwnPropertyKeys: indices
    /// ascending, then strings, then symbols, each in the order they were added. An Array's
    /// "length" is not among them (ops.rs puts it in).
    pub(crate) fn own_keys_raw(&self, o: ObjRef) -> (Vec<PropertyKey>, Vec<PropertyKey>, Vec<PropertyKey>) {
        let d = self.obj(o);
        let indices: Vec<PropertyKey> = match &d.elements {
            Elements::Dense(v) => {
                v.iter().enumerate().filter(|(_, x)| x.is_some()).map(|(i, _)| PropertyKey::Index(i as u32)).collect()
            }
            Elements::Sparse(m) => m.keys().map(|&i| PropertyKey::Index(i)).collect(),
        };
        let named: Vec<PropertyKey> = match &d.props {
            Props::Shaped { shape, .. } => self.shape_entries(*shape).into_iter().map(|e| e.0).collect(),
            Props::Dict(t) => t.keys().collect(),
        };
        let (symbols, strings): (Vec<_>, Vec<_>) = named.into_iter().partition(|k| k.is_symbol());
        (indices, strings, symbols)
    }

    /// The indices at or past `from` that are own properties, highest first (ArraySetLength).
    pub(crate) fn element_indices_from(&self, o: ObjRef, from: u32) -> Vec<u32> {
        match &self.obj(o).elements {
            Elements::Dense(v) => {
                (from as usize..v.len()).rev().filter(|&i| v[i].is_some()).map(|i| i as u32).collect()
            }
            Elements::Sparse(m) => m.range(from..).rev().map(|(&i, _)| i).collect(),
        }
    }

    /// Named properties in the object's own dictionary (false while it uses a shape).
    pub fn is_dictionary(&self, o: ObjRef) -> bool {
        matches!(self.obj(o).props, Props::Dict(_))
    }

    /// The object's shape while it has one.
    pub fn shape_of(&self, o: ObjRef) -> Option<ShapeRef> {
        match &self.obj(o).props {
            Props::Shaped { shape, .. } => Some(*shape),
            Props::Dict(_) => None,
        }
    }

    /// Whether the indexed properties are kept dense.
    pub fn has_dense_elements(&self, o: ObjRef) -> bool {
        matches!(self.obj(o).elements, Elements::Dense(_))
    }

    /// How many named properties are stored.
    pub fn named_count(&self, o: ObjRef) -> usize {
        match &self.obj(o).props {
            Props::Shaped { values, .. } => values.len(),
            Props::Dict(t) => t.len(),
        }
    }
}
