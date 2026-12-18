//! The built-ins จ2 needs to run Test262's harness and language tests: the Error constructors,
//! Object with its basic static functions and Object.prototype, Function.prototype.call and
//! apply, `String` as a function, a few Array functions, and JSON.stringify of primitives.
//! Each follows its section of ECMA-262 as far as it goes; the full built-ins are จ3.

mod math;
mod primitive;
pub mod promise;
pub(crate) mod array;
mod string;
mod json;
mod proxy;
mod object;
pub mod iterator;
pub(crate) mod bigint;
pub mod buffer;
pub mod typed;
pub(crate) mod atomics;
mod uri;
pub mod weak;
pub mod disposable;
mod from_async;
pub(crate) mod number_format;
mod reflect;
pub mod date;
pub mod regexp;
pub mod collections;
pub mod intl;
pub mod temporal;

use crate::runtime::agent::{Agent, JsResult, NativeFn};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::ops::PropertyDescriptor;
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

impl Agent {
    /// Defines a built-in method on `o` (writable, not enumerable, configurable; 18).
    pub fn define_builtin(&mut self, o: ObjRef, name: &str, f: NativeFn, length: u32) -> ObjRef {
        let func = self.new_native_function(f, name, length, false);
        let k = self.heap.key(name);
        self.heap.own_put(o, k, Attrs::data(true, false, true), PropValue::Data(Value::Object(func)));
        func
    }

    /// Defines a data property of a built-in object with the given attributes.
    pub fn define_value(&mut self, o: ObjRef, name: &str, v: Value, attrs: Attrs) {
        let k = self.heap.key(name);
        self.heap.own_put(o, k, attrs, PropValue::Data(v));
    }

    /// A constructor `f` and its prototype object linked both ways (non-writable "prototype",
    /// writable "constructor").
    fn link_constructor(&mut self, ctor: ObjRef, proto: ObjRef) {
        let kp = self.names.prototype;
        self.heap.own_put(ctor, kp, Attrs::data(false, false, false), PropValue::Data(Value::Object(proto)));
        let kc = self.names.constructor;
        self.heap.own_put(proto, kc, Attrs::data(true, false, true), PropValue::Data(Value::Object(ctor)));
    }

    /// ToPropertyDescriptor (6.2.6.5).
    pub fn to_property_descriptor(&mut self, v: Value) -> JsResult<PropertyDescriptor> {
        let Value::Object(o) = v else { return Err(self.type_error("Property description must be an object")) };
        let mut d = PropertyDescriptor::default();
        for (name, slot) in [("enumerable", 0), ("configurable", 1), ("value", 2), ("writable", 3), ("get", 4), ("set", 5)] {
            let k = self.heap.key(name);
            if !self.has_property(o, k)? {
                continue;
            }
            let x = self.get_prop(o, k)?;
            match slot {
                0 => d.enumerable = Some(self.to_boolean(x)),
                1 => d.configurable = Some(self.to_boolean(x)),
                2 => d.value = Some(x),
                3 => d.writable = Some(self.to_boolean(x)),
                _ => {
                    if !x.is_undefined() && !self.is_callable(x) {
                        return Err(self.type_error(&format!("Getter or setter must be a function: {name}")));
                    }
                    if slot == 4 {
                        d.get = Some(x);
                    } else {
                        d.set = Some(x);
                    }
                }
            }
        }
        if (d.get.is_some() || d.set.is_some()) && (d.value.is_some() || d.writable.is_some()) {
            return Err(self.type_error("Invalid property descriptor. Cannot both specify accessors and a value or writable attribute"));
        }
        Ok(d)
    }

    /// FromPropertyDescriptor (6.2.6.4).
    pub fn from_property_descriptor(&mut self, d: Option<PropertyDescriptor>) -> Value {
        let Some(d) = d else { return Value::Undefined };
        let o = self.new_plain_object();
        let fields: [(&str, Option<Value>); 6] = [
            ("value", d.value),
            ("writable", d.writable.map(Value::Bool)),
            ("get", d.get),
            ("set", d.set),
            ("enumerable", d.enumerable.map(Value::Bool)),
            ("configurable", d.configurable.map(Value::Bool)),
        ];
        for (name, v) in fields {
            if let Some(v) = v {
                let k = self.heap.key(name);
                self.heap.own_put(o, k, Attrs::DEFAULT, PropValue::Data(v));
            }
        }
        Value::Object(o)
    }

    /// ToObject for the built-ins that accept primitives where wrappers do not exist yet: the
    /// primitive's prototype stands in for reading (จ3 makes real wrapper objects).
    fn object_or_proto(&mut self, v: Value) -> JsResult<ObjRef> {
        match v {
            Value::Object(o) => Ok(o),
            Value::Undefined | Value::Null => Err(self.type_error("Cannot convert undefined or null to object")),
            other => Ok(self.primitive_proto(other)),
        }
    }
}

// ---------------------------------------------------------------------------- errors (20.5)

/// The constructor steps of Error and the NativeErrors (20.5.1.1, 20.5.6.1.1).
fn make_error(agent: &mut Agent, args: &[Value], new_target: Option<ObjRef>, fallback: ObjRef) -> JsResult<Value> {
    // OrdinaryCreateFromConstructor: a new.target without an object "prototype" gives the
    // intrinsic of its own realm (7.3.24).
    let proto = array::proto_from_ctor(agent, new_target, fallback)?;
    let o = agent.new_object_of(Some(proto), ObjectKind::Error);
    let message = arg(args, 0);
    if !message.is_undefined() {
        let m = agent.to_string(message)?;
        let km = agent.names.message;
        agent.heap.own_put(o, km, Attrs::data(true, false, true), PropValue::Data(Value::String(m)));
    }
    // InstallErrorCause (20.5.8.1)
    if let Value::Object(options) = arg(args, 1) {
        let kc = agent.heap.key("cause");
        if agent.has_property(options, kc)? {
            let cause = agent.get_prop(options, kc)?;
            agent.heap.own_put(o, kc, Attrs::data(true, false, true), PropValue::Data(cause));
        }
    }
    Ok(Value::Object(o))
}

