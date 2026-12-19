//! An ordinary program (a small shop's till, not a browser) that lets scripts work with its own
//! data: an object `stock` and a function `say`. The program stays in charge: a script can reach
//! only what it is given here, and stops after a number of steps.
//!
//!     cargo run --offline --example host_object
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.1.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use phai_javascript::host::{HostCall, HostObject};
use phai_javascript::runtime::{Agent, JsResult, Value};
use phai_javascript::vm::interp::ScriptError;

/// The program's own data: goods and how many are left.
#[derive(Default)]
struct Stock {
    left: RefCell<BTreeMap<String, u32>>,
}

impl HostObject for Stock {
    fn class_name(&self) -> &str {
        "Stock"
    }
}

/// The `Stock` a method was called on, or a TypeError the script can catch.
fn stock(agent: &mut Agent, call: &HostCall) -> JsResult<Rc<Stock>> {
    agent.host_value::<Stock>(call.this).ok_or_else(|| agent.type_error("this is not a Stock"))
}

fn text(agent: &mut Agent, v: Value) -> JsResult<String> {
    let s = agent.to_string(v)?;
    Ok(agent.heap.to_rust_string(s))
}

fn main() {
    let shop = Rc::new(Stock::default());
    shop.left.borrow_mut().extend([("ข้าวสาร".to_string(), 12), ("น้ำตาล".to_string(), 3)]);

    let mut agent = Agent::new();
    agent.vm.step_budget = Some(1_000_000);

    // The object's methods and properties live on its prototype, as a class's do.
    let proto = agent.new_plain_object();
    let left = Rc::new(|a: &mut Agent, c: &HostCall| {
        let name = text(a, c.arg(0))?;
        let n = stock(a, c)?.left.borrow().get(&name).copied().unwrap_or(0);
        Ok(Value::Number(n as f64))
    });
    let sell = Rc::new(|a: &mut Agent, c: &HostCall| {
        let name = text(a, c.arg(0))?;
        let n = a.to_number(c.arg(1))?;
        let stock = stock(a, c)?;
        let have = stock.left.borrow().get(&name).copied().unwrap_or(0);
        if !(n >= 1.0 && n.fract() == 0.0 && n <= have as f64) {
            return Err(a.range_error(&format!("{name}: เหลือ {have}")));
        }
        stock.left.borrow_mut().insert(name, have - n as u32);
        Ok(Value::Undefined)
    });
    let kinds = Rc::new(|a: &mut Agent, c: &HostCall| Ok(Value::Number(stock(a, c)?.left.borrow().len() as f64)));
    let say = Rc::new(|a: &mut Agent, c: &HostCall| {
        println!("{}", text(a, c.arg(0))?);
        Ok(Value::Undefined)
    });
    let ready = (|| {
        agent.define_host_method(proto, "left", 1, left)?;
        agent.define_host_method(proto, "sell", 2, sell)?;
        agent.define_host_accessor(proto, "kinds", kinds, None)?;
        let object = agent.new_host_object(Some(proto), shop.clone());
        let global = agent.global_object();
        let key = agent.key("stock");
        agent.create_data_property_or_throw(global, key, Value::Object(object))?;
        agent.define_host_method(global, "say", 1, say)
    })();
    assert!(ready.is_ok(), "a fresh global takes these");

    let script = "
        say(`มีสินค้า ${stock.kinds} อย่าง`);
        stock.sell('ข้าวสาร', 5);
        say(`ข้าวสารเหลือ ${stock.left('ข้าวสาร')}`);
        try { stock.sell('น้ำตาล', 10) } catch (e) { say(`${e.name}: ${e.message}`) }
    ";
    if let Err(e) = agent.eval_script(script) {
        match e {
            ScriptError::Thrown(v) => eprintln!("uncaught: {}", text(&mut agent, v).unwrap_or_default()),
            e => eprintln!("{e:?}"),
        }
        std::process::exit(1);
    }
    // What the script did is in the program's own data.
    assert_eq!(shop.left.borrow()["ข้าวสาร"], 7);
}
