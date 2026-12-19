//! The host API (src/host.rs): a program's own objects and functions in scripts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use phai_javascript::host::{HostCall, HostExotic, HostObject, Tracer};
use phai_javascript::runtime::{Agent, JsResult, ObjRef, PropertyDescriptor, PropertyKey, Value};
use phai_javascript::vm::interp::ScriptError;

fn run(agent: &mut Agent, src: &str) -> String {
    match agent.eval_script(src) {
        Ok(v) | Err(ScriptError::Thrown(v)) => {
            let s = agent.to_string(v).unwrap_or_else(|_| agent.heap.alloc_str("(no text)"));
            agent.heap.to_rust_string(s)
        }
        Err(e) => format!("{e:?}"),
    }
}

fn put(agent: &mut Agent, name: &str, v: Value) {
    let g = agent.global_object();
    let k = agent.key(name);
    agent.create_data_property_or_throw(g, k, v).unwrap();
}

/// A counter with a method, an accessor and a reference of its own.
#[derive(Default)]
struct Counter {
    n: Cell<f64>,
    kept: Cell<Option<Value>>,
    gone: Rc<Cell<u32>>,
}

impl HostObject for Counter {
    fn class_name(&self) -> &str {
        "Counter"
    }
    fn trace(&self, t: &mut Tracer) {
        if let Some(v) = self.kept.get() {
            t.value(v);
        }
    }
    fn finalize(&self, _: ObjRef) {
        self.gone.set(self.gone.get() + 1);
    }
}

fn this_counter(agent: &mut Agent, c: &HostCall) -> JsResult<Rc<Counter>> {
    agent.host_value::<Counter>(c.this).ok_or_else(|| agent.type_error("not a Counter"))
}

/// `new Counter(n)` with add(), value and kept.
fn install_counter(agent: &mut Agent, gone: Rc<Cell<u32>>) {
    let proto = agent.new_plain_object();
    agent
        .define_host_method(proto, "add", 1, Rc::new(|a, c| {
            let this = this_counter(a, c)?;
            let by = a.to_number(c.arg(0))?;
            this.n.set(this.n.get() + by);
            Ok(c.this)
        }))
        .unwrap();
    agent
        .define_host_accessor(
            proto,
            "value",
            Rc::new(|a, c| Ok(Value::Number(this_counter(a, c)?.n.get()))),
            Some(Rc::new(|a, c| {
                let n = a.to_number(c.arg(0))?;
                this_counter(a, c)?.n.set(n);
                Ok(Value::Undefined)
            })),
        )
        .unwrap();
    agent
        .define_host_accessor(
            proto,
            "kept",
            Rc::new(|a, c| Ok(this_counter(a, c)?.kept.get().unwrap_or(Value::Undefined))),
            Some(Rc::new(|a, c| {
                this_counter(a, c)?.kept.set(Some(c.arg(0)));
                Ok(Value::Undefined)
            })),
        )
        .unwrap();
    let ctor = agent.new_host_function("Counter", 1, true, Rc::new(move |a, c| {
        let Some(nt) = c.new_target else { return Err(a.type_error("Counter needs new")) };
        let kp = a.names.prototype;
        let proto = a.get_prop(nt, kp)?.as_object();
        let n = a.to_number(c.arg(0))?;
        let data = Counter { n: Cell::new(n), kept: Cell::new(None), gone: gone.clone() };
        Ok(Value::Object(a.new_host_object(proto, Rc::new(data))))
    }));
    let kp = agent.names.prototype;
    agent.define_property_or_throw(ctor, kp, PropertyDescriptor::data(Value::Object(proto), false, false, false)).unwrap();
    put(agent, "Counter", Value::Object(ctor));
}