macro_rules! error_ctor {
    ($name:ident, $proto:ident) => {
        fn $name(agent: &mut Agent, _this: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
            let fallback = agent.intrinsics.$proto;
            make_error(agent, args, nt, fallback)
        }
    };
}
error_ctor!(error_ctor, error_prototype);
error_ctor!(type_error_ctor, type_error_prototype);
error_ctor!(range_error_ctor, range_error_prototype);
error_ctor!(syntax_error_ctor, syntax_error_prototype);
error_ctor!(reference_error_ctor, reference_error_prototype);
error_ctor!(eval_error_ctor, eval_error_prototype);
error_ctor!(uri_error_ctor, uri_error_prototype);

/// Error.prototype.toString (20.5.3.4).
fn error_to_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(o) = this else { return Err(agent.type_error("Error.prototype.toString called on a non-object")) };
    let kn = agent.names.name;
    let name = agent.get_prop(o, kn)?;
    let name = if name.is_undefined() { agent.heap.intern_str("Error") } else { agent.to_string(name)? };
    let km = agent.names.message;
    let msg = agent.get_prop(o, km)?;
    let msg = if msg.is_undefined() { agent.names.empty } else { agent.to_string(msg)? };
    let (n, m) = (agent.heap.str_len(name), agent.heap.str_len(msg));
    if n == 0 {
        return Ok(Value::String(msg));
    }
    if m == 0 {
        return Ok(Value::String(name));
    }
    let sep = agent.heap.intern_str(": ");
    let a = agent.heap.concat(name, sep).map_err(|_| ()).unwrap_or(name);
    match agent.heap.concat(a, msg) {
        Ok(s) => Ok(Value::String(s)),
        Err(_) => Err(agent.range_error("Invalid string length")),
    }
}

// ---------------------------------------------------------------------------- Object (20.1)

pub(crate) fn object_ctor(agent: &mut Agent, _this: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    if let Some(nt) = nt {
        let object_fn = agent.intrinsics.object_constructor;
        if nt != object_fn {
            let op = agent.intrinsics.object_prototype;
            let proto = array::proto_from_ctor(agent, Some(nt), op)?;
            return Ok(Value::Object(agent.new_object(Some(proto))));
        }
    }
    match arg(args, 0) {
        Value::Undefined | Value::Null => Ok(Value::Object(agent.new_plain_object())),
        v => Ok(Value::Object(agent.to_object(v)?)),
    }
}

fn object_get_prototype_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let v = arg(args, 0);
    let o = match v {
        Value::Object(o) => o,
        Value::Undefined | Value::Null => return Err(agent.type_error("Cannot convert undefined or null to object")),
        other => return Ok(Value::Object(agent.primitive_proto(other))),
    };
    Ok(agent.get_prototype_of(o)?.map(Value::Object).unwrap_or(Value::Null))
}

fn object_set_prototype_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let (o, p) = (arg(args, 0), arg(args, 1));
    if o.is_nullish() {
        return Err(agent.type_error("Object.setPrototypeOf called on null or undefined"));
    }
    let proto = match p {
        Value::Object(p) => Some(p),
        Value::Null => None,
        _ => return Err(agent.type_error("Object prototype may only be an Object or null")),
    };
    let Value::Object(obj) = o else { return Ok(o) };
    if !agent.set_prototype_of(obj, proto)? {
        return Err(agent.type_error("Cannot set the prototype"));
    }
    Ok(o)
}

fn object_define_property(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(o) = arg(args, 0) else { return Err(agent.type_error("Object.defineProperty called on non-object")) };
    let k = agent.to_property_key(arg(args, 1))?;
    let d = agent.to_property_descriptor(arg(args, 2))?;
    agent.define_property_or_throw(o, k, d)?;
    Ok(Value::Object(o))
}

/// ObjectDefineProperties (20.1.2.3.1).
fn define_properties(agent: &mut Agent, o: ObjRef, props: Value) -> JsResult<()> {
    let p = agent.to_object(props)?;
    let keys = agent.own_property_keys(p)?;
    let mut list = Vec::new();
    for k in keys {
        if let Some(pd) = agent.get_own_property(p, k)? {
            if pd.enumerable == Some(true) {
                let dv = agent.get_prop(p, k)?;
                list.push((k, agent.to_property_descriptor(dv)?));
            }
        }
    }
    for (k, d) in list {
        agent.define_property_or_throw(o, k, d)?;
    }
    Ok(())
}

fn object_define_properties(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(o) = arg(args, 0) else { return Err(agent.type_error("Object.defineProperties called on non-object")) };
    define_properties(agent, o, arg(args, 1))?;
    Ok(Value::Object(o))
}

fn object_create(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let proto = match arg(args, 0) {
        Value::Object(p) => Some(p),
        Value::Null => None,
        _ => return Err(agent.type_error("Object prototype may only be an Object or null")),
    };
    let o = agent.new_object(proto);
    let props = arg(args, 1);
    if !props.is_undefined() {
        define_properties(agent, o, props)?;
    }
    Ok(Value::Object(o))
}

fn object_get_own_property_descriptor(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let v = arg(args, 0);
    let k = match v {
        Value::Undefined | Value::Null => return Err(agent.type_error("Cannot convert undefined or null to object")),
        _ => agent.to_property_key(arg(args, 1))?,
    };
    let d = match v {
        Value::Object(o) => agent.get_own_property(o, k)?,
        Value::String(s) => match k {
            PropertyKey::Index(i) if (i as usize) < agent.heap.str_len(s) => {
                let c = agent.get_v(v, k)?;
                Some(PropertyDescriptor::data(c, false, true, false))
            }
            k if k == agent.names.length => {
                Some(PropertyDescriptor::data(Value::Number(agent.heap.str_len(s) as f64), false, false, false))
            }
            _ => None,
        },
        _ => None,
    };
    Ok(agent.from_property_descriptor(d))
}

/// GetOwnPropertyKeys (20.1.2.11.1): strings or symbols.
fn own_keys_of(agent: &mut Agent, v: Value, symbols: bool) -> JsResult<Value> {
    let o = match v {
        Value::Object(o) => o,
        Value::Undefined | Value::Null => return Err(agent.type_error("Cannot convert undefined or null to object")),
        Value::String(s) => {
            let mut list: Vec<Value> = Vec::new();
            if !symbols {
                for i in 0..agent.heap.str_len(s) as u32 {
                    list.push(agent.heap.key_to_value(PropertyKey::Index(i)));
                }
                list.push(agent.string("length"));
            }
            return Ok(Value::Object(agent.create_array_from_list(&list)));
        }
        _ => return Ok(Value::Object(agent.create_array_from_list(&[]))),
    };
    let keys = agent.own_property_keys(o)?;
    let list: Vec<Value> = keys
        .into_iter()
        .filter(|k| matches!(k, PropertyKey::Symbol(_)) == symbols)
        .map(|k| agent.heap.key_to_value(k))
        .collect();
    Ok(Value::Object(agent.create_array_from_list(&list)))
}

