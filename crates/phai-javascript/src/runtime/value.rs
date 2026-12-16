//! ECMAScript language values (6.1) and property keys (6.1.7).

use super::gc::{BigRef, Heap, ObjRef, StrRef, SymRef};

/// A language value (6.1). 16 bytes: the tag and an f64 or a handle.
#[derive(Clone, Copy, Debug)]
pub enum Value {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(StrRef),
    Symbol(SymRef),
    BigInt(BigRef),
    Object(ObjRef),
}

impl Value {
    pub fn is_undefined(&self) -> bool {
        matches!(self, Value::Undefined)
    }

    pub fn is_nullish(&self) -> bool {
        matches!(self, Value::Undefined | Value::Null)
    }

    pub fn as_object(&self) -> Option<ObjRef> {
        match *self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// The same handle or the same primitive bits: identity, not a language equality (those are
    /// [`Heap::same_value`] and the rest).
    pub fn identical(&self, other: &Value) -> bool {
        match (*self, *other) {
            (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a.to_bits() == b.to_bits(),
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Symbol(a), Value::Symbol(b)) => a == b,
            (Value::BigInt(a), Value::BigInt(b)) => a == b,
            (Value::Object(a), Value::Object(b)) => a == b,
            _ => false,
        }
    }
}

/// A property key (6.1.7): a String or a Symbol. Strings that are array indices are kept as
/// numbers, so `"5"` and `5` are one key; other strings are interned, so keys compare by handle.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum PropertyKey {
    /// An array index: an integer below 2^32 - 1 (as a canonical numeric string).
    Index(u32),
    /// Any other String, interned.
    String(StrRef),
    Symbol(SymRef),
}

impl PropertyKey {
    pub fn is_symbol(&self) -> bool {
        matches!(self, PropertyKey::Symbol(_))
    }

    pub(crate) fn trace(&self, out: &mut Vec<super::gc::Handle>) {
        match *self {
            PropertyKey::Index(_) => {}
            PropertyKey::String(s) => out.push(s.0),
            PropertyKey::Symbol(s) => out.push(s.0),
        }
    }
}

impl Heap {
    /// The key for a String value (array index or interned string).
    pub fn key_from_string(&mut self, s: StrRef) -> PropertyKey {
        if let Some(i) = self.units_of(s).array_index() {
            return PropertyKey::Index(i);
        }
        PropertyKey::String(self.intern(s))
    }

    /// The key for Rust text.
    pub fn key(&mut self, text: &str) -> PropertyKey {
        let s = self.intern_str(text);
        match self.units(s).array_index() {
            Some(i) => PropertyKey::Index(i),
            None => PropertyKey::String(s),
        }
    }

    /// A key as a language value (a String or a Symbol): what OwnPropertyKeys hands out.
    pub fn key_to_value(&mut self, k: PropertyKey) -> Value {
        match k {
            PropertyKey::Index(i) => Value::String(self.intern_str(&i.to_string())),
            PropertyKey::String(s) => Value::String(s),
            PropertyKey::Symbol(s) => Value::Symbol(s),
        }
    }

    /// A key as text, for messages.
    pub fn key_text(&mut self, k: PropertyKey) -> String {
        match k {
            PropertyKey::Index(i) => i.to_string(),
            PropertyKey::String(s) => self.to_rust_string(s),
            PropertyKey::Symbol(s) => match self.symbol(s).description {
                Some(d) => format!("Symbol({})", self.to_rust_string(d)),
                None => "Symbol()".into(),
            },
        }
    }

    /// The `typeof` operator's answer (13.5.3), but for objects, which ask whether they are callable.
    pub fn type_of_primitive(&self, v: &Value) -> &'static str {
        match v {
            Value::Undefined => "undefined",
            Value::Null => "object",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Symbol(_) => "symbol",
            Value::BigInt(_) => "bigint",
            Value::Object(_) => "object",
        }
    }
}
