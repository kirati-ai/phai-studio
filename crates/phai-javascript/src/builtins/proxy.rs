//! The Proxy constructor and Proxy.revocable (28.2); the exotic object is runtime/proxy.rs.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use crate::runtime::agent::{Agent, JsResult};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::ObjectKind;
use crate::runtime::shape::Attrs;
use crate::runtime::value::Value;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::Undefined)
}

/// Proxy (28.2.1.1).
fn proxy_ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    if nt.is_none() {
        return Err(agent.type_error("Constructor Proxy requires 'new'"));
    }
    Ok(Value::Object(agent.proxy_create(arg(args, 0), arg(args, 1))?))
}

/// A revocation function (28.2.2.1.1): slot 0 is the proxy, or null once used.
fn revoke(agent: &mut Agent, f: ObjRef, _: Value, _: &[Value]) -> JsResult<Value> {
    let slot = match &agent.heap.obj(f).kind {
        ObjectKind::Closure(c) => c.slots[0],
        _ => unreachable!(),
    };
    if let Value::Object(p) = slot {
        if let ObjectKind::Closure(c) = &mut agent.heap.obj_mut(f).kind {
            c.slots[0] = Value::Null;
        }
        agent.proxy_revoke(p);
    }
    Ok(Value::Undefined)
}

/// Proxy.revocable (28.2.2.1).
fn proxy_revocable(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let p = agent.proxy_create(arg(args, 0), arg(args, 1))?;
    let r = agent.new_closure(revoke, vec![Value::Object(p)], 0);
    let o = agent.new_plain_object();
    let (kp, kr) = (agent.heap.key("proxy"), agent.heap.key("revoke"));
    agent.create_data_property_or_throw(o, kp, Value::Object(p))?;
    agent.create_data_property_or_throw(o, kr, Value::Object(r))?;
    Ok(Value::Object(o))
}

pub(crate) fn install(agent: &mut Agent, g: ObjRef) {
    // No "prototype": proxies take none from it (28.2.2).
    let proxy = agent.new_native_function(proxy_ctor, "Proxy", 2, true);
    agent.define_builtin(proxy, "revocable", proxy_revocable, 2);
    agent.define_value(g, "Proxy", Value::Object(proxy), Attrs::data(true, false, true));
}
