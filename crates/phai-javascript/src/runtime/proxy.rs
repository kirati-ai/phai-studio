//! Proxy exotic objects (10.5): every internal method asks the handler's trap, then checks
//! the answer against the target's invariants, as the spec's steps say.
//!
//! What a hostile page can give: proxies of proxies to any depth (each trap checks the native
//! stack, so a chain a hundred thousand long is a RangeError, not a crash), traps that revoke
//! the proxy they serve, or change the target, while they run (everything is read again after
//! the trap), ownKeys answers with duplicates or millions of keys (a HashSet, linear).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::collections::HashSet;

use super::agent::{Agent, JsResult};
use super::gc::ObjRef;
use super::object::ObjectKind;
use super::ops::PropertyDescriptor;
use super::value::{PropertyKey, Value};

/// [[ProxyTarget]] and [[ProxyHandler]] (both None once revoked); whether it has [[Call]] and
/// [[Construct]] (fixed when it is made, from its target).
pub struct ProxyData {
    pub target: Option<ObjRef>,
    pub handler: Option<ObjRef>,
    pub callable: bool,
    pub constructor: bool,
}

impl ProxyData {
    pub(crate) fn trace(&self, out: &mut Vec<super::gc::Handle>) {
        if let Some(t) = self.target {
            out.push(t.0);
        }
        if let Some(h) = self.handler {
            out.push(h.0);
        }
    }
}

impl Agent {
    pub fn is_proxy(&self, o: ObjRef) -> bool {
        matches!(self.heap.obj(o).kind, ObjectKind::Proxy(_))
    }

    /// ProxyCreate (10.5.14).
    pub fn proxy_create(&mut self, target: Value, handler: Value) -> JsResult<ObjRef> {
        let (Value::Object(t), Value::Object(h)) = (target, handler) else {
            return Err(self.type_error("Cannot create proxy with a non-object as target or handler"));
        };
        let data = ProxyData {
            target: Some(t),
            handler: Some(h),
            callable: self.is_callable(target),
            constructor: self.is_constructor(target),
        };
        Ok(self.new_object_of(None, ObjectKind::Proxy(data)))
    }

    /// Revokes a proxy: its target and handler are gone.
    pub(crate) fn proxy_revoke(&mut self, p: ObjRef) {
        if let ObjectKind::Proxy(d) = &mut self.heap.obj_mut(p).kind {
            d.target = None;
            d.handler = None;
        }
    }

    /// The target and handler, or a TypeError if revoked; and the trap `name` (GetMethod).
    fn proxy_trap(&mut self, p: ObjRef, name: &str) -> JsResult<(ObjRef, ObjRef, Option<Value>)> {
        self.check_native_stack()?;
        let (t, h) = match &self.heap.obj(p).kind {
            ObjectKind::Proxy(ProxyData { target: Some(t), handler: Some(h), .. }) => (*t, *h),
            _ => return Err(self.type_error(&format!("Cannot perform '{name}' on a proxy that has been revoked"))),
        };
        let k = self.heap.key(name);
        let trap = self.get_method(h, k, Value::Object(h))?;
        Ok((t, h, trap))
    }

    /// The target of a proxy (TypeError if revoked): IsArray (7.2.2) looks through it.
    pub(crate) fn proxy_target(&mut self, p: ObjRef) -> JsResult<ObjRef> {
        match &self.heap.obj(p).kind {
            ObjectKind::Proxy(ProxyData { target: Some(t), .. }) => Ok(*t),
            _ => Err(self.type_error("Cannot perform 'IsArray' on a proxy that has been revoked")),
        }
    }

    fn key_value(&mut self, key: PropertyKey) -> Value {
        self.heap.key_to_value(key)
    }

    /// 10.5.1
    pub(crate) fn proxy_get_prototype_of(&mut self, p: ObjRef) -> JsResult<Option<ObjRef>> {
        let (t, h, trap) = self.proxy_trap(p, "getPrototypeOf")?;
        let Some(trap) = trap else { return self.get_prototype_of(t) };
        let r = self.call(trap, Value::Object(h), &[Value::Object(t)])?;
        let proto = match r {
            Value::Object(o) => Some(o),
            Value::Null => None,
            _ => return Err(self.type_error("'getPrototypeOf' on proxy: trap returned neither object nor null")),
        };
        if self.is_extensible(t)? {
            return Ok(proto);
        }
        if self.get_prototype_of(t)? != proto {
            return Err(self.type_error("'getPrototypeOf' on proxy: proxy target is non-extensible but the trap did not return its actual prototype"));
        }
        Ok(proto)
    }