#[test]
fn functions_objects_and_constructors() {
    let mut a = Agent::new();
    install_counter(&mut a, Default::default());
    assert_eq!(run(&mut a, "let c = new Counter(40); c.add(1).add('1').value"), "42");
    assert_eq!(run(&mut a, "c.value = 7; c.value"), "7");
    assert_eq!(run(&mut a, "Counter.name + Counter.length + typeof Counter + typeof c"), "Counter1functionobject");
    assert_eq!(run(&mut a, "c instanceof Counter && Object.getPrototypeOf(c) === Counter.prototype"), "true");
    // Called without new, and its methods on another object: the host's TypeErrors, catchable.
    assert_eq!(run(&mut a, "try { Counter(1) } catch (e) { e instanceof TypeError && e.message }"), "Counter needs new");
    assert_eq!(run(&mut a, "try { c.add.call({}) } catch (e) { e.message }"), "not a Counter");
    // A subclass: NewTarget's prototype; fields and methods of its own.
    assert_eq!(run(&mut a, "class D extends Counter { twice() { return this.add(this.value) } x = 5 }; let d = new D(3); d.twice().value + d.x"), "11");
    // Ordinary in every other way: own properties, bind, Reflect.
    assert_eq!(run(&mut a, "c.own = 1; Object.keys(c) + '' + delete c.own + ('own' in c)"), "owntruefalse");
    assert_eq!(run(&mut a, "c.value = 1; c.add.bind(c, 10)(); Reflect.apply(c.add, c, [5]); c.value"), "16");
    assert_eq!(run(&mut a, "Reflect.construct(Counter, [2], D) instanceof D"), "true");
    // A method is not a constructor; an error thrown by a callback passes through the host.
    assert_eq!(run(&mut a, "try { new c.add } catch (e) { e.name }"), "TypeError");
    assert_eq!(run(&mut a, "try { c.add({ valueOf() { throw 'out' } }) } catch (e) { e }"), "out");
}

#[test]
fn what_a_host_object_keeps_lives_and_it_is_told_when_it_goes() {
    let mut a = Agent::new();
    let gone = Rc::new(Cell::new(0));
    install_counter(&mut a, gone.clone());
    run(&mut a, "var c = new Counter(1); c.kept = { deep: ['kept'] }; var w = new WeakRef(c.kept); new Counter(2); 0");
    a.collect(&[]);
    assert_eq!(gone.get(), 1, "the unreachable one, once");
    assert_eq!(run(&mut a, "c.kept.deep[0] + (w.deref() === c.kept)"), "kepttrue");
    // A cycle through the host value is collected all the same.
    run(&mut a, "c.kept = c; c = null; 0");
    a.collect(&[]);
    assert_eq!(gone.get(), 2);
    a.collect(&[]);
    assert_eq!(gone.get(), 2);
    // Those alive when the agent goes are told too.
    run(&mut a, "var last = new Counter(3); 0");
    drop(a);
    assert_eq!(gone.get(), 3);
}

#[test]
fn root_tracers_keep_values_and_stale_ids_keep_nothing() {
    let mut a = Agent::new();
    let o = a.new_plain_object();
    let (index, generation) = (o.handle().index(), o.handle().generation());
    let id = a.add_root_tracer(Rc::new(move |t| t.id(index, generation, 15)));
    a.collect(&[]);
    assert!(a.heap.is_live(o.handle()));
    a.remove_root_tracer(id);
    a.collect(&[]);
    assert!(!a.heap.is_live(o.handle()));
    // The id is stale now: naming it is harmless, also after the slot is used again.
    a.add_root_tracer(Rc::new(move |t| t.id(index, generation, 15)));
    for _ in 0..100 {
        a.new_plain_object();
    }
    a.collect(&[]);
    assert!(!a.heap.is_live(o.handle()));
}

/// Makes `lazyN` the first time it is asked for.
#[derive(Default)]
struct Lazy {
    asked: RefCell<Vec<String>>,
}

impl HostObject for Lazy {
    fn resolve(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        if key.is_symbol() {
            return Ok(false);
        }
        let name = agent.heap.key_text(key);
        self.asked.borrow_mut().push(name.clone());
        if name == "bad" {
            return Err(agent.type_error("no"));
        }
        if !name.starts_with("lazy") {
            return Ok(false);
        }
        let v = agent.string(&name.to_uppercase());
        agent.create_data_property(o, key, v)?;
        Ok(true)
    }
    fn enumerate(&self, agent: &mut Agent, o: ObjRef) -> JsResult<()> {
        let k = agent.key("lazy1");
        agent.has_own_property(o, k).map(|_| ())
    }
}

