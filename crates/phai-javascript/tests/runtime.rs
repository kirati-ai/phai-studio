//! จ1: values, objects, shapes and the garbage collector.

use phai_javascript::runtime::agent::JsResult;
use phai_javascript::runtime::convert::Hint;
use phai_javascript::runtime::string::MAX_STRING_LENGTH;
use phai_javascript::runtime::{Agent, ObjRef, PropertyDescriptor, PropertyKey, Value};

fn num(v: Value) -> f64 {
    match v {
        Value::Number(n) => n,
        other => panic!("not a number: {:?}", other),
    }
}

fn text(a: &mut Agent, v: Value) -> String {
    let s = a.to_string(v).unwrap();
    a.heap.to_rust_string(s)
}

fn set(a: &mut Agent, o: ObjRef, k: &str, v: Value) {
    let key = a.key(k);
    a.set_prop(o, key, v, true).unwrap();
}

fn get(a: &mut Agent, o: ObjRef, k: &str) -> Value {
    let key = a.key(k);
    a.get_prop(o, key).unwrap()
}

fn keys(a: &mut Agent, o: ObjRef) -> Vec<String> {
    let ks = a.own_property_keys(o).unwrap();
    ks.into_iter().map(|k| a.heap.key_text(k)).collect()
}

// ---------------------------------------------------------------- the collector

#[test]
fn a_host_finds_values_by_index_and_generation() {
    // จ7: a host keeps a value as bits (index, generation) and gets it back; a freed or reused
    // slot does not answer, also when the host kept only the generation's low bits.
    let mut a = Agent::new();
    let o = a.new_plain_object();
    let s = a.heap.alloc_str("ไผ่");
    for (v, bits) in [(Value::Object(o), 32), (Value::Object(o), 16), (Value::String(s), 16)] {
        let h = match v {
            Value::Object(r) => r.handle(),
            Value::String(r) => r.handle(),
            _ => unreachable!(),
        };
        assert_eq!(format!("{:?}", a.heap.find(h.index(), h.generation(), bits)), format!("{:?}", Some(v)));
        assert_eq!(format!("{:?}", a.heap.find(h.index(), h.generation().wrapping_add(1), bits)), format!("{:?}", None::<Value>), "another generation");
    }
    assert_eq!(format!("{:?}", a.heap.find(u32::MAX - 1, 0, 32)), format!("{:?}", None::<Value>), "no such slot");
    let h = o.handle();
    a.collect(&[]);
    assert_eq!(format!("{:?}", a.heap.find(h.index(), h.generation(), 16)), format!("{:?}", None::<Value>), "freed");
    let again = a.new_plain_object();
    if again.handle().index() == h.index() {
        assert_eq!(format!("{:?}", a.heap.find(h.index(), h.generation(), 16)), format!("{:?}", None::<Value>), "reused by another");
        assert_eq!(format!("{:?}", a.heap.find(h.index(), again.handle().generation(), 16)), format!("{:?}", Some(Value::Object(again))));
    }
}

#[test]
fn collects_what_is_unreachable_and_keeps_roots() {
    let mut a = Agent::new();
    let kept = a.new_plain_object();
    let lost = a.new_plain_object();
    // A cycle with nothing outside pointing in.
    let c1 = a.new_plain_object();
    let c2 = a.new_plain_object();
    set(&mut a, c1, "other", Value::Object(c2));
    set(&mut a, c2, "other", Value::Object(c1));
    // Reached only through `kept`.
    let child = a.new_plain_object();
    set(&mut a, kept, "child", Value::Object(child));
    let root = a.heap.add_root(Value::Object(kept));
    a.collect(&[]);
    assert!(a.heap.is_live(kept.handle()) && a.heap.is_live(child.handle()));
    assert!(!a.heap.is_live(lost.handle()));
    assert!(!a.heap.is_live(c1.handle()) && !a.heap.is_live(c2.handle()), "cycles are collected");
    // Values passed to the safe point are roots too.
    let temp = a.new_plain_object();
    a.collect(&[Value::Object(temp)]);
    assert!(a.heap.is_live(temp.handle()));
    a.heap.remove_root(root);
    a.collect(&[]);
    assert!(!a.heap.is_live(kept.handle()) && !a.heap.is_live(child.handle()));
    // A reused slot does not answer to the old handle.
    let fresh = a.new_plain_object();
    assert!(a.heap.is_live(fresh.handle()));
    assert!(!a.heap.is_live(kept.handle()));
    assert!(a.heap.stats.collections >= 3);
}