    /// 10.5.2
    pub(crate) fn proxy_set_prototype_of(&mut self, p: ObjRef, v: Option<ObjRef>) -> JsResult<bool> {
        let (t, h, trap) = self.proxy_trap(p, "setPrototypeOf")?;
        let Some(trap) = trap else { return self.set_prototype_of(t, v) };
        let vv = v.map_or(Value::Null, Value::Object);
        let r = self.call(trap, Value::Object(h), &[Value::Object(t), vv])?;
        if !self.to_boolean(r) {
            return Ok(false);
        }
        if self.is_extensible(t)? {
            return Ok(true);
        }
        if self.get_prototype_of(t)? != v {
            return Err(self.type_error("'setPrototypeOf' on proxy: trap returned truish for setting a new prototype on the non-extensible proxy target"));
        }
        Ok(true)
    }

    /// 10.5.3
    pub(crate) fn proxy_is_extensible(&mut self, p: ObjRef) -> JsResult<bool> {
        let (t, h, trap) = self.proxy_trap(p, "isExtensible")?;
        let Some(trap) = trap else { return self.is_extensible(t) };
        let r = self.call(trap, Value::Object(h), &[Value::Object(t)])?;
        let b = self.to_boolean(r);
        if b != self.is_extensible(t)? {
            return Err(self.type_error("'isExtensible' on proxy: trap result does not reflect extensibility of proxy target"));
        }
        Ok(b)
    }

    /// 10.5.4
    pub(crate) fn proxy_prevent_extensions(&mut self, p: ObjRef) -> JsResult<bool> {
        let (t, h, trap) = self.proxy_trap(p, "preventExtensions")?;
        let Some(trap) = trap else { return self.prevent_extensions(t) };
        let r = self.call(trap, Value::Object(h), &[Value::Object(t)])?;
        let b = self.to_boolean(r);
        if b && self.is_extensible(t)? {
            return Err(self.type_error("'preventExtensions' on proxy: trap returned truish but the proxy target is extensible"));
        }
        Ok(b)
    }

    /// IsCompatiblePropertyDescriptor (10.1.6.2).
    fn compatible(&mut self, extensible: bool, desc: PropertyDescriptor, current: Option<PropertyDescriptor>) -> bool {
        let key = PropertyKey::String(self.names.empty);
        self.validate_and_apply(None, key, extensible, desc, current)
    }

    /// 10.5.5
    pub(crate) fn proxy_get_own_property(&mut self, p: ObjRef, key: PropertyKey) -> JsResult<Option<PropertyDescriptor>> {
        let (t, h, trap) = self.proxy_trap(p, "getOwnPropertyDescriptor")?;
        let Some(trap) = trap else { return self.get_own_property(t, key) };
        let kv = self.key_value(key);
        let r = self.call(trap, Value::Object(h), &[Value::Object(t), kv])?;
        if !matches!(r, Value::Object(_) | Value::Undefined) {
            return Err(self.type_error("'getOwnPropertyDescriptor' on proxy: trap returned neither object nor undefined"));
        }
        let target_desc = self.get_own_property(t, key)?;
        if r.is_undefined() {
            let Some(td) = target_desc else { return Ok(None) };
            if td.configurable == Some(false) {
                return Err(self.type_error("'getOwnPropertyDescriptor' on proxy: trap returned undefined for a non-configurable property"));
            }
            if !self.is_extensible(t)? {
                return Err(self.type_error("'getOwnPropertyDescriptor' on proxy: trap returned undefined for a property of a non-extensible target"));
            }
            return Ok(None);
        }
        let extensible = self.is_extensible(t)?;
        let mut rd = self.to_property_descriptor(r)?;
        rd.complete();
        if !self.compatible(extensible, rd, target_desc) {
            return Err(self.type_error("'getOwnPropertyDescriptor' on proxy: trap returned a descriptor incompatible with the target's"));
        }
        if rd.configurable == Some(false) {
            match target_desc {
                None | Some(PropertyDescriptor { configurable: Some(true), .. }) => {
                    return Err(self.type_error("'getOwnPropertyDescriptor' on proxy: trap reported non-configurability for a configurable or missing property"));
                }
                Some(td) => {
                    if rd.writable == Some(false) && td.writable == Some(true) {
                        return Err(self.type_error("'getOwnPropertyDescriptor' on proxy: trap reported non-configurable and non-writable for a writable property"));
                    }
                }
            }
        }
        Ok(Some(rd))
    }