fn object_get_own_property_names(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    own_keys_of(agent, arg(args, 0), false)
}

fn object_get_own_property_symbols(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    own_keys_of(agent, arg(args, 0), true)
}

fn object_keys(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    // ToObject (20.1.2.18): a string's wrapper has its indices, its "length" is not enumerable.
    let o = agent.to_object(arg(args, 0))?;
    let keys = agent.own_property_keys(o)?;
    let mut list = Vec::new();
    for k in keys {
        if matches!(k, PropertyKey::Symbol(_)) {
            continue;
        }
        if let Some(d) = agent.get_own_property(o, k)? {
            if d.enumerable == Some(true) {
                list.push(agent.heap.key_to_value(k));
            }
        }
    }
    Ok(Value::Object(agent.create_array_from_list(&list)))
}

fn integrity(agent: &mut Agent, args: &[Value], frozen: bool) -> JsResult<Value> {
    let v = arg(args, 0);
    if let Value::Object(o) = v {
        if !agent.set_integrity_level(o, frozen)? {
            return Err(agent.type_error("Cannot change the integrity level"));
        }
    }
    Ok(v)
}

fn object_freeze(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    integrity(agent, args, true)
}

fn object_seal(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    integrity(agent, args, false)
}

fn object_is_frozen(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    match arg(args, 0) {
        Value::Object(o) => Ok(Value::Bool(agent.test_integrity_level(o, true)?)),
        _ => Ok(Value::Bool(true)),
    }
}

fn object_is_sealed(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    match arg(args, 0) {
        Value::Object(o) => Ok(Value::Bool(agent.test_integrity_level(o, false)?)),
        _ => Ok(Value::Bool(true)),
    }
}

fn object_prevent_extensions(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let v = arg(args, 0);
    if let Value::Object(o) = v {
        if !agent.prevent_extensions(o)? {
            return Err(agent.type_error("Cannot prevent extensions"));
        }
    }
    Ok(v)
}

fn object_is_extensible(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    match arg(args, 0) {
        Value::Object(o) => Ok(Value::Bool(agent.is_extensible(o)?)),
        _ => Ok(Value::Bool(false)),
    }
}

fn object_is(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Bool(agent.same_value(arg(args, 0), arg(args, 1))))
}

fn object_proto_has_own_property(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let k = agent.to_property_key(arg(args, 0))?;
    match this {
        Value::Object(o) => Ok(Value::Bool(agent.has_own_property(o, k)?)),
        Value::Undefined | Value::Null => Err(agent.type_error("Cannot convert undefined or null to object")),
        Value::String(s) => Ok(Value::Bool(match k {
            PropertyKey::Index(i) => (i as usize) < agent.heap.str_len(s),
            k => k == agent.names.length,
        })),
        _ => Ok(Value::Bool(false)),
    }
}

fn object_proto_is_prototype_of(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(mut v) = arg(args, 0) else { return Ok(Value::Bool(false)) };
    let o = agent.object_or_proto(this)?;
    loop {
        match agent.get_prototype_of(v)? {
            None => return Ok(Value::Bool(false)),
            Some(p) if p == o => return Ok(Value::Bool(true)),
            Some(p) => v = p,
        }
    }
}

fn object_proto_property_is_enumerable(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let k = agent.to_property_key(arg(args, 0))?;
    let Value::Object(o) = this else {
        if this.is_nullish() {
            return Err(agent.type_error("Cannot convert undefined or null to object"));
        }
        return Ok(Value::Bool(matches!((this, k), (Value::String(s), PropertyKey::Index(i)) if (i as usize) < agent.heap.str_len(s))));
    };
    Ok(Value::Bool(agent.get_own_property(o, k)?.is_some_and(|d| d.enumerable == Some(true))))
}

/// Object.prototype.toString (20.1.3.6).
pub(crate) fn object_proto_to_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let builtin = match this {
        Value::Undefined => return Ok(agent.string("[object Undefined]")),
        Value::Null => return Ok(agent.string("[object Null]")),
        Value::String(_) => "String",
        Value::Number(_) => "Number",
        Value::Bool(_) => "Boolean",
        // The builtinTag of 20.1.3.6, in its order.
        v if array::is_array(agent, v)? => "Array",
        Value::Object(o) if matches!(agent.heap.obj(o).kind, ObjectKind::Arguments(_)) => "Arguments",
        v if agent.is_callable(v) => "Function",
        Value::Object(o) => match agent.heap.obj(o).kind {
            ObjectKind::Error => "Error",
            ObjectKind::Date(_) => "Date",
            ObjectKind::RegExp(_) => "RegExp",
            ObjectKind::Primitive(Value::String(_)) => "String",
            ObjectKind::Primitive(Value::Number(_)) => "Number",
            ObjectKind::Primitive(Value::Bool(_)) => "Boolean",
            _ => "Object",
        },
        _ => "Object",
    };
    let o = agent.object_or_proto(this)?;
    let tt = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let tag = agent.get(o, tt, this)?;
    let tag = match tag {
        Value::String(s) => agent.heap.to_rust_string(s),
        _ => builtin.to_string(),
    };
    Ok(agent.string(&format!("[object {tag}]")))
}

/// Object.prototype.toLocaleString (20.1.3.5): Invoke(this, "toString").
fn object_proto_to_locale_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    // Invoke(O, "toString"): GetV's ToObject refuses undefined and null (7.3.3).
    if this.is_nullish() {
        return Err(agent.type_error("Object.prototype.toLocaleString called on null or undefined"));
    }
    let kt = agent.names.to_string;
    let f = agent.get_v(this, kt)?;
    agent.call(f, this, &[])
}

fn object_proto_value_of(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    match this {
        Value::Object(_) => Ok(this),
        _ => Ok(Value::Object(agent.to_object(this)?)),
    }
}