#[test]
fn marks_a_long_chain_without_recursion() {
    let n: usize = std::env::var("PHAI_CHAIN").ok().and_then(|s| s.parse().ok()).unwrap_or(200_000);
    let mut a = Agent::new();
    // What a fresh realm keeps alive (its built-ins).
    a.collect(&[]);
    let realm = a.heap.stats.live;
    let key = a.key("next");
    let head = a.new_plain_object();
    let mut at = head;
    for _ in 0..n {
        let next = a.new_plain_object();
        a.create_data_property(at, key, Value::Object(next)).unwrap();
        at = next;
    }
    let root = a.heap.add_root(Value::Object(head));
    a.collect(&[]);
    assert!(a.heap.is_live(at.handle()), "the far end of the chain is alive");
    assert!(a.heap.stats.live > n);
    a.heap.remove_root(root);
    a.collect(&[]);
    assert!(!a.heap.is_live(at.handle()));
    assert!(a.heap.stats.live <= realm + 2, "only the realm is left: {} (the realm alone: {realm})", a.heap.stats.live);
}

#[test]
fn a_long_session_stays_bounded() {
    let mut a = Agent::new();
    let key = a.key("x");
    let keep = a.new_plain_object();
    let root = a.heap.add_root(Value::Object(keep));
    let mut most = 0;
    for i in 0..300_000 {
        let o = a.new_plain_object();
        a.create_data_property(o, key, Value::Number(i as f64)).unwrap();
        let s = a.string(&format!("garbage {i}"));
        a.create_data_property(o, PropertyKey::Index(0), s).unwrap();
        if i % 1000 == 0 {
            // The last one stays reachable from `keep`.
            a.create_data_property(keep, key, Value::Object(o)).unwrap();
        }
        a.maybe_collect(&[Value::Object(o)]).unwrap();
        most = most.max(a.heap.cell_count());
    }
    assert!(a.heap.stats.collections > 0, "the safe points collected");
    assert!(most < 150_000, "cells never grew past {most}");
    a.heap.remove_root(root);
}

#[test]
fn a_heap_limit_stops_runaway_growth() {
    let mut a = Agent::new();
    a.heap.limit_bytes = Some(8 << 20);
    let all = a.array_create(0.0, None).unwrap();
    let root = a.heap.add_root(Value::Object(all));
    let mut stopped = None;
    for i in 0..10_000_000u32 {
        let s = a.string("a string kept alive for ever, until the limit");
        a.create_data_property(all, PropertyKey::Index(i), s).unwrap();
        if a.maybe_collect(&[]).is_err() {
            stopped = Some(i);
            break;
        }
    }
    let i = stopped.expect("the limit stopped it");
    assert!(i > 10_000, "not too early: {i}");
    // Dropping what was kept brings it back under the limit.
    a.heap.remove_root(root);
    a.collect(&[]);
    assert!(!a.heap.over_limit());
}

#[test]
fn interned_strings_and_shapes_are_weak() {
    let mut a = Agent::new();
    a.collect(&[]);
    let base = a.heap.stats.live;
    let probe = a.new_plain_object();
    let root_shape = a.heap.shape_of(probe).unwrap();
    let before = a.heap.shape_transition_count(root_shape);
    for i in 0..1000 {
        let o = a.new_plain_object();
        let k = a.key(&format!("only_once_{i}"));
        a.create_data_property(o, k, Value::Null).unwrap();
    }
    assert_eq!(a.heap.shape_transition_count(root_shape), before + 1000);
    a.collect(&[]);
    assert_eq!(a.heap.shape_transition_count(root_shape), before, "dead shapes leave the tree");
    assert!(a.heap.stats.live <= base + 2, "keys and shapes were freed: {} vs {base}", a.heap.stats.live);
    // Interning gives one cell per content, while it lives.
    let k1 = a.heap.intern_str("ไผ่");
    let s2 = a.heap.alloc_str("ไผ่");
    assert_ne!(k1, s2);
    assert_eq!(a.heap.intern(s2), k1);
}

// ---------------------------------------------------------------- strings

