//! The internal methods of objects (6.1.7.2): those of ordinary objects (10.1) and of Array
//! exotic objects (10.4.2), and the operations on objects of 7.3 built on them.
//!
//! Each internal method looks at the object's kind first, so the exotic objects still to come
//! (String 10.4.3, arguments 10.4.4, TypedArray 10.4.5, Proxy 10.5: จ3-จ6) add a branch here.
//! Walks along a prototype chain are loops, never recursion.

use super::agent::{Agent, JsResult};
use super::gc::ObjRef;
use super::object::{ObjectKind, PropValue};
use super::shape::Attrs;
use super::value::{PropertyKey, Value};

/// A Property Descriptor (6.2.6): every field may be absent.
#[derive(Clone, Copy, Default, Debug)]
pub struct PropertyDescriptor {
    pub value: Option<Value>,
    pub writable: Option<bool>,
    /// undefined or a callable object.
    pub get: Option<Value>,
    pub set: Option<Value>,
    pub enumerable: Option<bool>,
    pub configurable: Option<bool>,
}

impl PropertyDescriptor {
    /// A data descriptor with every field.
    pub fn data(value: Value, writable: bool, enumerable: bool, configurable: bool) -> Self {
        PropertyDescriptor {
            value: Some(value),
            writable: Some(writable),
            enumerable: Some(enumerable),
            configurable: Some(configurable),
            ..Default::default()
        }
    }

    /// An accessor descriptor with every field.
    pub fn accessor(get: Value, set: Value, enumerable: bool, configurable: bool) -> Self {
        PropertyDescriptor {
            get: Some(get),
            set: Some(set),
            enumerable: Some(enumerable),
            configurable: Some(configurable),
            ..Default::default()
        }
    }

    /// IsAccessorDescriptor (6.2.6.1).
    pub fn is_accessor(&self) -> bool {
        self.get.is_some() || self.set.is_some()
    }

    /// IsDataDescriptor (6.2.6.2).
    pub fn is_data(&self) -> bool {
        self.value.is_some() || self.writable.is_some()
    }

    /// CompletePropertyDescriptor (6.2.6.6).
    pub fn complete(&mut self) {
        if self.is_generic() || self.is_data() {
            self.value.get_or_insert(Value::Undefined);
            self.writable.get_or_insert(false);
        } else {
            self.get.get_or_insert(Value::Undefined);
            self.set.get_or_insert(Value::Undefined);
        }
        self.enumerable.get_or_insert(false);
        self.configurable.get_or_insert(false);
    }

    /// IsGenericDescriptor (6.2.6.3).
    pub fn is_generic(&self) -> bool {
        !self.is_accessor() && !self.is_data()
    }

    fn from_stored(attrs: Attrs, v: PropValue) -> Self {
        match v {
            PropValue::Data(x) => Self::data(x, attrs.writable(), attrs.enumerable(), attrs.configurable()),
            PropValue::Accessor { get, set } => Self::accessor(
                get.map_or(Value::Undefined, Value::Object),
                set.map_or(Value::Undefined, Value::Object),
                attrs.enumerable(),
                attrs.configurable(),
            ),
        }
    }
}

fn as_fn(v: Option<Value>) -> Option<ObjRef> {
    v.and_then(|x| x.as_object())
}

impl Agent {
    // ---- [[GetPrototypeOf]], [[SetPrototypeOf]], [[IsExtensible]], [[PreventExtensions]] ----

    /// A module namespace object and a key that is not a Symbol (its exotic part, 10.4.6).
    fn is_namespace_key(&self, o: ObjRef, key: PropertyKey) -> bool {
        !matches!(key, PropertyKey::Symbol(_)) && self.namespace_data(o).is_some()
    }

    /// OrdinaryGetPrototypeOf (10.1.1.1).
    pub fn get_prototype_of(&mut self, o: ObjRef) -> JsResult<Option<ObjRef>> {
        if self.is_proxy(o) {
            return self.proxy_get_prototype_of(o);
        }
        if let Some(h) = self.host_exotic(o) {
            return h.exotic().expect("an exotic host object").get_prototype_of(self, o);
        }
        Ok(self.heap.obj(o).proto)
    }

