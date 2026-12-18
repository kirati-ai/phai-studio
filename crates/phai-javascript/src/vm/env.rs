//! Environment records (9.1) as heap cells, and ResolveBinding / GetValue / PutValue for the
//! references they make (9.4.2, 6.2.5).
//!
//! Bindings are found by interned name. A declarative record's binding with no value is in its
//! temporal dead zone (reading or writing it is a ReferenceError). Object records (`with`, the
//! global object) go through the object's internal methods, so getters, setters and
//! `Symbol.unscopables` behave as the spec says.

use std::collections::HashMap;

use crate::runtime::agent::{Agent, JsResult};
use crate::runtime::gc::{Cell, EnvRef, Handle, Heap, ObjRef, StrRef};
use crate::runtime::value::{PropertyKey, Value};

/// One binding of a declarative record.
#[derive(Clone, Copy, Debug)]
pub struct Binding {
    /// `None` until initialized (the temporal dead zone).
    pub value: Option<Value>,
    pub mutable: bool,
    /// An immutable binding made strict: assigning to it throws even in sloppy code.
    pub strict: bool,
    /// Made by CreateMutableBinding(N, true): `eval`'s var bindings, which `delete` may remove.
    pub deletable: bool,
    /// An import binding (CreateImportBinding, 9.1.1.5.5): the exporting module (its index in
    /// the agent's modules) and the name of the binding there, read through on every access.
    pub import: Option<(u32, StrRef)>,
}

/// The `this` of a function record (9.1.1.3): lexical (arrow functions), or bound or not yet.
#[derive(Clone, Copy, Debug)]
pub enum ThisState {
    Lexical,
    Uninitialized,
    Initialized(Value),
}

pub enum EnvKind {
    /// 9.1.1.1
    Declarative,
    /// 9.1.1.3: a function's top record.
    Function { this: ThisState, function: ObjRef, new_target: Value, home_object: Option<ObjRef> },
    /// 9.1.1.2: `with` (with_environment true) or the global object's part of 9.1.1.4.
    Object { object: ObjRef, with: bool },
    /// 9.1.1.4: the object part is `object_record`, the declarative part this record's bindings.
    Global { object_record: EnvRef, global_this: ObjRef, var_names: Vec<StrRef> },
    /// 9.1.1.5: a module's record (its `this` is undefined); `module` indexes the agent's modules.
    Module { module: u32 },
}

pub struct EnvData {
    pub outer: Option<EnvRef>,
    pub kind: EnvKind,
    pub bindings: HashMap<StrRef, Binding>,
    /// The record of a catch clause whose parameter is a plain name: an eval's var may pass it
    /// (B.3.4).
    pub catch: bool,
}

impl EnvData {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        if let Some(o) = self.outer {
            out.push(o.0);
        }
        for (k, b) in &self.bindings {
            out.push(k.0);
            if let Some(v) = b.value {
                v.trace(out);
            }
            if let Some((_, n)) = b.import {
                out.push(n.0);
            }
        }
        match &self.kind {
            EnvKind::Declarative | EnvKind::Module { .. } => {}
            EnvKind::Function { this, function, new_target, home_object } => {
                if let ThisState::Initialized(v) = this {
                    v.trace(out);
                }
                out.push(function.0);
                new_target.trace(out);
                if let Some(h) = home_object {
                    out.push(h.0);
                }
            }
            EnvKind::Object { object, .. } => out.push(object.0),
            EnvKind::Global { object_record, global_this, var_names } => {
                out.push(object_record.0);
                out.push(global_this.0);
                out.extend(var_names.iter().map(|s| s.0));
            }
        }
    }

    pub(crate) fn owned_bytes(&self) -> usize {
        self.bindings.capacity() * 40
    }
}

impl Heap {
    pub fn alloc_env(&mut self, outer: Option<EnvRef>, kind: EnvKind) -> EnvRef {
        EnvRef(self.alloc(Cell::Env(EnvData { outer, kind, bindings: HashMap::new(), catch: false })))
    }

    pub fn env(&self, e: EnvRef) -> &EnvData {
        match self.cell(e.0) {
            Cell::Env(d) => d,
            _ => panic!("not an environment"),
        }
    }

    pub fn env_mut(&mut self, e: EnvRef) -> &mut EnvData {
        match self.cell_mut(e.0) {
            Cell::Env(d) => d,
            _ => panic!("not an environment"),
        }
    }
}

/// A Reference Record (6.2.5) whose base is an environment record, or unresolvable.
#[derive(Clone, Copy, Debug)]
pub enum NameRef {
    Env(EnvRef, StrRef),
    Unresolvable(StrRef),
}