#[test]
fn strings_concatenate_in_linear_time_and_keep_their_units() {
    let mut a = Agent::new();
    let mut s = a.heap.intern_str("");
    let x = a.heap.alloc_str("x");
    let t0 = std::time::Instant::now();
    for _ in 0..100_000 {
        s = a.heap.concat(s, x).unwrap();
    }
    assert_eq!(a.heap.str_len(s), 100_000);
    let flat = a.heap.to_rust_string(s);
    assert_eq!(flat.len(), 100_000);
    assert!(t0.elapsed().as_secs_f64() < 5.0, "{:?}", t0.elapsed());
    // Doubling makes a deep, huge rope without the memory; past the limit is an error.
    let mut d = a.heap.alloc_str("ab");
    let mut doublings = 0;
    while let Ok(n) = a.heap.concat(d, d) {
        d = n;
        doublings += 1;
    }
    assert!(a.heap.str_len(d) <= MAX_STRING_LENGTH && a.heap.str_len(d) * 2 > MAX_STRING_LENGTH);
    assert_eq!(doublings, 28);
    // Thai and a lone surrogate survive.
    let thai = a.heap.alloc_str("สวัสดี");
    let lone = a.heap.alloc_units(&[0xD800, 0x41]);
    let both = a.heap.concat(thai, lone).unwrap();
    let units = a.heap.units_of(both).to_vec();
    assert_eq!(units.len(), 8);
    assert_eq!(units[6], 0xD800);
    let thai2 = a.heap.intern_str("สวัสดี");
    assert!(a.heap.str_eq(thai, thai2));
}

#[test]
fn a_deep_rope_flattens_without_recursion() {
    let mut a = Agent::new();
    let mut s = a.heap.alloc_str("0123456789012345678901234567");
    let tail = a.heap.alloc_str("abcdefghijklmnopqrstuvwxyz01234");
    for _ in 0..200_000 {
        // left-deep and right-deep in turn
        s = a.heap.concat(tail, s).unwrap();
        s = a.heap.concat(s, tail).unwrap();
    }
    a.heap.flatten(s);
    assert_eq!(a.heap.str_len(s), 28 + 400_000 * 31);
}

// ---------------------------------------------------------------- shapes and storage

#[test]
fn objects_built_alike_share_a_shape() {
    let mut a = Agent::new();
    let o1 = a.new_plain_object();
    let o2 = a.new_plain_object();
    let o3 = a.new_plain_object();
    for (o, order) in [(o1, ["x", "y"]), (o2, ["x", "y"]), (o3, ["y", "x"])] {
        for k in order {
            set(&mut a, o, k, Value::Number(1.0));
        }
    }
    assert_eq!(a.heap.shape_of(o1), a.heap.shape_of(o2));
    assert_ne!(a.heap.shape_of(o1), a.heap.shape_of(o3));
    // Writing a value keeps the shape.
    set(&mut a, o1, "x", Value::Number(5.0));
    assert_eq!(a.heap.shape_of(o1), a.heap.shape_of(o2));
    assert_eq!(num(get(&mut a, o1, "x")), 5.0);
    assert_eq!(num(get(&mut a, o2, "x")), 1.0);
}

#[test]
fn many_properties_or_a_delete_make_a_dictionary_in_order() {
    let mut a = Agent::new();
    let big = a.new_plain_object();
    for i in 0..200 {
        set(&mut a, big, &format!("p{i}"), Value::Number(i as f64));
    }
    assert!(a.heap.is_dictionary(big));
    assert_eq!(a.heap.named_count(big), 200);
    assert_eq!(num(get(&mut a, big, "p150")), 150.0);
    let o = a.new_plain_object();
    for k in ["a", "b", "c", "d"] {
        set(&mut a, o, k, Value::Null);
    }
    assert!(!a.heap.is_dictionary(o));
    let kb = a.key("b");
    assert!(a.delete(o, kb).unwrap());
    assert!(a.heap.is_dictionary(o));
    set(&mut a, o, "b", Value::Null);
    assert_eq!(keys(&mut a, o), ["a", "c", "d", "b"]);
    // Many deletes and adds keep the order and stay small.
    for round in 0..50 {
        for i in 0..20 {
            set(&mut a, o, &format!("t{i}"), Value::Number(round as f64));
        }
        for i in 0..20 {
            let k = a.key(&format!("t{i}"));
            a.delete(o, k).unwrap();
        }
    }
    assert_eq!(keys(&mut a, o), ["a", "c", "d", "b"]);
}

#[test]
fn own_property_keys_order() {
    let mut a = Agent::new();
    let o = a.new_plain_object();
    let sym = a.heap.alloc_symbol(None);
    set(&mut a, o, "z", Value::Null);
    a.create_data_property(o, PropertyKey::Symbol(sym), Value::Null).unwrap();
    set(&mut a, o, "10", Value::Null);
    set(&mut a, o, "a", Value::Null);
    set(&mut a, o, "2", Value::Null);
    set(&mut a, o, "4294967295", Value::Null); // not an array index: a string key
    set(&mut a, o, "01", Value::Null); // not canonical: a string key
    set(&mut a, o, "0", Value::Null);
    assert_eq!(keys(&mut a, o), ["0", "2", "10", "z", "a", "4294967295", "01", "Symbol()"]);
}