// ---------------------------------------------------------------------------- Function (20.2)

fn function_proto_call(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !agent.is_callable(this) {
        return Err(agent.type_error("Function.prototype.call called on a non-function"));
    }
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    agent.call(this, arg(args, 0), rest)
}

/// CreateListFromArrayLike (7.3.18).
pub fn list_from_array_like(agent: &mut Agent, v: Value) -> JsResult<Vec<Value>> {
    let Value::Object(o) = v else { return Err(agent.type_error("CreateListFromArrayLike called on non-object")) };
    let len = agent.length_of_array_like(o)?;
    if len > 1_000_000.0 {
        return Err(agent.range_error("Too many arguments"));
    }
    let mut out = Vec::with_capacity(len as usize);
    for i in 0..len as u32 {
        out.push(agent.get_prop(o, PropertyKey::Index(i))?);
    }
    Ok(out)
}

fn function_proto_apply(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !agent.is_callable(this) {
        return Err(agent.type_error("Function.prototype.apply called on a non-function"));
    }
    let list = match arg(args, 1) {
        Value::Undefined | Value::Null => Vec::new(),
        v => list_from_array_like(agent, v)?,
    };
    agent.call(this, arg(args, 0), &list)
}

fn function_proto_to_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !agent.is_callable(this) {
        return Err(agent.type_error("Function.prototype.toString requires that 'this' be a Function"));
    }
    let Value::Object(o) = this else { unreachable!() };
    // An ECMAScript function: its [[SourceText]] (20.2.3.5 step 2).
    if let ObjectKind::Function(f) = &agent.heap.obj(o).kind {
        if let Some(src) = &f.code.source {
            let (a, b) = (f.code.span.start as usize, f.code.span.end as usize);
            if let Some(text) = src.get(a..b) {
                let text = text.to_string();
                return Ok(agent.string(&text));
            }
        }
    }
    let kn = agent.names.name;
    let name = match agent.get_own_property(o, kn)?.and_then(|d| d.value) {
        Some(Value::String(s)) => agent.heap.to_rust_string(s),
        _ => String::new(),
    };
    // NativeFunction (20.2.3.5): the name is a PropertyName; one made of what no IdentifierName
    // holds (RegExp's `$&`, `$'`) is written computed, `["$&"]`. Bound functions' "bound f" stay.
    let (accessor, bare) = match name.split_once(' ') {
        Some((k @ ("get" | "set"), rest)) => (format!("{k} "), rest.to_string()),
        _ => (String::new(), name.clone()),
    };
    let ident = bare.chars().next().is_none_or(crate::unicode::is_identifier_start)
        && bare.chars().all(crate::unicode::is_identifier_part);
    let shown = if ident || bare.starts_with('[') || bare.contains(' ') { bare } else { format!("[{:?}]", bare) };
    Ok(agent.string(&format!("function {accessor}{shown}() {{ [native code] }}")))
}

// ---------------------------------------------------------------------------- String (22.1)

fn string_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    if let Some(nt) = nt {
        // new String(value) (22.1.1.1 steps 2-5): StringCreate with the new target's prototype.
        let s = match args.first() {
            None => agent.names.empty,
            Some(&v) => agent.to_string(v)?,
        };
        let sp = agent.intrinsics.string_prototype;
        let proto = array::proto_from_ctor(agent, Some(nt), sp)?;
        return Ok(Value::Object(agent.wrap_primitive(Value::String(s), Some(proto))));
    }
    if args.is_empty() {
        return Ok(Value::String(agent.names.empty));
    }
    match args[0] {
        // SymbolDescriptiveString (20.4.3.3.1)
        Value::Symbol(s) => {
            let d = agent.heap.symbol(s).description;
            let d = match d {
                Some(d) => agent.heap.to_rust_string(d),
                None => String::new(),
            };
            Ok(agent.string(&format!("Symbol({d})")))
        }
        v => Ok(Value::String(agent.to_string(v)?)),
    }
}

// ---------------------------------------------------------------------------- iterators

fn array_proto_values(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = agent.to_object(this)?;
    Ok(Value::Object(agent.new_array_iterator(Value::Object(o), 0)))
}

fn array_proto_keys(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = agent.to_object(this)?;
    Ok(Value::Object(agent.new_array_iterator(Value::Object(o), 1)))
}

fn array_proto_entries(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let o = agent.to_object(this)?;
    Ok(Value::Object(agent.new_array_iterator(Value::Object(o), 2)))
}

fn array_iterator_next(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    agent.array_iterator_next(this, false)
}

fn string_iterator_next(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    agent.array_iterator_next(this, true)
}

/// String.prototype [ %Symbol.iterator% ] (22.1.3.36).
fn string_proto_iterator(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if this.is_nullish() {
        return Err(agent.type_error("String.prototype[Symbol.iterator] called on null or undefined"));
    }
    let s = agent.to_string(this)?;
    Ok(Value::Object(agent.new_array_iterator(Value::String(s), 3)))
}

/// %IteratorPrototype% [ %Symbol.iterator% ] (27.1.4.13): returns this.
fn iterator_proto_iterator(_: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(this)
}

// ---------------------------------------------------------------------------- Symbol (20.4)

fn symbol_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    if nt.is_some() {
        return Err(agent.type_error("Symbol is not a constructor"));
    }
    let d = match arg(args, 0) {
        Value::Undefined => None,
        v => Some(agent.to_string(v)?),
    };
    Ok(Value::Symbol(agent.heap.alloc_symbol(d)))
}

fn this_symbol(agent: &mut Agent, this: Value) -> JsResult<crate::runtime::gc::SymRef> {
    match this {
        Value::Symbol(s) => Ok(s),
        Value::Object(o) => match agent.heap.obj(o).kind {
            ObjectKind::Primitive(Value::Symbol(s)) => Ok(s),
            _ => Err(agent.type_error("Symbol.prototype method called on a non-symbol")),
        },
        _ => Err(agent.type_error("Symbol.prototype method called on a non-symbol")),
    }
}

fn symbol_proto_to_string(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_symbol(agent, this)?;
    string_ctor(agent, Value::Undefined, &[Value::Symbol(s)], None)
}

fn symbol_proto_value_of(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Symbol(this_symbol(agent, this)?))
}