impl Agent {
    /// HasBinding (9.1.1.x.1).
    pub fn env_has_binding(&mut self, e: EnvRef, n: StrRef) -> JsResult<bool> {
        let (object, with) = match &self.heap.env(e).kind {
            EnvKind::Object { object, with } => (*object, *with),
            EnvKind::Global { object_record, .. } => {
                if self.heap.env(e).bindings.contains_key(&n) {
                    return Ok(true);
                }
                let r = *object_record;
                return self.env_has_binding(r, n);
            }
            _ => return Ok(self.heap.env(e).bindings.contains_key(&n)),
        };
        let key = PropertyKey::String(n);
        if !self.has_property(object, key)? {
            return Ok(false);
        }
        if !with {
            return Ok(true);
        }
        // 9.1.1.2.1 steps 4-9: Symbol.unscopables.
        let unscopables = PropertyKey::Symbol(self.symbols.unscopables);
        let u = self.get_prop(object, unscopables)?;
        if let Value::Object(u) = u {
            let blocked = self.get_prop(u, key)?;
            if self.to_boolean(blocked) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// CreateMutableBinding (9.1.1.1.2) in a declarative record.
    pub fn env_create_mutable(&mut self, e: EnvRef, n: StrRef, deletable: bool) {
        self.heap
            .env_mut(e)
            .bindings
            .insert(n, Binding { value: None, mutable: true, strict: false, deletable, import: None });
    }

    /// CreateImmutableBinding (9.1.1.1.3).
    pub fn env_create_immutable(&mut self, e: EnvRef, n: StrRef, strict: bool) {
        self.heap
            .env_mut(e)
            .bindings
            .insert(n, Binding { value: None, mutable: false, strict, deletable: false, import: None });
    }

    /// InitializeBinding (9.1.1.x.4).
    pub fn env_initialize(&mut self, e: EnvRef, n: StrRef, v: Value) -> JsResult<()> {
        let object = match &self.heap.env(e).kind {
            EnvKind::Object { object, .. } => Some(*object),
            EnvKind::Global { object_record, .. } if !self.heap.env(e).bindings.contains_key(&n) => {
                let r = *object_record;
                return self.env_initialize(r, n, v);
            }
            _ => None,
        };
        match object {
            // 9.1.1.2.4: SetMutableBinding on the object.
            Some(_) => self.env_set_mutable(e, n, v, false),
            None => {
                if let Some(b) = self.heap.env_mut(e).bindings.get_mut(&n) {
                    b.value = Some(v);
                }
                Ok(())
            }
        }
    }

    /// SetMutableBinding (9.1.1.x.5).
    pub fn env_set_mutable(&mut self, e: EnvRef, n: StrRef, v: Value, strict: bool) -> JsResult<()> {
        match &self.heap.env(e).kind {
            EnvKind::Object { object, .. } => {
                let object = *object;
                let key = PropertyKey::String(n);
                let still = self.has_property(object, key)?;
                if !still && strict {
                    let name = self.heap.to_rust_string(n);
                    return Err(self.reference_error(&format!("{name} is not defined")));
                }
                if !self.set(object, key, v, Value::Object(object))? && strict {
                    let name = self.heap.to_rust_string(n);
                    return Err(self.type_error(&format!("Cannot assign to read only property '{name}'")));
                }
                return Ok(());
            }
            EnvKind::Global { object_record, .. } if !self.heap.env(e).bindings.contains_key(&n) => {
                let r = *object_record;
                return self.env_set_mutable(r, n, v, strict);
            }
            _ => {}
        }
        let Some(b) = self.heap.env(e).bindings.get(&n).copied() else {
            // 9.1.1.1.5 step 1: a binding removed by delete (eval's var) while in use.
            if strict {
                let name = self.heap.to_rust_string(n);
                return Err(self.reference_error(&format!("{name} is not defined")));
            }
            self.env_create_mutable(e, n, true);
            return self.env_initialize(e, n, v);
        };
        let strict = strict || b.strict;
        if b.value.is_none() {
            let name = self.heap.to_rust_string(n);
            return Err(self.reference_error(&format!("Cannot access '{name}' before initialization")));
        }
        if b.mutable {
            self.heap.env_mut(e).bindings.get_mut(&n).unwrap().value = Some(v);
        } else if strict {
            let name = self.heap.to_rust_string(n);
            return Err(self.type_error(&format!("Assignment to constant variable '{name}'")));
        }
        Ok(())
    }

    /// GetBindingValue (9.1.1.x.6).
    pub fn env_get_value(&mut self, e: EnvRef, n: StrRef, strict: bool) -> JsResult<Value> {
        match &self.heap.env(e).kind {
            EnvKind::Object { object, .. } => {
                let object = *object;
                let key = PropertyKey::String(n);
                if !self.has_property(object, key)? {
                    if strict {
                        let name = self.heap.to_rust_string(n);
                        return Err(self.reference_error(&format!("{name} is not defined")));
                    }
                    return Ok(Value::Undefined);
                }
                return self.get_prop(object, key);
            }
            EnvKind::Global { object_record, .. } if !self.heap.env(e).bindings.contains_key(&n) => {
                let r = *object_record;
                return self.env_get_value(r, n, strict);
            }
            _ => {}
        }
        if let Some((m, name)) = self.heap.env(e).bindings.get(&n).and_then(|b| b.import) {
            // 9.1.1.5.1: an import binding reads the exporting module's binding.
            return match self.modules.records[m as usize].env {
                Some(target) => self.env_get_value(target, name, true),
                None => {
                    let s = self.heap.to_rust_string(n);
                    Err(self.reference_error(&format!("Cannot access '{s}' before initialization")))
                }
            };
        }
        match self.heap.env(e).bindings.get(&n).and_then(|b| b.value) {
            Some(v) => Ok(v),
            None => {
                let name = self.heap.to_rust_string(n);
                Err(self.reference_error(&format!("Cannot access '{name}' before initialization")))
            }
        }
    }

    /// DeleteBinding (9.1.1.x.7).
    pub fn env_delete(&mut self, e: EnvRef, n: StrRef) -> JsResult<bool> {
        match &self.heap.env(e).kind {
            EnvKind::Object { object, .. } => {
                let object = *object;
                return self.delete(object, PropertyKey::String(n));
            }
            EnvKind::Global { object_record, .. } if !self.heap.env(e).bindings.contains_key(&n) => {
                let r = *object_record;
                let gone = self.env_delete(r, n)?;
                if gone {
                    if let EnvKind::Global { var_names, .. } = &mut self.heap.env_mut(e).kind {
                        var_names.retain(|x| *x != n);
                    }
                }
                return Ok(gone);
            }
            _ => {}
        }
        match self.heap.env(e).bindings.get(&n) {
            Some(b) if b.deletable => {
                self.heap.env_mut(e).bindings.remove(&n);
                Ok(true)
            }
            Some(_) => Ok(false),
            None => Ok(true),
        }
    }

    /// WithBaseObject (9.1.1.x.10): the object of a `with` record, else undefined.
    pub fn env_with_base(&self, e: EnvRef) -> Value {
        match &self.heap.env(e).kind {
            EnvKind::Object { object, with: true } => Value::Object(*object),
            _ => Value::Undefined,
        }
    }

    /// ResolveBinding (9.4.2) / GetIdentifierReference (9.1.2.1), walking out from `env`.
    pub fn resolve_binding(&mut self, env: EnvRef, n: StrRef) -> JsResult<NameRef> {
        let mut at = Some(env);
        while let Some(e) = at {
            if self.env_has_binding(e, n)? {
                return Ok(NameRef::Env(e, n));
            }
            at = self.heap.env(e).outer;
        }
        Ok(NameRef::Unresolvable(n))
    }

    /// GetValue (6.2.5.5) of a name reference.
    pub fn get_name_value(&mut self, r: NameRef, strict: bool) -> JsResult<Value> {
        match r {
            NameRef::Env(e, n) => self.env_get_value(e, n, strict),
            NameRef::Unresolvable(n) => {
                let name = self.heap.to_rust_string(n);
                Err(self.reference_error(&format!("{name} is not defined")))
            }
        }
    }

    /// PutValue (6.2.5.6) to a name reference: an unresolvable one makes a global property in
    /// sloppy code and is a ReferenceError in strict code.
    pub fn put_name_value(&mut self, r: NameRef, v: Value, strict: bool, global: ObjRef) -> JsResult<()> {
        match r {
            NameRef::Env(e, n) => self.env_set_mutable(e, n, v, strict),
            NameRef::Unresolvable(n) => {
                if strict {
                    let name = self.heap.to_rust_string(n);
                    return Err(self.reference_error(&format!("{name} is not defined")));
                }
                self.set(global, PropertyKey::String(n), v, Value::Object(global))?;
                Ok(())
            }
        }
    }

    /// GetThisEnvironment (9.4.3): the nearest record that has a `this` binding.
    pub fn this_environment(&self, env: EnvRef) -> EnvRef {
        let mut e = env;
        loop {
            match &self.heap.env(e).kind {
                EnvKind::Function { this: ThisState::Lexical, .. } => {}
                EnvKind::Function { .. } | EnvKind::Global { .. } | EnvKind::Module { .. } => return e,
                _ => {}
            }
            match self.heap.env(e).outer {
                Some(o) => e = o,
                None => return e,
            }
        }
    }

    /// ResolveThisBinding (9.4.4).
    pub fn resolve_this(&mut self, env: EnvRef) -> JsResult<Value> {
        let e = self.this_environment(env);
        match &self.heap.env(e).kind {
            EnvKind::Function { this: ThisState::Initialized(v), .. } => Ok(*v),
            EnvKind::Function { .. } => {
                Err(self.reference_error("Must call super constructor before accessing 'this'"))
            }
            EnvKind::Global { global_this, .. } => Ok(Value::Object(*global_this)),
            _ => Ok(Value::Undefined),
        }
    }

    /// A ReferenceError to throw.
    pub fn reference_error(&mut self, message: &str) -> Value {
        self.new_error(self.intrinsics.reference_error_prototype, message)
    }
}