#[test]
fn sparse_and_dense_elements() {
    let mut a = Agent::new();
    let o = a.new_plain_object();
    for i in 0..100 {
        a.create_data_property(o, PropertyKey::Index(i), Value::Number(i as f64)).unwrap();
    }
    assert!(a.heap.has_dense_elements(o));
    a.create_data_property(o, PropertyKey::Index(4_000_000_000), Value::Number(1.0)).unwrap();
    assert!(!a.heap.has_dense_elements(o), "a far index makes it sparse, not 4 billion slots");
    assert_eq!(num(a.get_prop(o, PropertyKey::Index(4_000_000_000)).unwrap()), 1.0);
    assert_eq!(num(a.get_prop(o, PropertyKey::Index(42)).unwrap()), 42.0);
    let ks = a.own_property_keys(o).unwrap();
    assert_eq!(ks.len(), 101);
    assert_eq!(ks[100], PropertyKey::Index(4_000_000_000));
}

// ---------------------------------------------------------------- internal methods

#[test]
fn define_own_property_validates() {
    let mut a = Agent::new();
    let o = a.new_plain_object();
    let k = a.key("k");
    let one = Value::Number(1.0);
    assert!(a.define_own_property(o, k, PropertyDescriptor::data(one, false, false, false)).unwrap());
    // Same value on a non-writable, non-configurable property: allowed.
    assert!(a.define_own_property(o, k, PropertyDescriptor { value: Some(one), ..Default::default() }).unwrap());
    // Another value, making it configurable, enumerable or an accessor: refused.
    assert!(!a
        .define_own_property(o, k, PropertyDescriptor { value: Some(Value::Number(2.0)), ..Default::default() })
        .unwrap());
    assert!(!a
        .define_own_property(o, k, PropertyDescriptor { configurable: Some(true), ..Default::default() })
        .unwrap());
    assert!(!a.define_own_property(o, k, PropertyDescriptor { enumerable: Some(true), ..Default::default() }).unwrap());
    assert!(!a
        .define_own_property(o, k, PropertyDescriptor { get: Some(Value::Undefined), ..Default::default() })
        .unwrap());
    // -0 and +0 differ for SameValue.
    let z = a.key("z");
    a.define_own_property(o, z, PropertyDescriptor::data(Value::Number(0.0), false, true, false)).unwrap();
    assert!(!a
        .define_own_property(o, z, PropertyDescriptor { value: Some(Value::Number(-0.0)), ..Default::default() })
        .unwrap());
    // A configurable data property turns into an accessor and back, keeping its attributes.
    let c = a.key("c");
    a.define_own_property(o, c, PropertyDescriptor::data(one, true, true, true)).unwrap();
    assert!(a
        .define_own_property(o, c, PropertyDescriptor { get: Some(Value::Undefined), ..Default::default() })
        .unwrap());
    let d = a.get_own_property(o, c).unwrap().unwrap();
    assert!(d.is_accessor() && d.enumerable == Some(true) && d.configurable == Some(true));
    assert!(a.define_own_property(o, c, PropertyDescriptor { value: Some(one), ..Default::default() }).unwrap());
    let d = a.get_own_property(o, c).unwrap().unwrap();
    assert!(d.is_data() && d.writable == Some(false), "writable defaults to false");
    // Not extensible: no new properties, old ones still change.
    a.prevent_extensions(o).unwrap();
    let n = a.key("new");
    assert!(!a.create_data_property(o, n, one).unwrap());
    assert!(a
        .define_own_property(
            o,
            c,
            PropertyDescriptor { value: Some(Value::Null), writable: Some(true), ..Default::default() }
        )
        .unwrap());
}

#[test]
fn freeze_and_seal() {
    let mut a = Agent::new();
    let o = a.new_plain_object();
    set(&mut a, o, "x", Value::Number(1.0));
    a.create_data_property(o, PropertyKey::Index(0), Value::Null).unwrap();
    assert!(!a.test_integrity_level(o, false).unwrap());
    assert!(a.set_integrity_level(o, true).unwrap());
    assert!(a.test_integrity_level(o, true).unwrap() && a.test_integrity_level(o, false).unwrap());
    let kx = a.key("x");
    assert!(!a.set(o, kx, Value::Number(2.0), Value::Object(o)).unwrap());
    assert!(a.set_prop(o, kx, Value::Number(2.0), true).is_err(), "strict code throws");
    assert!(!a.delete(o, PropertyKey::Index(0)).unwrap());
    assert_eq!(num(get(&mut a, o, "x")), 1.0);
}

