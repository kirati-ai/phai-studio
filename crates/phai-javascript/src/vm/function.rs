//! ECMAScript function objects (10.2): the internal slots a compiled function carries.

use std::sync::Arc;

use super::bytecode::Code;
use crate::runtime::gc::{EnvRef, Handle, ObjRef};
use crate::runtime::value::{PropertyKey, Value};

/// [[ThisMode]] (10.2): lexical for arrows, strict or global otherwise.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThisMode {
    Lexical,
    Strict,
    Global,
}

/// A function object's internal slots (table 30).
pub struct JsFunction {
    /// [[ECMAScriptCode]] and [[FormalParameters]], compiled.
    pub code: Arc<Code>,
    /// [[Environment]]
    pub env: EnvRef,
    pub this_mode: ThisMode,
    /// [[HomeObject]] (methods: where `super` looks).
    pub home_object: Option<ObjRef>,
    /// [[ConstructorKind]] base or derived, and whether it may be called with `new` at all.
    pub constructible: bool,
    /// [[Fields]] of a class constructor (15.7.10): (key, initializer function or none).
    /// The class's instance fields, in order: key, initializer, whether the key is a private
    /// name (then `PropertyKey::Symbol` holds it).
    pub fields: Vec<(PropertyKey, Option<ObjRef>, bool)>,
    /// The class's instance private methods and accessors, added before the fields.
    pub private_methods: Vec<(crate::runtime::gc::SymRef, crate::runtime::object::PrivateElement)>,
    /// A class's static fields and blocks while its definition is evaluated (15.7.14 step 31),
    /// emptied when they have run.
    pub statics: Vec<StaticElement>,
}

/// A static element of a class, run in order once the class is defined.
pub enum StaticElement {
    Field(PropertyKey, Option<ObjRef>, bool),
    Block(ObjRef),
}

impl JsFunction {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>, epoch: u64) {
        self.code.trace(epoch, out);
        out.push(self.env.0);
        if let Some(h) = self.home_object {
            out.push(h.0);
        }
        for (k, f, _) in &self.fields {
            k.trace(out);
            if let Some(f) = f {
                out.push(f.0);
            }
        }
        for (s, e) in &self.private_methods {
            out.push(s.0);
            e.trace(out);
        }
        for s in &self.statics {
            match s {
                StaticElement::Field(k, f, _) => {
                    k.trace(out);
                    if let Some(f) = f {
                        out.push(f.0);
                    }
                }
                StaticElement::Block(b) => out.push(b.0),
            }
        }
    }
}

/// For-in's walk (14.7.5.10 CreateForInIterator, written as its informative definition): the
/// object, the keys of the object now being walked, which were seen, and where the walk is.
#[derive(Default)]
pub struct ForInState {
    pub object: Option<ObjRef>,
    /// The string keys of `object`, from its [[OwnPropertyKeys]].
    pub keys: Vec<PropertyKey>,
    pub next: usize,
    /// Keys already given or shadowed (a set: a walk over many keys stays linear).
    pub visited: std::collections::HashSet<PropertyKey>,
    pub started: bool,
    /// `keys` are a string's own indices, given before its prototype's chain is walked.
    pub pending_own: bool,
}

impl ForInState {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        if let Some(o) = self.object {
            out.push(o.0);
        }
        for k in self.keys.iter().chain(&self.visited) {
            k.trace(out);
        }
    }
}

/// An Iterator Record (7.4.1): [[Iterator]], [[NextMethod]], [[Done]].
pub struct IterRecord {
    pub iterator: Value,
    pub next: Value,
    pub done: bool,
}

/// What an Array or String Iterator walks: `None` once it is done.
pub struct ArrayIter {
    pub target: Option<Value>,
    pub index: u32,
    /// 0 values, 1 keys, 2 entries; 3 a string's code points.
    pub kind: u8,
}