    /// OrdinarySetPrototypeOf (10.1.2.1).
    pub fn set_prototype_of(&mut self, o: ObjRef, v: Option<ObjRef>) -> JsResult<bool> {
        if self.is_proxy(o) {
            return self.proxy_set_prototype_of(o, v);
        }
        if let Some(h) = self.host_exotic(o) {
            return h.exotic().expect("an exotic host object").set_prototype_of(self, o, v);
        }
        Ok(self.ordinary_set_prototype_of(o, v))
    }

    /// OrdinarySetPrototypeOf (10.1.2.1) on the stored [[Prototype]]; %Object.prototype%'s is fixed.
    pub(crate) fn ordinary_set_prototype_of(&mut self, o: ObjRef, v: Option<ObjRef>) -> bool {
        let current = self.heap.obj(o).proto;
        if v == current {
            return true;
        }
        // Every realm's %Object.prototype% is an immutable prototype exotic object (10.4.7).
        if o == self.intrinsics.object_prototype
            || self.realms.iter().flatten().any(|r| r.intrinsics.object_prototype == o)
        {
            return false;
        }
        if !self.heap.obj(o).extensible {
            return false;
        }
        // No cycles: walk from v; a Proxy or an exotic host object stops the walk (step 8.c.i).
        let mut p = v;
        while let Some(x) = p {
            if x == o {
                return false;
            }
            if self.is_proxy(x) || self.host_exotic(x).is_some() {
                break;
            }
            p = self.heap.obj(x).proto;
        }
        self.heap.obj_mut(o).proto = v;
        true
    }

    /// OrdinaryIsExtensible (10.1.3.1).
    pub fn is_extensible(&mut self, o: ObjRef) -> JsResult<bool> {
        if self.is_proxy(o) {
            return self.proxy_is_extensible(o);
        }
        if let Some(h) = self.host_exotic(o) {
            return h.exotic().expect("an exotic host object").is_extensible(self, o);
        }
        Ok(self.heap.obj(o).extensible)
    }

    /// OrdinaryPreventExtensions (10.1.4.1).
    pub fn prevent_extensions(&mut self, o: ObjRef) -> JsResult<bool> {
        if self.is_proxy(o) {
            return self.proxy_prevent_extensions(o);
        }
        if let Some(h) = self.host_exotic(o) {
            return h.exotic().expect("an exotic host object").prevent_extensions(self, o);
        }
        // 10.4.5.x: a typed array whose length can still change cannot be made non-extensible.
        if crate::builtins::typed::is_typed_array(self, o) && !crate::builtins::typed::is_fixed_length(self, o) {
            return Ok(false);
        }
        self.heap.obj_mut(o).extensible = false;
        Ok(true)
    }

    // ---- [[GetOwnProperty]] ----