fn getter_double_x(a: &mut Agent, this: Value, _args: &[Value], _nt: Option<ObjRef>) -> JsResult<Value> {
    let o = a.to_object(this)?;
    let k = a.key("x");
    let x = a.get_prop(o, k)?;
    Ok(Value::Number(a.to_number(x)? * 2.0))
}

fn setter_store_y(a: &mut Agent, this: Value, args: &[Value], _nt: Option<ObjRef>) -> JsResult<Value> {
    let o = a.to_object(this)?;
    let k = a.key("y");
    a.create_data_property(o, k, args.first().copied().unwrap_or(Value::Undefined))?;
    Ok(Value::Undefined)
}

#[test]
fn get_and_set_along_the_prototype_chain() {
    let mut a = Agent::new();
    let proto = a.new_plain_object();
    let g = a.new_native_function(getter_double_x, "get double", 0, false);
    let s = a.new_native_function(setter_store_y, "set double", 1, false);
    let kd = a.key("double");
    a.define_own_property(proto, kd, PropertyDescriptor::accessor(Value::Object(g), Value::Object(s), false, true))
        .unwrap();
    let kr = a.key("ro");
    a.define_own_property(proto, kr, PropertyDescriptor::data(Value::Number(7.0), false, false, true)).unwrap();
    let o = a.new_object(Some(proto));
    set(&mut a, o, "x", Value::Number(21.0));
    // The getter runs with the receiver as `this`.
    assert_eq!(num(get(&mut a, o, "double")), 42.0);
    // The setter too, and no own "double" appears.
    set(&mut a, o, "double", Value::Number(5.0));
    assert_eq!(num(get(&mut a, o, "y")), 5.0);
    assert!(!a.has_own_property(o, kd).unwrap());
    // An inherited non-writable property blocks assignment.
    assert!(!a.set(o, kr, Value::Number(1.0), Value::Object(o)).unwrap());
    // An inherited writable one is shadowed by an own property.
    set(&mut a, proto, "w", Value::Number(1.0));
    set(&mut a, o, "w", Value::Number(2.0));
    assert_eq!(num(get(&mut a, proto, "w")), 1.0);
    assert_eq!(num(get(&mut a, o, "w")), 2.0);
    // Functions have "length" and "name".
    assert_eq!(num(get(&mut a, s, "length")), 1.0);
    let n = get(&mut a, g, "name");
    assert_eq!(text(&mut a, n), "get double");
    assert_eq!(a.type_of(Value::Object(g)), "function");
    // Prototype cycles are refused; a long chain is walked without recursion.
    assert!(!a.set_prototype_of(proto, Some(o)).unwrap());
    let mut chain = o;
    for _ in 0..100_000 {
        chain = a.new_object(Some(chain));
    }
    assert_eq!(num(get(&mut a, chain, "double")), 42.0);
    let missing = a.key("missing");
    assert!(!a.has_property(chain, missing).unwrap());
}

fn recurse(a: &mut Agent, this: Value, _args: &[Value], _nt: Option<ObjRef>) -> JsResult<Value> {
    let o = a.to_object(this)?;
    let k = a.key("me");
    let f = a.get_prop(o, k)?;
    a.call(f, this, &[])
}

#[test]
fn runaway_recursion_is_a_range_error() {
    let r = std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(|| {
            let mut a = Agent::new();
            let f = a.new_native_function(recurse, "me", 0, false);
            let o = a.new_plain_object();
            set(&mut a, o, "me", Value::Object(f));
            let e = a.call(Value::Object(f), Value::Object(o), &[]).unwrap_err();
            let proto = a.get_prototype_of(e.as_object().unwrap()).unwrap();
            proto == Some(a.intrinsics.range_error_prototype)
        })
        .unwrap()
        .join()
        .unwrap();
    assert!(r);
}

// ---------------------------------------------------------------- arrays