    /// 10.5.6
    pub(crate) fn proxy_define_own_property(&mut self, p: ObjRef, key: PropertyKey, desc: PropertyDescriptor) -> JsResult<bool> {
        let (t, h, trap) = self.proxy_trap(p, "defineProperty")?;
        let Some(trap) = trap else { return self.define_own_property(t, key, desc) };
        let d = self.from_property_descriptor(Some(desc));
        let kv = self.key_value(key);
        let r = self.call(trap, Value::Object(h), &[Value::Object(t), kv, d])?;
        if !self.to_boolean(r) {
            return Ok(false);
        }
        let target_desc = self.get_own_property(t, key)?;
        let extensible = self.is_extensible(t)?;
        let setting_config_false = desc.configurable == Some(false);
        match target_desc {
            None => {
                if !extensible {
                    return Err(self.type_error("'defineProperty' on proxy: trap returned truish for adding a property to a non-extensible target"));
                }
                if setting_config_false {
                    return Err(self.type_error("'defineProperty' on proxy: trap returned truish for defining a non-configurable property that is missing on the target"));
                }
            }
            Some(td) => {
                if !self.compatible(extensible, desc, Some(td)) {
                    return Err(self.type_error("'defineProperty' on proxy: trap returned truish for a descriptor incompatible with the target's"));
                }
                if setting_config_false && td.configurable == Some(true) {
                    return Err(self.type_error("'defineProperty' on proxy: trap returned truish for making a configurable property non-configurable"));
                }
                if td.is_data() && td.configurable == Some(false) && td.writable == Some(true) && desc.writable == Some(false) {
                    return Err(self.type_error("'defineProperty' on proxy: trap returned truish for making a non-configurable writable property non-writable"));
                }
            }
        }
        Ok(true)
    }

    /// 10.5.7
    pub(crate) fn proxy_has(&mut self, p: ObjRef, key: PropertyKey) -> JsResult<bool> {
        let (t, h, trap) = self.proxy_trap(p, "has")?;
        let Some(trap) = trap else { return self.has_property(t, key) };
        let kv = self.key_value(key);
        let r = self.call(trap, Value::Object(h), &[Value::Object(t), kv])?;
        let b = self.to_boolean(r);
        if !b {
            if let Some(td) = self.get_own_property(t, key)? {
                if td.configurable == Some(false) {
                    return Err(self.type_error("'has' on proxy: trap returned falsish for a non-configurable property"));
                }
                if !self.is_extensible(t)? {
                    return Err(self.type_error("'has' on proxy: trap returned falsish for a property of a non-extensible target"));
                }
            }
        }
        Ok(b)
    }

    /// 10.5.8
    pub(crate) fn proxy_get(&mut self, p: ObjRef, key: PropertyKey, receiver: Value) -> JsResult<Value> {
        let (t, h, trap) = self.proxy_trap(p, "get")?;
        let Some(trap) = trap else { return self.get(t, key, receiver) };
        let kv = self.key_value(key);
        let r = self.call(trap, Value::Object(h), &[Value::Object(t), kv, receiver])?;
        if let Some(td) = self.get_own_property(t, key)? {
            if td.configurable == Some(false) {
                if td.is_data() && td.writable == Some(false) && !self.same_value(r, td.value.unwrap_or(Value::Undefined)) {
                    return Err(self.type_error("'get' on proxy: a non-configurable, non-writable property must report its actual value"));
                }
                if td.is_accessor() && td.get.is_none_or(|g| g.is_undefined()) && !r.is_undefined() {
                    return Err(self.type_error("'get' on proxy: a non-configurable accessor without a getter must report undefined"));
                }
            }
        }
        Ok(r)
    }

    /// 10.5.9
    pub(crate) fn proxy_set(&mut self, p: ObjRef, key: PropertyKey, v: Value, receiver: Value) -> JsResult<bool> {
        let (t, h, trap) = self.proxy_trap(p, "set")?;
        let Some(trap) = trap else { return self.set(t, key, v, receiver) };
        let kv = self.key_value(key);
        let r = self.call(trap, Value::Object(h), &[Value::Object(t), kv, v, receiver])?;
        if !self.to_boolean(r) {
            return Ok(false);
        }
        if let Some(td) = self.get_own_property(t, key)? {
            if td.configurable == Some(false) {
                if td.is_data() && td.writable == Some(false) && !self.same_value(v, td.value.unwrap_or(Value::Undefined)) {
                    return Err(self.type_error("'set' on proxy: trap returned truish for a non-configurable, non-writable property with a different value"));
                }
                if td.is_accessor() && td.set.is_none_or(|s| s.is_undefined()) {
                    return Err(self.type_error("'set' on proxy: trap returned truish for a non-configurable accessor without a setter"));
                }
            }
        }
        Ok(true)
    }