    /// [[GetOwnProperty]]: OrdinaryGetOwnProperty (10.1.5.1); an Array's "length" (10.4.2).
    pub fn get_own_property(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<Option<PropertyDescriptor>> {
        if self.is_proxy(o) {
            return self.proxy_get_own_property(o, key);
        }
        if let Some(h) = self.host_exotic(o) {
            return h.exotic().expect("an exotic host object").get_own_property(self, o, key);
        }
        if self.is_namespace_key(o, key) {
            return self.namespace_own(o, key);
        }
        self.own_or_resolved(o, key)
    }

    /// The own property, a host object asked to make it when it is not there yet (host.rs).
    fn own_or_resolved(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<Option<PropertyDescriptor>> {
        match self.own_property(o, key) {
            None if self.host_resolve(o, key)? => Ok(self.own_property(o, key)),
            d => Ok(d),
        }
    }

    /// The parameter a mapped arguments object's index reads and writes (10.4.4): its
    /// environment and name, while the index is mapped.
    fn mapped_parameter(&self, o: ObjRef, key: PropertyKey) -> Option<(crate::runtime::gc::EnvRef, crate::runtime::gc::StrRef)> {
        let (ObjectKind::Arguments(Some(m)), PropertyKey::Index(i)) = (&self.heap.obj(o).kind, key) else { return None };
        m.names.get(i as usize).copied().flatten().map(|n| (m.env, n))
    }

    fn parameter_value(&self, env: crate::runtime::gc::EnvRef, n: crate::runtime::gc::StrRef) -> Value {
        self.heap.env(env).bindings.get(&n).and_then(|b| b.value).unwrap_or(Value::Undefined)
    }

    fn set_parameter(&mut self, env: crate::runtime::gc::EnvRef, n: crate::runtime::gc::StrRef, v: Value) {
        if let Some(b) = self.heap.env_mut(env).bindings.get_mut(&n) {
            b.value = Some(v);
        }
    }

    /// The index is no longer mapped (its [[ParameterMap]] entry deleted).
    fn unmap(&mut self, o: ObjRef, key: PropertyKey) {
        if let (ObjectKind::Arguments(Some(m)), PropertyKey::Index(i)) = (&mut self.heap.obj_mut(o).kind, key) {
            if let Some(n) = m.names.get_mut(i as usize) {
                *n = None;
            }
        }
    }

    /// The own property without running code (no kind so far runs code to answer).
    pub(crate) fn own_property(&mut self, o: ObjRef, key: PropertyKey) -> Option<PropertyDescriptor> {
        // 10.4.4.1: a mapped index has its parameter's value.
        if let Some((env, n)) = self.mapped_parameter(o, key) {
            let mut d = self.heap.own_raw(o, key).map(|(a, v)| PropertyDescriptor::from_stored(a, v))?;
            d.value = Some(self.parameter_value(env, n));
            return Some(d);
        }
        if let Some(idx) = crate::builtins::typed::numeric_key(self, o, key) {
            return crate::builtins::typed::element_desc(self, o, idx);
        }
        if let ObjectKind::Array { length, length_writable } = self.heap.obj(o).kind {
            if key == self.names.length {
                return Some(PropertyDescriptor::data(Value::Number(length as f64), length_writable, false, false));
            }
        }
        match self.heap.own_raw(o, key).map(|(a, v)| PropertyDescriptor::from_stored(a, v)) {
            Some(d) => Some(d),
            None => self.string_own_property(o, key),
        }
    }

    /// StringGetOwnProperty (10.4.3.5): a String object's index below its length is its code
    /// unit there, read-only and enumerable.
    fn string_own_property(&mut self, o: ObjRef, key: PropertyKey) -> Option<PropertyDescriptor> {
        let (ObjectKind::Primitive(Value::String(s)), PropertyKey::Index(i)) = (&self.heap.obj(o).kind, key) else {
            return None;
        };
        let s = *s;
        if i as usize >= self.heap.str_len(s) {
            return None;
        }
        let u = self.heap.units_of(s).at(i as usize);
        let c = self.heap.alloc_units(&[u]);
        Some(PropertyDescriptor::data(Value::String(c), false, true, false))
    }

    // ---- [[DefineOwnProperty]] ----

    /// [[DefineOwnProperty]]: OrdinaryDefineOwnProperty (10.1.6.1), or an Array's (10.4.2.1).
    pub fn define_own_property(&mut self, o: ObjRef, key: PropertyKey, desc: PropertyDescriptor) -> JsResult<bool> {
        if self.is_proxy(o) {
            return self.proxy_define_own_property(o, key, desc);
        }
        if let Some(h) = self.host_exotic(o) {
            return h.exotic().expect("an exotic host object").define_own_property(self, o, key, desc);
        }
        self.own_or_resolved(o, key)?;
        if self.is_namespace_key(o, key) {
            return self.namespace_define(o, key, desc);
        }
        if let Some(idx) = crate::builtins::typed::numeric_key(self, o, key) {
            return crate::builtins::typed::define_element(self, o, idx, desc);
        }
        // 10.4.3.2: a String object's own code units take only compatible descriptors.
        if let Some(cur) = self.string_own_property(o, key) {
            let extensible = self.heap.obj(o).extensible;
            return Ok(self.validate_and_apply(None, key, extensible, desc, Some(cur)));
        }
        // 10.4.4.2: a mapped index writes its parameter too, and is unmapped by an accessor or
        // by writable: false (keeping the value it had).
        if let Some((env, n)) = self.mapped_parameter(o, key) {
            let mut arg_desc = desc.clone();
            if desc.is_data() && desc.value.is_none() && desc.writable == Some(false) {
                arg_desc.value = Some(self.parameter_value(env, n));
            }
            if !self.ordinary_define_own_property(o, key, arg_desc) {
                return Ok(false);
            }
            if desc.is_accessor() {
                self.unmap(o, key);
            } else {
                if let Some(v) = desc.value {
                    self.set_parameter(env, n, v);
                }
                if desc.writable == Some(false) {
                    self.unmap(o, key);
                }
            }
            return Ok(true);
        }
        if let ObjectKind::Array { length, length_writable } = self.heap.obj(o).kind {
            if key == self.names.length {
                return self.array_set_length(o, desc);
            }
            if let PropertyKey::Index(i) = key {
                if i >= length && !length_writable {
                    return Ok(false);
                }
                if !self.ordinary_define_own_property(o, key, desc) {
                    return Ok(false);
                }
                if i >= length {
                    if let ObjectKind::Array { length, .. } = &mut self.heap.obj_mut(o).kind {
                        *length = i + 1;
                    }
                }
                return Ok(true);
            }
        }
        Ok(self.ordinary_define_own_property(o, key, desc))
    }

    /// OrdinaryDefineOwnProperty (10.1.6.1).
    pub(crate) fn ordinary_define_own_property(
        &mut self,
        o: ObjRef,
        key: PropertyKey,
        desc: PropertyDescriptor,
    ) -> bool {
        let current = self.own_property(o, key);
        let extensible = self.heap.obj(o).extensible;
        self.validate_and_apply(Some(o), key, extensible, desc, current)
    }

    /// ValidateAndApplyPropertyDescriptor (10.1.6.3).
    pub(crate) fn validate_and_apply(
        &mut self,
        o: Option<ObjRef>,
        key: PropertyKey,
        extensible: bool,
        desc: PropertyDescriptor,
        current: Option<PropertyDescriptor>,
    ) -> bool {
        let Some(cur) = current else {
            if !extensible {
                return false;
            }
            let Some(o) = o else { return true };
            let enumerable = desc.enumerable.unwrap_or(false);
            let configurable = desc.configurable.unwrap_or(false);
            if desc.is_accessor() {
                let attrs = Attrs::accessor(enumerable, configurable);
                self.heap.own_put(o, key, attrs, PropValue::Accessor { get: as_fn(desc.get), set: as_fn(desc.set) });
            } else {
                let attrs = Attrs::data(desc.writable.unwrap_or(false), enumerable, configurable);
                self.heap.own_put(o, key, attrs, PropValue::Data(desc.value.unwrap_or(Value::Undefined)));
            }
            return true;
        };
        // Step 4: a descriptor with no fields.
        if desc.value.is_none()
            && desc.writable.is_none()
            && desc.get.is_none()
            && desc.set.is_none()
            && desc.enumerable.is_none()
            && desc.configurable.is_none()
        {
            return true;
        }
        let cur_configurable = cur.configurable == Some(true);
        let cur_enumerable = cur.enumerable == Some(true);
        if !cur_configurable {
            if desc.configurable == Some(true) {
                return false;
            }
            if desc.enumerable.is_some_and(|e| e != cur_enumerable) {
                return false;
            }
            if !desc.is_generic() && desc.is_accessor() != cur.is_accessor() {
                return false;
            }
            if cur.is_accessor() {
                if let Some(g) = desc.get {
                    if !self.same_value(g, cur.get.unwrap_or(Value::Undefined)) {
                        return false;
                    }
                }
                if let Some(s) = desc.set {
                    if !self.same_value(s, cur.set.unwrap_or(Value::Undefined)) {
                        return false;
                    }
                }
            } else if cur.writable == Some(false) {
                if desc.writable == Some(true) {
                    return false;
                }
                if let Some(v) = desc.value {
                    if !self.same_value(v, cur.value.unwrap_or(Value::Undefined)) {
                        return false;
                    }
                }
            }
        }
        let Some(o) = o else { return true };
        let configurable = desc.configurable.unwrap_or(cur_configurable);
        let enumerable = desc.enumerable.unwrap_or(cur_enumerable);
        if cur.is_data() && desc.is_accessor() {
            let attrs = Attrs::accessor(enumerable, configurable);
            self.heap.own_put(o, key, attrs, PropValue::Accessor { get: as_fn(desc.get), set: as_fn(desc.set) });
        } else if cur.is_accessor() && desc.is_data() {
            let attrs = Attrs::data(desc.writable.unwrap_or(false), enumerable, configurable);
            self.heap.own_put(o, key, attrs, PropValue::Data(desc.value.unwrap_or(Value::Undefined)));
        } else if cur.is_accessor() {
            let get = if desc.get.is_some() { as_fn(desc.get) } else { as_fn(cur.get) };
            let set = if desc.set.is_some() { as_fn(desc.set) } else { as_fn(cur.set) };
            self.heap.own_put(o, key, Attrs::accessor(enumerable, configurable), PropValue::Accessor { get, set });
        } else {
            let writable = desc.writable.unwrap_or(cur.writable == Some(true));
            let value = desc.value.or(cur.value).unwrap_or(Value::Undefined);
            self.heap.own_put(o, key, Attrs::data(writable, enumerable, configurable), PropValue::Data(value));
        }
        true
    }

    /// ArraySetLength (10.4.2.4).
    fn array_set_length(&mut self, a: ObjRef, desc: PropertyDescriptor) -> JsResult<bool> {
        let Some(v) = desc.value else {
            return Ok(self.ordinary_define_array_length(a, desc));
        };
        let new_len = self.to_uint32(v)?;
        let number_len = self.to_number(v)?;
        if new_len as f64 != number_len {
            return Err(self.range_error("Invalid array length"));
        }
        let ObjectKind::Array { length: old_len, length_writable } = self.heap.obj(a).kind else { unreachable!() };
        let mut new_desc = desc;
        new_desc.value = Some(Value::Number(new_len as f64));
        if new_len >= old_len {
            return Ok(self.ordinary_define_array_length(a, new_desc));
        }
        if !length_writable {
            return Ok(false);
        }
        let new_writable = new_desc.writable != Some(false);
        new_desc.writable = Some(true);
        if !self.ordinary_define_array_length(a, new_desc) {
            return Ok(false);
        }
        // Delete from the top down; stop at the first that will not go.
        for i in self.heap.element_indices_from(a, new_len) {
            let k = PropertyKey::Index(i);
            if !self.delete(a, k)? {
                if let ObjectKind::Array { length, length_writable } = &mut self.heap.obj_mut(a).kind {
                    *length = i + 1;
                    if !new_writable {
                        *length_writable = false;
                    }
                }
                return Ok(false);
            }
        }
        if !new_writable {
            if let ObjectKind::Array { length_writable, .. } = &mut self.heap.obj_mut(a).kind {
                *length_writable = false;
            }
        }
        Ok(true)
    }

    /// OrdinaryDefineOwnProperty(A, "length", desc) for an Array, whose "length" is kept in its
    /// kind: the same validation, then the kind's fields set.
    fn ordinary_define_array_length(&mut self, a: ObjRef, desc: PropertyDescriptor) -> bool {
        let key = self.names.length;
        let current = self.own_property(a, key);
        if !self.validate_and_apply(None, key, true, desc, current) {
            return false;
        }
        // "length" is a data property that is never configurable or enumerable, so validation
        // has refused accessors and attribute changes but writable true → false.
        let len = desc.value.map(|v| match v {
            Value::Number(n) => n as u32,
            _ => 0,
        });
        if let ObjectKind::Array { length, length_writable } = &mut self.heap.obj_mut(a).kind {
            if let Some(l) = len {
                *length = l;
            }
            if desc.writable == Some(false) {
                *length_writable = false;
            }
        }
        true
    }

    // ---- [[HasProperty]], [[Get]], [[Set]], [[Delete]], [[OwnPropertyKeys]] ----

    /// OrdinaryHasProperty (10.1.7.1), along the chain.
    pub fn has_property(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        let mut at = Some(o);
        while let Some(x) = at {
            if self.is_proxy(x) {
                return self.proxy_has(x, key);
            }
            if let Some(h) = self.host_exotic(x) {
                return h.exotic().expect("an exotic host object").has_property(self, x, key);
            }
            if self.is_namespace_key(x, key) {
                return Ok(self.namespace_has(x, key));
            }
            if let Some(idx) = crate::builtins::typed::numeric_key(self, x, key) {
                return Ok(crate::builtins::typed::valid_index(self, x, idx).is_some());
            }
            if self.own_or_resolved(x, key)?.is_some() {
                return Ok(true);
            }
            at = self.get_prototype_of(x)?;
        }
        Ok(false)
    }

    /// OrdinaryGet (10.1.8.1), along the chain.
    pub fn get(&mut self, o: ObjRef, key: PropertyKey, receiver: Value) -> JsResult<Value> {
        let mut at = Some(o);
        while let Some(x) = at {
            if self.is_proxy(x) {
                return self.proxy_get(x, key, receiver);
            }
            if let Some(h) = self.host_exotic(x) {
                return h.exotic().expect("an exotic host object").get(self, x, key, receiver);
            }
            if self.is_namespace_key(x, key) {
                return Ok(self.namespace_get(x, key)?.unwrap_or(Value::Undefined));
            }
            if let Some(idx) = crate::builtins::typed::numeric_key(self, x, key) {
                return Ok(crate::builtins::typed::get_element(self, x, idx));
            }
            if let Some(d) = self.own_or_resolved(x, key)? {
                if d.is_data() {
                    return Ok(d.value.unwrap_or(Value::Undefined));
                }
                return match d.get {
                    Some(g @ Value::Object(_)) => self.call(g, receiver, &[]),
                    _ => Ok(Value::Undefined),
                };
            }
            at = self.get_prototype_of(x)?;
        }
        Ok(Value::Undefined)
    }

    /// OrdinarySet (10.1.9.1) and OrdinarySetWithOwnDescriptor (10.1.9.2), along the chain.
    pub fn set(&mut self, o: ObjRef, key: PropertyKey, v: Value, receiver: Value) -> JsResult<bool> {
        let mut at = o;
        let own = loop {
            if self.is_proxy(at) {
                return self.proxy_set(at, key, v, receiver);
            }
            if let Some(h) = self.host_exotic(at) {
                return h.exotic().expect("an exotic host object").set(self, at, key, v, receiver);
            }
            // 10.4.6.9: a namespace's [[Set]] is always false.
            if self.namespace_data(at).is_some() {
                return Ok(false);
            }
            // 10.4.5.5: a typed array's numeric key is its element, never the chain's.
            if let Some(idx) = crate::builtins::typed::numeric_key(self, at, key) {
                // An immutable buffer refuses every assignment to a numeric key.
                if crate::builtins::typed::is_immutable(self, at) {
                    return Ok(false);
                }
                if matches!(receiver, Value::Object(r) if r == at) {
                    crate::builtins::typed::set_element(self, at, idx, v)?;
                    return Ok(true);
                }
                if crate::builtins::typed::valid_index(self, at, idx).is_none() {
                    return Ok(true);
                }
            }
            if let Some(d) = self.own_or_resolved(at, key)? {
                break d;
            }
            match self.get_prototype_of(at)? {
                Some(p) => at = p,
                None => break PropertyDescriptor::data(Value::Undefined, true, true, true),
            }
        };
        self.set_with_own_descriptor(own, key, v, receiver)
    }

    /// OrdinarySetWithOwnDescriptor (10.1.9.2) from step 2, the property found.
    pub(crate) fn set_with_own_descriptor(&mut self, own: PropertyDescriptor, key: PropertyKey, v: Value, receiver: Value) -> JsResult<bool> {
        if own.is_data() {
            if own.writable != Some(true) {
                return Ok(false);
            }
            let Value::Object(r) = receiver else { return Ok(false) };
            if let Some(existing) = self.get_own_property(r, key)? {
                if existing.is_accessor() || existing.writable != Some(true) {
                    return Ok(false);
                }
                return self.define_own_property(r, key, PropertyDescriptor { value: Some(v), ..Default::default() });
            }
            return self.create_data_property(r, key, v);
        }
        match own.set {
            Some(s @ Value::Object(_)) => {
                self.call(s, receiver, &[v])?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// OrdinaryDelete (10.1.10.1).
    pub fn delete(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        if self.is_proxy(o) {
            return self.proxy_delete(o, key);
        }
        if let Some(h) = self.host_exotic(o) {
            return h.exotic().expect("an exotic host object").delete(self, o, key);
        }
        if self.is_namespace_key(o, key) {
            return Ok(!self.namespace_has(o, key));
        }
        if let Some(idx) = crate::builtins::typed::numeric_key(self, o, key) {
            return Ok(crate::builtins::typed::valid_index(self, o, idx).is_none());
        }
        let Some(d) = self.own_or_resolved(o, key)? else { return Ok(true) };
        if d.configurable == Some(true) {
            self.heap.own_remove(o, key);
            // 10.4.4.5: a deleted index is unmapped.
            self.unmap(o, key);
            return Ok(true);
        }
        Ok(false)
    }

    /// OrdinaryOwnPropertyKeys (10.1.11.1): indices ascending, strings then symbols in the
    /// order they were made. An Array's "length" was made with it, so it is the first string.
    pub fn own_property_keys(&mut self, o: ObjRef) -> JsResult<Vec<PropertyKey>> {
        if self.is_proxy(o) {
            return self.proxy_own_keys(o);
        }
        if let Some(h) = self.host_exotic(o) {
            return h.exotic().expect("an exotic host object").own_keys(self, o);
        }
        self.host_enumerate(o)?;
        if self.namespace_data(o).is_some() {
            // 10.4.6.11: the exports, then the symbol keys.
            let mut keys = self.namespace_keys(o);
            let (_, _, symbols) = self.heap.own_keys_raw(o);
            keys.extend(symbols);
            return Ok(keys);
        }
        let (mut keys, strings, symbols) = self.heap.own_keys_raw(o);
        if let ObjectKind::Array { .. } = self.heap.obj(o).kind {
            keys.push(self.names.length);
        }
        // 10.4.5.7: a typed array's indices come first.
        if crate::builtins::typed::is_typed_array(self, o) {
            let n = crate::builtins::typed::length(self, o).unwrap_or(0);
            let mut all: Vec<PropertyKey> = (0..n).map(|i| if i < u32::MAX as usize { PropertyKey::Index(i as u32) } else { let s = crate::runtime::number::to_string(i as f64); self.heap.key(&s) }).collect();
            all.extend(keys);
            keys = all;
        }
        // 10.4.3.3: a String object's code units come first.
        if let ObjectKind::Primitive(Value::String(s)) = self.heap.obj(o).kind {
            let n = self.heap.str_len(s) as u32;
            let mut all: Vec<PropertyKey> = (0..n).map(PropertyKey::Index).collect();
            all.extend(keys);
            keys = all;
        }
        keys.extend(strings);
        keys.extend(symbols);
        Ok(keys)
    }

    // ---- Operations on objects (7.3) ----

    /// Get (7.3.2) with the object as receiver.
    pub fn get_prop(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<Value> {
        self.get(o, key, Value::Object(o))
    }

    /// Set (7.3.4): a failure throws when `throw` is true (strict mode code).
    pub fn set_prop(&mut self, o: ObjRef, key: PropertyKey, v: Value, throw: bool) -> JsResult<()> {
        if !self.set(o, key, v, Value::Object(o))? && throw {
            let name = self.heap.key_text(key);
            return Err(self.type_error(&format!("Cannot assign to read only property '{name}'")));
        }
        Ok(())
    }

    /// CreateDataProperty (7.3.5).
    pub fn create_data_property(&mut self, o: ObjRef, key: PropertyKey, v: Value) -> JsResult<bool> {
        self.define_own_property(o, key, PropertyDescriptor::data(v, true, true, true))
    }

    /// CreateDataPropertyOrThrow (7.3.7).
    pub fn create_data_property_or_throw(&mut self, o: ObjRef, key: PropertyKey, v: Value) -> JsResult<()> {
        if !self.create_data_property(o, key, v)? {
            let name = self.heap.key_text(key);
            return Err(self.type_error(&format!("Cannot define property '{name}'")));
        }
        Ok(())
    }

    /// DefinePropertyOrThrow (7.3.8).
    pub fn define_property_or_throw(&mut self, o: ObjRef, key: PropertyKey, d: PropertyDescriptor) -> JsResult<()> {
        if !self.define_own_property(o, key, d)? {
            let name = self.heap.key_text(key);
            return Err(self.type_error(&format!("Cannot redefine property '{name}'")));
        }
        Ok(())
    }

    /// DeletePropertyOrThrow (7.3.9).
    pub fn delete_property_or_throw(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<()> {
        if !self.delete(o, key)? {
            let name = self.heap.key_text(key);
            return Err(self.type_error(&format!("Cannot delete property '{name}'")));
        }
        Ok(())
    }

    /// HasOwnProperty (7.3.12).
    pub fn has_own_property(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        Ok(self.get_own_property(o, key)?.is_some())
    }

    /// GetMethod (7.3.11) on an object: undefined or null gives None, a non-callable a TypeError.
    pub fn get_method(&mut self, o: ObjRef, key: PropertyKey, receiver: Value) -> JsResult<Option<Value>> {
        let f = self.get(o, key, receiver)?;
        if f.is_nullish() {
            return Ok(None);
        }
        if !self.is_callable(f) {
            let name = self.heap.key_text(key);
            return Err(self.type_error(&format!("'{name}' is not a function")));
        }
        Ok(Some(f))
    }

    /// SetIntegrityLevel (7.3.16): "sealed" or "frozen".
    pub fn set_integrity_level(&mut self, o: ObjRef, frozen: bool) -> JsResult<bool> {
        if !self.prevent_extensions(o)? {
            return Ok(false);
        }
        let keys = self.own_property_keys(o)?;
        for k in keys {
            let mut d = PropertyDescriptor { configurable: Some(false), ..Default::default() };
            if frozen {
                if let Some(cur) = self.get_own_property(o, k)? {
                    if cur.is_data() {
                        d.writable = Some(false);
                    }
                } else {
                    continue;
                }
            }
            self.define_property_or_throw(o, k, d)?;
        }
        Ok(true)
    }

    /// TestIntegrityLevel (7.3.17).
    pub fn test_integrity_level(&mut self, o: ObjRef, frozen: bool) -> JsResult<bool> {
        if self.is_extensible(o)? {
            return Ok(false);
        }
        for k in self.own_property_keys(o)? {
            if let Some(d) = self.get_own_property(o, k)? {
                if d.configurable == Some(true) {
                    return Ok(false);
                }
                if frozen && d.is_data() && d.writable == Some(true) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// ArrayCreate (10.4.2.2).
    pub fn array_create(&mut self, length: f64, proto: Option<ObjRef>) -> JsResult<ObjRef> {
        if length > u32::MAX as f64 {
            return Err(self.range_error("Invalid array length"));
        }
        let proto = proto.or(Some(self.intrinsics.array_prototype));
        Ok(self.new_object_of(proto, ObjectKind::Array { length: length as u32, length_writable: true }))
    }

    /// CreateArrayFromList (7.3.18).
    pub fn create_array_from_list(&mut self, items: &[Value]) -> ObjRef {
        let a = self.new_object_of(
            Some(self.intrinsics.array_prototype),
            ObjectKind::Array { length: 0, length_writable: true },
        );
        for (i, v) in items.iter().enumerate() {
            self.heap.own_put(a, PropertyKey::Index(i as u32), Attrs::DEFAULT, PropValue::Data(*v));
        }
        if let ObjectKind::Array { length, .. } = &mut self.heap.obj_mut(a).kind {
            *length = items.len() as u32;
        }
        a
    }

    /// LengthOfArrayLike (7.3.19).
    pub fn length_of_array_like(&mut self, o: ObjRef) -> JsResult<f64> {
        let k = self.names.length;
        let v = self.get_prop(o, k)?;
        let n = self.to_number(v)?;
        Ok(super::number::to_length(n))
    }

    /// Invoke (7.3.21) on an object.
    pub fn invoke(&mut self, o: ObjRef, key: PropertyKey, args: &[Value]) -> JsResult<Value> {
        let f = self.get_prop(o, key)?;
        self.call(f, Value::Object(o), args)
    }
}