#[test]
fn array_length() {
    let mut a = Agent::new();
    let arr = a.array_create(0.0, None).unwrap();
    let len = |a: &mut Agent| num(get(a, arr, "length"));
    a.create_data_property(arr, PropertyKey::Index(5), Value::Null).unwrap();
    assert_eq!(len(&mut a), 6.0);
    assert_eq!(keys(&mut a, arr), ["5", "length"]);
    set(&mut a, arr, "length", Value::Number(2.0));
    assert_eq!(len(&mut a), 2.0);
    assert_eq!(keys(&mut a, arr), ["length"]);
    // Length cannot be a fraction or negative.
    let kl = a.key("length");
    assert!(a.set(arr, kl, Value::Number(1.5), Value::Object(arr)).is_err());
    assert!(a.set(arr, kl, Value::Number(-1.0), Value::Object(arr)).is_err());
    let s = a.string("3");
    a.set_prop(arr, kl, s, true).unwrap();
    assert_eq!(len(&mut a), 3.0);
    // A non-configurable element stops the truncation there.
    for i in 0..3 {
        a.create_data_property(arr, PropertyKey::Index(i), Value::Number(i as f64)).unwrap();
    }
    a.define_own_property(
        arr,
        PropertyKey::Index(1),
        PropertyDescriptor { configurable: Some(false), ..Default::default() },
    )
    .unwrap();
    assert!(!a.set(arr, kl, Value::Number(0.0), Value::Object(arr)).unwrap());
    assert_eq!(len(&mut a), 2.0);
    assert_eq!(keys(&mut a, arr), ["0", "1", "length"]);
    // Non-writable length: no element past it.
    a.define_own_property(arr, kl, PropertyDescriptor { writable: Some(false), ..Default::default() }).unwrap();
    assert!(!a.create_data_property(arr, PropertyKey::Index(7), Value::Null).unwrap());
    assert!(a.create_data_property(arr, PropertyKey::Index(0), Value::Null).unwrap(), "inside it, fine");
    // The largest index; and one past it is just a string.
    let big = a.array_create(0.0, None).unwrap();
    a.create_data_property(big, PropertyKey::Index(4294967294), Value::Null).unwrap();
    assert_eq!(num(get(&mut a, big, "length")), 4294967295.0);
    set(&mut a, big, "4294967295", Value::Null);
    assert_eq!(num(get(&mut a, big, "length")), 4294967295.0);
    // Shrinking a huge sparse array touches only its elements.
    let t0 = std::time::Instant::now();
    set(&mut a, big, "length", Value::Number(0.0));
    assert!(t0.elapsed().as_secs_f64() < 1.0);
    assert_eq!(keys(&mut a, big), ["length", "4294967295"]);
    assert!(a.array_create(4294967296.0, None).is_err());
    let list = a.create_array_from_list(&[Value::Null, Value::Bool(true)]);
    assert_eq!(a.length_of_array_like(list).unwrap(), 2.0);
}

// ---------------------------------------------------------------- conversions

fn to_string_method(a: &mut Agent, _this: Value, _args: &[Value], _nt: Option<ObjRef>) -> JsResult<Value> {
    Ok(a.string("from toString"))
}

fn value_of_method(_a: &mut Agent, _this: Value, _args: &[Value], _nt: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Number(42.0))
}

fn returns_object(a: &mut Agent, _this: Value, _args: &[Value], _nt: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Object(a.new_plain_object()))
}

#[test]
fn to_primitive_and_friends() {
    let mut a = Agent::new();
    let o = a.new_plain_object();
    let ts = a.new_native_function(to_string_method, "toString", 0, false);
    let vo = a.new_native_function(value_of_method, "valueOf", 0, false);
    set(&mut a, o, "toString", Value::Object(ts));
    set(&mut a, o, "valueOf", Value::Object(vo));
    assert_eq!(a.to_number(Value::Object(o)).unwrap(), 42.0);
    assert_eq!(text(&mut a, Value::Object(o)), "from toString");
    let p = a.to_primitive(Value::Object(o), Hint::Default).unwrap();
    assert_eq!(num(p), 42.0);
    // @@toPrimitive returning an object is a TypeError.
    let bad = a.new_plain_object();
    let ro = a.new_native_function(returns_object, "[Symbol.toPrimitive]", 1, false);
    let tp = PropertyKey::Symbol(a.symbols.to_primitive);
    a.create_data_property(bad, tp, Value::Object(ro)).unwrap();
    assert!(a.to_number(Value::Object(bad)).is_err());
    // No methods at all: a TypeError.
    let bare = a.new_object(None);
    assert!(a.to_string(Value::Object(bare)).is_err());
    // Numbers to text and back.
    for (n, t) in [
        (0.0, "0"),
        (-0.0, "0"),
        (1e21, "1e+21"),
        (0.000001, "0.000001"),
        (1e-7, "1e-7"),
        (123.456, "123.456"),
        (f64::NAN, "NaN"),
    ] {
        assert_eq!(text(&mut a, Value::Number(n)), t);
    }
    let s = a.string(" 0x10 ");
    assert_eq!(a.to_number(s).unwrap(), 16.0);
    assert!(a.to_boolean(Value::Object(bare)));
    let empty = a.string("");
    assert!(!a.to_boolean(empty) && !a.to_boolean(Value::Number(f64::NAN)) && !a.to_boolean(Value::Number(-0.0)));
    let sym = a.heap.alloc_symbol(None);
    assert!(a.to_number(Value::Symbol(sym)).is_err() && a.to_string(Value::Symbol(sym)).is_err());
    // Property keys: "1" and 1 are one key, "01" and -0 not what they look like.
    let one = a.string("1");
    assert_eq!(a.to_property_key(one).unwrap(), a.to_property_key(Value::Number(1.0)).unwrap());
    assert_eq!(a.to_property_key(Value::Number(-0.0)).unwrap(), PropertyKey::Index(0));
    let zero_one = a.string("01");
    assert!(matches!(a.to_property_key(zero_one).unwrap(), PropertyKey::String(_)));
    assert!(matches!(a.to_property_key(Value::Number(1.5)).unwrap(), PropertyKey::String(_)));
    assert_eq!(a.to_uint32(Value::Number(-1.0)).unwrap(), 4294967295);
}