#[test]
fn properties_made_when_first_asked_for() {
    let mut a = Agent::new();
    let host = Rc::new(Lazy::default());
    let op = a.intrinsics.object_prototype;
    let o = a.new_host_object(Some(op), host.clone());
    put(&mut a, "o", Value::Object(o));
    assert_eq!(run(&mut a, "o.lazyA + ('lazyB' in o) + Object.hasOwn(o, 'lazyC') + o.other"), "LAZYAtruetrueundefined");
    let before = host.asked.borrow().len();
    assert_eq!(run(&mut a, "o.lazyA + o.lazyA"), "LAZYALAZYA");
    assert_eq!(host.asked.borrow().len(), before, "once it is there it is not asked for");
    assert_eq!(run(&mut a, "Object.keys(o).includes('lazy1')"), "true");
    assert_eq!(run(&mut a, "try { o.bad } catch (e) { e.message }"), "no");
    assert_eq!(run(&mut a, "delete o.lazyD; o.lazyE = 5; o.lazyE"), "5");
    // Through an object that inherits from it, the receiver keeps its own.
    assert_eq!(run(&mut a, "let p = Object.create(o); p.lazyF + Object.hasOwn(p, 'lazyF')"), "LAZYFfalse");
}

/// A live list: its indexed items are the host's, the rest ordinary.
struct List {
    items: Rc<RefCell<Vec<f64>>>,
}

impl HostObject for List {
    fn exotic(&self) -> Option<&dyn HostExotic> {
        Some(self)
    }
}

impl HostExotic for List {
    fn get_own_property(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey) -> JsResult<Option<PropertyDescriptor>> {
        if let PropertyKey::Index(i) = key {
            let item = self.items.borrow().get(i as usize).copied();
            return Ok(item.map(|n| PropertyDescriptor::data(Value::Number(n), false, true, true)));
        }
        Ok(agent.host_own_property(o, key))
    }
    fn define_own_property(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey, d: PropertyDescriptor) -> JsResult<bool> {
        if matches!(key, PropertyKey::Index(_)) {
            return Ok(false);
        }
        Ok(agent.host_define_own_property(o, key, d))
    }
    fn delete(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        if let PropertyKey::Index(i) = key {
            return Ok(i as usize >= self.items.borrow().len());
        }
        Ok(agent.host_delete(o, key))
    }
    fn own_keys(&self, agent: &mut Agent, o: ObjRef) -> JsResult<Vec<PropertyKey>> {
        let mut keys: Vec<PropertyKey> = (0..self.items.borrow().len() as u32).map(PropertyKey::Index).collect();
        keys.extend(agent.host_own_keys(o));
        Ok(keys)
    }
}

#[test]
fn exotic_objects_answer_for_themselves() {
    let mut a = Agent::new();
    let items = Rc::new(RefCell::new(vec![10.0, 20.0]));
    let op = a.intrinsics.object_prototype;
    let o = a.new_host_object(Some(op), Rc::new(List { items: items.clone() }));
    put(&mut a, "list", Value::Object(o));
    assert_eq!(run(&mut a, "list[0] + list[1] + '' + list[2] + (1 in list) + (2 in list)"), "30undefinedtruefalse");
    items.borrow_mut().push(30.0);
    assert_eq!(run(&mut a, "list.name = 'n'; Object.keys(list) + ''"), "0,1,2,name");
    assert_eq!(run(&mut a, "let s = ''; for (let k in list) s += k; s + JSON.stringify(list)"), "012name{\"0\":10,\"1\":20,\"2\":30,\"name\":\"n\"}");
    assert_eq!(run(&mut a, "list[0] = 5; list[0] + '' + Reflect.set(list, 0, 5) + Reflect.deleteProperty(list, 0) + Reflect.deleteProperty(list, 9)"), "10falsefalsetrue");
    assert_eq!(run(&mut a, "'use strict'; try { list[0] = 5 } catch (e) { e.name }"), "TypeError");
    // Inherited from: the chain asks it, and a set through it stays refused.
    assert_eq!(run(&mut a, "let kid = Object.create(list); kid[1] + '' + Reflect.set(kid, 1, 5) + Object.hasOwn(kid, 1)"), "20falsefalse");
    assert_eq!(run(&mut a, "Object.setPrototypeOf(list, null) === list && list.toString === undefined"), "true");
    assert_eq!(run(&mut a, "Object.isExtensible(list) + '' + Object.isExtensible(Object.preventExtensions(list)) + Reflect.set(list, 'more', 1)"), "truefalsefalse");
    // Under a Proxy, as its target.
    assert_eq!(run(&mut a, "new Proxy(list, {})[2]"), "30");
}