fn symbol_proto_description(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_symbol(agent, this)?;
    Ok(agent.heap.symbol(s).description.map(Value::String).unwrap_or(Value::Undefined))
}

// ---------------------------------------------------------------------------- install

/// Puts the built-ins on the realm's global object.
// ---------------------------------------------------------------------------- Function (20.2)

/// The Function constructor (20.2.1.1, CreateDynamicFunction 20.2.1.1.1) for normal functions.
fn function_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    create_dynamic_function(agent, args, nt, "function")
}

/// %GeneratorFunction%, %AsyncFunction%, %AsyncGeneratorFunction% (27.3.1, 27.7.1, 27.4.1).
fn generator_function_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    create_dynamic_function(agent, args, nt, "function*")
}

fn async_function_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    create_dynamic_function(agent, args, nt, "async function")
}

fn async_generator_function_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    create_dynamic_function(agent, args, nt, "async function*")
}

/// CreateDynamicFunction (20.2.1.1.1): `kind` is the source's keywords before the name.
fn create_dynamic_function(agent: &mut Agent, args: &[Value], nt: Option<ObjRef>, kind: &str) -> JsResult<Value> {
    let mut params = Vec::new();
    let mut body = String::new();
    let mut texts: Vec<Vec<u16>> = Vec::with_capacity(args.len());
    for &a in args {
        let s = agent.to_string(a)?;
        texts.push(agent.heap.units_of(s).to_vec());
    }
    let lone = crate::lone_surrogate_base(&texts.iter().map(|t| t.as_slice()).collect::<Vec<_>>());
    let opts = crate::ParseOptions { lone_surrogates: lone, ..Default::default() };
    for (i, u) in texts.iter().enumerate() {
        let t = crate::source_from_units(u, lone);
        if i + 1 == args.len() {
            body = t;
        } else {
            params.push(t);
        }
    }
    let p = params.join(",");
    let body = format!("\n{body}\n");
    // Each part must parse alone as its own (step 17-19: FormalParameters, FunctionBody), so
    // neither can close the other's brackets or open a comment over them.
    let one_function = |src: &str| -> Option<crate::ast::Program> {
        let prog = crate::parse_script(src, &opts).ok()?;
        let ok = matches!(prog.body.as_slice(), [s] if matches!(&s.kind,
            crate::ast::StmtKind::Expr { expr: e, .. } if matches!(&e.kind,
                crate::ast::ExprKind::Paren(inner) if matches!(inner.kind, crate::ast::ExprKind::Function(_)))));
        ok.then_some(prog)
    };
    let whole = format!("({kind} anonymous({p}\n) {{{body}}})");
    let checked = one_function(&format!("({kind} anonymous({p}\n) {{\n}})")).is_some()
        && one_function(&format!("({kind} anonymous(\n) {{{body}}})")).is_some();
    let prog = if checked { one_function(&whole) } else { None };
    let Some(prog) = prog else {
        // The parser's own message when the whole does not parse.
        let msg = match crate::parse_script(&whole, &opts) {
            Err(e) => e.message,
            Ok(_) => "the parameters or body of a Function do not stand alone".to_string(),
        };
        return Err(agent.syntax_error(&msg));
    };
    let crate::ast::StmtKind::Expr { expr: e, .. } = &prog.body[0].kind else { unreachable!() };
    let crate::ast::ExprKind::Paren(inner) = &e.kind else { unreachable!() };
    let crate::ast::ExprKind::Function(f) = &inner.kind else { unreachable!() };
    let mut code = match crate::vm::compile::compile_function(&mut agent.heap, f, crate::vm::bytecode::CodeKind::Normal, Some("anonymous")) {
        Ok(c) => c,
        Err(u) => return Err(agent.abort_unsupported(u.0)),
    };
    // Its [[SourceText]] is the text it was made from (20.2.1.1.1 step 28), unless lone
    // surrogates were stood in for (then the native form is shown).
    if lone.is_none() {
        crate::vm::compile::attach_source(&mut code, &std::sync::Arc::from(whole.as_str()));
    }
    let env = agent.vm.realm.global_env;
    let func = agent.make_function(std::sync::Arc::new(code), env);
    // GetPrototypeFromConstructor(newTarget, %Function.prototype%)
    // The fallback is the kind's own (%GeneratorFunction.prototype% and the others), as made.
    let fp = agent.heap.obj(func).proto.unwrap_or(agent.intrinsics.function_prototype);
    let proto = array::proto_from_ctor(agent, nt, fp)?;
    agent.heap.obj_mut(func).proto = Some(proto);
    Ok(Value::Object(func))
}

/// get Error.prototype.stack: undefined unless `this` has [[ErrorData]]; then the stack
/// trace, an implementation-defined string (empty until frames are recorded with errors).
fn error_stack_get(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(o) = this else { return Err(agent.type_error("Error.prototype.stack getter called on a non-object")) };
    if matches!(agent.heap.obj(o).kind, ObjectKind::Error) {
        let e = agent.names.empty;
        return Ok(Value::String(e));
    }
    Ok(Value::Undefined)
}

/// set Error.prototype.stack: a string only, stored as the receiver's own data property.
fn error_stack_set(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !matches!(this, Value::Object(_)) {
        return Err(agent.type_error("Error.prototype.stack setter called on a non-object"));
    }
    let v = args.first().copied().unwrap_or(Value::Undefined);
    if !matches!(v, Value::String(_)) {
        return Err(agent.type_error("Error.prototype.stack must be set to a string"));
    }
    let (home, ks) = (agent.intrinsics.error_prototype, agent.heap.key("stack"));
    iterator::setter_ignoring_proto(agent, this, home, ks, v)
}