#[test]
fn equality() {
    let mut a = Agent::new();
    let s1 = a.string("1");
    let s1b = a.string("1");
    let o = a.new_plain_object();
    let vo = a.new_native_function(value_of_method, "valueOf", 0, false);
    set(&mut a, o, "valueOf", Value::Object(vo));
    let s42 = a.string("42");
    let cases: Vec<(Value, Value, bool)> = vec![
        (s1, Value::Number(1.0), true),
        (Value::Null, Value::Undefined, true),
        (Value::Null, Value::Number(0.0), false),
        (Value::Bool(true), Value::Number(1.0), true),
        (Value::Bool(true), s1, true),
        (Value::Number(f64::NAN), Value::Number(f64::NAN), false),
        (Value::Object(o), Value::Number(42.0), true),
        (Value::Object(o), s42, true),
        (Value::Object(o), Value::Object(o), true),
        (s1, s1b, true),
    ];
    for (x, y, want) in cases {
        assert_eq!(a.is_loosely_equal(x, y).unwrap(), want, "{:?} == {:?}", x, y);
    }
    assert!(a.is_strictly_equal(s1, s1b));
    assert!(!a.is_strictly_equal(s1, Value::Number(1.0)));
    assert!(a.is_strictly_equal(Value::Number(0.0), Value::Number(-0.0)));
    assert!(!a.same_value(Value::Number(0.0), Value::Number(-0.0)));
    assert!(a.same_value(Value::Number(f64::NAN), Value::Number(f64::NAN)));
    assert!(a.same_value_zero(Value::Number(0.0), Value::Number(-0.0)));
    let b = a.string("b");
    let ab = a.string("ab");
    assert_eq!(a.is_less_than(ab, b, true).unwrap(), Some(true));
    assert_eq!(a.is_less_than(Value::Number(1.0), Value::Undefined, true).unwrap(), None);
    let s10 = a.string("10");
    let s9 = a.string("9");
    assert_eq!(a.is_less_than(s10, s9, true).unwrap(), Some(true), "strings compare by units");
    assert_eq!(a.is_less_than(s10, Value::Number(9.0), true).unwrap(), Some(false));
}

// ---------------------------------------------------------------- odd input

/// Random operations on random objects with collections between: nothing panics, and what
/// OwnPropertyKeys lists is there, in order.
#[test]
fn random_operations_keep_the_invariants() {
    let rounds: usize = std::env::var("PHAI_FUZZ_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(20_000);
    let mut seed: u64 = 0x2545F4914F6CDD1D;
    let mut rnd = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n.max(1)
    };
    let mut a = Agent::new();
    let mut objs: Vec<ObjRef> = Vec::new();
    for i in 0..8 {
        objs.push(if i % 2 == 0 { a.new_plain_object() } else { a.array_create(0.0, None).unwrap() });
    }
    let names = ["a", "b", "length", "0", "1", "7", "1000", "4294967294", "4294967295", "x"];
    let roots: Vec<_> = objs.iter().map(|o| a.heap.add_root(Value::Object(*o))).collect();
    for _ in 0..rounds {
        let o = objs[rnd(objs.len() as u64) as usize];
        let key = a.key(names[rnd(names.len() as u64) as usize]);
        let v = match rnd(4) {
            0 => Value::Number(rnd(5000) as f64),
            1 => Value::Object(objs[rnd(objs.len() as u64) as usize]),
            2 => Value::Undefined,
            _ => Value::Number(rnd(3) as f64 - 0.5),
        };
        let flag = |r: u64| if r == 2 { None } else { Some(r == 1) };
        let _ = match rnd(7) {
            0 | 1 => a.set(o, key, v, Value::Object(o)).map(|_| ()),
            2 => a.delete(o, key).map(|_| ()),
            3 => {
                let d = PropertyDescriptor {
                    value: if rnd(2) == 0 { Some(v) } else { None },
                    writable: flag(rnd(3)),
                    enumerable: flag(rnd(3)),
                    configurable: flag(rnd(3)),
                    ..Default::default()
                };
                a.define_own_property(o, key, d).map(|_| ())
            }
            4 => {
                let p = objs[rnd(objs.len() as u64) as usize];
                a.set_prototype_of(o, if rnd(4) == 0 { None } else { Some(p) }).map(|_| ())
            }
            5 => a.get_prop(o, key).map(|_| ()),
            _ => {
                if rnd(50) == 0 {
                    a.prevent_extensions(o).map(|_| ())
                } else {
                    a.collect(&[]);
                    Ok(())
                }
            }
        };
        if rnd(16) == 0 {
            let ks = a.own_property_keys(o).unwrap();
            let mut last_index: Option<u32> = None;
            let mut seen_string = false;
            for k in &ks {
                assert!(a.get_own_property(o, *k).unwrap().is_some(), "listed key is there");
                match k {
                    PropertyKey::Index(i) => {
                        assert!(!seen_string && last_index.is_none_or(|l| l < *i), "indices first, ascending");
                        last_index = Some(*i);
                    }
                    PropertyKey::String(_) => seen_string = true,
                    PropertyKey::Symbol(_) => {}
                }
            }
            if let Some(i) = last_index {
                let len = a.key("length");
                if a.heap.obj(o).kind_is_array() {
                    let l = num(a.get_prop(o, len).unwrap());
                    assert!((i as f64) < l, "an index below the array's length");
                }
            }
        }
    }
    for r in roots {
        a.heap.remove_root(r);
    }
    a.collect(&[]);
}