/// An exotic object whose [[Get]] asks for itself again, without end.
struct Endless;
impl HostObject for Endless {
    fn exotic(&self) -> Option<&dyn HostExotic> {
        Some(self)
    }
    fn callable(&self) -> bool {
        true
    }
    fn call(&self, agent: &mut Agent, c: &HostCall) -> JsResult<Value> {
        agent.call(Value::Object(c.callee), Value::Undefined, &[])
    }
}
impl HostExotic for Endless {
    fn get_own_property(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey) -> JsResult<Option<PropertyDescriptor>> {
        agent.host_get(o, key, Value::Object(o)).map(|_| None)
    }
}

#[test]
fn recursion_through_the_host_is_a_range_error() {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let mut a = Agent::new();
            let o = a.new_host_object(None, Rc::new(Endless));
            put(&mut a, "o", Value::Object(o));
            assert_eq!(run(&mut a, "typeof o"), "function");
            assert_eq!(run(&mut a, "try { o.x } catch (e) { e.name }"), "RangeError");
            assert_eq!(run(&mut a, "try { o() } catch (e) { e.name }"), "RangeError");
            let f = a.new_host_function("again", 0, false, Rc::new(|a, c| a.call(Value::Object(c.callee), c.this, &[])));
            put(&mut a, "again", Value::Object(f));
            assert_eq!(run(&mut a, "try { again() } catch (e) { e.name }"), "RangeError");
            assert_eq!(run(&mut a, "1 + 1"), "2");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn scripts_called_from_the_host_may_drop_what_called_them() {
    let mut a = Agent::new();
    let gone = Rc::new(Cell::new(0));
    install_counter(&mut a, gone.clone());
    // The callback drops the only reference to the object whose method is running, and makes
    // enough garbage for collections in the middle.
    let each = a.new_host_function("each", 1, false, Rc::new(|a, c| {
        let o = a.new_plain_object();
        let k = a.key("i");
        for i in 0..50 {
            a.call(c.arg(0), Value::Undefined, &[Value::Number(i as f64)])?;
            a.set_prop(o, k, Value::Number(i as f64), true)?;
        }
        a.get_prop(o, k)
    }));
    put(&mut a, "each", Value::Object(each));
    let before = a.heap.stats.collections;
    assert_eq!(run(&mut a, "var v = new Counter(1); each(i => { v = null; let g = []; for (let j = 0; j < 3000; j++) g.push({ j, s: 'x' + j }); })"), "49");
    assert!(a.heap.stats.collections > before, "a collection ran in the middle");
    a.collect(&[]);
    assert_eq!(gone.get(), 1);
}

#[test]
fn function_slots_hold_values() {
    let mut a = Agent::new();
    let f = a.new_host_function("f", 0, false, Rc::new(|a, c| Ok(a.host_function_slot(c.callee, 1))));
    let s = a.string("in the slot");
    assert!(a.set_host_function_slot(f, 1, s));
    assert!(!a.set_host_function_slot(f, 256, s));
    put(&mut a, "f", Value::Object(f));
    a.collect(&[]);
    assert_eq!(run(&mut a, "f()"), "in the slot");
    let o = a.new_plain_object();
    assert!(!a.set_host_function_slot(o, 0, s));
    assert!(a.host_function_slot(o, 0).is_undefined());
}

/// A global object of the host's: names it makes when first asked for.
struct Window {
    asked: RefCell<Vec<String>>,
}
impl HostObject for Window {
    fn class_name(&self) -> &str {
        "Window"
    }
    fn resolve(&self, agent: &mut Agent, o: ObjRef, key: PropertyKey) -> JsResult<bool> {
        if key != agent.key("document") {
            return Ok(false);
        }
        self.asked.borrow_mut().push("document".into());
        agent.create_data_property_or_throw(o, key, Value::Number(7.0))?;
        Ok(true)
    }
}

#[test]
fn a_global_object_becomes_the_hosts() {
    let mut a = Agent::new();
    let g = a.global_object();
    let w = Rc::new(Window { asked: RefCell::default() });
    assert!(a.attach_host(g, w.clone()));
    // Once only, and never over another kind of object.
    assert!(!a.attach_host(g, w.clone()));
    let Ok(Value::Object(list)) = a.eval_script("[1, 2]") else { panic!("an array") };
    assert!(!a.attach_host(list, w.clone()));
    // What the realm had stays; a name of the host's is found as a variable and as a property.
    assert_eq!(run(&mut a, "var x = 1; typeof Array + x + globalThis.x"), "function11");
    assert_eq!(run(&mut a, "document + globalThis.document + typeof nothing"), "14undefined");
    assert_eq!(w.asked.borrow().len(), 1);
    assert_eq!(run(&mut a, "try { nothing } catch (e) { e.name }"), "ReferenceError");
    a.collect(&[]);
    assert_eq!(run(&mut a, "document"), "7");
}

#[test]
fn a_realm_can_have_another_this() {
    let mut a = Agent::new();
    let outer = a.new_plain_object();
    let k = a.key("outer");
    a.create_data_property_or_throw(outer, k, Value::Bool(true)).unwrap();
    a.set_global_this(outer).unwrap();
    a.collect(&[]);
    assert_eq!(run(&mut a, "this.outer + ' ' + globalThis.outer + ' ' + (this === globalThis)"), "true true true");
    // A sloppy function's undefined `this` is the same one; names still go to the global object.
    assert_eq!(run(&mut a, "(function () { return this.outer })()"), "true");
    assert_eq!(run(&mut a, "var v = 5; v + ' ' + this.v"), "5 undefined");
    // Another realm keeps its own.
    let r = a.create_realm().unwrap();
    a.switch_realm(r);
    assert_eq!(run(&mut a, "String(this.outer)"), "undefined");
}

#[test]
fn a_host_walks_an_iterable() {
    use std::ops::ControlFlow;
    let mut a = Agent::new();
    let v = a
        .eval_script(
            "var closed = 0; ({ [Symbol.iterator]() { let i = 0; return { next() { return { value: { n: ++i }, done: i > 4 } }, \
             return() { closed++; return {} } } } })",
        )
        .unwrap();
    let id = a.heap.add_root(v);
    let k = a.key("n");
    let mut seen = Vec::new();
    // To the end, collecting in the middle: the iterator and the value live on.
    let all = a.for_each_value(v, &mut |a, item| {
        a.collect(&[]);
        let Value::Object(o) = item else { panic!("an object") };
        seen.push(match a.get_prop(o, k)? { Value::Number(n) => n, _ => panic!("a number") });
        Ok(ControlFlow::Continue(()))
    });
    assert!(matches!(all, Ok(true)));
    assert_eq!(seen, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(run(&mut a, "closed"), "0");
    // Ended early, and by an error: closed each time.
    assert!(matches!(a.for_each_value(v, &mut |_, _| Ok(ControlFlow::Break(()))), Ok(true)));
    assert!(matches!(a.for_each_value(v, &mut |_, _| Err(Value::Number(9.0))), Err(Value::Number(n)) if n == 9.0));
    assert_eq!(run(&mut a, "closed"), "2");
    a.heap.remove_root(id);
    // No iterator: nothing runs. One that is not a function: a TypeError.
    for v in [Value::Undefined, Value::Null, Value::Number(1.0)] {
        assert!(matches!(a.for_each_value(v, &mut |_, _| panic!("nothing to walk")), Ok(false)));
    }
    let bad = a.eval_script("({ [Symbol.iterator]: 1 })").unwrap();
    assert!(a.for_each_value(bad, &mut |_, _| panic!("nothing to walk")).is_err());
}