/// %AsyncIteratorPrototype%[@@asyncDispose] (27.1.5.x): awaits this.return(), if any; the
/// promise fulfils with undefined whatever return gave.
fn async_iterator_dispose(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let pc = Value::Object(agent.intrinsics.promise);
    let cap = agent.new_promise_capability(pc)?;
    let started = (|| {
        let kr = agent.heap.key("return");
        let ret = agent.get_v(this, kr)?;
        if ret.is_nullish() {
            return Ok(None);
        }
        if !agent.is_callable(ret) {
            return Err(agent.type_error("Iterator return is not a function"));
        }
        let result = agent.call(ret, this, &[])?;
        Ok(Some(agent.promise_resolve_intrinsic(result)?))
    })();
    match started {
        Ok(None) => {
            agent.call(cap.1, Value::Undefined, &[Value::Undefined])?;
        }
        Ok(Some(p)) => {
            fn to_undefined(_: &mut Agent, _: ObjRef, _: Value, _: &[Value]) -> JsResult<Value> {
                Ok(Value::Undefined)
            }
            let f = agent.new_closure(to_undefined, Vec::new(), 1);
            agent.perform_promise_then(p, promise::ReactionHandler::Js(Value::Object(f)), promise::ReactionHandler::Empty, Some(cap));
        }
        Err(e) => {
            if agent.vm.aborting {
                return Err(e);
            }
            agent.call(cap.2, Value::Undefined, &[e])?;
        }
    }
    Ok(cap.0)
}

/// Function.prototype.bind (20.2.3.2).
/// Function.prototype[@@hasInstance] (20.2.3.6): OrdinaryHasInstance(this, V).
fn function_proto_has_instance(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let v = args.first().copied().unwrap_or(Value::Undefined);
    Ok(Value::Bool(agent.ordinary_has_instance(this, v)?))
}

fn function_proto_bind(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    if !agent.is_callable(this) {
        return Err(agent.type_error("Bind must be called on a function"));
    }
    let Value::Object(target) = this else { unreachable!() };
    let proto = agent.get_prototype_of(target)?;
    let bound_this = arg(args, 0);
    let bound_args: Vec<Value> = args.iter().skip(1).copied().collect();
    let constructor = agent.is_constructor(this);
    let n = bound_args.len() as f64;
    let f = agent.new_object_of(
        proto,
        ObjectKind::BoundFunction(crate::runtime::object::BoundFunction { target, this: bound_this, args: bound_args, constructor }),
    );
    let kl = agent.names.length;
    let mut len = 0.0;
    if agent.has_own_property(target, kl)? {
        if let Value::Number(t) = agent.get_prop(target, kl)? {
            len = if t == f64::INFINITY {
                t
            } else if t == f64::NEG_INFINITY {
                0.0
            } else {
                (crate::runtime::number::to_integer_or_infinity(t) - n).max(0.0)
            };
        }
    }
    let attrs = Attrs::data(false, false, true);
    agent.heap.own_put(f, kl, attrs, PropValue::Data(Value::Number(len)));
    let kn = agent.names.name;
    let name = match agent.get_prop(target, kn)? {
        Value::String(s) => agent.heap.to_rust_string(s),
        _ => String::new(),
    };
    let name = agent.string(&format!("bound {name}"));
    agent.heap.own_put(f, kn, attrs, PropValue::Data(name));
    Ok(Value::Object(f))
}

/// %GeneratorPrototype%.next / return / throw (27.5.1.2-4).
fn generator_next(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    agent.generator_resume(this, arg(args, 0), crate::vm::interp::RESUME_NEXT)
}

fn generator_return(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    agent.generator_resume(this, arg(args, 0), crate::vm::interp::RESUME_RETURN)
}

fn generator_throw(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    agent.generator_resume(this, arg(args, 0), crate::vm::interp::RESUME_THROW)
}

fn return_this(_: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(this)
}

/// %AsyncGeneratorPrototype%.next / return / throw (27.6.1.2-4).
fn async_generator_next(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(agent.async_generator_request(this, arg(args, 0), crate::vm::interp::RESUME_NEXT))
}

fn async_generator_return(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(agent.async_generator_request(this, arg(args, 0), crate::vm::interp::RESUME_RETURN))
}

fn async_generator_throw(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(agent.async_generator_request(this, arg(args, 0), crate::vm::interp::RESUME_THROW))
}

fn global_eval(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    agent.perform_eval(arg(args, 0), false, false)
}