#[test]
fn bigint_values() {
    use phai_javascript::bigint::BigInt;
    let mut a = Agent::new();
    let big = a.heap.alloc_bigint(BigInt::from_js_string("123456789012345678901234567890").unwrap());
    assert_eq!(text(&mut a, Value::BigInt(big)), "123456789012345678901234567890");
    let s = a.string("  0x1F  ");
    assert_eq!(a.to_bigint(s).unwrap(), BigInt::from_i64(31));
    let bad = a.string("1.5");
    assert!(a.to_bigint(bad).is_err());
    assert!(a.to_bigint(Value::Number(1.0)).is_err(), "Numbers do not turn into BigInts implicitly");
    assert!(a.to_number(Value::BigInt(big)).is_err());
    let one = a.heap.alloc_bigint(BigInt::from_i64(1));
    let one_s = a.string("1");
    assert!(a.is_loosely_equal(Value::BigInt(one), Value::Number(1.0)).unwrap());
    assert!(a.is_loosely_equal(Value::BigInt(one), one_s).unwrap());
    assert!(!a.is_strictly_equal(Value::BigInt(one), Value::Number(1.0)));
    assert_eq!(a.is_less_than(Value::BigInt(one), Value::Number(1.5), true).unwrap(), Some(true));
    assert_eq!(a.is_less_than(Value::BigInt(one), Value::Number(f64::NAN), true).unwrap(), None);
    let zero = a.heap.alloc_bigint(BigInt::zero());
    assert!(!a.to_boolean(Value::BigInt(zero)) && a.to_boolean(Value::BigInt(one)));
    assert_eq!(a.type_of(Value::BigInt(one)), "bigint");
    // A string too long for a BigInt is a RangeError, not a hang.
    let huge = a.string(&"9".repeat(400_000));
    let e = a.to_bigint(huge).unwrap_err();
    let proto = a.get_prototype_of(e.as_object().unwrap()).unwrap();
    assert_eq!(proto, Some(a.intrinsics.range_error_prototype));
}

#[test]
fn garbage_made_inside_callbacks_is_collected() {
    // A built-in calling back into JS keeps what was alive before (its locals may hold it),
    // but what the callbacks make is collected as always: under an 8 MB limit, callbacks that
    // make several times the limit in all still run to the end, and so does garbage between host calls.
    let mut a = Agent::new();
    a.heap.limit_bytes = Some(8 << 20);
    let src = "var n = 0; [1, 2, 3, 4].forEach(function () { for (var i = 0; i < 25000; i++) { var x = { a: [i, i], b: 'k' + i }; n++ } }); n";
    match a.eval_script(src) {
        Ok(Value::Number(n)) => assert_eq!(n, 100_000.0),
        Ok(_) => panic!("not a number"),
        Err(e) => panic!("stopped: {e:?}"),
    }
    assert!(a.heap.stats.collections > 0, "the callbacks' garbage was collected");
    for _ in 0..2 {
        assert!(a.eval_script("for (var i = 0; i < 25000; i++) { var x = { a: [i, i], b: 'k' + i } }").is_ok());
    }
}