    /// 10.5.10
    pub(crate) fn proxy_delete(&mut self, p: ObjRef, key: PropertyKey) -> JsResult<bool> {
        let (t, h, trap) = self.proxy_trap(p, "deleteProperty")?;
        let Some(trap) = trap else { return self.delete(t, key) };
        let kv = self.key_value(key);
        let r = self.call(trap, Value::Object(h), &[Value::Object(t), kv])?;
        if !self.to_boolean(r) {
            return Ok(false);
        }
        let Some(td) = self.get_own_property(t, key)? else { return Ok(true) };
        if td.configurable == Some(false) {
            return Err(self.type_error("'deleteProperty' on proxy: trap returned truish for a non-configurable property"));
        }
        if !self.is_extensible(t)? {
            return Err(self.type_error("'deleteProperty' on proxy: trap returned truish for a property of a non-extensible target"));
        }
        Ok(true)
    }

    /// 10.5.11
    pub(crate) fn proxy_own_keys(&mut self, p: ObjRef) -> JsResult<Vec<PropertyKey>> {
        let (t, h, trap) = self.proxy_trap(p, "ownKeys")?;
        let Some(trap) = trap else { return self.own_property_keys(t) };
        let r = self.call(trap, Value::Object(h), &[Value::Object(t)])?;
        let Value::Object(ro) = r else {
            return Err(self.type_error("'ownKeys' on proxy: trap returned a non-object"));
        };
        // CreateListFromArrayLike(r, property-key).
        let len = self.length_of_array_like(ro)?;
        let mut keys = Vec::new();
        let mut seen: HashSet<PropertyKey> = HashSet::new();
        let mut i = 0.0;
        while i < len {
            self.native_step()?;
            let ik = self.to_property_key(Value::Number(i))?;
            let v = self.get_prop(ro, ik)?;
            if !matches!(v, Value::String(_) | Value::Symbol(_)) {
                return Err(self.type_error("'ownKeys' on proxy: a key is neither a string nor a symbol"));
            }
            let k = self.to_property_key(v)?;
            if !seen.insert(k) {
                return Err(self.type_error("'ownKeys' on proxy: trap returned duplicate entries"));
            }
            keys.push(k);
            i += 1.0;
        }
        let extensible = self.is_extensible(t)?;
        let target_keys = self.own_property_keys(t)?;
        let (mut configurable, mut fixed) = (Vec::new(), Vec::new());
        for k in target_keys {
            match self.get_own_property(t, k)? {
                Some(d) if d.configurable == Some(false) => fixed.push(k),
                _ => configurable.push(k),
            }
        }
        if extensible && fixed.is_empty() {
            return Ok(keys);
        }
        let mut unchecked = seen;
        for k in fixed {
            if !unchecked.remove(&k) {
                return Err(self.type_error("'ownKeys' on proxy: trap result did not include a non-configurable key"));
            }
        }
        if extensible {
            return Ok(keys);
        }
        for k in configurable {
            if !unchecked.remove(&k) {
                return Err(self.type_error("'ownKeys' on proxy: trap result did not include a key of the non-extensible target"));
            }
        }
        if !unchecked.is_empty() {
            return Err(self.type_error("'ownKeys' on proxy: trap returned extra keys for a non-extensible target"));
        }
        Ok(keys)
    }

    /// 10.5.12
    pub(crate) fn proxy_call(&mut self, p: ObjRef, this: Value, args: &[Value]) -> JsResult<Value> {
        let (t, h, trap) = self.proxy_trap(p, "apply")?;
        let Some(trap) = trap else { return self.call(Value::Object(t), this, args) };
        let a = self.create_array_from_list(args);
        self.call(trap, Value::Object(h), &[Value::Object(t), this, Value::Object(a)])
    }

    /// 10.5.13
    pub(crate) fn proxy_construct(&mut self, p: ObjRef, args: &[Value], new_target: ObjRef) -> JsResult<Value> {
        let (t, h, trap) = self.proxy_trap(p, "construct")?;
        let Some(trap) = trap else { return self.construct(Value::Object(t), args, Some(new_target)) };
        let a = self.create_array_from_list(args);
        let r = self.call(trap, Value::Object(h), &[Value::Object(t), Value::Object(a), Value::Object(new_target)])?;
        if !matches!(r, Value::Object(_)) {
            return Err(self.type_error("'construct' on proxy: trap returned non-object"));
        }
        Ok(r)
    }
}