pub fn install(agent: &mut Agent) {
    let g = agent.global_object();
    let wc = Attrs::data(true, false, true);
    let i_op = agent.intrinsics.object_prototype;
    let i_fp = agent.intrinsics.function_prototype;

    // Function (20.2.1) and Math (21.3)
    let function = agent.new_native_function(function_ctor, "Function", 1, true);
    agent.link_constructor(function, i_fp);
    agent.define_value(g, "Function", Value::Object(function), wc);
    agent.define_builtin(i_fp, "bind", function_proto_bind, 1);
    // Function.prototype[@@hasInstance] (20.2.3.6): fixed, so instanceof cannot be changed through it.
    let hi = agent.new_native_function(function_proto_has_instance, "[Symbol.hasInstance]", 1, false);
    let khi = PropertyKey::Symbol(agent.symbols.has_instance);
    agent.heap.own_put(i_fp, khi, Attrs::data(false, false, false), PropValue::Data(Value::Object(hi)));
    // AddRestrictedFunctionProperties (10.2.4): "caller" and "arguments" throw, get or set.
    let tte = agent.intrinsics.throw_type_error;
    for name in ["caller", "arguments"] {
        let k = agent.heap.key(name);
        agent.heap.own_put(i_fp, k, Attrs::accessor(false, true), PropValue::Accessor { get: Some(tte), set: Some(tte) });
    }
    math::install(agent, g);
    primitive::install(agent, g);
    promise::install(agent, g);
    promise::install_more(agent, g);
    reflect::install(agent, g);

    // %AsyncIteratorPrototype%, %AsyncGeneratorFunction.prototype%, %AsyncGeneratorPrototype%
    // (27.1.3, 27.4.3, 27.6.1)
    let aip = agent.new_object_of(Some(i_op), ObjectKind::Ordinary);
    let agfp = agent.new_object_of(Some(i_fp), ObjectKind::Ordinary);
    let agp = agent.new_object_of(Some(aip), ObjectKind::Ordinary);
    agent.intrinsics.async_iterator_prototype = aip;
    promise::install_async_from_sync(agent, aip);
    let ad = agent.new_native_function(async_iterator_dispose, "[Symbol.asyncDispose]", 0, false);
    let kad = PropertyKey::Symbol(agent.symbols.async_dispose);
    agent.heap.own_put(aip, kad, wc, PropValue::Data(Value::Object(ad)));
    agent.intrinsics.async_generator_function_prototype = agfp;
    agent.intrinsics.async_generator_prototype = agp;
    let f = agent.new_native_function(return_this, "[Symbol.asyncIterator]", 0, false);
    let ka = PropertyKey::Symbol(agent.symbols.async_iterator);
    agent.heap.own_put(aip, ka, wc, PropValue::Data(Value::Object(f)));
    let ro = Attrs::data(false, false, true);
    let kp = agent.names.prototype;
    agent.heap.own_put(agfp, kp, ro, PropValue::Data(Value::Object(agp)));
    let kc = agent.names.constructor;
    agent.heap.own_put(agp, kc, ro, PropValue::Data(Value::Object(agfp)));
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let s = agent.string("AsyncGeneratorFunction");
    agent.heap.own_put(agfp, tag, ro, PropValue::Data(s));
    let s = agent.string("AsyncGenerator");
    agent.heap.own_put(agp, tag, ro, PropValue::Data(s));
    for (name, f) in [("next", async_generator_next as NativeFn), ("return", async_generator_return), ("throw", async_generator_throw)] {
        agent.define_builtin(agp, name, f, 1);
    }

    // %GeneratorFunction.prototype% and %GeneratorPrototype% (27.3.3, 27.5.1)
    let gfp = agent.new_object_of(Some(i_fp), ObjectKind::Ordinary);
    let gp = agent.new_object_of(Some(i_op), ObjectKind::Ordinary);
    agent.intrinsics.generator_function_prototype = gfp;
    agent.intrinsics.generator_prototype = gp;
    let ro = Attrs::data(false, false, true);
    let kp = agent.names.prototype;
    agent.heap.own_put(gfp, kp, ro, PropValue::Data(Value::Object(gp)));
    let kc = agent.names.constructor;
    agent.heap.own_put(gp, kc, ro, PropValue::Data(Value::Object(gfp)));
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let s = agent.string("GeneratorFunction");
    agent.heap.own_put(gfp, tag, ro, PropValue::Data(s));
    let s = agent.string("Generator");
    agent.heap.own_put(gp, tag, ro, PropValue::Data(s));
    agent.define_builtin(gp, "next", generator_next, 1);
    agent.define_builtin(gp, "return", generator_return, 1);
    agent.define_builtin(gp, "throw", generator_throw, 1);

    // %GeneratorFunction%, %AsyncFunction%, %AsyncGeneratorFunction%: not globals; each
    // inherits %Function% and links to its prototype, neither writable (27.3.2, 27.7.2, 27.4.2).
    for (name, ctor, proto) in [
        ("GeneratorFunction", generator_function_ctor as NativeFn, agent.intrinsics.generator_function_prototype),
        ("AsyncFunction", async_function_ctor, agent.intrinsics.async_function_prototype),
        ("AsyncGeneratorFunction", async_generator_function_ctor, agent.intrinsics.async_generator_function_prototype),
    ] {
        let c = agent.new_native_function(ctor, name, 1, true);
        agent.heap.obj_mut(c).proto = Some(function);
        let kp = agent.names.prototype;
        agent.heap.own_put(c, kp, Attrs::data(false, false, false), PropValue::Data(Value::Object(proto)));
        let kc = agent.names.constructor;
        agent.heap.own_put(proto, kc, Attrs::data(false, false, true), PropValue::Data(Value::Object(c)));
    }

    // eval (19.2.1): called by another name, an indirect eval.
    let eval = agent.define_builtin(g, "eval", global_eval, 1);
    agent.intrinsics.eval = eval;

    // Object
    let object = agent.intrinsics.object_constructor;
    agent.link_constructor(object, i_op);
    agent.define_value(g, "Object", Value::Object(object), wc);
    for (name, f, len) in [
        ("getPrototypeOf", object_get_prototype_of as NativeFn, 1),
        ("setPrototypeOf", object_set_prototype_of, 2),
        ("defineProperty", object_define_property, 3),
        ("defineProperties", object_define_properties, 2),
        ("create", object_create, 2),
        ("getOwnPropertyDescriptor", object_get_own_property_descriptor, 2),
        ("getOwnPropertyNames", object_get_own_property_names, 1),
        ("getOwnPropertySymbols", object_get_own_property_symbols, 1),
        ("keys", object_keys, 1),
        ("freeze", object_freeze, 1),
        ("seal", object_seal, 1),
        ("isFrozen", object_is_frozen, 1),
        ("isSealed", object_is_sealed, 1),
        ("preventExtensions", object_prevent_extensions, 1),
        ("isExtensible", object_is_extensible, 1),
        ("is", object_is, 2),
    ] {
        agent.define_builtin(object, name, f, len);
    }
    for (name, f, len) in [
        ("hasOwnProperty", object_proto_has_own_property as NativeFn, 1),
        ("isPrototypeOf", object_proto_is_prototype_of, 1),
        ("propertyIsEnumerable", object_proto_property_is_enumerable, 1),
        ("toString", object_proto_to_string, 0),
        ("toLocaleString", object_proto_to_locale_string, 0),
        ("valueOf", object_proto_value_of, 0),
    ] {
        agent.define_builtin(i_op, name, f, len);
    }

    // Function.prototype
    agent.define_builtin(i_fp, "call", function_proto_call, 1);
    agent.define_builtin(i_fp, "apply", function_proto_apply, 2);
    agent.define_builtin(i_fp, "toString", function_proto_to_string, 0);
    // %Function.prototype% has "length" 0 and "name" "" (20.2.3).
    let (kl, kn, empty) = (agent.names.length, agent.names.name, agent.names.empty);
    agent.heap.own_put(i_fp, kl, Attrs::data(false, false, true), PropValue::Data(Value::Number(0.0)));
    agent.heap.own_put(i_fp, kn, Attrs::data(false, false, true), PropValue::Data(Value::String(empty)));

    // Errors
    let error = agent.new_native_function(error_ctor, "Error", 1, true);
    let ep = agent.intrinsics.error_prototype;
    agent.link_constructor(error, ep);
    agent.define_builtin(ep, "toString", error_to_string, 0);
    // Error.prototype.stack (error-stack-accessor): an accessor, so no error carries its own.
    let sg = agent.new_native_function(error_stack_get, "get stack", 0, false);
    let ss = agent.new_native_function(error_stack_set, "set stack", 1, false);
    let ks = agent.heap.key("stack");
    agent.heap.own_put(ep, ks, Attrs::accessor(false, true), PropValue::Accessor { get: Some(sg), set: Some(ss) });
    agent.define_value(g, "Error", Value::Object(error), wc);
    // AggregateError was made before Error: its [[Prototype]] is %Error% too (20.5.7.2).
    let ka = agent.heap.key("AggregateError");
    if let Some((_, PropValue::Data(Value::Object(a)))) = agent.heap.own_raw(g, ka) {
        agent.heap.obj_mut(a).proto = Some(error);
    }
    let natives: [(&str, NativeFn, ObjRef); 6] = [
        ("TypeError", type_error_ctor, agent.intrinsics.type_error_prototype),
        ("RangeError", range_error_ctor, agent.intrinsics.range_error_prototype),
        ("SyntaxError", syntax_error_ctor, agent.intrinsics.syntax_error_prototype),
        ("ReferenceError", reference_error_ctor, agent.intrinsics.reference_error_prototype),
        ("EvalError", eval_error_ctor, agent.intrinsics.eval_error_prototype),
        ("URIError", uri_error_ctor, agent.intrinsics.uri_error_prototype),
    ];
    for (name, f, proto) in natives {
        let c = agent.new_native_function(f, name, 1, true);
        // A NativeError constructor's [[Prototype]] is %Error% (20.5.6.2).
        agent.heap.obj_mut(c).proto = Some(error);
        agent.link_constructor(c, proto);
        agent.define_value(g, name, Value::Object(c), wc);
    }
    disposable::install(agent, g, error);
    date::install(agent, g);

    // String, Array, JSON
    let string = agent.new_native_function(string_ctor, "String", 1, true);
    let sp = agent.intrinsics.string_prototype;
    agent.link_constructor(string, sp);
    string::install(agent, string);
    agent.define_value(g, "String", Value::Object(string), wc);
    array::install(agent, g);
    let ap = agent.intrinsics.array_prototype;
    // Iterators (27.1.4, 23.1.5, 22.1.5)
    let ip = agent.new_plain_object();
    agent.intrinsics.iterator_prototype = ip;
    collections::install(agent, g);
    iterator::install(agent, g);
    let sym_it = PropertyKey::Symbol(agent.symbols.iterator);
    let tag = PropertyKey::Symbol(agent.symbols.to_string_tag);
    let f = agent.new_native_function(iterator_proto_iterator, "[Symbol.iterator]", 0, false);
    agent.heap.own_put(ip, sym_it, wc, PropValue::Data(Value::Object(f)));
    let aip = agent.new_object(Some(ip));
    agent.intrinsics.array_iterator_prototype = aip;
    agent.define_builtin(aip, "next", array_iterator_next, 0);
    let t = agent.string("Array Iterator");
    agent.heap.own_put(aip, tag, Attrs::data(false, false, true), PropValue::Data(t));
    let sip = agent.new_object(Some(ip));
    agent.intrinsics.string_iterator_prototype = sip;
    agent.define_builtin(sip, "next", string_iterator_next, 0);
    let t = agent.string("String Iterator");
    agent.heap.own_put(sip, tag, Attrs::data(false, false, true), PropValue::Data(t));
    let values = agent.define_builtin(ap, "values", array_proto_values, 0);
    agent.intrinsics.array_values = values;
    // %GeneratorPrototype% was made before %IteratorPrototype% was: it inherits it now.
    let (gp, ip) = (agent.intrinsics.generator_prototype, agent.intrinsics.iterator_prototype);
    agent.heap.obj_mut(gp).proto = Some(ip);
    agent.heap.own_put(ap, sym_it, wc, PropValue::Data(Value::Object(values)));
    agent.define_builtin(ap, "keys", array_proto_keys, 0);
    agent.define_builtin(ap, "entries", array_proto_entries, 0);
    let f = agent.new_native_function(string_proto_iterator, "[Symbol.iterator]", 0, false);
    agent.heap.own_put(sp, sym_it, wc, PropValue::Data(Value::Object(f)));

    // Symbol
    let symbol = agent.new_native_function(symbol_ctor, "Symbol", 0, true);
    let syp = agent.intrinsics.symbol_prototype;
    agent.link_constructor(symbol, syp);
    let s = &agent.symbols;
    let wk = [
        ("asyncIterator", s.async_iterator),
        ("hasInstance", s.has_instance),
        ("isConcatSpreadable", s.is_concat_spreadable),
        ("iterator", s.iterator),
        ("match", s.match_),
        ("matchAll", s.match_all),
        ("replace", s.replace),
        ("search", s.search),
        ("species", s.species),
        ("split", s.split),
        ("toPrimitive", s.to_primitive),
        ("toStringTag", s.to_string_tag),
        ("unscopables", s.unscopables),
    ];
    for (name, sym) in wk {
        agent.define_value(symbol, name, Value::Symbol(sym), Attrs::data(false, false, false));
    }
    agent.define_builtin(syp, "toString", symbol_proto_to_string, 0);
    agent.define_builtin(syp, "valueOf", symbol_proto_value_of, 0);
    // Symbol.prototype[@@toPrimitive] (20.4.3.5): thisSymbolValue, configurable only.
    let tp = agent.new_native_function(symbol_proto_value_of, "[Symbol.toPrimitive]", 1, false);
    let ktp = PropertyKey::Symbol(agent.symbols.to_primitive);
    agent.heap.own_put(syp, ktp, Attrs::data(false, false, true), PropValue::Data(Value::Object(tp)));
    let getter = agent.new_native_function(symbol_proto_description, "get description", 0, false);
    let kd = agent.heap.key("description");
    agent.heap.own_put(syp, kd, Attrs::accessor(false, true), PropValue::Accessor { get: Some(getter), set: None });
    let t = agent.string("Symbol");
    agent.heap.own_put(syp, tag, Attrs::data(false, false, true), PropValue::Data(t));
    agent.define_value(g, "Symbol", Value::Object(symbol), wc);

    json::install(agent, g);
    proxy::install(agent, g);
    object::install(agent, g);
    bigint::install(agent, g);
    buffer::install(agent, g);
    typed::install(agent, g);
    atomics::install(agent, g);
    uri::install(agent, g);
    weak::install(agent, g);
    // After %IteratorPrototype%, which its string iterator's prototype inherits.
    regexp::install(agent, g);
    intl::install(agent, g);
    temporal::install(agent, g);
}
